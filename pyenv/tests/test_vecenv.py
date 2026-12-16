"""gravy_py の VecEnv（配管）のテスト。おもちゃのゲームで確かめる。"""
import numpy as np
import pytest

import gravy_py as g


def run(env, steps, seed=0):
    """無作為の手で steps 回進め、各回のバッファの写しを返す。"""
    a = np.zeros(env.n_envs, np.int64)
    out = []
    for t in range(steps):
        env.random_actions(a, seed * 1000 + t)
        env.step(a)
        out.append((env.obs.copy(), env.cobs.copy(), env.mask.copy(), env.seat.copy(), env.done.copy(),
                    env.result.copy(), env.ep_len.copy(), a.copy()))
    return out


def same(x, y):
    assert len(x) == len(y)
    for a, b in zip(x, y):
        for u, v in zip(a, b):
            np.testing.assert_array_equal(u, v)


def test_shapes_and_inplace():
    e = g.ToyVecEnv(100, 2, 0)
    assert e.obs.shape == (100, g.ToyVecEnv.OBS_DIM) and e.obs.dtype == np.uint8
    assert e.cobs.shape == (100, g.ToyVecEnv.COBS_DIM)
    assert e.mask.shape == (100, g.ToyVecEnv.N_ACTIONS)
    assert e.result.dtype == np.int8 and e.ep_len.dtype == np.int32
    obs = e.obs  # 同じ配列がその場で書き換わる
    before = obs.copy()
    run(e, 3)
    assert e.obs is not None and np.shares_memory(obs, e.obs)
    assert not np.array_equal(before, obs)


@pytest.mark.parametrize("cls", [g.ToyVecEnv, g.ToyBigVecEnv])
def test_deterministic_across_threads(cls):
    # 局の数をチャンクの境目にかからない半端な値にし、スレッド数 1 と 3 で一致を見る
    a = run(cls(1000, 1, 42), 120)
    b = run(cls(1000, 3, 42), 120)
    same(a, b)
    c = run(cls(1000, 2, 43), 5)
    assert any(not np.array_equal(x[0], y[0]) for x, y in zip(a[:5], c))


def test_env_independent_of_batch_size():
    # 局 i の進み方は (種, i, 自分の手) だけで決まる: 8 局と 300 局で先頭 8 局が同じ
    small, big = g.ToyVecEnv(8, 1, 7), g.ToyVecEnv(300, 2, 7)
    for t in range(200):
        a = np.zeros(300, np.int64)
        big.random_actions(a, t)
        small.step(a[:8].copy())
        big.step(a)
        np.testing.assert_array_equal(small.obs, big.obs[:8])
        np.testing.assert_array_equal(small.done, big.done[:8])


def test_illegal_action_rejected():
    e = g.ToyVecEnv(16, 1, 0)
    a = np.zeros(16, np.int64)
    e.random_actions(a, 0)
    bad = a.copy()
    illegal = np.flatnonzero(e.mask[3] == 0)[0]
    bad[3] = illegal
    obs3 = e.obs[3].copy()
    with pytest.raises(ValueError, match="1 局"):
        e.step(bad)
    np.testing.assert_array_equal(e.obs[3], obs3)  # 非合法の局は進めない
    with pytest.raises(ValueError):
        e.step(np.zeros(15, np.int64))
    with pytest.raises(ValueError):
        e.step(np.full(16, 10_000, np.int64))


def test_step_skip_neg():
    """skip_neg=True: 行動 −1 の局は進めずエラーにもしない。ほかの局は普通に進む。−1 以外の非合法はエラーのまま。"""
    e = g.ToyVecEnv(8, 2, 0)
    f = g.ToyVecEnv(8, 2, 0)
    a = np.zeros(8, np.int64)
    e.random_actions(a, 0)
    obs2 = e.obs[2].copy()
    a2 = a.copy()
    a2[2] = -1
    e.step(a2, skip_neg=True)
    np.testing.assert_array_equal(e.obs[2], obs2)
    assert e.done[2] == 0
    f.step(a)
    keep = np.arange(8) != 2
    np.testing.assert_array_equal(e.obs[keep], f.obs[keep])
    with pytest.raises(ValueError):  # 既定では −1 も非合法
        e.step(a2)
    a3 = a2.copy()
    e.random_actions(a3, 1)
    a3[2] = -1
    a3[5] = -2
    with pytest.raises(ValueError, match="1 局"):
        e.step(a3, skip_neg=True)


def test_auto_reset_and_results():
    e = g.ToyVecEnv(512, 2, 3)
    hist = run(e, 300)
    dones = np.stack([h[4] for h in hist])
    res = np.stack([h[5] for h in hist])
    lens = np.stack([h[6] for h in hist])
    assert dones.sum() > 1000
    assert set(np.unique(res[dones == 1])) <= {-1, 0, 1}
    assert np.all(res[dones == 0] == 0) and np.all(lens[dones == 0] == 0)
    assert np.all(lens[dones == 1] > 0)
    np.testing.assert_array_equal(e.episode_counts(), dones.sum(0))
    # 局の長さ（step の回数）は 1 局目について観測の通しと合う
    first_done = dones.argmax(0)
    has = dones.any(0)
    np.testing.assert_array_equal(lens[first_done[has], np.flatnonzero(has)], first_done[has] + 1)
    # 平均の手数がおもちゃの想定（30〜100）に入る
    assert 30 <= lens[dones == 1].mean() <= 100
    # 自動進行の後は合法手が 2 つ以上、次に動く席は可変（同じ席が続くことがある）
    masks = np.stack([h[2] for h in hist])
    assert masks.sum(-1).min() >= 2
    seats = np.stack([h[3] for h in hist])
    cont = (seats[1:] == seats[:-1]) & (dones[1:] == 0)
    assert 0.01 < cont.mean() < 0.9


def test_state_roundtrip():
    e = g.ToyVecEnv(200, 2, 5)
    run(e, 37)
    st = e.get_state()
    a = run(e, 50, seed=9)
    f = g.ToyVecEnv(200, 1, 999)  # 別の種で作っても状態で上書きされる
    f.set_state(st)
    b = run(f, 50, seed=9)
    same(a, b)
    with pytest.raises(ValueError):
        g.ToyVecEnv(201, 1, 0).set_state(st)


def test_big_padding_never_legal():
    e = g.ToyBigVecEnv(64, 2, 0)
    assert (e.OBS_DIM, e.N_ACTIONS) == (600, 400)
    hist = run(e, 50)
    for h in hist:
        assert h[2][:, 13:].sum() == 0 and h[0][:, 14:].sum() == 0


def test_run_random_counts_games():
    e = g.ToyVecEnv(256, 2, 0)
    n = e.run_random(400, 1)
    assert n == e.episode_counts().sum() and n > 256 * 3
