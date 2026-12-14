"""train/decks.py: 読み書き、合法性（Legendary を含む）、入れ替え、近傍、距離、Fabrary のテキスト、エンジンの検査との一致。"""
import json
import os

import numpy as np
import pytest

from train import decks as D
from train.envs import _import_gravy_py

DB = D.CardDB.load()
BASE = D.load(D.DEFAULT_DECK)


def test_roundtrip_and_key():
    s = D.dumps(BASE)
    assert D.loads(s) == BASE
    assert D.key(D.loads(s)) == D.key(BASE)
    x = json.loads(s)
    x["name"] = "other"
    assert D.key(x) == D.key(BASE)
    assert D.n_main(BASE) == 60
    assert DB.implemented is not None and "gravy_bones_shipwrecked_looter" in DB.implemented


def test_validate_base_and_errors():
    assert D.validate(BASE, DB) == []
    leg = "riches_of_tropal_dhani_yellow"
    assert DB.legendary(leg)
    x = json.loads(D.dumps(BASE))
    x["deck"][leg] = 2
    x["deck"]["avast_ye_blue"] -= 1
    e = D.validate(x, DB)
    assert len(e) == 1 and "Legendary" in e[0]
    x = json.loads(D.dumps(BASE))
    x["deck"]["avast_ye_blue"] = 4
    assert any("4 枚" in m for m in D.validate(x, DB))
    x = json.loads(D.dumps(BASE))
    x["deck"]["avast_ye_blue"] = 2
    assert any("59 枚" in m for m in D.validate(x, DB))
    x = json.loads(D.dumps(BASE))
    x["equip"].append("carrion_crown")
    assert any("部位" in m for m in D.validate(x, DB))
    x = json.loads(D.dumps(BASE))
    x["deck"]["gold"] = 1
    assert any("メインに入れられない" in m for m in D.validate(x, DB))
    # cards.json にあってエンジンに無いカードは「未実装」
    db2 = D.CardDB(dict(DB.info), set(DB.implemented) - {"avast_ye_blue"})
    assert any("未実装" in m for m in D.validate(BASE, db2))
    with pytest.raises(ValueError):
        D.check(x, DB)


def test_engine_check_agrees():
    g = _import_gravy_py()
    rng = np.random.default_rng(0)
    cands = DB.main_pool()
    for _ in range(30):
        x = D.swap(BASE, int(rng.integers(1, 4)), cands, rng, DB)
        assert D.validate(x, DB) == []
        g.gravy_validate_deck(D.dumps(x))  # エンジンも受け取る


def _mutants(n, seed=0):
    """合法な入れ替えデッキと、規則を 1 つずつ（ときに 2 つ）破ったデッキを混ぜた n 個。"""
    rng = np.random.default_rng(seed)
    R = DB.rules
    allc = [r["id"] for r in _import_gravy_py().gravy_card_table() if r["id"]]
    unimpl = [c for c in allc if DB.is_main(c) and c not in DB.implemented]
    allies = [c for c in DB.main_pool() if DB.is_ally(c)]
    cands = DB.main_pool()

    def m_copies(x):
        c = sorted(x["deck"])[int(rng.integers(len(x["deck"])))]
        x["deck"][c] = R["max_copies"] + 1
    def m_legend(x):
        x["deck"]["riches_of_tropal_dhani_yellow"] = 2
    def m_token(x):
        x["deck"]["gold"] = 1
    def m_equip_main(x):
        x["deck"]["carrion_crown"] = 1
    def m_slot(x):
        x["equip"] = x["equip"] + ["carrion_crown" if "carrion_crown" not in x["equip"] else "dead_threads"]
    def m_few(x):
        c = sorted(x["deck"])[0]
        x["deck"][c] -= 1
    def m_many(x):
        for c in sorted(x["deck"]):
            x["deck"][c] = R["max_copies"] + 1
    def m_unknown(x):
        x["deck"]["no_such_card_red"] = 1
    def m_banned(x):
        x["deck"][R["banned"][int(rng.integers(len(R["banned"])))]] = 1
    def m_banned_equip(x):
        x["equip"] = x["equip"] + [R["banned"][0]]
    def m_unimpl(x):
        if unimpl:
            x["deck"][unimpl[int(rng.integers(len(unimpl)))]] = 1
    def m_hero(x):
        x["hero"] = "avast_ye_blue"
    def m_weapon(x):
        x["weapons"] = ["avast_ye_blue"]
    def m_six_equip(x):
        x["equip"] = x["equip"] + ["gold"]
    def m_allies(x):
        # Ally を全部同名の上限まで（v1 の 5 種 ×3 = 15 枚は上限 16 以内。上限が下がったら・種類が増えたら破る）
        for c in allies:
            x["deck"][c] = DB.max_copies(c)
    def m_zero(x):
        x["deck"]["avast_ye_blue_zero"] = 0  # 枚数 0 の項目は無視される（知らないカードでも）
    muts = [None] * 8 + [m_copies, m_legend, m_token, m_equip_main, m_slot, m_few, m_many, m_unknown, m_banned,
                         m_banned_equip, m_unimpl, m_hero, m_weapon, m_six_equip, m_allies, m_zero]
    out = []
    for i in range(n):
        x = D.swap(BASE, int(rng.integers(0, 4)), cands, rng, DB)
        x = json.loads(json.dumps(x))
        for _ in range(1 + int(rng.random() < 0.2)):
            f = muts[int(rng.integers(len(muts)))]
            if f is not None:
                f(x)
        out.append(x)
    return out


def test_rules_agree_python_rust_tools():
    """デッキの合法性: Rust（parse_side、正）・train/decks.py・tools/talishar/decks.py の判定が候補 200 個で一致する。
    tools は未実装のカードと Ally の枚数の上限を見ない（記録用）ので、その 2 つで Rust が拒否するときだけ tools の合格を許す。"""
    import sys

    sys.path.insert(0, os.path.join(D.ROOT, "tools", "talishar"))
    import decks as T  # tools/talishar/decks.py

    g = _import_gravy_py()
    assert T.rules() == {**DB.rules, "banned": list(DB.rules["banned"])}, "tools がソースから読んだ数とエンジンの数が違う"
    meta = T.meta()
    xs = _mutants(200)
    n_ok = n_bad = 0
    for x in xs:
        py_ok = D.validate(x, DB) == []
        try:
            g.gravy_validate_deck(json.dumps(x))
            rs_ok = True
        except ValueError:
            rs_ok = False
        assert py_ok == rs_ok, (x, D.validate(x, DB))
        n_ok += rs_ok
        n_bad += not rs_ok
        R = DB.rules
        t_ok = T.check_deck(x, sizes=range(R["min_cards"], R["max_cards"] + 1)) == []
        engine_only = any(c not in DB.implemented for c, k in x["deck"].items() if k > 0 and DB.get(c)) or \
            T.n_allies(x, meta) > R["max_ally_cards"]
        assert t_ok == rs_ok or (t_ok and not rs_ok and engine_only), (x, T.check_deck(x, sizes=range(R["min_cards"], R["max_cards"] + 1)))
    assert n_ok >= 40 and n_bad >= 80, (n_ok, n_bad)


def test_swap_neighbors_distance():
    rng = np.random.default_rng(1)
    cands = DB.main_pool()
    # 既定のプール（data/pool.txt ∪ data/pool_v11.txt）は v2 で Levia のカードが表に入っても変わらない
    # （プール 59 枚 − ヒーロー 1 − 装備 9 − トークン 2。PR #22 レビュー 重大2）
    assert len(cands) == 47
    assert all(DB.class_allowed(BASE["hero"], c) for c in cands)
    gravy = cands
    for k in (1, 2, 3):
        x = D.swap(BASE, k, cands, rng, DB)
        assert D.n_main(x) == 60
        assert 1 <= D.distance(BASE, x) <= k
        assert D.is_legal(x, DB)
    nb = D.neighbors1(BASE, cands, DB)
    # 基本のリストは 3 枚の札が多いので、足せるのは 3 枚未満の札だけ
    addable = [c for c in gravy if BASE["deck"].get(c, 0) < DB.max_copies(c)]
    assert len(nb) == sum(1 for a in BASE["deck"] for b in addable if b != a)
    assert all(D.distance(BASE, y) == 1 and D.is_legal(y, DB) for y in nb)
    assert len({D.key(y) for y in nb}) == len(nb)
    s = D.sample_neighbors(BASE, 40, 3, cands, rng, DB)
    assert len(s) == 40 and len({D.key(y) for y in s}) == 40
    assert all(1 <= D.distance(BASE, y) <= 3 for y in s)
    assert D.distance(BASE, BASE) == 0 and D.diff_text(BASE, BASE) == "(同じ)"


def test_gear_swap_keeps_slots():
    rng = np.random.default_rng(2)
    pool = {"Head": ["carrion_crown", "x_head"], "Chest": ["dead_threads"]}
    db = D.CardDB(dict(DB.info, x_head=dict(DB.info["carrion_crown"], id="x_head")), None)
    y = D.gear_swap(BASE, pool, rng)
    assert "x_head" in y["equip"] and "carrion_crown" not in y["equip"]
    assert D.validate(y, db) == []
    assert D.distance(BASE, y) == 1


def test_fabrary_text():
    t = D.fabrary_text(BASE, DB)
    assert "Hero: Gravy Bones, Shipwrecked Looter" in t
    assert "3x Anka, Drag Under (yellow)" in t
    assert "1x Riches of Trōpal-Dhani (yellow)" in t
    assert "1x Carrion Crown" in t
    n = sum(int(line.split("x ", 1)[0]) for line in t.split("Deck cards\n")[1].splitlines() if line)
    assert n == 60


def test_default_pool_is_mirror():
    """入れ替え候補の既定のプールはミラーのもの（v1 ∪ v1.1）。対 Levia の 5 枚（Rockyard Rodeo・Exorcism・Violent Gusto と
    装備 3 つ）は data/pool_levia.txt を明示したときだけ入る（PR #22 レビュー 重大2）。"""
    levia5_main = {"rockyard_rodeo_blue", "exorcism_red", "violent_gusto_red"}
    levia5_equip = {"circlet_of_eternal_end", "quickdodge_flexors", "base_of_the_mountain"}
    for c in levia5_main | levia5_equip:
        assert c in DB.info, c
    main = set(DB.main_pool())
    eq = {c for cs in DB.equip_pool(None, BASE["hero"]).values() for c in cs}
    assert set(D.read_pools()) == set(D.read_pool(D.DEFAULT_POOLS[0])) | set(D.read_pool(D.DEFAULT_POOLS[1]))
    assert not main & levia5_main and not eq & levia5_equip
    assert len(eq) == 9  # ミラーの装備 9 つ（プールの装備は全部 Gravy に合う）
    # 明示すれば入る（Gravy のクラス・タレントに合うメインは 47 + 3 = 50）
    main2 = DB.main_pool(D.LEVIA_POOLS)
    assert levia5_main <= set(main2)
    assert len([c for c in main2 if DB.class_allowed(BASE["hero"], c)]) == 50
    eq2 = {c for cs in DB.equip_pool(",".join(D.LEVIA_POOLS), BASE["hero"]).values() for c in cs}
    assert levia5_equip <= eq2
