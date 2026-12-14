"""学習の端から端まで: 保存→再開で同じ結果、リーグ、評価、おもちゃのゲームを学習して無作為に勝つ。"""
import json
import os
import shutil

import numpy as np
import pytest
import torch

from train import run
from train.envs import make_env
from train.evaluate import RANDOM, play_match
from train.league import League
from train.model import Agent, PolicyValue
from train.ppo import Collector, RolloutBuffer

SMALL = ["--envs", "256", "--steps", "16", "--width", "32", "--depth", "2", "--minibatch", "1024", "--epochs", "2",
         "--threads", "2", "--league-frac", "0.5", "--snapshot-every", "1", "--eval-every", "2", "--eval-envs", "64",
         "--quiet"]


def params(path):
    ck = torch.load(path, map_location="cpu", weights_only=False)
    return ck["model"], ck["opt"]


def test_resume_gives_identical_result(tmp_path):
    a, b = str(tmp_path / "a"), str(tmp_path / "b")
    run.main(SMALL + ["--out", a, "--iters", "4", "--ckpt-every", "2"])
    run.main(SMALL + ["--out", b, "--iters", "2", "--ckpt-every", "2"])
    run.main(["--out", b, "--iters", "4", "--resume", "--quiet"])
    ma, _ = params(os.path.join(a, "ckpt_000004.pt"))
    mb, _ = params(os.path.join(b, "ckpt_000004.pt"))
    for k in ma:
        assert torch.equal(ma[k], mb[k]), k
    la = [json.loads(x) for x in open(os.path.join(a, "log.jsonl"))]
    lb = [json.loads(x) for x in open(os.path.join(b, "log.jsonl"))]
    assert [r["iter"] for r in lb] == [1, 2, 3, 4]
    # 古いチェックポイントからやり直すと、その後のログは捨てて書き直す（スレッド数を変えても同じ結果）
    run.main(["--out", b, "--iters", "4", "--resume", os.path.join(b, "ckpt_000002.pt"), "--threads", "1", "--quiet"])
    lc = [json.loads(x) for x in open(os.path.join(b, "log.jsonl"))]
    assert [r["iter"] for r in lc] == [1, 2, 3, 4]
    mc, _ = params(os.path.join(b, "ckpt_000004.pt"))
    for k in ma:
        assert torch.equal(ma[k], mc[k]), k
    for x, y in zip(la, lb):
        for k in ("loss_pg", "loss_v", "entropy", "games", "league_games", "opponent_iter"):
            assert x[k] == y[k], (k, x["iter"])


def test_checkpoint_keep_limit(tmp_path):
    out = str(tmp_path / "k")
    # 数の上限だけを見る（書いたばかりのものを残す --keep-age の既定 300 秒は切る。そちらは test_prune_keeps_young_checkpoints）
    run.main(SMALL + ["--out", out, "--iters", "5", "--ckpt-every", "1", "--keep", "2", "--keep-age", "0", "--eval-every", "0"])
    assert sorted(os.listdir(out)) == ["ckpt_000004.pt", "ckpt_000005.pt", "log.jsonl"]
    rec = [json.loads(x) for x in open(os.path.join(out, "log.jsonl"))]
    for r in rec:  # 内訳の合計と実時間
        assert abs(r["t_unaccounted"]) < max(0.1 * r["wall"], 0.05)


def test_league_learn_mask():
    torch.manual_seed(0)
    n = 64
    env = make_env("toy", n, 1, 0)
    net = PolicyValue(env.OBS_DIM, env.COBS_DIM, env.N_ACTIONS, width=16, depth=1)
    ag = Agent(net)
    lg = League(n, 0.5, net.config, "cpu", snapshot_every=1)
    lg.maybe_snapshot(1, net)
    assert lg.pick_opponent() == 1 and lg.active
    buf = RolloutBuffer(40, n, env.OBS_DIM, env.COBS_DIM, env.N_ACTIONS, "cpu")
    st = Collector(env, ag, buf, lg).collect()
    L = lg.n_league
    assert L == 32
    opp = (buf.seat[:, :L] == lg.opp_seat[None])
    assert torch.equal(buf.learn[:, :L], ~opp)
    assert bool(buf.learn[:, L:].all())
    assert st["league_games"] == int(buf.done[:, :L].sum())


def test_league_opponent_actions_come_from_opponent_net():
    """相手のネットを「常に PASS」にすると、league の局の相手の席の手は全部 PASS になる。"""
    torch.manual_seed(0)
    n = 64
    env = make_env("toy", n, 1, 0)
    A = env.N_ACTIONS
    net = PolicyValue(env.OBS_DIM, env.COBS_DIM, A, width=16, depth=1)
    lg = League(n, 0.5, net.config, "cpu", snapshot_every=1)
    passer = PolicyValue(env.OBS_DIM, env.COBS_DIM, A, width=16, depth=1)
    with torch.no_grad():
        passer.pi[-1].weight.zero_()
        passer.pi[-1].bias.zero_()
        passer.pi[-1].bias[A - 1] = 100.0  # PASS（行動 2K = 最後）
    lg.maybe_snapshot(1, passer)
    lg.pick_opponent()
    buf = RolloutBuffer(30, n, env.OBS_DIM, env.COBS_DIM, A, "cpu")
    Collector(env, Agent(net), buf, lg).collect()
    L = lg.n_league
    opp = buf.seat[:, :L] == lg.opp_seat[None]
    assert bool((buf.act[:, :L][opp] == A - 1).all())
    assert bool((buf.act[:, L:] != A - 1).any())


def test_evaluate_random_vs_random():
    env = make_env("toy", 512, 2, 1)
    r = play_match(env, RANDOM, RANDOM, games_per_env=2, seed=3)
    assert r["games"] == 1024
    lo, hi = r["ci95"]
    assert lo < 0.5 < hi or abs(r["score"] - 0.5) < 0.05


def test_learns_to_beat_random(tmp_path):
    """おもちゃのゲームを学習して無作為の方策に明確に勝つ（CPU 2 スレッドで約 5 秒）。"""
    out = str(tmp_path / "learn")
    env = make_env("toy", 1024, 2, 77)
    torch.manual_seed(0)
    net0 = PolicyValue(env.OBS_DIM, env.COBS_DIM, env.N_ACTIONS, width=64, depth=2)
    before = play_match(env, Agent(net0), RANDOM, games_per_env=1, seed=1)
    assert 0.35 < before["score"] < 0.65  # 学習前はおよそ互角
    rec = run.main(["--envs", "2048", "--steps", "32", "--width", "64", "--depth", "2", "--minibatch", "16384",
                    "--threads", "2", "--iters", "12", "--eval-every", "12", "--eval-envs", "1024", "--ckpt-every", "12",
                    "--out", out, "--quiet"])
    assert rec["eval_random_score"] > 0.9, rec
    assert rec["eval_random_ci95"][0] > 0.85
    from train.evaluate import load_agent

    after = play_match(env, load_agent(os.path.join(out, "ckpt_000012.pt")), RANDOM, games_per_env=1, seed=2)
    assert after["score"] > 0.9


def test_amp_runs(tmp_path):
    rec = run.main(SMALL + ["--out", str(tmp_path / "amp"), "--iters", "2", "--amp", "--ckpt-every", "0"])
    assert all(np.isfinite(rec[k]) for k in ("loss_pg", "loss_v", "entropy", "kl"))


@pytest.mark.slow
def test_compile_matches_eager(tmp_path):
    """torch.compile の有無で同じ損失（CPU でコンパイルに約 30 秒）。"""
    a = run.main(SMALL + ["--out", str(tmp_path / "e"), "--iters", "2", "--ckpt-every", "0", "--eval-every", "0"])
    b = run.main(SMALL + ["--out", str(tmp_path / "c"), "--iters", "2", "--ckpt-every", "0", "--eval-every", "0",
                          "--compile"])
    for k in ("loss_pg", "loss_v", "entropy"):
        assert abs(a[k] - b[k]) < 1e-4 * max(1.0, abs(a[k])), k


def test_resume_rejects_other_engine_shape():
    """再開の検査: 観測の版・観測の次元・critic の次元・行動数のどれかが違うチェックポイントははっきりしたエラーで止める。"""
    import pytest

    now = dict(obs_version=2, obs_dim=10, cobs_dim=3, n_actions=50)
    run.check_compat(dict(now), now)
    for k, v in (("obs_version", 1), ("obs_dim", 9), ("cobs_dim", 4), ("n_actions", 49)):
        with pytest.raises(ValueError, match=k):
            run.check_compat(dict(now, **{k: v}), now)


def test_prune_keeps_young_checkpoints(tmp_path):
    """--keep を超えても、書いてから --keep-age 秒たっていないものは消さない（Vast の退避が取りこぼさない）。"""
    import time as _t

    for i in range(6):
        p = tmp_path / f"ckpt_{i:06d}.pt"
        p.write_bytes(b"x")
        os.utime(p, (_t.time() - 1000 + i * 100, _t.time() - 1000 + i * 100))  # 0..5 は 1000..500 秒前
    run.prune(str(tmp_path), 2, keep_age=750, now=_t.time())
    left = sorted(f.name for f in tmp_path.iterdir())
    # 新しい 2 個（4, 5）と、750 秒たっていない 3（700 秒前）が残る。0..2 は消える
    assert left == ["ckpt_000003.pt", "ckpt_000004.pt", "ckpt_000005.pt"]
    run.prune(str(tmp_path), 0, keep_age=0)  # keep 0 は全部残す
    assert len(list(tmp_path.iterdir())) == 3


def test_max_hours_stops_and_saves(tmp_path):
    out = str(tmp_path / "h")
    # 実時間の上限に達した反復で保存して終わる（--iters まで進まない）
    rec = run.main(SMALL + ["--out", out, "--iters", "50", "--ckpt-every", "1000", "--max-hours", "1e-9", "--eval-every", "0"])
    assert rec["iter"] == 1
    assert sorted(os.listdir(out)) == ["ckpt_000001.pt", "log.jsonl"]


def test_ckpt_no_league_is_small_and_resumes(tmp_path):
    a, b = str(tmp_path / "a"), str(tmp_path / "b")
    common = ["--iters", "3", "--ckpt-every", "3", "--snapshot-every", "1", "--eval-every", "0"]
    run.main(SMALL + ["--out", a] + common)
    run.main(SMALL + ["--out", b, "--ckpt-no-league"] + common)
    ca = torch.load(os.path.join(a, "ckpt_000003.pt"), map_location="cpu", weights_only=False)
    cb = torch.load(os.path.join(b, "ckpt_000003.pt"), map_location="cpu", weights_only=False)
    assert len(ca["league"]["pool"]) == 3 and cb["league"] is None
    assert os.path.getsize(os.path.join(b, "ckpt_000003.pt")) < os.path.getsize(os.path.join(a, "ckpt_000003.pt"))
    for k in ca["model"]:  # league を保存しないだけで、学習の結果は変わらない
        assert torch.equal(ca["model"][k], cb["model"][k]), k
    # league が空のチェックポイントから再開できる（相手は溜め直す）
    run.main(["--out", b, "--iters", "5", "--resume", "--quiet"])
    lb = [json.loads(x) for x in open(os.path.join(b, "log.jsonl"))]
    assert [r["iter"] for r in lb] == [1, 2, 3, 4, 5]
    assert lb[3]["opponent_iter"] is None and lb[4]["opponent_iter"] == 4


def _lr(path):
    ck = torch.load(path, map_location="cpu", weights_only=False)
    return ck["args"], [g["lr"] for g in ck["opt"]["param_groups"]]


def _log(out):
    return [json.loads(x) for x in open(os.path.join(out, "log.jsonl"))]


def test_resume_keeps_lr_unless_given(tmp_path):
    """再開のとき: --lr を明示しなければチェックポイントの値、明示すればその値（最適化の状態の値も）。"""
    a, b, c = str(tmp_path / "a"), str(tmp_path / "b"), str(tmp_path / "c")
    common = ["--ckpt-every", "2", "--eval-every", "0"]
    run.main(SMALL + ["--out", a, "--iters", "2", "--lr", "1e-3"] + common)
    args, lrs = _lr(os.path.join(a, "ckpt_000002.pt"))
    assert args["lr"] == 1e-3 and lrs == [1e-3] and args["lr_end"] is None
    for d in (b, c):
        os.makedirs(d)
        shutil.copy(os.path.join(a, "ckpt_000002.pt"), d)
        shutil.copy(os.path.join(a, "log.jsonl"), d)
    # 明示なし: チェックポイントの学習率のまま
    run.main(["--out", b, "--iters", "4", "--resume", "--quiet"])
    args, lrs = _lr(os.path.join(b, "ckpt_000004.pt"))
    assert args["lr"] == 1e-3 and lrs == [1e-3]
    assert [r["lr"] for r in _log(b)] == [1e-3] * 4
    # 明示: その値で続ける（1/10 にすると、同じ出発点からの 1 反復の重みの動きが小さくなる）
    run.main(["--out", c, "--iters", "4", "--resume", "--lr", "1e-4", "--quiet"])
    args, lrs = _lr(os.path.join(c, "ckpt_000004.pt"))
    assert args["lr"] == 1e-4 and lrs == [1e-4]
    assert [r["lr"] for r in _log(c)] == [1e-3, 1e-3, 1e-4, 1e-4]
    m0, _ = params(os.path.join(a, "ckpt_000002.pt"))
    mb, _ = params(os.path.join(b, "ckpt_000004.pt"))
    mc, _ = params(os.path.join(c, "ckpt_000004.pt"))
    move = lambda m: sum(float(((m[k].double() - m0[k].double()) ** 2).sum()) for k in m0 if torch.is_floating_point(m0[k])) ** 0.5
    assert 0 < move(mc) < 0.5 * move(mb)


def test_lr_decay_schedule_and_resume(tmp_path):
    """--lr-end と --lr-decay-iters: 等比で下げて、その後は --lr-end。途中で止めて続けても同じ列・同じ重み
    （--resume だけでも、同じ引数を付けて起動し直しても）。"""
    a, b, c = str(tmp_path / "a"), str(tmp_path / "b"), str(tmp_path / "c")
    sched = ["--lr", "1e-3", "--lr-end", "1e-4", "--lr-decay-iters", "4", "--eval-every", "0"]
    run.main(SMALL + ["--out", a, "--iters", "6", "--ckpt-every", "6"] + sched)
    want = [1e-3 * (0.1 ** (min(i, 4) / 4)) for i in range(1, 7)]
    got = [r["lr"] for r in _log(a)]
    assert got == pytest.approx(want, rel=1e-12) and got[3] == pytest.approx(1e-4) and got[5] == pytest.approx(1e-4)
    ma, _ = params(os.path.join(a, "ckpt_000006.pt"))
    # b: --resume だけで続ける。c: 同じ引数を付けたまま起動し直す（台本を同じコマンドで再起動する形）。どちらも下げ方は続き
    for d, extra in ((b, []), (c, sched)):
        run.main(SMALL + ["--out", d, "--iters", "3", "--ckpt-every", "3"] + sched)
        run.main(["--out", d, "--iters", "6", "--ckpt-every", "6", "--resume", "--quiet"] + extra)
        assert [r["lr"] for r in _log(d)] == got, d
        md, _ = params(os.path.join(d, "ckpt_000006.pt"))
        for k in ma:
            assert torch.equal(ma[k], md[k]), (d, k)
        args, lrs = _lr(os.path.join(d, "ckpt_000006.pt"))
        assert args["lr"] == 1e-3 and args["lr_decay_from"] == 0 and lrs == pytest.approx([1e-4])


def test_lr_decay_given_on_resume_starts_there(tmp_path):
    """再開のときに下げ方を指定すると、その時点から下げ始める。--lr が無ければチェックポイントの時点の値から。
    そこからさらに止めて続けても（下げ始めが 0 でないチェックポイント）同じ列・同じ重み。"""
    a, b = str(tmp_path / "a"), str(tmp_path / "b")
    base = ["--iters", "2", "--ckpt-every", "2", "--lr", "1e-3", "--eval-every", "0"]
    dec = ["--lr-end", "1e-5", "--lr-decay-iters", "4"]
    run.main(SMALL + ["--out", a] + base)
    run.main(["--out", a, "--iters", "7", "--ckpt-every", "7", "--resume", "--quiet"] + dec)
    got = [r["lr"] for r in _log(a)]
    want = [1e-3, 1e-3] + [1e-3 * (1e-2 ** (min(k, 4) / 4)) for k in range(1, 6)]
    assert got == pytest.approx(want, rel=1e-9) and got[5] == pytest.approx(1e-5)
    args, _ = _lr(os.path.join(a, "ckpt_000007.pt"))
    assert args["lr"] == 1e-3 and args["lr_end"] == 1e-5 and args["lr_decay_iters"] == 4 and args["lr_decay_from"] == 2
    # 下げている途中（反復 4）で止めて、引数なしと同じ引数つきで続ける
    run.main(SMALL + ["--out", b] + base)
    run.main(["--out", b, "--iters", "4", "--ckpt-every", "4", "--resume", "--quiet"] + dec)
    run.main(["--out", b, "--iters", "5", "--ckpt-every", "5", "--resume", "--quiet"])
    run.main(["--out", b, "--iters", "7", "--ckpt-every", "7", "--resume", "--quiet"] + dec)
    assert [r["lr"] for r in _log(b)] == got
    ma, _ = params(os.path.join(a, "ckpt_000007.pt"))
    mb, _ = params(os.path.join(b, "ckpt_000007.pt"))
    for k in ma:
        assert torch.equal(ma[k], mb[k]), k
    assert _lr(os.path.join(b, "ckpt_000007.pt"))[0]["lr_decay_from"] == 2


def test_lr_change_while_decaying(tmp_path):
    """下げている途中のチェックポイントからの再開で指定を変える: --lr だけ → その値からもう一度 N 反復かけて下げる。
    --lr-decay-iters 0 → その時点の値で固定。間違った組み合わせは黙って回さずにエラー。"""
    a, b, c = str(tmp_path / "a"), str(tmp_path / "b"), str(tmp_path / "c")
    sched = ["--lr", "1e-3", "--lr-end", "1e-5", "--lr-decay-iters", "4", "--eval-every", "0"]
    for d in (a, b, c):
        run.main(SMALL + ["--out", d, "--iters", "2", "--ckpt-every", "2"] + sched)
    run.main(["--out", a, "--iters", "5", "--ckpt-every", "5", "--resume", "--lr", "1e-4", "--quiet"])
    assert [r["lr"] for r in _log(a)][2:] == pytest.approx([1e-4 * (0.1 ** (k / 4)) for k in (1, 2, 3)], rel=1e-9)
    args, _ = _lr(os.path.join(a, "ckpt_000005.pt"))
    assert args["lr"] == 1e-4 and args["lr_end"] == 1e-5 and args["lr_decay_iters"] == 4 and args["lr_decay_from"] == 2
    cur = _log(b)[1]["lr"]  # 反復 2 で使っていた値（1e-3 → 1e-5 の半分 = 1e-4）
    assert cur == pytest.approx(1e-4)
    run.main(["--out", b, "--iters", "4", "--ckpt-every", "4", "--resume", "--lr-decay-iters", "0", "--quiet"])
    assert [r["lr"] for r in _log(b)][2:] == pytest.approx([cur, cur], rel=1e-12)
    args, lrs = _lr(os.path.join(b, "ckpt_000004.pt"))
    assert args["lr"] == pytest.approx(cur) and args["lr_end"] is None and args["lr_decay_iters"] is None and lrs == pytest.approx([cur])
    # 上げていく指定（下げ終わりの値が開始の値より大きい）はエラー: 明示の --lr-end でも、引き継いだ --lr-end でも
    with pytest.raises(ValueError):
        run.main(["--out", c, "--iters", "4", "--resume", "--lr-end", "1e-2", "--quiet"])
    with pytest.raises(ValueError):
        run.main(["--out", c, "--iters", "4", "--resume", "--lr", "1e-6", "--quiet"])
    # 組で指定しないとエラー（新しい学習でも、固定の学習率のチェックポイントからの再開でも）
    with pytest.raises(ValueError):
        run.main(SMALL + ["--out", str(tmp_path / "x"), "--iters", "1", "--lr-end", "1e-5"])
    with pytest.raises(ValueError):
        run.main(SMALL + ["--out", str(tmp_path / "y"), "--iters", "1", "--lr-decay-iters", "3"])


def test_lr_after_decay_is_exactly_lr_end(tmp_path):
    """下げ終わった後の値は --lr-end そのもの（3e-4 → 3e-5 はべき乗の丸めで 1 ulp 小さくなる組み合わせ）。
    その後に下げ方だけ変えて再開しても、「--lr-end が開始の値より大きい」という誤ったエラーにならない。"""
    a = str(tmp_path / "a")
    run.main(SMALL + ["--out", a, "--iters", "3", "--ckpt-every", "3", "--lr", "3e-4", "--lr-end", "3e-5", "--lr-decay-iters", "2",
                      "--eval-every", "0"])
    assert [r["lr"] for r in _log(a)][1:] == [3e-5, 3e-5]
    assert _lr(os.path.join(a, "ckpt_000003.pt"))[1] == [3e-5]
    run.main(["--out", a, "--iters", "5", "--ckpt-every", "5", "--resume", "--lr-decay-iters", "10", "--quiet"])
    assert [r["lr"] for r in _log(a)][3:] == [3e-5, 3e-5]
    args, _ = _lr(os.path.join(a, "ckpt_000005.pt"))
    assert args["lr"] == 3e-5 and args["lr_end"] == 3e-5 and args["lr_decay_iters"] == 10 and args["lr_decay_from"] == 3
