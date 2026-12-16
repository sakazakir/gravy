"""測る道具（lookahead/bench_pool.py）: q の比べ方、得点の数え方、時間の内訳を付けた TurnSearcher が同じ手を選ぶこと。"""
import numpy as np
import pytest
import torch

from lookahead import bench_pool as B
from lookahead.tests.test_turn import _agent, _env_at_midgame
from lookahead.turn import SearchConfig, TurnSearcher, _layout_offset, split_records


def test_q_compare_identical_and_shifted():
    qa = [np.array([0.1, 0.3]), np.array([-0.2, 0.0, 0.5]), np.array([0.4, -0.1])]
    r = B.q_compare(qa, qa)
    assert r["diff_mean"] == 0 and r["corr"] == pytest.approx(1) and r["delta_sign_agree"] == 1 and r["argmax_agree"] == 1
    r = B.q_compare(qa, [x + 0.1 for x in qa])  # 一様にずらすと差の平均だけ動き、根の中の差は同じ
    assert r["diff_mean"] == pytest.approx(-0.1) and r["delta_corr"] == pytest.approx(1)


def test_score_draw_is_one_third():
    rows = dict(result=np.array([1, 0, -1]), first=np.array([0, 1, 0]), turns=np.array([5, 6, 7]), trunc=np.zeros(3, np.int64))
    s = B.score(rows)
    assert s["games"] == 3 and s["gravy_score"] == pytest.approx((1 + 1 / 3) / 3) and s["draws"] == 1


def test_unknown_searcher_name():
    with pytest.raises(ValueError):
        B.make_searcher("nope", None, SearchConfig(), {}, [])


def test_timed_turn_searcher_same_choice_and_counts():
    env, pool, cap = _env_at_midgame(steps=60)
    ag = _agent()
    cfg = SearchConfig(k=4, n=4, p_min=0.0, seed=3)
    plain = TurnSearcher(ag, cfg, cap, pool)
    timed = B.make_searcher("turn", ag, cfg, cap, pool)
    off = _layout_offset("my_turn")
    base, recs = split_records(env.get_state())
    with torch.inference_mode():
        lg = ag.logits(torch.from_numpy(env.obs[:1]), torch.from_numpy(env.mask[:1])).float()[0]

    def root():
        return dict(rec=recs[0], base_seed=base, me=int(env.seat[0]), my_turn=int(env.obs[0, off]), logits=lg)

    ra, rb = root(), root()
    assert plain.choose([ra]) == timed.choose([rb])
    assert "q" in ra and np.allclose(ra["q"], rb["q"])  # 時間を測る包みは結果を変えない
    t = B._timing(timed, timed.stats.sec)
    assert t["infer_calls"] > 0 and t["sample_calls"] > 0 and t["engine_calls"] > 0
