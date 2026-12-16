#!/usr/bin/env python3
"""カード表の生成: プールの一覧（複数）と data/cards.json から engine/src/cards_gen.rs を作る。

使い方:
  python3 tools/gen_cards.py           # data/cards.json → engine/src/cards_gen.rs（生成物もコミットする）
  python3 tools/gen_cards.py --dump    # 先に Talishar からスタッツを取り直して data/cards.json を全プールぶんに更新する
                                       # （php tools/talishar/dump_cards.php /tmp/Talishar を呼ぶ。TALISHAR=... で場所を変えられる）
  python3 tools/gen_cards.py --pad 3800  # 確かめる用（コミットしない）: 先頭に空の行を 3800 個入れて、カード ID を大きい値にずらす
                                       # （u16 のカード ID の符号化を確かめる。replay・cargo test を流して元に戻す）

カード ID（types::CardId = u16）は POOLS の順（data/pool.txt → data/pool_v11.txt → …）にファイルの並びで 1 から振る（0 は「なし」）。
**既存のカードの ID は変えない**: 新しいプールは一覧の後ろに足し、プールの中の並びも後ろに足すだけにする。
ID の上限は 0xFFB = 4091（types::MAX_CARD_ID。行動の引数・選択肢の添字の 12 ビット。0xFFC..=0xFFE は誘発の順番の鍵）。

カードごとの処理のモジュール（FAMILY の表、FAM_* の定数）は data/card_family.txt から（無いカードは base = 0）。

cards.json の各カードに `implemented`（エンジンが効果を実装済みか）と `pool`（最初に出てきたプールの名前）を持たせる。
`implemented` は --dump で取り直しても前の値を残す（新しいカードは data/pool.txt のものだけ true、それ以外は false）。
カードを実装したら cards.json の `implemented` を true にして、このスクリプトを流し直す。
"""
import json
import os
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
# (名前, ファイル)。後ろに足すだけ（並べ替えると ID が変わる）
POOLS = [("v1", "data/pool.txt"), ("v11", "data/pool_v11.txt"), ("v2", "data/pool_levia.txt"), ("v3", "data/pool_viserai.txt")]
# カード ID の上限（types::MAX_CARD_ID = 0xFFB。行動の引数・選択肢の添字の 12 ビット。0xFFC..=0xFFE は誘発の順番の鍵）
MAX_CARD_ID = 0xFFA  # v3 担当 N: 0xFFB は誘発の順番の鍵 "USURPED"

TY = {"C": "TY_HERO", "E": "TY_EQUIP", "T": "TY_TOKEN", "A": "TY_ACTION", "AA": "TY_ATTACK", "DR": "TY_DR", "B": "TY_BLOCK", "R": "TY_RESOURCE",
      "W": "TY_WEAPON", "I": "TY_INSTANT", "AR": "TY_AR"}
# サブタイプ。"Block"（Block カードの印）は型 B で分かるので SUB_NONE のまま（v1 の挙動を変えない）
SUB = {"": "SUB_NONE", "Head": "SUB_HEAD", "Off-Hand": "SUB_OFFHAND", "Chest": "SUB_CHEST", "Arms": "SUB_ARMS", "Legs": "SUB_LEGS",
       "Item": "SUB_ITEM", "Ally": "SUB_ALLY", "Aura": "SUB_AURA", "Block": "SUB_NONE", "Gem": "SUB_GEM",
       # v2（Levia）: Hexagore（武器 Flail）、Blasmophet（トークンの Demon Ally。Ally として扱う）
       "Flail": "SUB_FLAIL", "Demon,Ally": "SUB_ALLY",
       # v3（Viserai）: 武器の Sword（Reaping Blade・Seven Sin Nebula）。変身後のヒーロー Viserai, Usurper のサブタイプ "Demon" は
       # ヒーローなので SUB_NONE（Ally ではない）
       "Sword": "SUB_SWORD", "Demon": "SUB_NONE"}
# "NONE" はクラスなし（Soul Harvest などの Shadow だけのカード）
CLASS_BITS = {"PIRATE": "CL_PIRATE", "NECROMANCER": "CL_NECRO", "GENERIC": "CL_GENERIC", "BRUTE": "CL_BRUTE", "RUNEBLADE": "CL_RUNEBLADE", "NONE": None}
# タレント（CardTalent）。"NONE" はなし
TALENT_BITS = {"SHADOW": "TL_SHADOW", "NONE": None}


FAMILY_FILE = "data/card_family.txt"


def read_families(order):
    """data/card_family.txt → (モジュール名の並び（base を除く）, {カード ID 文字列: 番号})。番号は base = 0、節の順に 1 から。"""
    names, fam = [], {}
    known = {cid for cid, _ in order}
    cur = None
    for raw in open(os.path.join(ROOT, FAMILY_FILE)):
        l = raw.strip()
        if not l or l.startswith("#"):
            continue
        if l.startswith("[") and l.endswith("]"):
            cur = l[1:-1]
            if cur in names or cur == "base":
                sys.exit(f"{FAMILY_FILE}: 節 {cur} が重複")
            names.append(cur)
            continue
        if cur is None:
            sys.exit(f"{FAMILY_FILE}: 節の前にカード {l}")
        if l not in known:
            sys.exit(f"{FAMILY_FILE}: プールに無いカード {l}")
        if l in fam:
            sys.exit(f"{FAMILY_FILE}: カード {l} が 2 つの節にある")
        fam[l] = len(names)
    return names, fam


def read_pool(path):
    return [l.strip() for l in open(os.path.join(ROOT, path)) if l.strip() and not l.startswith("#")]


def pool_order():
    """[(カード ID 文字列, プール名)]。重複は最初の 1 回だけ。"""
    seen = set()
    out = []
    for name, path in POOLS:
        for cid in read_pool(path):
            if cid not in seen:
                seen.add(cid)
                out.append((cid, name))
    return out


def dump(order):
    """Talishar の関数からスタッツを取り直し、data/cards.json を全プールぶんに書き直す（implemented は残す）。"""
    tal = os.environ.get("TALISHAR", "/tmp/Talishar")
    php = os.path.join(ROOT, "tools/talishar/dump_cards.php")
    inp = "\n".join(cid for cid, _ in order) + "\n"
    r = subprocess.run(["php", php, tal], input=inp, capture_output=True, text=True, check=True)
    fresh = {c["id"]: c for c in json.loads(r.stdout)}
    path = os.path.join(ROOT, "data/cards.json")
    old = {c["id"]: c for c in json.load(open(path))} if os.path.exists(path) else {}
    out = []
    for cid, pool in order:
        c = dict(fresh[cid])
        if not c.get("name"):
            sys.exit(f"Talishar にカード {cid} が無い")
        c["pool"] = pool
        c["implemented"] = bool(old.get(cid, {}).get("implemented", pool == "v1"))
        out.append(c)
    with open(path, "w") as f:
        f.write(json.dumps(out, indent=4, ensure_ascii=False) + "\n")
    print("wrote", path, len(out), "cards")


def fam_const(names, i):
    return "FAM_BASE" if i == 0 else f"FAM_{names[i - 1].upper()}"


def rs_bool(x):
    return "true" if x else "false"


def gen(order, pad=0):
    fam_names, fam = read_families(order)
    cards = {c["id"]: c for c in json.load(open(os.path.join(ROOT, "data/cards.json")))}
    missing = [cid for cid, _ in order if cid not in cards]
    if missing:
        sys.exit(f"data/cards.json に無いカード（--dump で取り直す）: {missing}")
    if len(order) + pad > MAX_CARD_ID:
        sys.exit(f"カードが {len(order)} 枚（+ 空の行 {pad}）: ID の上限 {MAX_CARD_ID} を超える")
    out = []
    w = out.append
    w("// 自動生成（tools/gen_cards.py）。手で書き換えない。")
    w("// カード ID は tools/gen_cards.py の POOLS の順（data/pool.txt → data/pool_v11.txt → data/pool_levia.txt → data/pool_viserai.txt）に 1 から。0 は「なし」。")
    w("// 既存のカードの ID は変えない（新しいカードは後ろに足す）。ID の上限は 0xFFB（types::MAX_CARD_ID）。")
    if pad:
        w(f"// 確かめる用（--pad {pad}）: ID 1..={pad} は空の行。コミットしない。")
    w("#![allow(dead_code)]")
    w("")
    w("use crate::types::*;")
    w("")
    w(f"pub const N_CARDS: usize = {len(order) + 1 + pad};")
    w(f"/// v1（data/pool.txt）のカードの数（ID 1..=N_V1）")
    w(f"pub const N_V1: usize = {sum(1 for _, p in order if p == 'v1') + pad};")
    w(f"/// v1.1 までのカードの数（ID 1..=N_V11。v2 = Levia のカードはその後ろ）")
    w(f"pub const N_V11: usize = {sum(1 for _, p in order if p in ('v1', 'v11')) + pad};")
    w(f"/// v2 までのカードの数（ID 1..=N_V2。v3 = Viserai のカード data/pool_viserai.txt はその後ろ）")
    w(f"pub const N_V2: usize = {sum(1 for _, p in order if p in ('v1', 'v11', 'v2')) + pad};")
    for i, (cid, _) in enumerate(order):
        w(f"pub const {cid.upper()}: CardId = {i + 1 + pad};")
    w("")
    w(f"/// カードの処理のモジュール（FAMILY。{FAMILY_FILE} の節の順。base = engine/src/cards/mod.rs が直接書くカード）")
    w("pub const FAM_BASE: u8 = 0;")
    for i, n in enumerate(fam_names):
        w(f"pub const FAM_{n.upper()}: u8 = {i + 1};")
    w(f"pub const N_FAM: usize = {len(fam_names) + 1};")
    w(f"pub const FAM_NAMES: [&str; N_FAM] = [\"base\", {', '.join(chr(34) + n + chr(34) for n in fam_names)}];")
    w("")
    w("pub static CARDS: [CardInfo; N_CARDS] = [")
    w('    CardInfo { id: "", name: "", ty: 0, sub: 0, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: -1, go_again: false, '
      'watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: 0, legendary: false, '
      'temper: false, blood_debt: false, talent: 0, implemented: false },')
    for _ in range(pad):
        w('    CardInfo { id: "", name: "", ty: 0, sub: 0, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: -1, go_again: false, '
          'watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: 0, legendary: false, '
          'temper: false, blood_debt: false, talent: 0, implemented: false },')
    for cid, _ in order:
        c = cards[cid]
        cls = [x for x in c["class"].split(",") if x]
        unknown = [x for x in cls if x not in CLASS_BITS]
        if unknown:
            sys.exit(f"{cid}: 知らないクラス {unknown}（CLASS_BITS と types.rs の CL_* に足す）")
        if c["subtype"] not in SUB:
            sys.exit(f"{cid}: 知らないサブタイプ {c['subtype']!r}（SUB と types.rs の SUB_* に足す）")
        name = c["name"].replace('"', '\\"')
        color = c["pitch"] if c["pitch"] in (1, 2, 3) else 0  # Talishar の ColorContains はピッチ値で決まる
        cl = " | ".join(CLASS_BITS[x] for x in cls if CLASS_BITS[x]) or "0"
        tls = [x for x in c.get("talent", "NONE").split(",") if x]
        if any(x not in TALENT_BITS for x in tls):
            sys.exit(f"{cid}: 知らないタレント {tls}（TALENT_BITS と types.rs の TL_* に足す）")
        tl = " | ".join(TALENT_BITS[x] for x in tls if TALENT_BITS[x]) or "0"
        health = c["ally_health"] if SUB[c["subtype"]] == "SUB_ALLY" or c["type"] == "C" else 0
        w(f'    CardInfo {{ id: "{cid}", name: "{name}", ty: {TY[c["type"]]}, sub: {SUB[c["subtype"]]}, '
          f'pirate: {rs_bool("PIRATE" in cls)}, necro: {rs_bool("NECROMANCER" in cls)}, cost: {c["cost"]}, pitch: {c["pitch"]}, '
          f'power: {c["power"]}, block: {c["block"]}, go_again: {rs_bool(c["go_again"])}, watery_grave: {rs_bool(c["watery_grave"])}, '
          f'high_tide: {rs_bool(c["high_tide"])}, blade_break: {rs_bool(c["blade_break"])}, battleworn: {rs_bool(c["battleworn"])}, '
          f'ally_health: {health}, color: {color}, class: {cl}, legendary: {rs_bool(c["legendary"])}, temper: {rs_bool(c["temper"])}, '
          f'blood_debt: {rs_bool(c.get("blood_debt", False))}, talent: {tl}, implemented: {rs_bool(c.get("implemented", False))} }},')
    w("];")
    w("")
    allies = [cid for cid, _ in order if SUB[cards[cid]["subtype"]] == "SUB_ALLY"]
    equips = [cid for cid, _ in order if cards[cid]["type"] in ("C", "E", "W")]
    w("/// カード ID → 処理のモジュール（FAM_*）。大きさ ID_TBL = N_CARDS + 1 の表で、添字は `types::tix`（カード ID そのもの、")
    w("/// 表に無い ID は最後の行 = base。`game::family`。境界の確認が要らない）。")
    w("pub static FAMILY: [u8; ID_TBL] = [")
    fams = ["FAM_BASE"] * (1 + pad) + [fam_const(fam_names, fam.get(cid, 0)) for cid, _ in order] + ["FAM_BASE"]
    for i in range(0, len(fams), 8):
        w("    " + ", ".join(fams[i:i + 8]) + ",")
    w("];")
    w("")
    w("/// 表にある Ally のカード（ID 順）。観測の Ally の one-hot の並び。")
    w(f"pub const ALLY_CARDS: [CardId; {len(allies)}] = [{', '.join(a.upper() for a in allies)}];")
    w("/// 表にあるヒーロー・武器・装備のカード（ID 順）。観測の装備スロットの one-hot の並び。")
    w(f"pub const EQUIP_CARDS: [CardId; {len(equips)}] = [{', '.join(a.upper() for a in equips)}];")
    w("")
    w("/// Talishar の文字列 ID からカード ID を引く（設定・照合用。対局の経路では使わない）。")
    w("pub fn card_by_id(s: &str) -> Option<CardId> {")
    w("    match s {")
    for i, (cid, _) in enumerate(order):
        w(f'        "{cid}" => Some({i + 1 + pad}),')
    w("        _ => None,")
    w("    }")
    w("}")
    path = os.path.join(ROOT, "engine/src/cards_gen.rs")
    open(path, "w").write("\n".join(out) + "\n")
    n_impl = sum(1 for cid, _ in order if cards[cid].get("implemented"))
    print("wrote", path, len(order), "cards,", n_impl, "implemented")


def main():
    order = pool_order()
    if "--dump" in sys.argv:
        dump(order)
    pad = int(sys.argv[sys.argv.index("--pad") + 1]) if "--pad" in sys.argv else 0
    gen(order, pad)


if __name__ == "__main__":
    main()
