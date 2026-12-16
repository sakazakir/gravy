"""カードのビュー（案 2）: GravyVecEnv・RolloutPool に view を渡すと、観測と行動番号がビューのカードだけで作られる。
同じ局が同じに進み（ローカル番号は ID 順なので合法手の並びも同じ）、観測は全カードの観測をビューのカードへ並べ替えたもの。"""
import json
import os

import numpy as np
import pytest

import gravy_py as g

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
DECK = os.path.join(ROOT, "data", "decks", "gravy_best_1207.json")
LEVIA = os.path.join(ROOT, "data", "decks", "levia_1207", "l01.json")
E = g.GravyVecEnv


def deck_names(*paths):
    out = set()
    for p in paths:
        d = json.load(open(p))
        out |= {d["hero"], *(d.get("weapons") or []), *(d.get("equip") or []), *[k for k, n in d["deck"].items() if n]}
    return sorted(out)


def seg_maps(view):
    """(全カードの並びの添字, ビューの並びの添字) の組（観測＋critic の追加。カードの区間はカードの名前で、他は同じ位置）と、
    ビューの「その他」の添字。"""
    info = g.gravy_view_info(view)
    ids = info["ids"]
    lf = list(g.gravy_obs_layout()) + list(g.gravy_critic_layout())
    lv = list(g.gravy_obs_layout(view)) + list(g.gravy_critic_layout(view))
    kinds = g.gravy_obs_seg_kinds(view)
    assert [x[0] for x in lf] == [x[0] for x in lv] and kinds == g.gravy_obs_seg_kinds()
    fi, vi, other = [], [], []
    pf = pv = 0
    for (name, nf, _), (_, nv, _), k in zip(lf, lv, kinds):
        if k == "count":
            for l in range(1, info["n"] + 1):
                fi.append(pf + ids[l] - 1)
                vi.append(pv + l - 1)
            if info["has_other"]:
                other.append(pv + info["n"])
        elif k == "onehot":
            fi.append(pf)
            vi.append(pv)
            for l in range(1, info["n"] + 1):
                fi.append(pf + ids[l])
                vi.append(pv + l)
            if info["has_other"]:
                other.append(pv + info["n"] + 1)
        elif k == "index":
            fi += range(pf, pf + nf)
            vi += range(pv, pv + nv)
        pf += nf
        pv += nv
    assert pv == info["obs_dim"] + info["cobs_dim"]
    return np.array(fi), np.array(vi), np.array(other, dtype=np.int64)


def action_names(view):
    return [g.gravy_action_name(i, view) for i in range(g.gravy_view_info(view)["n_actions"])]


def test_view_env_same_games_and_mapped_obs():
    view = deck_names(DECK, LEVIA)
    info = g.gravy_view_info(view)
    assert info["has_other"] and not info["is_all"] and info["n"] < len(g.gravy_card_table()) - 1
    assert "gold" in info["cards"]  # トークンは常に入る
    full = E(16, 2, 5, decks=[DECK, LEVIA])
    small = E(16, 2, 5, decks=[DECK, LEVIA], view=view)
    assert (small.obs_dim, small.cobs_dim, small.n_actions) == (info["obs_dim"], info["cobs_dim"], info["n_actions"])
    assert small.obs.shape == (16, info["obs_dim"]) and small.mask.shape == (16, info["n_actions"])
    assert (full.obs_dim, full.n_actions) == (E.OBS_DIM, E.N_ACTIONS) and small.obs_dim < E.OBS_DIM
    assert small.view == info["names"] and g.gravy_view_info(small.view)["names"] == info["names"]
    fi, vi, other = seg_maps(view)
    nf, ns = action_names(None), action_names(view)
    af, av = np.zeros(16, np.int64), np.zeros(16, np.int64)
    for t in range(60):
        xf = np.concatenate([full.obs, full.cobs], 1)
        xs = np.concatenate([small.obs, small.cobs], 1)
        np.testing.assert_array_equal(xf[:, fi], xs[:, vi])
        assert not xs[:, other].any()
        assert (xf.astype(np.int64).sum(1) == xs.astype(np.int64).sum(1)).all()  # ビューに無いカードが落ちていない
        for i in range(16):
            assert sorted(nf[j] for j in np.flatnonzero(full.mask[i])) == sorted(ns[j] for j in np.flatnonzero(small.mask[i]))
        full.random_actions(af, t)
        small.random_actions(av, t)
        assert [nf[a] for a in af] == [ns[a] for a in av]
        full.step(af)
        small.step(av)
        np.testing.assert_array_equal(full.seat, small.seat)
        np.testing.assert_array_equal(full.done, small.done)
        np.testing.assert_array_equal(full.result, small.result)
    # 状態の保存・復元（ビューは設定なので状態に入らない）
    st = small.get_state()
    small.set_state(st)


def test_view_rejects_outside_decks_and_bad_names():
    view = deck_names(DECK)
    with pytest.raises(ValueError, match="ビューに無い"):
        E(2, 1, 0, decks=[DECK, LEVIA], view=view)
    e = E(2, 1, 0, decks=DECK, view=view)
    with pytest.raises(ValueError, match="ビューに無い"):
        e.set_deck_pool(1, [LEVIA])
    with pytest.raises(ValueError):
        E(2, 1, 0, decks=DECK, view=["no_such_card"])
    # ID の列でも同じビュー
    ids = [g.gravy_card_ids().index(n) for n in view]
    assert E(2, 1, 0, decks=DECK, view=ids).view == e.view
    # 全カードのビューの名前の列は全カードと同じ
    assert g.gravy_view_info(g.gravy_view_info()["names"])["n_actions"] == E.N_ACTIONS


def test_view_tables():
    view = deck_names(DECK)
    info = g.gravy_view_info(view)
    t = g.action_table(view)
    assert t.shape == (info["n_actions"], 4)
    cb = info["width"] + 1
    assert (t[t[:, 0] == 1][:, 2] == np.arange(cb)).all()  # A_HAND はローカル番号 0..幅
    assert g.gravy_action_name(int(np.flatnonzero(t[:, 0] == 1)[-1]), view) == "hand:<other>"
    lay = g.gravy_obs_layout(view)
    assert sum(n for _, n, _ in lay) == info["obs_dim"]
    assert sum(n for _, n, _ in g.gravy_critic_layout(view)) == info["cobs_dim"]
    # 「その他」を置かない指定（カード表が増えた後に古い全カードのビューを作り直す形）
    no = g.gravy_view_info(view + ["<no-other>"])
    assert not no["has_other"] and no["width"] == no["n"] == info["n"] and no["names"][-1] == "<no-other>"


def test_rollout_pool_view():
    import sys

    sys.path.insert(0, ROOT)
    view = deck_names(DECK)
    info = g.gravy_view_info(view)
    pool = g.RolloutPool(8, 1, 0, decks=DECK, view=view)
    assert (pool.obs_dim, pool.cobs_dim, pool.n_actions) == (info["obs_dim"], info["cobs_dim"], info["n_actions"])
    env = E(4, 1, 3, decks=DECK, view=view)
    a = np.zeros(4, np.int64)
    for t in range(30):
        env.random_actions(a, t)
        env.step(a)
    from lookahead.turn import split_records

    base, recs = split_records(env.get_state())
    i = next(i for i in range(4) if env.mask[i].sum() >= 2)
    cands = np.flatnonzero(env.mask[i])[:2].astype(np.int64)
    pool.submit(recs[i], base, int(env.seat[i]), int(env.seat[i]), cands, 2, 1, 5)
    out = pool.pump(np.zeros(0, np.int64), np.zeros(0, np.float32))
    assert out["pol_obs"].shape[1] == info["obs_dim"] and out["pol_mask"].shape[1] == info["n_actions"]
    assert out["val_cobs"].shape[1] == info["cobs_dim"]
