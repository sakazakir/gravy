#!/usr/bin/env python3
"""data/cards.json と data/pool.txt から engine/src/cards_gen.rs（カード表）を生成する。

使い方: python3 tools/gen_cards.py   （生成物もコミットする。エンジンは JSON を実行時に読まない）
カード ID（u8）は pool.txt の並び順に 1 から振る（0 は「なし」）。
"""
import json
import os

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def main():
    cards = {c["id"]: c for c in json.load(open(os.path.join(ROOT, "data/cards.json")))}
    pool = [l.strip() for l in open(os.path.join(ROOT, "data/pool.txt")) if l.strip() and not l.startswith("#")]
    out = []
    w = out.append
    w("// 自動生成（tools/gen_cards.py）。手で書き換えない。")
    w("// カード ID は data/pool.txt の並び順（1 から）。0 は「なし」。")
    w("#![allow(dead_code)]")
    w("")
    w("use crate::types::CardInfo;")
    w("")
    w(f"pub const N_CARDS: usize = {len(pool) + 1};")
    for i, cid in enumerate(pool):
        w(f"pub const {cid.upper()}: u8 = {i + 1};")
    w("")
    w("pub static CARDS: [CardInfo; N_CARDS] = [")
    w('    CardInfo { id: "", name: "", ty: 0, sub: 0, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0 },')
    TY = {"C": "TY_HERO", "E": "TY_EQUIP", "T": "TY_TOKEN", "A": "TY_ACTION", "AA": "TY_ATTACK", "DR": "TY_DR", "B": "TY_BLOCK", "R": "TY_RESOURCE"}
    SUB = {"": "SUB_NONE", "Head": "SUB_HEAD", "Off-Hand": "SUB_OFFHAND", "Chest": "SUB_CHEST", "Arms": "SUB_ARMS", "Legs": "SUB_LEGS",
           "Item": "SUB_ITEM", "Ally": "SUB_ALLY", "Aura": "SUB_AURA", "Block": "SUB_NONE", "Gem": "SUB_NONE"}
    for cid in pool:
        c = cards[cid]
        cls = c["class"].split(",")
        name = c["name"].replace('"', '\\"')
        w(f'    CardInfo {{ id: "{cid}", name: "{name}", ty: crate::types::{TY[c["type"]]}, sub: crate::types::{SUB[c["subtype"]]}, '
          f'pirate: {str("PIRATE" in cls).lower()}, necro: {str("NECROMANCER" in cls).lower()}, cost: {c["cost"]}, pitch: {c["pitch"]}, '
          f'power: {c["power"]}, block: {c["block"]}, go_again: {str(c["go_again"]).lower()}, watery_grave: {str(c["watery_grave"]).lower()}, '
          f'high_tide: {str(c["high_tide"]).lower()}, blade_break: {str(c["blade_break"]).lower()}, battleworn: {str(c["battleworn"]).lower()}, '
          f'ally_health: {c["ally_health"] if c["subtype"] == "Ally" or c["type"] == "C" else 0} }},')
    w("];")
    w("")
    w("/// Talishar の文字列 ID からカード ID を引く（設定・照合用。対局の経路では使わない）。")
    w("pub fn card_by_id(s: &str) -> Option<u8> {")
    w("    match s {")
    for i, cid in enumerate(pool):
        w(f'        "{cid}" => Some({i + 1}),')
    w("        _ => None,")
    w("    }")
    w("}")
    path = os.path.join(ROOT, "engine/src/cards_gen.rs")
    open(path, "w").write("\n".join(out) + "\n")
    print("wrote", path, len(pool), "cards")


if __name__ == "__main__":
    main()
