"""試し打ちの道の溜まり（RolloutPool）の参照実装（Python + 既存の GravyVecEnv）。

Rust の `gravy_py.RolloutPool` と同じ口（指示書の「固定する API」）を持ち、意味は lookahead/turn.py の `_rollout` と同じ:
根ごとに n_worlds 個の決定化した世界を作り（全候補で同じ世界）、(候補 c, 世界 w) の道を待ち行列へ入れる。道は最初の手 = 候補、
その後は呼び出し側の方策（pump の引数）で進め、
- 終局 → env の結果を me から見た値（±1/0）
- 1 手打った後、手番の持ち主 owner と違う席が my_turn=1 で判断する局面（葉）→ 価値の行を出す
- 手の数 ≥ max_steps → 価値の行を出す
で終わる。終わった道の枠には、次の pump で待ち行列から次の道を詰める（詰め替え）。速さは問わない（確かめ・比べる用）。

pump 1 回 = 枠の全部の道を 1 手進める（空いた枠は行動 −1 で進めない）。
"""
from __future__ import annotations

from collections import deque

import numpy as np

from train.envs import _import_gravy_py

from .turn import HDR, REC_EXTRA

M64 = (1 << 64) - 1


def splitmix64(x: int) -> int:
    """64 ビットの整数ハッシュ（engine の splitmix64 と同じ式）。"""
    x = (x + 0x9E3779B97F4A7C15) & M64
    x = ((x ^ (x >> 30)) * 0xBF58476D1CE4E5B9) & M64
    x = ((x ^ (x >> 27)) * 0x94D049BB133111EB) & M64
    return x ^ (x >> 31)


def root_mix(pool_seed: int, root_seed: int) -> int:
    """プールの種と submit の seed → 根の種 rs（pyenv/src/pool.rs の root_mix と同じ式）。"""
    return splitmix64((pool_seed & M64) ^ splitmix64((root_seed & M64) ^ 0x726F6F7400000001))


def world_seed(rs: int, w: int) -> int:
    """根の種 rs と世界の番号 → determinize の種（pool.rs の world_seed と同じ）。"""
    return splitmix64(rs ^ splitmix64(0x776F726C64000000 ^ w))


def pol_key(rs: int, w: int, k: int) -> int:
    """方策の行の抽選の種 = H(rs, 世界 w, その道の k 回目の判断)（pool.rs の pol_key と同じ）。候補 c は入れない
    （同じ世界の道は k 回目で同じ雑音 = 共通乱数）。rust と ref は同じ seed なら同じ世界・同じ雑音になる。"""
    return splitmix64(splitmix64(((rs + 0x6B65790000000000) & M64) ^ splitmix64(w)) ^ k)


class _Root:
    __slots__ = ("rid", "me", "owner", "K", "N", "max_steps", "v", "left")

    def __init__(self, rid, me, owner, K, N, max_steps):
        self.rid, self.me, self.owner, self.K, self.N, self.max_steps = rid, me, owner, K, N, max_steps
        self.v = np.zeros(K * N, np.float32)  # c 主、w 従
        self.left = K * N


class PyRolloutPool:
    """gravy_py.RolloutPool と同じ口の参照実装。容量 capacity 本の道の枠（GravyVecEnv の局）を持つ。"""

    # 枠の状態
    FREE, ACT, POL, VAL = 0, 1, 2, 3

    def __init__(self, capacity: int, n_threads: int = 1, seed: int = 0, **kw):
        g = _import_gravy_py()
        kw = {k: v for k, v in kw.items() if v is not None}
        self.C = int(capacity)
        self.seed = int(seed)
        self.env = g.GravyVecEnv(self.C, n_threads, seed, **kw)
        self.det = g.GravyVecEnv(1, 1, seed, **kw)
        self.off_my_turn = _layout_offset(g, "my_turn")
        self.env.reset()
        self.det.reset()
        self._base_seed: bytes | None = None
        self.rs: dict[int, int] = {}  # rid → 根の種
        self._next_rid = 0
        self.roots: dict[int, _Root] = {}
        self.queue: deque = deque()  # (rid, c, w, 行動, 世界の記録)
        n = self.C
        self.st = np.zeros(n, np.int8)
        self.rid = np.full(n, -1, np.int64)
        self.ci = np.zeros(n, np.int64)
        self.wi = np.zeros(n, np.int64)
        self.depth = np.zeros(n, np.int64)  # 打った手の数（最初の候補の手を含む）
        self.kdec = np.zeros(n, np.int64)  # 方策で選んだ判断の数（抽選の種の k）
        self.act = np.full(n, -1, np.int64)
        self.vsign = np.zeros(n, np.float32)
        self._pol_slots = np.zeros(0, np.int64)
        self._val_slots = np.zeros(0, np.int64)
        self.stats = dict(pumps=0, lane_steps=0, leaves_value=0, leaves_terminal=0, leaves_cap=0, depth_sum=0, lanes=0)

    # ---- GravyVecEnv と同じ設定 ----
    def set_deck_pool(self, seat, decks, *a, **kw):
        self.env.set_deck_pool(seat, decks, *a, **kw)
        self.det.set_deck_pool(seat, decks, *a, **kw)

    def pending(self) -> int:
        return len(self.queue) + int((self.st != self.FREE).sum())

    # ---- 根を入れる ----
    def submit(self, rec: bytes, base_seed: bytes, me: int, owner: int, cands, n_worlds: int, seed: int, max_steps: int,
               oracle: bool = False, turns: int = 1) -> int:
        if turns != 1:
            raise ValueError("参照実装は turns = 1 だけ（深い先読みは Rust の RolloutPool）")
        cands = np.asarray(cands, np.int64).reshape(-1)
        if len(cands) < 1 or n_worlds < 1:
            raise ValueError("候補と世界は 1 つ以上")
        if self._base_seed is None:
            self._base_seed = bytes(base_seed)
        rid = self._next_rid
        self._next_rid += 1
        sz = len(rec) - REC_EXTRA
        blob = np.uint64(1).tobytes() + np.uint64(sz).tobytes() + bytes(base_seed) + bytes(rec)
        rs = root_mix(self.seed, int(seed))
        self.rs[rid] = rs
        worlds = []
        for w in range(n_worlds):
            self.det.set_state(blob)
            if not oracle:  # oracle は診断専用（本物の局面で試し打ち）
                self.det.determinize(0, int(me), world_seed(rs, w))
            worlds.append(self.det.get_state()[HDR:])
        self.roots[rid] = _Root(rid, int(me), int(owner), len(cands), int(n_worlds), int(max_steps))
        for c, a in enumerate(cands):
            for w in range(n_worlds):
                self.queue.append((rid, c, w, int(a), worlds[w]))
        return rid

    # ---- 1 手進める ----
    def pump(self, pol_actions, values) -> dict:
        pol_actions = np.asarray(pol_actions, np.int64).reshape(-1)
        values = np.asarray(values, np.float32).reshape(-1)
        if len(pol_actions) != len(self._pol_slots) or len(values) != len(self._val_slots):
            raise ValueError(f"答えの長さが前回の行と違う（方策 {len(pol_actions)} != {len(self._pol_slots)}、"
                             f"価値 {len(values)} != {len(self._val_slots)}）")
        done_roots: list[int] = []
        # 1. 価値の答え → 道を終える
        for s, v in zip(self._val_slots, values):
            self._finish(int(s), float(v) * float(self.vsign[s]), done_roots)
        # 2. 方策の答え → 次の手
        if len(self._pol_slots):
            self.act[self._pol_slots] = pol_actions
            self.st[self._pol_slots] = self.ACT
            self.kdec[self._pol_slots] += 1
        # 3. 空いた枠に待ち行列から詰める（局の記録を差し替えて set_state）
        free = np.flatnonzero(self.st == self.FREE)
        n_fill = min(len(free), len(self.queue))
        if n_fill:
            blob = bytearray(self.env.get_state())
            rs = len(self.queue[0][4])
            for s in free[:n_fill]:
                rid, c, w, a, rec = self.queue.popleft()
                assert len(rec) == rs
                blob[HDR + s * rs: HDR + (s + 1) * rs] = rec
                self.st[s], self.rid[s], self.ci[s], self.wi[s] = self.ACT, rid, c, w
                self.depth[s] = 0
                self.kdec[s] = 0
                self.act[s] = a
            self.env.set_state(bytes(blob))
        # 4. 道を持つ枠を全部 1 手進める（空いた枠は −1 = 進めない）
        moving = self.st == self.ACT
        if moving.any():
            acts = np.where(moving, self.act, -1)
            self.env.step(acts, skip_neg=True)  # 空いた枠（−1）は進めない。ほかの非合法はエラー
            self.stats["pumps"] += 1
            self.stats["lane_steps"] += int(moving.sum())
            self.depth[moving] += 1
            env = self.env
            done = env.done.astype(bool) & moving
            res = env.result.astype(np.float64)
            for s in np.flatnonzero(done):
                me = self.roots[int(self.rid[s])].me
                self.stats["leaves_terminal"] += 1
                self._finish(int(s), res[s] if me == 0 else -res[s], done_roots)
            alive = moving & ~done
            seat = env.seat.astype(np.int64)
            mt = env.obs[:, self.off_my_turn]
            owner = np.array([self.roots[int(r)].owner if r >= 0 else -1 for r in self.rid], np.int64)
            me = np.array([self.roots[int(r)].me if r >= 0 else -1 for r in self.rid], np.int64)
            cap = np.array([self.roots[int(r)].max_steps if r >= 0 else 0 for r in self.rid], np.int64)
            leaf = alive & (mt == 1) & (seat != owner)
            capped = alive & ~leaf & (self.depth >= cap)
            val = leaf | capped
            self.stats["leaves_value"] += int(leaf.sum())
            self.stats["leaves_cap"] += int(capped.sum())
            self._val_slots = np.flatnonzero(val)
            self.st[self._val_slots] = self.VAL
            self.vsign[self._val_slots] = np.where(seat[self._val_slots] == me[self._val_slots], 1.0, -1.0)
            self._pol_slots = np.flatnonzero(alive & ~val)
            self.st[self._pol_slots] = self.POL
        else:
            self._val_slots = np.zeros(0, np.int64)
            self._pol_slots = np.zeros(0, np.int64)
        ps, vs = self._pol_slots, self._val_slots
        keys = np.array([pol_key(self.rs[int(self.rid[s])], int(self.wi[s]), int(self.kdec[s])) for s in ps], np.uint64)
        out = dict(
            pol_obs=self.env.obs[ps].copy(), pol_mask=self.env.mask[ps].copy(), pol_key=keys,
            pol_own=np.array([self.env.seat[s] == self.roots[int(self.rid[s])].me for s in ps], np.uint8),
            pol_rid=np.array([int(self.rid[s]) for s in ps], np.uint64),
            val_obs=self.env.obs[vs].copy(), val_cobs=self.env.cobs[vs].copy(),
            done=[],
        )
        for rid in done_roots:
            r = self.roots.pop(rid)
            self.rs.pop(rid, None)
            q = r.v.astype(np.float64).reshape(r.K, r.N).mean(1)
            out["done"].append((rid, q, r.v))
        return out

    def _finish(self, s: int, v: float, done_roots: list):
        r = self.roots[int(self.rid[s])]
        r.v[self.ci[s] * r.N + self.wi[s]] = v
        r.left -= 1
        self.stats["depth_sum"] += int(self.depth[s])
        self.stats["lanes"] += 1
        if r.left == 0:
            done_roots.append(r.rid)
        self.st[s] = self.FREE
        self.rid[s] = -1


def _layout_offset(g, name: str) -> int:
    off = 0
    for n, size, _ in g.gravy_obs_layout():
        if n == name:
            return off
        off += size
    raise KeyError(name)
