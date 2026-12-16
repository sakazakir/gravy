"""GravyVecEnv（本物のエンジン）のテスト: 形、決定性（スレッド数・局の数に依らない）、マスク == 合法手、
打ち切り、保存→復元、デッキの指定、観測の区間の表。"""
import json
import os

import numpy as np
import pytest

import gravy_py as g

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
DECK = os.path.join(ROOT, "data", "decks", "gravy_best_1207.json")
E = g.GravyVecEnv


def run(env, steps, seed=0):
    a = np.zeros(env.n_envs, np.int64)
    out = []
    for t in range(steps):
        env.random_actions(a, seed * 1000 + t)
        env.step(a)
        out.append((env.obs.copy(), env.cobs.copy(), env.mask.copy(), env.seat.copy(), env.done.copy(),
                    env.result.copy(), env.ep_len.copy()))
    return out


def same(x, y):
    assert len(x) == len(y)
    for a, b in zip(x, y):
        for u, v in zip(a, b):
            np.testing.assert_array_equal(u, v)


def test_dims_and_layout():
    # 行動数はエンジンの表（CardView::action_table）の行数。数を直書きしない（カードの実装で種類が増えると変わる）。
    # 番号の割り当ての関係: 種類は番号順に連続した区間、カードを引数に持つ種類の区間は ビューのカードの区間（全カードのビューでは
    # カード ID 0..表の枚数-1）ぶん、A_CHOOSE はゾーン（4 ビット = 16）× それ。
    t = g.action_table()
    assert t.shape == (E.N_ACTIONS, 4)
    assert (np.diff(t[:, 0]) >= 0).all()
    mc = len(g.gravy_card_table())
    names = [g.gravy_action_name(i).split(":")[0] for i in range(E.N_ACTIONS)]
    for k in np.unique(t[:, 0]):
        rows = t[t[:, 0] == k]
        assert len({names[i] for i in np.flatnonzero(t[:, 0] == k)}) == 1  # 種類の名前は区間で 1 つ
        if (rows[:, 2] >= 0).any():
            if (rows[:, 1] >= 0).any():  # A_CHOOSE
                assert len(rows) == 16 * mc and sorted(set(rows[:, 1])) == list(range(16))
            elif names[np.flatnonzero(t[:, 0] == k)[0]] == "alt":  # v2: A_ALT（組の番号 1..3 × カード）
                assert len(rows) == 3 * mc and list(rows[:, 2]) == list(range(mc)) * 3
                assert list(rows[:, 3]) == [1] * mc + [2] * mc + [3] * mc
            else:
                assert len(rows) == mc and list(rows[:, 2]) == list(range(mc))
    assert names[0] == "pass" and "choose" in names
    # カード表の枚数は ID の上限に収まる（行動の引数のカードは 8 ビット）
    assert len(g.gravy_card_table()) <= g.GRAVY_MAX_CARD_ID + 1
    lay = g.gravy_obs_layout()
    assert sum(n for _, n, _ in lay) == E.OBS_DIM
    assert sum(n for _, n, _ in g.gravy_critic_layout()) == E.COBS_DIM
    assert all(m >= 1 for _, _, m in lay)
    assert g.GRAVY_OBS_VERSION >= 1
    e = E(8, 1, 0)
    assert e.obs.shape == (8, E.OBS_DIM) and e.mask.shape == (8, E.N_ACTIONS)


def test_deterministic_across_threads_and_batch():
    a = run(E(300, 1, 42), 150)
    b = run(E(300, 3, 42), 150)
    same(a, b)
    c = run(E(300, 2, 43), 3)
    assert any(not np.array_equal(x[0], y[0]) for x, y in zip(a[:3], c))
    # 局 i の進み方は (種, i, 自分の手) だけで決まる: 7 局と 300 局で先頭 7 局が同じ
    small, big = E(7, 1, 42), E(300, 2, 42)
    for t in range(100):
        act = np.zeros(300, np.int64)
        big.random_actions(act, t)
        small.step(act[:7].copy())
        big.step(act)
        np.testing.assert_array_equal(small.obs, big.obs[:7])
        np.testing.assert_array_equal(small.mask, big.mask[:7])


def test_mask_equals_legal_and_progress():
    e = E(64, 2, 5)
    a = np.zeros(64, np.int64)
    for t in range(400):
        m = e.mask.sum(1)
        assert m.min() >= 2, "自動進行の後は合法手が 2 つ以上"
        if t % 50 == 0:
            for i in range(0, 64, 9):
                d = json.loads(e.describe(i))
                idx = sorted(x["index"] for x in d["legal"])
                assert idx == sorted(np.flatnonzero(e.mask[i]).tolist()), "マスク == legal()"
                assert d["seat"] == int(e.seat[i])
        e.random_actions(a, t)
        e.step(a)  # マスクの手なら必ず進む（パニックしない）
    assert e.episode_counts().sum() >= 0


def test_illegal_rejected():
    e = E(4, 1, 0)
    a = np.zeros(4, np.int64)
    e.random_actions(a, 0)
    bad = a.copy()
    bad[1] = int(np.flatnonzero(e.mask[1] == 0)[0])
    with pytest.raises(ValueError):
        e.step(bad)


def test_games_finish_and_results():
    e = E(256, 2, 3, max_decisions=2000)
    hist = run(e, 1500)
    dones = np.stack([h[4] for h in hist])
    res = np.stack([h[5] for h in hist])
    lens = np.stack([h[6] for h in hist])
    assert dones.sum() > 256
    assert set(np.unique(res[dones == 1])) <= {-1, 0, 1}
    assert lens[dones == 1].max() <= 2000
    np.testing.assert_array_equal(e.episode_counts(), dones.sum(0))
    # 引き分けは打ち切りだけから来る（エンジンの引き分けはまれ）。打ち切りの数 <= 引き分けの数
    assert e.truncated_counts().sum() <= (res[dones == 1] == 0).sum()
    turns = e.last_turns()
    assert turns[e.episode_counts() > 0].min() >= 1


def test_truncation():
    e = E(128, 2, 1, max_decisions=30)
    hist = run(e, 100)
    dones = np.stack([h[4] for h in hist])
    res = np.stack([h[5] for h in hist])
    lens = np.stack([h[6] for h in hist])
    assert lens.max() <= 30
    tr = int(e.truncated_counts().sum())
    assert tr > 0.8 * dones.sum()
    # 打ち切りは引き分け（result 0）
    assert (res[dones == 1] == 0).sum() >= tr
    assert (lens[(dones == 1)] == 30).sum() >= tr


def test_round_cap_life_win():
    # ラウンドの上限: 同じ種なら、決め方（引き分け / ライフの多い席の勝ち）が違っても同じ手で同じ長さの局になる
    def play(**kw):
        e = E(128, 2, 4, max_decisions=100000, max_rounds=3, **kw)
        hist = run(e, 400)
        dones = np.stack([h[4] for h in hist])
        res = np.stack([h[5] for h in hist])
        lens = np.stack([h[6] for h in hist])
        return e, dones, res, lens

    e0, d0, r0, l0 = play()
    e1, d1, r1, l1 = play(life_win=True)
    np.testing.assert_array_equal(d0, d1)
    np.testing.assert_array_equal(l0, l1)
    assert d0.sum() > 128
    tr = int(e0.truncated_counts().sum())
    assert tr > 0.9 * d0.sum() and tr == int(e1.truncated_counts().sum())
    assert e0.last_turns()[e0.episode_counts() > 0].max() <= 3
    # 引き分けの決め方では打ち切りは全部 0。ライフの決め方では同じ局の一部に勝敗が付き、残り（同点）は 0 のまま
    assert (r0[d0 == 1] == 0).sum() >= tr
    nz = (r1[d1 == 1] != 0).sum()
    assert nz > 0.2 * tr
    assert ((r0 != 0) & (r1 != r0)).sum() == 0  # 上限の前に決着した局は変わらない
    with pytest.raises(ValueError):
        E(2, 1, 0, max_round=3)


def test_state_roundtrip():
    e = E(50, 2, 5)
    run(e, 77)
    st = e.get_state()
    a = run(e, 60, seed=9)
    f = E(50, 1, 999)
    f.set_state(st)
    b = run(f, 60, seed=9)
    same(a, b)
    with pytest.raises(ValueError):
        E(51, 1, 0).set_state(st)


def test_decks_arguments():
    a = run(E(16, 1, 0), 30)
    b = run(E(16, 1, 0, decks=DECK), 30)
    c = run(E(16, 1, 0, decks=[DECK, DECK]), 30)
    same(a, b)
    same(a, c)
    with pytest.raises(ValueError):
        E(4, 1, 0, decks="/nonexistent.json")
    with pytest.raises(ValueError):
        E(4, 1, 0, unknown=1)
    with pytest.raises(ValueError):
        E(4, 1, 0, decks=[DECK, DECK, DECK])
    with pytest.raises(ValueError):
        g.ToyVecEnv(4, 1, 0, decks=DECK)


def test_seat_view_is_relative():
    # 手番の席から見た観測: i_act（自分が判断する）は常に 1
    lay = g.gravy_obs_layout()
    off = 0
    for name, n, _ in lay:
        if name == "i_act":
            break
        off += n
    e = E(64, 2, 0)
    a = np.zeros(64, np.int64)
    for t in range(50):
        assert (e.obs[:, off] == 1).all()
        e.random_actions(a, t)
        e.step(a)


def _counts(d):
    """席ごとのカードの総数（全ゾーン。決定化で保存される）。"""
    out = []
    for k in ("p1", "p2"):
        p = d["snapshot"][k]
        out.append(sum(len(p[z]) for z in ("hand", "deck", "grave", "banish", "pitch", "arsenal", "auras", "items", "allies")))
    return out


def test_determinized_obs_and_determinize():
    """determinized_obs: 局を複製して決定化した局面の観測。viewer の観測は 1 バイトも変わらず、元の局の状態も変わらない。
    相手の隠れ札（critic 用の追加）は種によって変わる。determinize（その場で書き換え）は札の総数と viewer の観測を保つ。"""
    env = E(4, 1, 3, decks=[DECK, DECK])
    a = np.zeros(4, np.int64)
    n_diff = n = 0
    for t in range(240):
        env.random_actions(a, 77 + t)
        env.step(a)
        if t % 12:
            continue
        st = bytes(env.get_state())
        for i in range(4):
            v = int(env.seat[i])
            o, c = env.determinized_obs(i, v, [1, 2, 3, 4])
            assert o.shape == (4, E.OBS_DIM) and c.shape == (4, E.COBS_DIM)
            assert (o == env.obs[i]).all()   # viewer の観測は変わらない
            n += 1
            n_diff += int(any((c[k] != c[0]).any() for k in range(1, 4)))
        assert bytes(env.get_state()) == st   # 元の局は変えない
        # その場の決定化は複製した VecEnv で
        e2 = E(4, 1, 3, decks=[DECK, DECK])
        e2.set_state(st)
        before = [json.loads(e2.describe(i)) for i in range(4)]
        obs0 = e2.obs.copy()
        for i in range(4):
            e2.determinize(i, int(e2.seat[i]), 1000 + t + i)
        for i in range(4):
            d = json.loads(e2.describe(i))
            assert _counts(d) == _counts(before[i])
            assert (e2.obs[i] == obs0[i]).all()
            assert e2.mask[i].sum() >= 1
    assert n_diff > n // 4, (n_diff, n)   # 隠れ札は実際に並べ直される
    with pytest.raises(ValueError):
        env.determinized_obs(9, 0, [1])
    with pytest.raises(ValueError):
        env.determinized_obs(0, 2, [1])


def test_levia_rules_active_in_vecenv():
    """PR #22 再レビュー R1: 席を入れ替える reset でも Game.feat（前の Game.v2）が立ち、Levia の処理（追放からのプレイ・Gate の起動）が
    合法手に出る。無作為の手で数百手が止まらずに進む。"""
    lev = os.path.join(ROOT, "data", "decks_levia", "levia_k2_b.json")
    e = E(64, 2, 7, decks=[lev, lev], max_decisions=3000)
    a = np.zeros(64, np.int64)
    kinds = set()
    for t in range(400):
        if t % 2 == 0:
            for i in range(64):
                for x in json.loads(e.describe(i))["legal"]:
                    n = x.get("action") or {}
                    if isinstance(n, dict):
                        if n.get("from") == "banish":
                            kinds.add("banish")
                        if n.get("t") == "aura":
                            kinds.add("aura")
        e.random_actions(a, t)
        e.step(a)
    assert kinds == {"banish", "aura"}, kinds
