"""先読みの探索器（searcher）を比べる道具: q の一致・強さ・速さ。

探索器は名前で選ぶ（choose(roots) の口が同じもの）:
  turn      今の TurnSearcher（lookahead/turn.py）
  turn_mn   TurnSearcher の抽選を前の torch.multinomial に戻したもの（抽選を替える前の速さ・強さの比較用）
  pool      lookahead.pool.PoolSearcher + gravy_py.RolloutPool（Rust の道の溜まり）
  pool_ref  lookahead.pool.PoolSearcher + lookahead.pool_ref.PyRolloutPool（Python の参照実装）
  plain     探索しない（方策の最大確率の手。速さの下限の目安）
pool と pool_ref のモジュールは使うときだけ読む（無くても turn だけで動く）。

使い方:
  # (a) q の一致（保存した根、Gravy は席 0。N=32 世界）
  python3 -m lookahead.bench_pool q --a turn --b pool_ref --n 32 --roots 128 --out /tmp/pool_work/q.json
  # (b)(c) 強さと速さ: Gravy（席 0）先読み 対 Levia holdout（席 1）方策だけ（最大確率）、30 ラウンド・引き分け 1/3
  python3 -m lookahead.bench_pool play --searcher turn --reps 4 --seed 1 --out /tmp/pool_work/turn.json
  # 速さだけ手早く（21 局）
  python3 -m lookahead.bench_pool play --searcher turn --reps 1 --seed 1
"""
from __future__ import annotations

import argparse
import json
import math
import os
import pickle
import time
from collections import defaultdict

import numpy as np
import torch

from train import decks as D
from train.deck_dist import load_opps_meta
from train.envs import cap_env_kwargs, make_env
from train.evaluate import load_agent
from train.ladder import norm_cap

from .turn import SearchConfig, TurnSearcher, _layout_offset, split_records

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CKPT = "/tmp/lv/ck/gravy/gravy-levia0/run/ckpt_034555.pt"
GRAVY = "/mnt/project-files/gravy/results/levia/gravy_vs_levia_best.json"
LEVIA_META = os.path.join(ROOT, "data", "decks_meta", "levia_1207.json")
ROOTS = "/tmp/lv/la/rr_main.pkl"
CAP = dict(max_decisions=6000, max_rounds=30, life_win=False)
SEARCHERS = ("turn", "turn_mn", "pool", "pool_ref", "plain")


# ---- 時間の内訳 ----
class Timer:
    """名前ごとの合計秒と回数。推論は行数も数える。"""

    def __init__(self):
        self.sec = defaultdict(float)
        self.calls = defaultdict(int)
        self.rows = defaultdict(int)

    def add(self, name: str, dt: float, rows: int = 0):
        self.sec[name] += dt
        self.calls[name] += 1
        self.rows[name] += rows

    def summary(self, total: float) -> dict:
        d = {k: round(v, 3) for k, v in self.sec.items()}
        inf_calls = self.calls["policy"] + self.calls["value"]
        inf_rows = self.rows["policy"] + self.rows["value"]
        known = self.sec["policy"] + self.sec["value"] + self.sec["sample"] + self.sec["engine"]
        return dict(total=round(total, 3), policy=d.get("policy", 0.0), value=d.get("value", 0.0), sample=d.get("sample", 0.0),
                    engine=d.get("engine", 0.0), other=round(total - known, 3),
                    infer_calls=inf_calls, infer_rows_mean=round(inf_rows / max(inf_calls, 1), 2),
                    policy_rows_mean=round(self.rows["policy"] / max(self.calls["policy"], 1), 2),
                    value_rows_mean=round(self.rows["value"] / max(self.calls["value"], 1), 2),
                    sample_calls=self.calls["sample"], engine_calls=self.calls["engine"])


class TimedAgent:
    """agent.logits / agent.value の時間と行数を測る（それ以外はそのまま渡す）。"""

    def __init__(self, agent, timer: Timer):
        self._a = agent
        self._t = timer

    def logits(self, obs, mask):
        t0 = time.perf_counter()
        out = self._a.logits(obs, mask)
        self._t.add("policy", time.perf_counter() - t0, int(obs.shape[0]))
        return out

    def value(self, obs, cobs):
        t0 = time.perf_counter()
        out = self._a.value(obs, cobs)
        self._t.add("value", time.perf_counter() - t0, int(obs.shape[0]))
        return out

    def __getattr__(self, k):
        return getattr(self._a, k)


class TimedEnv:
    """作業用 VecEnv の呼び出し（step・set_state・determinize・obs の読み出しなど）をエンジンの時間として数える。"""

    def __init__(self, env, timer: Timer):
        object.__setattr__(self, "_e", env)
        object.__setattr__(self, "_t", timer)

    def __getattr__(self, k):
        t0 = time.perf_counter()
        v = getattr(self._e, k)
        if callable(v):
            def f(*a, **kw):
                t1 = time.perf_counter()
                r = v(*a, **kw)
                self._t.add("engine", time.perf_counter() - t1)
                return r
            return f
        self._t.add("engine", time.perf_counter() - t0)  # obs などの読み出し（写しを作るもの）
        return v


class TimedTurnSearcher(TurnSearcher):
    """TurnSearcher に時間の内訳を付けたもの。mn=True なら抽選を前の torch.multinomial に戻す。"""

    def __init__(self, agent, cfg, cap_kw, deck_pool, threads=1, timer: Timer | None = None, mn: bool = False):
        self.timer = timer or Timer()
        self.mn = mn
        super().__init__(TimedAgent(agent, self.timer), cfg, cap_kw, deck_pool, threads)

    def _env(self, n):
        e = super()._env(n)
        return e if isinstance(e, TimedEnv) else TimedEnv(e, self.timer)

    def _sample(self, lg):
        t0 = time.perf_counter()
        if self.mn and not self.cfg.rollout_greedy:
            a = torch.multinomial(torch.softmax(lg, -1), 1, generator=self.gen).squeeze(-1).numpy()
        else:
            a = super()._sample(lg)
        self.timer.add("sample", time.perf_counter() - t0)
        return a


def make_searcher(name: str, agent, cfg: SearchConfig, cap: dict, deck_pool: list[str], threads: int = 1,
                  timer: Timer | None = None, capacity: int = 256):
    """名前から探索器を作る。pool / pool_ref のモジュールはここで初めて読む。

    PoolSearcher には TurnSearcher と同じ (agent, cfg, cap_kw, deck_pool, threads) と pool_kind（"rust" / "ref"）・
    capacity（道の枠の数）を渡す。時間の内訳は agent の包みで推論を測り、探索器の prof（t_pool → エンジン、
    t_sample → 抽選）か timing（dict: "engine"・"sample" → 秒）があればそれも足す。"""
    timer = timer or Timer()
    if name in ("turn", "turn_mn"):
        return TimedTurnSearcher(agent, cfg, cap, deck_pool, threads, timer=timer, mn=(name == "turn_mn"))
    if name in ("pool", "pool_ref"):
        from lookahead.pool import PoolSearcher  # 担当 B（遅延読み込み）。pool は担当 A の gravy_py.RolloutPool を使う

        s = PoolSearcher(TimedAgent(agent, timer), cfg, cap, deck_pool, threads, pool_kind="rust" if name == "pool" else "ref",
                         capacity=capacity)
        s.timer = timer
        return s
    raise ValueError(f"探索器の名前は {SEARCHERS} のどれか: {name}")


def _timing(searcher, total: float) -> dict:
    timer: Timer = getattr(searcher, "timer", None) or Timer()
    tm = dict(getattr(searcher, "timing", None) or {})  # 探索器が自分で測った分
    prof = getattr(searcher, "prof", None) or {}  # PoolSearcher: t_pool = 溜まりの pump（エンジン）、t_sample = 抽選
    if "t_pool" in prof:
        tm["engine"] = tm.get("engine", 0.0) + prof["t_pool"]
    if "t_sample" in prof:
        tm["sample"] = tm.get("sample", 0.0) + prof["t_sample"]
    for k, v in tm.items():
        timer.sec[k] += float(v)
    return timer.summary(total)


def _decks(gravy_path: str, meta: str, split: str = "holdout"):
    """調整・方式の選別は split="train"、holdout は最終確認だけ（CLAUDE.md）。"""
    gravy = D.load(gravy_path)
    lev, _ = load_opps_meta(meta, split)
    return [gravy] + lev, lev


# ---- (a) q の一致 ----
def pick_roots(path: str, n_roots: int, seed: int) -> list[dict]:
    allr = pickle.load(open(path, "rb"))["roots"]
    sel = np.sort(np.random.default_rng(seed).choice(len(allr), size=min(n_roots, len(allr)), replace=False))
    return [allr[i] for i in sel]


def run_q(searcher, roots: list[dict], chunk: int) -> list[np.ndarray]:
    """保存した根（Gravy = 席 0）の各候補の q。候補は根の記録と同じ（方策の上位 k、p ≥ p_min）であることを確かめる。"""
    qs = []
    for b in range(0, len(roots), chunk):
        rs = [dict(rec=r["rec"], base_seed=r["base_seed"], me=0, my_turn=int(r["feat"]["my_turn"]),
                   logits=torch.as_tensor(np.asarray(r["logits"], np.float32))) for r in roots[b:b + chunk]]
        searcher.choose(rs)
        for r0, r in zip(roots[b:b + chunk], rs):
            assert list(map(int, r["cands"])) == list(map(int, r0["cands"])), "候補が根の記録と違う"
            qs.append(np.asarray(r["q"], np.float64))
    return qs


def q_compare(qa: list[np.ndarray], qb: list[np.ndarray]) -> dict:
    """q の差（全候補）、相関、根の中の差（候補 − 1 番目の候補）の相関と符号の一致、選ぶ手（argmax q）の一致。"""
    a, b = np.concatenate(qa), np.concatenate(qb)
    da = np.concatenate([x[1:] - x[0] for x in qa])
    db = np.concatenate([x[1:] - x[0] for x in qb])
    d = a - b
    return dict(roots=len(qa), cands=int(len(a)), diff_mean=float(d.mean()), diff_se=float(d.std(ddof=1) / math.sqrt(len(d))),
                diff_abs_mean=float(np.abs(d).mean()), corr=float(np.corrcoef(a, b)[0, 1]),
                delta_corr=float(np.corrcoef(da, db)[0, 1]), delta_sign_agree=float(np.mean(np.sign(da) == np.sign(db))),
                argmax_agree=float(np.mean([int(np.argmax(x)) == int(np.argmax(y)) for x, y in zip(qa, qb)])))


def cmd_q(a):
    torch.set_num_threads(a.torch_threads)
    agent = load_agent(a.ckpt)
    decks, _ = _decks(a.gravy, a.meta, a.split)
    pool = [D.dumps(x) for x in decks]
    cap = norm_cap(CAP)
    roots = pick_roots(a.roots_file, a.roots, a.seed)
    res = {}
    qs = []
    for i, name in enumerate((a.a, a.b)):
        cfg = SearchConfig(n=a.n, max_steps=a.max_steps, seed=a.seed * 7919 + 17 + 1000 * i)  # 2 つは別の乱数の流れ
        s = make_searcher(name, agent, cfg, cap, pool, a.threads, capacity=a.capacity)
        t0 = time.time()
        with torch.inference_mode():
            qs.append(run_q(s, roots, a.chunk))
        res["ab"[i] + "_timing"] = _timing(s, time.time() - t0)
        print(name, json.dumps(res["ab"[i] + "_timing"]), flush=True)
    qa, qb = qs
    res.update(a=a.a, b=a.b, n=a.n, **q_compare(qa, qb))
    out = {k: (round(v, 4) if isinstance(v, float) else v) for k, v in res.items()}
    print(json.dumps(out, ensure_ascii=False), flush=True)
    if a.out:
        os.makedirs(os.path.dirname(os.path.abspath(a.out)), exist_ok=True)
        json.dump(dict(out, qa=[x.tolist() for x in qa], qb=[x.tolist() for x in qb]), open(a.out, "w"))


# ---- (b) 強さ と (c) 速さ ----
@torch.inference_mode()
def play_gravy(agent, searcher, decks: list, n_lists: int, reps: int, seed: int, threads: int = 1, log=None) -> dict:
    """Gravy（デッキ 0、席 0）は searcher（None なら最大確率）、Levia（席 1、holdout の各リストを reps 回）は最大確率。
    局ごとに別の配牌、先攻は交互（種の番号の偶奇）。全局を同時に進め、探索の根は 1 手ごとにまとめて choose に渡す。"""
    K = n_lists * reps
    cap = norm_cap(CAP)
    env = make_env("gravy", K, threads, seed, **cap_env_kwargs(cap))
    pool = [D.dumps(x) for x in decks]
    env.set_deck_pool(0, pool)
    env.set_deck_pool(1, pool)
    listid = np.tile(np.arange(1, n_lists + 1), reps).astype(np.int32)
    env.set_deck_assign(0, np.zeros(K, np.int32))
    env.set_deck_assign(1, listid)
    env.set_first_mode("alternate")
    env.set_seed_slots((seed * 100_000 + np.arange(K)).astype(np.uint64))
    env.reset()
    off_mt = _layout_offset("my_turn")
    done = np.zeros(K, bool)
    result = np.zeros(K, np.int64)
    first = np.zeros(K, np.int64)
    turns = np.zeros(K, np.int64)
    trunc = np.zeros(K, np.int64)
    acts = np.zeros(K, np.int64)
    rnd = np.zeros(K, np.int64)
    tr_prev = env.truncated_counts().copy()
    step = 0
    t0 = time.time()
    t_search = 0.0
    while not done.all():
        env.random_actions(rnd, seed * 1_000_003 + step)
        acts[:] = rnd
        idx = np.flatnonzero(~done)
        lg = agent.logits(torch.from_numpy(env.obs[idx]), torch.from_numpy(env.mask[idx])).float()
        acts[idx] = lg.argmax(-1).numpy()
        if searcher is not None:
            g = [k for k, j in enumerate(idx) if env.seat[j] == 0]
            if g:
                base_seed, recs = split_records(env.get_state())
                roots = [dict(rec=recs[int(idx[k])], base_seed=base_seed, me=0, my_turn=int(env.obs[idx[k], off_mt]), logits=lg[k])
                         for k in g]
                t1 = time.time()
                ch = searcher.choose(roots)
                t_search += time.time() - t1
                acts[idx[g]] = np.asarray(ch, np.int64)
        env.step(acts)
        step += 1
        d = env.done.astype(bool) & ~done
        if d.any():
            tr = env.truncated_counts()
            j = np.flatnonzero(d)
            result[j] = env.result[j]
            first[j] = env.first[j]
            turns[j] = env.last_turns()[j]
            trunc[j] = tr[j] > tr_prev[j]
            tr_prev = tr.copy()
            done |= d
        if log and step % 500 == 0:
            log(f"step {step} done {int(done.sum())}/{K} {time.time() - t0:.0f}s")
    return dict(result=result, first=first, turns=turns, trunc=trunc, listid=listid, steps=step, sec=time.time() - t0,
                search_sec=t_search)


def score(rows: dict) -> dict:
    r = rows["result"].astype(float)  # 席 0 = Gravy から見た +1/0/−1
    g = np.where(r > 0, 1.0, np.where(r < 0, 0.0, 1 / 3))  # 引き分け 1/3（学習と同じ重み）
    n = len(g)
    return dict(games=n, gravy_score=float(g.mean()), se=float(g.std(ddof=1) / math.sqrt(n)) if n > 1 else float("nan"),
                wins=int((r > 0).sum()), draws=int((r == 0).sum()), losses=int((r < 0).sum()),
                score_first=float(g[rows["first"] == 0].mean()), score_second=float(g[rows["first"] == 1].mean()),
                turns=float(rows["turns"].mean()), trunc=int(rows["trunc"].sum()))


def cmd_play(a):
    torch.set_num_threads(a.torch_threads)
    agent = load_agent(a.ckpt, device=a.device)
    decks, lev = _decks(a.gravy, a.meta, a.split)
    pool = [D.dumps(x) for x in decks]
    cfg = _cfg(a)
    if a.loop == "async":
        return cmd_play_async(a, agent, decks, lev, cfg)
    s = None if a.searcher == "plain" else make_searcher(a.searcher, agent, cfg, norm_cap(CAP), pool, a.threads,
                                                         capacity=a.capacity)
    rows = play_gravy(agent, s, decks, len(lev), a.reps, 950_000 + a.seed, a.threads, log=lambda x: print(x, flush=True))
    sm = score(rows)
    rec = dict(searcher=a.searcher, seed=a.seed, reps=a.reps, cfg=cfg.__dict__, **sm, sec=round(rows["sec"], 1),
               sec_per_game=round(rows["sec"] / sm["games"], 3), search_sec=round(rows["search_sec"], 1), steps=rows["steps"],
               torch_threads=a.torch_threads, threads=a.threads)
    if s is not None:
        rec["timing"] = _timing(s, rows["search_sec"])
        st = getattr(s, "stats", None)
        if st is not None:
            rec["stats"] = {k: (round(v, 3) if isinstance(v, float) else v) for k, v in st.as_dict().items()}
        if hasattr(s, "prof_dict"):  # PoolSearcher: 葉の種類・深さは溜まりの側で数える
            rec["prof"] = {k: (round(v, 3) if isinstance(v, float) else v) for k, v in s.prof_dict().items()}
    print(json.dumps(rec, ensure_ascii=False), flush=True)
    if a.out:
        os.makedirs(os.path.dirname(os.path.abspath(a.out)), exist_ok=True)
        json.dump(dict(rec, result=rows["result"].tolist(), first=rows["first"].tolist(), listid=rows["listid"].tolist()),
                  open(a.out, "w"))


def cmd_play_async(a, agent, decks, lev, cfg):
    """pool / pool_ref を lookahead.pool.play_pool（根を待つ間ほかの局を進める対局ループ）で打つ。Gravy は席 0 の局だけ。
    配牌の種は play_gravy と違う（強さは統計で比べる）。"""
    from .pool import play_pool

    if a.searcher not in ("pool", "pool_ref"):
        raise SystemExit("--loop async は pool / pool_ref だけ")
    K = len(lev) * a.reps
    c_idx = np.zeros(K, np.int64)
    o_idx = np.tile(np.arange(1, len(lev) + 1), a.reps).astype(np.int64)
    kind = "rust" if a.searcher == "pool" else "ref"
    rows = play_pool(agent, "search", "plain0", decks, c_idx, o_idx, 950_000 + a.seed, cfg, a.threads, cap=CAP,
                     capacity=a.capacity, pool_kind=kind, a_seat0_only=True, device=a.device, fast=a.fast,
                     log=lambda x: print(x, flush=True))
    r = rows["result"].astype(float)
    g = np.where(r > 0, 1.0, np.where(r < 0, 0.0, 1 / 3))
    st = rows["search"]["search"]
    rec = dict(searcher=a.searcher, loop="async", fast=a.fast, seed=a.seed, reps=a.reps, games=len(g), gravy_score=float(g.mean()),
               se=float(g.std(ddof=1) / math.sqrt(len(g))), draws=int((r == 0).sum()), sec=round(rows["sec"], 1),
               sec_per_game=round(rows["sec"] / len(g), 3), steps=rows["steps"], loops=rows["loops"],
               torch_threads=a.torch_threads, threads=a.threads, capacity=a.capacity, device=a.device,
               prof={k: (round(v, 3) if isinstance(v, float) else v) for k, v in st.items()})
    print(json.dumps(rec, ensure_ascii=False, default=float), flush=True)
    if a.out:
        os.makedirs(os.path.dirname(os.path.abspath(a.out)), exist_ok=True)
        json.dump(dict(rec, result=rows["result"].tolist()), open(a.out, "w"), default=float)


def _cfg(a, suffix: str = "") -> SearchConfig:
    g = lambda k: getattr(a, k + suffix)  # noqa: E731
    ex = {k: g(k) for k in ("n_extra", "z_extend", "z_gate", "greedy_me", "hand_m", "turns") if hasattr(a, k + suffix)}
    return SearchConfig(k=g("k"), n=g("n"), p_min=g("p_min"), c_q=g("c_q"), max_steps=a.max_steps, seed=a.seed * 7919 + 17,
                        rollout_greedy=a.rollout_greedy, n_extra=ex.get("n_extra", 0), z_extend=ex.get("z_extend", 0.0),
                        z_gate=ex.get("z_gate", 0.0), rollout_greedy_me=bool(ex.get("greedy_me", False)),
                        hand_m=ex.get("hand_m", 0), turns=ex.get("turns", 1))


def cmd_h2h(a):
    """新旧の探索の直接対戦: A（--k/--n/--p-min/--c-q）と B（--b-k/...）が同じ配牌で席を入れ替えて打つ（Gravy リスト 対 Levia の
    リスト、A は 1 局目 Gravy・2 局目 Levia）。A の得点（勝ち 1、引き分け 1/3）とペアの差の標準誤差。調整は --split train で。"""
    from .pool import play_pool

    torch.set_num_threads(a.torch_threads)
    agent = load_agent(a.ckpt, device=a.device)
    decks, lev = _decks(a.gravy, a.meta, a.split)
    K = len(lev) * a.reps
    c_idx = np.zeros(K, np.int64)
    o_idx = np.tile(np.arange(1, len(lev) + 1), a.reps).astype(np.int64)
    cfg_a, cfg_b = _cfg(a), _cfg(a, "_b")
    hm = None
    if a.hand_model:
        from .handmodel import load as load_hand

        hm = load_hand(a.hand_model, a.device)
    rows = play_pool(agent, "search", "search", decks, c_idx, o_idx, 970_000 + a.seed, cfg_a, a.threads, cap=CAP,
                     capacity=a.capacity, pool_kind="rust", device=a.device, cfg_b=cfg_b, log=lambda x: print(x, flush=True),
                     oracle_a=a.diag_oracle_a, fast=a.fast, hand_model=hm)
    r = rows["result"].astype(float) * np.where(rows["a_seat"] == 0, 1.0, -1.0)  # A から見た +1/0/−1
    g = np.where(r > 0, 1.0, np.where(r < 0, 0.0, 1 / 3))
    pair = rows["pair"]
    ps = np.array([g[pair == i].mean() for i in np.unique(pair)])  # 同じ配牌の 2 局の平均（席の有利が消える）
    rec = dict(cmd="h2h", split=a.split, diag_oracle_a=a.diag_oracle_a, hand_model=a.hand_model, seed=a.seed, reps=a.reps, games=len(g), a=cfg_a.__dict__, b=cfg_b.__dict__,
               a_score=float(g.mean()), se_pair=float(ps.std(ddof=1) / math.sqrt(len(ps))),
               a_score_gravy=float(g[rows["a_seat"] == 0].mean()), a_score_levia=float(g[rows["a_seat"] == 1].mean()),
               draws=int((r == 0).sum()), sec=round(rows["sec"], 1), sec_per_game=round(rows["sec"] / len(g), 3),
               prof={k: (round(v, 3) if isinstance(v, float) else v) for k, v in rows["search"].get("search", {}).items()})
    print(json.dumps(rec, ensure_ascii=False, default=float), flush=True)
    if a.out:
        os.makedirs(os.path.dirname(os.path.abspath(a.out)), exist_ok=True)
        json.dump(dict(rec, result=rows["result"].tolist(), a_seat=rows["a_seat"].tolist(), pair=pair.tolist()),
                  open(a.out, "w"), default=float)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name in ("q", "play", "h2h"):
        p = sub.add_parser(name)
        p.add_argument("--split", default="train" if name == "h2h" else "holdout", choices=["holdout", "train"],
                       help="Levia のリストの側。方式の調整は train（h2h の既定）、holdout は最終確認だけ")
        p.add_argument("--ckpt", default=CKPT)
        p.add_argument("--gravy", default=GRAVY)
        p.add_argument("--meta", default=LEVIA_META)
        p.add_argument("--seed", type=int, default=1)
        p.add_argument("--max-steps", type=int, default=200)
        p.add_argument("--threads", type=int, default=1, help="エンジンのスレッド")
        p.add_argument("--torch-threads", type=int, default=2)
        p.add_argument("--capacity", type=int, default=256, help="pool / pool_ref の道の枠の数")
        p.add_argument("--out", default="")
    q = sub.choices["q"]
    q.add_argument("--a", default="turn", choices=SEARCHERS[:-1])
    q.add_argument("--b", default="pool_ref", choices=SEARCHERS[:-1])
    q.add_argument("--n", type=int, default=32)
    q.add_argument("--roots", type=int, default=128)
    q.add_argument("--roots-file", default=ROOTS)
    q.add_argument("--chunk", type=int, default=16, help="1 回の choose に渡す根の数")
    p = sub.choices["play"]
    p.add_argument("--searcher", default="turn", choices=SEARCHERS)
    p.add_argument("--loop", default="sync", choices=["sync", "async"],
                   help="sync: 全局をそろえて 1 手ずつ（play_gravy）。async: pool の対局ループ（play_pool、根を待つ間ほかの局を進める）")
    p.add_argument("--device", default="cpu")
    p.add_argument("--reps", type=int, default=4, help="Levia holdout の各リストと打つ回数（局数 = リスト数 × reps）")
    p.add_argument("--k", type=int, default=6)
    p.add_argument("--n", type=int, default=8)
    p.add_argument("--p-min", type=float, default=0.01)
    p.add_argument("--c-q", type=float, default=100.0)
    for name in ("play", "h2h"):
        p = sub.choices[name]
        if name == "h2h":
            p.add_argument("--device", default="cpu")
            p.add_argument("--reps", type=int, default=4, help="Levia の各リストと打つ配牌の数（局数 = リスト数 × reps × 2）")
            p.add_argument("--k", type=int, default=6)
            p.add_argument("--n", type=int, default=8)
            p.add_argument("--p-min", type=float, default=0.01)
            p.add_argument("--c-q", type=float, default=100.0)
            p.add_argument("--diag-oracle-a", action="store_true",
                           help="診断専用: A は決定化せず本物の局面で試し打ち（相手の手札が分かったときの天井。報告の数字には使わない）")
            p.add_argument("--hand-model", default="", help="手札モデル（lookahead.handmodel train の出力）。--hand-m と使う")
            ext = (("n-extra", 0), ("z-extend", 0.0), ("z-gate", 0.0), ("greedy-me", 0), ("hand-m", 0), ("turns", 1))
            for k, v in ext:
                p.add_argument(f"--{k}", type=type(v), default=v)
            for k, v in (("k", 6), ("n", 8), ("p-min", 0.01), ("c-q", 100.0)) + ext:
                p.add_argument(f"--b-{k}", type=type(v), default=v, dest=f"{k.replace('-', '_')}_b")
        p.add_argument("--rollout-greedy", action="store_true", help="試し打ちの中の手を最大確率に（両者、両腕）")
        p.add_argument("--fast", action="store_true", help="pool の速い形（疎な転送・同期 1 回。選ぶ手は同じ）")
    a = ap.parse_args(argv)
    {"q": cmd_q, "play": cmd_play, "h2h": cmd_h2h}[a.cmd](a)


if __name__ == "__main__":
    main()
