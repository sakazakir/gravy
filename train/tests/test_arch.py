"""足せる部品（残差 + LayerNorm のブロック、カードのトークンの attention）と、学習済みの重みを関数を変えずに大きい型へ
作り替える道具（train/surgery.py）: 既定の型は今までと同じ、足した直後は同じ出力、最適化の状態を引き継ぐ、続きの学習が回る。"""
import json
import os

import numpy as np
import pytest
import torch

from train import run, surgery
from train.envs import action_table, card_segments, dims, make_env
from train.evaluate import load_agent
from train.model import Agent, CardAttention, PolicyValue, ResBlock, mlp, net_from_config

SMALL = ["--envs", "256", "--steps", "16", "--width", "32", "--depth", "2", "--minibatch", "1024", "--epochs", "2",
         "--threads", "2", "--league-frac", "0.5", "--snapshot-every", "1", "--eval-every", "0", "--quiet"]

# 小さい作り物の入力: 観測 40 次元・critic の追加 12 次元・カード 5 種・行動 30 個
N_CARDS, OBS, COBS, ACTS = 5, 40, 12, 30
SEGS = [[3, 0], [10, 1], [20, 0]]  # 枚数の区間（長さ 5）、one-hot（長さ 6）、枚数の区間
V_SEGS = SEGS + [[OBS + 2, 0]]  # 価値は critic の追加の中の区間も見る


def toy_table():
    """行動の表 (種類, ゾーン, カード, その他): 種類 1 と 種類 2（ゾーン 0・1）がカード 0..6 に結び付き、残りはカードなし。"""
    t = []
    for kind, zone in ((1, -1), (2, 0), (2, 1)):
        for c in range(7):  # カード 0（なし）と 6（表に無い）も混ぜる
            t.append([kind, zone, c, -1])
    while len(t) < ACTS:
        t.append([0, -1, -1, -1])
    return t


def attn_cfg(value=True, card_logits=True, d=8):
    return dict(n_cards=N_CARDS, segs=SEGS, v_segs=V_SEGS if value else None, d=d, heads=2, layers=1, expand=2,
                card_logits=card_logits, action_table=toy_table() if card_logits else None)


def rand_inputs(n=64, seed=0):
    g = torch.Generator().manual_seed(seed)
    obs = torch.randint(0, 4, (n, OBS), generator=g, dtype=torch.uint8)
    cobs = torch.randint(0, 4, (n, COBS), generator=g, dtype=torch.uint8)
    mask = (torch.rand(n, ACTS, generator=g) < 0.5).to(torch.uint8)
    mask[:, -1] = 1
    return obs, cobs, mask


def randomize(net, seed=1):
    """作りたての 0（バイアス、出力側の重み）をやめて、全部のパラメーターを無作為にする（0 だと違いが隠れる）。"""
    g = torch.Generator().manual_seed(seed)
    with torch.no_grad():
        for p in net.parameters():
            p.copy_(torch.randn(p.shape, generator=g) * 0.3)
    return net


def test_default_net_is_unchanged():
    """部品を足さなければ、重みの名前・初期値・config は今までと同じ（古いチェックポイントがそのまま読め、部品を知らないコードも読める）。"""
    torch.manual_seed(3)
    net = PolicyValue(20, 5, 50, width=32, depth=2)
    assert sorted(net.state_dict()) == sorted(
        ["scale"] + [f"{h}.{i}.{w}" for h in ("pi", "v") for i in (0, 2, 4) for w in ("weight", "bias")])
    assert set(net.config) == {"obs_dim", "cobs_dim", "n_actions", "width", "depth", "v_width", "v_depth", "obs_scale", "scale",
                               "obs_version", "head", "action_table", "card_dim"}
    torch.manual_seed(3)
    pi = mlp(20, 32, 2, 50, out_gain=0.01)
    v = mlp(25, 32, 2, 1)
    for a, b in zip(list(net.pi.parameters()) + list(net.v.parameters()), list(pi.parameters()) + list(v.parameters())):
        assert torch.equal(a, b)
    # 部品を足した型は config に設定が残り、そこから同じ型を作り直せる
    net2 = PolicyValue(OBS, COBS, ACTS, width=16, depth=2, res_blocks=1, v_res_blocks=2, attn=attn_cfg())
    assert net2.config["res_blocks"] == 1 and net2.config["v_res_blocks"] == 2 and net2.config["attn"]["d"] == 8
    net3 = net_from_config(net2.config)
    assert sorted(net3.state_dict()) == sorted(net2.state_dict())
    assert len(net2.pi_res) == 1 and len(net2.v_res) == 2 and net2.v_attn is not None


def test_res_block_starts_as_identity_and_then_changes():
    torch.manual_seed(0)
    b = ResBlock(16, expand=2)
    x = torch.randn(7, 16)
    assert torch.equal(b(x), x) and float(b.alpha.detach()) == 0.0 and b.fc2.weight.abs().sum() > 0
    with torch.no_grad():
        b.alpha.fill_(0.7)
    want = x + 0.7 * b.fc2(torch.relu(b.fc1(torch.nn.functional.layer_norm(x, (16,), b.norm.weight, b.norm.bias))))
    torch.testing.assert_close(b(x), want)
    assert not torch.allclose(b(x), x)


def noisy_adam_ck(width=64, steps=300, lr=1e-3):
    """雑音の多い勾配（毎回ちがう局面と目標）で Adam を長く回したチェックポイント。本物の学習と同じく、古いパラメーターは
    ステップ数が大きく |m|/√v が小さい。"""
    torch.manual_seed(0)
    net = PolicyValue(OBS, COBS, ACTS, width=width, depth=2)
    opt = torch.optim.Adam(net.parameters(), lr=lr, eps=1e-5)
    for i in range(steps):
        loss = ppo_like_loss(net, seed=1000 + i)
        opt.zero_grad()
        loss.backward()
        opt.step()
    return dict(iter=steps, model=net.state_dict(), opt=opt.state_dict(), net_config=net.config, args=dict(width=width, env="toy"),
                league=None)


def ppo_like_loss(net, seed):
    obs, cobs, mask = rand_inputs(n=256, seed=seed)
    g = torch.Generator().manual_seed(seed + 1)
    lg = net.logits(obs, mask)
    act = torch.multinomial(torch.softmax(lg.detach(), -1), 1, generator=g).squeeze(-1)
    adv = torch.randn(obs.shape[0], generator=g)
    ret = torch.rand(obs.shape[0], generator=g) * 2 - 1
    logp = torch.log_softmax(lg, -1).gather(-1, act[:, None]).squeeze(-1)
    return -(logp * adv).mean() + 0.5 * (net.value(obs, cobs) - ret).pow(2).mean()


def first_update_kl(ck, lr=1e-4):
    """チェックポイントから 1 回だけ更新したときの、方策の KL(前 || 後) の平均と、価値の変化の平均。"""
    net = net_from_config(ck["net_config"])
    net.load_state_dict(ck["model"])
    opt = torch.optim.Adam(net.parameters(), lr=lr, eps=1e-5)
    opt.load_state_dict(ck["opt"])
    for gr in opt.param_groups:
        gr["lr"] = lr
    obs, cobs, mask = rand_inputs(n=512, seed=4242)
    with torch.no_grad():
        l0, v0 = net.logits(obs, mask), net.value(obs, cobs)
    loss = ppo_like_loss(net, seed=99)
    opt.zero_grad()
    loss.backward()
    opt.step()
    with torch.no_grad():
        l1, v1 = net.logits(obs, mask), net.value(obs, cobs)
    p0 = torch.softmax(l0, -1)
    kl = (p0 * (torch.log_softmax(l0, -1) - torch.log_softmax(l1, -1))).sum(-1).mean()
    return float(kl), float((v1 - v0).abs().mean())


@pytest.mark.parametrize("change", [dict(res_blocks=2), dict(res_blocks=1, width=96), dict(attn=None)])
def test_first_update_after_grow_is_not_larger_than_control(change):
    """作り替えた直後の最初の更新で、方策・価値が対照より大きく動かない（足した部分だけが状態の空の Adam で一気に動くと崩れる。
    PR #18 のレビューで本物のチェックポイントで計測: 出力の重みを 0 で始める形では最初の反復の KL が対照の約 120 倍）。"""
    ck = noisy_adam_ck()
    if "attn" in change:
        change = dict(attn=attn_cfg(d=16))
    grown = surgery.grow(ck, seed=3, **change)
    kl_c, dv_c = first_update_kl(ck)
    kl_g, dv_g = first_update_kl(grown)
    assert kl_c > 0 and kl_g < 3 * kl_c and dv_g < 3 * dv_c, (kl_c, kl_g, dv_c, dv_g)


def test_card_attention_reads_card_columns_and_writes_card_actions():
    torch.manual_seed(0)
    tab = toy_table()
    m = CardAttention(SEGS, N_CARDS, width=16, d=8, heads=2, layers=1, expand=2, action_table=tab)
    # カード c の特徴は、枚数の区間では 開始 + c − 1、one-hot では 開始 + c
    idx = m.idx.view(N_CARDS, len(SEGS))
    for c in range(1, N_CARDS + 1):
        assert idx[c - 1].tolist() == [3 + c - 1, 10 + c, 20 + c - 1]
    x = torch.rand(6, OBS)
    h = torch.randn(6, 16)
    dh, dl = m(x, h)
    # 出力に掛けるスカラーが 0 で始まる（重みそのものは 0 でない）
    assert dh.shape == (6, 16) and dl.shape == (6, ACTS) and not dh.any() and not dl.any()
    assert float(m.g_h.detach()) == 0.0 and float(m.g_l.detach()) == 0.0 and m.q.abs().sum() > 0 and m.out.weight.abs().sum() > 0
    with torch.no_grad():
        m.g_h.fill_(1.0)
        m.g_l.fill_(1.0)
    dh, dl = m(x, h)
    assert dh.abs().sum() > 0
    card_bound = [i for i, r in enumerate(tab) if 1 <= r[2] <= N_CARDS]
    others = [i for i in range(ACTS) if i not in card_bound]
    assert (dl[:, card_bound].abs() > 0).all() and not dl[:, others].any()
    # 種類が同じ・カードが同じ行動は無い（3 種類 × 5 枚）ので、15 個の値は全部違う
    assert len(card_bound) == 15 and m.n_types == 3
    # カード 2 の区間の値だけを変えると、カード同士の attention を通して他のカードの行動の logit も変わる
    x2 = x.clone()
    x2[:, 3 + 1] += 1.0
    _, dl2 = m(x2, h)
    other_card = [i for i in card_bound if tab[i][2] == 4]
    assert (dl2[:, other_card] - dl[:, other_card]).abs().max() > 1e-6
    # 区間が無い・頭の数で割り切れない設定は止める
    with pytest.raises(ValueError):
        CardAttention([], N_CARDS, width=16)
    with pytest.raises(ValueError):
        CardAttention(SEGS, N_CARDS, width=16, d=10, heads=4)


GROW_CASES = {
    "width": dict(width=40),
    "res": dict(res_blocks=2, res_expand=2),
    "res_pi_only": dict(res_blocks=1, v_res_blocks=0),
    "attn": dict(attn=attn_cfg()),
    "attn_policy_only": dict(attn=attn_cfg(value=False)),
    "attn_no_card_logits": dict(attn=attn_cfg(card_logits=False)),
    "all": dict(width=40, res_blocks=1, attn=attn_cfg()),
}


def make_ck(head="linear", width=16, steps=3):
    """無作為の重みの小さいネットと、何歩か進めた Adam の状態を持つチェックポイント（dict）。"""
    torch.manual_seed(0)
    kw = dict(action_table=toy_table()) if head == "shared" else {}
    net = randomize(PolicyValue(OBS, COBS, ACTS, width=width, depth=2, head=head, card_dim=4, **kw))
    opt = torch.optim.Adam(net.parameters(), lr=1e-3, eps=1e-5)
    obs, cobs, mask = rand_inputs()
    for _ in range(steps):
        loss = net.logits(obs, mask).clamp_min(-50).pow(2).mean() + net.value(obs, cobs).pow(2).mean()
        opt.zero_grad()
        loss.backward()
        opt.step()
    return dict(iter=7, model=net.state_dict(), opt=opt.state_dict(), net_config=net.config, args=dict(width=width, env="toy"),
                league=None), net


@pytest.mark.parametrize("head", ["linear", "shared"])
@pytest.mark.parametrize("case", sorted(GROW_CASES))
def test_grow_keeps_the_function(case, head):
    ck, old = make_ck(head)
    out = surgery.grow(ck, seed=5, **GROW_CASES[case])
    new = net_from_config(out["net_config"])
    new.load_state_dict(out["model"])
    assert sum(p.numel() for p in new.parameters()) > sum(p.numel() for p in old.parameters())
    obs, cobs, mask = rand_inputs(seed=9)
    old.eval()
    new.eval()
    with torch.no_grad():
        torch.testing.assert_close(new.logits(obs, mask), old.logits(obs, mask), atol=1e-5, rtol=1e-5)
        torch.testing.assert_close(new.value(obs, cobs), old.value(obs, cobs), atol=1e-6, rtol=1e-5)
    s = out["surgery"][-1]
    assert s["iter"] == 7 and s["params_after"] > s["params_before"] and s["logit_diff"] < surgery.TOL
    assert out["iter"] == 7 and ck["net_config"] != out["net_config"]  # 元の dict は変えない
    if "width" in GROW_CASES[case]:
        assert out["args"]["width"] == 40 and ck["args"]["width"] == 16
        # 広げた層の新しいユニットは無作為の重みで入力を読む（0 のままだと学習が始まらない）
        assert out["model"]["pi.0.weight"][16:].abs().sum() > 0 and not out["model"]["pi.2.weight"][:16, 16:].any()


def test_grow_rejects_shrinking_and_no_change():
    ck, _ = make_ck()
    with pytest.raises(ValueError):
        surgery.grow(ck)
    with pytest.raises(ValueError):
        surgery.grow(ck, width=8)
    grown = surgery.grow(ck, res_blocks=1)
    with pytest.raises(ValueError):
        surgery.grow(grown, res_blocks=2)


def test_grow_carries_the_optimizer_state():
    ck, old = make_ck()
    out = surgery.grow(ck, width=40, res_blocks=1, attn=attn_cfg())
    new = net_from_config(out["net_config"])
    new.load_state_dict(out["model"])
    opt = torch.optim.Adam(new.parameters(), lr=1e-3, eps=1e-5)
    opt.load_state_dict(out["opt"])
    names_old = [n for n, _ in old.named_parameters()]
    names_new = [n for n, _ in new.named_parameters()]
    assert names_new[: len(names_old)] == names_old  # 元のパラメーターが先頭に同じ並びで残る
    for j, (name, p) in enumerate(new.named_parameters()):
        st = opt.state.get(p)
        if name in names_old:
            o = ck["opt"]["state"][names_old.index(name)]
            assert float(st["step"]) == float(o["step"]) == 3
            ea = st["exp_avg"]
            assert ea.shape == p.shape
            sl = tuple(slice(0, n) for n in o["exp_avg"].shape)
            assert torch.equal(ea[sl], o["exp_avg"]) and torch.equal(st["exp_avg_sq"][sl], o["exp_avg_sq"])
            # 広げた分（左上の外）: 勾配の平均は 0、勾配の 2 乗の平均は元の成分の平均（0 だと最初の更新が大きすぎる）
            outside = torch.ones_like(ea, dtype=torch.bool)
            outside[sl] = False
            assert not ea[outside].any()
            if outside.any():
                want = float(o["exp_avg_sq"].mean())
                torch.testing.assert_close(st["exp_avg_sq"][outside], torch.full_like(st["exp_avg_sq"][outside], want))
        else:
            assert not st  # 新しいパラメーターは空から（最初の更新で作られる）
    assert opt.param_groups[0]["lr"] == 1e-3 and opt.param_groups[0]["eps"] == 1e-5
    # 続きの更新が回り、足した部分にも勾配が届く
    obs, cobs, mask = rand_inputs(seed=4)
    before = {n: p.detach().clone() for n, p in new.named_parameters()}
    for _ in range(2):  # 1 歩目は 0 で始まる係数（alpha・g_h・g_l）だけが動き、2 歩目から枝の中にも勾配が届く
        loss = new.logits(obs, mask).clamp_min(-50).pow(2).mean() + new.value(obs, cobs).pow(2).mean()
        opt.zero_grad()
        loss.backward()
        opt.step()
    moved = {n for n, p in new.named_parameters() if not torch.equal(p, before[n])}
    for n in ("pi.0.weight", "pi_res.0.alpha", "pi_res.0.fc1.weight", "pi_res.0.fc2.weight", "v_res.0.fc2.weight", "pi_attn.g_h",
              "pi_attn.g_l", "pi_attn.out.weight", "pi_attn.q", "pi_attn.feat.weight", "pi_attn.blocks.0.qkv.weight", "v_attn.out.weight",
              "v_attn.rkv.weight"):
        assert n in moved, n
    assert all(torch.isfinite(p).all() for p in new.parameters())


def test_grow_without_optimizer_state_and_with_league():
    ck, old = make_ck()
    ck["opt"] = None
    snap = {k: v.clone() + 0.01 for k, v in ck["model"].items()}
    ck["league"] = {"pool": [{"iter": 5, "state": snap}], "rng": {"x": 1}, "current_iter": 5}
    out = surgery.grow(ck, width=24, res_blocks=1)
    assert out["opt"] is None and out["league"]["rng"] == {"x": 1}
    new = net_from_config(out["net_config"])
    new.load_state_dict(out["league"]["pool"][0]["state"])  # 過去の重みも新しい型で読める
    old.load_state_dict(snap)
    obs, cobs, mask = rand_inputs(seed=2)
    with torch.no_grad():
        torch.testing.assert_close(new.logits(obs, mask), old.logits(obs, mask), atol=1e-5, rtol=1e-5)
        torch.testing.assert_close(new.value(obs, cobs), old.value(obs, cobs), atol=1e-6, rtol=1e-5)
    # 過去の重みの新しいユニットは 0（元の過去の方策と同じ関数で、余計な乱数を持たない）
    assert not out["league"]["pool"][0]["state"]["pi.0.weight"][16:].any()
    assert ck["league"]["pool"][0]["state"]["pi.0.weight"].shape[0] == 16  # 元は変えない


def test_train_resumes_after_surgery(tmp_path):
    """おもちゃの学習 → 作り替え（幅 + 残差ブロック）→ 続きの学習。反復の番号が続き、league の過去の重みも読め、型が残る。"""
    a, b = str(tmp_path / "a"), str(tmp_path / "b")
    run.main(SMALL + ["--out", a, "--iters", "2", "--ckpt-every", "2"])
    src, dst = os.path.join(a, "ckpt_000002.pt"), str(tmp_path / "grown.pt")
    surgery.main([src, dst, "--width", "48", "--res-blocks", "1"])
    old, new = load_agent(src), load_agent(dst)
    env = make_env("toy", 64, 1, 3)
    obs, mask = torch.from_numpy(env.obs), torch.from_numpy(env.mask)
    with torch.no_grad():
        torch.testing.assert_close(new.logits(obs, mask), old.logits(obs, mask), atol=1e-5, rtol=1e-5)
    rec = run.main(["--out", b, "--resume", dst, "--iters", "4", "--ckpt-every", "2", "--quiet"])
    assert rec["iter"] == 4 and all(np.isfinite(rec[k]) for k in ("loss_pg", "loss_v", "entropy"))
    assert [json.loads(x)["iter"] for x in open(os.path.join(b, "log.jsonl"))] == [3, 4]
    ck = torch.load(os.path.join(b, "ckpt_000004.pt"), map_location="cpu", weights_only=False)
    assert ck["net_config"]["width"] == 48 and ck["net_config"]["res_blocks"] == 1 and ck["args"]["width"] == 48
    assert ck["surgery"][-1]["iter"] == 2
    assert float(ck["model"]["pi_res.0.alpha"]) != 0.0  # 足したブロックが学習で効き始めた
    assert ck["league"]["pool"][0]["state"]["pi.0.weight"].shape[0] == 48
    # 最初から部品つきで学習を始めることもできる（保存 → 再開で同じ結果）
    c, d = str(tmp_path / "c"), str(tmp_path / "d")
    extra = ["--res-blocks", "1", "--v-res-blocks", "2"]
    run.main(SMALL + extra + ["--out", c, "--iters", "4", "--ckpt-every", "2"])
    run.main(SMALL + extra + ["--out", d, "--iters", "2", "--ckpt-every", "2"])
    run.main(["--out", d, "--iters", "4", "--resume", "--quiet"])
    mc = torch.load(os.path.join(c, "ckpt_000004.pt"), map_location="cpu", weights_only=False)
    md = torch.load(os.path.join(d, "ckpt_000004.pt"), map_location="cpu", weights_only=False)
    assert len([k for k in mc["model"] if k.startswith("v_res.")]) == 2 * 7  # alpha・norm 2・fc1 2・fc2 2
    for k in mc["model"]:
        assert torch.equal(mc["model"][k], md["model"][k]), k


def test_gravy_card_segments_and_attention_pipeline(tmp_path):
    """gravy: カードの区間を観測の区間の表から引く。attention つきで学習が回り、学習済みのものに後から足しても同じ出力。"""
    import gravy_py as g

    cs = card_segments("gravy")
    o, c, a = dims("gravy")
    nc = cs["n_cards"]
    assert nc == len(g.gravy_card_table()) - 1
    names, off = {}, 0
    for lay in (g.gravy_obs_layout(), g.gravy_critic_layout()):
        for name, n, _mx in lay:
            names[off] = (name, n)
            off += n
    for start, kind in cs["v_segs"]:
        assert names[start][1] == nc + kind, names[start]  # 枚数の区間は長さ NC、one-hot は NC + 1
    got = {names[s][0] for s, _ in cs["segs"]}
    for want in ("me.cards.hand", "me.cards.grave_up", "op.cards.grave_up", "me.cards.deck", "chain.blocks", "prompt_card",
                 "chain.attack_card", "me.known_deck_top0"):
        assert want in got, want
    assert all(s < o for s, _ in cs["segs"]) and len(cs["v_segs"]) > len(cs["segs"])
    assert {names[s][0] for s, _ in cs["v_segs"][len(cs["segs"]):]} >= {"c.op.hand", "c.op.deck"}
    with pytest.raises(ValueError):
        card_segments("toy")
    small = ["--env", "gravy", "--envs", "64", "--steps", "8", "--width", "32", "--depth", "1", "--minibatch", "256",
             "--epochs", "1", "--threads", "2", "--league-frac", "0.5", "--snapshot-every", "1", "--eval-every", "0",
             "--max-decisions", "60", "--quiet"]
    out = str(tmp_path / "g")
    rec = run.main(small + ["--out", out, "--iters", "2", "--ckpt-every", "2", "--attn-dim", "16", "--res-blocks", "1"])
    assert all(np.isfinite(rec[k]) for k in ("loss_pg", "loss_v", "entropy"))
    ck = torch.load(os.path.join(out, "ckpt_000002.pt"), map_location="cpu", weights_only=False)
    assert ck["net_config"]["attn"]["n_cards"] == nc and ck["model"]["pi_attn.q"].shape[1] == 16
    # 学習済みの普通の MLP に後から足す（amp でも同じ出力）
    out2 = str(tmp_path / "p")
    run.main(small + ["--out", out2, "--iters", "2", "--ckpt-every", "2"])
    src, dst = os.path.join(out2, "ckpt_000002.pt"), str(tmp_path / "grown.pt")
    surgery.main([src, dst, "--attn-dim", "16", "--res-blocks", "1", "--attn-no-value"])
    env = make_env("gravy", 32, 1, 0)
    obs, cobs, mask = torch.from_numpy(env.obs), torch.from_numpy(env.cobs), torch.from_numpy(env.mask)
    for amp in (False, True):
        old, new = Agent(load_agent(src).net, "cpu", amp=amp), Agent(load_agent(dst).net, "cpu", amp=amp)
        with torch.no_grad():
            torch.testing.assert_close(new.logits(obs, mask), old.logits(obs, mask), atol=1e-4, rtol=1e-4)
            torch.testing.assert_close(new.value(obs, cobs), old.value(obs, cobs), atol=1e-5, rtol=1e-4)
    assert new.net.v_attn is None and new.net.pi_attn.n_types > 0
    rec = run.main(["--out", str(tmp_path / "q"), "--resume", dst, "--iters", "3", "--ckpt-every", "3", "--amp", "--quiet"])
    assert rec["iter"] == 3 and np.isfinite(rec["loss_pg"])


def make_dead(net, seed=0):
    """方策・価値の 1 層目と 2 層目の一部のユニットを、バイアスを大きな負にして働かなくする。殺したユニットの添字を返す。"""
    g = torch.Generator().manual_seed(seed)
    dead = {}
    with torch.no_grad():
        for key, seq in (("pi", net.pi), ("v", net.v)):
            lins = [m for m in seq if isinstance(m, torch.nn.Linear)][:-1]
            for li, lin in enumerate(lins):
                idx = torch.randperm(lin.out_features, generator=g)[:3]
                lin.bias[idx] = -1e4
                dead[(key, li)] = sorted(idx.tolist())
    return dead


@pytest.mark.parametrize("head", ["linear", "shared"])
def test_redo_resets_only_dead_units_and_keeps_the_function(head):
    ck, net = make_ck(head)
    dead = make_dead(net)
    obs, cobs, mask = rand_inputs(n=256, seed=3)
    ck["model"] = {k: v.clone() for k, v in net.state_dict().items()}
    alive = surgery.alive_units(net, obs, cobs)
    for (key, li), idx in dead.items():
        got = sorted((~alive[key][li]).nonzero().squeeze(-1).tolist())
        assert set(idx) <= set(got), (key, li)
    out = surgery.redo(ck, obs, cobs, seed=4)
    new = net_from_config(out["net_config"])
    new.load_state_dict(out["model"])
    net.eval()
    new.eval()
    # 集めた局面では出力は変わらない（作り直したユニットは出ていく重みが 0）。集めた局面で偶然働かなかっただけのユニットは、
    # 他の入力では働いていたかもしれないので、別の入力での一致は求めない（本物の局面で確かめるのは開始の対戦）
    with torch.no_grad():
        torch.testing.assert_close(new.logits(obs, mask), net.logits(obs, mask), atol=1e-6, rtol=1e-6)
        torch.testing.assert_close(new.value(obs, cobs), net.value(obs, cobs), atol=1e-6, rtol=1e-6)
    r = out["surgery"][-1]
    assert r["states"] == 256 and r["iter"] == 7 and out["net_config"] == ck["net_config"]
    old_sd, new_sd = ck["model"], out["model"]
    for key in ("pi", "v"):
        seq = getattr(new, key)
        lins = [n for n, m in seq.named_modules() if isinstance(m, torch.nn.Linear)]
        for li, (lin_in, lin_out) in enumerate(surgery._hidden_layers(seq)):
            d = ~alive[key][li]
            wi = f"{key}.{list(seq).index(lin_in)}.weight"
            assert r["redo"][key][li] == [int(d.sum()), d.numel()]
            # 入ってくる重み: 死んだ行だけ作り直し（バイアスは 0）、生きている行はそのまま（前の層の死んだユニットの列は 0 になる）
            prev = alive[key][li - 1] if li > 0 else torch.ones(new_sd[wi].shape[1], dtype=torch.bool)
            assert not torch.equal(new_sd[wi][d], old_sd[wi][d])
            assert torch.equal(new_sd[wi][~d][:, prev], old_sd[wi][~d][:, prev]) and not new_sd[wi][~d][:, ~prev].any()
            bi = wi.replace("weight", "bias")
            assert not new_sd[bi][d].any() and torch.equal(new_sd[bi][~d], old_sd[bi][~d])
            # 出ていく重み: 死んだ列だけ 0（次の層の作り直した行は、その行全体を作り直すので除く。その行のユニットも出ていく重みが 0）
            outs = [lin_out] if isinstance(lin_out, torch.nn.Linear) else [m for m in lin_out.modules() if isinstance(m, torch.nn.Linear)]
            n_hidden = len(alive[key])
            keep = ~alive[key][li + 1] if li + 1 < n_hidden else None
            keep = torch.ones(outs[0].weight.shape[0], dtype=torch.bool) if keep is None else ~keep
            for m in outs:
                name = [n for n, mm in new.named_modules() if mm is m][0] + ".weight"
                rows = keep if m is outs[0] and keep.numel() == m.weight.shape[0] else torch.ones(m.weight.shape[0], dtype=torch.bool)
                assert not new_sd[name][rows][:, d].any(), name
                assert torch.equal(new_sd[name][rows][:, ~d], old_sd[name][rows][:, ~d]), name
    # 作り直したユニットは集めた局面でまた働く（そうでないと学習に戻れない）
    alive2 = surgery.alive_units(new, obs, cobs)
    for key in ("pi", "v"):
        for li in range(2):
            assert alive2[key][li].float().mean() > alive[key][li].float().mean()
    # 最適化の状態: 作り直した成分は 勾配の平均 0・2 乗の平均は同じテンソルの残りの平均。他の成分とステップ数はそのまま
    names = [n for n, _ in new.named_parameters()]
    w0 = names.index("pi.0.weight")
    d0 = ~alive["pi"][0]
    so, sn = ck["opt"]["state"][w0], out["opt"]["state"][w0]
    assert float(sn["step"]) == float(so["step"])
    assert not sn["exp_avg"][d0].any() and torch.equal(sn["exp_avg"][~d0], so["exp_avg"][~d0])
    want = float(so["exp_avg_sq"][~d0].mean())
    torch.testing.assert_close(sn["exp_avg_sq"][d0], torch.full_like(sn["exp_avg_sq"][d0], want))
    assert torch.equal(sn["exp_avg_sq"][~d0], so["exp_avg_sq"][~d0])
    assert not torch.equal(ck["opt"]["state"][w0]["exp_avg"][d0], sn["exp_avg"][d0])  # 元の dict は変えない
    # 続きの更新で、作り直したユニットの出ていく重みが動き出す
    opt = torch.optim.Adam(new.parameters(), lr=1e-3, eps=1e-5)
    opt.load_state_dict(out["opt"])
    loss = new.logits(obs, mask).clamp_min(-50).pow(2).mean() + new.value(obs, cobs).pow(2).mean()
    opt.zero_grad()
    loss.backward()
    opt.step()
    assert new.pi[2].weight[:, d0].abs().sum() > 0


def test_redo_rejects_grown_nets_and_cli_on_toy(tmp_path):
    ck, net = make_ck()
    grown = surgery.grow(ck, res_blocks=1)
    obs, cobs, _ = rand_inputs()
    with pytest.raises(ValueError):
        surgery.redo(grown, obs, cobs)
    # おもちゃの学習のチェックポイントで、局面を集めて作り直す → 続きの学習が回る
    a = str(tmp_path / "a")
    run.main(SMALL + ["--out", a, "--iters", "2", "--ckpt-every", "2"])
    src, dst = os.path.join(a, "ckpt_000002.pt"), str(tmp_path / "redo.pt")
    out = surgery.main([src, dst, "--redo", "--redo-snapshots", "2", "--redo-every", "4", "--threads", "1"])
    r = out["surgery"][-1]
    assert r["states"] == 2 * 256 and len(r["redo"]["pi"]) == 2
    old, new = load_agent(src), load_agent(dst)
    env = make_env("toy", 64, 1, 3)
    o, m = torch.from_numpy(env.obs), torch.from_numpy(env.mask)
    with torch.no_grad():
        torch.testing.assert_close(new.logits(o, m), old.logits(o, m), atol=1e-6, rtol=1e-6)
    rec = run.main(["--out", str(tmp_path / "b"), "--resume", dst, "--iters", "3", "--ckpt-every", "3", "--quiet"])
    assert rec["iter"] == 3 and np.isfinite(rec["loss_pg"])
    # 作り直しと残差ブロックを一緒に: 作り直しが先
    out2 = surgery.main([src, str(tmp_path / "both.pt"), "--redo", "--redo-snapshots", "2", "--redo-every", "4", "--threads", "1",
                         "--res-blocks", "1"])
    assert [("redo" in x) for x in out2["surgery"]] == [True, False] and out2["net_config"]["res_blocks"] == 1
    h = r["heldout"]
    assert h["n"] == 2 * 256 and h["kl_mean"] <= surgery.REDO_MAX_KL and h["dv_max"] <= surgery.REDO_MAX_DV


def test_redo_stops_when_heldout_states_change():
    """判定に使わなかった局面で出力が大きく変わるなら止める（判定の局面に偏りがあるとき）。"""
    ck, net = make_ck()
    obs, cobs, mask = rand_inputs(n=256, seed=3)
    # 判定の局面: 観測がほぼ 0 → 多くのユニットが働かない。確かめの局面: ふつうの観測
    quiet = torch.zeros_like(obs)
    with pytest.raises(RuntimeError, match="判定に使わなかった"):
        surgery.redo(ck, quiet, torch.zeros_like(cobs), val=(obs, cobs, mask))
    out = surgery.redo(ck, obs, cobs, val=(obs, cobs, mask))  # 同じ局面なら変わらない
    assert out["surgery"][-1]["heldout"]["kl_max"] < 1e-9


def test_resume_rejects_architecture_args_that_differ(tmp_path):
    """普通のチェックポイントに --res-blocks を付けて再開しても型は変わらないので、黙って対照のまま走らずに止める。"""
    a = str(tmp_path / "a")
    run.main(SMALL + ["--out", a, "--iters", "2", "--ckpt-every", "2"])
    src = os.path.join(a, "ckpt_000002.pt")
    with pytest.raises(ValueError, match="型"):
        run.main(["--out", str(tmp_path / "b"), "--resume", src, "--iters", "3", "--res-blocks", "2", "--quiet"])
    grown = str(tmp_path / "g.pt")
    surgery.main([src, grown, "--res-blocks", "2"])
    rec = run.main(["--out", str(tmp_path / "c"), "--resume", grown, "--iters", "3", "--quiet"])  # 作り替えたものは通る
    assert rec["iter"] == 3
    rec = run.main(["--out", str(tmp_path / "d"), "--resume", grown, "--iters", "3", "--res-blocks", "2", "--quiet"])  # 同じ型の引数も通る
    assert rec["iter"] == 3
    with pytest.raises(SystemExit):  # 略記は受け付けない（明示した型の引数を見落とさないため）
        run.main(["--out", str(tmp_path / "e"), "--resume", src, "--iters", "3", "--res-block", "2", "--quiet"])
