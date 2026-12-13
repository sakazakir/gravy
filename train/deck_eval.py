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
- 勝ち 1・引き分け 0.5 の得点率。区間は Wilson の 95%。順位は経験ベイズの縮小推定（候補の間の真のばらつき τ² = 観測の分散 − 平均の誤差²）。
- 同じ seed・同じ局数・同じスレッド数なら同じ結果（VecEnv は種で決まり、方策の乱数は torch の種で決まる）。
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
from .envs import make_env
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
    env = make_env("gravy", n, threads, seed, max_decisions=max_decisions)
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


def _score(res):
    return (res + 1) / 2  # 席 0（候補）から見た 勝 1・分 0.5・負 0


def _stat(s: np.ndarray) -> dict:
    n = len(s)
    tot = float(s.sum())
    lo, hi = wilson(tot, n)
    return dict(games=n, score=tot / max(n, 1), ci95=[lo, hi], wins=int((s == 1).sum()), draws=int((s == 0.5).sum()))


def summarize(rec: dict, cands: list[dict], opps: list[dict], ref: int | None = None) -> dict:
    """1 局 1 行の記録から、デッキごとの成績・相手ごとの内訳・先攻後攻・縮小推定の順位・（ref があれば）対比較を作る。"""
    s = _score(rec["result"].astype(np.float64))
    out = {"cands": [], "opps": [D.deck_hash(o) for o in opps], "opp_names": [o.get("name", "") for o in opps]}
    for c in range(len(cands)):
        m = rec["cand"] == c
        st = _stat(s[m])
        st["name"] = cands[c].get("name", "")
        st["hash"] = D.deck_hash(cands[c])
        st["first"] = _stat(s[m & (rec["first"] == 0)])
        st["second"] = _stat(s[m & (rec["first"] == 1)])
        st["by_opp"] = [_stat(s[m & (rec["opp"] == o)]) for o in range(len(opps))]
        st["avg_turns"] = float(rec["turns"][m].mean()) if m.any() else float("nan")
        st["avg_len"] = float(rec["len"][m].mean()) if m.any() else float("nan")
        st["trunc_rate"] = float(rec["trunc"][m].mean()) if m.any() else float("nan")
        out["cands"].append(st)
    b = np.array([x["score"] for x in out["cands"]])
    se = np.array([math.sqrt(max(x["score"] * (1 - x["score"]), 0.25 / max(x["games"], 1)) / max(x["games"], 1))
                   for x in out["cands"]])
    sh, tau2, w = shrink(b, se)
    for k, x in enumerate(out["cands"]):
        x["se"] = float(se[k])
        x["shrunk"] = float(sh[k])
        x["shrink_weight"] = float(w[k])
    out["tau2"] = tau2
    out["rank"] = [int(k) for k in np.argsort(-sh, kind="stable")]
    out["seat_first_score"] = float(np.where(rec["first"] == 0, s, 1 - s).mean()) if len(s) else float("nan")
    out["games"] = int(len(s))
    if ref is not None:
        out["pairs_ref"] = ref
        out["pairs"] = paired(rec, ref, len(cands))
    return out


def paired(rec: dict, ref: int, n_cands: int) -> list[dict]:
    """基準の候補 ref との対比較: 同じ (相手, 複製, 何局目か) の局どうしの得点の差の平均と 95% 区間（対の標準誤差）。"""
    s = _score(rec["result"].astype(np.float64))
    key = rec["opp"] * 1_000_000_007 + rec["rep"] * 1009 + rec["ep"]
    base = {}
    m = rec["cand"] == ref
    for k_, v_ in zip(key[m], s[m]):
        base[int(k_)] = v_
    out = []
    for c in range(n_cands):
        m = rec["cand"] == c
        dd = np.array([v_ - base[int(k_)] for k_, v_ in zip(key[m], s[m]) if int(k_) in base])
        n = len(dd)
        mean = float(dd.mean()) if n else float("nan")
        se = float(dd.std(ddof=1) / math.sqrt(n)) if n > 1 else float("nan")
        lo, hi = mean - 1.96 * se, mean + 1.96 * se
        verdict = "基準" if c == ref else ("差なし" if lo <= 0 <= hi else ("良い" if lo > 0 else "悪い"))
        out.append(dict(n=n, diff=mean, se=se, ci95=[lo, hi], verdict=verdict))
    return out


def to_markdown(sm: dict, title: str = "デッキ評価") -> str:
    pc = lambda v: f"{100 * v:.1f}"  # noqa: E731
    L = [f"# {title}", "", f"局数 {sm['games']}、候補 {len(sm['cands'])}、相手 {len(sm['opps'])}。"
         f"先攻の得点率 {pc(sm['seat_first_score'])}%。縮小の τ² = {sm['tau2']:.5f}。", "",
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
             greedy=False) -> dict:
    t0 = time.perf_counter()
    rec = play_decks(policy, cands, opps, games, games_per_env, seed, threads, max_decisions, greedy)
    sm = summarize(rec, cands, opps, ref)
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
    ap.add_argument("--games", type=int, default=32, help="組 (候補, 相手) ごとの局数（games-per-env の倍数）")
    ap.add_argument("--games-per-env", type=int, default=2)
    ap.add_argument("--pairs", action="store_true", help="基準（--ref、既定は最初の候補）との対比較を出す")
    ap.add_argument("--ref", type=int, default=0)
    ap.add_argument("--seed", type=int, default=12345)
    ap.add_argument("--threads", type=int, default=2)
    ap.add_argument("--torch-threads", type=int, default=2)
    ap.add_argument("--max-decisions", type=int, default=None)
    ap.add_argument("--greedy", action="store_true")
    ap.add_argument("--out", default=None, help="出力の接頭辞（.json と .md）。無ければ Markdown を標準出力へ")
    a = ap.parse_args(argv)
    torch.set_num_threads(a.torch_threads)
    cands = load_decks(a.cands, a.cand_dir)
    opps = load_decks(a.opps, a.opp_dir) or [D.load(D.DEFAULT_DECK)]
    if not cands:
        raise SystemExit("候補デッキが無い（--cands / --cand-dir）")
    db = D.CardDB.load()
    for x in cands + opps:
        D.check(x, db)
    pol = RANDOM if a.policy == RANDOM else load_agent(a.policy)
    maxd = a.max_decisions or _ckpt_args(a.policy).get("max_decisions")
    sm = evaluate(pol, cands, opps, a.games, a.seed, a.threads, maxd, a.ref if a.pairs else None, a.games_per_env, a.greedy)
    sm["policy"] = a.policy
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
