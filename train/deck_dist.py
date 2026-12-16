"""学習用デッキの分布（B 方式）: 自分側は基本のリストから 0..swap_max 枚の入れ替え（装備の入れ替え gear_swap の確率）、
相手側は人間のリストをそのまま。

席の分け方（`seats`）:
- `split`（既定）: 席 0 = 自分側の変種（n_variants 個を等確率）、席 1 = 相手のリスト（opp_weights。既定は等確率）。
  どの局も「探す側のデッキ 対 人間のリスト」になる（iar-simu の B 方式と同じ: 学習の相手は人間のリストだけ、そのまま。
  ユーザーの決定 2026-11-18）。先攻は席によらず局ごとに決まる（VecEnv）ので、席で有利不利は付かない。
  方策は 1 つで両席を動かし、両席の手を学習に使う（自己対戦）。相手のリストが無ければ両席とも変種。
- `mixed`（v1.1 の最初の作り。古いチェックポイントの再開用）: 両席が下の混合から独立に引く（変種同士・人間のリスト同士の局もある）。

    混合 = (1 − opp_frac) × 自分側の変種（n_variants 個を等確率） + opp_frac × 相手のリスト（opp_weights）
    相手のリストが無ければ opp_frac = 0（自分側の変種だけ）。

- 反復ごと（`every` 反復ごと）に変種を作り直して VecEnv に渡す（`set_deck_pool`。次の reset から効く）。
- 作り直しの乱数は (seed, その反復の番号) で決まる（再開しても同じ分布の列）。
- deck_id はデッキの中身の hash から作る（同じデッキは反復をまたいで同じ番号。28 ビット）。`kind(id)` で 変種 / 相手 / 基本 が分かる。
- 人間のリストは「相手のデッキ」「出発点（基本のリスト）」としてだけ使う。学習の教師（模倣）には使わない。
- 相手のリストの既定はミラー用の `data/decks/mirror_1207/`（ユーザーの決定 2026-12-13）。重みと `train`／`holdout` の分け方は
  メタファイル `data/decks_meta/mirror_1207.json`（`load_opps_meta`）。**学習・探索は `train` だけ**、最終確認（探索の最後の段と
  報告の数字）は `holdout` だけで測る。重みは選んだ側の中で正規化する。相手のリストの中の重み（`opp_weights`）は
  分布の中で `opp_frac × 重み` になる。
"""
from __future__ import annotations

import glob
import json
import os

import numpy as np

from . import decks as D


DEFAULT_OPPS_META = os.path.join(D.ROOT, "data", "decks_meta", "mirror_1207.json")
SPLITS = ("train", "holdout", "all")


def load_opps_meta(meta_path: str = DEFAULT_OPPS_META, split: str = "train") -> tuple[list[dict], list[float]]:
    """メタファイル（`dir`・`split`・`weights`）から相手のリストと重みを読む。split は train / holdout / all（両方）。
    重みは選んだ側の中で合計 1 に正規化する。デッキの name はファイル名の幹（m01 など）にする（表で読みやすく）。
    `dir` は相対ならリポジトリの根から（無ければメタファイルの場所から）。"""
    if split not in SPLITS:
        raise ValueError(f"split は {SPLITS} のどれか: {split}")
    m = json.load(open(meta_path))
    d = m["dir"]
    if not os.path.isabs(d):
        cand = [os.path.join(D.ROOT, d), os.path.join(os.path.dirname(os.path.abspath(meta_path)), d)]
        d = next((x for x in cand if os.path.isdir(x)), cand[0])
    files = list(m["split"]["train"]) + list(m["split"]["holdout"]) if split == "all" else list(m["split"][split])
    if not files:
        raise ValueError(f"{meta_path}: split {split} が空")
    if len(set(m["split"]["train"]) & set(m["split"]["holdout"])):
        raise ValueError(f"{meta_path}: train と holdout が重なる")
    missing = [f for f in files if f not in m["weights"]]
    if missing:
        raise ValueError(f"{meta_path}: 重みの無いリスト {missing[:5]}")
    w = [float(m["weights"][f]) for f in files]
    tot = sum(w)
    if tot <= 0:
        raise ValueError(f"{meta_path}: split {split} の重みの合計が 0")
    decks = []
    for f in files:
        x = D.load(os.path.join(d, f))
        x["name"] = os.path.splitext(f)[0]
        decks.append(x)
    return decks, [x / tot for x in w]


def check_opps(decks: list[dict], db: D.CardDB, where: str = "相手のリスト"):
    """相手のリストが全部エンジンに入るか。入らなければ理由の多い順に要約して止める（黙って除かない: 重みが変わるため）。"""
    from collections import Counter

    bad, why = [], Counter()
    for x in decks:
        e = D.validate(x, db)
        if e:
            bad.append(x.get("name", "?"))
            why.update(m.split("（")[0] for m in e)
    if bad:
        raise ValueError(f"{where} の {len(bad)}/{len(decks)} 個がエンジンに入らない（{', '.join(bad[:6])}…）。"
                         f"理由の上位: {why.most_common(4)}。v1.1 のカードの実装が統合されるまでは --opps などで v1 のリストを渡す")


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
                 db: D.CardDB | None = None, opp_weights: list[float] | None = None, seats: str = "split"):
        if seats not in ("split", "mixed"):
            raise ValueError(f"seats は split か mixed: {seats}")
        self.seats = seats
        self.db = db or D.CardDB.load()
        self.bases = [D.normalize(b) for b in bases]
        self.opps = [D.normalize(o) for o in (opps or [])]
        for x in self.bases:
            D.check(x, self.db)
        check_opps(self.opps, self.db)
        if opp_weights is None:
            self.opp_weights = [1.0 / len(self.opps)] * len(self.opps) if self.opps else []
        else:
            if len(opp_weights) != len(self.opps) or any(not (w >= 0) for w in opp_weights) or sum(opp_weights) <= 0:
                raise ValueError("opp_weights は相手のリストと同じ長さの 0 以上の値（合計 > 0）")
            t = float(sum(opp_weights))
            self.opp_weights = [float(w) / t for w in opp_weights]
        self.swap_max, self.gear_swap, self.n_variants = swap_max, gear_swap, n_variants
        self.opp_frac = (0.5 if self.opps else 0.0) if opp_frac is None else (opp_frac if self.opps else 0.0)
        self.pool_file = pool_file
        self.candidates = self.db.main_pool(pool_file)
        # v2: 装備の候補は基本のリストのヒーローに合うものだけ（Gravy に Levia の装備を付けない）
        self.equip_pool = self.db.equip_pool(pool_file, self.bases[0]["hero"] if self.bases else None)
        # 基本のリストの装備も同じ部位の候補に入れる（プールに無い装備（例 Quickdodge Flexors）を付けたリストで、gear_swap が
        # その部位を「今は空」とみなして 2 つ目の脚を足していた。Viserai 対 Levia の学習の予行で見つけた）
        for b in self.bases:
            for e in b.get("equip", []):
                s = self.db.slot(e)
                if s in self.equip_pool and e not in self.equip_pool[s]:
                    self.equip_pool[s].append(e)
        self.seed = seed
        self.opp_ids = {deck_int_id(o) for o in self.opps}
        self.base_ids = {deck_int_id(b) for b in self.bases}
        self.last = None  # 最後に作った (decks, weights, ids)

    def card_names(self) -> set:
        """この分布が作りうるデッキの全カードの名前（基本・相手のリスト、入れ替え候補、装備の候補）。カードのビュー（案 2）用。"""
        from .envs import deck_card_names

        out = set(self.candidates)
        for v in self.equip_pool.values():
            out |= set(v)
        for d in self.bases + self.opps:
            out |= deck_card_names(d)
        return out

    def config(self) -> dict:
        """チェックポイントに入れる設定（デッキの中身ごと。ファイルが変わっても再開できる）。"""
        return dict(bases=self.bases, opps=self.opps, swap_max=self.swap_max, gear_swap=self.gear_swap,
                    n_variants=self.n_variants, opp_frac=self.opp_frac, pool_file=self.pool_file, seed=self.seed,
                    opp_weights=self.opp_weights, seats=self.seats)

    @staticmethod
    def from_config(c: dict) -> "DeckDistribution":
        # 古いチェックポイント: 重みは等確率、席は mixed（seats を持つ前の作り）
        return DeckDistribution(c["bases"], c["opps"], c["swap_max"], c["gear_swap"], c["n_variants"], c["opp_frac"],
                                c["pool_file"], c["seed"], opp_weights=c.get("opp_weights"), seats=c.get("seats", "mixed"))

    def kind(self, did: int) -> str:
        if did in self.opp_ids:
            return "opp"
        if did in self.base_ids:
            return "base"
        return "variant"

    def _variants(self, it: int) -> list:
        """反復 it の自分側の変種（n_variants 個。重なりもそのまま）。乱数は (seed, it) で決まる。"""
        rng = np.random.default_rng([self.seed, it, 0x6465636B])
        out = []
        for _ in range(self.n_variants if self.opp_frac < 1.0 or self.seats == "split" else 0):
            b = self.bases[int(rng.integers(len(self.bases)))]
            k = int(rng.integers(0, self.swap_max + 1))
            x = D.swap(b, k, self.candidates, rng, self.db) if k > 0 else D.normalize(b)
            if self.gear_swap > 0 and rng.random() < self.gear_swap:
                x = D.gear_swap(x, self.equip_pool, rng)
            out.append(x)
        return out

    @staticmethod
    def _merge(pairs) -> tuple[list, list, list]:
        """(デッキ, 重み) の列 → (デッキ, 重み, deck_id)。同じデッキが重なれば重みを足して 1 つにする。"""
        merged: dict[str, list] = {}
        for d, w in pairs:
            k = D.key(d)
            if k in merged:
                merged[k][1] += w
            else:
                merged[k] = [d, w]
        decks = [v[0] for v in merged.values()]
        return decks, [v[1] for v in merged.values()], [deck_int_id(d) for d in decks]

    def build_parts(self, it: int):
        """反復 it の (自分側の変種, 相手のリスト)。それぞれ (デッキ dict の列, 合計 1 の重み, deck_id)。相手が無ければ後ろは空。"""
        vs = self._variants(it)
        mine = self._merge((x, 1.0 / max(len(vs), 1)) for x in vs)
        opp = self._merge(zip(self.opps, self.opp_weights))
        return mine, opp

    def build(self, it: int):
        """反復 it の混合（mixed）: (デッキ dict の列, 重み, deck_id)。同じデッキが重なれば重みを足して 1 つにする。"""
        vs = self._variants(it) if self.opp_frac < 1.0 else []
        wv = (1.0 - self.opp_frac) / max(self.n_variants, 1)
        decks, weights, ids = self._merge([(x, wv) for x in vs] + [(o, self.opp_frac * w) for o, w in zip(self.opps, self.opp_weights)])
        self.last = (decks, weights, ids)
        return decks, weights, ids

    def apply(self, env, it: int):
        if self.seats == "split" and self.opps:
            (md, mw, mi), (od, ow, oi) = self.build_parts(it)
            env.set_deck_pool(0, [D.dumps(d) for d in md], weights=mw, ids=mi)
            env.set_deck_pool(1, [D.dumps(d) for d in od], weights=ow, ids=oi)
            self.last = (md + od, [w / 2 for w in mw] + [w / 2 for w in ow], mi + oi)
            return len(md) + len(od)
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
        if self.seats == "split" and self.opps:
            # 席 0 が自分側（変種）、席 1 が相手のリスト（基本のリストが相手のリストと同じ中身でも席で分かる）
            out["variant_vs_opp_games"] = int(len(result))
            out["variant_vs_opp_score"] = float(s0.mean())
            return out
        # 変種（と基本）の側から見た、相手のリストへの得点率
        mine0 = (k0 != "opp") & (k1 == "opp")
        mine1 = (k1 != "opp") & (k0 == "opp")
        n = int(mine0.sum() + mine1.sum())
        if n:
            out["variant_vs_opp_games"] = n
            out["variant_vs_opp_score"] = float((s0[mine0].sum() + (1 - s0[mine1]).sum()) / n)
        return out
