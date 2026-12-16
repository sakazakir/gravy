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


def test_sample_legal_reproducible_and_matches_policy():
    """試し打ちの抽選: 塞いだ手は出ない、同じ種なら同じ手、頻度は方策の確率に近い。"""
    _, pool, cap = _env_at_midgame(steps=10)
    lg = torch.full((4000, 6), -1e9)
    lg[:, [1, 3, 4]] = torch.log(torch.tensor([0.2, 0.5, 0.3]))
    a = TurnSearcher(_agent(), SearchConfig(seed=5), cap, pool)._sample(lg)
    b = TurnSearcher(_agent(), SearchConfig(seed=5), cap, pool)._sample(lg)
    assert (a == b).all()
    assert set(np.unique(a).tolist()) <= {1, 3, 4}
    freq = np.bincount(a, minlength=6)[[1, 3, 4]] / len(a)
    assert np.allclose(freq, [0.2, 0.5, 0.3], atol=0.03)


@pytest.mark.slow
def test_compare_counts_both_seats():
    decks, c, o, _, _ = deck_pairs(META, 2, 5, "holdout")
    ag = _agent()
    rows = C.play(ag, "search", "plain1", decks, c, o, 5, SearchConfig(k=2, n=2, max_steps=20),
                  cap=dict(max_decisions=6000, max_rounds=3, life_win=True))
    assert len(rows["result"]) == 4
    assert sorted(rows["a_seat"].tolist()) == [0, 0, 1, 1]
    assert rows["search"]["search"]["searches"] > 0


def test_env_picker_for_play_screen():
    from lookahead.picker import EnvPicker

    env, pool, _ = _env_at_midgame(steps=40)
    pk = EnvPicker(_agent(), pool, SearchConfig(k=3, n=2, p_min=0.0), cap=None)   # 対戦画面と同じく打ち切りなし
    for _ in range(20):
        before = env.get_state()
        a = pk(env)
        assert env.get_state() == before and env.mask[0, a] == 1
        env.step(np.array([a], np.int64))
        if env.done[0]:
            break
    assert pk.searcher.stats.searches > 0


def test_play_game_uses_env_picker():
    from play.game import AI, Game

    calls = []

    def agent(o, m):
        raise AssertionError("先読みの AI は局面で呼ぶ")

    def pick_env(env):
        calls.append(1)
        return int(np.flatnonzero(env.mask[0])[0])
    agent.uses_env = True
    agent.pick_env = pick_env
    d = os.path.join(ROOT, "play", "decks")
    deck = os.path.join(d, sorted(x for x in os.listdir(d) if x.endswith(".json"))[0])
    g = Game(deck, deck, human_first=False, agent=agent, seed=1)
    assert calls and (g.over is not None or int(g.env.seat[0]) != AI)


def test_play_app_wiring(tmp_path):
    from play.game import MAX_DECISIONS
    from play.server import App

    E = g.GravyVecEnv
    net = build_net(E.OBS_DIM, E.COBS_DIM, E.N_ACTIONS, width=32, depth=1)
    ck = tmp_path / "tiny.pt"
    torch.save({"net_config": net.config, "model": net.state_dict(), "args": {}}, ck)
    app = App(str(ck), [os.path.join(ROOT, "play", "decks")], str(tmp_path / "r.jsonl"), None, "tiny", None, lookahead=True)
    assert app.picker is not None and app.lookahead_label
    assert app.picker.searcher.cap_kw["max_decisions"] == MAX_DECISIONS   # 本物の対局と同じ打ち切り
    assert getattr(app.agent(False), "uses_env", False)        # 確率どおりの対局は先読み
    assert not getattr(app.agent(True), "uses_env", False)     # 最大確率の対局は先読みなし
    d = app.decks[0]["id"]
    assert app.new_game("g", {"human_deck": d, "ai_deck": d, "first": "ai", "greedy": True}) is None
    assert app.games["g"].meta["lookahead"] is False and "先読み" not in app.games["g"].meta["ckpt"]
    assert app.new_game("h", {"human_deck": d, "ai_deck": d, "first": "ai"}) is None
    assert app.games["h"].meta["lookahead"] is True


def test_play_app_old_checkpoint(tmp_path):
    from play.server import App

    E = g.GravyVecEnv
    paths = []
    for nm in ("new.pt", "old.pt"):
        net = build_net(E.OBS_DIM, E.COBS_DIM, E.N_ACTIONS, width=32, depth=1)
        paths.append(tmp_path / nm)
        torch.save({"net_config": net.config, "model": net.state_dict(), "args": {}}, paths[-1])
    app = App(str(paths[0]), [os.path.join(ROOT, "play", "decks")], str(tmp_path / "r.jsonl"), None, "new", None, lookahead=True,
              ckpt_old=str(paths[1]), old_label="old it1")
    assert not getattr(app.agent(False, old=True), "uses_env", False)   # 古い AI は先読みなし
    d = app.decks[0]["id"]
    assert app.new_game("g", {"human_deck": d, "ai_deck": d, "first": "ai", "old": True}) is None
    m = app.games["g"].meta
    assert m["old"] is True and m["ckpt"] == "old it1" and m["lookahead"] is False
    assert app.new_game("h", {"human_deck": d, "ai_deck": d, "first": "ai"}) is None
    assert app.games["h"].meta["old"] is False and app.games["h"].meta["lookahead"] is True


def test_distill_targets_do_not_overwrite_action_zero():
    from lookahead.distill import targets

    class Net:
        def logits(self, o, m):
            return torch.zeros(1, 5).masked_fill(m == 0, -1e9)

    cands = torch.tensor([[3, 0, -1, -1]])
    q = torch.tensor([[0.9, 0.1, 0.0, 0.0]])
    t, p = targets(Net(), None, torch.ones(1, 5, dtype=torch.uint8), cands, q, 10.0)
    # 行動 0（パス）は自分の q（0.1）で、詰めの −1 の qbar に上書きされない → 3 > 0 で、0 は候補でない手（qbar = 0.5）より低い
    assert t[0, 3] > t[0, 1] > t[0, 0]
