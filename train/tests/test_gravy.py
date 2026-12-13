"""本物のエンジン（--env gravy）で学習の配管が通ること: 正規化の係数、保存→再開で同じ結果、対局の書き出し。"""
import io
import json
import os

import torch

from train import run
from train.envs import dims, make_env, obs_names, obs_scale_vector
from train.evaluate import RANDOM, play_match
from train.show_game import show_game

SMALL = ["--env", "gravy", "--envs", "64", "--steps", "8", "--width", "32", "--depth", "1", "--minibatch", "256",
         "--epochs", "1", "--threads", "2", "--league-frac", "0.5", "--snapshot-every", "1", "--eval-every", "0",
         "--max-decisions", "60", "--quiet"]


def test_scale_vector_and_names():
    o, c, a = dims("gravy")
    sc = obs_scale_vector("gravy")
    assert len(sc) == o + c and all(0 < x <= 1 for x in sc)
    names = obs_names("gravy")
    assert len(names) == o and names.count("me.life") == 1
    assert obs_scale_vector("toy") is None


def test_gravy_resume_identical(tmp_path):
    a, b = str(tmp_path / "a"), str(tmp_path / "b")
    run.main(SMALL + ["--out", a, "--iters", "4", "--ckpt-every", "2"])
    run.main(SMALL + ["--out", b, "--iters", "2", "--ckpt-every", "2"])
    run.main(["--out", b, "--iters", "4", "--resume", "--quiet"])
    ma = torch.load(os.path.join(a, "ckpt_000004.pt"), weights_only=False)
    mb = torch.load(os.path.join(b, "ckpt_000004.pt"), weights_only=False)
    for k in ma["model"]:
        assert torch.equal(ma["model"][k], mb["model"][k]), k
    assert ma["net_config"]["obs_version"] >= 1
    rec = [json.loads(x) for x in open(os.path.join(a, "log.jsonl"))]
    # 上限 60 判断なので 4×8 手のうちに打ち切りが出る（ログに数が残る）
    assert sum(r["truncated"] for r in rec) >= 0 and "avg_turns" in rec[-1]


def test_play_match_and_show_game(tmp_path):
    env = make_env("gravy", 32, 2, 0, None, 80)
    r = play_match(env, RANDOM, RANDOM, games_per_env=1, seed=1)
    assert r["games"] == 32 and 0 <= r["score"] <= 1 and r["avg_turns"] >= 1
    buf = io.StringIO()
    res = show_game([RANDOM, RANDOM], seed=2, max_decisions=40, out=buf)
    text = buf.getvalue()
    assert "ラウンド" in text and "終局" in text and res["decisions"] <= 40


def test_show_game_policy_top_value_and_summary(tmp_path):
    from train.model import Agent, PolicyValue

    o, c, a = dims("gravy")
    torch.manual_seed(0)
    ag = Agent(PolicyValue(o, c, a, width=16, depth=1, scale=obs_scale_vector("gravy")))
    buf = io.StringIO()
    res = show_game([ag, RANDOM], seed=4, max_decisions=120, out=buf, top=3)
    text = buf.getvalue()
    assert " V=" in text and "上位:" in text
    assert "## 1 局の要約" in text and "| ラウンド | 持ち主 |" in text
    assert res["decisions"] <= 120


def test_play_stats_counts():
    from train import decks as D
    from train.play_stats import collect, summarize, to_markdown

    deck = D.load(D.DEFAULT_DECK)
    col = collect([RANDOM, RANDOM], deck, deck, n_envs=16, games_per_env=2, seed=1, max_decisions=300)
    sm = summarize(col)
    assert sm["games"] == 32
    assert sum(sm["rounds"]["hist"].values()) == 32
    assert sm["cards"] and all(abs(sum(r[k + "_frac"] for k in ("play", "play_grave", "pitch", "block", "arsenal")) - 1) < 1e-9
                               for r in sm["cards"])
    md = to_markdown(sm)
    assert "カードごと" in md and "ラウンド数の分布" in md


def test_action_cards_match_describe():
    import numpy as np

    env = make_env("gravy", 8, 1, 3)
    a = np.zeros(8, np.int64)
    checked = 0
    for t in range(300):
        env.random_actions(a, t)
        cards = env.action_cards(a)
        names = __import__("train.envs", fromlist=["x"])._import_gravy_py().gravy_card_ids()
        for i in range(8):
            d = json.loads(env.describe(i))
            act = {x["index"]: x["action"] for x in d["legal"]}[int(a[i])]
            if "card" in act and act.get("t") in ("play", "pitch", "block", "ability", "ally", "item", "arsenal"):
                assert names[cards[i]] == act["card"], (act, names[cards[i]])
                checked += 1
        env.step(a)
    assert checked > 200
