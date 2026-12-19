"""ボトルネック蒸留の材料: 先生（学習済み方策）同士の対局の判断ごとに、方策の最後の隠れ層 h（512）・合法手・先生の価値・
解釈用の特徴を溜める。

    python3 -m tools.bottleneck.collect CKPT --pairs 256 --split train --out /tmp/bn/data_train.npz

席 0・席 1 とも先生が確率どおりに打つ（学習のときと同じ分布）。デッキは mirror_1207 の側（train / holdout）から重みどおり。
"""
from __future__ import annotations

import argparse
import time

import numpy as np
import torch

from train import decks as D
from train.envs import _import_gravy_py, action_table, make_env
from train.evaluate import load_agent
from train.ladder import deck_pairs, norm_cap
from train.model import sample_masked
from train.ppo import EnvViews

# 特徴（観測の名前 → 値は u8 そのもの。one-hot の区間は argmax）
SCALARS = ["turn_no", "my_turn", "i_went_first", "ap", "me.life", "op.life", "me.n_hand", "op.n_hand", "me.n_deck", "op.n_deck",
           "me.gold", "op.gold", "me.n_allies", "op.n_allies", "me.n_grave", "op.n_grave", "me.res+", "me.actions_played",
           "me.has_arsenal", "op.has_arsenal", "me.n_pitch", "me.drawn"]


def obs_index():
    g = _import_gravy_py()
    idx, off = {}, 0
    for name, n, _ in g.gravy_obs_layout(None):
        idx.setdefault(name, (off, n))
        off += n
    return idx


def trunk(net, x):
    """方策の MLP の最後の隠れ層（ReLU の後）。"""
    h = x
    for m in list(net.pi)[:-1]:
        h = m(h)
    return h


@torch.inference_mode()
def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("ckpt")
    ap.add_argument("--pairs", type=int, default=128, help="配牌の組の数（局 = 組 × 2 席 × games）")
    ap.add_argument("--games", type=int, default=1)
    ap.add_argument("--split", default="train")
    ap.add_argument("--meta", default="data/decks_meta/mirror_1207.json")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--threads", type=int, default=2)
    ap.add_argument("--torch-threads", type=int, default=2)
    ap.add_argument("--out", required=True)
    a = ap.parse_args(argv)
    torch.set_num_threads(a.torch_threads)
    agent = load_agent(a.ckpt)
    net = agent.net
    oi = obs_index()
    feats = [(s, *oi[s]) for s in SCALARS if s in oi]
    ph_off, ph_n = oi["phase"]
    at = action_table("gravy")
    decks, c_idx, o_idx, _, _ = deck_pairs(a.meta, a.pairs, a.seed, a.split)
    K = a.pairs
    n = 2 * K
    env = make_env("gravy", n, a.threads, a.seed, **norm_cap({"max_rounds": 50, "life_win": True}))
    pool = [D.dumps(x) for x in decks]
    env.set_deck_pool(0, pool)
    env.set_deck_pool(1, pool)
    env.set_deck_assign(0, np.concatenate([c_idx, c_idx]).astype(np.int32))
    env.set_deck_assign(1, np.concatenate([o_idx, o_idx]).astype(np.int32))
    env.set_first_mode("alternate")
    env.reset()
    torch.manual_seed(a.seed)
    v = EnvViews(env)
    counted = np.zeros(n, np.int64)
    ep_of = np.zeros(n, np.int64)
    H, M, V, F, PH, ACT, NL, GID, SEAT = [], [], [], [], [], [], [], [], []
    results = {}
    t0 = time.time()
    step = 0
    while counted.min() < a.games:
        active = counted < a.games
        idx = np.flatnonzero(active)
        acts = np.zeros(n, np.int64)
        if len(idx):
            ti = torch.from_numpy(idx)
            obs = v.obs[ti]
            mask = v.mask[ti]
            x = obs.float() * net.scale[: net.obs_dim]
            h = trunk(net, x)
            lg = net.pi[-1](h).float().masked_fill(mask == 0, -1e9)
            act, _ = sample_masked(lg)
            acts[idx] = act.numpy()
            val = net.value(obs, v.cobs[ti])
            H.append(h.half().numpy())
            M.append(np.packbits(mask.numpy().astype(bool), axis=1))
            V.append(val.numpy().astype(np.float32))
            o = obs.numpy()
            F.append(np.stack([o[:, off:off + ln].argmax(1) if ln > 1 else o[:, off] for _, off, ln in feats], 1).astype(np.int16))
            PH.append(o[:, ph_off:ph_off + ph_n].argmax(1).astype(np.int16))
            ACT.append(act.numpy().astype(np.int16))
            NL.append(mask.numpy().astype(bool).sum(1).astype(np.int16))
            GID.append((idx * 1000 + ep_of[idx]).astype(np.int64))
            SEAT.append(v.seat.numpy()[idx].astype(np.int8))
        env.step(acts)
        step += 1
        d = env.done.astype(bool)
        if d.any():
            for e in np.flatnonzero(d & active):
                results[int(e * 1000 + ep_of[e])] = int(env.result[e])
            counted += d & active
            ep_of += d
        if step % 500 == 0:
            print(f"step {step} games {int(counted.sum())}/{n * a.games} rows {sum(len(x) for x in H)} {time.time() - t0:.0f}s", flush=True)
    gid = np.concatenate(GID)
    res = np.array([results.get(int(g), -9) for g in gid], np.int8)  # 席 0 から見た結果
    seat = np.concatenate(SEAT)
    keep = res != -9  # 数え終わった後の局（無い筈）は除く
    np.savez(a.out, h=np.concatenate(H)[keep], mask=np.concatenate(M)[keep], value=np.concatenate(V)[keep],
             feats=np.concatenate(F)[keep], feat_names=np.array([f[0] for f in feats]), phase=np.concatenate(PH)[keep],
             act=np.concatenate(ACT)[keep], act_kind=at[np.concatenate(ACT)[keep], 0], n_legal=np.concatenate(NL)[keep],
             gid=gid[keep], seat=seat[keep], win=np.where(seat == 0, res, -res)[keep].astype(np.int8),
             w_out=net.pi[-1].weight.detach().numpy(), b_out=net.pi[-1].bias.detach().numpy())
    print(f"done {keep.sum()} rows, {len(results)} games, {time.time() - t0:.0f}s")


if __name__ == "__main__":
    main()
