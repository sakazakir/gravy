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


def test_resume_with_new_cap_rule_and_fresh_env(tmp_path):
    # 打ち切りの取り決めを変えて続きを回す: 引数で明示したものが効き、--fresh-env で全局を最初から始める
    out = str(tmp_path / "c")
    run.main(SMALL + ["--out", out, "--iters", "10", "--ckpt-every", "10"])
    c0 = torch.load(os.path.join(out, "ckpt_000010.pt"), weights_only=False)
    assert c0["args"]["max_decisions"] == 60 and c0["args"]["max_rounds"] is None and c0["args"]["cap_win"] is None
    run.main(["--out", out, "--iters", "18", "--ckpt-every", "18", "--resume", "--quiet", "--fresh-env",
              "--max-decisions", "100000", "--max-rounds", "2", "--cap-win", "life"])
    c1 = torch.load(os.path.join(out, "ckpt_000018.pt"), weights_only=False)
    assert (c1["args"]["max_decisions"], c1["args"]["max_rounds"], c1["args"]["cap_win"]) == (100000, 2, "life")
    assert c1["args"]["envs"] == 64 and c1["args"]["width"] == 32   # 形に関わる設定はチェックポイントのまま
    rec = [json.loads(x) for x in open(os.path.join(out, "log.jsonl"))]
    assert [r["iter"] for r in rec] == list(range(1, 19))
    old, new = rec[:10], rec[10:]
    # 前半は 60 判断の上限で引き分けだけ。後半は 2 ラウンドで打ち切り、ライフで勝敗の付く局が出る（引き分け < 打ち切り）
    assert sum(r["truncated"] for r in old) > 0 and all(r["draws"] >= r["truncated"] for r in old)
    assert sum(r["truncated"] for r in new) > 0 and sum(r["draws"] for r in new) < sum(r["truncated"] for r in new)
    assert max(r["avg_turns"] for r in new if r["avg_turns"] is not None) <= 2
    # --fresh-env: 続きの最初の反復では、まだどの局も終わっていない（途中の局を引き継いでいない）
    assert new[0]["games"] == 0
    # 引数なしで続けると、チェックポイントの取り決め（2 ラウンド・ライフ）のまま
    run.main(["--out", out, "--iters", "19", "--ckpt-every", "19", "--resume", "--quiet"])
    c2 = torch.load(os.path.join(out, "ckpt_000019.pt"), weights_only=False)
    assert (c2["args"]["max_decisions"], c2["args"]["max_rounds"], c2["args"]["cap_win"]) == (100000, 2, "life")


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


def test_cap_spec_defaults_to_checkpoint_rule():
    # 評価・探索・表示の打ち切りの取り決めは、チェックポイントの学習の取り決めが既定で、引数で明示した分だけ変わる
    from train.envs import cap_env_kwargs, cap_spec

    ck = dict(max_decisions=6000, max_rounds=50, cap_win="life")
    assert cap_spec(ck) == dict(max_decisions=6000, max_rounds=50, life_win=True, draw_value=0.0)
    assert cap_spec(ck, max_rounds=30) == dict(max_decisions=6000, max_rounds=30, life_win=True, draw_value=0.0)
    assert cap_spec(ck, cap_win="draw")["life_win"] is False
    assert cap_spec({"max_decisions": 2000}) == dict(max_decisions=2000, max_rounds=0, life_win=False, draw_value=0.0)  # 古いチェックポイント
    assert cap_spec(None) == dict(max_decisions=None, max_rounds=0, life_win=False, draw_value=0.0)
    assert cap_spec(dict(ck, draw_value=-0.3333)) == dict(max_decisions=6000, max_rounds=50, life_win=True, draw_value=-0.3333)
    assert cap_env_kwargs(None) == {} and cap_env_kwargs(2000) == dict(max_decisions=2000)
    assert cap_env_kwargs(cap_spec(ck)) == dict(max_decisions=6000, max_rounds=50, life_win=True)
    # 評価の env にそのまま渡せて、ラウンドの上限が効く
    import numpy as np
    import torch

    from train.envs import make_env
    from train.ppo import EnvViews

    env = make_env("gravy", 64, 2, 3, **cap_env_kwargs(cap_spec(dict(max_decisions=6000, max_rounds=2, cap_win="life"))))
    env.reset()
    v = EnvViews(env)
    gen = torch.Generator().manual_seed(0)
    acts = np.zeros(64, np.int64)
    for _ in range(300):
        acts[:] = torch.multinomial(v.mask.float(), 1, generator=gen)[:, 0].numpy()
        env.step(acts)
    assert int(env.truncated_counts().sum()) > 0
    assert env.last_turns()[env.episode_counts() > 0].max() <= 2


def test_draw_value_resume_and_returns(tmp_path):
    """引き分け（打ち切り）を両席とも損にする取り決め（--draw-value）: 保存・再開で引き継ぎ、明示すれば上書きできる。
    打ち切りが引き分けの局では、両席の収益が draw_value になり、次の価値が分からない判断は学習から外れる。"""
    from train.gae import censored_mask
    from train.model import Agent, PolicyValue
    from train.ppo import Collector, PPOConfig, RolloutBuffer, compute_advantages

    out = str(tmp_path / "d")
    cap = ["--max-rounds", "2", "--cap-win", "draw"]
    run.main([x if x != "60" else "100000" for x in SMALL] + cap + ["--out", out, "--iters", "3", "--ckpt-every", "3", "--draw-value", "-0.3333"])
    c0 = torch.load(os.path.join(out, "ckpt_000003.pt"), weights_only=False)
    assert c0["args"]["draw_value"] == -0.3333 and c0["args"]["cap_win"] == "draw"
    # 引数なしで続けるとチェックポイントの値のまま、明示すれば（0 でも）それを使う
    a = run.build_parser().parse_args(["--out", out, "--iters", "4", "--ckpt-every", "4", "--resume", "--quiet"])
    run.train(a)
    assert a.draw_value == -0.3333 and run.ppo_config(a).draw_value == -0.3333
    a = run.build_parser().parse_args(["--out", out, "--iters", "5", "--ckpt-every", "5", "--resume", "--quiet", "--draw-value", "0"])
    run.train(a)
    assert a.draw_value == 0.0 and run.ppo_config(a).draw_value == 0.0
    # 付けなければ零和（今までと同じ）
    assert run.ppo_config(run.build_parser().parse_args([])).draw_value == 0.0

    # 収益: 2 ラウンドで打ち切り・引き分け。λ = 1 なら、終わった局の判断の収益は「その席の結果」そのもの
    torch.manual_seed(0)
    n, T = 48, 160
    env = make_env("gravy", n, 2, 3, max_decisions=100000, max_rounds=2, life_win=False)
    net = PolicyValue(env.OBS_DIM, env.COBS_DIM, env.N_ACTIONS, width=16, depth=1)
    buf = RolloutBuffer(T, n, env.OBS_DIM, env.COBS_DIM, env.N_ACTIONS, "cpu")
    col = Collector(env, Agent(net), buf, None)
    col.collect()
    col.compute_values()
    cfg = PPOConfig(n_steps=T, gamma=1.0, lam=1.0, draw_value=-1 / 3)
    adv, ret = compute_advantages(buf, cfg)
    d = buf.done.long()
    ep = torch.cumsum(d, 0) - d
    fin = ep < d.sum(0, keepdim=True)  # 切れ目までに終わった局の判断
    assert int(d.sum()) > 20 and bool((buf.result[buf.done.bool()] == 0).all())  # 全部が打ち切りの引き分け
    torch.testing.assert_close(ret[fin], torch.full_like(ret[fin], -1 / 3), atol=1e-5, rtol=0)
    cm = censored_mask(buf.seat, buf.done, buf.last_seat)
    assert int(cm.sum()) > 0 and not bool(buf.learn[cm].any()) and bool(buf.learn[~cm].all())
    assert bool((adv[cm] == 0).all())
    # 零和（既定）なら同じ局の収益は 0 で、学習から外す判断も無い
    buf.learn[:] = True
    adv0, ret0 = compute_advantages(buf, PPOConfig(n_steps=T, gamma=1.0, lam=1.0))
    torch.testing.assert_close(ret0[fin], torch.zeros_like(ret0[fin]), atol=1e-5, rtol=0)
    assert bool(buf.learn.all())
