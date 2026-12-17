"""学習ログの explained variance（train.ppo.value_diagnostics）。ログ専用の値が定義どおりに出ること。"""
import torch

from train.ppo import PPOConfig, RolloutBuffer, value_diagnostics
from train.tests.test_gae import rollout


def make_buf(seed=3, T=120, n=48):
    seat, done, result, last_seat = rollout(n=n, T=T, seed=seed)
    buf = RolloutBuffer(T, n, 1, 1, 2, "cpu")
    buf.seat[:] = seat.to(torch.uint8)
    buf.done[:] = done.to(torch.uint8)
    buf.result[:] = result.to(torch.int8)
    buf.last_seat[:] = last_seat.to(torch.uint8)
    buf.last_value[:] = torch.rand(n, generator=torch.Generator().manual_seed(seed)) * 10 - 5  # 打ち切り値は使わないこと
    return buf


def outcome_of(buf):
    """各判断の席から見た、窓の中での終局の結果（参照。素直なループ）と、それが分かる印。"""
    T, N = buf.T, buf.N
    out = torch.zeros(T, N)
    known = torch.zeros(T, N, dtype=torch.bool)
    for i in range(N):
        r, k = 0.0, False
        for t in range(T - 1, -1, -1):
            if buf.done[t, i]:
                r, k = float(buf.result[t, i]), True
            out[t, i] = r if buf.seat[t, i] == 0 else -r
            known[t, i] = k
    return out, known


def test_perfect_value_gives_one_and_zero_value_gives_zero():
    buf = make_buf()
    out, known = outcome_of(buf)
    cfg = PPOConfig()
    # V = 実際の結果（分からない所は適当）→ ev_outcome = 1
    buf.value[:] = torch.where(known, out, torch.rand(out.shape) * 2 - 1)
    d = value_diagnostics(buf, buf.value.clone(), cfg)
    assert abs(d["ev_outcome"] - 1.0) < 1e-6
    assert abs(d["ev_ret"] - 1.0) < 1e-6  # 目標 = V なら 1
    assert abs(d["outcome_frac"] - float(known.float().mean())) < 1e-6
    assert 0.5 < d["outcome_frac"] < 1.0  # 終わらない局の判断は外れている
    # V = 0 → 0
    buf.value.zero_()
    d = value_diagnostics(buf, out, cfg)
    assert abs(d["ev_outcome"]) < 1e-6 and abs(d["ev_ret"]) < 1e-6


def test_matches_definition_and_learn_mask():
    buf = make_buf(seed=5)
    out, known = outcome_of(buf)
    g = torch.Generator().manual_seed(0)
    buf.value[:] = (0.6 * out + 0.5 * torch.randn(out.shape, generator=g)).clamp(-1, 1)
    buf.learn[:] = torch.rand(out.shape, generator=g) < 0.7
    ret = buf.value + 0.3 * torch.randn(out.shape, generator=g)
    d = value_diagnostics(buf, ret, PPOConfig())
    m = known & buf.learn
    ev = 1 - (out[m] - buf.value[m]).var() / out[m].var()
    assert abs(d["ev_outcome"] - float(ev)) < 1e-5
    lm = buf.learn
    ev_r = 1 - (ret[lm] - buf.value[lm]).var() / ret[lm].var()
    assert abs(d["ev_ret"] - float(ev_r)) < 1e-5
    assert 0.0 < d["ev_outcome"] < 1.0


def test_draw_value_counts_draws():
    buf = make_buf(seed=7)
    # おもちゃのゲームには引き分けが無いので、終局の 1/3 を引き分け（結果 0）に書き換える
    ends = buf.done.bool().nonzero()
    for t, i in ends[::3].tolist():
        buf.result[t, i] = 0
    out, known = outcome_of(buf)
    draw = known & (out == 0)
    assert draw.any()
    target = torch.where(draw, torch.tensor(-1 / 3), out)
    buf.value[:] = torch.where(known, target, torch.zeros(()))
    d = value_diagnostics(buf, buf.value.clone(), PPOConfig(draw_value=-1 / 3))
    assert abs(d["ev_outcome"] - 1.0) < 1e-6


def test_no_samples_gives_none():
    buf = make_buf(T=8, n=4)
    buf.learn.zero_()
    d = value_diagnostics(buf, buf.value.clone(), PPOConfig())
    assert d["ev_ret"] is None and d["ev_outcome"] is None and d["outcome_frac"] == 0.0


def test_does_not_change_buffer_or_rng():
    buf = make_buf(seed=11)
    buf.value[:] = torch.rand(buf.value.shape) * 2 - 1
    buf.learn[:] = torch.rand(buf.value.shape) < 0.8
    ret = buf.value + 0.1
    names = ("seat", "done", "result", "learn", "value", "last_seat", "last_value")
    before = {k: getattr(buf, k).clone() for k in names}
    rng = torch.random.get_rng_state()
    for dv in (0.0, -1 / 3):
        value_diagnostics(buf, ret, PPOConfig(draw_value=dv))
    for k in names:
        assert torch.equal(getattr(buf, k), before[k]), k
    assert torch.equal(torch.random.get_rng_state(), rng)
