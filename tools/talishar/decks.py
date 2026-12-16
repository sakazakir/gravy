"""record.py のデッキの選び方: 複数のデッキから局ごと・席ごとに選ぶ、入れ替えデッキを作る、合法性を確かめる。

- プール: data/pool.txt ∪ data/pool_v11.txt（入れ替えの候補。v2 の Levia のプール data/pool_levia.txt と v3 の Viserai のプール
  data/pool_viserai.txt は check_deck だけが見る）。
  カードの種類・部位・Legendary・クラス・タレントは tools/talishar/pool_meta.json
  （`cat data/pool.txt data/pool_v11.txt data/pool_levia.txt data/pool_viserai.txt | php tools/talishar/dump_cards.php /tmp/Talishar > tools/talishar/pool_meta.json`）。
- 入れ替えデッキ: 基本のリストから k 枚（0〜swap_max の一様）を抜き、プールの他のメインのカードを足す（同名 3 枚まで、
  Legendary は 1 枚）。メインは 60 枚にそろえる（基本が 60 枚を超えるときは無作為に抜く）。装備は部位ごとに候補から一様に選ぶ（部位の重複なし）。
- runner.php はデッキの合法性を確かめないので、ここで守る（check_deck）。
- 合法性の規則の正は Rust（`pyenv/src/gravy_adapter.rs` の `parse_side`。VecEnv が使う）。ここはその写しで、数（枚数の上限・
  同名の上限・Ally の上限）は Rust のソースの定数を読む（`rules()`。pyenv をビルドしなくても動くように、ビルドした
  モジュールではなくソースから）。禁止カードは data/banned_cc.txt。**違いは 2 つ**: Talishar で記録するための道具なので、
  エンジンの今の容量による制約は見ない — (1) エンジンが未実装のカード（プールにはある）も許す（カードを実装する前に記録を取るため）、
  (2) Ally のカードの枚数の上限（エンジンの MAX_ALLY = 24。CC の規則ではない）を check_deck は見ない（基本のリストは人間の
  リストそのままで、Ally は 12〜21 枚）。ただし入れ替え（swap_deck）は Ally を上限より多くしない（エンジンが受け付けない
  デッキの記録は照合に使えないため。上限に届いているデッキには Ally を足さない）。
  食い違わないことは train/tests/test_decks.py が確かめる。
"""
import collections
import functools
import glob
import json
import os
import re

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
SLOTS = ["Head", "Chest", "Arms", "Legs", "Off-Hand"]
MAIN_SIZE = 60


def _rust_const(path, name, ty="usize"):
    m = re.search(rf"pub const {name}: {ty} = (\d+);", open(os.path.join(ROOT, path)).read())
    if not m:
        raise RuntimeError(f"{path} に定数 {name} が見つからない")
    return int(m.group(1))


@functools.lru_cache(maxsize=1)
def rules():
    """デッキの規則の数（Rust のソースから）と禁止カード。キーは gravy_py.gravy_deck_rules() と同じ。"""
    ga = "pyenv/src/gravy_adapter.rs"
    banned = []
    for l in open(os.path.join(ROOT, "data", "banned_cc.txt")):
        l = l.split("#", 1)[0].strip()
        if l:
            banned.append(l)
    return {"min_cards": _rust_const(ga, "CC_MIN_CARDS"), "max_cards": _rust_const("engine/src/game.rs", "MAX_DECK"),
            "max_copies": _rust_const(ga, "MAX_COPIES"), "max_legendary_copies": _rust_const(ga, "MAX_LEGENDARY_COPIES"),
            "max_equip": _rust_const(ga, "MAX_EQUIP"), "max_ally_cards": _rust_const("engine/src/game.rs", "MAX_ALLY"),
            "max_weapons": _rust_const(ga, "MAX_WEAPONS"),
            "generic_class": _rust_const("engine/src/types.rs", "CL_GENERIC", "u8"),
            "banned": banned}


ENGINE_MAX_DECK = rules()["max_cards"]   # engine/src/game.rs MAX_DECK（record.py が読む）


def read_pool(name):
    out = []
    for l in open(os.path.join(ROOT, "data", name)):
        l = l.strip()
        if l and not l.startswith("#"):
            out.append(l)
    return out


def meta():
    return {c["id"]: c for c in json.load(open(os.path.join(HERE, "pool_meta.json")))}


def pool_ids(which="all"):
    """which: v1（pool.txt）、v11（pool_v11.txt）、all（両方）、v2（pool_levia.txt）、v3（pool_viserai.txt）、
    またはカード ID のカンマ区切り（プールの中のものだけ）。"""
    if which == "v2":
        return read_pool("pool_levia.txt")
    if which == "v3":
        return read_pool("pool_viserai.txt")
    if "," in which or (which not in ("v1", "v11", "all", "v2", "v3")):
        allp = pool_ids("all")
        return [c for c in which.split(",") if c in allp]
    if which == "v1":
        return read_pool("pool.txt")
    if which == "v11":
        return read_pool("pool_v11.txt")
    return read_pool("pool.txt") + [c for c in read_pool("pool_v11.txt") if c not in read_pool("pool.txt")]


def is_main(c):
    return c["type"] not in ("C", "E", "T", "W")


def main_cards(which="all"):
    m = meta()
    return [c for c in pool_ids(which) if c in m and is_main(m[c])]


def equip_by_slot(which="all"):
    m = meta()
    out = collections.defaultdict(list)
    for c in pool_ids(which):
        if c in m and m[c]["type"] == "E":
            out[m[c]["subtype"]].append(c)
    return dict(out)


def limit(cid, m):
    R = rules()
    return R["max_legendary_copies"] if m[cid]["legendary"] else R["max_copies"]


def is_ally(cid, m):
    return cid in m and m[cid].get("subtype") == "Ally"


def n_allies(d, m):
    """デッキのメインの Ally のカードの枚数（VecEnv の上限 rules()["max_ally_cards"] と比べる用。check_deck は見ない）。"""
    return sum(k for c, k in d["deck"].items() if k > 0 and is_ally(c, m))


def deck_paths(specs):
    """ディレクトリ（中の *.json）かファイルの列 → デッキのパスの列（並びは名前順で決まる）。"""
    out = []
    for s in specs:
        if os.path.isdir(s):
            out += sorted(glob.glob(os.path.join(s, "*.json")))
        else:
            out.append(s)
    return out


def load(path):
    d = json.load(open(path))
    d["_file"] = os.path.relpath(path, ROOT) if os.path.isabs(path) else path
    return d


def _bits(s):
    return {x for x in (s or "").split(",") if x and x not in ("NONE", "GENERIC")}


def class_allowed(hero, c, m):
    """v2: カードのクラスがヒーローのクラスのどれか・Generic・クラスなしで、タレントがヒーローのタレントに含まれる（Rust の class_allowed）。"""
    if hero not in m or c not in m:
        return True
    cls = _bits(m[c].get("class"))
    return (not cls or bool(cls & _bits(m[hero].get("class")))) and _bits(m[c].get("talent")) <= _bits(m[hero].get("talent"))


def check_deck(d, sizes=(MAIN_SIZE,), pool=None):
    """デッキの合法性（Gravy の CC）。問題の文字列の列を返す（空なら合法）。規則は Rust の parse_side と同じ
    （ただし未実装のカードと Ally の枚数の上限は見ない。モジュールの説明）。sizes はメインの枚数として許す値（既定 60 枚ちょうど）。"""
    m = meta()
    R = rules()
    banned = set(R["banned"])
    pool = set(pool or (pool_ids("all") + pool_ids("v2") + pool_ids("v3"))) - banned
    bad = []
    h = d.get("hero")
    if h in banned or h not in pool or h not in m or m[h]["type"] != "C":
        bad.append(f"not a hero in pool: {h}")
    ws = d.get("weapons") or []
    if len(ws) > R["max_weapons"]:
        bad.append(f"too many weapons: {ws}")
    for w in ws:
        if w in banned or w not in pool or w not in m or m[w]["type"] != "W":
            bad.append(f"not a weapon in pool: {w}")
        elif not class_allowed(h, w, m):
            bad.append(f"class/talent not allowed: {w}")
    n = sum(d["deck"].values())
    if n not in sizes or n > R["max_cards"] or n < R["min_cards"]:
        bad.append(f"main size {n}")
    for c, k in d["deck"].items():
        if k <= 0:
            continue
        if c in banned:
            bad.append(f"banned in CC: {c}")
            continue
        if c not in pool or c not in m:
            bad.append(f"not in pool: {c}")
            continue
        if not is_main(m[c]):
            bad.append(f"not a main-deck card: {c}")
        if not class_allowed(h, c, m):
            bad.append(f"class/talent not allowed: {c}")
        if k > limit(c, m):
            bad.append(f"too many {c}: {k}")
    if len(d["equip"]) > R["max_equip"]:
        bad.append(f"too many equipment: {len(d['equip'])}")
    slots = collections.Counter()
    for e in d["equip"]:
        if e in banned or e not in pool or e not in m or m[e]["type"] != "E":
            bad.append(f"not an equipment in pool: {e}")
            continue
        if not class_allowed(h, e, m):
            bad.append(f"class/talent not allowed: {e}")
        slots[m[e]["subtype"]] += 1
    for s_, k in slots.items():
        if k > 1:
            bad.append(f"two equipment in slot {s_}")
    return bad


def swap_deck(base, rng, swap_max, swap_from="all", turn=None):
    """基本のリストから入れ替えデッキを作る。(デッキの辞書, 入れ替えの記録) を返す。

    turn（局と席の通し番号 2*seed+席）を渡すと、足すカードと装備を候補の列から順番に取る（続く seed で候補が均等に出る。
    少ない局数で全カード・全装備を出すため）。抜くカードと k は rng で無作為。turn が None なら足すカード・装備も無作為。"""
    m = meta()
    cards = []
    for c, k in sorted(base["deck"].items()):
        cards += [c] * k
    trimmed = []
    while len(cards) > MAIN_SIZE:
        trimmed.append(cards.pop(rng.randrange(len(cards))))
    cand = main_cards(swap_from)
    k = rng.randint(0, swap_max)
    if not cand:
        k = 0  # 足す候補にメインのカードが無い（--swap-from が装備だけ）: 装備だけ入れ替える
    swaps = []
    pos = None if (turn is None or not cand) else (turn * max(1, (swap_max + 1) // 2)) % len(cand)
    ally_cap = rules()["max_ally_cards"]
    for _ in range(k):
        cnt = collections.Counter(cards)
        if not any(cnt[c] < limit(c, m) for c in cand):
            break  # 候補が全部上限（同名 3 枚・Legendary 1 枚）に達した: 候補が少ないときはここで止める
        out = cards.pop(rng.randrange(len(cards)))
        cnt = collections.Counter(cards)
        n_ally = sum(v for c, v in cnt.items() if is_ally(c, m))

        def ok(c):
            # 同名の上限と、Ally の枚数の上限（エンジンの MAX_ALLY。超えるデッキはエンジンが受け付けない）
            return c != out and cnt[c] < limit(c, m) and (n_ally < ally_cap or not is_ally(c, m))

        if not any(ok(c) for c in cand):
            cards.append(out)  # 抜いたカードしか候補が残っていない: 戻して止める
            break
        if pos is None:
            new = rng.choice([c for c in cand if ok(c)])
        else:
            while True:
                new = cand[pos % len(cand)]
                pos += 1
                if ok(new):
                    break
        cards.append(new)
        swaps.append([out, new])
    if swap_from in ("v1", "v11", "all"):
        slots = equip_by_slot("all")
    else:
        # --swap-from がカード ID の列のとき: 装備の候補は v1 の装備と、列にある装備だけ
        # （列に無い v1.1 の装備を混ぜない。カードを実装している途中に、自分のカードだけの記録を作るため）
        listed = set(pool_ids(swap_from))
        v1 = equip_by_slot("v1")
        slots = {sl: [c for c in lst if c in listed or c in v1.get(sl, [])] for sl, lst in equip_by_slot("all").items()}
    equip = [(rng.choice(slots[s]) if turn is None else slots[s][turn % len(slots[s])]) for s in SLOTS if slots.get(s)]
    cnt = collections.Counter(cards)
    d = {"name": f"swap({base.get('_file', base.get('name', '?'))}, k={k})", "hero": base["hero"], "weapons": [],
         "equip": equip, "deck": dict(sorted(cnt.items(), key=lambda kv: (-kv[1], kv[0])))}
    info = {"base": base.get("_file", base.get("name")), "k": k, "swaps": swaps, "trimmed": trimmed, "equip": equip}
    return d, info


def pick_decks(seed, rng, paths, swap_max=None, swap_from="all", rotate=True):
    """局の両席のデッキ。(d1, d2, 記録) を返す。swap_max が None なら基本のリストをそのまま使う。"""
    sides, info = [], {}
    for j, p in enumerate(("p1", "p2")):
        base = load(paths[rng.randrange(len(paths))])
        if swap_max is None:
            d, i = base, {"base": base["_file"]}
        else:
            d, i = swap_deck(base, rng, swap_max, swap_from, turn=2 * seed + j if rotate else None)
        bad = check_deck(d, sizes=(MAIN_SIZE,) if swap_max is not None else range(MAIN_SIZE, ENGINE_MAX_DECK + 1))
        if bad:
            raise ValueError(f"seed {seed} {p}: illegal deck {d.get('name')}: {bad}")
        sides.append({k: v for k, v in d.items() if not k.startswith("_")})
        info[p] = i
    return sides[0], sides[1], info
