"""道の溜まり（lookahead/pool_ref.py の PyRolloutPool）と PoolSearcher・対局ループ（lookahead/pool.py）。

要の確かめ: 試し打ちの手を最大確率（rollout_greedy）にし、決定化の種を揃えると、PoolSearcher の q は TurnSearcher と
（浮動小数の誤差を除いて）一致する = 葉・終局・max_steps・符号の意味が turn.py の _rollout と同じ。詰め替え（容量が小さい）でも同じ。
"""
import os

import numpy as np
import pytest
import torch

from lookahead.pool import PoolSearcher, gumbel_from_keys, keys_to_tensor, make_pool, play_pool, sample_gumbel
from lookahead.pool_ref import root_mix, world_seed
from lookahead.turn import SearchConfig, TurnSearcher, _layout_offset, split_records
from train import decks as D
from train.envs import _import_gravy_py, cap_env_kwargs, make_env
from train.ladder import deck_pairs, norm_cap
from train.model import Agent, build_net

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
META = os.path.join(ROOT, "data", "decks_meta", "mirror_1207.json")
g = _import_gravy_py()


def _agent():
    torch.manual_seed(0)
    E = g.GravyVecEnv
    return Agent(build_net(E.OBS_DIM, E.COBS_DIM, E.N_ACTIONS, width=64, depth=1))


def _roots(agent, cap, n_env=4, times=(40, 70, 100), seed=3):
    """n_env 局を無作為に進め、times の手の後の各局の局面を根にする（全部同じ base_seed）。"""
    decks, c, o, _, _ = deck_pairs(META, n_env, seed, "holdout")
    env = make_env("gravy", n_env, 1, seed, **cap_env_kwargs(cap))
    pool = [D.dumps(x) for x in decks]
    env.set_deck_pool(0, pool)
    env.set_deck_pool(1, pool)
    env.set_deck_assign(0, c.astype(np.int32))
    env.set_deck_assign(1, o.astype(np.int32))
    env.reset()
    off = _layout_offset("my_turn")
    a = np.zeros(n_env, np.int64)
    roots = []
    for t in range(max(times) + 1):
        if t in times:
            base, recs = split_records(env.get_state())
            with torch.inference_mode():
                lg = agent.logits(torch.from_numpy(env.obs), torch.from_numpy(env.mask)).float()
            for i in range(n_env):
                if not env.done[i]:
                    roots.append(dict(rec=recs[i], base_seed=base, me=int(env.seat[i]), my_turn=int(env.obs[i, off]), logits=lg[i]))
        env.random_actions(a, 1000 + t)
        env.step(a)
    return roots, pool


def _copy(roots):
    return [dict(r) for r in roots]


class _Seeds:
    """TurnSearcher の rng の代わり: 決定化の種を PoolSearcher と同じ列にする。"""

    def __init__(self, seeds):
        self.it = iter(seeds)

    def integers(self, _hi):
        return next(self.it)


def _turn_vs_pool(cfg, cap, capacity, n_env=4, times=(40, 70, 106)):
    ag = _agent()
    roots, pool = _roots(ag, cap, n_env, times)
    ps = PoolSearcher(ag, cfg, cap, pool, capacity=capacity)
    ts = TurnSearcher(ag, cfg, cap, pool)
    ra, rb = _copy(roots), _copy(roots)
    a = ps.choose(ra)
    searched = [r for r in ra if "q" in r]
    ts.rng = _Seeds([world_seed(root_mix(ps.pool.seed, ps.root_seed(i)), w) for i in range(len(searched)) for w in range(cfg.n)])
    b = ts.choose(rb)
    assert len(searched) >= 3
    for x, y in zip(ra, rb):
        assert ("q" in x) == ("q" in y)
        if "q" in x:
            assert list(x["cands"]) == list(y["cands"])
            np.testing.assert_allclose(x["q"], y["q"], atol=1e-4)
    assert a == b
    return ps, ts


def test_gumbel_dense_sparse_and_distribution():
    keys = keys_to_tensor(np.array([1, 2, 3, (1 << 64) - 5], np.uint64), "cpu")
    gd = gumbel_from_keys(keys, 50)
    assert gd.shape == (4, 50) and torch.isfinite(gd).all()
    assert torch.equal(gd, gumbel_from_keys(keys, 50))  # 決定的
    # 疎な形（合法手だけハッシュ）と密な形は同じ手を選ぶ
    lg = torch.randn(4, 50)
    m = torch.rand(4, 50) < 0.3
    m[:, 0] = True
    lgm = lg.masked_fill(~m, -1e9)
    assert torch.equal(sample_gumbel(lgm, keys, m.to(torch.uint8)), sample_gumbel(lgm, keys))
    # 抽選の頻度が softmax に近い（4 手、2 万回）
    n = 20000
    keys = keys_to_tensor(np.arange(n, dtype=np.uint64) * np.uint64(0x9E3779B97F4A7C15), "cpu")
    p = torch.tensor([0.5, 0.3, 0.15, 0.05])
    a = sample_gumbel(p.log().expand(n, 4).contiguous(), keys)
    f = torch.bincount(a, minlength=4).float() / n
    assert (f - p).abs().max() < 0.015
    # 同じ種・違う行動の雑音はほぼ独立（相関が小さい）
    gg = gumbel_from_keys(keys[:5000], 2)
    assert abs(float(torch.corrcoef(gg.T)[0, 1])) < 0.05


def test_pool_matches_turn_searcher_greedy():
    """最大確率の試し打ちで種を揃えると q が TurnSearcher と一致（葉 = 価値、符号、選ぶ手）。容量 8 で詰め替えも通る。"""
    cap = norm_cap(dict(max_decisions=6000, max_rounds=30, life_win=False))
    ps, _ = _turn_vs_pool(SearchConfig(k=3, n=3, p_min=0.0, rollout_greedy=True), cap, capacity=8)
    st = ps.pool.stats
    assert st["leaves_value"] > 0 and st["lanes"] > 8


def test_pool_matches_turn_searcher_terminal_and_cap():
    """判断の数の上限で試し打ちの途中に終局（ライフの多い方の勝ち）・max_steps で打ち切り、どちらも TurnSearcher と同じ値。"""
    cap = norm_cap(dict(max_decisions=110, max_rounds=0, life_win=True))
    ps, _ = _turn_vs_pool(SearchConfig(k=3, n=2, p_min=0.0, rollout_greedy=True, max_steps=4), cap, capacity=16,
                          times=(40, 70, 106))
    st = ps.pool.stats
    assert st["leaves_terminal"] > 0 and st["leaves_cap"] > 0


def test_pool_deterministic_single_cand_and_refill():
    ag = _agent()
    cap = norm_cap(dict(max_decisions=6000, max_rounds=30, life_win=False))
    roots, dpool = _roots(ag, cap)
    qs = []
    for cap_n in (4, 64):  # 容量が違っても（詰め替えの並びが違っても）同じ種なら同じ q（雑音は道の種で決まる）
        p = make_pool("ref", cap_n, 1, 11, cap, dpool)
        s = PoolSearcher(ag, SearchConfig(k=3, n=4, p_min=0.0, seed=5), cap, dpool, pool=p)
        rr = _copy(roots)
        s.choose(rr)
        qs.append([r.get("q") for r in rr])
        assert p.pending() == 0
    for x, y in zip(*qs):
        assert (x is None) == (y is None)
        if x is not None:
            np.testing.assert_allclose(x, y, atol=1e-5)
    # 候補が 1 つの根も受け付ける（q は 1 つ、v は N 個）
    p = make_pool("ref", 4, 1, 0, cap, dpool)
    r = roots[0]
    rid = p.submit(r["rec"], r["base_seed"], r["me"], r["me"] if r["my_turn"] else 1 - r["me"],
                   np.array([int(r["logits"].argmax())]), 3, 9, 200)
    pol, val = np.zeros(0, np.int64), np.zeros(0, np.float32)
    done = []
    for _ in range(500):
        out = p.pump(pol, val)
        done += out["done"]
        if not p.pending():
            break
        with torch.inference_mode():
            pol = ag.logits(torch.from_numpy(out["pol_obs"]), torch.from_numpy(out["pol_mask"])).argmax(-1).numpy() \
                if len(out["pol_obs"]) else np.zeros(0, np.int64)
            val = ag.value(torch.from_numpy(out["val_obs"]), torch.from_numpy(out["val_cobs"])).numpy() \
                if len(out["val_obs"]) else np.zeros(0, np.float32)
        assert out["pol_mask"][np.arange(len(pol)), pol].all() if len(pol) else True
    assert [d[0] for d in done] == [rid]
    assert done[0][1].shape == (1,) and done[0][2].shape == (3,)
    np.testing.assert_allclose(done[0][1][0], done[0][2].mean(), atol=1e-6)


@pytest.mark.parametrize("cap", [
    dict(max_decisions=120, max_rounds=0, life_win=True),  # 速い（判断の数で打ち切り）
    pytest.param(dict(max_decisions=6000, max_rounds=3, life_win=True), marks=pytest.mark.slow),  # compare の slow と同じ
])
def test_play_pool_counts_both_seats(cap):
    decks, c, o, _, _ = deck_pairs(META, 2, 5, "holdout")
    ag = _agent()
    rows = play_pool(ag, "search", "plain1", decks, c, o, 5, SearchConfig(k=2, n=2, max_steps=20), cap=cap, capacity=16)
    assert len(rows["result"]) == 4
    assert sorted(rows["a_seat"].tolist()) == [0, 0, 1, 1]
    st = rows["search"]["search"]
    assert st["searches"] > 0
    # 待つ局がある間もほかの局を進める → 1 回の推論に本局と試し打ちの行が混ざる（行数 > 本局の数）
    assert st["infer_calls"] > 0 and st["infer_rows"] > st["pol_rows"]


def test_rust_pool_equals_ref():
    """rust と ref の溜まりは同じ種なら同じ世界・同じ抽選の雑音 → 抽選つきの試し打ちでも根ごとの q が一致する。"""
    ag = _agent()
    cap = norm_cap(dict(max_decisions=6000, max_rounds=30, life_win=False))
    roots, dpool = _roots(ag, cap, n_env=4, times=(40, 70, 106))
    qs = {}
    for kind, cap_n in (("ref", 64), ("rust", 8), ("rust", 64)):
        s = PoolSearcher(ag, SearchConfig(k=3, n=4, p_min=0.0, seed=5), cap, dpool, pool_kind=kind, capacity=cap_n)
        rr = _copy(roots)
        acts = s.choose(rr)
        qs[(kind, cap_n)] = (acts, [r.get("q") for r in rr])
        assert s.pool.pending() == 0
    ref = qs[("ref", 64)]
    assert sum(q is not None for q in ref[1]) >= 3
    for key in (("rust", 8), ("rust", 64)):
        acts, q = qs[key]
        assert acts == ref[0], key
        for x, y in zip(ref[1], q):
            assert (x is None) == (y is None)
            if x is not None:
                np.testing.assert_allclose(x, y, atol=1e-5)


def test_play_pool_rust_equals_ref():
    """対局ループでも rust と ref は同じ手・同じ結果（先読みの種・雑音が同じ）。"""
    decks, c, o, _, _ = deck_pairs(META, 2, 5, "holdout")
    ag = _agent()
    cap = dict(max_decisions=120, max_rounds=0, life_win=True)
    rs = [play_pool(ag, "search", "plain0", decks, c, o, 5, SearchConfig(k=2, n=2, max_steps=20), cap=cap, capacity=16,
                    pool_kind=k) for k in ("ref", "rust")]
    for key in ("result", "len", "a_seat"):
        assert rs[0][key].tolist() == rs[1][key].tolist(), key
    assert rs[0]["search"]["search"]["changed"] == rs[1]["search"]["search"]["changed"]


def _choose(kind, cfg, roots, dpool, cap, per_root=None):
    ag = _agent()
    s = PoolSearcher(ag, cfg, cap, dpool, pool_kind=kind, capacity=16)
    rr = _copy(roots)
    if per_root is not None:
        for r in rr:
            r["cfg"] = per_root
    acts = s.choose(rr)
    assert s.pool.pending() == 0 and not s.busy()
    return acts, rr, s


def test_extra_worlds_gate_and_greedy_me():
    """n_extra（僅差なら世界を足す）・z_gate（雑音の内なら替えない）・rollout_greedy_me（自分の手だけ最大確率）: rust と ref で同じ、
    既定（全部 0）は今までと同じ q、根ごとの cfg でも同じ。"""
    ag = _agent()
    cap = norm_cap(dict(max_decisions=6000, max_rounds=30, life_win=False))
    roots, dpool = _roots(ag, cap, n_env=4, times=(40, 70, 106))
    base = SearchConfig(k=3, n=4, p_min=0.0, seed=5)
    _, r0, _ = _choose("rust", base, roots, dpool, cap)
    ext = SearchConfig(k=3, n=4, p_min=0.0, seed=5, n_extra=4, z_extend=1e9)  # 全部の根に 4 世界を足す
    acts_r, rr, sr = _choose("rust", ext, roots, dpool, cap)
    acts_f, rf, sf = _choose("ref", ext, roots, dpool, cap)
    # 世界ごとの q の差の SE が 0 の根（全世界で同じ値）は足さない。SE が 0 になる根の数は前に走ったテストの
    # torch の状態で変わるので、件数は rust == ref と「足した根だけ q が変わる」で見る
    assert acts_r == acts_f and sr.stats.searches > 0 and sr.stats.extended == sf.stats.extended > 0
    n_diff = 0
    for a, b, c in zip(r0, rr, rf):
        if "q" in b:
            np.testing.assert_allclose(b["q"], c["q"], atol=1e-5)
            n_diff += not np.allclose(a["q"], b["q"])  # 8 世界の平均（最初の 4 世界は同じ、足した 4 世界は別の種）
    assert n_diff == sr.stats.extended
    # 関門を無限にすると方策の 1 位から替えない
    _, rg, sg = _choose("rust", SearchConfig(k=3, n=4, p_min=0.0, seed=5, z_gate=1e9), roots, dpool, cap)
    assert sg.stats.changed == 0 and all(int(r["action"]) == int(r["cands"][0]) for r in rg if "q" in r)
    # 自分の手だけ最大確率: rust == ref、根ごとの cfg（self.cfg は既定）でも同じ
    gm = SearchConfig(k=3, n=4, p_min=0.0, seed=5, rollout_greedy_me=True)
    a1, x1, _ = _choose("rust", gm, roots, dpool, cap)
    a2, x2, _ = _choose("ref", gm, roots, dpool, cap)
    a3, x3, _ = _choose("rust", base, roots, dpool, cap, per_root=gm)
    assert a1 == a2 == a3
    diff = False
    for a, b, c, d in zip(x1, x2, x3, r0):
        if "q" in a:
            np.testing.assert_allclose(a["q"], b["q"], atol=1e-5)
            np.testing.assert_allclose(a["q"], c["q"], atol=1e-5)
            diff |= not np.allclose(a["q"], d["q"])
    assert diff


def test_oracle_uses_real_state():
    """oracle（診断専用）: 決定化しない → 試し打ちを最大確率にすると全世界で同じ値。rust == ref。"""
    ag = _agent()
    cap = norm_cap(dict(max_decisions=6000, max_rounds=30, life_win=False))
    roots, dpool = _roots(ag, cap, n_env=4, times=(40, 70, 106))
    qs = {}
    for kind in ("rust", "ref"):
        p = make_pool(kind, 16, 1, 3, cap, dpool)
        vs = []
        for i, r in enumerate(roots):
            owner = r["me"] if r["my_turn"] else 1 - r["me"]
            p.submit(r["rec"], r["base_seed"], r["me"], owner, np.array([int(r["logits"].argmax())]), 4, i, 200, oracle=True)
        pol, val = np.zeros(0, np.int64), np.zeros(0, np.float32)
        while p.pending():
            out = p.pump(pol, val)
            vs += out["done"]
            with torch.inference_mode():
                pol = ag.logits(torch.from_numpy(out["pol_obs"]), torch.from_numpy(out["pol_mask"])).argmax(-1).numpy() \
                    if len(out["pol_obs"]) else np.zeros(0, np.int64)
                val = ag.value(torch.from_numpy(out["val_obs"]), torch.from_numpy(out["val_cobs"])).numpy() \
                    if len(out["val_obs"]) else np.zeros(0, np.float32)
        vs += p.pump(pol, val)["done"]
        vs = sorted(vs, key=lambda x: x[0])
        assert len(vs) == len(roots)
        for _rid, _q, v in vs:
            np.testing.assert_allclose(v, v[0], atol=1e-6)
        qs[kind] = np.array([x[1][0] for x in vs])
    np.testing.assert_allclose(qs["rust"], qs["ref"], atol=1e-5)


def test_play_pool_independent_of_capacity():
    """根の種は (局, 何局目, 何手目) から決まる → 枠の大きさ（詰め替えの並び・待ちの長さ）を変えても同じ対局になる。"""
    decks, c, o, _, _ = deck_pairs(META, 2, 5, "holdout")
    ag = _agent()
    cap = dict(max_decisions=120, max_rounds=0, life_win=True)
    rs = [play_pool(ag, "search", "plain0", decks, c, o, 5, SearchConfig(k=2, n=2, max_steps=20), cap=cap, capacity=cn,
                    pool_kind="rust") for cn in (8, 16, 256)]
    def rows(x):  # 終わった順は枠で変わるので (局, 何局目) で並べる
        o = np.lexsort((x["ep"], x["env"]))
        return [x[k][o].tolist() for k in ("env", "ep", "result", "len", "a_seat", "first")]

    for r in rs[1:]:
        assert rows(rs[0]) == rows(r)
        assert rs[0]["search"]["search"]["changed"] == r["search"]["search"]["changed"]


def test_fast_equals_slow():
    """速い形（疎な観測・合法手のリスト・同期 1 回）は遅い形と同じ手・同じ q・同じ対局（同じ入力・同じ雑音）。"""
    ag = _agent()
    cap = norm_cap(dict(max_decisions=6000, max_rounds=30, life_win=False))
    roots, dpool = _roots(ag, cap, n_env=4, times=(40, 70, 106))
    out = []
    for fast in (False, True):
        for cfg in (SearchConfig(k=3, n=4, p_min=0.0, seed=5), SearchConfig(k=3, n=4, p_min=0.0, seed=5, rollout_greedy_me=True)):
            s = PoolSearcher(ag, cfg, cap, dpool, pool_kind="rust", capacity=8, fast=fast)
            rr = _copy(roots)
            out.append((s.choose(rr), [r.get("q") for r in rr]))
    for (a0, q0), (a1, q1) in zip(out[:2], out[2:]):
        assert a0 == a1
        for x, y in zip(q0, q1):
            assert (x is None) == (y is None)
            if x is not None:
                np.testing.assert_allclose(x, y, atol=1e-6)
    decks, c, o, _, _ = deck_pairs(META, 2, 5, "holdout")
    capg = dict(max_decisions=120, max_rounds=0, life_win=True)
    rs = [play_pool(ag, "search", "plain0", decks, c, o, 5, SearchConfig(k=2, n=2, max_steps=20), cap=capg, capacity=16,
                    pool_kind="rust", fast=f) for f in (False, True)]
    def rows(x):
        o = np.lexsort((x["ep"], x["env"]))
        return [x[k][o].tolist() for k in ("env", "ep", "result", "len", "a_seat", "first")]

    assert rows(rs[0]) == rows(rs[1])
    assert rs[0]["search"]["search"]["changed"] == rs[1]["search"]["search"]["changed"]
    assert rs[0]["search"]["search"]["searches"] == rs[1]["search"]["search"]["searches"]


def test_hand_resample_neutral_and_world_hands():
    """手札の推理: 点数が全部 0 のモデルで hand_m = n なら、選び直した世界は既定の世界と同じ（q が一致）。
    world_hands: 世界ごとに手札側の枚数は同じ、oracle は本当の札。"""
    from lookahead.handmodel import HandModel

    ag = _agent()
    cap = norm_cap(dict(max_decisions=6000, max_rounds=30, life_win=False))
    roots, dpool = _roots(ag, cap, n_env=4, times=(40, 70, 106))
    E = g.GravyVecEnv
    obs_dim = E.OBS_DIM
    # 根の obs: rec を env に戻して読む代わりに、obs は点数 0 のモデルでは使われないので 0 でよい
    for r in roots:
        r["obs"] = np.zeros(obs_dim, np.uint8)
    hm = HandModel(obs_dim, 8)
    for p_ in hm.parameters():
        torch.nn.init.zeros_(p_)
    base = SearchConfig(k=3, n=4, p_min=0.0, seed=5)
    _, r0, _ = _choose("rust", base, roots, dpool, cap)
    s = PoolSearcher(ag, SearchConfig(k=3, n=4, p_min=0.0, seed=5, hand_m=4), cap, dpool, pool_kind="rust", capacity=16,
                     hand_model=hm)
    r1 = _copy(roots)
    s.choose(r1)
    assert s.stats.hand_resampled == s.stats.searches > 0
    for a, b in zip(r0, r1):
        if "q" in a:
            np.testing.assert_allclose(a["q"], b["q"], atol=1e-6)
    p = make_pool("rust", 4, 1, 0, cap, dpool)
    for r in roots[:4]:
        tr = p.world_hands(r["rec"], r["me"], np.zeros(1, np.uint64), oracle=True)
        hs = p.world_hands(r["rec"], r["me"], np.arange(8, dtype=np.uint64))
        assert hs.shape == (8, tr.shape[1])
        assert ((hs != 0).sum(1) == (tr != 0).sum()).all()


def test_greedy_me_only_on_its_roots():
    """rollout_greedy_me を self.cfg（A）だけに付け、B の根に cfg_b（付けない）を渡したとき、B の根の q は付けない場合と同じ。"""
    ag = _agent()
    cap = norm_cap(dict(max_decisions=6000, max_rounds=30, life_win=False))
    roots, dpool = _roots(ag, cap, n_env=4, times=(40, 70, 106))
    base = SearchConfig(k=3, n=4, p_min=0.0, seed=5)
    _, r0, _ = _choose("rust", base, roots, dpool, cap)
    for fast in (False, True):
        s = PoolSearcher(ag, SearchConfig(k=3, n=4, p_min=0.0, seed=5, rollout_greedy_me=True), cap, dpool,
                         pool_kind="rust", capacity=16, fast=fast)
        rr = _copy(roots)
        for r in rr:
            r["cfg"] = base  # 全部 B の根
        s.choose(rr)
        for a, b in zip(r0, rr):
            if "q" in a:
                np.testing.assert_allclose(a["q"], b["q"], atol=1e-6)
