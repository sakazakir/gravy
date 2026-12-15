"""古い観測の版のチェックポイントを今のエンジンへ名前で写す道具（train/remap.py）: 並びの鍵、小さなネットで写す前後の出力が同じこと、
Adam・league・記録、load_agent の自動の写し、--fresh-env の要求。重いもの（古いエンジンをビルドして同じ局面で比べる）は slow。"""
import os

import numpy as np
import pytest
import torch

from train import remap, run
from train.envs import dims
from train.evaluate import load_agent
from train.model import net_from_config

V3 = remap.saved_layout(3)
CUR = remap.current_layout()


def v3_config(head="linear", width=16, depth=2, **kw) -> dict:
    return dict(obs_dim=V3["obs_dim"], cobs_dim=V3["cobs_dim"], n_actions=V3["n_actions"], width=width, depth=depth,
                v_width=None, v_depth=None, obs_scale=0.125, scale=remap.layout_scale(V3).tolist(), obs_version=3, head=head,
                action_table=V3["action_table"] if head == "shared" else None, card_dim=8, **kw)


def randomize(net, seed=1):
    """作りたての 0（バイアス、出力側の重み）をやめて全部を無作為にする（0 だと写し間違いが隠れる）。scale はそのまま。"""
    g = torch.Generator().manual_seed(seed)
    with torch.no_grad():
        for p in net.parameters():
            p.copy_(torch.randn(p.shape, generator=g) * 0.3)
    return net


def v3_ckpt(head="linear", seed=1, with_opt=True) -> dict:
    """古い版（v3）の型の小さなチェックポイント（Adam の状態は 1 回の更新で作る。league に過去の重み 1 つ）。"""
    torch.manual_seed(seed)
    cfg = v3_config(head)
    net = randomize(net_from_config(cfg), seed)
    snap = {k: v.clone() for k, v in randomize(net_from_config(cfg), seed + 10).state_dict().items()}
    opt = None
    if with_opt:
        o = torch.optim.Adam(net.parameters(), lr=1e-3)
        x = torch.randint(0, 3, (8, cfg["obs_dim"]), dtype=torch.uint8)
        c = torch.randint(0, 3, (8, cfg["cobs_dim"]), dtype=torch.uint8)
        m = torch.ones(8, cfg["n_actions"], dtype=torch.uint8)
        (net.logits(x, m).logsumexp(-1).sum() + net.value(x, c).sum()).backward()
        before = {k: v.clone() for k, v in net.state_dict().items()}
        o.step()
        net.load_state_dict(before)  # 重みは更新前のまま（状態だけ欲しい）
        opt = o.state_dict()
    return {"iter": 7, "model": net.state_dict(), "net_config": cfg, "opt": opt, "env_state": b"xx",
            "league": {"pool": [{"iter": 5, "state": snap}], "rng": {"x": 1}, "current_iter": 5}, "args": {"env": "gravy"}}


def test_v3_layout_matches_its_checkpoint_shape():
    """保存した古い並び（main b98fc6f）の長さが版 3 の次元と合い、要素の鍵が重複しない。"""
    assert V3["obs_version"] == 3 and V3["commit"] == "b98fc6f"
    assert sum(n for _, n, _ in V3["obs_layout"]) == V3["obs_dim"] == 3611
    assert sum(n for _, n, _ in V3["critic_layout"]) == V3["cobs_dim"] == 657
    assert len(V3["action_table"]) == V3["n_actions"] == 2876
    assert len(remap.element_keys(V3)) == 3611 + 657
    assert CUR["obs_version"] == int(run.obs_version("gravy"))
    assert (CUR["obs_dim"], CUR["cobs_dim"], CUR["n_actions"]) == tuple(dims("gravy"))


def test_every_old_element_and_action_has_a_place():
    """古い観測の要素はすべて写る（写せない要素なし）。行動は表にあるカードの分がすべて写り、番号は変わらない（後ろに足しただけ）。"""
    a, b, lost = remap.input_map(V3, CUR)
    assert lost == [] and len(a) == V3["obs_dim"] + V3["cobs_dim"]
    assert len(set(b.tolist())) == len(b)
    ao, an, lost_a = remap.action_map(V3, CUR)
    assert lost_a == 0 and (ao == an).all()
    # 表にあるカードに結び付く行動（と ID 0・カードなし）だけ写す（表に無いカードの番号は合法にならない）
    t = np.asarray(V3["action_table"])
    named = (t[:, 2] < len(V3["cards"]))
    assert set(ao.tolist()) == set(np.flatnonzero(named).tolist())


def test_ally_other_moves_to_new_other():
    """Ally の one-hot の「その他」（古い 11 番）は新しい「その他」（13 番）へ。新しい 11 番（Blasmophet）へは写さない。
    装備の「その他」も同じ。カードの枚数の区間は名前（= ID 順の位置）で写り、後ろの区間はずれる。"""
    a, b, _ = remap.input_map(V3, CUR)
    m = dict(zip(a.tolist(), b.tolist()))
    ko, kn = remap.element_keys(V3), remap.element_keys(CUR)
    for name, other_old, other_new in (("me.ally.card", 11, 13), ("op.ally.card", 11, 13), ("me.equip.card", 11, 23)):
        so = ko.index((name, 0) + ko[ko.index((name, 0, "other")) - other_old][2:])  # 区間の先頭
        sn = kn.index(ko[so])
        assert ko[so + other_old] == (name, 0, "other") and kn[sn + other_new] == (name, 0, "other")
        assert m[so + other_old] == sn + other_new  # 古い「その他」→ 新しい「その他」
    sn = kn.index(("me.ally.card", 0, "card", "anka_drag_under_yellow"))
    assert kn[sn + 11][3] == "blasmophet_the_soul_harvester" and (sn + 11) not in m.values()
    # 新しい要素（新しいカード・新しい区間）は写した先に無い
    new_only = set(range(len(kn))) - set(b.tolist())
    assert ("me.ally.card", 0, "card", "blasmophet_the_soul_harvester") in [kn[j] for j in new_only]
    assert any(kn[j][0].startswith("k2.") for j in new_only)


@pytest.mark.parametrize("head", ["linear", "shared"])
def test_remap_small_net_same_outputs(head):
    """小さな無作為のネット: 写す前後で、写した行動の logit と価値が同じ（古い並びの入力を新しい並びへ置いたもの）。
    新しい列・行は 0、Adam の新しい成分は exp_avg 0・exp_avg_sq は元の平均、league も同じ写し方、env_state は None。"""
    ck = v3_ckpt(head)
    out = remap.remap_ckpt(ck)
    ncfg = out["net_config"]
    assert (ncfg["obs_dim"], ncfg["cobs_dim"], ncfg["n_actions"], ncfg["obs_version"]) == \
        (CUR["obs_dim"], CUR["cobs_dim"], CUR["n_actions"], CUR["obs_version"])
    torch.testing.assert_close(torch.tensor(ncfg["scale"]), remap.layout_scale(CUR))
    net = net_from_config(ncfg)
    net.load_state_dict(out["model"])  # 形が合う
    dl, dv = remap.max_diff(ck["net_config"], ck["model"], ncfg, out["model"], V3, CUR, n=128, seed=3)
    assert dl < remap.TOL and dv < remap.TOL
    # 写していない入力の列は 0
    a, b, _ = remap.input_map(V3, CUR)
    po = b[b < CUR["obs_dim"]]
    new_cols = np.setdiff1d(np.arange(CUR["obs_dim"]), po)
    assert not out["model"]["pi.0.weight"][:, new_cols].any()
    assert not out["model"]["v.0.weight"][:, np.setdiff1d(np.arange(CUR["obs_dim"] + CUR["cobs_dim"]), b)].any()
    # 新しい行動の logit は 0（linear は行とバイアスが 0、shared は新しい種類・カードの分が 0）
    ao, an, _ = remap.action_map(V3, CUR)
    x = torch.randint(0, 3, (16, CUR["obs_dim"]), dtype=torch.uint8)
    with torch.no_grad():
        lg = net.logits(x, torch.ones(16, CUR["n_actions"], dtype=torch.uint8))
    new_acts = np.setdiff1d(np.arange(CUR["n_actions"]), an)
    assert not lg[:, new_acts].any()
    # Adam
    names = [n for n, _ in net.named_parameters()]
    j = names.index("pi.0.weight")
    st, st0 = out["opt"]["state"][j], ck["opt"]["state"][j]
    assert st["exp_avg"].shape == out["model"]["pi.0.weight"].shape
    assert not st["exp_avg"][:, new_cols].any()
    torch.testing.assert_close(st["exp_avg_sq"][:, new_cols], torch.full_like(st["exp_avg_sq"][:, new_cols], float(st0["exp_avg_sq"].mean())))
    pa = torch.as_tensor(a[a < V3["obs_dim"]])
    torch.testing.assert_close(st["exp_avg"][:, torch.as_tensor(po)], st0["exp_avg"][:, pa])
    assert int(st["step"]) == int(st0["step"])
    opt = torch.optim.Adam(net.parameters(), lr=1e-3)
    opt.load_state_dict(out["opt"])  # 新しい型の最適化に読める
    # league の過去の重みも写る（同じ関数）
    old_l = net_from_config(ck["net_config"])
    old_l.load_state_dict(ck["league"]["pool"][0]["state"])
    dl, dv = remap.max_diff(ck["net_config"], ck["league"]["pool"][0]["state"], ncfg, out["league"]["pool"][0]["state"], V3, CUR,
                            n=64, seed=4)
    assert dl < remap.TOL and dv < remap.TOL
    assert out["league"]["rng"] == {"x": 1} and out["env_state"] is None and out["iter"] == 7
    r = out["remap"][-1]
    assert r["obs_version"] == [3, CUR["obs_version"]] and r["inputs_lost"] == [] and r["actions_lost"] == 0
    assert ck["net_config"]["obs_version"] == 3 and ck["env_state"] == b"xx"  # 元は変えない


def test_rescaled_columns_keep_function():
    """列の係数（scale）が新旧で違う要素は、重みに比を掛けて生の入力に対する関数を同じにする。"""
    old = dict(V3)
    old["obs_layout"] = [list(x) for x in V3["obs_layout"]]
    old["obs_layout"][0][2] = 7  # 最初の区間（phase）の最大値を変えた並び
    ck = v3_ckpt("linear", with_opt=False)
    cfg = dict(ck["net_config"], scale=remap.layout_scale(old).tolist())
    state = dict(ck["model"], scale=remap.layout_scale(old))
    ncfg, nstate, rec = remap.remap_net(cfg, state, old, CUR)
    assert rec["inputs_rescaled"] == old["obs_layout"][0][1]
    dl, dv = remap.max_diff(cfg, state, ncfg, nstate, old, CUR, n=64)
    assert dl < remap.TOL and dv < remap.TOL


def test_attention_is_rejected():
    cfg = v3_config()
    cfg["attn"] = {"d": 8}
    with pytest.raises(ValueError, match="attention"):
        remap.param_specs(cfg, V3, CUR)


def test_needs_remap():
    assert remap.needs_remap(v3_config())
    cur = dict(v3_config(), obs_dim=CUR["obs_dim"], cobs_dim=CUR["cobs_dim"], n_actions=CUR["n_actions"], obs_version=CUR["obs_version"])
    assert not remap.needs_remap(cur)
    assert not remap.needs_remap(dict(v3_config(), obs_version=None))  # おもちゃの環境（版なし）は写さない


def test_load_agent_remaps_old_checkpoint(tmp_path):
    """load_agent に古い版のチェックポイントを渡すと、今のエンジンの観測の形で使える（ファイルは変えない）。"""
    ck = v3_ckpt("linear", with_opt=False)
    p = str(tmp_path / "old.pt")
    torch.save(ck, p)
    agent = load_agent(p)
    assert agent.net.obs_dim == CUR["obs_dim"] and agent.net.n_actions == CUR["n_actions"]
    g = torch.Generator().manual_seed(5)
    xo = torch.randint(0, 2, (32, V3["obs_dim"] + V3["cobs_dim"]), generator=g, dtype=torch.uint8)
    xn = remap.to_new_inputs(xo, V3, CUR)
    old = net_from_config(ck["net_config"])
    old.load_state_dict(ck["model"])
    ao, an, _ = remap.action_map(V3, CUR)
    with torch.no_grad():
        lo = old.logits(xo[:, : V3["obs_dim"]], torch.ones(32, V3["n_actions"], dtype=torch.uint8))[:, ao]
        ln = agent.logits(xn[:, : CUR["obs_dim"]], torch.ones(32, CUR["n_actions"], dtype=torch.uint8))[:, an]
        torch.testing.assert_close(ln, lo, atol=1e-4, rtol=1e-4)
        torch.testing.assert_close(agent.value(xn[:, : CUR["obs_dim"]], xn[:, CUR["obs_dim"]:]),
                                   old.value(xo[:, : V3["obs_dim"]], xo[:, V3["obs_dim"]:]), atol=1e-5, rtol=1e-5)
    assert torch.load(p, map_location="cpu", weights_only=False)["net_config"]["obs_version"] == 3


def test_resume_remapped_needs_fresh_env(tmp_path):
    """写したチェックポイント（run.py の gravy の学習のものを古い版の型に差し替えて写す）は --fresh-env なしでは再開できず、
    --fresh-env で続きが回り、写した記録が続きのチェックポイントにも残る。"""
    a = str(tmp_path / "a")
    small = ["--env", "gravy", "--envs", "32", "--steps", "8", "--width", "16", "--depth", "2", "--minibatch", "256", "--epochs", "1",
             "--threads", "2", "--league-frac", "0.5", "--snapshot-every", "1", "--eval-every", "0", "--quiet"]
    run.main(small + ["--out", a, "--iters", "1", "--ckpt-every", "1"])
    ck = torch.load(os.path.join(a, "ckpt_000001.pt"), map_location="cpu", weights_only=False)
    old = v3_ckpt("linear")
    groups = ck["opt"]["param_groups"]
    old["opt"]["param_groups"] = [dict(groups[0], params=old["opt"]["param_groups"][0]["params"])]
    ck.update(model=old["model"], net_config=old["net_config"], opt=old["opt"], league=dict(ck["league"], pool=old["league"]["pool"]))
    src, dst = str(tmp_path / "old.pt"), str(tmp_path / "new.pt")
    torch.save(ck, src)
    remap.main([src, dst])
    b = str(tmp_path / "b")
    with pytest.raises(ValueError, match="--fresh-env"):
        run.main(["--out", b, "--resume", dst, "--iters", "2", "--quiet"])
    rec = run.main(["--out", b, "--resume", dst, "--iters", "2", "--ckpt-every", "1", "--fresh-env", "--quiet"])
    assert rec["iter"] == 2 and np.isfinite(rec["loss_pg"])
    out = torch.load(os.path.join(b, "ckpt_000002.pt"), map_location="cpu", weights_only=False)
    assert out["remap"][-1]["obs_version"] == [3, CUR["obs_version"]] and out["net_config"]["obs_dim"] == CUR["obs_dim"]


def _old_engine_pyenv(tmp_path_factory):
    """古いエンジン（v3.json の版）の pyenv。GRAVY_REMAP_OLD_PYENV があればそれ、無ければ worktree を作ってビルドする。"""
    p = os.environ.get("GRAVY_REMAP_OLD_PYENV")
    if p:
        return p, None
    import subprocess

    if subprocess.run(["git", "-C", remap.ROOT, "cat-file", "-e", V3["commit"]], capture_output=True).returncode != 0:
        pytest.skip(f"古いエンジンの版 {V3['commit']} が git に無い")
    wt = str(tmp_path_factory.mktemp("remap") / "old")
    return remap.prepare_old_engine(wt, V3["commit"]), wt


def _checkpoint(tmp_path) -> tuple[str, str]:
    """HF の L063947（取れなければ無作為の小さなネット）。"""
    try:
        from huggingface_hub import hf_hub_download

        p = hf_hub_download("sakazaki-r/iar-ckpt", "gravy/gravy-lrlow2/run/ckpt_063947.pt", repo_type="dataset",
                            token=os.environ.get("HF_TOKEN"))
        return p, "L063947"
    except Exception:
        ck = v3_ckpt("linear", with_opt=False)
        p = str(tmp_path / "rand_v3.pt")
        torch.save(ck, p)
        return p, "random"


@pytest.mark.slow
def test_same_positions_on_old_and_new_engine(tmp_path, tmp_path_factory):
    """main（b98fc6f）のエンジンと今のエンジンで、同じ seed・同じデッキ（Gravy ミラー）・同じ手順で進めた同じ局面に、
    写す前のネット（古い観測）と写した後のネット（新しい観測）を入れ、合法手の logit と価値の差が surgery.TOL 以内。
    局面が同じこと（写せる観測の要素がすべて一致し、合法手の集合が名前で一致）も確かめる。"""
    pyenv, wt = _old_engine_pyenv(tmp_path_factory)
    try:
        src, kind = _checkpoint(tmp_path)
        for policy, seed in ((True, 21), (False, 22)):
            r = remap.verify_on_engine(src, pyenv, envs=32, steps=32, seed=seed, policy=policy, workdir=str(tmp_path))
            print(kind, policy, r)
            assert r["positions"] == 1024 and r["same"] == r["positions"], r
            assert r["logit_diff"] < remap.TOL and r["value_diff"] < remap.TOL, r
    finally:
        if wt:
            remap.remove_worktree(wt)
