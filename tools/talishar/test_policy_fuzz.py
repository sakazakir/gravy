"""policy_fuzz.py・policy_serve のテスト（要 php・/tmp/Talishar・engine/target/release/policy_serve）。

  cd engine && cargo build --release -j 2 --bin policy_serve
  python3 -m pytest -q tools/talishar/test_policy_fuzz.py

チェックポイントは小さい無作為のネットをその場で作る（学習済みのものに依らない）。
"""
import copy
import json
import os
import random
import shutil
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)
import policy_fuzz as pf  # noqa: E402
from make_scenario import scenario  # noqa: E402

TAL = os.environ.get("TALISHAR_DIR", "/tmp/Talishar")
DECK = os.path.join(ROOT, "data/decks/gravy_best_1207.json")
pytestmark = pytest.mark.skipif(not (shutil.which("php") and os.path.isdir(TAL) and os.path.exists(pf.ENGINE)),
                                reason="php・Talishar・policy_serve のどれかが無い")


def engine_hello():
    e = pf.Engine(scenario(DECK, DECK, 1))
    h = e.hello
    e.close()
    return h


def make_ckpt(path, obs_version=None, n_actions=None):
    torch = pytest.importorskip("torch")
    sys.path.insert(0, ROOT)
    from train.model import net_from_config

    h = engine_hello()
    cobs = h["cobs_dim"]  # エンジンの COBS_DIM（policy_serve の開始の返答）
    cfg = dict(obs_dim=h["obs_dim"], cobs_dim=cobs, n_actions=n_actions or h["n_actions"], width=16, depth=1,
               obs_scale=0.125, scale=[0.125] * (h["obs_dim"] + cobs),
               obs_version=h["obs_version"] if obs_version is None else obs_version)
    torch.manual_seed(0)
    net = net_from_config(cfg)
    torch.save({"iter": 0, "model": net.state_dict(), "net_config": cfg}, path)
    return path


@pytest.fixture(scope="module")
def ckpt(tmp_path_factory):
    return make_ckpt(str(tmp_path_factory.mktemp("ck") / "ck.pt"))


def test_policy_serve_protocol():
    sc = scenario(DECK, DECK, 3)
    e = pf.Engine(sc)
    h = e.hello
    assert h["obs_version"] >= 1 and len(h["obs"]) == h["obs_dim"] and h["n_actions"] >= 496
    assert h["current"] in (1, 2) and h["legal"]
    # 合法でない行動は進めずに error
    bad = e.send({"a": 499})
    assert "error" in bad and bad["state"] == h["state"]
    # 正規化入力で進める（パス）
    r = e.send({"n": {"t": "pass"}})
    assert "error" not in r and r["state"] != h["state"]
    # check: 自分の状態を渡せば差は無い
    c = e.send({"check": r["state"]})
    assert c["diff"] == []
    e.close()


def test_one_game_to_the_end(ckpt):
    pol = pf.Policy(ckpt)
    sc = scenario(DECK, DECK, 7001)
    r = pf.play_game(7001, sc, pol, TAL, pf.ENGINE, 4000)
    assert r["stop"]["kind"] == "end", r["stop"]
    assert r["winner"] in (1, 2) and r["steps"] > 100 and r["decisions"] > 0
    assert len(r["record"]["inputs"]) == r["steps"]
    # 記録した入力列で再現すると同じ所まで一致する
    rr = pf.play_game(7001, sc, pf.Scripted(r["record"]["inputs"]), TAL, pf.ENGINE, r["steps"] + 1)
    assert rr["stop"]["kind"] == "end" and rr["steps"] == r["steps"]


def test_artificial_state_mismatch_is_detected(ckpt, tmp_path):
    """エンジンにだけライフの違う開始局面を渡すと、最初の判断点で p1.life のずれとして止まり、再現ファイルが残る。"""
    pol = pf.Policy(ckpt)
    sc = scenario(DECK, DECK, 7002)
    esc = copy.deepcopy(sc)
    esc["p1"]["life"] = 19
    r = pf.play_game(7002, sc, pol, TAL, pf.ENGINE, 100, engine_sc=esc)
    assert r["stop"]["kind"] == "state" and r["stop"]["k"] == 0
    assert any(d[0] == "p1.life" for d in r["stop"]["diff"])
    a = {"out": str(tmp_path), "ckpt": ckpt, "temp": 1.0, "greedy": False, "epsilon": 0.0, "commit": "x"}
    pf.save_game(r, a)
    mm = json.load(open(tmp_path / "mismatch_g7002.json"))
    assert mm["stop"]["kind"] == "state" and mm["scenario"] == sc


def test_artificial_mid_game_mismatch(ckpt):
    """途中の手でエンジンにだけ余分な 1 手（パス）を入れると、次の判断点で止まる。"""
    pol = pf.Policy(ckpt)
    sc = scenario(DECK, DECK, 7003)
    orig = pf.Engine.send
    count = {"n": 0}

    def send(self, obj):
        if "a" in obj:
            count["n"] += 1
            if count["n"] == 20:
                orig(self, obj)
                obj = {"n": {"t": "pass"}}
        return orig(self, obj)

    pf.Engine.send = send
    try:
        r = pf.play_game(7003, sc, pol, TAL, pf.ENGINE, 200)
    finally:
        pf.Engine.send = orig
    assert r["stop"]["kind"] in ("state", "legal") and r["stop"]["k"] == 20, r["stop"]
    # 巻き戻し: 最後の一致点（#19 の入力の前）まで同じ手で進め、別の手で続ける（細工なしなら先へ進める）
    ins = r["record"]["inputs"]
    br = pf.play_game(7003, sc, pol, TAL, pf.ENGINE, 60, prefix=ins[:19], avoid=ins[19]["n"], rng=random.Random(5))
    assert br["stop"]["kind"] in ("max_steps", "end"), br["stop"]
    assert [x["n"] for x in br["record"]["inputs"][:19]] == [x["n"] for x in ins[:19]]


def test_obs_version_mismatch_stops(tmp_path):
    p = make_ckpt(str(tmp_path / "old.pt"), obs_version=999)
    pol = pf.Policy(p)
    with pytest.raises(SystemExit, match="観測の版が違う"):
        pol.check_engine(engine_hello())


def test_fewer_actions_falls_back_to_uniform(tmp_path):
    """行動数の少ない（v1 の 496）チェックポイントでも、外の番号が合法な判断点は一様に選んで進む。"""
    p = make_ckpt(str(tmp_path / "small.pt"), n_actions=496)
    pol = pf.Policy(p)
    obs = engine_hello()["obs"]
    rng = random.Random(0)
    i, how, _ = pol.choose(obs, [0, 500], rng)
    assert how == "uniform_fallback" and i in (0, 500)
    i, how, _ = pol.choose(obs, [0, 14], rng)
    assert how == "policy" and i in (0, 14)


def test_game_stats_shape():
    rows = [{"phase": "M", "current": 1, "main": 1, "turn": 0, "allies": [1, 0], "gold": [2, 0],
             "n": {"t": "play", "from": "grave", "card": "x"}},
            {"phase": "M", "current": 1, "main": 1, "turn": 0, "allies": [1, 0], "gold": [1, 0], "n": {"t": "pass"}}]
    s = pf.game_stats(rows)
    assert s["acts_per_turn"] == [1] and s["max_gold"] == 2 and s["kinds"]["play:grave"] == 1
    m = pf.merge_stats([s, s])
    assert m["games"] == 2 and m["kinds_per_game"]["play:grave"] == 1.0
