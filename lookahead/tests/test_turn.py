"""今のターンの終わりまでの先読み（lookahead/turn.py）: 隠れ札を読まないこと、手が合法なこと、対戦の数え方。"""
import os

import numpy as np
import pytest
import torch

from lookahead import compare as C
from lookahead.turn import HDR, SearchConfig, TurnSearcher, _layout_offset, split_records
from train import decks as D
from train.envs import _import_gravy_py, cap_env_kwargs, make_env
from train.ladder import DEFAULT_CAP, deck_pairs, norm_cap
from train.model import Agent, build_net

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
META = os.path.join(ROOT, "data", "decks_meta", "mirror_1207.json")
g = _import_gravy_py()


def _agent():
    torch.manual_seed(0)
    E = g.GravyVecEnv
    return Agent(build_net(E.OBS_DIM, E.COBS_DIM, E.N_ACTIONS, width=64, depth=1))


def _env_at_midgame(steps=120, seed=3):
    decks, c, o, _, _ = deck_pairs(META, 1, seed, "holdout")
    cap = norm_cap(DEFAULT_CAP)
    env = make_env("gravy", 1, 1, seed, **cap_env_kwargs(cap))
    pool = [D.dumps(x) for x in decks]
    env.set_deck_pool(0, pool)
    env.set_deck_pool(1, pool)
    env.set_deck_assign(0, c.astype(np.int32))
    env.set_deck_assign(1, o.astype(np.int32))
    env.reset()
    a = np.zeros(1, np.int64)
    for t in range(steps):
        env.random_actions(a, 1000 + t)
        env.step(a)
        assert not env.done[0]
    return env, pool, cap


def test_worlds_keep_viewer_obs_and_redeal_hidden():
    env, pool, cap = _env_at_midgame()
    me = int(env.seat[0])
    s = TurnSearcher(_agent(), SearchConfig(n=8), cap, pool)
    base, recs = split_records(env.get_state())
    obs0 = env.obs[0].copy()
    real_cobs = env.cobs[0].copy()
    diff_cobs = 0
    chk = s._env(1)
    for w in range(8):
        rec = s._determinize(recs[0], base, me, 77 + w)
        chk.set_state(s._blob([rec], base))
        # 見ている席の観測は 1 バイトも変わらない（見えている情報は同じ）
        assert (chk.obs[0] == obs0).all()
        # critic 用の追加（隠れ札を含む）は世界ごとに変わる = 本当の隠れ札ではなく引き直したもの
        diff_cobs += int((chk.cobs[0] != real_cobs).any())
    assert diff_cobs >= 6
    # 元の局は変わらない
    assert env.get_state()[HDR:] == recs[0]


def test_choose_returns_legal_and_does_not_touch_real_game():
    env, pool, cap = _env_at_midgame(steps=60)
    ag = _agent()
    s = TurnSearcher(ag, SearchConfig(k=4, n=4, p_min=0.0), cap, pool)
    off = _layout_offset("my_turn")
    for t in range(40):
        before = env.get_state()
        base, recs = split_records(before)
        with torch.inference_mode():
            lg = ag.logits(torch.from_numpy(env.obs[:1]), torch.from_numpy(env.mask[:1])).float()[0]
        root = dict(rec=recs[0], base_seed=base, me=int(env.seat[0]), my_turn=int(env.obs[0, off]), logits=lg)
        a = s.choose([root])[0]
        assert env.get_state() == before
        assert env.mask[0, a] == 1
        if "q" in root:
            assert len(root["cands"]) <= 4 and np.all(np.abs(root["q"]) <= 1.0)
        env.step(np.array([a], np.int64))
        if env.done[0]:
            break
    assert s.stats.searches > 0
    assert s.stats.leaves_value + s.stats.leaves_terminal + s.stats.leaves_cap == len(s.stats.depth_hist)


@pytest.mark.slow
def test_compare_counts_both_seats():
    decks, c, o, _, _ = deck_pairs(META, 2, 5, "holdout")
    ag = _agent()
    rows = C.play(ag, "search", "plain1", decks, c, o, 5, SearchConfig(k=2, n=2, max_steps=20),
                  cap=dict(max_decisions=6000, max_rounds=3, life_win=True))
    assert len(rows["result"]) == 4
    assert sorted(rows["a_seat"].tolist()) == [0, 0, 1, 1]
    assert rows["search"]["search"]["searches"] > 0
