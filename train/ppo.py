"""2 席の自己対戦 PPO: ロールアウトの収集と更新。

- ロールアウトはデバイス上の確保済みテンソル（[T, N, …]、観測は u8 のまま）に溜める。
- 価値はロールアウトの後に [T·N] をまとめて 1 回で計算する（収集中の方策・価値は変わらないので同じ値）。
- 局ごとの Python ループは無い（時間方向の T 回と、ミニバッチの回数だけ）。
"""
from __future__ import annotations

import time
from dataclasses import asdict, dataclass

import numpy as np
import torch

from .gae import censored_mask, two_seat_gae
from .model import Agent, masked_entropy


@dataclass
class PPOConfig:
    n_steps: int = 64  # T（1 反復で各局を何手進めるか）
    gamma: float = 1.0
    lam: float = 0.95
    epochs: int = 2
    minibatch: int = 32768
    clip: float = 0.2
    ent_coef: float = 0.01
    vf_coef: float = 0.5
    lr: float = 3e-4
    max_grad_norm: float = 1.0
    adam_eps: float = 1e-5
    value_chunk: int = 65536  # ロールアウト後の価値計算の 1 回の大きさ
    draw_value: float = 0.0  # 引き分け（打ち切りを含む）の局で両席が受ける報酬。0 = 零和。−1/3 = 大会の勝ち点と同じ重み

    def to_dict(self):
        return asdict(self)


class RolloutBuffer:
    def __init__(self, T: int, N: int, obs_dim: int, cobs_dim: int, n_actions: int, device):
        dev = torch.device(device)
        self.T, self.N, self.device = T, N, dev
        u8 = torch.uint8
        self.obs = torch.zeros(T, N, obs_dim, dtype=u8, device=dev)
        self.cobs = torch.zeros(T, N, cobs_dim, dtype=u8, device=dev)
        self.mask = torch.zeros(T, N, n_actions, dtype=u8, device=dev)
        self.act = torch.zeros(T, N, dtype=torch.int64, device=dev)
        self.logp = torch.zeros(T, N, dtype=torch.float32, device=dev)
        self.seat = torch.zeros(T, N, dtype=u8, device=dev)
        self.done = torch.zeros(T, N, dtype=u8, device=dev)
        self.result = torch.zeros(T, N, dtype=torch.int8, device=dev)
        self.learn = torch.ones(T, N, dtype=torch.bool, device=dev)
        self.value = torch.zeros(T, N, dtype=torch.float32, device=dev)
        self.last_obs = torch.zeros(N, obs_dim, dtype=u8, device=dev)
        self.last_cobs = torch.zeros(N, cobs_dim, dtype=u8, device=dev)
        self.last_seat = torch.zeros(N, dtype=u8, device=dev)
        self.last_value = torch.zeros(N, dtype=torch.float32, device=dev)


class EnvViews:
    """VecEnv の numpy バッファを torch から見る（CPU ではコピーなしの共有）。"""

    def __init__(self, env):
        self.obs = torch.from_numpy(env.obs)
        self.cobs = torch.from_numpy(env.cobs)
        self.mask = torch.from_numpy(env.mask)
        self.seat = torch.from_numpy(env.seat)
        self.done = torch.from_numpy(env.done)
        self.result = torch.from_numpy(env.result)
        self.ep_len = torch.from_numpy(env.ep_len)


class Collector:
    """VecEnv を T 手進めてロールアウトを溜める。league があれば一部の局の片方の席を過去の自分が指す。"""

    def __init__(self, env, agent: Agent, buf: RolloutBuffer, league=None):
        self.env, self.agent, self.buf, self.league = env, agent, buf, league
        self.v = EnvViews(env)
        dev = buf.device
        self.pin = dev.type == "cuda"
        self.actions_np = np.zeros(env.n_envs, dtype=np.int64)

    def _to_dev(self, x: torch.Tensor, out: torch.Tensor):
        out.copy_(x, non_blocking=self.pin)

    @torch.inference_mode()
    def collect(self) -> dict:
        b, v, env = self.buf, self.v, self.env
        lg = self.league
        use_opp = lg is not None and lg.active
        L = lg.n_league if use_opp else 0
        t_env = t_inf = 0.0
        n_done = 0
        ep_lens = []
        stats_res = []  # league の局の 学習側から見た結果
        sp_res = []  # 自己対戦の局の 席 0 から見た結果
        ep_sum = 0  # 終わった局の判断の数の合計（ep_len は終わっていない局で 0）
        turns_sum = 0
        has_turns = hasattr(env, "last_turns")
        has_deck = hasattr(env, "deck_id")
        deck_rows, deck_res = [], []
        tr0 = int(env.truncated_counts().sum()) if hasattr(env, "truncated_counts") else 0
        for t in range(b.T):
            t0 = time.perf_counter()
            self._to_dev(v.obs, b.obs[t])
            self._to_dev(v.cobs, b.cobs[t])
            self._to_dev(v.mask, b.mask[t])
            self._to_dev(v.seat, b.seat[t])
            a, logp = self.agent.act(b.obs[t], b.mask[t])
            if use_opp:
                opp_turn = b.seat[t, :L] == lg.opp_seat
                a_o, _ = lg.agent.act(b.obs[t, :L], b.mask[t, :L])
                a[:L] = torch.where(opp_turn, a_o, a[:L])
                b.learn[t, :L] = ~opp_turn
                b.learn[t, L:] = True
            else:
                b.learn[t] = True
            b.act[t] = a
            b.logp[t] = logp
            self.actions_np[:] = a.cpu().numpy()
            t1 = time.perf_counter()
            env.step(self.actions_np)
            t2 = time.perf_counter()
            if bool(v.done.any()):
                ep_sum += int(v.ep_len.sum())
                if has_turns:
                    turns_sum += int((torch.from_numpy(env.last_turns()).long() * v.done.long()).sum())
                if has_deck:
                    dd = env.done.astype(bool)
                    deck_rows.append(env.deck_id[dd].copy())
                    deck_res.append(env.result[dd].copy())
            self._to_dev(v.done, b.done[t])
            self._to_dev(v.result, b.result[t])
            t_inf += t1 - t0
            t_env += t2 - t1
        # 統計（ベクトル演算で、ロールアウトの後に 1 回）
        t0 = time.perf_counter()
        self._to_dev(v.obs, b.last_obs)
        self._to_dev(v.cobs, b.last_cobs)
        self._to_dev(v.seat, b.last_seat)
        d = b.done.bool()
        n_done = int(d.sum())
        res = b.result.float()
        if use_opp:
            # 学習側の席 = 1 - opp_seat。学習側が席 0（opp_seat=1）なら席 0 から見た結果をそのまま使う。
            learner_sign = torch.where(lg.opp_seat == 1, 1.0, -1.0)
            lres = res[:, :L] * learner_sign[None]
            dl = d[:, :L]
            league_games = int(dl.sum())
            league_score = float(((lres[dl] + 1) / 2).sum()) if league_games else 0.0
        else:
            league_games, league_score = 0, 0.0
        first_seat = float(((res[d] + 1) / 2).mean()) if n_done else float("nan")
        draws = int((res[d] == 0).sum())
        tr1 = int(env.truncated_counts().sum()) if hasattr(env, "truncated_counts") else 0
        t_stat = time.perf_counter() - t0
        return dict(
            t_env=t_env, t_inf=t_inf, t_stat=t_stat, games=n_done, steps=b.T * b.N,
            league_games=league_games, league_score=league_score, seat0_score=first_seat,
            avg_ep_len=(ep_sum / n_done) if n_done else None, avg_turns=(turns_sum / n_done) if n_done else None,
            draws=draws, truncated=tr1 - tr0,
            deck_id=np.concatenate(deck_rows) if deck_rows else np.zeros((0, 2), np.int32),
            deck_res=np.concatenate(deck_res) if deck_res else np.zeros(0, np.int8),
        )

    @torch.inference_mode()
    def compute_values(self):
        b, ag = self.buf, self.agent
        T, N = b.T, b.N
        o = b.obs.view(T * N, -1)
        c = b.cobs.view(T * N, -1)
        out = b.value.view(T * N)
        ch = 65536
        for i in range(0, T * N, ch):
            out[i : i + ch] = ag.value(o[i : i + ch], c[i : i + ch]).float()
        b.last_value[:] = ag.value(b.last_obs, b.last_cobs).float()


def compute_advantages(buf: RolloutBuffer, cfg: PPOConfig):
    adv = two_seat_gae(buf.seat, buf.value, buf.done, buf.result, buf.last_seat, buf.last_value, cfg.gamma, cfg.lam,
                       draw_value=cfg.draw_value)
    if cfg.draw_value != 0.0:
        # 零和でないとき: 次の価値が分からない判断（gae.censored_mask）は A = 0 なので学習に使わない。
        # buf.learn は Collector がロールアウトごとに全部書き直すので、ここで落としても次の反復には残らない。
        buf.learn &= ~censored_mask(buf.seat, buf.done, buf.last_seat)
    ret = adv + buf.value
    return adv, ret


def _masked_var(x: torch.Tensor, m: torch.Tensor, n: torch.Tensor) -> torch.Tensor:
    """m が真の要素の不偏分散（n = m の数。同期しないようにテンソルのまま返す）。"""
    mean = (x * m).sum() / n.clamp_min(1)
    return ((x - mean).pow(2) * m).sum() / (n - 1).clamp_min(1)


def _explained_variance(target: torch.Tensor, pred: torch.Tensor, m: torch.Tensor) -> list:
    """1 − Var(target − pred) / Var(target)（m が真の要素で）を計算するための [n, Var(target), Var(target − pred)]。"""
    mf = m.float()
    n = mf.sum()
    return [n, _masked_var(target, mf, n), _masked_var(target - pred, mf, n)]


def _ev_value(n: float, vt: float, vr: float) -> float | None:
    """1 = 完全に当たる、0 = 平均を言うのと同じ、負 = 平均より悪い。サンプルが 2 未満か target の分散が 0 なら None
    （log.jsonl を厳密な JSON に保つため nan にしない）。"""
    if n < 2 or not vt > 0:
        return None
    return 1.0 - vr / vt


@torch.no_grad()
def value_diagnostics(buf: RolloutBuffer, ret: torch.Tensor, cfg: PPOConfig) -> dict:
    """critic の当たり具合（ログ専用。学習には使わない。buf も乱数も変えない）。compute_advantages の後・更新の前に呼ぶ。
    どちらも更新前の V（buf.value）と、学習に使うサンプル（learn=True）で測る。GPU との同期は 1 回。

    - ev_ret: 価値の目標（GAE の収益 R = A + V）に対する explained variance。R は V 自身を含むので甘めに出る。
    - ev_outcome: その判断の席から見た実際の終局の結果（勝ち +1・負け −1・引き分け draw_value）に対する値。
      結果が分かるのは、このロールアウトの中で局が終わった判断だけ（γ=1・λ=1 の GAE は打ち切り値を使わずに終局の結果になる）。
      その割合を outcome_frac に出す。窓の中で終わる判断は局の終盤（当てやすい局面）に偏るので、局全体の値より高めに出る。"""
    learn = buf.learn.view(-1)
    v = buf.value.view(-1)
    a1 = two_seat_gae(buf.seat, buf.value, buf.done, buf.result, buf.last_seat, buf.last_value, 1.0, 1.0,
                      draw_value=cfg.draw_value)
    outcome = (a1 + buf.value).view(-1)
    ended = (buf.done.long().flip(0).cumsum(0).flip(0) > 0).view(-1)  # 時刻 t 以降（t を含む）に、この窓の中で局が終わる
    st = torch.stack(_explained_variance(ret.view(-1), v, learn) + _explained_variance(outcome, v, learn & ended))
    n_r, vt_r, vr_r, n_o, vt_o, vr_o = st.tolist()
    return dict(ev_ret=_ev_value(n_r, vt_r, vr_r), ev_outcome=_ev_value(n_o, vt_o, vr_o), outcome_frac=n_o / max(n_r, 1.0))


def ppo_update(agent: Agent, opt: torch.optim.Optimizer, buf: RolloutBuffer, adv, ret, cfg: PPOConfig) -> dict:
    """学習に使うサンプル（learn=True）だけで、全体で正規化した優位を使って cfg.epochs 回更新する。"""
    net = agent.net
    T, N = buf.T, buf.N
    idx_all = buf.learn.view(-1).nonzero().squeeze(-1)
    M = idx_all.numel()
    obs = buf.obs.view(T * N, -1)
    cobs = buf.cobs.view(T * N, -1)
    mask = buf.mask.view(T * N, -1)
    act = buf.act.view(-1)
    old_logp = buf.logp.view(-1)
    A = adv.view(-1)
    R = ret.view(-1)
    a_sel = A[idx_all]
    mean, std = a_sel.mean(), a_sel.std().clamp_min(1e-8)
    An = (A - mean) / std
    sums = torch.zeros(6, device=buf.device)  # pg, v, ent, kl, clipfrac, 回数
    for _ in range(cfg.epochs):
        perm = idx_all[torch.randperm(M, device=buf.device)]
        for i in range(0, M, cfg.minibatch):
            mb = perm[i : i + cfg.minibatch]
            logits = agent.logits(obs[mb], mask[mb])
            value = agent.value(obs[mb], cobs[mb]).float()
            logp_all = torch.log_softmax(logits, -1)
            logp = logp_all.gather(-1, act[mb][:, None]).squeeze(-1)
            ratio = (logp - old_logp[mb]).exp()
            adv_mb = An[mb]
            pg = -torch.min(ratio * adv_mb, ratio.clamp(1 - cfg.clip, 1 + cfg.clip) * adv_mb).mean()
            vl = 0.5 * (value - R[mb]).pow(2).mean()
            ent = masked_entropy(logits).mean()
            loss = pg + cfg.vf_coef * vl - cfg.ent_coef * ent
            opt.zero_grad(set_to_none=True)
            loss.backward()
            if cfg.max_grad_norm > 0:
                torch.nn.utils.clip_grad_norm_(net.parameters(), cfg.max_grad_norm)
            opt.step()
            with torch.no_grad():
                lr_ = logp - old_logp[mb]
                kl = ((lr_.exp() - 1) - lr_).mean()
                cf = ((ratio - 1).abs() > cfg.clip).float().mean()
                sums += torch.stack([pg.detach(), vl.detach(), ent.detach(), kl, cf, torch.ones((), device=buf.device)])
    s = (sums[:5] / sums[5].clamp_min(1)).tolist()
    return dict(loss_pg=s[0], loss_v=s[1], entropy=s[2], kl=s[3], clipfrac=s[4], samples=M, adv_std=float(std))


def make_optimizer(agent: Agent, cfg: PPOConfig):
    return torch.optim.Adam(agent.net.parameters(), lr=cfg.lr, eps=cfg.adam_eps)
