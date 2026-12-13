"""学習用デッキの分布（B 方式）: 自分側は基本のリストから 0..swap_max 枚の入れ替え（装備の入れ替え gear_swap の確率）、
相手側は人間のリストをそのまま。自己対戦（両席とも学習中の方策）では、両席が同じ分布（下の混合）から独立に引く。

    分布 = (1 − opp_frac) × 自分側の変種（n_variants 個を等確率） + opp_frac × 相手のリスト（等確率）
    相手のリストが無ければ opp_frac = 0（自分側の変種だけ）。

- 反復ごと（`every` 反復ごと）に変種を作り直して VecEnv に渡す（`set_deck_pool(-1, …)`。次の reset から効く）。
- 作り直しの乱数は (seed, その反復の番号) で決まる（再開しても同じ分布の列）。
- deck_id はデッキの中身の hash から作る（同じデッキは反復をまたいで同じ番号。28 ビット）。`kind(id)` で 変種 / 相手 / 基本 が分かる。
- 人間のリストは「相手のデッキ」「出発点（基本のリスト）」としてだけ使う。学習の教師（模倣）には使わない。
"""
from __future__ import annotations

import glob
import os

import numpy as np

from . import decks as D


def deck_int_id(d: dict) -> int:
    return int(D.deck_hash(d)[:7], 16)


def load_dir(path: str) -> list[dict]:
    if os.path.isfile(path):
        return [D.load(path)]
    out = [D.load(p) for p in sorted(glob.glob(os.path.join(path, "*.json")))]
    if not out:
        raise FileNotFoundError(f"{path} にデッキ JSON が無い")
    return out


class DeckDistribution:
    def __init__(self, bases: list[dict], opps: list[dict] | None = None, swap_max: int = 3, gear_swap: float = 0.1,
                 n_variants: int = 64, opp_frac: float | None = None, pool_file: str | None = None, seed: int = 0,
                 db: D.CardDB | None = None):
        self.db = db or D.CardDB.load()
        self.bases = [D.normalize(b) for b in bases]
        self.opps = [D.normalize(o) for o in (opps or [])]
        for x in self.bases + self.opps:
            D.check(x, self.db)
        self.swap_max, self.gear_swap, self.n_variants = swap_max, gear_swap, n_variants
        self.opp_frac = (0.5 if self.opps else 0.0) if opp_frac is None else (opp_frac if self.opps else 0.0)
        self.pool_file = pool_file
        self.candidates = self.db.main_pool(pool_file)
        self.equip_pool = self.db.equip_pool(pool_file)
        self.seed = seed
        self.opp_ids = {deck_int_id(o) for o in self.opps}
        self.base_ids = {deck_int_id(b) for b in self.bases}
        self.last = None  # 最後に作った (decks, weights, ids)

    def config(self) -> dict:
        """チェックポイントに入れる設定（デッキの中身ごと。ファイルが変わっても再開できる）。"""
        return dict(bases=self.bases, opps=self.opps, swap_max=self.swap_max, gear_swap=self.gear_swap,
                    n_variants=self.n_variants, opp_frac=self.opp_frac, pool_file=self.pool_file, seed=self.seed)

    @staticmethod
    def from_config(c: dict) -> "DeckDistribution":
        return DeckDistribution(c["bases"], c["opps"], c["swap_max"], c["gear_swap"], c["n_variants"], c["opp_frac"],
                                c["pool_file"], c["seed"])

    def kind(self, did: int) -> str:
        if did in self.opp_ids:
            return "opp"
        if did in self.base_ids:
            return "base"
        return "variant"

    def build(self, it: int):
        """反復 it の集合: (デッキ dict の列, 重み, deck_id)。同じデッキが重なれば重みを足して 1 つにする。"""
        rng = np.random.default_rng([self.seed, it, 0x6465636B])
        merged: dict[str, list] = {}

        def add(d, w):
            k = D.key(d)
            if k in merged:
                merged[k][1] += w
            else:
                merged[k] = [d, w]

        wv = (1.0 - self.opp_frac) / max(self.n_variants, 1)
        for _ in range(self.n_variants if self.opp_frac < 1.0 else 0):
            b = self.bases[int(rng.integers(len(self.bases)))]
            k = int(rng.integers(0, self.swap_max + 1))
            x = D.swap(b, k, self.candidates, rng, self.db) if k > 0 else D.normalize(b)
            if self.gear_swap > 0 and rng.random() < self.gear_swap:
                x = D.gear_swap(x, self.equip_pool, rng)
            add(x, wv)
        for o in self.opps:
            add(o, self.opp_frac / len(self.opps))
        decks = [v[0] for v in merged.values()]
        weights = [v[1] for v in merged.values()]
        ids = [deck_int_id(d) for d in decks]
        self.last = (decks, weights, ids)
        return decks, weights, ids

    def apply(self, env, it: int):
        decks, weights, ids = self.build(it)
        env.set_deck_pool(-1, [D.dumps(d) for d in decks], weights=weights, ids=ids)
        return len(decks)

    def stats(self, deck_id: np.ndarray, result: np.ndarray) -> dict:
        """終わった局の (deck_id (k, 2), 席 0 から見た結果 (k,)) から、変種 vs 相手のリストの得点率など。"""
        if len(result) == 0:
            return {}
        k0 = np.array([self.kind(int(x)) for x in deck_id[:, 0]])
        k1 = np.array([self.kind(int(x)) for x in deck_id[:, 1]])
        s0 = (result.astype(np.float64) + 1) / 2
        out = {"deck_games": int(len(result)), "deck_distinct": int(len(np.unique(deck_id)))}
        # 変種（と基本）の側から見た、相手のリストへの得点率
        mine0 = (k0 != "opp") & (k1 == "opp")
        mine1 = (k1 != "opp") & (k0 == "opp")
        n = int(mine0.sum() + mine1.sum())
        if n:
            out["variant_vs_opp_games"] = n
            out["variant_vs_opp_score"] = float((s0[mine0].sum() + (1 - s0[mine1]).sum()) / n)
        return out
