"""デッキ評価: チェックポイント 1 つ（両席とも同じ方策）で、候補デッキの集合 × 相手デッキの集合を対戦させ、デッキごとの成績を出す。

    python3 -m train.deck_eval runs/g1/ckpt_000080.pt --cands data/decks/a.json data/decks/b.json \\
        --opps data/decks/gravy_best_1207.json --games 64 --out /tmp/eval1          # /tmp/eval1.json と .md
    python3 -m train.deck_eval random --cand-dir runs/search/cands --opps data/decks/*.json --games 32 --pairs

- 全部ベクトル化: VecEnv 1 つに全組み合わせを流す。局 i は組 (候補 c, 相手 o) と複製番号 r を持ち、席 0 = 候補、席 1 = 相手に固定
  （`set_deck_assign`）。各局でちょうど `games_per_env`（偶数、既定 2）局を数え、先攻は (種の番号 + 何局目か) の偶奇で交互
  （`set_first_mode("alternate")`）なので、どの組も先攻・後攻が同数。観測は手番の席から見た形なので席の番号そのものは効かない。
- **共通の種**: 種の番号を (相手 o, 複製 r) にする（候補に依らない）。どの 2 つの候補も、同じ相手・同じ種（同じ切り混ぜ・同じ先攻）で
  比べることになる（差の分散が減る。`--pairs` で基準の候補との対比較の差と区間を出す）。デッキが 1 枚違うと切り混ぜの位置が
  1 か所だけ違う並びになる（同じ置換を使うため）。方策のサンプリングの乱数は共通にしていない。
- 得点率は 勝ち 1・負け 0・引き分け (draw_value + 1) / 2。draw_value は学習の引き分けの報酬（零和なら 0 で 0.5 点、`--draw-value -0.3333` の学習なら 1/3 点）。
  区間は Wilson の 95%。順位は経験ベイズの縮小推定（候補の間の真のばらつき τ² = 観測の分散 − 平均の誤差²）。
- 同じ seed・同じ局数・同じスレッド数なら同じ結果（VecEnv は種で決まり、方策の乱数は torch の種で決まる）。
- **相手の重み**（`--opps-meta` のとき。`opp_weights`）: 局数はどの組も同じにし、成績は相手ごとの得点率の重みつき平均
  （層別の平均。標準誤差 = √Σ w²·分散/局数、区間は正規近似）で出す。対比較の差も相手ごとの差の重みつき平均。
  重みが無ければ今までどおり（全局の平均、Wilson の区間）。
- 相手のリストの既定の分け方: `--opps-meta` のとき `--opps-split holdout`（このコマンドは報告の数字を出す最終確認用）。
  探索の途中（train/deck_search.py の第 1・2 段）は train だけを使う。
"""
from __future__ import annotations

import argparse
import glob
import json
import math
import os
import sys
import time

import numpy as np
import torch

from . import decks as D
from .envs import add_cap_args, cap_env_kwargs, cap_spec, make_env
from .evaluate import RANDOM, load_agent, wilson
from .ppo import EnvViews


def _ckpt_args(path):
    if path == RANDOM:
        return {}
    return torch.load(path, map_location="cpu", weights_only=False).get("args", {})


@torch.inference_mode()
def play_decks(policy, cands: list[dict], opps: list[dict], games: int = 16, games_per_env: int = 2, seed: int = 0,
               threads: int = 2, max_decisions: int | None = None, greedy: bool = False, max_steps: int = 1_000_000,
               policy_b=None) -> dict:
    """全組み合わせを対戦させ、1 局 1 行の記録（numpy の列）を返す。policy は Agent か "random"。
    policy_b を渡すと席 1（相手のデッキ）をその方策にする（既定は policy と同じ）。"""
    if games % games_per_env or games_per_env % 2:
        raise ValueError("games は games_per_env の倍数、games_per_env は偶数")
    C, O = len(cands), len(opps)
    R = games // games_per_env
    n = C * O * R
    i = np.arange(n)
    c_of, o_of, r_of = i // (O * R), (i // R) % O, i % R
    env = make_env("gravy", n, threads, seed, **cap_env_kwargs(max_decisions))  # max_decisions は数か cap_spec の dict
    env.set_deck_pool(0, [D.dumps(x) for x in cands])
    env.set_deck_pool(1, [D.dumps(x) for x in opps])
    env.set_deck_assign(0, c_of.astype(np.int32))
    env.set_deck_assign(1, o_of.astype(np.int32))
    env.set_first_mode("alternate")
    env.set_seed_slots((o_of * R + r_of).astype(np.uint64))
    env.reset()
    torch.manual_seed(seed)
    v = EnvViews(env)
    pb = policy if policy_b is None else policy_b
    counted = np.zeros(n, np.int64)
    rows = {k: [] for k in ("env", "ep", "cand", "opp", "rep", "first", "result", "len", "turns", "trunc")}
    acts = np.zeros(n, np.int64)
    rnd = np.zeros(n, np.int64)
    tr_prev = env.truncated_counts().copy()
    step = 0

    def choose(pol):
        if pol == RANDOM:
            return None
        a, _ = pol.act(v.obs.to(pol.device), v.mask.to(pol.device), greedy=greedy)
        return a.cpu().numpy()

    while counted.min() < games_per_env and step < max_steps:
        if policy == RANDOM or pb == RANDOM:
            env.random_actions(rnd, seed * 1_000_003 + step)
        aa = choose(policy)
        aa = rnd if aa is None else aa
        if pb is policy:
            acts[:] = aa
        else:
            ab = choose(pb)
            ab = rnd if ab is None else ab
            acts[:] = np.where(env.seat == 0, aa, ab)
        env.step(acts)
        step += 1
        d = env.done.astype(bool)
        if d.any():
            tr = env.truncated_counts()
            idx = np.flatnonzero(d & (counted < games_per_env))
            if len(idx):
                did = env.deck_id[idx]
                assert (did[:, 0] == c_of[idx]).all() and (did[:, 1] == o_of[idx]).all(), "deck_id が固定と違う"
                rows["env"].append(idx)
                rows["ep"].append(counted[idx].copy())
                rows["cand"].append(did[:, 0].astype(np.int64))
                rows["opp"].append(did[:, 1].astype(np.int64))
                rows["rep"].append(r_of[idx])
                rows["first"].append(env.first[idx].astype(np.int64))
                rows["result"].append(env.result[idx].astype(np.int64))
                rows["len"].append(env.ep_len[idx].astype(np.int64))
                rows["turns"].append(env.last_turns()[idx].astype(np.int64))
                rows["trunc"].append((tr[idx] > tr_prev[idx]).astype(np.int64))
            counted += d
            tr_prev = tr.copy()
    if counted.min() < games_per_env:
        raise RuntimeError(f"{max_steps} 手で終わらない局がある（max_decisions を確かめる）")
    out = {k: np.concatenate(x) if x else np.zeros(0, np.int64) for k, x in rows.items()}
    out["steps"] = step
    return out


def shrink(b: np.ndarray, se: np.ndarray):
    """経験ベイズの縮小: 真のばらつき τ² = max(0, var(b) − mean(se²))。戻り値は (縮小した値, τ², 重み)。"""
    if len(b) < 3:
        return b.copy(), float("nan"), np.ones_like(b)
    mu = float(np.average(b, weights=1 / np.maximum(se**2, 1e-12)))
    tau2 = max(0.0, float(np.var(b, ddof=1) - np.mean(se**2)))
    w = tau2 / (tau2 + se**2) if tau2 > 0 else np.zeros_like(b)
    return mu + w * (b - mu), tau2, w


def _score(res, draw_value: float = 0.0):
    """席 0（候補）から見た得点: 勝ち 1・負け 0・引き分け (draw_value + 1) / 2。
    draw_value は学習の引き分けの報酬（train.run --draw-value）。0（零和）なら引き分けは 0.5、
    −1/3（大会の勝ち点 3・1・0 と同じ重み）なら 1/3 で、学習の目的と同じ物差しになる。"""
    r = np.where(res == 0, float(draw_value), res)
    return (r + 1) / 2


def _stat(s: np.ndarray, r: np.ndarray) -> dict:
    """s は得点、r は候補から見た結果（+1/0/-1）。勝ち・引き分けの数は r から数える（得点の値に依らない）。"""
    n = len(s)
    tot = float(s.sum())
    lo, hi = wilson(tot, n)
    return dict(games=n, score=tot / max(n, 1), ci95=[lo, hi], wins=int((r == 1).sum()), draws=int((r == 0).sum()))


def _wstat(s: np.ndarray, r: np.ndarray, opp: np.ndarray, w: np.ndarray) -> dict:
    """相手ごとの得点率の重みつき平均（層別）。重み 0 の相手と局の無い相手は除き、残りで正規化する。r は候補から見た結果。"""
    n_all = len(s)
    mean, var, wsum = 0.0, 0.0, 0.0
    for o in range(len(w)):
        so = s[opp == o]
        if len(so) == 0 or w[o] <= 0:
            continue
        p = float(so.mean())
        v = max(float(so.var()), 0.25 / len(so))  # 局が少ないときの下限（_stat と同じ考え方）
        mean += w[o] * p
        var += w[o] ** 2 * v / len(so)
        wsum += w[o]
    if wsum <= 0:
        return dict(games=n_all, score=float("nan"), ci95=[float("nan")] * 2, se=float("nan"), wins=0, draws=0)
    mean /= wsum
    se = math.sqrt(var) / wsum
    return dict(games=n_all, score=mean, ci95=[max(0.0, mean - 1.96 * se), min(1.0, mean + 1.96 * se)], se=se,
                wins=int((r == 1).sum()), draws=int((r == 0).sum()), weighted=True)


def summarize(rec: dict, cands: list[dict], opps: list[dict], ref: int | None = None, opp_weights=None,
              draw_value: float = 0.0) -> dict:
    """1 局 1 行の記録から、デッキごとの成績・相手ごとの内訳・先攻後攻・縮小推定の順位・（ref があれば）対比較を作る。
    opp_weights（相手ごとの重み）を渡すと、成績・区間・対比較を相手ごとの重みつき平均にする（モジュールの説明）。
    draw_value は引き分けの数え方（_score）。"""
    res = rec["result"].astype(np.float64)   # 席 0（候補）から見た +1/0/-1
    s = _score(res, draw_value)
    w = None if opp_weights is None else np.asarray(opp_weights, np.float64) / float(np.sum(opp_weights))
    out = {"cands": [], "opps": [D.deck_hash(o) for o in opps], "opp_names": [o.get("name", "") for o in opps]}
    if w is not None:
        out["opp_weights"] = w.tolist()
    for c in range(len(cands)):
        m = rec["cand"] == c
        if w is None:
            st = _stat(s[m], res[m])
        else:
            st = _wstat(s[m], res[m], rec["opp"][m], w)
            st["score_unweighted"] = float(s[m].mean()) if m.any() else float("nan")
        st["name"] = cands[c].get("name", "")
        st["hash"] = D.deck_hash(cands[c])
        if w is None:
            st["first"] = _stat(s[m & (rec["first"] == 0)], res[m & (rec["first"] == 0)])
            st["second"] = _stat(s[m & (rec["first"] == 1)], res[m & (rec["first"] == 1)])
        else:
            for nm, f in (("first", 0), ("second", 1)):
                mm = m & (rec["first"] == f)
                st[nm] = _wstat(s[mm], res[mm], rec["opp"][mm], w)
        st["by_opp"] = [_stat(s[m & (rec["opp"] == o)], res[m & (rec["opp"] == o)]) for o in range(len(opps))]
        st["avg_turns"] = float(rec["turns"][m].mean()) if m.any() else float("nan")
        st["avg_len"] = float(rec["len"][m].mean()) if m.any() else float("nan")
        st["trunc_rate"] = float(rec["trunc"][m].mean()) if m.any() else float("nan")
        out["cands"].append(st)
    b = np.array([x["score"] for x in out["cands"]])
    if w is None:
        se = np.array([math.sqrt(max(x["score"] * (1 - x["score"]), 0.25 / max(x["games"], 1)) / max(x["games"], 1))
                       for x in out["cands"]])
    else:
        se = np.array([x["se"] for x in out["cands"]])
    sh, tau2, sw = shrink(b, se)
    for k, x in enumerate(out["cands"]):
        x["se"] = float(se[k])
        x["shrunk"] = float(sh[k])
        x["shrink_weight"] = float(sw[k])
    out["tau2"] = tau2
    out["rank"] = [int(k) for k in np.argsort(-sh, kind="stable")]
    # 先攻の席から見た得点（引き分けは先攻・後攻とも同じ点なので、1 − s ではなく結果の符号を返してから数える）
    out["seat_first_score"] = (float(_score(np.where(rec["first"] == 0, res, -res), draw_value).mean()) if len(s)
                               else float("nan"))
    out["games"] = int(len(s))
    if ref is not None:
        out["pairs_ref"] = ref
        out["pairs"] = paired(rec, ref, len(cands), w, draw_value)
    return out


def paired(rec: dict, ref: int, n_cands: int, opp_weights=None, draw_value: float = 0.0) -> list[dict]:
    """基準の候補 ref との対比較: 同じ (相手, 複製, 何局目か) の局どうしの得点の差の平均と 95% 区間（対の標準誤差）。
    opp_weights を渡すと、相手ごとの差の平均の重みつき平均（標準誤差は √Σ w²·分散/対の数）。"""
    s = _score(rec["result"].astype(np.float64), draw_value)
    key = rec["opp"] * 1_000_000_007 + rec["rep"] * 1009 + rec["ep"]
    base = {}
    m = rec["cand"] == ref
    for k_, v_ in zip(key[m], s[m]):
        base[int(k_)] = v_
    w = None if opp_weights is None else np.asarray(opp_weights, np.float64) / float(np.sum(opp_weights))
    out = []
    for c in range(n_cands):
        m = rec["cand"] == c
        pairs = [(v_ - base[int(k_)], int(o_)) for k_, v_, o_ in zip(key[m], s[m], rec["opp"][m]) if int(k_) in base]
        dd = np.array([x for x, _ in pairs])
        n = len(dd)
        if w is None:
            mean = float(dd.mean()) if n else float("nan")
            se = float(dd.std(ddof=1) / math.sqrt(n)) if n > 1 else float("nan")
        else:
            oo = np.array([o for _, o in pairs], np.int64)
            mean, var, ws = 0.0, 0.0, 0.0
            for o in range(len(w)):
                d_o = dd[oo == o] if n else dd
                if len(d_o) == 0 or w[o] <= 0:
                    continue
                mean += w[o] * float(d_o.mean())
                var += w[o] ** 2 * (float(d_o.var(ddof=1)) if len(d_o) > 1 else 1.0) / len(d_o)
                ws += w[o]
            mean = mean / ws if ws > 0 else float("nan")
            se = math.sqrt(var) / ws if ws > 0 else float("nan")
        lo, hi = mean - 1.96 * se, mean + 1.96 * se
        verdict = "基準" if c == ref else ("差なし" if lo <= 0 <= hi else ("良い" if lo > 0 else "悪い"))
        out.append(dict(n=n, diff=mean, se=se, ci95=[lo, hi], verdict=verdict))
    return out


def to_markdown(sm: dict, title: str = "デッキ評価") -> str:
    pc = lambda v: f"{100 * v:.1f}"  # noqa: E731
    L = [f"# {title}", "", f"局数 {sm['games']}、候補 {len(sm['cands'])}、相手 {len(sm['opps'])}。"
         f"先攻の得点率 {pc(sm['seat_first_score'])}%。縮小の τ² = {sm['tau2']:.5f}。"
         + ("得点率・区間・対比較は相手の重みつき平均（層別、区間は正規近似）。" if "opp_weights" in sm else "")
         + (f"相手: {sm['opps_meta']} の {sm['opps_split']}。" if "opps_meta" in sm else "")
         + (f"引き分けは {(sm['draw_value'] + 1) / 2:.3f} 点（学習の引き分けの報酬 {sm['draw_value']:+.4f} と同じ重み。勝ち 1・負け 0）。"
            if sm.get("draw_value") else ""), "",
         "| 順位 | 候補 | 得点率 % [95%] | 縮小 % | 先攻 % | 後攻 % | 局 | 平均ラウンド | 打ち切り % |", "|---|---|---|---|---|---|---|---|---|"]
    for r, k in enumerate(sm["rank"]):
        x = sm["cands"][k]
        L.append(f"| {r + 1} | {k}: {x['name'] or x['hash']} | {pc(x['score'])} [{pc(x['ci95'][0])}, {pc(x['ci95'][1])}] | "
                 f"{pc(x['shrunk'])} | {pc(x['first']['score'])} | {pc(x['second']['score'])} | {x['games']} | "
                 f"{x['avg_turns']:.1f} | {pc(x['trunc_rate'])} |")
    if len(sm["opps"]) > 1:
        L += ["", "## 相手ごとの得点率 %", "", "| 候補 | " + " | ".join(f"相手 {o}: {n or h}" for o, (n, h) in
                                                         enumerate(zip(sm["opp_names"], sm["opps"]))) + " |",
              "|---|" + "---|" * len(sm["opps"])]
        for k in sm["rank"]:
            x = sm["cands"][k]
            L.append(f"| {k} | " + " | ".join(f"{pc(b['score'])} ({b['games']})" for b in x["by_opp"]) + " |")
    if "pairs" in sm:
        L += ["", f"## 対比較（基準 = 候補 {sm['pairs_ref']}。同じ相手・同じ種の局どうしの差）", "",
              "| 候補 | 差 %pt [95%] | 対の数 | 判定 |", "|---|---|---|---|"]
        for k, p in enumerate(sm["pairs"]):
            L.append(f"| {k}: {sm['cands'][k]['name'] or sm['cands'][k]['hash']} | {100 * p['diff']:+.1f} "
                     f"[{100 * p['ci95'][0]:+.1f}, {100 * p['ci95'][1]:+.1f}] | {p['n']} | {p['verdict']} |")
    return "\n".join(L) + "\n"


def evaluate(policy, cands, opps, games=16, seed=0, threads=2, max_decisions=None, ref=None, games_per_env=2,
             greedy=False, opp_weights=None) -> dict:
    t0 = time.perf_counter()
    rec = play_decks(policy, cands, opps, games, games_per_env, seed, threads, max_decisions, greedy)
    # 引き分けの数え方は学習と同じにする（max_decisions が cap_spec の dict のとき、その draw_value）
    dv = float(max_decisions.get("draw_value") or 0.0) if isinstance(max_decisions, dict) else 0.0
    sm = summarize(rec, cands, opps, ref, opp_weights, dv)
    sm["draw_value"] = dv
    sm["seconds"] = time.perf_counter() - t0
    sm["steps"] = int(rec["steps"])
    sm["seed"] = seed
    return sm


def load_decks(paths=None, dirs=None) -> list[dict]:
    out = []
    for p in paths or []:
        x = D.load(p)
        x["name"] = x.get("name") or os.path.basename(p)
        out.append(x)
    for d in dirs or []:
        for p in sorted(glob.glob(os.path.join(d, "*.json"))):
            x = D.load(p)
            x["name"] = x.get("name") or os.path.basename(p)
            out.append(x)
    return out


def main(argv=None):
    ap = argparse.ArgumentParser(description="候補デッキ × 相手デッキの評価（両席とも同じ方策）")
    ap.add_argument("policy", help='チェックポイントか "random"')
    ap.add_argument("--cands", nargs="*", default=[])
    ap.add_argument("--cand-dir", nargs="*", default=[])
    ap.add_argument("--opps", nargs="*", default=[])
    ap.add_argument("--opp-dir", nargs="*", default=[])
    ap.add_argument("--opps-meta", default=None,
                    help="相手のリストのメタファイル（例 data/decks_meta/mirror_1207.json）。--opps-split の側を重みつきで測る")
    ap.add_argument("--opps-split", choices=["train", "holdout", "all"], default="holdout",
                    help="--opps-meta のどの側か（既定 holdout = 最終確認・報告の数字。探索の途中は train）")
    ap.add_argument("--games", type=int, default=32, help="組 (候補, 相手) ごとの局数（games-per-env の倍数）")
    ap.add_argument("--games-per-env", type=int, default=2)
    ap.add_argument("--pairs", action="store_true", help="基準（--ref、既定は最初の候補）との対比較を出す")
    ap.add_argument("--ref", type=int, default=0)
    ap.add_argument("--seed", type=int, default=12345)
    ap.add_argument("--threads", type=int, default=2)
    ap.add_argument("--torch-threads", type=int, default=2)
    ap.add_argument("--device", default="cpu", help="方策の推論の場所: cpu（既定）・cuda・auto（GPU があれば使う）。同じ seed でも device を変えると対局は変わる")
    ap.add_argument("--draw-value", type=float, default=None,
                    help="引き分けの数え方（勝ち 1・負け 0・引き分け (値+1)/2）。既定はチェックポイントの学習の値（零和なら 0 = 0.5 点）")
    ap.add_argument("--max-decisions", type=int, default=None)
    add_cap_args(ap)
    ap.add_argument("--greedy", action="store_true")
    ap.add_argument("--out", default=None, help="出力の接頭辞（.json と .md）。無ければ Markdown を標準出力へ")
    a = ap.parse_args(argv)
    torch.set_num_threads(a.torch_threads)
    from .deck_dist import check_opps, load_opps_meta

    cands = load_decks(a.cands, a.cand_dir)
    opp_w = None
    if a.opps_meta:
        if a.opps or a.opp_dir:
            raise SystemExit("--opps-meta と --opps / --opp-dir は同時に使えない")
        opps, opp_w = load_opps_meta(a.opps_meta, a.opps_split)
    else:
        opps = load_decks(a.opps, a.opp_dir) or [D.load(D.DEFAULT_DECK)]
    if not cands:
        raise SystemExit("候補デッキが無い（--cands / --cand-dir）")
    db = D.CardDB.load()
    for x in cands:
        D.check(x, db)
    check_opps(opps, db)
    pol = RANDOM if a.policy == RANDOM else load_agent(a.policy, a.device)
    # 打ち切りの取り決めはチェックポイントの学習と同じ（引数で明示した分だけ変える）
    maxd = cap_spec(_ckpt_args(a.policy), a.max_decisions, a.max_rounds, a.cap_win, a.draw_value)
    sm = evaluate(pol, cands, opps, a.games, a.seed, a.threads, maxd, a.ref if a.pairs else None, a.games_per_env, a.greedy,
                  opp_w)
    if a.opps_meta:
        sm["opps_meta"], sm["opps_split"] = a.opps_meta, a.opps_split
    sm["policy"] = a.policy
    sm["cap"] = maxd
    md = to_markdown(sm, f"デッキ評価（{os.path.basename(a.policy)}、seed {a.seed}）")
    if a.out:
        os.makedirs(os.path.dirname(os.path.abspath(a.out)), exist_ok=True)
        json.dump(sm, open(a.out + ".json", "w"), ensure_ascii=False, indent=1)
        open(a.out + ".md", "w").write(md)
        print(f"{a.out}.json / .md（{sm['games']} 局、{sm['seconds']:.1f} 秒）", file=sys.stderr)
    else:
        print(md)


if __name__ == "__main__":
    main()
