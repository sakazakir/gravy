"""対戦サーバー（play/）のテスト。AI は無作為（チェックポイントなし）で、1 局を最後まで通す。"""
import json
import os
import threading
import urllib.request

import numpy as np
import pytest

from play.game import AI, HUMAN, Game, action_label, ai_action_text
from play.server import App, make_handler

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DECKS = os.path.join(ROOT, "data", "decks", "mirror_1207")
D1, D2 = os.path.join(DECKS, "m01.json"), os.path.join(DECKS, "m02.json")


def play_out(g: Game, seed: int = 0, max_moves: int = 3000):
    rng = np.random.default_rng(seed)
    for _ in range(max_moves):
        if g.over is not None:
            return
        v = g.view()
        assert v["my_turn"] and v["legal"]
        a = int(rng.choice([x["index"] for x in v["legal"]]))
        assert g.act(a, v["decisions"]) is None
    raise AssertionError("終わらない")


@pytest.mark.parametrize("human_first", [True, False])
def test_first_player_and_game_ends(human_first):
    g = Game(D1, D2, human_first, seed=3)
    assert int(g.env.first[0]) == (HUMAN if human_first else AI)
    assert g.over is not None or int(g.env.seat[0]) == HUMAN   # AI の番は作った時点で進めてある
    play_out(g, seed=1)
    assert g.over["result"] in (-1, 0, 1)
    v = g.view()
    assert v["over"] and v["legal"] == [] and not v["my_turn"]


def test_view_hides_opponent_hand_and_deck():
    g = Game(D1, D2, True, seed=5)
    rng = np.random.default_rng(2)
    for _ in range(150):
        if g.over is not None:
            break
        v = g.view()
        d = json.loads(g.env.describe(0))["snapshot"]["p2"]
        assert v["op"]["hand"] == [] and v["op"]["hand_count"] == len(d["hand"])
        assert "deck" not in v["op"] and v["op"]["deck_count"] == len(d["deck"])
        if d["arsenal"] and not v["op"]["arsenal"]:
            assert v["op"]["arsenal_down"] == 1
        g.act(int(rng.choice([x["index"] for x in v["legal"]])), v["decisions"])


def test_illegal_stale_and_undo():
    g = Game(D1, D2, True, seed=7)
    v = g.view()
    legal = {x["index"] for x in v["legal"]}
    bad = next(i for i in range(g.env.mask.shape[1]) if i not in legal)
    assert g.act(bad, v["decisions"]) is not None
    assert g.act(v["legal"][0]["index"], v["decisions"] + 99) is not None   # 古い画面からの手は受けない
    before = g.env.get_state()
    assert g.act(v["legal"][0]["index"], v["decisions"]) is None
    assert g.undo() is None
    assert g.env.get_state() == before and g.undos == 1
    assert g.undo() is not None   # もう戻せない


def test_ai_log_hides_face_down_cards():
    assert "sawbones" not in ai_action_text({"t": "arsenal", "card": "sawbones_dock_hand_yellow"}, "ARS", 0).lower()
    assert "Sawbones" not in ai_action_text({"t": "bottom", "card": "sawbones_dock_hand_yellow"}, "PDECK", 0)
    for z in ("myhand", "mydeck", "myarsenal"):   # エンジンの zone_name の綴り（snapshot.rs）
        assert "Sawbones" not in ai_action_text({"t": "choose", "zone": z, "card": "sawbones_dock_hand_yellow"}, "X", 0)
    assert "Sawbones" in ai_action_text({"t": "pitch", "card": "sawbones_dock_hand_yellow"}, "P", 0)
    assert "あなたの" in ai_action_text({"t": "choose", "zone": "theirally", "card": "sawbones_dock_hand_yellow", "slot": 0}, "X", 0)
    assert "相手の" in action_label({"t": "choose", "zone": "theirally", "card": "sawbones_dock_hand_yellow", "slot": 0}, "X", 0)


def test_zone_names_match_engine():
    """ゾーンの名前の表がエンジンの正規化入力の綴りと合っているか（合法手の全部の名前から）。"""
    import gravy_py

    from play.game import _HIDDEN_ZONES, ZONE_JA
    kinds = {gravy_py.gravy_action_name(i).split(":")[1] for i in range(gravy_py.GravyVecEnv.N_ACTIONS)
             if gravy_py.gravy_action_name(i).startswith("choose:")}
    zones = {"my" + k[2:] if k.startswith("my") else k for k in kinds}
    assert _HIDDEN_ZONES - set(ZONE_JA) == set()
    assert {"myhand", "mydeck"} <= zones


def test_hidden_deck_top_never_shown():
    """裏向きの山札の一番上を選ぶ局面で、画面の JSON に本当の札の名前が出ない（無作為の手で多くの局を回す）。"""
    from play.game import card_name as card_name_of
    from play.game import hidden_top
    hits = 0
    for seed in range(12):
        if hits >= 5:
            break
        g = Game(os.path.join(DECKS, "m05.json"), os.path.join(DECKS, "m06.json"), seed % 2 == 0, seed=seed)
        rng = np.random.default_rng(seed)
        while g.over is None:
            v = g.view()
            for x in v["legal"]:
                if hidden_top(x["index"]):
                    hits += 1
                    raw = next(r["action"] for r in json.loads(g.env.describe(0))["legal"] if r["index"] == x["index"])
                    top = raw.get("card") or "-"   # エンジンの正規化入力は照合用に本当の札の名前を入れる
                    assert x["card"] == "" and "options" not in v
                    assert top == "-" or (top not in json.dumps(x) and card_name_of(top) not in x["label"])
            g.act(int(rng.choice([x["index"] for x in v["legal"]])), v["decisions"])
    assert hits > 0, "伏せる局面が一度も出なかった（テストの局を増やす）"


def test_ai_gets_only_obs_and_mask():
    seen = []

    def agent(obs, mask):
        assert int(g_ref[0].env.seat[0]) == AI if g_ref else True
        seen.append((obs.shape, mask.shape))
        return int(np.flatnonzero(mask[0])[0])
    g_ref = []
    g = Game(D1, D2, True, agent=agent, seed=11)
    g_ref.append(g)
    play_out(g, seed=3)
    assert seen and all(o[0] == 1 and m[0] == 1 for o, m in seen)


def test_http_flow(tmp_path):
    app = App(None, [DECKS], str(tmp_path / "r.jsonl"), key="k" * 16)
    from http.server import ThreadingHTTPServer
    srv = ThreadingHTTPServer(("127.0.0.1", 0), make_handler(app))
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    base = f"http://127.0.0.1:{srv.server_address[1]}"
    hdr = {"Cookie": "g=" + "a" * 32, "Content-Type": "application/json"}

    def call(path, body=None, key="k" * 16):
        req = urllib.request.Request(base + path + f"?k={key}", data=None if body is None else json.dumps(body).encode(), headers=hdr)
        try:
            with urllib.request.urlopen(req) as r:
                return r.status, json.loads(r.read())
        except urllib.error.HTTPError as e:
            return e.code, None
    try:
        assert call("/api/decks", key="wrong")[0] == 403
        st, d = call("/api/decks")
        ids = [x["id"] for x in d["decks"]]
        assert st == 200 and "mirror_1207/m01.json" in ids
        st, r = call("/api/new", {"human_deck": ids[0], "ai_deck": ids[1], "first": "human"})
        assert st == 200 and r["game"]["meta"]["human_first"]
        rng = np.random.default_rng(0)
        for _ in range(3000):
            g = r["game"]
            if g["over"]:
                break
            st, r = call("/api/act", {"index": int(rng.choice([x["index"] for x in g["legal"]])), "decisions": g["decisions"]})
            assert st == 200, r
        assert r["game"]["over"]
        s = call("/api/results")[1]
        assert s["all"]["games"] == 1 and s["first"]["games"] == 1
    finally:
        srv.shutdown()
