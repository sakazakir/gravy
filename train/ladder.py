"""チェックポイント同士の対戦で、学習量に対する強さ（Elo）を測る。学習の機械とは別の場所で回す（学習に影響しない）。

    python3 -m train.ladder match A.pt B.pt --out DIR            # A 対 B を打ち、DIR/m_<A>_<B>_s<seed>.json に 1 局 1 行の生の結果
    python3 -m train.ladder fit DIR --out DIR/curve.json         # DIR の全対戦から Elo（Bradley-Terry）と区間

測り方（第三者レビュー /mnt/project-files/gravy/reviews/2026-12-14_strength_metric_review.md の勧める形。変えたら数字の意味が変わる）:
- **相手**: 同じ学習の、別の反復のチェックポイント。辺は各チェックポイントから 1・2・4・8 個前と、固定のアンカー（最初の 1 つと
  真ん中あたりの 1 つ）。隣だけの梯子は後半の伸びを潰し、離れた相手だけだと 0.99 に張り付くので、飛び飛びの辺を全部まとめて
  Bradley-Terry で 1 本の Elo に直す（最初のチェックポイント = 0）。学習中に出る数字（過去の自分への得点率・入れ替えデッキ側の
  得点率・無作為への勝率）は縦軸に使わない。
- **デッキ**: 両席とも人間のミラー用リストの最終確認用の側（holdout）から、メタの重みで別々に引く。学習用の側と同じ中身のリストは除く。
  この数字は報告用で、学習・探索の判断には使わない（holdout を選ぶ基準にしない）。`--split train` は最後に過学習を 1 回確かめる用。
- **配牌**: 辺ごとに新しい種（デッキの組も切り混ぜも辺ごとに別。同じ標本を使い回さない）。K 組のデッキ × 先攻を入れ替えた 2 配牌。
  各配牌で A と B を入れ替えて 2 局打つ（同じデッキの割り当て・同じ種・同じ先攻）ので、デッキの差と配牌の差は打ち消える。
- **手の選び方**: 学習で実際に打っているのと同じく方策の分布から引く（温度 1）。`--greedy` は最後の参考値だけ。
- **得点**: 勝ち 1・引き分け（判断数の上限での打ち切りを含む）0.5。標準誤差と Elo の区間は配牌（2 局の平均）を単位にする
  （ブートストラップで全部の辺を引き直して当てはめ直す）。打ち切りの割合を辺ごとに出す。
- **確かめること**: 推移性の残差（辺ごとに、当てはめた Elo から予測した得点率と実際の差。`fit` の z）と、最後のチェックポイントの
  全世代への得点率が古いほど高いか（`mono`。崩れていたら循環）。
- 生の結果（1 局 1 行: 組、A の席、先攻、結果、判断数、ターン数、打ち切り）と、デッキの組・種・エンジンの版・チェックポイントの反復を
  JSON に残す（測り方を変えても集計し直せる）。
"""
from __future__ import annotations

import argparse
import glob
import json
import math
import os
import re
import sys
import time

import numpy as np
import torch

from . import decks as D
from .envs import add_cap_args, make_env
from .evaluate import RANDOM, load_agent
from .ppo import EnvViews

ELO = 400.0 / math.log(10.0)


def deck_pairs(meta: str, k: int, deck_seed: int, split: str = "holdout"):
    """(リストの列, c_idx (k,), o_idx (k,), 名前の列, 除いたリストの名前)。両席を重みどおりに別々に引く。
    holdout のうち学習用の側と同じ中身のリストは除く（学習で相手に使ったリストそのものになるため）。"""
    from .deck_dist import load_opps_meta

    if split not in ("holdout", "train"):
        raise ValueError("split は holdout（報告用の既定）か train（過学習の確認）")
    opps, w = load_opps_meta(meta, split)
    dropped = []
    if split == "holdout":
        train, _ = load_opps_meta(meta, "train")
        tk = {D.key(x) for x in train}
        keep = [i for i, x in enumerate(opps) if D.key(x) not in tk]
        dropped = [opps[i]["name"] for i in range(len(opps)) if i not in keep]
        opps, w = [opps[i] for i in keep], [w[i] for i in keep]
    w = np.asarray(w, dtype=np.float64)
    w = w / w.sum()
    rng = np.random.default_rng(deck_seed)
    c = rng.choice(len(opps), size=k, p=w)
    o = rng.choice(len(opps), size=k, p=w)
    names = [x.get("name") or str(i) for i, x in enumerate(opps)]
    return opps, c.astype(np.int64), o.astype(np.int64), names, dropped


@torch.inference_mode()
def play_ab(pol_a, pol_b, decks: list[dict], c_idx: np.ndarray, o_idx: np.ndarray, seed: int = 0, threads: int = 2,
            max_decisions: int | None = None, greedy: bool = False, max_steps: int = 1_000_000, cap: dict | None = None) -> dict:
    """K 組 × 4 局。局 i（0..K-1）は A が席 0（デッキ c_i）、局 K+i は A が席 1（デッキ o_i）。種は組 i のもの。
    数え終わった局は無作為の手で流す（方策を呼ばない）。戻り値は 1 局 1 行の列。cap は打ち切りの取り決め（norm_cap の形）。"""
    K = len(c_idx)
    n, G = 2 * K, 2
    ckw = norm_cap(cap, max_decisions)
    env = make_env("gravy", n, threads, seed, **ckw)
    pool = [D.dumps(x) for x in decks]
    env.set_deck_pool(0, pool)
    env.set_deck_pool(1, pool)
    ci, oi = np.concatenate([c_idx, c_idx]), np.concatenate([o_idx, o_idx])
    env.set_deck_assign(0, ci.astype(np.int32))
    env.set_deck_assign(1, oi.astype(np.int32))
    env.set_first_mode("alternate")
    env.set_seed_slots(np.concatenate([np.arange(K), np.arange(K)]).astype(np.uint64))
    env.reset()
    torch.manual_seed(seed)
    v = EnvViews(env)
    a_seat = np.concatenate([np.zeros(K), np.ones(K)]).astype(np.uint8)
    pair = np.concatenate([np.arange(K), np.arange(K)])
    counted = np.zeros(n, np.int64)
    rows = {k: [] for k in ("env", "ep", "pair", "a_seat", "first", "result", "len", "turns", "trunc")}
    acts = np.zeros(n, np.int64)
    rnd = np.zeros(n, np.int64)
    tr_prev = env.truncated_counts().copy()
    step = 0
    calls = 0
    while counted.min() < G and step < max_steps:
        active = counted < G
        env.random_actions(rnd, seed * 1_000_003 + step)
        acts[:] = rnd
        a_turn = env.seat == a_seat
        for pol, m in ((pol_a, active & a_turn), (pol_b, active & ~a_turn)):
            if pol == RANDOM:
                continue
            idx = np.flatnonzero(m)
            if len(idx):
                ti = torch.from_numpy(idx)
                a, _ = pol.act(v.obs[ti].to(pol.device), v.mask[ti].to(pol.device), greedy=greedy)
                acts[idx] = a.cpu().numpy()
                calls += len(idx)
        env.step(acts)
        step += 1
        d = env.done.astype(bool)
        if d.any():
            tr = env.truncated_counts()
            idx = np.flatnonzero(d & active)
            if len(idx):
                did = env.deck_id[idx]
                assert (did[:, 0] == ci[idx]).all() and (did[:, 1] == oi[idx]).all(), "deck_id が固定と違う"
                rows["env"].append(idx)
                rows["ep"].append(counted[idx].copy())
                rows["pair"].append(pair[idx])
                rows["a_seat"].append(a_seat[idx].astype(np.int64))
                rows["first"].append(env.first[idx].astype(np.int64))
                rows["result"].append(env.result[idx].astype(np.int64))
                rows["len"].append(env.ep_len[idx].astype(np.int64))
                rows["turns"].append(env.last_turns()[idx].astype(np.int64))
                rows["trunc"].append((tr[idx] > tr_prev[idx]).astype(np.int64))
            counted += d & active
            tr_prev = tr.copy()
    if counted.min() < G:
        raise RuntimeError(f"{max_steps} 手で終わらない局がある（max_decisions を確かめる）")
    out = {k: np.concatenate(x) if x else np.zeros(0, np.int64) for k, x in rows.items()}
    out["steps"] = step
    out["policy_calls"] = calls
    return out


def score_a(rows: dict) -> np.ndarray:
    """1 局ごとの A の得点（1・0.5・0）。result は席 0 から見た +1/0/-1。"""
    r = np.asarray(rows["result"], dtype=np.float64)
    ra = np.where(np.asarray(rows["a_seat"]) == 0, r, -r)
    return (ra + 1) / 2


def summarize(rows: dict, k: int) -> dict:
    """配牌 = (組, 何局目)。各配牌は A/B を入れ替えた 2 局。標準誤差は配牌の平均を単位にする。"""
    s = score_a(rows)
    pair, ep = np.asarray(rows["pair"]), np.asarray(rows["ep"])
    g = int(ep.max()) + 1 if len(ep) else 0
    deal = pair * g + ep
    dm = np.array([s[deal == i].mean() for i in range(k * g)])
    n = len(s)
    a_seat, first = np.asarray(rows["a_seat"]), np.asarray(rows["first"])
    return dict(games=int(n), deals=int(len(dm)), score=float(s.mean()), wins=int((s == 1).sum()), draws=int((s == 0.5).sum()),
                losses=int((s == 0).sum()), se=float(dm.std(ddof=1) / math.sqrt(len(dm))) if len(dm) > 1 else float("nan"),
                se_naive=float(s.std(ddof=1) / math.sqrt(n)) if n > 1 else float("nan"),
                deal_means=[float(x) for x in dm], avg_len=float(np.mean(rows["len"])), avg_turns=float(np.mean(rows["turns"])),
                trunc=int(np.sum(rows["trunc"])), trunc_rate=float(np.mean(rows["trunc"])),
                score_a_seat0=float(s[a_seat == 0].mean()), score_a_seat1=float(s[a_seat == 1].mean()),
                score_a_first=float(s[first == a_seat].mean()), score_a_second=float(s[first != a_seat].mean()))


def tag(path: str) -> str:
    """チェックポイントの名前（ckpt_001000.pt → it001000。それ以外はファイル名）。"""
    if path == RANDOM:
        return RANDOM
    m = re.search(r"ckpt_(\d+)\.pt$", path)
    return f"it{int(m.group(1)):06d}" if m else os.path.splitext(os.path.basename(path))[0]


_ITER_CACHE: dict = {}


def ckpt_iter(path: str) -> int | None:
    """チェックポイントの反復の番号。重いファイルを辺ごとに読み直さないよう、(パス, 更新時刻, 大きさ) で覚える。"""
    if path == RANDOM:
        return None
    st = os.stat(path)
    key = (os.path.abspath(path), st.st_mtime_ns, st.st_size)
    if key not in _ITER_CACHE:
        _ITER_CACHE[key] = int(torch.load(path, map_location="cpu", weights_only=False).get("iter", -1))
    return _ITER_CACHE[key]


def edge_seed(a_iter, b_iter, rep: int = 0) -> int:
    """辺ごとの種（デッキの組と切り混ぜ）。同じ辺をもう一度測るときは rep を変える。"""
    return int((int(a_iter or 0) * 1_000_003 + int(b_iter or 0) * 9_176 + rep * 7_919 + 12_345) % 2_000_000_011)


def engine_commit() -> str:
    import subprocess

    try:
        return subprocess.run(["git", "rev-parse", "--short", "HEAD"], cwd=os.path.dirname(os.path.abspath(__file__)),
                              capture_output=True, text=True, timeout=10).stdout.strip()
    except Exception:   # noqa: BLE001
        return ""


NO_CAP = dict(max_decisions=None, max_rounds=0, life_win=False)
# 学習と同じ取り決め（2026-12-14 から）: 50 ラウンドで打ち切り、ライフの多い席の勝ち。判断の数の上限は安全のためだけ
DEFAULT_CAP = dict(max_decisions=6000, max_rounds=50, life_win=True)


def norm_cap(cap: dict | None, max_decisions: int | None = None) -> dict:
    """打ち切りの取り決めを {max_decisions, max_rounds, life_win} の形に揃える（None は上限なし・引き分け = 昔の形）。"""
    c = dict(NO_CAP)
    c.update({k: v for k, v in (cap or {}).items() if k in NO_CAP})
    if max_decisions:
        c["max_decisions"] = int(max_decisions)
    c["max_rounds"] = int(c["max_rounds"] or 0)
    c["life_win"] = bool(c["life_win"])
    return c


def cap_tag(cap: dict | None) -> str:
    """結果のファイル名に付ける取り決めの印。判断の数の上限は、既定（ラウンドの上限つきなら 6000、無ければ env の既定）と違うときだけ付ける。"""
    c = norm_cap(cap)
    t = (f"_R{c['max_rounds']}" if c["max_rounds"] else "") + ("L" if c["life_win"] else "")
    d = c["max_decisions"]
    if d and not (c["max_rounds"] and int(d) == DEFAULT_CAP["max_decisions"]):
        t += f"_D{int(d)}"
    return t


def match_path(out: str, a: str, b: str, split: str, rep: int = 0, greedy: bool = False, cap: dict | None = None) -> str:
    return os.path.join(out, f"m_{tag(a)}_{tag(b)}_{split}_r{rep}{'_greedy' if greedy else ''}{cap_tag(cap)}.json")


def run_match(a: str, b: str, out: str, meta: str, k: int = 128, rep: int = 0, threads: int = 2, max_decisions: int | None = None,
              greedy: bool = False, agents: dict | None = None, split: str = "holdout", cap: dict | None = None) -> dict:
    """A 対 B を打って JSON を書く（既にあれば読むだけ）。agents は読み込んだ方策の使い回し用。"""
    os.makedirs(out, exist_ok=True)
    cap = norm_cap(cap, max_decisions)
    path = match_path(out, a, b, split, rep, greedy, cap)
    if os.path.exists(path):
        with open(path) as f:
            return json.load(f)
    agents = agents if agents is not None else {}
    for p in (a, b):
        if p != RANDOM and p not in agents:
            agents[p] = load_agent(p)
    ia, ib = ckpt_iter(a), ckpt_iter(b)
    seed = edge_seed(ia, ib, rep)
    decks, c_idx, o_idx, names, dropped = deck_pairs(meta, k, seed, split)
    t0 = time.time()
    rows = play_ab(agents.get(a, RANDOM), agents.get(b, RANDOM), decks, c_idx, o_idx, seed, threads, None, greedy, cap=cap)
    sm = summarize(rows, k)
    rec = dict(a=tag(a), b=tag(b), a_iter=ia, b_iter=ib, a_path=a, b_path=b, rep=rep, seed=seed, k=k, greedy=greedy, meta=meta,
               split=split, dropped_lists=dropped, n_lists=len(decks), engine_commit=engine_commit(), max_decisions=cap["max_decisions"], cap=cap,
               sec=round(time.time() - t0, 1), steps=int(rows["steps"]), policy_calls=int(rows["policy_calls"]),
               pairs=[[names[int(c)], names[int(o)]] for c, o in zip(c_idx, o_idx)], **sm,
               rows={kk: [int(x) for x in vv] for kk, vv in rows.items() if isinstance(vv, np.ndarray)})
    tmp = path + ".tmp"
    with open(tmp, "w") as f:
        json.dump(rec, f)
    os.replace(tmp, path)
    return rec


def schedule(iters: list[int], offsets=(1, 2, 4, 8), anchors=()) -> list[tuple[int, int]]:
    """既定の辺: 各チェックポイントを 1・2・4・8 個前と、固定のアンカー（あれば）と。新しい方を A にする。"""
    its = sorted(iters)
    out = []
    for i, x in enumerate(its):
        for d in offsets:
            if i - d >= 0:
                out.append((x, its[i - d]))
        for an in anchors:
            if an in its and an != x:
                e = (max(x, an), min(x, an))
                if e not in out:
                    out.append(e)
    seen, uniq = set(), []
    for e in out:
        if e not in seen:
            seen.add(e)
            uniq.append(e)
    return uniq


# ---------------------------------------------------------------- Elo（Bradley-Terry）

def fit_bt(n_players: int, games: list[tuple[int, int, float, float]], ridge: float = 1e-3, iters: int = 200) -> np.ndarray:
    """games = [(i, j, i の得点の合計, 局数)]。強さ d（自然対数の単位、平均 0）を最尤で（引き分けは半分の勝ち）。
    ridge は弱い事前（全勝・全敗の組で発散しないため。Elo で数点の影響）。ニュートン法。"""
    d = np.zeros(n_players)
    for _ in range(iters):
        g = -ridge * d
        h = np.eye(n_players) * ridge
        for i, j, s, n in games:
            p = 1.0 / (1.0 + math.exp(-(d[i] - d[j])))
            g[i] += s - n * p
            g[j] -= s - n * p
            w = n * p * (1 - p)
            h[i, i] += w
            h[j, j] += w
            h[i, j] -= w
            h[j, i] -= w
        step = np.linalg.solve(h, g)
        d = d + step
        if np.abs(step).max() < 1e-10:
            break
    return d - d.mean()


def load_matches(dir_: str, greedy: bool = False, split: str = "holdout", cap: dict | None = None) -> list[dict]:
    """同じ条件（greedy・split・打ち切りの取り決め）の対戦だけ読む（取り決めの違う結果を 1 つの Elo に混ぜない）。"""
    out = []
    def key(c):
        c = norm_cap(c)
        return c["max_rounds"], c["life_win"]

    want = key(cap)
    for p in sorted(glob.glob(os.path.join(dir_, "m_*.json"))):
        with open(p) as f:
            m = json.load(f)
        if bool(m.get("greedy")) == greedy and m.get("split", "holdout") == split and key(m.get("cap")) == want:
            out.append(m)
    return out


def fit(matches: list[dict], boot: int = 200, seed: int = 0, anchor: str | None = None) -> dict:
    """全部の辺から Elo。区間は辺ごとに配牌（2 局の平均）を引き直すブートストラップの 2.5〜97.5%。anchor の Elo を 0 に置く
    （既定は名前順の最初 = いちばん古いチェックポイント）。辺ごとに、予測した得点率と実際の差（z = 差 / SE）も返す。"""
    names = sorted({m["a"] for m in matches} | {m["b"] for m in matches})
    ix = {n: i for i, n in enumerate(names)}
    anchor = anchor if anchor in ix else names[0]

    def games_of(pick=None):
        g = []
        for t, m in enumerate(matches):
            dm = np.asarray(m["deal_means"])
            per = m["games"] / len(dm)
            sel = dm if pick is None else dm[pick[t]]
            g.append((ix[m["a"]], ix[m["b"]], float(sel.sum() * per), float(len(sel) * per)))
        return g

    d = fit_bt(len(names), games_of())
    elo = (d - d[ix[anchor]]) * ELO
    rng = np.random.default_rng(seed)
    bs = []
    for _ in range(boot):
        pick = [rng.integers(0, len(m["deal_means"]), size=len(m["deal_means"])) for m in matches]
        db = fit_bt(len(names), games_of(pick))
        bs.append((db - db[ix[anchor]]) * ELO)
    bs = np.array(bs) if bs else np.zeros((0, len(names)))
    lo = np.percentile(bs, 2.5, axis=0) if len(bs) else elo
    hi = np.percentile(bs, 97.5, axis=0) if len(bs) else elo
    iters = {}
    for m in matches:
        iters[m["a"]], iters[m["b"]] = m.get("a_iter"), m.get("b_iter")
    rows = []
    for m in matches:
        exp = 1.0 / (1.0 + math.exp(-(d[ix[m["a"]]] - d[ix[m["b"]]])))
        z = (m["score"] - exp) / m["se"] if m.get("se") else float("nan")
        rows.append(dict(a=m["a"], b=m["b"], games=m["games"], score=m["score"], se=m["se"], expected=exp, z=z,
                         trunc_rate=m.get("trunc_rate", 0.0), avg_len=m.get("avg_len"), avg_turns=m.get("avg_turns"), seed=m["seed"]))
    # 最後のチェックポイントの、全世代への得点率（古いほど高いはず）
    last = names[-1]
    mono = sorted(((r["b"], r["score"], r["se"]) for r in rows if r["a"] == last), key=lambda x: x[0])
    return dict(anchor=anchor, players=[dict(name=n, iter=iters.get(n), elo=float(elo[i]), lo=float(lo[i]), hi=float(hi[i])) for n, i in ix.items()],
                matches=rows, total_games=int(sum(m["games"] for m in matches)), last=last,
                mono=[dict(vs=b, score=sc, se=se) for b, sc, se in mono],
                max_abs_z=float(max((abs(r["z"]) for r in rows if r["z"] == r["z"]), default=0.0)))


# ---------------------------------------------------------------- 学習中のチェックポイントを順に測る

def slim(src: str, dst: str):
    """チェックポイントから対戦に要るものだけ残す（最適化の状態・局面を落として小さく）。"""
    ck = torch.load(src, map_location="cpu", weights_only=False)
    m = re.search(r"ckpt_(\d+)\.pt", os.path.basename(dst))
    if m and int(ck.get("iter", -1)) != int(m.group(1)):
        raise ValueError(f"{src}: 中の反復 {ck.get('iter')} とファイル名 {m.group(1)} が違う")
    keep = {k: ck[k] for k in ("iter", "model", "net_config", "args") if k in ck}
    tmp = dst + ".tmp"
    torch.save(keep, tmp)
    os.replace(tmp, dst)


def pull_ckpts(hf_repo: str, hf_prefix: str, work: str, every: int = 1) -> list[tuple[int, str]]:
    """HF に退避されたチェックポイントのうち、まだ手元に無いものを取って小さくする。[(反復, 手元のパス)] を返す。"""
    from scripts.vast import hfread

    os.makedirs(os.path.join(work, "ckpt"), exist_ok=True)
    out = []
    for path, _size in sorted(hfread.list_files(hf_repo, hf_prefix)):
        m = re.search(r"ckpt_(\d+)\.pt$", path)
        if not m:
            continue
        it = int(m.group(1))
        dst = os.path.join(work, "ckpt", f"ckpt_{it:06d}.pt")
        if not os.path.exists(dst):
            raw = dst + ".raw"
            hfread.download(hf_repo, path, raw)
            slim(raw, dst)
            os.remove(raw)
        out.append((it, dst))
    return out


def auto(hf_repo: str, hf_prefix: str, work: str, meta: str, k: int, threads: int, budget_sec: float,
         offsets=(1, 2, 4, 8), anchors=(1000, 10000), greedy: bool = False, split: str = "holdout", cap: dict | None = None) -> dict:
    """新しいチェックポイントを取り、まだ打っていない既定の辺を budget_sec の間だけ打ち、Elo を出し直す。"""
    t0 = time.time()
    cap = norm_cap(cap)
    cks = pull_ckpts(hf_repo, hf_prefix, work)
    path_of = dict(cks)
    mdir = os.path.join(work, "matches")
    todo = [(a, b) for a, b in schedule([it for it, _ in cks], offsets, anchors)
            if not os.path.exists(match_path(mdir, path_of[a], path_of[b], split, 0, greedy, cap))]
    # 近い世代の辺を先に（1 個前が無いとグラフがつながらない）。古いチェックポイントから
    todo.sort(key=lambda ab: (ab[0] - ab[1], ab[0]))
    agents: dict = {}
    done = 0
    for a, b in todo:
        if time.time() - t0 > budget_sec:
            break
        r = run_match(path_of[a], path_of[b], mdir, meta, k, 0, threads, None, greedy, agents, split, cap)
        print(f"{r['a']} 対 {r['b']}: {r['score']:.3f} ± {r['se']:.3f}（{r['games']} 局、打ち切り {r['trunc']}、{r['sec']} 秒）", file=sys.stderr)
        done += 1
        for p in list(agents):   # 読み込んだ方策を溜めすぎない
            if p not in (path_of[a], path_of[b]) and len(agents) > 6:
                del agents[p]
    ms = load_matches(mdir, greedy, split, cap)
    res = fit(ms) if ms else dict(players=[], matches=[], total_games=0, anchor=None, mono=[], max_abs_z=0.0)
    res["cap"] = cap
    res["ckpts"] = [it for it, _ in cks]
    res["left"] = len(todo) - done
    res["k"], res["offsets"], res["anchors"], res["greedy"], res["split"] = k, list(offsets), list(anchors), greedy, split
    name = "curve" + ("_train" if split == "train" else "") + ("_greedy" if greedy else "") + cap_tag(cap) + ".json"
    with open(os.path.join(work, name), "w") as f:
        json.dump(res, f, ensure_ascii=False, indent=1)
    return res


def main(argv=None):
    meta_default = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "data", "decks_meta", "mirror_1207.json")
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    m = sub.add_parser("match")
    m.add_argument("a")
    m.add_argument("b", help='チェックポイントか "random"')
    m.add_argument("--out", required=True)
    m.add_argument("--opps-meta", default=meta_default)
    m.add_argument("--split", choices=["holdout", "train"], default="holdout")
    m.add_argument("--pairs", type=int, default=128, help="デッキの組の数 K（配牌は 2K、局数は 4K）")
    m.add_argument("--rep", type=int, default=0, help="同じ辺をもう一度測るときの番号（種が変わる）")
    m.add_argument("--threads", type=int, default=2)
    m.add_argument("--torch-threads", type=int, default=0)
    m.add_argument("--max-decisions", type=int, default=DEFAULT_CAP["max_decisions"])
    m.add_argument("--greedy", action="store_true")
    f = sub.add_parser("fit")
    f.add_argument("dir")
    f.add_argument("--out", default=None)
    f.add_argument("--boot", type=int, default=200)
    f.add_argument("--split", choices=["holdout", "train"], default="holdout")
    f.add_argument("--greedy", action="store_true")
    f.add_argument("--max-decisions", type=int, default=DEFAULT_CAP["max_decisions"])
    u = sub.add_parser("auto", help="HF のチェックポイントを取り、まだの辺を打ち、Elo を出し直す（何度呼んでもよい）")
    u.add_argument("--hf-repo", default="sakazaki-r/iar-ckpt")
    u.add_argument("--hf-prefix", required=True, help="例 gravy/gravy-main1/run")
    u.add_argument("--work", required=True)
    u.add_argument("--opps-meta", default=meta_default)
    u.add_argument("--split", choices=["holdout", "train"], default="holdout")
    u.add_argument("--pairs", type=int, default=128)
    u.add_argument("--anchors", type=int, nargs="*", default=[1000, 10000])
    u.add_argument("--threads", type=int, default=2)
    u.add_argument("--torch-threads", type=int, default=0)
    u.add_argument("--budget-sec", type=float, default=90.0, help="この秒数を超えたら新しい対戦を始めない")
    u.add_argument("--greedy", action="store_true")
    u.add_argument("--max-decisions", type=int, default=DEFAULT_CAP["max_decisions"])
    for sp in (m, f, u):   # 打ち切りの取り決め（既定は学習と同じ: 50 ラウンド、ライフの多い席の勝ち）
        add_cap_args(sp)
        sp.set_defaults(max_rounds=DEFAULT_CAP["max_rounds"], cap_win="life")
    a = ap.parse_args(argv)
    cap = norm_cap(dict(max_decisions=a.max_decisions, max_rounds=a.max_rounds, life_win=a.cap_win == "life"))
    if getattr(a, "torch_threads", 0) > 0:
        torch.set_num_threads(a.torch_threads)
    if a.cmd == "auto":
        res = auto(a.hf_repo, a.hf_prefix, a.work, a.opps_meta, a.pairs, a.threads, a.budget_sec, anchors=tuple(a.anchors),
                   greedy=a.greedy, split=a.split, cap=cap)
        for p in res["players"]:
            print(f"{p['name']}: {p['elo']:+.0f} [{p['lo']:+.0f}, {p['hi']:+.0f}]", file=sys.stderr)
        print(f"チェックポイント {len(res['ckpts'])} 個、辺 {len(res['matches'])} 本（{res['total_games']} 局）、残り {res['left']} 本、"
              f"残差の最大 |z| {res['max_abs_z']:.1f}", file=sys.stderr)
        return res
    if a.cmd == "match":
        r = run_match(a.a, a.b, a.out, a.opps_meta, a.pairs, a.rep, a.threads, None, a.greedy, split=a.split, cap=cap)
        print(f"{r['a']} 対 {r['b']}: {r['score']:.3f} ± {r['se']:.3f}（{r['games']} 局、勝 {r['wins']} 分 {r['draws']} 負 {r['losses']}、"
              f"平均 {r['avg_len']:.0f} 判断・{r['avg_turns']:.1f} ターン、打ち切り {r['trunc']}、{r['sec']} 秒）", file=sys.stderr)
        return r
    res = fit(load_matches(a.dir, a.greedy, a.split, cap), a.boot)
    res["cap"] = cap
    if a.out:
        with open(a.out, "w") as fo:
            json.dump(res, fo, ensure_ascii=False, indent=1)
    for p in res["players"]:
        print(f"{p['name']}: {p['elo']:+.0f} [{p['lo']:+.0f}, {p['hi']:+.0f}]", file=sys.stderr)
    return res


if __name__ == "__main__":
    main()
