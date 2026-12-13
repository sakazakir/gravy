"""過去の自分のプール（リーグ）。

- 環境の先頭 `n_league` 局（全体の `frac`、偶数に丸める）で、片方の席（局の番号の偶奇で席 0/1 を交互）を過去の自分にする。
- 反復ごとにプールから 1 つ選んで相手のネットに読み込み、その反復の間は固定（推論は該当する局だけまとめて 1 回）。
  局の途中で相手が入れ替わることがある（反復の切れ目）。報酬が終局だけなので害は小さいと見ている（推測）。
- 相手の席のサンプルは学習に使わない（Collector が learn=False にする）。学習側の GAE は相手の手を環境の遷移として扱う。
- プールは `snapshot_every` 反復ごとに今の方策を写して足し、`max_size` を超えたら古いものから捨てる。
"""
from __future__ import annotations

import copy

import numpy as np
import torch

from .model import Agent, net_from_config


class League:
    def __init__(self, n_envs: int, frac: float, net_config: dict, device, max_size: int = 16,
                 snapshot_every: int = 10, seed: int = 0, amp: bool = False):
        n = int(round(frac * n_envs))
        self.n_league = min(n - n % 2, n_envs)
        self.device = torch.device(device)
        self.opp_seat = (torch.arange(self.n_league, device=self.device) % 2).to(torch.uint8)
        self.max_size, self.snapshot_every = max_size, snapshot_every
        self.pool: list[dict] = []  # {"iter": int, "state": state_dict(cpu)}
        self.rng = np.random.default_rng(seed)
        self.agent = Agent(net_from_config(net_config), self.device, amp=amp)
        self.agent.net.eval()
        self.current_iter: int | None = None

    @property
    def active(self) -> bool:
        return self.n_league > 0 and self.current_iter is not None

    def maybe_snapshot(self, it: int, net: torch.nn.Module):
        if self.n_league == 0 or self.snapshot_every <= 0 or it % self.snapshot_every != 0:
            return
        st = {k: v.detach().cpu().clone() for k, v in net.state_dict().items()}
        self.pool.append({"iter": it, "state": st})
        if len(self.pool) > self.max_size:
            self.pool.pop(0)

    def pick_opponent(self):
        """この反復の相手を選んで読み込む（プールが空なら league の局も自己対戦）。"""
        if self.n_league == 0 or not self.pool:
            self.current_iter = None
            return None
        e = self.pool[int(self.rng.integers(len(self.pool)))]
        self.agent.net.load_state_dict(e["state"])
        self.current_iter = e["iter"]
        return e["iter"]

    def state_dict(self) -> dict:
        return {"pool": self.pool, "rng": copy.deepcopy(self.rng.bit_generator.state), "current_iter": self.current_iter}

    def load_state_dict(self, d: dict):
        self.pool = d["pool"]
        self.rng.bit_generator.state = d["rng"]
        self.current_iter = d.get("current_iter")
