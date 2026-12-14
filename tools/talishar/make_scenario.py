#!/usr/bin/env python3
"""デッキ（data/decks/*.json）と seed から、runner.php に渡すシナリオ（1行の JSON）を作る。

使い方:
  python3 tools/talishar/make_scenario.py data/decks/gravy_best_1207.json --seed 1 > /tmp/sc.json
  php tools/talishar/runner.php /tmp/Talishar < /tmp/sc.json            # 開始局面の Snapshot を1つ出す
  （--serve をつけると、1行目にシナリオ、以後1行1入力で対話できる。runner.php の冒頭を参照）
"""
import argparse
import json
import random


def load_deck(path):
    """デッキ JSON のパスか、読み込み済みの辞書（record.py の入れ替えデッキ）から、(辞書, カードの列) を返す。"""
    d = path if isinstance(path, dict) else json.load(open(path))
    cards = []
    for c, n in d["deck"].items():
        cards += [c] * n
    return d, cards


def side(path, rng, hand_size=4):
    d, cards = load_deck(path)
    rng.shuffle(cards)
    s = {"hero": d["hero"], "weapons": d.get("weapons", []), "equip": d["equip"],
         "deck": cards[hand_size:], "hand": cards[:hand_size]}
    # v2: CC の Levia は runner がインベントリに Levia, Redeemed を入れる（変身の YESNO が出る）。エンジンは変身を扱わないので、
    # デッキの "inventory"（既定は空）を明示して渡す（runner.php の "inventory"）
    if d["hero"] == "levia_shadowborn_abomination" or "inventory" in d:
        s["inventory"] = d.get("inventory", [])
    return s


def scenario(deck1, deck2, seed, first=None):
    rng = random.Random(seed)
    p1 = side(deck1, rng)
    p2 = side(deck2, rng)
    return {"p1": p1, "p2": p2, "first": first or rng.choice([1, 2]), "format": "cc", "turn": 0, "talishar": []}


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("deck1")
    ap.add_argument("deck2", nargs="?")
    ap.add_argument("--seed", type=int, default=0)
    ap.add_argument("--first", type=int, choices=[1, 2])
    a = ap.parse_args()
    print(json.dumps(scenario(a.deck1, a.deck2 or a.deck1, a.seed, a.first)))
