"""デッキの表現・読み書き・合法性・入れ替え・近傍・距離（CC の Gravy Bones 用）。

デッキは `data/decks/*.json` と同じ形の dict（`hero`、`equip`（装備のカード ID の列）、`deck`（メインのカード ID → 枚数）、
任意で `name`・`weapons`）。カードの属性（種類・部位・Legendary・色・実装済みか）は**エンジンのカード表**
（`gravy_py.gravy_card_table()`）から取る（data/cards.json を直接読まない。表はそこから生成されている）。

合法性の規則の**正は Rust 側**（`pyenv/src/gravy_adapter.rs` の `parse_side`。VecEnv がデッキを受け取るときの検査）。
ここの `validate` は入れ替え候補を作るための同じ規則の写しで、数（枚数の上下限・同名の上限・Ally の上限・禁止カード）は
`gravy_py.gravy_deck_rules()` から取る。食い違わないことは train/tests/test_decks.py が候補 200 個で確かめる。
規則: メイン min_cards 枚以上・エンジンの上限 max_cards 以下、同じカード（名前と色が同じ = 同じカード ID）max_copies 枚まで、
Legendary は 1 枚まで、装備は部位ごとに 1 つ（5 つまで）、メインに装備/ヒーロー/トークン/武器を入れない、武器は max_weapons まで、
カードのクラス・タレントがヒーローに合う（v2: Rust の class_allowed）、
Ally のカードはエンジンの上限（MAX_ALLY）まで、カード表に無いカード・未実装のカード・CC の禁止カード（data/banned_cc.txt）は不可。

    python3 -m train.decks check data/decks/*.json              # 合法性
    python3 -m train.decks text data/decks/gravy_best_1207.json # Fabrary に貼れるテキスト
    python3 -m train.decks diff a.json b.json                   # 差分と距離
"""
from __future__ import annotations

import argparse
import copy
import functools
import hashlib
import json
import os
from collections import Counter
from dataclasses import dataclass, field

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DEFAULT_DECK = os.path.join(ROOT, "data", "decks", "gravy_best_1207.json")
# 入れ替え候補の既定のプール: ミラーの v1（data/pool.txt）と v1.1（data/pool_v11.txt）。v2 の対 Levia の 5 枚（Rockyard Rodeo・
# Exorcism・Violent Gusto と装備の Circlet・Quickdodge Flexors・Base of the Mountain。data/pool_levia.txt）は、プールを明示したとき
# （--swap-pool・--pool に LEVIA_POOLS のようにカンマ区切りで渡す）だけ入る（PR #22 レビュー 重大2）
DEFAULT_POOLS = (os.path.join(ROOT, "data", "pool.txt"), os.path.join(ROOT, "data", "pool_v11.txt"))
LEVIA_POOLS = DEFAULT_POOLS + (os.path.join(ROOT, "data", "pool_levia.txt"),)
SLOTS = ("Head", "Chest", "Arms", "Legs", "Off-Hand")
MAIN_TYPES_EXCLUDED = {"C", "E", "T", "W"}  # ヒーロー・装備・トークン・武器
COLOR = {1: "red", 2: "yellow", 3: "blue"}


def _g():
    from .envs import _import_gravy_py

    return _import_gravy_py()


@functools.lru_cache(maxsize=1)
def deck_rules() -> dict:
    """エンジン（pyenv）のデッキの規則の数: min_cards・max_cards・max_copies・max_legendary_copies・max_equip・max_ally_cards・banned。"""
    return dict(_g().gravy_deck_rules())


@dataclass
class CardDB:
    """エンジンのカード表（カード ID の文字列 → 行の dict）。`implemented` は効果が実装済みのカード ID の集合
    （None なら確かめない。テストで仮のカードを足すとき用）。`rules` はデッキの規則の数（None ならエンジンから）。"""

    info: dict
    implemented: set | None = None
    rules: dict | None = field(default=None)

    def __post_init__(self):
        if self.rules is None:
            self.rules = deck_rules()

    @staticmethod
    def load() -> "CardDB":
        rows = [dict(r) for r in _g().gravy_card_table() if r["id"]]
        info = {r["id"]: r for r in rows}
        impl = {r["id"] for r in rows if r["implemented"]}
        return CardDB(info, impl)

    def get(self, cid: str) -> dict | None:
        return self.info.get(cid)

    def is_main(self, cid: str) -> bool:
        c = self.info.get(cid)
        return c is not None and c["type"] not in MAIN_TYPES_EXCLUDED

    def slot(self, cid: str) -> str | None:
        c = self.info.get(cid)
        return c["subtype"] if c is not None and c["type"] == "E" else None

    def is_ally(self, cid: str) -> bool:
        c = self.info.get(cid)
        return bool(c and c.get("subtype") == "Ally")

    def legendary(self, cid: str) -> bool:
        c = self.info.get(cid)
        return bool(c and c.get("legendary"))

    def max_copies(self, cid: str) -> int:
        return self.rules["max_legendary_copies"] if self.legendary(cid) else self.rules["max_copies"]

    def class_allowed(self, hero: str, cid: str) -> bool:
        """v2: カードのクラスがヒーローのクラスのどれか・Generic・クラスなしで、タレントがヒーローのタレントに含まれる（Rust の class_allowed）。"""
        h, c = self.info.get(hero) if hero else None, self.info.get(cid)
        if h is None or c is None:
            return True
        cls = int(c.get("class") or 0) & ~int(self.rules.get("generic_class", 0))
        return (cls == 0 or cls & int(h.get("class") or 0) != 0) and (int(c.get("talent") or 0) & ~int(h.get("talent") or 0)) == 0

    def banned(self, cid: str) -> bool:
        return cid in self.rules["banned"]

    def usable(self, cid: str) -> bool:
        return cid in self.info and not self.banned(cid) and (self.implemented is None or cid in self.implemented)

    def main_pool(self, pool_file=None) -> list[str]:
        """メインに入れられる候補（プールのファイルの中、無ければ既定のプール DEFAULT_POOLS）。実装済みだけ。
        pool_file はファイル名か、カンマ区切りの文字列か、その列（read_pools）。"""
        ids = read_pools(pool_file)
        return [c for c in ids if self.is_main(c) and self.usable(c)]

    def equip_pool(self, pool_file=None, hero: str | None = None) -> dict[str, list[str]]:
        """部位 → 装備の候補（プールは main_pool と同じ）。hero を渡すとそのヒーローのクラス・タレントに合うものだけ（v2）。"""
        ids = read_pools(pool_file)
        out: dict[str, list[str]] = {s: [] for s in SLOTS}
        for c in ids:
            s = self.slot(c)
            if s in out and self.usable(c) and (hero is None or self.class_allowed(hero, c)):
                out[s].append(c)
        return out

    def display(self, cid: str) -> str:
        """Fabrary の書き方: `Name (color)`（色のないカードは名前だけ）。"""
        c = self.info.get(cid)
        if c is None:
            return cid
        col = COLOR.get(int(c.get("color") or 0)) if c["type"] not in ("E", "C", "T") else None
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


def read_pools(spec=None) -> list[str]:
    """プールのカード ID（重複なし、最初に出た順）。spec が None なら DEFAULT_POOLS、文字列ならカンマ区切りのファイル名、列ならその全部。"""
    if spec is None:
        files = DEFAULT_POOLS
    elif isinstance(spec, str):
        files = [f for f in spec.split(",") if f]
    else:
        files = list(spec)
    return list(dict.fromkeys(c for f in files for c in read_pool(f)))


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

def validate(d: dict, db: CardDB, min_cards: int | None = None, max_cards: int | None = None) -> list[str]:
    """問題の一覧（空なら合法）。規則は Rust の parse_side と同じ（数は db.rules = エンジンから）。
    min_cards・max_cards を渡すとその値で（既定はエンジンの CC の 60 枚・MAX_DECK）。"""
    R = db.rules
    min_cards = R["min_cards"] if min_cards is None else min_cards
    max_cards = R["max_cards"] if max_cards is None else max_cards
    errs = []
    h = db.get(d["hero"])
    if db.banned(d["hero"]):
        errs.append(f"CC の禁止カード: {d['hero']}")
    elif h is None or h["type"] != "C":
        errs.append(f"ヒーローでない: {d['hero']}")
    elif not db.usable(d["hero"]):
        errs.append(f"未実装のヒーロー: {d['hero']}")
    ws = d.get("weapons", []) or []
    if len(ws) > R.get("max_weapons", 0):
        errs.append(f"武器が {len(ws)} 個（{R.get('max_weapons', 0)} つまで）")
    for w in ws:
        c = db.get(w)
        if c is None or c["type"] != "W":
            errs.append(f"武器でない: {w}")
        elif not db.usable(w):
            errs.append(f"未実装の武器: {w}")
        elif not db.class_allowed(d["hero"], w):
            errs.append(f"ヒーローのクラス・タレントに合わない: {w}")
    seen_slots = {}
    if len(d.get("equip", [])) > R["max_equip"]:
        errs.append(f"装備が {len(d['equip'])} 個（{R['max_equip']} つまで）")
    for e in d.get("equip", []):
        if db.banned(e):
            errs.append(f"CC の禁止カード: {e}")
            continue
        s = db.slot(e)
        if s is None:
            errs.append(f"装備でない: {e}")
            continue
        if not db.usable(e):
            errs.append(f"未実装の装備: {e}")
        if not db.class_allowed(d["hero"], e):
            errs.append(f"ヒーローのクラス・タレントに合わない: {e}")
        if s in seen_slots:
            errs.append(f"装備の部位 {s} が重なる: {seen_slots[s]} と {e}")
        seen_slots[s] = e
    n = n_main(d)
    if n < min_cards:
        errs.append(f"メインが {n} 枚（{min_cards} 枚以上）")
    if n > max_cards:
        errs.append(f"メインが {n} 枚（エンジンの上限 {max_cards}）")
    allies = 0
    for c, k in d["deck"].items():
        if k <= 0:
            continue
        if db.banned(c):
            errs.append(f"CC の禁止カード: {c}")
            continue
        if db.get(c) is None:
            errs.append(f"知らないカード: {c}")
            continue
        if not db.is_main(c):
            errs.append(f"メインに入れられない: {c}")
        if not db.usable(c):
            errs.append(f"未実装のカード: {c}")
        if not db.class_allowed(d["hero"], c):
            errs.append(f"ヒーローのクラス・タレントに合わない: {c}")
        if k > db.max_copies(c):
            errs.append(f"{c} が {k} 枚（{db.max_copies(c)} 枚まで{'、Legendary' if db.legendary(c) else ''}）")
        if db.is_ally(c):
            allies += k
    if allies > R["max_ally_cards"]:
        errs.append(f"Ally のカードが {allies} 枚（エンジンの上限 {R['max_ally_cards']}）")
    return errs


def is_legal(d: dict, db: CardDB, min_cards: int | None = None) -> bool:
    return not validate(d, db, min_cards)


def check(d: dict, db: CardDB, min_cards: int | None = None):
    e = validate(d, db, min_cards)
    if e:
        raise ValueError("; ".join(e))


def can_add(d: dict, c: str, db: CardDB) -> bool:
    """c を 1 枚足しても同名の上限・Ally の上限を超えない（枚数の合計は入れ替えなので見ない）。"""
    if not (db.is_main(c) and db.usable(c) and d["deck"].get(c, 0) < db.max_copies(c)):
        return False
    if not db.class_allowed(d.get("hero"), c):  # v2（hero の無い部分的な dict もある）: Gravy に Levia のカードを足さない
        return False
    if db.is_ally(c):
        allies = sum(k for x, k in d["deck"].items() if db.is_ally(x))
        if allies + 1 > db.rules["max_ally_cards"]:
            return False
    return True


# ---- 入れ替え・近傍・距離 ----

def _minus(d: dict, c: str) -> dict:
    """メインから c を 1 枚抜いた写し（deck と、クラスの判定に使う hero だけ）。"""
    x = {"hero": d.get("hero"), "deck": dict(d["deck"])}
    x["deck"][c] -= 1
    if x["deck"][c] == 0:
        del x["deck"][c]
    return x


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
        rest = _minus(out, r)  # Ally の上限は r を抜いた後で数える
        adds = [c for c in candidates if c != r and c not in removed and can_add(rest, c, db)]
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
        rest = _minus(d, a)
        for b in candidates:
            if b == a or not can_add(rest, b, db):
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
