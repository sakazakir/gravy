"""ボトルネック蒸留: 先生の方策の最後の隠れ層 h（512）を k 次元に絞って戻す通り道だけを学習し、先生の手の確率をまねさせる。

生徒の logits = W_out · dec(enc(h)) + b_out（W_out・b_out と h を作る幹は先生のまま固定）。
enc は線形（h を標準化してから 512 → k。z を読みやすくするため）、dec は k → 512 → 512（ReLU を 2 回。h は ReLU の後なので 0 以上）。
k = 0 は dec が定数（合法手のマスクだけが局面の情報 = 下限の目安）。

    python3 -m tools.bottleneck.distill --train /tmp/bn/data_train.npz --hold /tmp/bn/data_hold.npz --k 0 1 2 4 8 --out /tmp/bn/st
"""
from __future__ import annotations

import argparse
import json
import os
import time

import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F

NEG = -1e9


class Bottleneck(nn.Module):
    def __init__(self, k: int, width: int = 512, mu=None, sd=None):
        super().__init__()
        self.k = k
        self.register_buffer("mu", torch.zeros(width) if mu is None else torch.as_tensor(mu, dtype=torch.float32))
        self.register_buffer("sd", torch.ones(width) if sd is None else torch.as_tensor(sd, dtype=torch.float32))
        if k > 0:
            self.enc = nn.Linear(width, k)
            self.d1 = nn.Linear(k, width)
        else:
            self.c = nn.Parameter(torch.zeros(width))
        self.d2 = nn.Linear(width, width)

    def encode(self, h):
        return self.enc((h - self.mu) / self.sd)

    def forward(self, h):
        if self.k > 0:
            u = F.relu(self.d1(self.encode(h)))
        else:
            u = F.relu(self.c).expand(h.shape[0], -1)
        return F.relu(self.d2(u))


def unpack(m, n_actions):
    return torch.from_numpy(np.unpackbits(m, axis=1, count=n_actions).astype(bool))


def kl_and_stats(lt, ls, mask):
    lt = lt.masked_fill(~mask, NEG)
    ls = ls.masked_fill(~mask, NEG)
    pt = F.log_softmax(lt, -1)
    ps = F.log_softmax(ls, -1)
    p = pt.exp()
    kl = torch.where(mask, p * (pt - ps), torch.zeros_like(p)).sum(-1)
    return kl, lt.argmax(-1), ls.argmax(-1), p, ps.exp()


def evaluate(bn, W, b, H, Mk, n_act, bs=8192):
    out = dict(kl=[], agree=[], tv=[], ptop=[])
    zs = []
    with torch.no_grad():
        for i in range(0, len(H), bs):
            h = torch.from_numpy(H[i:i + bs]).float()
            m = unpack(Mk[i:i + bs], n_act)
            lt = F.linear(h, W, b)
            ls = F.linear(bn(h), W, b)
            kl, at, as_, p, q = kl_and_stats(lt, ls, m)
            out["kl"].append(kl)
            out["agree"].append((at == as_).float())
            out["tv"].append(0.5 * (p - q).abs().sum(-1))
            out["ptop"].append(p.max(-1).values)
            if bn.k > 0:
                zs.append(bn.encode(h).numpy())
    r = {k: torch.cat(v).numpy() for k, v in out.items()}
    z = np.concatenate(zs) if zs else np.zeros((len(H), 0), np.float32)
    return r, z


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--train", required=True)
    ap.add_argument("--hold", required=True)
    ap.add_argument("--k", type=int, nargs="+", default=[0, 1, 2, 4, 8, 16, 32])
    ap.add_argument("--epochs", type=int, default=6)
    ap.add_argument("--bs", type=int, default=2048)
    ap.add_argument("--lr", type=float, default=2e-3)
    ap.add_argument("--threads", type=int, default=4)
    ap.add_argument("--seed", type=int, default=0)
    ap.add_argument("--out", required=True)
    a = ap.parse_args(argv)
    torch.set_num_threads(a.threads)
    os.makedirs(a.out, exist_ok=True)
    tr = np.load(a.train)
    ho = np.load(a.hold)
    W = torch.from_numpy(tr["w_out"]).float()
    b = torch.from_numpy(tr["b_out"]).float()
    n_act = W.shape[0]
    Htr, Mtr = tr["h"], tr["mask"]
    Hho, Mho = ho["h"], ho["mask"]
    hf = Htr[::10].astype(np.float32)
    mu, sd = hf.mean(0), hf.std(0) + 1e-3
    print(f"train {len(Htr)} hold {len(Hho)}", flush=True)
    summary = {}
    for k in a.k:
        torch.manual_seed(a.seed + k)
        bn = Bottleneck(k, Htr.shape[1], mu, sd)
        opt = torch.optim.Adam(bn.parameters(), lr=a.lr)
        steps = a.epochs * (len(Htr) // a.bs)
        sch = torch.optim.lr_scheduler.OneCycleLR(opt, max_lr=a.lr, total_steps=steps, pct_start=0.05)
        rng = np.random.default_rng(a.seed + k)
        t0 = time.time()
        s = 0
        for ep in range(a.epochs):
            perm = rng.permutation(len(Htr))
            tot = 0.0
            nb = len(Htr) // a.bs
            for j in range(nb):
                ix = np.sort(perm[j * a.bs:(j + 1) * a.bs])
                h = torch.from_numpy(Htr[ix]).float()
                m = unpack(Mtr[ix], n_act)
                with torch.no_grad():
                    lt = F.linear(h, W, b)
                ls = F.linear(bn(h), W, b)
                kl = kl_and_stats(lt, ls, m)[0].mean()
                opt.zero_grad(set_to_none=True)
                kl.backward()
                opt.step()
                sch.step()
                s += 1
                tot += float(kl)
            print(f"k={k} ep {ep} train KL {tot / nb:.4f} {time.time() - t0:.0f}s", flush=True)
        bn.eval()
        r, z = evaluate(bn, W, b, Hho, Mho, n_act)
        nontriv = r["ptop"] < 0.9
        res = dict(k=k, kl=float(r["kl"].mean()), agree=float(r["agree"].mean()), tv=float(r["tv"].mean()),
                   agree_nontrivial=float(r["agree"][nontriv].mean()), kl_nontrivial=float(r["kl"][nontriv].mean()),
                   frac_nontrivial=float(nontriv.mean()), sec=time.time() - t0)
        print(json.dumps(res), flush=True)
        summary[k] = res
        torch.save(dict(k=k, state=bn.state_dict(), width=Htr.shape[1]), os.path.join(a.out, f"bn_k{k}.pt"))
        np.savez(os.path.join(a.out, f"z_hold_k{k}.npz"), z=z, kl=r["kl"], agree=r["agree"])
        json.dump(summary, open(os.path.join(a.out, f"summary_{'_'.join(map(str, a.k))}.json"), "w"), indent=1)


if __name__ == "__main__":
    main()
