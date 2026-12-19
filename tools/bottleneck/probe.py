"""ボトルネックの中身 z（holdout の判断ごと）を局面の量と照合する。

- 量ごとに、z からの線形回帰の R²（局で半分に分けて、片方で当てはめ、もう片方で測る）。k ≤ 4 は 2 次の項も足す。
- 区分（フェイズ・自分の手番か・選んだ行動の種類）は、z の分散のうち区分の平均で説明できる割合（η²、全次元の合計）。
- 次元ごとに、相関の絶対値が大きい量の上位。
- 同じ量を先生の h（512 全部）から線形で当てたときの R²（上限の目安）。
- フェイズ別の一致率（先生が 90% 未満の確信の判断だけ）。

    python3 -m tools.bottleneck.probe --hold /tmp/bn/data_hold.npz --st /tmp/bn/st --k 1 2 4 8 16 32 64 --out /tmp/bn/probe.json
"""
from __future__ import annotations

import argparse
import json
import os

import numpy as np

from train.envs import _import_gravy_py


def lin_r2(X, y, fit, test, quad=False):
    if quad and X.shape[1] <= 4:
        cols = [X] + [X[:, i:i + 1] * X[:, j:j + 1] for i in range(X.shape[1]) for j in range(i, X.shape[1])]
        X = np.concatenate(cols, 1)
    A = np.concatenate([X, np.ones((len(X), 1))], 1).astype(np.float64)
    w, *_ = np.linalg.lstsq(A[fit], y[fit].astype(np.float64), rcond=None)
    pred = A[test] @ w
    yt = y[test].astype(np.float64)
    return float(1 - ((yt - pred) ** 2).sum() / max(((yt - yt.mean()) ** 2).sum(), 1e-12))


def eta2(z, cat):
    tot = ((z - z.mean(0)) ** 2).sum()
    if tot <= 0:
        return 0.0
    expl = 0.0
    for c in np.unique(cat):
        s = cat == c
        expl += s.sum() * ((z[s].mean(0) - z.mean(0)) ** 2).sum()
    return float(expl / tot)


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--hold", required=True)
    ap.add_argument("--st", required=True)
    ap.add_argument("--k", type=int, nargs="+", required=True)
    ap.add_argument("--out", required=True)
    a = ap.parse_args(argv)
    g = _import_gravy_py()
    P = g.gravy_phase_names()
    d = np.load(a.hold)
    names = [str(x) for x in d["feat_names"]]
    F = d["feats"].astype(np.float64)
    q = {n: F[:, i] for i, n in enumerate(names)}
    q["life_diff"] = q["me.life"] - q["op.life"]
    q["value"] = d["value"].astype(np.float64)
    q["win"] = d["win"].astype(np.float64)
    q["n_legal"] = d["n_legal"].astype(np.float64)
    q["log_n_legal"] = np.log(q["n_legal"])
    q["life_sum"] = q["me.life"] + q["op.life"]
    q["phase_M"] = (d["phase"] == P.index("M")).astype(np.float64)
    q["phase_INSTANT"] = (d["phase"] == P.index("INSTANT")).astype(np.float64)
    q["phase_block"] = (d["phase"] == P.index("B")).astype(np.float64)
    cats = {"phase": d["phase"], "my_turn": q["my_turn"].astype(int), "act_kind": d["act_kind"]}
    gid = d["gid"]
    fit = (gid // 1000 + gid % 1000) % 2 == 0
    fit = ((gid // 1000) % 2 == 0)
    test = ~fit
    rep = {"quantities": list(q.keys())}
    H = d["h"].astype(np.float32)
    rep["h512_r2"] = {n: lin_r2(H, y, fit, test) for n, y in q.items()}
    for k in a.k:
        zf = np.load(os.path.join(a.st, f"z_hold_k{k}.npz"))
        z, agree = zf["z"].astype(np.float64), zf["agree"]
        r = {"r2": {n: lin_r2(z, y, fit, test, quad=True) for n, y in q.items()},
             "eta2": {c: eta2(z, v) for c, v in cats.items()}}
        dims = []
        zs = (z - z.mean(0)) / (z.std(0) + 1e-9)
        for j in range(z.shape[1]):
            cs = {}
            for n, y in q.items():
                ys = (y - y.mean()) / (y.std() + 1e-9)
                cs[n] = float((zs[:, j] * ys).mean())
            top = sorted(cs.items(), key=lambda t: -abs(t[1]))[:6]
            dims.append({"dim": j, "top_corr": top, "eta2_phase": eta2(z[:, j:j + 1], cats["phase"])})
        r["dims"] = dims
        rep[f"k{k}"] = r
    # フェイズ別の一致率（確信 90% 未満の判断）
    ptop = None
    try:
        import torch
        import torch.nn.functional as Fn
        W = torch.from_numpy(d["w_out"]).float()
        b = torch.from_numpy(d["b_out"]).float()
        out = []
        for i in range(0, len(H), 8192):
            lt = Fn.linear(torch.from_numpy(H[i:i + 8192]), W, b)
            m = torch.from_numpy(np.unpackbits(d["mask"][i:i + 8192], axis=1, count=W.shape[0]).astype(bool))
            out.append(torch.softmax(lt.masked_fill(~m, -1e9), -1).max(-1).values.numpy())
        ptop = np.concatenate(out)
    except Exception as e:  # noqa: BLE001
        print("ptop failed", e)
    if ptop is not None:
        nt = ptop < 0.9
        rep["frac_nontrivial_by_phase"] = {P[p]: [int((d["phase"] == p).sum()), float(nt[d["phase"] == p].mean())]
                                           for p in np.unique(d["phase"]) if (d["phase"] == p).sum() > 300}
        byk = {}
        for k in [0] + list(a.k):
            agree = np.load(os.path.join(a.st, f"z_hold_k{k}.npz"))["agree"]
            byk[k] = {P[p]: float(agree[nt & (d["phase"] == p)].mean()) for p in np.unique(d["phase"])
                      if (nt & (d["phase"] == p)).sum() > 300}
        rep["agree_nontrivial_by_phase"] = byk
    json.dump(rep, open(a.out, "w"), indent=1)
    print("written", a.out)


if __name__ == "__main__":
    main()
