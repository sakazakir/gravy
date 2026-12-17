"""対戦サーバー（play/）のテスト。AI は無作為（チェックポイントなし）で、1 局を最後まで通す。"""
import json
import os
import threading
import urllib.request

import numpy as np
import pytest

from play.game import AI, HUMAN, Game, action_label, ai_action_text, card_name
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
    """伏せるゾーンの名前がエンジンの正規化入力（engine/src/snapshot.rs の zone_name）の綴りと同じか（"myars" の誤りを拾う）。"""
    from play.game import _HIDDEN_ZONES, ZONE_JA
    with open(os.path.join(ROOT, "engine", "src", "snapshot.rs")) as f:
        src = f.read()
    for z in _HIDDEN_ZONES | {"theirarsenal", "theirally", "myally", "mygrave", "theirgrave"}:
        assert f'"{z}"' in src, z
        assert z in ZONE_JA, z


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
        if not r["game"]["over"]:   # 無作為どうしはダメージなしで何百ラウンドも続くことがある（種は毎回無作為）。投了で終える
            assert r["game"]["round"] > 100
            gm = app.games["a" * 32]
            assert gm.concede() is None
            app.after_move(gm)
        else:
            assert r["game"]["over"]
        s = call("/api/results")[1]
        assert s["all"]["games"] == 1 and s["first"]["games"] == 1
    finally:
        srv.shutdown()


# ---- Talishar の画面の橋渡し（play/talishar.py） ----------------------------------------------------------------
def _fe_inputs(st):
    """画面で押せるもの: (mode, cardID, buttonInput) の列。"""
    from play.talishar import MODE_BUTTON
    out = []

    def walk(x):
        if isinstance(x, dict):
            if x.get("actionDataOverride") and isinstance(x.get("actionDataOverride"), str) and "action" in x:
                out.append((int(x["action"]), x["actionDataOverride"], ""))
            for v in x.values():
                walk(v)
        elif isinstance(x, list):
            for v in x:
                walk(v)
    for k, v in st.items():
        if k != "playerInputPopUp":
            walk(v)
    pop = st.get("playerInputPopUp") or {}
    if pop.get("active"):
        for c in (pop.get("popup") or {}).get("cards", []):
            if c.get("actionDataOverride"):
                out.append((int(c.get("action", 16)), c["actionDataOverride"], ""))
        for b in pop.get("buttons", []):
            out.append((int(b["mode"]), "", b["buttonInput"]) if int(b["mode"]) == MODE_BUTTON else (int(b["mode"]), "", ""))
    if st.get("canPassPhase"):
        out.append((99, "", ""))
    return out


@pytest.mark.parametrize("seed", [0, 1, 2])
def test_talishar_bridge_random_game(tmp_path, seed):
    """Talishar の画面の入力だけで 1 局を最後まで打てる（どの局面でも押せるものがあり、押した手は通る）。
    画面の JSON に AI の手札・山札の中身・裏向きのアーセナルが出ない。"""
    app = App(None, [DECKS], str(tmp_path / "r.jsonl"), key=None)
    ids = [d["id"] for d in app.decks]
    assert app.new_game("g" * 32, {"human_deck": ids[seed], "ai_deck": ids[seed + 3], "first": "human" if seed % 2 else "ai"}) is None
    b = app.bridge("g" * 32)
    g = app.games["g" * 32]
    rng = np.random.default_rng(seed)
    for _ in range(6000):
        st = b.state(initial=True)
        if g.over is not None:
            assert st["turnPhase"]["turnPhase"] == "OVER"
            break
        assert st["havePriority"], "人の番でない局面で止まった"
        snap = json.loads(g.env.describe(0))["snapshot"]["p2"]
        assert all(c["cardNumber"] == "CardBack" for c in st["opponentHand"]) and len(st["opponentHand"]) == len(snap["hand"])
        obs = g.env.obs[0]
        from play.game import _LAYOUT_OFF
        if snap["arsenal"]:
            up = bool(obs[_LAYOUT_OFF["op.arsenal_up"]])
            assert (st["opponentArse"][0]["cardNumber"] == "CardBack") == (not up)
        full = json.loads(g.env.describe(0))["snapshot"]
        ch, owners = full["chain"], full["chain_owner"]
        for k, rc in enumerate(st["activeChainLink"]["reactions"]):
            if k + 1 < len(owners):
                assert rc["cardNumber"] == ch[k + 1] and rc["controller"] == owners[k + 1]
        for pre, side in (("player", full["p1"]), ("opponent", full["p2"])):   # タップの表示 = エンジン
            assert [e.get("tapped") for e in st[f"{pre}Equipment"]] == [int(c[3]) for c in side["char"]]
            assert [a.get("tapped") for a in st[f"{pre}Allies"]] == [int(a[3]) for a in side["ally_state"]]
        gd = g._desc()["grave_down"]   # 墓地の裏向き（describe）。画面の灰色と、観測の名前ごとの枚数と照合する
        ids = [c["id"] for c in __import__("gravy_py").gravy_card_table()]
        for k, (pre, side) in enumerate((("player", full["p1"]), ("opponent", full["p2"]))):
            assert len(gd[k]) == len(side["grave"])
            assert [bool(c.get("overlay")) for c in st[f"{pre}Discard"]] == gd[k]
            off = _LAYOUT_OFF[("me." if k == 0 else "op.") + "cards.grave_down"]
            want = {ids[i + 1]: int(n) for i, n in enumerate(obs[off:off + len(ids) - 1]) if n}
            got = {}
            for c, f in zip(side["grave"], gd[k]):
                if f:
                    got[c] = got.get(c, 0) + 1
            assert got == want
        for ev in st["newEvents"]["eventArray"]:   # PEEK は人の山札の本当の一番上だけ
            assert ev["eventType"] == "PEEK" and ev["eventValue"] == "1:" + full["p1"]["deck"][0]
        ins = _fe_inputs(st)
        assert ins, f"押せるものがない: {st['turnPhase']}"
        mode, cid, btn = ins[int(rng.integers(len(ins)))]
        r = b.input(mode, cid, btn)
        assert r == "OK", (r, mode, cid, btn, st["turnPhase"])
    if g.over is None:   # 無作為どうしはダメージを与えずに何百ラウンドも続くことがある（対局の種は毎回無作為）。投了で終える
        assert g._desc()["turn"] > 100
        from play.talishar import CONCEDE_MODE
        assert b.input(CONCEDE_MODE, "", "") == "OK"
    assert g.over is not None
    assert app.summary()["all"]["games"] == 1
    st = b.state()
    assert not st["havePriority"] and not st["canPassPhase"] and not st["playerInputPopUp"]["active"]
    assert "actionDataOverride" not in json.dumps(st)   # 終局後は押せるものを出さない


def test_talishar_undo_and_concede(tmp_path):
    app = App(None, [DECKS], str(tmp_path / "r.jsonl"), key=None)
    ids = [d["id"] for d in app.decks]
    gid = "h" * 32
    app.new_game(gid, {"human_deck": ids[0], "ai_deck": ids[1], "first": "human"})
    b = app.bridge(gid)
    st = b.state()
    m, c, bt = _fe_inputs(st)[0]
    assert b.input(m, c, bt) == "OK"
    assert b.input(10000, "", "") == "OK" and app.games[gid].undos == 1
    assert b.input(m, "999-0", "") .startswith("Invalid")   # 古い札は断る
    st = b.state()
    m, c, bt = _fe_inputs(st)[0]
    if m != 99:
        assert b.input(m, c, bt) == "OK"
        assert b.input(m, c, bt).startswith("Invalid")   # 二度押しは断る（打った後は前の札を使えない）
    assert b.input(100002, "", "") == "OK" and app.games[gid].over["result"] == -1
    assert b.input(10000, "", "").startswith("Invalid")   # 投了した対局は戻せない
    assert b.input(100000, "", "") == "OK" and app.games[gid].over is None   # 再戦


def test_fe_source_served(tmp_path):
    """Talishar の画面（GPL-3.0）の LICENSE・パッチを /fe-source/ で配る（画面のファイルと一緒に）。"""
    fe = tmp_path / "talishar_fe"
    (fe / "dist").mkdir(parents=True)
    (fe / "dist" / "index.html").write_text("<html><head></head></html>")
    (fe / "LICENSE").write_text("GPL")
    (fe / "UPSTREAM").write_text("url")
    (fe / "patches").mkdir()
    (fe / "patches" / "local.patch").write_text("diff")
    app = App(None, [DECKS], str(tmp_path / "r.jsonl"), key="k" * 16, fe_dist=str(fe / "dist"))
    from http.server import ThreadingHTTPServer
    srv = ThreadingHTTPServer(("127.0.0.1", 0), make_handler(app))
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    base = f"http://127.0.0.1:{srv.server_address[1]}"
    try:
        idx = urllib.request.urlopen(base + "/fe-source/").read().decode()
        assert "LICENSE" in idx and "patches/local.patch" in idx
        assert urllib.request.urlopen(base + "/fe-source/patches/local.patch").read() == b"diff"
        with pytest.raises(urllib.error.HTTPError):
            urllib.request.urlopen(base + "/fe-source/../r.jsonl")
        page = urllib.request.urlopen(base + "/game/play/1?k=" + "k" * 16).read().decode()   # 手札のラベルを切らない CSS を足す
        assert "_handCard_" in page and page.index("<style>") < page.index("</head>")
    finally:
        srv.shutdown()


def test_compass_peek_shown(tmp_path):
    """人が Compass を使うと、見たデッキの上のカードが記録・簡易画面・Talishar の画面（PEEK、1 回だけ）に出る。"""
    app = App(None, [DECKS], str(tmp_path / "r.jsonl"), key=None)
    ids = [d["id"] for d in app.decks]
    rng = np.random.default_rng(3)
    seen = 0
    for gi in range(12):
        gid = f"{gi:032d}"
        assert app.new_game(gid, {"human_deck": ids[gi % len(ids)], "ai_deck": ids[(gi + 1) % len(ids)], "first": "human"}) is None
        g, b = app.games[gid], app.bridge(gid)
        b.state(initial=True)
        used = False
        for _ in range(3000):
            if g.over is not None:
                break
            d = g._desc()
            comp = [x["index"] for x in d["legal"] if x["action"].get("t") == "ability" and x["action"].get("card") == "compass_of_sunken_depths"]
            passes = [x["index"] for x in d["legal"] if x["action"].get("t") in ("pass", "ok")]
            if comp and not used:
                a, used = comp[0], True
                assert g.act(a) is None
                for _ in range(20):   # 起動が解決するまで優先権を渡す
                    if g.known_top or g.over is not None or int(g.env.seat[0]) != HUMAN:
                        break
                    d = g._desc()
                    ps = [x["index"] for x in d["legal"] if x["action"].get("t") in ("pass", "ok")]
                    assert g.act(ps[0] if ps else d["legal"][0]["index"]) is None
                if g.over is None and g.known_top:
                    top = json.loads(g.env.describe(0))["snapshot"]["p1"]["deck"][0]
                    assert g.known_top[0] == top
                    assert any(line.startswith("あなたが知っているデッキの上") for line in g.log)
                    assert g.view()["me"]["known_top"][0]["id"] == top
                    st = b.state()
                    assert st["newEvents"]["eventArray"] == [{"eventType": "PEEK", "eventValue": "1:" + top}]
                    assert b.state()["newEvents"]["eventArray"] == []   # 同じ版をもう一度送っても出さない
                    seen += 1
                break
            a = int(rng.choice(passes)) if passes and rng.random() < 0.5 else int(rng.choice([x["index"] for x in d["legal"]]))
            assert g.act(a) is None
        if seen >= 2:
            break
    assert seen >= 1, "Compass を使う局面が来なかった"


def test_ai_hint(tmp_path):
    """「AI の手」: 人の局面で、人の席の観測とマスクだけを方策に渡し、確率の上位 3 手を合法手から出す。
    同じ局面で何度押しても 1 回と数え、使った局は集計の clean から外す。チェックポイントが無ければボタンを出さない。"""
    from play.talishar import HINT_MODE
    app = App(None, [DECKS], str(tmp_path / "r.jsonl"), key=None)
    ids = [d["id"] for d in app.decks]
    assert app.new_game("h" * 32, {"human_deck": ids[0], "ai_deck": ids[1], "first": "human"}) is None
    g, b = app.games["h" * 32], app.bridge("h" * 32)
    assert all(x["caption"] != "AI の手" for x in b.state()["playerPrompt"]["buttons"])
    assert g.hint(None)[1] is not None
    seen = []

    def probs(obs, mask):
        assert int(g.env.seat[0]) == HUMAN
        assert np.array_equal(obs, g.env.obs) and np.array_equal(mask, g.env.mask)
        seen.append(1)
        w = mask.astype(np.float64) * (np.arange(mask.shape[1]) + 1)
        return w / w.sum()
    app.probs = probs
    st = b.state()
    assert any(x["caption"] == "AI の手" and x["mode"] == HINT_MODE for x in st["playerPrompt"]["buttons"])
    assert b.input(HINT_MODE, "", "") == "OK"
    st = b.state()
    assert "AI: " in st["playerPrompt"]["helpText"]
    assert all(x["caption"] != "AI の手" for x in st["playerPrompt"]["buttons"])
    # 一番の手は、盤面の札なら青く光らせて確率を出し、窓のボタンなら ★、パスなら案内に「パス」
    top = g.current_hint()[0]["index"]
    cards = [c for k, v in st.items() if isinstance(v, list) for c in v if isinstance(c, dict)]
    pop = st["playerInputPopUp"]
    cards += (pop.get("popup") or {}).get("cards", []) if pop.get("active") else []
    blue = [c for c in cards if c.get("borderColor") == "1"]
    if "青く光る札" in st["playerPrompt"]["helpText"]:
        assert len(blue) >= 1 and all(c.get("label", "").endswith("%") for c in blue)
        assert any(top in b.tokens.get(c["actionDataOverride"], []) for c in blue)   # 青い札は一番の手
    else:
        assert not blue and "AI: ★" in st["playerPrompt"]["helpText"]
    v = g.view()
    legal = sorted(x["index"] for x in v["legal"])
    assert [h["index"] for h in v["hint"]] == legal[::-1][:3]
    assert v["hints"] == 1 and any(line.startswith("（AI なら: ") for line in g.log)
    assert g.hint(probs)[1] is None and g.hints == 1 and len(seen) == 1   # 同じ局面は数えない
    a0 = v["legal"][0]["index"]
    assert g.act(a0) is None and g.current_hint() is None   # 打ったら消える
    assert g.over is None
    if True:
        assert g.hint(probs)[1] is None and g.hints == 2
        assert g.undo() is None and g.current_hint() is None and g.view()["hint"] is None   # 戻したら消える
    assert g.concede() is None   # 無作為どうしは長くなりうるので投了で終える
    app.after_move(g)
    s = app.summary()
    assert s["all"]["games"] == 1 and s["clean"]["games"] == 0 and s["no_undo"]["games"] == (0 if g.undos else 1)


def test_ai_eval(tmp_path):
    """「局面の評価」: 価値ネットに渡すのは人の席から見て決定化した局面（観測は人の観測そのもの、cobs は本物の隠れ札ではない）。
    人の対局の状態は変えない。同じ局面は 1 回と数え、使った局は集計の clean から外す。"""
    from play.talishar import EVAL_MODE
    app = App(None, [DECKS], str(tmp_path / "r.jsonl"), key=None)
    ids = [d["id"] for d in app.decks]
    assert app.new_game("e" * 32, {"human_deck": ids[0], "ai_deck": ids[1], "first": "human"}) is None
    g, b = app.games["e" * 32], app.bridge("e" * 32)
    assert all(x["caption"] != "局面の評価" for x in b.state()["playerPrompt"]["buttons"])
    assert g.evaluate(None)[1] is not None
    calls = []

    def value(o, c):
        assert o.shape[0] == 32 and (o == g.env.obs[0]).all()   # 人の観測そのもの
        real = g.env.cobs[0]
        calls.append(sum(int((c[k] != real).any()) for k in range(len(c))))
        return np.linspace(-0.5, 0.5, len(o))
    app.value = value
    st0 = bytes(g.env.get_state())
    assert any(x["caption"] == "局面の評価" and x["mode"] == EVAL_MODE for x in b.state()["playerPrompt"]["buttons"])
    assert b.input(EVAL_MODE, "", "") == "OK"
    assert bytes(g.env.get_state()) == st0   # 人の対局は変えない
    assert calls[0] > 0   # 隠れ札を並べ直した局面（本物の cobs と違うものがある）
    st = b.state()
    assert "評価: あなたの見込み 50%" in st["playerPrompt"]["helpText"]
    v = g.view()
    assert v["eval"]["p"] == 0.5 and v["eval"]["lo"] < 0.5 < v["eval"]["hi"] and v["evals"] == 1
    assert g.evaluate(value)[1] is None and g.evals == 1 and len(calls) == 1   # 同じ局面は数えない
    a0 = v["legal"][0]["index"]
    assert g.act(a0) is None and g.current_eval() is None and g.view()["eval"] is None
    assert g.concede() is None
    app.after_move(g)
    s = app.summary()
    assert s["all"]["games"] == 1 and s["clean"]["games"] == 0


def test_real_policy_hint_and_eval():
    """本物のチェックポイントがあれば、方策の確率と価値ネットを本物で通す（無ければ飛ばす）。"""
    ck = os.environ.get("GRAVY_TEST_CKPT", "")
    if not ck or not os.path.exists(ck):
        pytest.skip("GRAVY_TEST_CKPT が無い")
    from play.game import load_policy
    pol = load_policy(ck)
    g = Game(D1, D2, True, agent=pol, seed=1)
    h, err = g.hint(pol.probs)
    assert err is None and len(h) >= 1 and 0 < sum(x["p"] for x in h) <= 1 + 1e-6
    assert pol.value is not None
    e, err = g.evaluate(pol.value)
    assert err is None and 0 <= e["lo"] <= e["p"] <= e["hi"] <= 1


def test_choose_from_both_graveyards_is_labeled(tmp_path):
    """Scooba など自分と相手の墓地の両方から選ぶ窓: 自分の墓地のカードが先（左）、題にどこから何枚か、札ごとに
    「自分の墓地: 名前」「相手の墓地: 名前」のボタン（押すとその札を選ぶ）。"""
    app = App(None, [DECKS], str(tmp_path / "r.jsonl"), key=None)
    ids = [d["id"] for d in app.decks]
    rng = np.random.default_rng(5)
    for gi in range(60):
        gid = f"{gi:032d}"
        assert app.new_game(gid, {"human_deck": ids[gi % len(ids)], "ai_deck": ids[(gi + 1) % len(ids)], "first": "human"}) is None
        g, b = app.games[gid], app.bridge(gid)
        for _ in range(3000):
            if g.over is not None:
                break
            d = g._desc()
            ch = [x for x in d["legal"] if x["action"].get("t") == "choose"]
            zs = {x["action"].get("zone") for x in ch}
            if {"mygrave", "theirgrave"} <= zs:
                pop = b.state()["playerInputPopUp"]
                cards, btns = pop["popup"]["cards"], pop["buttons"]
                assert "左から: 自分の墓地" in pop["popup"]["title"] and "相手の墓地" in pop["popup"]["title"]
                opp = [bool(c.get("isOpponent")) for c in cards]
                assert opp == sorted(opp)   # 自分の墓地が先
                zb = [x["caption"].split(":")[0] for x in btns if ":" in x["caption"]]
                assert zb.count("自分の墓地") == opp.count(False) and zb.count("相手の墓地") == opp.count(True)
                named = [x for x in btns if ":" in x["caption"]]
                assert len(named) == len(cards)
                for c, x in zip(cards, named):   # i 番目のボタンと i 番目の札は同じ手で、見出しは札の名前とゾーン
                    assert b.tokens[c["actionDataOverride"]] == b.tokens[x["buttonInput"]]
                    assert x["caption"].endswith(card_name(c["cardNumber"]))
                    assert x["caption"].startswith("相手の墓地" if c.get("isOpponent") else "自分の墓地")
                k = next(j for j, c in enumerate(cards) if c.get("isOpponent"))
                act = b.tokens[cards[k]["actionDataOverride"]][0]
                assert next(x["action"] for x in ch if x["index"] == act)["zone"] == "theirgrave"
                assert b.input(named[k]["mode"], "", named[k]["buttonInput"]) == "OK"
                assert any(line.endswith("（相手の墓地）") for line in g.log[-30:]), g.log[-5:]
                return
            g.act(int(rng.choice([x["index"] for x in d["legal"]])))
    pytest.skip("両方の墓地から選ぶ局面が来なかった")


def test_auto_hint(tmp_path):
    """「AI の手を毎回」: 押すと、自分の番になるたびにボタンを押さなくても案内の文に AI の手が出る（記録には書かない）。
    もう一度押すと止まる。設定はブラウザ（対局の id）ごとで、次の対局にも引き継ぐ。"""
    from play.talishar import AUTO_HINT_MODE
    app = App(None, [DECKS], str(tmp_path / "r.jsonl"), key=None)
    ids = [d["id"] for d in app.decks]
    gid = "u" * 32
    assert app.new_game(gid, {"human_deck": ids[0], "ai_deck": ids[1], "first": "human"}) is None
    g, b = app.games[gid], app.bridge(gid)

    def probs(obs, mask):
        w = mask.astype(np.float64) * (np.arange(mask.shape[1]) + 1)
        return w / w.sum()
    st = b.state()
    assert all(x["mode"] != AUTO_HINT_MODE for x in st["playerPrompt"]["buttons"])   # チェックポイントが無ければ出さない
    app.probs = probs
    caps = [x["caption"] for x in b.state()["playerPrompt"]["buttons"]]
    assert "AI の手を毎回" in caps and "AI の手" in caps
    assert b.input(AUTO_HINT_MODE, "", "") == "OK"
    n_log = len(g.log)
    rng = np.random.default_rng(0)
    seen = 0
    for _ in range(30):
        if g.over is not None:
            break
        st = b.state()
        caps = [x["caption"] for x in st["playerPrompt"]["buttons"]]
        assert "AI: " in st["playerPrompt"]["helpText"] and "AI の手" not in caps and "毎回を止める" in caps
        seen += 1
        v = g.view()
        assert v["hint"] is not None
        assert g.act(int(rng.choice([x["index"] for x in v["legal"]]))) is None
    assert seen >= 5 and g.hints == seen   # 同じ判断点で何度読んでも 1 回
    assert not any(line.startswith("（AI なら") for line in g.log[n_log:])
    if g.over is None:
        st = b.state()   # 2 回読んでも数えない
        v = app.view(gid, g)
        assert v["auto_hint"] is True and v["hint"] is not None   # 簡易画面の経路も先に出す
    assert app.rematch(gid) is None and gid in app.auto_hint   # 次の対局にも引き継ぐ
    assert b.input(AUTO_HINT_MODE, "", "") == "OK"
    st = b.state()
    assert "AI: " not in st["playerPrompt"]["helpText"]
    assert "AI の手を毎回" in [x["caption"] for x in st["playerPrompt"]["buttons"]]


# ---- 観戦（play/spectate.py） ---------------------------------------------------------------------------
def test_spectate_agents_get_own_obs_only(tmp_path):
    """観戦の AI も手番の席の観測とマスクだけを受け取り、席ごとに別の AI が打つ。記録・集計には入れない。"""
    from play.spectate import SpectateGame
    calls = {0: 0, 1: 0}
    holder = {}

    def mk(seat):
        rng = np.random.default_rng(seat)

        def agent(o, m):
            g = holder["g"]
            assert int(g.env.seat[0]) == seat
            assert o.shape == g.env.obs.shape and (o == g.env.obs).all() and (m == g.env.mask).all()
            calls[seat] += 1
            return int(rng.choice(np.flatnonzero(m[0])))
        return agent
    holder["g"] = g = SpectateGame.__new__(SpectateGame)
    SpectateGame.__init__(g, D1, D2, True, agents=(mk(0), mk(1)), seed=3)
    assert g.over is None and len(g.log) == 0   # 作っただけでは進まない
    for _ in range(400):
        if g.auto_step() is None:
            break
    assert calls[0] > 0 and calls[1] > 0
    assert any(x.startswith("下の AI: ") for x in g.log) and any(x.startswith("上の AI: ") for x in g.log)
    v = g.view()
    assert not v["my_turn"] and v["legal"] == [] and v["spectate"]["speed"] == "ふつう"
    d = g._desc()
    assert [c["id"] for c in v["op"]["hand"]] == list(d["snapshot"]["p2"]["hand"])   # 上の席の手札も表向き
    assert g.act(0) is not None and g.undo() is not None and g.hint(None)[1] is not None


def test_spectate_bridge_controls_and_runner(tmp_path):
    import time as _t

    from play.spectate import PAUSE_MODE, SPEED_MODE, STEP_MODE, SpectateGame
    app = App(None, [DECKS], str(tmp_path / "r.jsonl"), key=None)
    ids = [d["id"] for d in app.decks]
    gid = "s" * 32
    assert app.new_game(gid, {"spectate": True, "human_deck": ids[0], "ai_deck": ids[1], "first": "human"}) is None
    g, b = app.games[gid], app.bridge(gid)
    assert isinstance(g, SpectateGame)
    assert b.input(PAUSE_MODE, "", "") == "OK" and g.paused
    st = b.state(initial=True)
    assert not st["havePriority"] and not st["playerInputPopUp"]["active"]
    assert all(c["cardNumber"] != "CardBack" for c in st["opponentHand"])   # 上の席の手札も見える
    caps = [x["caption"] for x in st["playerPrompt"]["buttons"]]
    assert "再開" in caps and "1 手進める" in caps and "速さ: ふつう" in caps
    assert "観戦中" in st["playerPrompt"]["helpText"] and st["initialLoad"]["playerName"].startswith("下の AI")
    n0 = len(g.log)
    assert b.input(STEP_MODE, "", "") == "OK" and len(g.log) > n0
    assert b.input(99, "", "").startswith("Invalid")   # 打つ手は受けない
    assert b.input(SPEED_MODE, "", "") == "OK" and b.input(SPEED_MODE, "", "") == "OK" and g.speed == 3   # 最速
    dec = g.decisions()
    assert b.input(PAUSE_MODE, "", "") == "OK" and not g.paused
    t0 = _t.time()
    while g.decisions() < dec + 5 and g.over is None and _t.time() - t0 < 20:
        _t.sleep(0.05)
    assert g.over is not None or g.decisions() >= dec + 5   # 進めるスレッドが進める
    g.seen = 0.0   # 画面が読まれていなければ止まる
    t0 = _t.time()
    while not g.paused and g.over is None and _t.time() - t0 < 5:
        _t.sleep(0.05)
    assert g.paused or g.over is not None
    assert b.input(100002, "", "") == "OK" or g.over is not None   # 観戦をやめる
    assert g.over is not None
    assert b.input(100000, "", "") == "OK" and isinstance(app.games[gid], SpectateGame)   # もう 1 局も観戦
    assert app.summary()["all"]["games"] == 0 and app.summary()["abandoned"] == 0   # 集計に入れない
    app.games[gid].paused = True   # テストの後に進め続けない


# ---- Gravy 対 Levia（play/decks の最良リストと l37） ------------------------------------------------------
PLAY_DECKS = os.path.join(ROOT, "play", "decks")


@pytest.mark.parametrize("human", ["levia_l37.json", "gravy_vs_levia_best.json"])
def test_levia_matchup_bridge_reaches_every_move(tmp_path, human):
    """人が Levia でも Gravy でも、Talishar の画面から合法手がすべて押せる（Levia の追放からのプレイ・許可の選択なども）。1 局を最後まで打てる。"""
    app = App(None, [PLAY_DECKS], str(tmp_path / "r.jsonl"), key=None)
    other = "gravy_vs_levia_best.json" if human == "levia_l37.json" else "levia_l37.json"
    assert app.new_game("v" * 32, {"human_deck": "decks/" + human, "ai_deck": "decks/" + other, "first": "human"}) is None
    b, g = app.bridge("v" * 32), app.games["v" * 32]
    assert g.meta["model"] == "main"   # 対面ごとの重みが無ければ既定の AI
    rng = np.random.default_rng(7)
    n = 0
    for _ in range(4000):
        st = b.state()
        if g.over is not None:
            break
        legal = {x["index"]: x["action"] for x in g._desc()["legal"]}
        reach = {a for acts in b.tokens.values() for a in acts}
        rest = set(legal) - reach
        assert all(legal[a].get("t") in ("pass", "ok") for a in rest), [legal[a] for a in rest]   # パスは画面のパスのボタン
        ins = _fe_inputs(st)
        mode, cid, btn = ins[int(rng.integers(len(ins)))]
        r = b.input(mode, cid, btn)
        if b.multi is not None:   # 同じ場所の 2 つ以上の手: 窓のボタンから選ぶ
            continue
        assert r == "OK", (r, st["turnPhase"])
        n += 1
    assert n > 50
    if g.over is None:
        from play.talishar import CONCEDE_MODE
        assert b.input(CONCEDE_MODE, "", "") == "OK"


def test_hero_model_routing(tmp_path, monkeypatch):
    """--ckpt-hero: どちらかのデッキがそのヒーローの対局は、その重みの AI（AI の手・「AI の手」・評価とも）。ミラーは既定の AI。"""
    import play.server as srv
    made = []

    def fake_load(path, greedy=False):
        def pick(o, m, greedy_=None):
            made.append(path)
            return int(np.flatnonzero(m[0])[0])
        pick.probs = lambda o, m: np.full(m.shape, 1.0 / m.shape[1], np.float32)
        pick.value = None
        return pick
    monkeypatch.setattr(srv, "load_policy", fake_load)
    app = App("main.pt", [PLAY_DECKS], str(tmp_path / "r.jsonl"), key=None,
              ckpt_hero={"levia_shadowborn_abomination": "levia.pt"}, hero_label={"levia_shadowborn_abomination": "levia0 it34555"})
    assert app.new_game("a" * 32, {"human_deck": "decks/gravy_vs_levia_best.json", "ai_deck": "decks/levia_l37.json", "first": "ai", "old": True}) is None
    g = app.games["a" * 32]
    assert g.meta["model"] == "levia_shadowborn_abomination" and g.meta["ckpt"] == "levia0 it34555" and not g.meta["old"]
    assert made and set(made) == {"levia.pt"}
    assert app.probs_for(g) is app.hero_models["levia_shadowborn_abomination"]["probs"]
    made.clear()
    assert app.new_game("b" * 32, {"human_deck": "decks/gravy_mirror_67.json", "ai_deck": "decks/gravy_mirror_67.json", "first": "ai"}) is None
    g2 = app.games["b" * 32]
    assert g2.meta["model"] == "main" and set(made) == {"main.pt"} and app.probs_for(g2) is app.probs


def test_max_games_evicts_oldest(tmp_path, monkeypatch):
    """同時に持つ対局は MAX_GAMES まで（鍵なしで公開したときの守り）。超えたら一番古い対局を消し、打ちかけなら「やめた」と数える。"""
    import play.server as srv
    monkeypatch.setattr(srv, "MAX_GAMES", 3)
    app = App(None, [DECKS], str(tmp_path / "r.jsonl"), key=None)
    ids = [d["id"] for d in app.decks]
    for k in "abcd":
        assert app.new_game(k * 32, {"human_deck": ids[0], "ai_deck": ids[1], "first": "human"}) is None
        if k == "a":
            g = app.games["a" * 32]
            for _ in range(6):
                v = g.view()
                g.act(v["legal"][0]["index"], v["decisions"])
    assert sorted(app.games) == ["b" * 32, "c" * 32, "d" * 32]
    assert app.summary()["abandoned"] == 1
    assert app.new_game("b" * 32, {"human_deck": ids[0], "ai_deck": ids[1], "first": "human"}) is None   # 同じ人の作り直しでは消えない
    assert len(app.games) == 3 and "c" * 32 in app.games
