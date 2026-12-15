"""先読みの答え（lookahead.label）に方策を少し寄せる（予備確認用。学習本体 train/ は使わない）。

    python3 -m lookahead.distill CKPT /tmp/la/lab/s*.npz --out /tmp/la/distill.pt --epochs 2

目標（Gumbel MuZero の「補った Q」の形）: 先読みした局面で π' = softmax(logit_old + c_q · q̂)。q̂ は候補なら先読みの q、
候補でない手は候補の q を方策の確率で平均した値（= 足しても相対は変わらない）。損失 = KL(π' ‖ π_new)
+ anchor_coef · KL(π_old ‖ π_new)（先読みしなかった局面で元から離れない）。価値ネットは変えない。
"""
from __future__ import annotations

import argparse
import copy
import glob

import numpy as np
import torch

from train.evaluate import load_agent


def load_labels(paths):
    ds = [np.load(p) for p in paths]
    cat = lambda k: np.concatenate([d[k] for d in ds])  # noqa: E731
    c_q = float(ds[0]["c_q"])
    return dict(obs=cat("obs"), mask=cat("mask"), cands=cat("cands"), q=cat("q"), aobs=cat("anchor_obs"), amask=cat("anchor_mask")), c_q


def unpack(m, n_actions):
    return torch.from_numpy(np.unpackbits(m, axis=-1)[:, :n_actions])


@torch.no_grad()
def targets(net, obs, mask, cands, q, c_q):
    lg = net.logits(obs, mask).float()
    p = torch.softmax(lg, -1)
    valid = cands >= 0
    cc = cands.clamp(min=0)
    pc = torch.gather(p, 1, cc) * valid
    qbar = (pc * q).sum(-1) / pc.sum(-1).clamp(min=1e-9)
    # 候補でない手は qbar。詰めの −1 は捨て場の列（A 番目）に書いて切る（行動 0 = パスに重ね書きしない）
    A = lg.shape[1]
    qhat = qbar[:, None].expand(-1, A + 1).clone()
    qhat.scatter_(1, torch.where(valid, cands, torch.full_like(cands, A)), q)
    qhat = qhat[:, :A]
    t = torch.softmax(lg + c_q * qhat, -1)
    return t, p


def kl(t, lg_new, mask):
    logp = torch.log_softmax(lg_new.float(), -1)
    lt = torch.log(t.clamp(min=1e-12))
    return (t * (lt - logp) * mask).sum(-1).mean()


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("ckpt")
    ap.add_argument("labels", nargs="+")
    ap.add_argument("--out", required=True)
    ap.add_argument("--epochs", type=int, default=2)
    ap.add_argument("--lr", type=float, default=3e-5)
    ap.add_argument("--batch", type=int, default=512)
    ap.add_argument("--anchor-coef", type=float, default=1.0)
    ap.add_argument("--holdout-frac", type=float, default=0.1)
    ap.add_argument("--seed", type=int, default=0)
    ap.add_argument("--torch-threads", type=int, default=4)
    a = ap.parse_args(argv)
    torch.set_num_threads(a.torch_threads)
    torch.manual_seed(a.seed)
    paths = sorted(x for p in a.labels for x in glob.glob(p))
    L, c_q = load_labels(paths)
    srcs = {str(np.load(p)["ckpt"]) for p in paths if "ckpt" in np.load(p).files}
    if srcs and srcs != {a.ckpt}:
        raise SystemExit(f"ラベルを作ったチェックポイント {srcs} と違う: {a.ckpt}")
    agent = load_agent(a.ckpt)
    old = agent.net
    A = old.n_actions
    obs, mask = torch.from_numpy(L["obs"]), unpack(L["mask"], A)
    cands, q = torch.from_numpy(L["cands"]), torch.from_numpy(L["q"]).float()
    aobs, amask = torch.from_numpy(L["aobs"]), unpack(L["amask"], A)
    T, P = [], []
    for i in range(0, len(obs), 2048):
        t, p = targets(old, obs[i:i + 2048], mask[i:i + 2048], cands[i:i + 2048], q[i:i + 2048], c_q)
        T.append(t)
        P.append(p)
    T, P = torch.cat(T), torch.cat(P)
    with torch.no_grad():
        AT = torch.cat([torch.softmax(old.logits(aobs[i:i + 2048], amask[i:i + 2048]).float(), -1)
                        for i in range(0, len(aobs), 2048)])
    n = len(obs)
    perm = torch.randperm(n)
    nh = int(n * a.holdout_frac)
    hold, tr = perm[:nh], perm[nh:]
    # 先読みの手と方策の最大確率の手が違う局面（学ぶべきところ）
    top_t, top_p = T.argmax(-1), P.argmax(-1)
    diff = top_t != top_p
    print(f"labels {n} (changed {int(diff.sum())} = {diff.float().mean():.1%}), anchors {len(aobs)}, c_q {c_q}")
    new = copy.deepcopy(old)
    for p_ in new.v.parameters():
        p_.requires_grad_(False)
    opt = torch.optim.Adam([p_ for p_ in new.pi.parameters()], lr=a.lr)

    def evaluate():
        with torch.no_grad():
            lg = new.logits(obs[hold], mask[hold])
            lk = kl(T[hold], lg, mask[hold]).item()
            agree = (lg.argmax(-1) == top_t[hold]).float()
            dh = diff[hold]
            return dict(kl=round(lk, 5), agree=round(agree.mean().item(), 4), agree_changed=round(agree[dh].mean().item(), 4) if dh.any() else None)

    print("before", evaluate())
    na = len(aobs)
    for ep in range(a.epochs):
        sh = tr[torch.randperm(len(tr))]
        for i in range(0, len(sh), a.batch):
            b = sh[i:i + a.batch]
            ai = torch.randint(0, na, (len(b),))
            loss = kl(T[b], new.logits(obs[b], mask[b]), mask[b]) + a.anchor_coef * kl(AT[ai], new.logits(aobs[ai], amask[ai]), amask[ai])
            opt.zero_grad()
            loss.backward()
            opt.step()
        print(f"epoch {ep + 1}", evaluate())
    ck = torch.load(a.ckpt, map_location="cpu", weights_only=False)
    if ck.get("net_config", {}).get("obs_version") is not None:
        # 古い版のチェックポイントは load_agent が中で写している。写した形で保存しないと読めないファイルになる（PR #22 再レビュー R2）
        from train.remap import needs_remap, remap_ckpt
        if needs_remap(ck["net_config"]):
            ck = remap_ckpt(ck)
    ck["model"] = new.state_dict()
    ck["distill"] = dict(src=a.ckpt, labels=paths, epochs=a.epochs, lr=a.lr, anchor_coef=a.anchor_coef, c_q=c_q)
    torch.save(ck, a.out)
    print("saved", a.out)


if __name__ == "__main__":
    main()
