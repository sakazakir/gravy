"""方策のマスク・サンプリングのテスト。"""
import pytest
import torch

from train.model import Agent, PolicyValue, masked_entropy, sample_masked


@pytest.mark.parametrize("amp", [False, True])
def test_masked_actions_never_chosen(amp):
    torch.manual_seed(0)
    net = PolicyValue(20, 5, 50, width=32, depth=2)
    # 出力を大きくして、塞いだ行動の logits が一番大きくなるようにする
    with torch.no_grad():
        net.pi[-1].weight.mul_(1000)
    ag = Agent(net, "cpu", amp=amp)
    B = 4096
    obs = torch.randint(0, 30, (B, 20), dtype=torch.uint8)
    mask = (torch.rand(B, 50) < 0.1).to(torch.uint8)
    mask[torch.arange(B), torch.randint(0, 50, (B,))] = 1  # 各行に 1 つは合法
    for greedy in (False, True):
        for _ in range(5):
            a, logp = ag.act(obs, mask, greedy=greedy)
            assert bool((mask[torch.arange(B), a] == 1).all())
            assert torch.isfinite(logp).all()
    lg = ag.logits(obs, mask)
    ent = masked_entropy(lg)
    assert torch.isfinite(ent).all() and (ent >= -1e-4).all()


def test_single_legal_action_has_logp_zero():
    net = PolicyValue(8, 2, 10, width=16, depth=1)
    ag = Agent(net)
    obs = torch.zeros(64, 8, dtype=torch.uint8)
    mask = torch.zeros(64, 10, dtype=torch.uint8)
    mask[:, 3] = 1
    a, logp = ag.act(obs, mask)
    assert bool((a == 3).all())
    torch.testing.assert_close(logp, torch.zeros(64), atol=1e-6, rtol=0)


def test_sampling_matches_softmax():
    torch.manual_seed(1)
    logits = torch.tensor([[0.0, 1.0, 2.0, -1e9]]).repeat(200_000, 1)
    a, _ = sample_masked(logits)
    freq = torch.bincount(a, minlength=4).float() / a.numel()
    p = torch.softmax(logits[0], -1)
    torch.testing.assert_close(freq, p, atol=5e-3, rtol=0)


def test_policy_does_not_see_cobs_value_does():
    torch.manual_seed(0)
    net = PolicyValue(6, 4, 5, width=16, depth=2)
    obs = torch.randint(0, 10, (8, 6), dtype=torch.uint8)
    m = torch.ones(8, 5, dtype=torch.uint8)
    c1 = torch.zeros(8, 4, dtype=torch.uint8)
    c2 = torch.full((8, 4), 7, dtype=torch.uint8)
    assert not torch.allclose(net.value(obs, c1), net.value(obs, c2))
    assert set(n.split(".")[0] for n, _ in net.pi.named_parameters()) <= set(str(i) for i in range(10))
    assert net.pi[0].in_features == 6  # 方策の入力は観測だけ
