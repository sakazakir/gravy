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


def _choose_kind() -> int:
    """A_CHOOSE の種類の番号（エンジンの種類の名前から）。"""
    from train.envs import _import_gravy_py

    g = _import_gravy_py()
    t = g.action_table()
    i = next(i for i in range(len(t)) if g.gravy_action_name(i).startswith("choose:"))
    return int(t[i, 0])


def test_every_old_element_and_action_has_a_place():
    """古い観測の要素はすべて写る（写せない要素なし）。行動は表にあるカードの分がすべて写る（版 6 からは行動番号がカードのビューの
    関数なので番号は変わる。写った先は同じ名前の行動）。"""
    a, b, lost = remap.input_map(V3, CUR)
    assert lost == [] and len(a) == V3["obs_dim"] + V3["cobs_dim"]
    assert len(set(b.tolist())) == len(b)
    ao, an, lost_a = remap.action_map(V3, CUR)
    ko, kn = remap._action_keys(V3), remap._action_keys(CUR)
    assert lost_a == 0 and [ko[i] for i in ao] == [kn[j] for j in an]
    # 表にあるカードに結び付く行動（と ID 0・カードなし）だけ写す（表に無いカードの番号は合法にならない）
    t = np.asarray(V3["action_table"])
    mz, n_mode = remap._mode_zones()[0], remap.mode_args_of(V3)
    # 番号そのもののゾーン（Levia の許可の選択）は番号 n_mode 個だけが使われる（PR #30 レビュー 重大1。版 6 以前の表は 5 個）
    unused_mode = (t[:, 0] == _choose_kind()) & np.isin(t[:, 1], list(mz)) & (t[:, 2] >= n_mode)
    named = (t[:, 2] < len(V3["cards"])) & ~unused_mode
    assert set(ao.tolist()) == set(np.flatnonzero(named).tolist())


def test_ally_other_moves_to_new_other():
    """Ally の one-hot の「その他」（古い 11 番）は新しい「その他」（今は 13 番）へ。新しい 11 番（Blasmophet）へは写さない。
    装備の「その他」も同じ。カードの枚数の区間は名前（= ID 順の位置）で写り、後ろの区間はずれる。"""
    a, b, _ = remap.input_map(V3, CUR)
    m = dict(zip(a.tolist(), b.tolist()))
    ko, kn = remap.element_keys(V3), remap.element_keys(CUR)
    for name, other_old in (("me.ally.card", 11), ("op.ally.card", 11), ("me.equip.card", 11)):
        so = ko.index((name, 0) + ko[ko.index((name, 0, "other")) - other_old][2:])  # 区間の先頭
        sn = kn.index(ko[so])
        other_new = kn.index((name, 0, "other")) - sn
        assert other_new > other_old  # 新しい種類は「その他」の前に入る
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


# ---------------------------------------------------------------- カードのビュー（案 2）

ROOT_DECKS = os.path.join(remap.ROOT, "data", "decks")
GRAVY = os.path.join(ROOT_DECKS, "gravy_best_1207.json")
LEVIA = os.path.join(ROOT_DECKS, "levia_1207", "l01.json")


def _view(*paths):
    from train.envs import deck_files_card_names

    return sorted(deck_files_card_names(list(paths)))


def ckpt_for(info: dict, head="linear", seed=1, version=None) -> dict:
    """並び info の型の小さな無作為のチェックポイント（v3_ckpt と同じ作り。net_config に info のビューを入れる）。"""
    cfg = dict(obs_dim=info["obs_dim"], cobs_dim=info["cobs_dim"], n_actions=info["n_actions"], width=16, depth=2, v_width=None,
               v_depth=None, obs_scale=0.125, scale=remap.layout_scale(info).tolist(), obs_version=version or info["obs_version"],
               head=head, action_table=info["action_table"] if head == "shared" else None, card_dim=8)
    if info.get("card_view") is not None:
        cfg["card_view"] = list(info["card_view"])
    net = randomize(net_from_config(cfg), seed)
    return {"iter": 3, "model": net.state_dict(), "net_config": cfg, "opt": None, "env_state": b"xx", "league": None,
            "args": {"env": "gravy"}}


def test_v5_layout_is_e65161c_full_view():
    """版 5（案 2 の前、e65161c）の並び: 観測は版 6（main 22a1dd5 の全カードのビュー）と同じ（名前・長さ・並び・最大値）、
    行動は 128 枚ぶんの固定。版 7（v3: Viserai）でカード表と末尾の区間が増えたので、比べる相手は保存した版 6 の並び。"""
    V5 = remap.saved_layout(5)
    V6 = remap.saved_layout(6)
    assert V5["commit"] == "e65161c" and (V5["obs_dim"], V5["cobs_dim"], V5["n_actions"]) == (5808, 1218, 3260)
    assert V6["commit"] == "22a1dd5" and (V6["obs_dim"], V6["cobs_dim"], V6["n_actions"]) == (5808, 1218, 2852)
    assert V5["obs_layout"] == V6["obs_layout"] and V5["critic_layout"] == V6["critic_layout"]
    assert V5["cards"] == V6["cards"] and V6["card_view"][-1] == "<no-other>"
    a, b, lost = remap.input_map(V5, V6)
    assert lost == [] and (a == b).all()  # 観測は 1 要素も動かない
    ao, an, lost_a = remap.action_map(V5, V6)
    # 版 6 の全行動に古い行動が 1 つずつ写る（番号そのもののゾーンの使われない番号を除く）
    t = np.asarray(V6["action_table"])
    mz, n_mode = remap._mode_zones()[0], remap.mode_args_of(V6)
    unused = int(((t[:, 0] == _choose_kind()) & np.isin(t[:, 1], list(mz)) & (t[:, 3] >= n_mode)).sum())
    assert lost_a == 0 and len(an) == V6["n_actions"] - unused and unused > 0
    # 版 7 へは観測の位置がずれるが、版 6 の要素は全部写る（新しい要素はカード・v3 の区間だけ）
    a, b, lost = remap.input_map(V6, CUR)
    assert lost == [] and len(a) == V6["obs_dim"] + V6["cobs_dim"]


@pytest.mark.parametrize("head", ["linear", "shared"])
def test_v5_to_small_view(head, tmp_path):
    """版 5 の（ビューの無い）チェックポイントを小さいビュー（Gravy のデッキだけ）へ写す: 出力が同じ（max_diff）、ビューに無い
    カードの重みは捨てる、net_config にビューが残り、同じビューでは写す必要が無い。load_agent も同じビューへ写す。"""
    V5 = remap.saved_layout(5)
    ck = ckpt_for(V5, head)
    view = _view(GRAVY)
    new = remap.current_layout(view)
    assert new["obs_dim"] < V5["obs_dim"] and new["n_actions"] < CUR["n_actions"]
    assert remap.needs_remap(ck["net_config"]) and remap.needs_remap(ck["net_config"], view)
    out = remap.remap_ckpt(ck, view=view)
    ncfg = out["net_config"]
    assert ncfg["card_view"] == new["card_view"] and ncfg["obs_dim"] == new["obs_dim"] and ncfg["obs_version"] == CUR["obs_version"]
    assert out["remap"][-1]["logit_diff"] < remap.TOL and out["remap"][-1]["value_diff"] < remap.TOL
    assert not remap.needs_remap(ncfg, view) and remap.needs_remap(ncfg)
    a, b, lost = remap.input_map(V5, new)
    assert lost and all(k[2] == "card" and k[3] not in new["cards"] for k in lost)  # 捨てたのはビューに無いカードだけ
    p = str(tmp_path / "v5.pt")
    torch.save(ck, p)
    ag = load_agent(p, view=view)
    assert ag.net.obs_dim == new["obs_dim"] and ag.net.n_actions == new["n_actions"]


def test_view_to_view_and_back_to_full():
    """ビュー A（Gravy＋Levia）→ ビュー B（Gravy だけ）・全カード: 出力が同じ。B の「その他」は A の「その他」から写る。"""
    A = remap.current_layout(_view(GRAVY, LEVIA))
    ck = ckpt_for(A, "shared", seed=4)
    assert not remap.needs_remap(ck["net_config"], _view(GRAVY, LEVIA))
    for view in (_view(GRAVY), None):
        new = remap.current_layout(view)
        ncfg, nstate, rec = remap.remap_net(ck["net_config"], ck["model"], view=view)
        assert rec["logit_diff"] < remap.TOL and rec["value_diff"] < remap.TOL
        assert ncfg["card_view"] == new["card_view"]
        net = net_from_config(ncfg)
        net.load_state_dict(nstate)
    # 全カードへ写すと、全カードの「その他」は無いので A の「その他」の重みは捨て、A に無いカードは 0
    full = remap.current_layout(None)
    a, b, lost = remap.input_map(A, full)
    assert lost and all(k[2] == "card" and k[3] == "<other>" for k in lost)


def test_view_checkpoint_survives_table_growth():
    """全カードのビューの名前の列（"<no-other>" の印つき）は、カード表のカードを 1 枚除いた（= 表が増える前の）ビューでも
    「その他」の無い同じ形に戻る（増えたカードは観測で数えず、写すと新しいカードの列は 0）。"""
    names = [n for n in CUR["card_view"] if n not in ("avast_ye_blue",)]
    old = remap.current_layout(names)
    assert old["card_view"][-1] == "<no-other>" and "<other>" not in old["cards"]
    assert old["obs_dim"] < CUR["obs_dim"]
    ck = ckpt_for(old)
    ncfg, nstate, rec = remap.remap_net(ck["net_config"], ck["model"])
    assert ncfg["obs_dim"] == CUR["obs_dim"] and rec["logit_diff"] < remap.TOL


def test_card_view_pool_training(tmp_path):
    """run.py --card-view pool: この実行のデッキ（--decks）だけのビューで学習し、チェックポイントに残る。再開も同じビュー。"""
    a = str(tmp_path / "a")
    small = ["--env", "gravy", "--envs", "16", "--steps", "8", "--width", "16", "--depth", "2", "--minibatch", "128", "--epochs", "1",
             "--threads", "2", "--league-frac", "0.5", "--snapshot-every", "1", "--eval-every", "0", "--quiet", "--head", "shared"]
    run.main(small + ["--out", a, "--iters", "1", "--ckpt-every", "1", "--card-view", "pool", "--decks", GRAVY])
    ck = torch.load(os.path.join(a, "ckpt_000001.pt"), map_location="cpu", weights_only=False)
    info = remap.current_layout(_view(GRAVY))
    assert ck["net_config"]["card_view"] == info["card_view"] and ck["net_config"]["obs_dim"] == info["obs_dim"]
    assert ck["net_config"]["n_actions"] == info["n_actions"] < CUR["n_actions"]
    rec = run.main(["--out", a, "--resume", "--iters", "2", "--ckpt-every", "1", "--quiet"])
    assert rec["iter"] == 2
    # 既定（all）は全カードのビュー（今までと同じ次元）
    b = str(tmp_path / "b")
    run.main(small + ["--out", b, "--iters", "1", "--ckpt-every", "1"])
    cb = torch.load(os.path.join(b, "ckpt_000001.pt"), map_location="cpu", weights_only=False)
    assert cb["net_config"]["obs_dim"] == CUR["obs_dim"] and cb["net_config"]["card_view"] == CUR["card_view"]
    # load_agent（評価・対局は全カードの VecEnv）はビューのチェックポイントを全カードへ写す
    ag = load_agent(os.path.join(a, "ckpt_000002.pt"))
    assert ag.net.obs_dim == CUR["obs_dim"] and ag.net.n_actions == CUR["n_actions"]
