"""先読みあり 対 先読みなし（同じ方策）の対戦。測り方は train.ladder と同じ（holdout のリスト、同じ配牌で席を入れ替えて 2 局、
配牌は種ごとに新しく、50 ラウンド + ライフの多い方の勝ち）。

    python3 -m lookahead.compare CKPT --a search --b plain0 --pairs 64 --seed 1 --out /tmp/la/s1.json
    python3 -m lookahead.compare CKPT --a search --b plain1 ...

腕: plain0 = 方策の最大確率の手（温度 0）、plain1 = 方策の分布から引く（温度 1、学習と同じ）、
search = 迷った局面だけ今のターンの終わりまで先読み（他は最大確率）、search1 = 迷わない局面は温度 1。
"""
from __future__ import annotations

import argparse
import json
import os
import time

import numpy as np
import torch

from train import decks as D
from train.envs import cap_env_kwargs, make_env
from train.evaluate import load_agent
from train.ladder import DEFAULT_CAP, deck_pairs, norm_cap, summarize

from .turn import SearchConfig, TurnSearcher, _layout_offset, split_records

META = "data/decks_meta/mirror_1207.json"


@torch.inference_mode()
def play(agent, arm_a: str, arm_b: str, decks, c_idx, o_idx, seed: int, cfg: SearchConfig, threads: int = 1, cap=None,
         log=None) -> dict:
    K = len(c_idx)
    n, G = 2 * K, 1
    cap = norm_cap(cap or DEFAULT_CAP)
    env = make_env("gravy", n, threads, seed, **cap_env_kwargs(cap))
    pool = [D.dumps(x) for x in decks]
    env.set_deck_pool(0, pool)
    env.set_deck_pool(1, pool)
    ci, oi = np.concatenate([c_idx, c_idx]), np.concatenate([o_idx, o_idx])
    env.set_deck_assign(0, ci.astype(np.int32))
    env.set_deck_assign(1, oi.astype(np.int32))
    env.set_first_mode("alternate")
    env.set_seed_slots(np.concatenate([np.arange(K), np.arange(K)]).astype(np.uint64))
    env.reset()
    torch.manual_seed(seed)
    gen = torch.Generator().manual_seed(seed)
    searchers = {}
    for arm in (arm_a, arm_b):
        if arm.startswith("search") and arm not in searchers:
            searchers[arm] = TurnSearcher(agent, cfg, cap, pool, threads)
    off_mt = _layout_offset("my_turn")
    a_seat = np.concatenate([np.zeros(K), np.ones(K)]).astype(np.uint8)
    pair = np.concatenate([np.arange(K), np.arange(K)])
    counted = np.zeros(n, np.int64)
    rows = {k: [] for k in ("env", "ep", "pair", "a_seat", "first", "result", "len", "turns", "trunc")}
    acts = np.zeros(n, np.int64)
    rnd = np.zeros(n, np.int64)
    tr_prev = env.truncated_counts().copy()
    step = 0
    t0 = time.time()
    max_steps = 1_000_000
    while counted.min() < G and step < max_steps:
        active = counted < G
        env.random_actions(rnd, seed * 1_000_003 + step)
        acts[:] = rnd
        idx_all = np.flatnonzero(active)
        lg_all = agent.logits(torch.from_numpy(env.obs[idx_all]), torch.from_numpy(env.mask[idx_all])).float()
        pos = {int(j): k for k, j in enumerate(idx_all)}
        a_turn = env.seat == a_seat
        blob = None
        for arm, m in ((arm_a, active & a_turn), (arm_b, active & ~a_turn)):
            idx = np.flatnonzero(m)
            if not len(idx):
                continue
            lg = lg_all[[pos[int(j)] for j in idx]]
            if arm == "plain0":
                acts[idx] = lg.argmax(-1).numpy()
            elif arm == "plain1":
                acts[idx] = torch.multinomial(torch.softmax(lg, -1), 1, generator=gen).squeeze(-1).numpy()
            elif arm.startswith("search"):
                if blob is None:
                    blob = env.get_state()
                    base_seed, recs = split_records(blob)
                obs_mt = env.obs[idx, off_mt]
                roots = [dict(rec=recs[int(j)], base_seed=base_seed, me=int(env.seat[j]), my_turn=int(obs_mt[k]), logits=lg[k])
                         for k, j in enumerate(idx)]
                ch = searchers[arm].choose(roots)
                if arm == "search1":
                    # 探索しなかった根は温度 1
                    samp = torch.multinomial(torch.softmax(lg, -1), 1, generator=gen).squeeze(-1).numpy()
                    for k, r in enumerate(roots):
                        if "q" not in r:
                            ch[k] = int(samp[k])
                acts[idx] = np.asarray(ch, dtype=np.int64)
            else:
                raise ValueError(arm)
        env.step(acts)
        step += 1
        d = env.done.astype(bool)
        if d.any():
            tr = env.truncated_counts()
            idx = np.flatnonzero(d & active)
            if len(idx):
                did = env.deck_id[idx]
                assert (did[:, 0] == ci[idx]).all() and (did[:, 1] == oi[idx]).all(), "deck_id が固定と違う"
                rows["env"].append(idx)
                rows["ep"].append(counted[idx].copy())
                rows["pair"].append(pair[idx])
                rows["a_seat"].append(a_seat[idx].astype(np.int64))
                rows["first"].append(env.first[idx].astype(np.int64))
                rows["result"].append(env.result[idx].astype(np.int64))
                rows["len"].append(env.ep_len[idx].astype(np.int64))
                rows["turns"].append(env.last_turns()[idx].astype(np.int64))
                rows["trunc"].append((tr[idx] > tr_prev[idx]).astype(np.int64))
            counted += d & active
            tr_prev = tr.copy()
        if log and step % 200 == 0:
            st = {a: s.stats.searches for a, s in searchers.items()}
            log(f"step {step} done {int((counted >= G).sum())}/{n} searches {st} {time.time() - t0:.0f}s")
    if counted.min() < G:
        raise RuntimeError(f"{max_steps} 手で終わらない局がある")
    out = {k: np.concatenate(x) if x else np.zeros(0, np.int64) for k, x in rows.items()}
    out["steps"] = step
    out["sec"] = time.time() - t0
    out["search"] = {a: s.stats.as_dict() for a, s in searchers.items()}
    return out


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("ckpt")
    ap.add_argument("--a", default="search")
    ap.add_argument("--b", default="plain0")
    ap.add_argument("--pairs", type=int, default=32, help="デッキの組の数（各組 2 局、席を入れ替え）")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--split", default="holdout")
    ap.add_argument("--meta", default=META)
    ap.add_argument("--k", type=int, default=6)
    ap.add_argument("--n", type=int, default=8)
    ap.add_argument("--p-min", type=float, default=0.01)
    ap.add_argument("--c-q", type=float, default=100.0)
    ap.add_argument("--rollout-greedy", action="store_true")
    ap.add_argument("--max-steps", type=int, default=200)
    ap.add_argument("--threads", type=int, default=1, help="エンジンのスレッド")
    ap.add_argument("--torch-threads", type=int, default=4)
    ap.add_argument("--out", required=True)
    a = ap.parse_args(argv)
    torch.set_num_threads(a.torch_threads)
    agent = load_agent(a.ckpt)
    cfg = SearchConfig(k=a.k, n=a.n, p_min=a.p_min, c_q=a.c_q, rollout_greedy=a.rollout_greedy, max_steps=a.max_steps,
                       seed=a.seed * 7919 + 17)
    # 配牌の種は ladder の辺と重ならないように大きくずらす
    decks, c_idx, o_idx, names, _ = deck_pairs(a.meta, a.pairs, 900_000 + a.seed, a.split)
    rows = play(agent, a.a, a.b, decks, c_idx, o_idx, 900_000 + a.seed, cfg, a.threads, log=print)
    sm = summarize(rows, a.pairs)
    rec = dict(ckpt=a.ckpt, a=a.a, b=a.b, pairs=a.pairs, seed=a.seed, split=a.split, cfg=cfg.__dict__, sec=round(rows["sec"], 1),
               steps=rows["steps"], search=rows["search"], **{k: v for k, v in sm.items() if k != "deal_means"},
               deal_means=sm["deal_means"], rows={k: [int(x) for x in v] for k, v in rows.items() if isinstance(v, np.ndarray)})
    os.makedirs(os.path.dirname(os.path.abspath(a.out)), exist_ok=True)
    with open(a.out, "w") as f:
        json.dump(rec, f)
    s = rows["search"]
    print(json.dumps(dict(a=a.a, b=a.b, score=round(sm["score"], 4), se=round(sm["se"], 4), games=sm["games"], sec=rec["sec"],
                          search={k: {kk: (round(vv, 3) if isinstance(vv, float) else vv) for kk, vv in v.items()} for k, v in s.items()}),
                     ensure_ascii=False))


if __name__ == "__main__":
    main()
