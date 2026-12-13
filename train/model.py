"""方策と価値の MLP（トークン列・Transformer なし）。

- 入力は u8 の観測。デバイス上で float にして係数を掛ける（固定の正規化。学習で変わらない）。係数は `scale`（次元ごと。
  gravy は obs_layout の 1/最大値）があればそれ、無ければ一律 `obs_scale`。
- 方策は観測だけを見て N_ACTIONS 個の logits を出し、非合法な行動は MASK_VALUE で塞ぐ。
- 価値（critic）は 観測＋critic 用の追加（相手の手札など隠れ情報）を見る別の MLP。値は「手番の席から見た勝敗の期待値」（-1..1）。
- AMP（autocast）と torch.compile は `Agent` の引数で切り替える。
"""
from __future__ import annotations

import contextlib

import torch
import torch.nn as nn
import torch.nn.functional as F

MASK_VALUE = -1e9


def mlp(inp: int, width: int, depth: int, out: int, out_gain: float = 1.0) -> nn.Sequential:
    layers: list[nn.Module] = []
    d = inp
    for _ in range(depth):
        lin = nn.Linear(d, width)
        nn.init.orthogonal_(lin.weight, gain=2**0.5)
        nn.init.zeros_(lin.bias)
        layers += [lin, nn.ReLU()]
        d = width
    last = nn.Linear(d, out)
    nn.init.orthogonal_(last.weight, gain=out_gain)
    nn.init.zeros_(last.bias)
    layers.append(last)
    return nn.Sequential(*layers)


class PolicyValue(nn.Module):
    def __init__(
        self,
        obs_dim: int,
        cobs_dim: int,
        n_actions: int,
        width: int = 256,
        depth: int = 2,
        v_width: int | None = None,
        v_depth: int | None = None,
        obs_scale: float = 0.125,
        scale: list | None = None,
        obs_version: int | None = None,
    ):
        super().__init__()
        self.obs_dim, self.cobs_dim, self.n_actions = obs_dim, cobs_dim, n_actions
        self.config = dict(
            obs_dim=obs_dim, cobs_dim=cobs_dim, n_actions=n_actions, width=width, depth=depth,
            v_width=v_width, v_depth=v_depth, obs_scale=obs_scale, scale=scale, obs_version=obs_version,
        )
        if scale is not None:
            if len(scale) != obs_dim + cobs_dim:
                raise ValueError(f"scale の長さ {len(scale)} != obs_dim + cobs_dim {obs_dim + cobs_dim}")
            sc = torch.tensor(scale, dtype=torch.float32)
        else:
            sc = torch.full((obs_dim + cobs_dim,), float(obs_scale))
        self.register_buffer("scale", sc, persistent=True)
        self.pi = mlp(obs_dim, width, depth, n_actions, out_gain=0.01)
        self.v = mlp(obs_dim + cobs_dim, v_width or width, v_depth or depth, 1, out_gain=1.0)

    def logits(self, obs: torch.Tensor, mask: torch.Tensor) -> torch.Tensor:
        """obs: (B, OBS) u8、mask: (B, A) u8/bool → マスク済みの logits（float32）。"""
        x = obs.float() * self.scale[: self.obs_dim]
        lg = self.pi(x).float()
        return lg.masked_fill(mask == 0, MASK_VALUE)

    def value(self, obs: torch.Tensor, cobs: torch.Tensor) -> torch.Tensor:
        x = torch.cat([obs, cobs], dim=-1).float() * self.scale
        return torch.tanh(self.v(x).float().squeeze(-1))


def sample_masked(logits: torch.Tensor, greedy: bool = False):
    """マスク済み logits から行動を選ぶ。戻り値は (行動 int64, その log 確率)。

    逆累積分布で 1 行に乱数 1 個（Gumbel-max は行動の数だけ乱数と log が要り、行動 400 で約 3 倍遅い）。
    塞いだ行動は確率 0 なので累積が平らになり、u > 0 なら選ばれない。
    """
    logp_all = F.log_softmax(logits, dim=-1)
    if greedy:
        a = logits.argmax(-1)
    else:
        # logp_all.exp() は -1e9 の所で遅い経路に入る（CPU で約 20 倍遅い）ので softmax を別に取る
        c = F.softmax(logits, dim=-1).cumsum(-1)
        u = torch.rand(c.shape[0], 1, device=c.device, dtype=c.dtype).clamp_(min=1e-7) * c[:, -1:]
        a = torch.searchsorted(c, u).squeeze(-1).clamp_(max=logits.shape[-1] - 1)
    return a, logp_all.gather(-1, a[:, None]).squeeze(-1)


def masked_entropy(logits: torch.Tensor) -> torch.Tensor:
    logp = F.log_softmax(logits, dim=-1)
    p = F.softmax(logits, dim=-1)  # logp.exp() は塞いだ所（-1e9）で遅い
    return -(p * logp).sum(-1)


class Agent:
    """ネット＋推論の設定（デバイス、AMP、compile）をまとめたもの。"""

    def __init__(self, net: PolicyValue, device: str | torch.device = "cpu", amp: bool = False, compile: bool = False):
        self.net = net.to(device)
        self.device = torch.device(device)
        self.amp = amp
        self._logits = net.logits
        self._value = net.value
        if compile:
            self._logits = torch.compile(net.logits, dynamic=True)
            self._value = torch.compile(net.value, dynamic=True)

    def autocast(self):
        if not self.amp:
            return contextlib.nullcontext()
        # bf16 なら GradScaler が要らない（CPU と Ampere 以降の GPU）。
        return torch.autocast(self.device.type, dtype=torch.bfloat16)

    def logits(self, obs, mask):
        with self.autocast():
            return self._logits(obs, mask)

    def value(self, obs, cobs):
        with self.autocast():
            return self._value(obs, cobs)

    @torch.inference_mode()
    def act(self, obs: torch.Tensor, mask: torch.Tensor, greedy: bool = False):
        return sample_masked(self.logits(obs, mask), greedy)


def build_net(obs_dim, cobs_dim, n_actions, **kw) -> PolicyValue:
    return PolicyValue(obs_dim, cobs_dim, n_actions, **kw)


def net_from_config(cfg: dict) -> PolicyValue:
    return PolicyValue(**cfg)
