"""先読みの答えを集める（学習に戻す予備確認用）。両席とも同じ方策で、迷った局面は先読みの手、他は方策から引く（温度 1）。

    python3 -m lookahead.label CKPT --pairs 32 --seed 1 --out /tmp/la/lab/s1.npz     # 64 局、4 コアで約 7 分

デッキは学習用（train）の人間のリスト（holdout は強さの確認に残す）。人間の対局の記録は使わない（自分どうしの対局だけ）。
保存: 先読みした局面の obs / mask（packbits）/ 候補 cands（−1 で詰め）/ q / 方策の logits の候補ぶん、
先読みしなかった局面の一部（anchor_every ごと）の obs / mask。
"""
from __future__ import annotations

import argparse
import os
import time

import numpy as np
import torch

from train import decks as D
from train.envs import cap_env_kwargs, make_env
from train.evaluate import load_agent
from train.ladder import DEFAULT_CAP, deck_pairs, norm_cap

from .turn import SearchConfig, TurnSearcher, _layout_offset, split_records

META = "data/decks_meta/mirror_1207.json"


@torch.inference_mode()
def collect(agent, decks, c_idx, o_idx, seed: int, cfg: SearchConfig, threads: int = 1, anchor_every: int = 8, log=print) -> dict:
    K = len(c_idx)
    n = 2 * K
    cap = norm_cap(DEFAULT_CAP)
    env = make_env("gravy", n, threads, seed, **cap_env_kwargs(cap))
    pool = [D.dumps(x) for x in decks]
    env.set_deck_pool(0, pool)
    env.set_deck_pool(1, pool)
    env.set_deck_assign(0, np.concatenate([c_idx, o_idx]).astype(np.int32))
    env.set_deck_assign(1, np.concatenate([o_idx, c_idx]).astype(np.int32))
    env.set_first_mode("alternate")
    env.set_seed_slots(np.arange(n).astype(np.uint64))
    env.reset()
    gen = torch.Generator().manual_seed(seed)
    S = TurnSearcher(agent, cfg, cap, pool, threads)
    off_mt = _layout_offset("my_turn")
    out = {k: [] for k in ("obs", "mask", "cands", "q", "lg")}
    anc = {"obs": [], "mask": []}
    done_n = np.zeros(n, np.int64)
    rnd = np.zeros(n, np.int64)
    step = 0
    t0 = time.time()
    kmax = cfg.k
    while done_n.min() < 1:
        active = done_n < 1
        env.random_actions(rnd, seed * 1_000_003 + step)
        acts = rnd.copy()
        idx = np.flatnonzero(active)
        lg = agent.logits(torch.from_numpy(env.obs[idx]), torch.from_numpy(env.mask[idx])).float()
        samp = torch.multinomial(torch.softmax(lg, -1), 1, generator=gen).squeeze(-1).numpy()
        blob = env.get_state()
        base, recs = split_records(blob)
        roots = [dict(rec=recs[int(j)], base_seed=base, me=int(env.seat[j]), my_turn=int(env.obs[j, off_mt]), logits=lg[k])
                 for k, j in enumerate(idx)]
        ch = S.choose(roots)
        for k, (j, r) in enumerate(zip(idx, roots)):
            if "q" in r:
                c = np.full(kmax, -1, np.int64)
                q = np.zeros(kmax, np.float32)
                c[: len(r["cands"])] = r["cands"]
                q[: len(r["q"])] = r["q"]
                out["obs"].append(env.obs[j].copy())
                out["mask"].append(np.packbits(env.mask[j]))
                out["cands"].append(c)
                out["q"].append(q)
                out["lg"].append(lg[k].numpy()[np.maximum(c, 0)])
                acts[j] = ch[k]
            else:
                acts[j] = samp[k]
                if (step + int(j)) % anchor_every == 0:
                    anc["obs"].append(env.obs[j].copy())
                    anc["mask"].append(np.packbits(env.mask[j]))
        env.step(acts)
        step += 1
        done_n += env.done.astype(bool) & active
        if log and step % 300 == 0:
            log(f"step {step} done {int((done_n >= 1).sum())}/{n} searched {len(out['obs'])} {time.time() - t0:.0f}s")
    if not out["obs"] or not anc["obs"]:
        raise RuntimeError("先読みした局面か anchor が 0 件")
    res = {k: np.stack(v) for k, v in out.items()}
    res["anchor_obs"] = np.stack(anc["obs"])
    res["anchor_mask"] = np.stack(anc["mask"])
    res["stats"] = S.stats.as_dict()
    res["sec"] = time.time() - t0
    return res


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("ckpt")
    ap.add_argument("--pairs", type=int, default=32)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--meta", default=META)
    ap.add_argument("--c-q", type=float, default=25.0)  # 蒸留の目標の鋭さ。探索の既定（100）とは別に、古いラベルと揃える
    ap.add_argument("--torch-threads", type=int, default=4)
    ap.add_argument("--out", required=True)
    a = ap.parse_args(argv)
    torch.set_num_threads(a.torch_threads)
    agent = load_agent(a.ckpt)
    cfg = SearchConfig(c_q=a.c_q, seed=a.seed * 7919 + 101)
    decks, c, o, _, _ = deck_pairs(a.meta, a.pairs, 500_000 + a.seed, "train")
    r = collect(agent, decks, c, o, 500_000 + a.seed, cfg)
    st = r.pop("stats")
    os.makedirs(os.path.dirname(os.path.abspath(a.out)), exist_ok=True)
    np.savez_compressed(a.out, c_q=a.c_q, ckpt=a.ckpt, **{k: v for k, v in r.items() if isinstance(v, np.ndarray)})
    print(f"searched {len(r['obs'])} anchors {len(r['anchor_obs'])} {r['sec']:.0f}s {st}")


if __name__ == "__main__":
    main()
