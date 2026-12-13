"""GravyVecEnv の局ごとのデッキ（set_deck_pool / set_deck_assign / set_first_mode / set_seed_slots と deck_id・first）のテスト:
決定性（スレッド数に依らない）、重みどおりの頻度、deck_id と終わった局の対応、差し替えは次の reset から、合法性の検査。"""
import json
import os

import numpy as np
import pytest

import gravy_py as g

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
DECK = os.path.join(ROOT, "data", "decks", "gravy_best_1207.json")
E = g.GravyVecEnv
BASE = json.load(open(DECK))
MARK = "back_alley_breakline_blue"  # 基本のリストで 1 枚。デッキを見分ける印に使う


def variant(n_mark: int, drop: str = "avast_ye_blue") -> str:
    """MARK を n_mark 枚にし、増えた分だけ drop を減らした 60 枚のデッキ（JSON 本文）。"""
    d = json.loads(json.dumps(BASE))
    diff = n_mark - d["deck"][MARK]
    d["deck"][MARK] = n_mark
    d["deck"][drop] -= diff
    assert sum(d["deck"].values()) == 60
    return json.dumps(d)


DECKS = [variant(1), variant(2), variant(3)]  # deck k は MARK が k+1 枚


def total_mark(snap_p) -> int:
    zones = ["hand", "deck", "grave", "pitch", "arsenal", "banish"]
    return sum(1 for z in zones for c in snap_p.get(z, []) if (c if isinstance(c, str) else str(c)) == MARK)


def run(env, steps, seed=0):
    a = np.zeros(env.n_envs, np.int64)
    out = []
    for t in range(steps):
        env.random_actions(a, seed * 1000 + t)
        env.step(a)
        out.append((env.obs.copy(), env.done.copy(), env.result.copy(), env.deck_id.copy(), env.first.copy()))
    return out


def test_default_tags():
    e = E(8, 1, 0)
    assert e.deck_id.shape == (8, 2) and e.deck_id.dtype == np.int32
    assert e.first.shape == (8,) and e.first.dtype == np.uint8
    assert (e.deck_id == 0).all()
    assert e.deck_pool_ids(0) == [0] and e.deck_pool_ids(1) == [0]
    with pytest.raises(ValueError):
        g.ToyVecEnv(4, 1, 0).set_deck_pool(0, [DECK])


def test_pool_deterministic_across_threads():
    def mk(th):
        e = E(200, th, 7)
        e.set_deck_pool(0, DECKS, weights=[1, 2, 3])
        e.set_deck_pool(1, DECKS[:2], ids=[10, 11])
        e.reset()
        return e

    a, b = run(mk(1), 120), run(mk(3), 120)
    for x, y in zip(a, b):
        for u, v in zip(x, y):
            np.testing.assert_array_equal(u, v)
    ids1 = np.concatenate([x[3][:, 1] for x in a])
    assert set(np.unique(ids1)) == {10, 11}


def test_weights_frequency_and_seats():
    n = 6000
    e = E(n, 2, 3)
    e.set_deck_pool(0, DECKS, weights=[1, 2, 7])
    e.set_deck_pool(1, DECKS, weights=[0, 1, 0])  # 席 1 は deck 1 だけ
    e.reset()
    f = np.bincount(e.deck_id[:, 0], minlength=3) / n
    np.testing.assert_allclose(f, [0.1, 0.2, 0.7], atol=0.025)
    assert (e.deck_id[:, 1] == 1).all()
    # 先攻は種から（ほぼ半々）
    assert 0.45 < e.first.mean() < 0.55
    # 中身も合っている: 席 0 の MARK の枚数 = deck_id + 1
    for i in range(0, n, 397):
        s = json.loads(e.describe(i))["snapshot"]
        assert total_mark(s["p1"]) == e.deck_id[i, 0] + 1
        assert total_mark(s["p2"]) == 2


def test_deck_id_matches_finished_game():
    n = 64
    e = E(n, 2, 11, max_decisions=300)
    e.set_deck_pool(-1, DECKS, ids=[100, 101, 102])
    e.reset()
    a = np.zeros(n, np.int64)
    cur = e.deck_id.copy()
    cur_first = e.first.copy()
    # 局の始めに中身から deck_id を確かめる
    for i in range(n):
        s = json.loads(e.describe(i))["snapshot"]
        assert total_mark(s["p1"]) == cur[i, 0] - 99 and total_mark(s["p2"]) == cur[i, 1] - 99
    seen = 0
    for t in range(700):
        e.random_actions(a, t)
        e.step(a)
        d = e.done.astype(bool)
        # 終わった局は、その局の始めから持っていた deck_id と先攻を出す
        np.testing.assert_array_equal(e.deck_id[d], cur[d])
        np.testing.assert_array_equal(e.first[d], cur_first[d])
        np.testing.assert_array_equal(e.deck_id[~d], cur[~d])
        seen += int(d.sum())
        if d.any():
            # 次の局の deck_id は次の手（終わっていない手）で読める。ここでは describe で中身を確かめて cur を更新する
            for i in np.flatnonzero(d):
                s = json.loads(e.describe(i))["snapshot"]
                cur[i, 0] = 99 + total_mark(s["p1"])
                cur[i, 1] = 99 + total_mark(s["p2"])
                cur_first[i] = 255  # 次の手で読む
        nd = ~d & (cur_first == 255)
        cur_first[nd] = e.first[nd]
    assert seen > n


def test_swap_takes_effect_next_reset():
    n = 32
    e = E(n, 2, 5, max_decisions=200)
    e.set_deck_pool(-1, [DECKS[0]], ids=[1])
    e.reset()
    a = np.zeros(n, np.int64)
    for t in range(10):
        e.random_actions(a, t)
        e.step(a)
    e.set_deck_pool(-1, [DECKS[2]], ids=[3])
    assert e.deck_pool_ids(0) == [3]
    for t in range(10, 600):
        e.random_actions(a, t)
        e.step(a)
        d = e.done.astype(bool)
        if not (e.episode_counts() > 0).any():
            assert (e.deck_id == 1).all()
    # 最初の局が終わった局では、終わった局は 1、新しい局は 3
    ec = e.episode_counts()
    assert (ec > 0).all()
    e.random_actions(a, 9999)
    e.step(a)
    still = ~e.done.astype(bool)
    assert (e.deck_id[still] == 3).all()


def test_assign_alternate_first_and_seed_slots():
    n = 8
    e = E(n, 2, 9, max_decisions=120)
    e.set_deck_pool(0, DECKS)
    e.set_deck_pool(1, DECKS)
    e.set_deck_assign(0, np.array([0, 1, 2, 0, 0, 2, 0, -1], np.int32))
    e.set_deck_assign(1, np.full(n, 2, np.int32))
    e.set_first_mode("alternate")
    # 局 0 と局 4 を同じ種の番号に（対比較）
    slots = np.arange(n, dtype=np.uint64)
    slots[4] = 0
    e.set_seed_slots(slots)
    e.reset()
    assert e.deck_id[:7, 0].tolist() == [0, 1, 2, 0, 0, 2, 0]
    assert (e.deck_id[:, 1] == 2).all()
    np.testing.assert_array_equal(e.first, (slots + 0) % 2)
    # 局 0 と局 4 は種もデッキも同じ → 開始局面が同じ。局 3 と局 0 は種が違う
    np.testing.assert_array_equal(e.obs[0], e.obs[4])
    s0, s4 = (json.loads(e.describe(i))["snapshot"] for i in (0, 4))
    assert s0["p1"]["deck"] == s4["p1"]["deck"] and s0["p2"]["hand"] == s4["p2"]["hand"]
    # 同じ行動なら同じ進み方
    a = np.zeros(n, np.int64)
    ep = np.zeros(n, np.int64)
    for t in range(300):
        e.random_actions(a, t)
        a[4] = a[0]
        e.step(a)
        np.testing.assert_array_equal(e.obs[0], e.obs[4])
        d = e.done.astype(bool)
        ep += d
        nd = ~d
        np.testing.assert_array_equal(e.first[nd], ((slots + ep.astype(np.uint64)) % 2)[nd])
    # 範囲外の固定・長さ違い・知らない決め方は ValueError
    with pytest.raises(ValueError):
        e.set_deck_assign(0, np.full(n, 3, np.int32))
    with pytest.raises(ValueError):
        e.set_deck_assign(0, np.zeros(n + 1, np.int32))
    with pytest.raises(ValueError):
        e.set_first_mode("coin")
    with pytest.raises(ValueError):
        e.set_seed_slots(np.zeros(3, np.uint64))
    e.set_deck_assign(-1, None)
    e.set_seed_slots(None)


def bad(mod):
    d = json.loads(json.dumps(BASE))
    mod(d)
    return json.dumps(d)


@pytest.mark.parametrize("name,deck", [
    ("59 枚", bad(lambda d: d["deck"].__setitem__("avast_ye_blue", 2))),
    ("同名 4 枚", bad(lambda d: (d["deck"].__setitem__("avast_ye_blue", 4), d["deck"].__setitem__("loan_shark_yellow", 1)))),
    ("知らないカード", bad(lambda d: d["deck"].__setitem__("no_such_card_red", 1))),
    ("メインに装備", bad(lambda d: d["deck"].__setitem__("carrion_crown", 1))),
    ("メインにトークン", bad(lambda d: d["deck"].__setitem__("gold", 1))),
    ("装備の部位が重なる", bad(lambda d: d["equip"].append("carrion_crown"))),
    ("ヒーローでない", bad(lambda d: d.__setitem__("hero", "avast_ye_blue"))),
    ("上限を超える", bad(lambda d: [d["deck"].__setitem__(k, 3) for k in list(d["deck"])])),
])
def test_illegal_decks_rejected(name, deck):
    e = E(4, 1, 0)
    before = e.deck_pool_ids(0)
    with pytest.raises(ValueError):
        e.set_deck_pool(0, [DECKS[0], deck], ids=[5, 6])
    assert e.deck_pool_ids(0) == before, "失敗したら集合は変わらない"
    with pytest.raises(ValueError):
        g.gravy_validate_deck(deck)
    g.gravy_validate_deck(DECKS[0])


def test_bad_pool_arguments():
    e = E(4, 1, 0)
    for kw in (dict(weights=[1.0]), dict(weights=[-1.0, 1.0]), dict(weights=[0.0, 0.0]), dict(ids=[1])):
        with pytest.raises(ValueError):
            e.set_deck_pool(0, DECKS[:2], **kw)
    with pytest.raises(ValueError):
        e.set_deck_pool(2, DECKS[:2])
    with pytest.raises(ValueError):
        e.set_deck_pool(0, [])
    # パスも本文も受け取る。min_cards を下げれば小さいデッキも可（おもちゃの実験用）
    e.set_deck_pool(0, [DECK, DECKS[1]])
    small = bad(lambda d: d["deck"].__setitem__("avast_ye_blue", 0))
    e.set_deck_pool(0, [small], min_cards=40)


def test_action_table_and_card_ids():
    t = g.gravy_action_table()
    assert t.shape == (E.N_ACTIONS, 3) and t.dtype == np.int32
    names = g.gravy_card_ids()
    assert names[0] == "" and names[1] == "gravy_bones_shipwrecked_looter"
    # 手札のカードの行動は (A_HAND=1, -1, カード)
    hand = t[t[:, 0] == 1]
    assert (hand[:, 2] >= 0).all() and len(np.unique(hand[:, 2])) == len(hand)
    # パス・はい・いいえ・ボタン・スロットはカードに結び付かない
    for i in range(E.N_ACTIONS):
        k = g.gravy_action_name(i).split(":")[0]
        if k in ("pass", "yes", "no", "button", "equip", "ally", "target", "arsenal_play", "order", "effect"):
            assert t[i, 2] == -1, (i, k)
        else:
            assert t[i, 2] >= 0, (i, k)
