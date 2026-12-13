"""record.py・legal.php のテスト（要 php と /tmp/Talishar）。

  python3 -m pytest -q tools/talishar/test_record.py
"""
import json
import os
import random
import shutil
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import record  # noqa: E402
from make_scenario import scenario  # noqa: E402

TAL = os.environ.get("TALISHAR_DIR", "/tmp/Talishar")
DECK = os.path.join(os.path.dirname(os.path.dirname(HERE)), "data/decks/gravy_best_1207.json")
pytestmark = pytest.mark.skipif(not (shutil.which("php") and os.path.isdir(TAL)), reason="php か Talishar が無い")


def read(path):
    return [json.loads(l) for l in open(path)]


@pytest.fixture(scope="module")
def game(tmp_path_factory):
    """1 局を終局まで記録する（列挙の検査つき）。"""
    out = tmp_path_factory.mktemp("traces")
    st = record.play_game((5, DECK, str(out), TAL, 4000, 0.15))
    return st, read(os.path.join(out, "g5.jsonl"))


def test_game_finishes(game):
    st, rows = game
    assert st["errors"] == []
    assert st["winner"] in (1, 2)
    head, last = rows[0], rows[-1]
    assert head["v"] == 1 and head["seed"] == 5 and head["scenario"]["format"] == "cc"
    assert last["input"] is None and last["legal"] == [] and last["state"]["winner"] == st["winner"]
    assert [r["k"] for r in rows[1:]] == list(range(len(rows) - 1))


def test_inputs_come_from_the_list(game):
    _, rows = game
    for r in rows[1:-1]:
        assert r["input"] in r["legal"]
        assert "error" not in r


def test_check_passes(game):
    """(a) 一覧の入力はすべて受け付けられ、(b) 一覧に無い候補は受け付けられない。"""
    st, rows = game
    assert st["check_points"] > 20
    assert st["check_bad"] == 0, [r["check"]["bad"] for r in rows if r.get("check", {}).get("bad")][:3]


def test_replay_is_deterministic(game):
    """同じ入力列を別のプロセスで入れ直すと、同じ状態になる（Talishar の乱数は状態から種を作る）。"""
    _, rows = game
    t = record.Talishar(rows[0]["scenario"], TAL)
    try:
        for r in rows[1:-1][:250]:
            q = t.send({"legal": True})
            assert q["state"] == r["state"], r["k"]
            assert [x["n"] for x in q["legal"]] == r["legal"]
            t.send(r["raw"])
    finally:
        t.close()


def test_norm_input_reaches_same_state(game):
    """正規化入力（{"n":…}）で進めても、生の入力で進めたのと同じ状態になる。"""
    _, rows = game
    t = record.Talishar(rows[0]["scenario"], TAL)
    try:
        for r, nxt in zip(rows[1:120], rows[2:121]):
            res = t.step_norm(r["input"])
            assert "error" not in res, (r["k"], res.get("error"))
            assert res["state"] == nxt["state"] or t.send({"legal": True})["state"] == nxt["state"], r["k"]
    finally:
        t.close()


def test_unlisted_hand_card_rejected():
    """開始局面で一覧に無い手札のプレイ（手札の存在しない添字）や、不正なパスは受け付けられない。"""
    sc = scenario(DECK, DECK, 3)
    t = record.Talishar(sc, TAL)
    try:
        q = t.send({"legal": True})
        p = q["state"]["current"]
        assert q["state"]["phase"] == "M"
        res = t.send({"probe": [{"p": p, "mode": 27, "card": "50"}, {"p": p, "mode": 3, "card": "0"}]})["probe"]
        assert not res[0]["ok"]
        # ヒーローの能力は Gold が無いので押せない（一覧にも無い）
        assert not res[1]["ok"]
        assert {"t": "ability", "zone": "char", "card": "gravy_bones_shipwrecked_looter"} not in [x["n"] for x in q["legal"]]
    finally:
        t.close()


def test_choose_weights_prefer_play():
    rng = random.Random(0)
    legal = [{"n": {"t": "ability", "zone": "char", "card": "compass_of_sunken_depths"}},
             {"n": {"t": "play", "from": "hand", "card": "x"}}, {"n": {"t": "pass"}}]
    picks = [legal[record.choose(rng, "M", legal)]["n"]["t"] for _ in range(2000)]
    assert picks.count("play") > 5 * picks.count("ability")
    assert 0.1 < picks.count("pass") / len(picks) < 0.3


# ---- v1.1: 複数デッキ・入れ替えデッキ・新しい入力 ----
import collections  # noqa: E402

import decks as decklib  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(HERE))
HUMAN = os.path.join(ROOT, "data/decks/mirror_1207")


def test_human_decks_are_legal():
    """取り込んだ人間のリストはプールのカードだけで、同名 3 枚・Legendary 1 枚・部位の重複なしを守る。"""
    paths = decklib.deck_paths([HUMAN])
    assert len(paths) >= 30
    for p in paths + [DECK]:
        d = json.load(open(p))
        assert decklib.check_deck(d, sizes=range(60, 81)) == [], p
        assert "p" not in d and "player" not in d   # プレイヤー名は入れない


def test_swap_decks_are_legal_and_vary():
    """入れ替えデッキ: メイン 60 枚、同名 3 枚まで、Legendary 1 枚、Ally はエンジンの上限まで、装備は 5 部位に 1 つずつ。
    同じ seed なら同じデッキ。"""
    paths = decklib.deck_paths([HUMAN])
    m = decklib.meta()
    ks, cards, equips = collections.Counter(), collections.Counter(), collections.Counter()
    for seed in range(400):
        d1, d2, info = decklib.pick_decks(seed, random.Random(seed), paths, 12, "v11")
        assert (d1, d2, info) == decklib.pick_decks(seed, random.Random(seed), paths, 12, "v11")
        for d, side in ((d1, "p1"), (d2, "p2")):
            assert decklib.check_deck(d) == []
            assert sorted(m[e]["subtype"] for e in d["equip"]) == sorted(decklib.SLOTS)
            # 入れ替えは Ally をエンジンの上限（MAX_ALLY）より多くしない（超えるデッキはエンジンが受け付けず、照合に使えない）
            assert decklib.n_allies(d, m) <= decklib.rules()["max_ally_cards"], (seed, side, decklib.n_allies(d, m))
            ks[info[side]["k"]] += 1
            cards.update(d["deck"])
            equips.update(d["equip"])
    assert ks[0] > 0 and ks[12] > 0
    # v1.1 のメインのカード・装備はすべてどこかの席に入る
    for c in decklib.main_cards("v11"):
        assert cards[c] > 0, c
    for es in decklib.equip_by_slot("all").values():
        for e in es:
            assert equips[e] > 0, e


def test_spec_changes_only_deck_choice():
    """spec なしの局は以前と同じシナリオ（make_scenario の seed の使い方を変えていない）。"""
    sc = scenario(DECK, DECK, 1000)
    d = json.load(open(DECK))
    assert sc["p1"]["equip"] == d["equip"] and sorted(sc["p1"]["deck"] + sc["p1"]["hand"]) == sorted(
        c for c, n in d["deck"].items() for _ in range(n))
    # 辞書で渡しても同じ
    assert scenario(d, d, 1000) == sc


# この節のテストは Talishar だけを動かして記録の道具（プロンプトの読み取り・正規化・検査）を確かめる。エンジンのプールに無いカード
# （Base of the Mountain、Golden Tipple 赤、Exorcism: 2026-12-13 にプールから外した）も、プロンプトの形を出すために使っている。
V11_EQ = ["carrion_crown", "dead_threads", "gold_baited_hook", "base_of_the_mountain", "compass_of_sunken_depths"]


def v11_scenario(h1, h2, deck):
    side = lambda h: {"hero": "gravy_bones_shipwrecked_looter", "weapons": [], "equip": V11_EQ, "deck": list(deck), "hand": h}
    return {"p1": side(h1), "p2": side(h2), "first": 1, "format": "cc", "turn": 0, "talishar": []}


def push(tal, **want):
    """一覧から want に合う入力を 1 つ選んで入れる。無ければ pass。"""
    L = tal.send({"legal": True})["legal"]
    for x in L:
        if all(x["n"].get(k) == v for k, v in want.items()):
            return tal.send(x["r"])
    return tal.send([x for x in L if x["n"]["t"] == "pass"][0]["r"])


def to_opt(t):
    """Golden Tipple（赤、コスト 1）を出して Eye of Ophidia をピッチし、opt 2 のプロンプトまで進める。"""
    push(t, t="play", card="golden_tipple_red")
    push(t, t="pitch", card="eye_of_ophidia_blue")
    for _ in range(8):
        q = t.send({"legal": True, "candidates": True})
        if q["state"]["phase"] == "OPT":
            return q
        push(t, t="pass")
    raise AssertionError("OPT に来ない")


OPT_DECK = ["sea_legs_yellow", "exorcism_red"] + ["avast_ye_blue", "jittery_bones_blue", "chart_the_high_seas_blue"] * 3


def test_opt_inputs_round_trip():
    """Eye of Ophidia の OPT: 上下の並べ方 6 通りが一覧に出て、検査（受け付け・パスの近道）を通り、正規化入力で並びどおりになる。"""
    t = record.Talishar(v11_scenario(["golden_tipple_red", "eye_of_ophidia_blue", "avast_ye_blue", "avast_ye_blue"],
                                     ["avast_ye_blue"] * 4, OPT_DECK), TAL)
    try:
        q = to_opt(t)
        ns = [x["n"] for x in q["legal"]]
        assert len(ns) == 6 and all(n["t"] == "opt" for n in ns)
        c = record.check_point(t, q["legal"], q["candidates"], "OPT")
        assert c["bad"] == [] and [e["kind"] for e in c["excluded"]] == ["pass_shortcut"]
        res = t.step_norm({"t": "opt", "top": ["exorcism_red"], "bottom": ["sea_legs_yellow"]})
        assert "error" not in res
        deck = res["state"]["p1"]["deck"]
        assert deck[0] == "exorcism_red" and deck[-1] == "sea_legs_yellow" and len(deck) == len(OPT_DECK)
    finally:
        t.close()


def test_opt_pass_equals_keeping_order():
    """OPT でのパスは「今の並びのまま上に戻す」と同じ状態になる（数えない入力: docs/TALISHAR_PROTOCOL.md §5.3）。"""
    states = []
    for inp in ({"p": 1, "mode": 99}, {"n": {"t": "opt", "top": ["sea_legs_yellow", "exorcism_red"], "bottom": []}}):
        t = record.Talishar(v11_scenario(["golden_tipple_red", "eye_of_ophidia_blue", "avast_ye_blue", "avast_ye_blue"],
                                         ["avast_ye_blue"] * 4, OPT_DECK), TAL)
        try:
            to_opt(t)
            assert "error" not in t.send(inp)
            states.append(t.send({"legal": True})["state"])
        finally:
            t.close()
    assert states[0] == states[1]


def test_base_of_the_mountain_prompt():
    """Base of the Mountain でブロック → 手札のアクションを 1 枚ずつ選ぶ MAYCHOOSEMULTIZONE（パスで終わり）。検査を通る。"""
    t = record.Talishar(v11_scenario(["back_alley_breakline_red", "avast_ye_blue", "avast_ye_blue", "avast_ye_blue"],
                                     ["conqueror_of_the_high_seas_red", "sea_legs_yellow", "avast_ye_blue", "fiddlers_green_red"],
                                     OPT_DECK), TAL)
    try:
        push(t, t="play", card="back_alley_breakline_red")
        push(t, t="pitch", card="avast_ye_blue")
        seen = None
        for _ in range(12):
            q = t.send({"legal": True, "candidates": True})
            s = q["state"]
            if s["phase"] == "MAYCHOOSEMULTIZONE":
                seen = q
                break
            if s["phase"] == "B" and {"t": "block", "from": "char", "card": "base_of_the_mountain"} in [x["n"] for x in q["legal"]]:
                push(t, t="block", card="base_of_the_mountain")
            else:
                push(t, t="pass")
        assert seen is not None
        ns = [x["n"] for x in seen["legal"]]
        # アクションだけ（Block の Fiddler's Green は出ない）、パスあり
        assert {"t": "choose", "zone": "myhand", "card": "sea_legs_yellow"} in ns and {"t": "pass"} in ns
        assert not any(n.get("card") == "fiddlers_green_red" for n in ns)
        assert record.check_point(t, seen["legal"], seen["candidates"], "MAYCHOOSEMULTIZONE")["bad"] == []
        res = t.step_norm({"t": "choose", "zone": "myhand", "card": "sea_legs_yellow"})
        assert "error" not in res and "sea_legs_yellow" not in res["state"]["p2"]["hand"]
    finally:
        t.close()
