"""方策の共有の頭（--head shared）: logits の式どおり、マスク・保存→読み込み、おもちゃで無作為に勝つ、gravy で配管が通る。"""
import os

import numpy as np
import torch

from train import run
from train.envs import action_table, dims, make_env
from train.evaluate import RANDOM, load_agent, play_match
from train.model import PolicyValue, SharedCardHead


def test_action_tables():
    for kind in ("toy", "toy_big", "gravy"):
        t = action_table(kind)
        assert t.shape == (dims(kind)[2], 4)
        assert (t[:, 2] >= 0).sum() > 0 and (t[:, 2] < 0).sum() > 0


def test_shared_head_formula():
    t = action_table("gravy")
    torch.manual_seed(0)
    hd = SharedCardHead(16, t, card_dim=8)
    with torch.no_grad():
        hd.card_bias.normal_()
        hd.q.weight.normal_()
    h = torch.randn(5, 16)
    out = hd(h)
    assert out.shape == (5, len(t))
    q = hd.q(h).view(5, hd.n_types, 8)
    types = sorted({(int(k), int(z)) for k, z, c, *_ in t if c >= 0})
    cidx = [i for i in range(len(t)) if t[i, 2] >= 0]
    for j, i in enumerate(cidx[::17]):
        jj = cidx.index(i)
        ty = types.index((int(t[i, 0]), int(t[i, 1])))
        want = q[:, ty] @ hd.emb[t[i, 2]] + hd.card_bias[jj]
        torch.testing.assert_close(out[:, i], want)
    oidx = [i for i in range(len(t)) if t[i, 2] < 0]
    torch.testing.assert_close(out[:, oidx], hd.other(h))
    # 同じカードの埋め込みは種類の間で共有（手札の札とアイテムの札で同じ e）
    assert hd.emb.shape[0] == int(t[:, 2].max()) + 1


def test_shared_learns_toy(tmp_path):
    """おもちゃのゲームを shared の頭で学習して無作為に勝つ（linear と同じ設定）。"""
    out = str(tmp_path / "learn")
    rec = run.main(["--envs", "2048", "--steps", "32", "--width", "64", "--depth", "2", "--minibatch", "16384",
                    "--threads", "2", "--iters", "12", "--eval-every", "12", "--eval-envs", "1024", "--ckpt-every", "12",
                    "--head", "shared", "--card-dim", "8", "--out", out, "--quiet"])
    assert rec["eval_random_score"] > 0.9, rec
    ag = load_agent(os.path.join(out, "ckpt_000012.pt"))
    assert ag.net.config["head"] == "shared"
    env = make_env("toy", 512, 2, 5)
    assert play_match(env, ag, RANDOM, games_per_env=1, seed=2)["score"] > 0.85


def test_shared_gravy_pipeline(tmp_path):
    small = ["--env", "gravy", "--envs", "64", "--steps", "8", "--width", "32", "--depth", "1", "--minibatch", "256",
             "--epochs", "1", "--threads", "2", "--league-frac", "0.5", "--snapshot-every", "1", "--eval-every", "0",
             "--max-decisions", "60", "--quiet", "--head", "shared"]
    rec = run.main(small + ["--out", str(tmp_path / "g"), "--iters", "2", "--ckpt-every", "2"])
    assert all(np.isfinite(rec[k]) for k in ("loss_pg", "loss_v", "entropy"))
    o, c, a = dims("gravy")
    net = PolicyValue(o, c, a, width=32, depth=1, head="shared", action_table=action_table("gravy").tolist())
    env = make_env("gravy", 8, 1, 0)
    lg = net.logits(torch.from_numpy(env.obs), torch.from_numpy(env.mask))
    assert (lg[torch.from_numpy(env.mask) == 0] < -1e8).all()
