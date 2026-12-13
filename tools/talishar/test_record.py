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
