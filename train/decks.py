"""デッキの表現・読み書き・合法性・入れ替え・近傍・距離（CC の Gravy Bones 用）。

デッキは `data/decks/*.json` と同じ形の dict（`hero`、`equip`（装備のカード ID の列）、`deck`（メインのカード ID → 枚数）、
任意で `name`・`weapons`）。カードの属性（種類・部位・Legendary・色）は `data/cards.json`（Talishar から生成。
別の担当が全プールぶんに更新する）から読む。エンジンが知っているカード（実装済み）は `gravy_py.gravy_card_ids()`。

合法性（CC）: メイン 60 枚以上（エンジンの上限 MAX_DECK 以下）・同じカード（名前と色が同じ = 同じカード ID）3 枚まで・
Legendary は 1 枚まで・装備は部位ごとに 1 つ（5 つまで）・メインに装備/ヒーロー/トークンを入れない・エンジンが知らないカードを入れない。

    python3 -m train.decks check data/decks/*.json              # 合法性
    python3 -m train.decks text data/decks/gravy_best_1207.json # Fabrary に貼れるテキスト
    python3 -m train.decks diff a.json b.json                   # 差分と距離
"""
from __future__ import annotations

import argparse
import copy
import hashlib
import json
import os
from collections import Counter
from dataclasses import dataclass, field

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CARDS_JSON = os.path.join(ROOT, "data", "cards.json")
DEFAULT_DECK = os.path.join(ROOT, "data", "decks", "gravy_best_1207.json")
MIN_CARDS = 60
MAX_COPIES = 3
SLOTS = ("Head", "Chest", "Arms", "Legs", "Off-Hand")
MAIN_TYPES_EXCLUDED = {"C", "E", "T"}  # ヒーロー・装備・トークン
COLOR = {1: "red", 2: "yellow", 3: "blue"}


@dataclass
class CardDB:
    """data/cards.json の表。`implemented` はエンジンが知っているカード ID の集合（None なら確かめない）。"""

    info: dict
    implemented: set | None = None

    @staticmethod
    def load(path: str = CARDS_JSON, engine: bool = True) -> "CardDB":
        info = {c["id"]: c for c in json.load(open(path))}
        impl = None
        if engine:
            try:
                from .envs import _import_gravy_py

                impl = {x for x in _import_gravy_py().gravy_card_ids() if x}
            except Exception:  # noqa: BLE001  エンジンが無い環境（文書の生成だけなど）
                impl = None
        return CardDB(info, impl)

    def get(self, cid: str) -> dict | None:
        return self.info.get(cid)

    def is_main(self, cid: str) -> bool:
        c = self.info.get(cid)
        return c is not None and c["type"] not in MAIN_TYPES_EXCLUDED

    def slot(self, cid: str) -> str | None:
        c = self.info.get(cid)
        return c["subtype"] if c is not None and c["type"] == "E" else None

    def legendary(self, cid: str) -> bool:
        c = self.info.get(cid)
        return bool(c and c.get("legendary"))

    def max_copies(self, cid: str) -> int:
        return 1 if self.legendary(cid) else MAX_COPIES

    def usable(self, cid: str) -> bool:
        return cid in self.info and (self.implemented is None or cid in self.implemented)

    def main_pool(self, pool_file: str | None = None) -> list[str]:
        """メインに入れられる候補（プールのファイルがあればその中、無ければ cards.json の全部）。実装済みだけ。"""
        ids = read_pool(pool_file) if pool_file else list(self.info)
        return [c for c in ids if self.is_main(c) and self.usable(c)]

    def equip_pool(self, pool_file: str | None = None) -> dict[str, list[str]]:
        ids = read_pool(pool_file) if pool_file else list(self.info)
        out: dict[str, list[str]] = {s: [] for s in SLOTS}
        for c in ids:
            s = self.slot(c)
            if s in out and self.usable(c):
                out[s].append(c)
        return out

    def display(self, cid: str) -> str:
        """Fabrary の書き方: `Name (color)`（色のないカードは名前だけ）。"""
        c = self.info.get(cid)
        if c is None:
            return cid
        col = COLOR.get(int(c.get("pitch") or 0)) if c["type"] not in ("E", "C", "T") else None
        # 色違いのあるカードだけ色を付ける（カード ID の末尾が色）
        if col and cid.endswith("_" + col):
            return f"{c['name']} ({col})"
        return c["name"]


def read_pool(path: str) -> list[str]:
    out = []
    for line in open(path):
        line = line.split("#", 1)[0].strip()
        if line:
            out.append(line)
    return out


# ---- 読み書き ----

def load(path: str) -> dict:
    return normalize(json.load(open(path)))


def loads(text: str) -> dict:
    return normalize(json.loads(text))


def normalize(d: dict) -> dict:
    """枚数 0 のカードを除き、キーを並べた写し（同じデッキは同じ JSON になる）。"""
    out = {
        "name": d.get("name", ""),
        "hero": d["hero"],
        "weapons": list(d.get("weapons", [])),
        "equip": sorted(d.get("equip", [])),
        "deck": {k: int(v) for k, v in sorted(d["deck"].items()) if int(v) > 0},
    }
    return out


def dumps(d: dict, name: str | None = None) -> str:
    """エンジン（GravyVecEnv.set_deck_pool）と data/decks に渡せる JSON の本文。"""
    x = normalize(d)
    if name is not None:
        x["name"] = name
    return json.dumps(x, ensure_ascii=False, indent=1)


def save(d: dict, path: str, name: str | None = None):
    os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
    with open(path, "w") as f:
        f.write(dumps(d, name) + "\n")


def key(d: dict) -> str:
    """デッキの中身だけ（名前を除く）の正規の文字列。重複の除去に使う。"""
    x = normalize(d)
    return json.dumps([x["hero"], x["weapons"], x["equip"], sorted(x["deck"].items())], separators=(",", ":"))


def deck_hash(d: dict) -> str:
    return hashlib.sha1(key(d).encode()).hexdigest()[:10]


def n_main(d: dict) -> int:
    return sum(d["deck"].values())


# ---- 合法性 ----

def validate(d: dict, db: CardDB, min_cards: int = MIN_CARDS, max_cards: int = 64) -> list[str]:
    """問題の一覧（空なら合法）。max_cards はエンジンの上限（engine/src/game.rs の MAX_DECK）。"""
    errs = []
    h = db.get(d["hero"])
    if h is None or h["type"] != "C":
        errs.append(f"ヒーローでない: {d['hero']}")
    elif not db.usable(d["hero"]):
        errs.append(f"未実装のヒーロー: {d['hero']}")
    seen_slots = {}
    if len(d.get("equip", [])) > 5:
        errs.append(f"装備が {len(d['equip'])} 個（5 つまで）")
    for e in d.get("equip", []):
        s = db.slot(e)
        if s is None:
            errs.append(f"装備でない: {e}")
            continue
        if not db.usable(e):
            errs.append(f"未実装の装備: {e}")
        if s in seen_slots:
            errs.append(f"装備の部位 {s} が重なる: {seen_slots[s]} と {e}")
        seen_slots[s] = e
    n = n_main(d)
    if n < min_cards:
        errs.append(f"メインが {n} 枚（{min_cards} 枚以上）")
    if n > max_cards:
        errs.append(f"メインが {n} 枚（エンジンの上限 {max_cards}）")
    for c, k in d["deck"].items():
        if db.get(c) is None:
            errs.append(f"知らないカード: {c}")
            continue
        if not db.is_main(c):
            errs.append(f"メインに入れられない: {c}")
        if not db.usable(c):
            errs.append(f"未実装のカード: {c}")
        if k > db.max_copies(c):
            errs.append(f"{c} が {k} 枚（{db.max_copies(c)} 枚まで{'、Legendary' if db.legendary(c) else ''}）")
    return errs


def is_legal(d: dict, db: CardDB, min_cards: int = MIN_CARDS) -> bool:
    return not validate(d, db, min_cards)


def check(d: dict, db: CardDB, min_cards: int = MIN_CARDS):
    e = validate(d, db, min_cards)
    if e:
        raise ValueError("; ".join(e))


# ---- 入れ替え・近傍・距離 ----

def can_add(d: dict, c: str, db: CardDB) -> bool:
    return db.is_main(c) and db.usable(c) and d["deck"].get(c, 0) < db.max_copies(c)


def swap(d: dict, k: int, candidates: list[str], rng, db: CardDB, protect: set | None = None) -> dict:
    """k 枚を抜いて k 枚を candidates から足した写し（枚数は変わらない）。抜く札は 1 枚ずつ枚数に比例して選ぶ。
    同じ札を抜いて足す（変化なし）は避ける。足せる札が無ければ、そこで止める（k 枚未満の入れ替えになる）。"""
    out = copy.deepcopy(d)
    protect = protect or set()
    removed = set()
    for _ in range(k):
        pool = [c for c, n in out["deck"].items() for _ in range(n) if c not in protect]
        if not pool:
            break
        r = pool[int(rng.integers(len(pool)))]
        adds = [c for c in candidates if c != r and c not in removed and can_add(out, c, db)]
        if not adds:
            break
        a = adds[int(rng.integers(len(adds)))]
        out["deck"][r] -= 1
        if out["deck"][r] == 0:
            del out["deck"][r]
        out["deck"][a] = out["deck"].get(a, 0) + 1
        removed.add(r)
    return out


def gear_swap(d: dict, equip_pool: dict[str, list[str]], rng) -> dict:
    """装備の部位を 1 つ選び、同じ部位の別の候補に替えた写し（その部位の候補が他に無ければそのまま）。"""
    out = copy.deepcopy(d)
    opts = []
    for s, cands in equip_pool.items():
        cur = [e for e in out["equip"] if e in cands]
        alt = [c for c in cands if c not in cur]
        if alt:
            opts.append((s, cur, alt))
    if not opts:
        return out
    s, cur, alt = opts[int(rng.integers(len(opts)))]
    new = alt[int(rng.integers(len(alt)))]
    out["equip"] = sorted([e for e in out["equip"] if e not in cur] + [new])
    return out


def neighbors1(d: dict, candidates: list[str], db: CardDB) -> list[dict]:
    """1 枚入れ替え（a を 1 枚抜いて b を 1 枚足す、a≠b）の近傍をすべて。"""
    out = []
    for a in sorted(d["deck"]):
        for b in candidates:
            if b == a or not can_add(d, b, db):
                continue
            x = copy.deepcopy(d)
            x["deck"][a] -= 1
            if x["deck"][a] == 0:
                del x["deck"][a]
            x["deck"][b] = x["deck"].get(b, 0) + 1
            x["name"] = f"-{a} +{b}"
            out.append(x)
    return out


def sample_neighbors(d: dict, n: int, kmax: int, candidates: list[str], rng, db: CardDB, kmin: int = 1,
                     max_tries: int | None = None) -> list[dict]:
    """1..kmax 枚入れ替えの近傍を重複なしで n 個（取れるだけ）。入れ替えの枚数は一様に選ぶ。"""
    seen = {key(d)}
    out = []
    tries = 0
    max_tries = max_tries or 50 * n
    while len(out) < n and tries < max_tries:
        tries += 1
        k = int(rng.integers(kmin, kmax + 1))
        x = swap(d, k, candidates, rng, db)
        kx = key(x)
        if kx in seen:
            continue
        seen.add(kx)
        x["name"] = diff_text(d, x)
        out.append(x)
    return out


def diff(a: dict, b: dict) -> tuple[dict, dict, list, list]:
    """(a から抜いた札 → 枚数, b に足した札 → 枚数, 外した装備, 付けた装備)。"""
    ca, cb = Counter(a["deck"]), Counter(b["deck"])
    return dict(ca - cb), dict(cb - ca), sorted(set(a["equip"]) - set(b["equip"])), sorted(set(b["equip"]) - set(a["equip"]))


def distance(a: dict, b: dict) -> int:
    """入れ替えの枚数（メインの差の合計の半分を切り上げ）＋替えた装備の数。"""
    rm, ad, eo, ei = diff(a, b)
    return max(sum(rm.values()), sum(ad.values())) + max(len(eo), len(ei))


def diff_text(a: dict, b: dict) -> str:
    rm, ad, eo, ei = diff(a, b)
    parts = [f"-{n}x {c}" if n > 1 else f"-{c}" for c, n in sorted(rm.items())]
    parts += [f"+{n}x {c}" if n > 1 else f"+{c}" for c, n in sorted(ad.items())]
    parts += [f"-{e}" for e in eo] + [f"+{e}" for e in ei]
    return " ".join(parts) or "(同じ)"


def count_vector(d: dict, cards: list[str]):
    import numpy as np

    return np.array([d["deck"].get(c, 0) for c in cards], dtype=np.float64)


def fabrary_text(d: dict, db: CardDB) -> str:
    """Fabrary の「テキストから取り込む」に貼れる形（`Hero:`、装備、`3x Name (color)`）。"""
    lines = [f"Name: {d.get('name') or 'Gravy'}", f"Hero: {db.display(d['hero'])}", "Format: Classic Constructed", ""]
    gear = list(d.get("weapons", [])) + list(d.get("equip", []))
    if gear:
        lines.append("Arena cards")
        lines += [f"1x {db.display(e)}" for e in gear]
        lines.append("")
    lines.append("Deck cards")
    rows = sorted(d["deck"].items(), key=lambda kv: (-kv[1], db.display(kv[0])))
    lines += [f"{n}x {db.display(c)}" for c, n in rows]
    return "\n".join(lines) + "\n"


def main(argv=None):
    ap = argparse.ArgumentParser(description="デッキの検査・表示・差分")
    sub = ap.add_subparsers(dest="cmd", required=True)
    c = sub.add_parser("check")
    c.add_argument("paths", nargs="+")
    t = sub.add_parser("text")
    t.add_argument("path")
    df = sub.add_parser("diff")
    df.add_argument("a")
    df.add_argument("b")
    a = ap.parse_args(argv)
    db = CardDB.load()
    if a.cmd == "check":
        bad = 0
        for p in a.paths:
            e = validate(load(p), db)
            print(f"{'OK ' if not e else 'NG '} {p}" + ("" if not e else ": " + "; ".join(e)))
            bad += bool(e)
        return 1 if bad else 0
    if a.cmd == "text":
        print(fabrary_text(load(a.path), db), end="")
    if a.cmd == "diff":
        x, y = load(a.a), load(a.b)
        print(f"距離 {distance(x, y)}: {diff_text(x, y)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
