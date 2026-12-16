"""今のターンの終わりまでの先読み（決定化した世界での試し打ち）。

根（探索する席 = me が手を選ぶ局面）で、方策の上位 K 手のそれぞれを、相手の見えない札（手札・裏向きのアーセナル・デッキの
知られていない部分）と自分のデッキの知らない部分を `determinize` で引き直した N 個の世界で 1 手打ち、その後は両席とも方策で
「今のターンの持ち主が変わる」まで打つ（相手の番の反応も方策）。葉の値は価値ネット（葉で手番の席から見た値を me から見た値に直す）、
途中で終局したらその結果。本当の隠れ札は読まない（determinize の後の世界だけを見る）。

手 a の評価 q(a) は N 個の世界の平均（全部の手で同じ N 個の世界を使う = 共通の乱数で差の分散を減らす）。
選ぶ手は argmax_a [log π(a) + c_q · q(a)]（Gumbel MuZero の「補った Q」の形。雑音なし。c_q が大きいほど先読み寄り）。

方策が迷っていない局面（確率 p_min 以上の手が 1 つだけ）では探索しない。
"""
from __future__ import annotations

import time
from dataclasses import dataclass, field

import numpy as np
import torch

from train.envs import _import_gravy_py

HDR = 24  # save_state の先頭（n, 状態のバイト数, base_seed）
REC_EXTRA = 12  # 局ごとの ep_count (u64) と cur_len (i32)


def _layout_offset(name: str) -> int:
    g = _import_gravy_py()
    off = 0
    for n, size, _ in g.gravy_obs_layout():
        if n == name:
            return off
        off += size
    raise KeyError(name)


@dataclass
class SearchConfig:
    k: int = 6  # 試す手の数（方策の上位）
    n: int = 8  # 世界の数（手ごとに同じ世界）
    p_min: float = 0.01  # 候補に入れる確率の下限（上位 1 手は必ず入る）。0.03 → 0.01 と c_q 25 → 100 で h2h 54.7 ± 1.2%（train）、52.7 ± 1.1%（holdout）、12-16
    c_q: float = 100.0  # log π に足す q の重み（q は −1..1）。6 → 57%、25 → 68%（対 温度 0、12-15）、100 は上の行
    rollout_greedy: bool = False  # 試し打ちの中の手: False = 方策の分布から引く（温度 1）、True = 最大確率
    max_steps: int = 200  # 1 本の試し打ちの手の上限（超えたら葉として価値ネット）
    seed: int = 0
    # 以下は lookahead/pool.py の PoolSearcher だけが使う（TurnSearcher は見ない。既定で今までと同じ）
    rollout_greedy_me: bool = False  # 試し打ちの中で根の me の席の手だけ最大確率（相手は rollout_greedy に従う）
    n_extra: int = 0  # 僅差の根に足す世界の数（0 = 足さない）
    z_extend: float = 0.0  # 1 位と 2 位の点差 < z_extend·c_q·SE なら n_extra 世界を足す（SE は世界ごとの q の差から）
    z_gate: float = 0.0  # 方策の 1 位と違う手に替えるのは、点差 > z_gate·c_q·SE のときだけ（0 = 関門なし）
    turns: int = 1  # 葉にするまでに越える手番の替わり（1 = 今のターンの終わり、2 = その次のターンの終わりまで。PoolSearcher だけ）。max_steps も turns 倍
    hand_m: int = 0  # 手札の推理: 一様な世界を hand_m 個作り、手札モデルの重みで n 個を選び直す（0 = しない。PoolSearcher.hand_model が要る）


@dataclass
class SearchStats:
    searches: int = 0
    skipped: int = 0  # 迷っていないので探索しなかった
    changed: int = 0  # 方策の最大確率の手と違う手を選んだ
    rollout_steps: int = 0  # 試し打ちの step 呼び出しの合計（バッチ 1 回 = 1）
    lane_steps: int = 0  # 試し打ちの手の合計（局 × 手）
    leaves_value: int = 0
    leaves_terminal: int = 0
    leaves_cap: int = 0
    extended: int = 0  # 僅差で世界を足した根（PoolSearcher の n_extra）
    gated: int = 0  # 関門で方策の 1 位に戻した根（PoolSearcher の z_gate）
    hand_resampled: int = 0  # 手札の推理で世界を選び直した根（PoolSearcher の hand_m）
    sec: float = 0.0
    depth_hist: list = field(default_factory=list)  # 試し打ち 1 本の手の数

    def as_dict(self) -> dict:
        d = {k: v for k, v in self.__dict__.items() if k != "depth_hist"}
        if self.depth_hist:
            h = np.asarray(self.depth_hist)
            d["depth_mean"] = float(h.mean())
            d["depth_p90"] = float(np.percentile(h, 90))
        return d


class TurnSearcher:
    """局の状態のバイト列を受け取り、手を選ぶ。複数の根をまとめて 1 つのバッチで試し打ちする。"""

    def __init__(self, agent, cfg: SearchConfig, cap_kw: dict, deck_pool: list[str], threads: int = 1):
        self.g = _import_gravy_py()
        self.agent = agent
        self.cfg = cfg
        self.cap_kw = cap_kw
        self.pool = deck_pool
        self.threads = threads
        self.Cls = self.g.GravyVecEnv
        self.off_my_turn = _layout_offset("my_turn")
        self._envs: dict[int, object] = {}
        self.det = self._env(1)
        self.stats = SearchStats()
        self.rng = np.random.default_rng(cfg.seed)
        self.gen = torch.Generator().manual_seed(cfg.seed)
        self._rcall = 0

    # ---- 作業用の VecEnv ----
    def _env(self, n: int):
        """n 局以上の作業用 VecEnv（大きさは 2 の冪に丸めて使い回す。余りの局は数えない）。"""
        if n > 1:
            n = 1 << (n - 1).bit_length()
        if n not in self._envs:
            from train.envs import cap_env_kwargs

            kw = {k: v for k, v in cap_env_kwargs(self.cap_kw).items() if v is not None}
            e = self.Cls(n, self.threads, 0, **kw)
            e.set_deck_pool(-1, self.pool)  # 試し打ちの中で終局して reset されたときのため（その後の手は数えない）
            e.reset()
            self._envs[n] = e
        return self._envs[n]

    def _blob(self, recs: list[bytes], base_seed: bytes) -> bytes:
        sz = len(recs[0]) - REC_EXTRA
        return np.uint64(len(recs)).tobytes() + np.uint64(sz).tobytes() + base_seed + b"".join(recs)

    def _determinize(self, rec: bytes, base_seed: bytes, viewer: int, seed: int) -> bytes:
        self.det.set_state(self._blob([rec], base_seed))
        self.det.determinize(0, viewer, seed)
        return self.det.get_state()[HDR:]

    # ---- 方策 ----
    @torch.inference_mode()
    def _logits(self, obs: np.ndarray, mask: np.ndarray) -> torch.Tensor:
        return self.agent.logits(torch.from_numpy(obs), torch.from_numpy(mask)).float()

    @torch.inference_mode()
    def _value(self, obs: np.ndarray, cobs: np.ndarray) -> np.ndarray:
        return self.agent.value(torch.from_numpy(obs), torch.from_numpy(cobs)).float().numpy()

    def _sample(self, lg: torch.Tensor) -> np.ndarray:
        if self.cfg.rollout_greedy:
            return lg.argmax(-1).numpy()
        # train.model.sample_masked と同じ逆累積分布（1 行に乱数 1 個）。torch.multinomial より速い（プロファイルで 38% → 小）。
        # 乱数は自分の Generator から引くので種で再現できる。塞いだ行動は確率 0 で累積が平らなので u > 0 なら選ばれない。
        c = torch.softmax(lg, -1).cumsum(-1)
        u = torch.rand(c.shape[0], 1, generator=self.gen, dtype=c.dtype).clamp_(min=1e-7) * c[:, -1:]
        return torch.searchsorted(c, u).squeeze(-1).clamp_(max=lg.shape[-1] - 1).numpy()

    # ---- 探索 ----
    def candidates(self, logits_row: torch.Tensor) -> np.ndarray:
        p = torch.softmax(logits_row.detach(), -1).numpy()
        order = np.argsort(-p)[: self.cfg.k]
        keep = [order[0]] + [a for a in order[1:] if p[a] >= self.cfg.p_min and p[a] > 0.0]  # 非合法（p = 0）は入れない
        return np.asarray(keep, dtype=np.int64)

    def choose(self, roots: list[dict]) -> list[int]:
        """roots: [{rec, base_seed, me, my_turn, logits (A,), }]。各根の選んだ手を返す。迷っていない根は最大確率の手。"""
        t0 = time.time()
        cfg = self.cfg
        out = [0] * len(roots)
        lanes = []  # (根, 候補の番号, 世界) ごとの記録
        meta = []
        cand_list = []
        for r_i, r in enumerate(roots):
            cands = self.candidates(r["logits"])
            cand_list.append(cands)
            if len(cands) < 2:
                out[r_i] = int(cands[0])
                self.stats.skipped += 1
                continue
            self.stats.searches += 1
            worlds = [self._determinize(r["rec"], r["base_seed"], r["me"], int(self.rng.integers(1 << 62))) for _ in range(cfg.n)]
            for c_i, a in enumerate(cands):
                for w in range(cfg.n):
                    lanes.append(worlds[w])
                    meta.append((r_i, c_i, int(a)))
        if lanes:
            vals = self._rollout(lanes, meta, roots)
            mr = np.array([m[0] for m in meta])
            mc = np.array([m[1] for m in meta])
            for r_i, r in enumerate(roots):
                cands = cand_list[r_i]
                if len(cands) < 2:
                    continue
                q = np.zeros(len(cands))
                for c_i in range(len(cands)):
                    q[c_i] = vals[(mr == r_i) & (mc == c_i)].mean()
                logp = torch.log_softmax(r["logits"].detach(), -1).numpy()[cands]
                best = int(np.argmax(logp + cfg.c_q * q))
                out[r_i] = int(cands[best])
                if best != 0:
                    self.stats.changed += 1
                r["q"] = q
                r["cands"] = cands
        self.stats.sec += time.time() - t0
        return out

    def _rollout(self, lanes: list[bytes], meta: list[tuple], roots: list[dict]) -> np.ndarray:
        cfg = self.cfg
        L0 = len(lanes)
        env = self._env(L0)
        L = env.n_envs
        lanes = lanes + [lanes[0]] * (L - L0)  # 余りの局は最初の道の写し（結果は捨てる）
        meta = meta + [meta[0]] * (L - L0)
        env.set_state(self._blob(lanes, roots[0]["base_seed"]))
        me = np.array([roots[m[0]]["me"] for m in meta], dtype=np.int64)
        owner = np.array([roots[m[0]]["me"] if roots[m[0]]["my_turn"] else 1 - roots[m[0]]["me"] for m in meta], dtype=np.int64)
        acts = np.array([m[2] for m in meta], dtype=np.int64)
        vals = np.zeros(L)
        active = np.zeros(L, dtype=bool)
        active[:L0] = True
        depth = np.zeros(L, dtype=np.int64)
        rnd = np.zeros(L, dtype=np.int64)
        step = 0
        while True:
            env.step(acts)
            step += 1
            depth += active
            self.stats.rollout_steps += 1
            self.stats.lane_steps += int(active.sum())
            done = env.done.astype(bool) & active
            if done.any():
                res = env.result.astype(np.float64)
                v = np.where(me == 0, res, -res)
                vals[done] = v[done]
                active &= ~done
                self.stats.leaves_terminal += int(done.sum())
            seat = env.seat.astype(np.int64)
            mt = env.obs[:, self.off_my_turn]
            leaf = active & (mt == 1) & (seat != owner)
            capped = active & ~leaf & (step >= cfg.max_steps)
            ev = leaf | capped
            if ev.any():
                idx = np.flatnonzero(ev)
                v = self._value(env.obs[idx], env.cobs[idx])
                v = np.where(seat[idx] == me[idx], v, -v)
                vals[idx] = v
                active[idx] = False
                self.stats.leaves_value += int(leaf.sum())
                self.stats.leaves_cap += int(capped.sum())
            if not active.any():
                break
            self._rcall += 1
            env.random_actions(rnd, cfg.seed * 1_000_003 + self._rcall)
            acts = rnd.copy()
            idx = np.flatnonzero(active)
            lg = self._logits(env.obs[idx], env.mask[idx])
            acts[idx] = self._sample(lg)
        self.stats.depth_hist.extend(depth[:L0].tolist())
        return vals[:L0]


def split_records(blob: bytes) -> tuple[bytes, list[bytes]]:
    """save_state のバイト列 → (base_seed, 局ごとの記録)。"""
    n = int(np.frombuffer(blob[0:8], np.uint64)[0])
    sz = int(np.frombuffer(blob[8:16], np.uint64)[0])
    rs = REC_EXTRA + sz
    return blob[16:24], [blob[HDR + i * rs: HDR + (i + 1) * rs] for i in range(n)]
