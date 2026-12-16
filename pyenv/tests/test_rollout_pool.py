"""RolloutPool（pyenv/src/pool.rs、先読みの試し打ちの道の溜まり）のテスト: 決定性、容量（詰め替え）に依らないこと、
候補 1 つ、途中終局、max_steps、葉と符号が lookahead/turn.py の TurnSearcher._rollout と同じ意味であること。"""
import os
import sys

import numpy as np
import pytest

import gravy_py as g

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
DECK = os.path.join(ROOT, "data", "decks", "gravy_best_1207.json")
E = g.GravyVecEnv
P = g.RolloutPool


def _pick(obs, mask):
    """方策の代わり（局面だけで決まる手）: 合法手の (観測のバイトの和 mod 合法手の数) 番目。"""
    idx = np.flatnonzero(mask)
    return int(idx[int(obs.astype(np.int64).sum()) % len(idx)])


def _val(obs, cobs):
    """価値ネットの代わり（局面だけで決まる値）。"""
    return ((obs.astype(np.int64).sum() + 3 * cobs.astype(np.int64).sum()) % 97) / 48.0 - 1.0


def _roots(n, seed=0):
    """無作為に進めた局面（合法手 2 つ以上）の [(rec, base_seed, me, owner, mask)]。"""
    sys.path.insert(0, ROOT)
    from lookahead.turn import _layout_offset, split_records

    off = _layout_offset("my_turn")
    env = E(n, 1, seed, decks=DECK)
    a = np.zeros(n, np.int64)
    for t in range(40):
        env.random_actions(a, seed * 1000 + t)
        env.step(a)
    base, recs = split_records(env.get_state())
    out = []
    for i in range(n):
        if env.done[i] or env.mask[i].sum() < 2:
            continue
        me = int(env.seat[i])
        owner = me if env.obs[i, off] == 1 else 1 - me
        out.append((recs[i], base, me, owner, env.mask[i].copy()))
    return out


def _drive(pool, by_key=True):
    """答えを返し続けて全部の根を終える。by_key: 手を抽選の種で選ぶ（False なら局面だけで選ぶ）。"""
    acts = np.zeros(0, np.int64)
    vals = np.zeros(0, np.float32)
    done = {}
    for _ in range(100000):
        out = pool.pump(acts, vals)
        for rid, q, v in out["done"]:
            done[rid] = (q, v)
        po, pm, pk = out["pol_obs"], out["pol_mask"], out["pol_key"]
        assert po.shape == (len(pk), P.OBS_DIM) and pm.shape == (len(pk), P.N_ACTIONS)
        assert out["val_obs"].shape[1] == P.OBS_DIM and out["val_cobs"].shape[1] == P.COBS_DIM
        if by_key:
            acts = np.array([np.flatnonzero(pm[i])[int(pk[i] % np.uint64(pm[i].sum()))] for i in range(len(pk))], np.int64)
        else:
            acts = np.array([_pick(po[i], pm[i]) for i in range(len(pk))], np.int64)
        vals = np.array([_val(out["val_obs"][i], out["val_cobs"][i]) for i in range(len(out["val_obs"]))], np.float32)
        if len(acts) == 0 and len(vals) == 0 and pool.pending() == 0:
            return done
    raise AssertionError("終わらない")


def _cands(mask, k):
    return np.flatnonzero(mask)[:k].astype(np.int64)


def _run(cap, threads, seed, roots, nw=4, k=3, max_steps=200, **kw):
    pool = P(cap, threads, seed, decks=DECK, **kw)
    rids = [pool.submit(r, b, me, ow, _cands(m, k), nw, 500 + i, max_steps) for i, (r, b, me, ow, m) in enumerate(roots)]
    assert rids == list(range(len(roots)))
    return pool, _drive(pool)


def test_deterministic_and_refill():
    roots = _roots(24)
    assert len(roots) >= 10
    _, a = _run(1024, 2, 7, roots)
    _, b = _run(1024, 2, 7, roots)
    pool, c = _run(3, 1, 7, roots)  # 容量 3 で多数の根 = 詰め替えだらけ
    assert pool.stats()["roots_done"] == len(roots) and pool.pending() == 0
    for rid in a:
        for x in (b, c):
            np.testing.assert_array_equal(a[rid][0], x[rid][0])
            np.testing.assert_array_equal(a[rid][1], x[rid][1])
        q, v = a[rid]
        np.testing.assert_allclose(q, v.reshape(len(q), -1).mean(1))
    _, d = _run(64, 2, 8, roots)
    assert any((a[r][1] != d[r][1]).any() for r in a)


def test_single_candidate():
    roots = _roots(4)[:2]
    _, d = _run(8, 1, 0, roots, nw=6, k=1)
    for q, v in d.values():
        assert q.shape == (1,) and v.shape == (6,)


def test_max_steps_one():
    roots = _roots(16)
    pool, d = _run(16, 2, 1, roots, max_steps=1)
    s = pool.stats()
    assert s["depth_sum"] == s["lanes_done"]
    assert s["leaves_cap"] > 0
    assert s["leaves_cap"] + s["leaves_value"] + s["leaves_terminal"] == s["lanes_done"]


def test_terminal_midway():
    roots = _roots(16)
    # 判断の数の上限 1 = 根の次の手で打ち切り（引き分け）→ 全部の道が 0
    pool, d = _run(32, 2, 2, roots, max_decisions=1)
    assert pool.stats()["leaves_terminal"] == pool.stats()["lanes_done"]
    for q, v in d.values():
        assert (v == 0).all()


def test_errors():
    roots = _roots(4)
    r, b, me, ow, m = roots[0]
    pool = P(4, 1, 0, decks=DECK)
    with pytest.raises(ValueError):
        pool.submit(r[:-1], b, me, ow, _cands(m, 2), 2, 0, 10)
    with pytest.raises(ValueError):
        pool.submit(r, b, me, ow, np.array([np.flatnonzero(m == 0)[0]], np.int64), 2, 0, 10)
    with pytest.raises(ValueError):
        pool.submit(r, b, me, ow, np.zeros(0, np.int64), 2, 0, 10)
    pool.submit(r, b, me, ow, _cands(m, 2), 2, 0, 10)
    out = pool.pump(np.zeros(0, np.int64), np.zeros(0, np.float32))
    with pytest.raises(ValueError):
        pool.pump(np.zeros(len(out["pol_key"]) + 1, np.int64), np.zeros(len(out["val_obs"]), np.float32))


def test_same_meaning_as_turn_rollout():
    """道ごとの値が TurnSearcher._rollout と同じ: 同じ世界（world_seeds）・同じ手（局面だけで決まる手）・同じ価値なら一致する。
    葉の判定（owner と違う席が my_turn=1）、符号（席 == me なら +）、途中終局、max_steps の扱いを丸ごと比べる。"""
    sys.path.insert(0, ROOT)
    import torch
    from lookahead.turn import SearchConfig, TurnSearcher

    class Stub:
        def logits(self, obs, mask):
            o, m = obs.numpy(), mask.numpy()
            lg = torch.full(m.shape, -1e9)
            for i in range(len(o)):
                lg[i, _pick(o[i], m[i])] = 0.0
            return lg

        def value(self, obs, cobs):
            o, c = obs.numpy(), cobs.numpy()
            return torch.tensor([_val(o[i], c[i]) for i in range(len(o))], dtype=torch.float32)

    roots = _roots(24, seed=5)
    nw, k = 3, 3
    seen = []
    for max_steps, maxd in ((200, None), (4, None), (200, 40)):
        kw = {} if maxd is None else {"max_decisions": maxd}
        pool = P(16, 2, 11, decks=DECK, **kw)
        ts = TurnSearcher(Stub(), SearchConfig(n=nw, max_steps=max_steps, rollout_greedy=True),
                          kw.get("max_decisions"), [open(DECK).read()])
        lanes, meta, rts = [], [], []
        exp = {}
        for i, (r, b, me, ow, m) in enumerate(roots):
            cs = _cands(m, k)
            rid = pool.submit(r, b, me, ow, cs, nw, 900 + i, max_steps)
            seeds = pool.world_seeds(900 + i, nw)
            worlds = [ts._determinize(r, b, me, int(s)) for s in seeds]
            rts.append({"me": me, "my_turn": int(me == ow), "base_seed": b})
            exp[rid] = []
            for c_i, a in enumerate(cs):
                for w in range(nw):
                    lanes.append(worlds[w])
                    meta.append((i, c_i, int(a)))
        want = ts._rollout(lanes, meta, rts)
        got = _drive(pool, by_key=False)
        flat = np.concatenate([got[r][1] for r in sorted(got)])
        np.testing.assert_allclose(flat, want, atol=1e-6)
        s = pool.stats()
        assert s["leaves_value"] == ts.stats.leaves_value
        assert s["leaves_terminal"] == ts.stats.leaves_terminal
        assert s["leaves_cap"] == ts.stats.leaves_cap
        seen.append((s["leaves_value"], s["leaves_terminal"], s["leaves_cap"]))
    # 3 つの設定で、葉・打ち切り・途中終局のどれも 1 回以上は通る
    assert seen[0][0] > 0 and seen[1][2] > 0 and seen[2][1] > 0, seen
