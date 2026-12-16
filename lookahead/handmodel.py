"""手札の推理（先読みの世界の選び直し）: 公開の観測から「相手の手札側の札（手札 + 裏向きのアーセナル）」の尤もらしさを点数にする小さなモデル。

考え方（密度比の推定）: 決定化（determinize）は相手の隠れた札を一様に配り直す。本当の手札は、相手がこれまで打った手（ブロックしなかった、
ピッチした色など）と関係があるので一様ではない。モデルは観測 obs から札の番号ごとの点数 s_c を出し、手札 H の点数を S(H) = Σ_{c∈H} s_c とする。
学習は「本当の手札 1 つ 対 一様に配った手札 K 個」のどれが本当かを当てる分類（softmax の交差エントロピー）。最適な S は
log p(H | 観測) / p_一様(H) + 定数 になるので、先読みでは M 個の一様な世界を作り、重み exp(S) で N 個を選び直す（重点の選び直し）。

データは自己対戦（方策どうし）だけから作る（人間の対局記録は使わない決まり）。本当の手札は RolloutPool.world_hands(oracle=True)、
一様な手札は同じ関数に決定化の種を渡して作る。

    python3 -m lookahead.handmodel collect --ckpt CKPT --games 512 --out /tmp/hm/data.npz
    python3 -m lookahead.handmodel train --data /tmp/hm/data.npz --out /tmp/hm/hand.pt
"""
from __future__ import annotations

import argparse
import math
import os
import time

import numpy as np
import torch
import torch.nn as nn

from train import decks as D
from train.envs import _import_gravy_py, cap_env_kwargs, make_env

from .turn import split_records

# 点数の表の大きさ（札の番号 = カード ID の数）の下限。カード ID が u8 だった頃の 256 を下限に残す（今までのモデルと同じ形・同じ初期値）
MIN_CARD_IDS = 256


def n_card_ids() -> int:
    """札の番号の表の大きさ: エンジンのカード表の大きさ（ID 0..N_CARDS-1）と MIN_CARD_IDS の大きい方。"""
    return max(MIN_CARD_IDS, len(_import_gravy_py().gravy_card_ids()))


class HandModel(nn.Module):
    """obs（u8 の密な観測）→ 札の番号ごとの点数 s (…, n_ids)。手札 H（カード ID、0 で埋めた (…, L)）の点数は score(obs, H)。"""

    def __init__(self, obs_dim: int, width: int = 256, n_ids: int | None = None):
        super().__init__()
        self.obs_dim = obs_dim
        self.width = width
        self.n_ids = n_card_ids() if n_ids is None else n_ids
        self.net = nn.Sequential(nn.Linear(obs_dim, width), nn.ReLU(), nn.Linear(width, width), nn.ReLU(),
                                 nn.Linear(width, self.n_ids))

    def card_scores(self, obs: torch.Tensor) -> torch.Tensor:
        s = self.net(obs.float() / 8.0)
        return s.masked_fill(torch.arange(self.n_ids, device=s.device) == 0, 0.0)  # 0 = 空き枠は点数 0

    def score(self, s: torch.Tensor, hands: torch.Tensor) -> torch.Tensor:
        """s (B, n_ids)、hands (B, M, L)（カード ID。world_hands の uint16 も可）→ (B, M)。"""
        return torch.gather(s[:, None, :].expand(-1, hands.shape[1], -1), 2, hands.long()).sum(-1)


def save(model: HandModel, path: str):
    torch.save(dict(obs_dim=model.obs_dim, width=model.width, n_ids=model.n_ids, state=model.state_dict()), path)


def load(path: str, device="cpu") -> HandModel:
    d = torch.load(path, map_location=device, weights_only=True)
    m = HandModel(d["obs_dim"], d["width"], d.get("n_ids", MIN_CARD_IDS))  # n_ids の無い古いモデルは 256
    m.load_state_dict(d["state"])
    return m.to(device).eval()


def resample(logw: np.ndarray, n: int, u0: float) -> np.ndarray:
    """重み exp(logw) で n 個を系統抽出（u0 ∈ [0,1) は根の種から。決定的）。選んだ添字（昇順）。"""
    w = np.exp(logw - logw.max())
    c = np.cumsum(w / w.sum())
    u = (u0 + np.arange(n)) / n
    return np.minimum(np.searchsorted(c, u, side="right"), len(w) - 1)


# ---- データを作る ----
@torch.inference_mode()
def collect(agent, decks: list, c_idx, o_idx, n_games: int, seed: int, k_neg: int = 15, every: int = 3,
            threads: int = 2, cap=None, log=print) -> dict:
    """方策（温度 1）どうしで n_games 局打ち、手番の席から見た局面を every 手に 1 回記録する。
    戻り値: obs_cols/obs_vals/obs_ptr（観測の非零）、hands (S, 1+k_neg, L)（0 番が本当の手札、残りは一様に配った手札）。"""
    g = _import_gravy_py()
    cap = cap or dict(max_decisions=6000, max_rounds=30, life_win=False)
    n = len(c_idx)
    env = make_env("gravy", n, threads, seed, **cap_env_kwargs(cap))
    dp = [D.dumps(x) for x in decks]
    for s in (0, 1):
        env.set_deck_pool(s, dp)
    env.set_deck_assign(0, np.asarray(c_idx, np.int32))
    env.set_deck_assign(1, np.asarray(o_idx, np.int32))
    env.set_first_mode("alternate")
    env.reset()
    kw = {k: v for k, v in cap_env_kwargs(cap).items() if v is not None}
    pool = g.RolloutPool(1, threads, seed, **kw)
    pool.set_deck_pool(-1, dp)
    rng = np.random.default_rng(seed)
    gen = torch.Generator().manual_seed(seed)
    cols, vals, ptr, hands = [], [], [0], []
    done_games = 0
    step = 0
    t0 = time.time()
    while done_games < n_games:
        lg = agent.logits(torch.from_numpy(env.obs).to(agent.device), torch.from_numpy(env.mask).to(agent.device)).float().cpu()
        if step % every == 0:
            _, recs = split_records(env.get_state())
            for j in range(n):
                me = int(env.seat[j])
                tr = pool.world_hands(recs[j], me, np.zeros(1, np.uint64), oracle=True)
                if not tr.any():
                    continue  # 相手の手札側が空 → 当てるものが無い
                neg = pool.world_hands(recs[j], me, rng.integers(0, 2**63, k_neg, dtype=np.uint64))
                o = env.obs[j]
                nz = np.flatnonzero(o)
                cols.append(nz.astype(np.uint16))
                vals.append(o[nz])
                ptr.append(ptr[-1] + len(nz))
                hands.append(np.concatenate([tr, neg]))
        a = torch.multinomial(torch.softmax(lg, -1), 1, generator=gen).squeeze(-1).numpy()
        env.step(a)
        done_games += int(env.done.sum())
        step += 1
        if log and step % 500 == 0:
            log(f"step {step} games {done_games}/{n_games} samples {len(hands)} {time.time() - t0:.0f}s")
    return dict(obs_cols=np.concatenate(cols), obs_vals=np.concatenate(vals), obs_ptr=np.asarray(ptr, np.int64),
                hands=np.stack(hands), obs_dim=np.int64(env.obs.shape[1]))


def _dense(d: dict, idx: np.ndarray) -> np.ndarray:
    od = int(d["obs_dim"])
    out = np.zeros((len(idx), od), np.uint8)
    for k, i in enumerate(idx):
        a, b = d["obs_ptr"][i], d["obs_ptr"][i + 1]
        out[k, d["obs_cols"][a:b]] = d["obs_vals"][a:b]
    return out


def train_model(d: dict, epochs: int = 4, width: int = 128, lr: float = 3e-4, bs: int = 512, seed: int = 0,
                val_frac: float = 0.1, wd: float = 1e-4, evals_per_epoch: int = 4, log=print) -> tuple[HandModel, dict]:
    """本当の手札（0 番）を当てる softmax の交差エントロピー。検証は後ろの val_frac（記録の後ろ = 後で打った局面。同じ局の前半が
    学習側に入ることがあるので、検証の値は少し甘い）。
    過学習が早い（近い局面が続くため）ので、1 周に evals_per_epoch 回検証し、検証の交差エントロピーが一番低い重みを返す（早期終了）。
    戻り値の指標: 検証の交差エントロピーと、一様（log(1+K)）との差、本当の手札が 1 位になる割合（同点が多いので 1 位は甘い。交差エントロピーで見る）。"""
    torch.manual_seed(seed)
    S = len(d["hands"])
    n_val = max(int(S * val_frac), 1)
    tr_idx, va_idx = np.arange(S - n_val), np.arange(S - n_val, S)
    m = HandModel(int(d["obs_dim"]), width)
    opt = torch.optim.AdamW(m.parameters(), lr=lr, weight_decay=wd)
    hands = torch.from_numpy(d["hands"].astype(np.int64))  # world_hands は uint16（カード ID）
    rng = np.random.default_rng(seed)

    def evaluate(idx):
        m.eval()
        ls, acc = [], []
        with torch.no_grad():
            for i in range(0, len(idx), 2048):
                b = idx[i:i + 2048]
                sc = m.score(m.card_scores(torch.from_numpy(_dense(d, b))), hands[b])
                ls.append(nn.functional.cross_entropy(sc, torch.zeros(len(b), dtype=torch.long), reduction="sum").item())
                acc.append((sc.argmax(-1) == 0).sum().item())
        m.train()
        return sum(ls) / len(idx), sum(acc) / len(idx)

    k1 = hands.shape[1]
    best = (float("inf"), None, 0.0)
    for ep in range(epochs):
        perm = rng.permutation(tr_idx)
        nb = (len(perm) + bs - 1) // bs
        marks = {int(nb * (q + 1) / evals_per_epoch) - 1 for q in range(evals_per_epoch)}
        for bi, i in enumerate(range(0, len(perm), bs)):
            b = perm[i:i + bs]
            sc = m.score(m.card_scores(torch.from_numpy(_dense(d, b))), hands[b])
            loss = nn.functional.cross_entropy(sc, torch.zeros(len(b), dtype=torch.long))
            opt.zero_grad()
            loss.backward()
            opt.step()
            if bi in marks:
                vl, va = evaluate(va_idx)
                if vl < best[0]:
                    best = (vl, {k: v.clone() for k, v in m.state_dict().items()}, va)
                if log:
                    log(f"epoch {ep + 1} batch {bi + 1}/{nb} val CE {vl:.4f} (一様 {math.log(k1):.4f}) 1 位 {va:.3f} best {best[0]:.4f}")
    m.load_state_dict(best[1])
    vl, va = best[0], best[2]
    return m.eval(), dict(val_ce=vl, uniform_ce=math.log(k1), top1=va, uniform_top1=1 / k1, samples=S)


def main(argv=None):
    from train.deck_dist import load_opps_meta
    from train.evaluate import load_agent

    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    c = sub.add_parser("collect")
    c.add_argument("--ckpt", required=True)
    c.add_argument("--gravy", required=True, help="Gravy のリスト（席 0）")
    c.add_argument("--meta", default="data/decks_meta/levia_1207.json")
    c.add_argument("--split", default="train")
    c.add_argument("--games", type=int, default=512)
    c.add_argument("--envs", type=int, default=128)
    c.add_argument("--seed", type=int, default=1)
    c.add_argument("--k-neg", type=int, default=15)
    c.add_argument("--threads", type=int, default=2)
    c.add_argument("--out", required=True)
    t = sub.add_parser("train")
    t.add_argument("--data", required=True, nargs="+")
    t.add_argument("--epochs", type=int, default=4)
    t.add_argument("--width", type=int, default=128)
    t.add_argument("--out", required=True)
    a = ap.parse_args(argv)
    if a.cmd == "collect":
        torch.set_num_threads(2)
        agent = load_agent(a.ckpt)
        lev, _ = load_opps_meta(a.meta, a.split)
        decks = [D.load(a.gravy)] + lev
        c_idx = np.zeros(a.envs, np.int64)
        o_idx = (np.arange(a.envs) % len(lev) + 1).astype(np.int64)
        d = collect(agent, decks, c_idx, o_idx, a.games, a.seed, a.k_neg, threads=a.threads)
        os.makedirs(os.path.dirname(os.path.abspath(a.out)), exist_ok=True)
        np.savez_compressed(a.out, **d)
        print(f"samples {len(d['hands'])} → {a.out}")
    else:
        ds = [dict(np.load(p)) for p in a.data]
        d = ds[0] if len(ds) == 1 else _merge(ds)
        m, met = train_model(d, a.epochs, a.width)
        save(m, a.out)
        print(met)


def _merge(ds: list[dict]) -> dict:
    off = np.cumsum([0] + [len(x["obs_cols"]) for x in ds[:-1]])
    ptr = np.concatenate([ds[0]["obs_ptr"]] + [x["obs_ptr"][1:] + o for x, o in zip(ds[1:], off[1:])])
    return dict(obs_cols=np.concatenate([x["obs_cols"] for x in ds]), obs_vals=np.concatenate([x["obs_vals"] for x in ds]),
                obs_ptr=ptr, hands=np.concatenate([x["hands"] for x in ds]), obs_dim=ds[0]["obs_dim"])


if __name__ == "__main__":
    main()
