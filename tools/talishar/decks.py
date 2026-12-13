"""record.py のデッキの選び方: 複数のデッキから局ごと・席ごとに選ぶ、入れ替えデッキを作る、合法性を確かめる。

- プール: data/pool.txt ∪ data/pool_v11.txt。カードの種類・部位・Legendary は tools/talishar/pool_meta.json
  （`cat data/pool.txt data/pool_v11.txt | php tools/talishar/dump_cards.php /tmp/Talishar > tools/talishar/pool_meta.json`）。
- 入れ替えデッキ: 基本のリストから k 枚（0〜swap_max の一様）を抜き、プールの他のメインのカードを足す（同名 3 枚まで、
  Legendary は 1 枚）。メインは 60 枚にそろえる（基本が 60 枚を超えるときは無作為に抜く）。装備は部位ごとに候補から一様に選ぶ（部位の重複なし）。
- runner.php はデッキの合法性を確かめないので、ここで守る（check_deck）。
"""
import collections
import glob
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
SLOTS = ["Head", "Chest", "Arms", "Legs", "Off-Hand"]
MAIN_SIZE = 60
ENGINE_MAX_DECK = 80   # engine/src/game.rs MAX_DECK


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
    """which: v1（pool.txt）、v11（pool_v11.txt）、all（両方）、またはカード ID のカンマ区切り（プールの中のものだけ）。"""
    if "," in which or (which not in ("v1", "v11", "all")):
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
    return 1 if m[cid]["legendary"] else 3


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


def check_deck(d, sizes=(MAIN_SIZE,), pool=None):
    """デッキの合法性（Gravy の CC）。問題の文字列の列を返す（空なら合法）。"""
    m = meta()
    pool = set(pool or pool_ids("all"))
    bad = []
    n = sum(d["deck"].values())
    if n not in sizes:
        bad.append(f"main size {n}")
    for c, k in d["deck"].items():
        if c not in pool or c not in m:
            bad.append(f"not in pool: {c}")
            continue
        if not is_main(m[c]):
            bad.append(f"not a main-deck card: {c}")
        if k > limit(c, m):
            bad.append(f"too many {c}: {k}")
    slots = collections.Counter()
    for e in d["equip"]:
        if e not in pool or e not in m or m[e]["type"] != "E":
            bad.append(f"not an equipment in pool: {e}")
            continue
        slots[m[e]["subtype"]] += 1
    for s, k in slots.items():
        if k > 1:
            bad.append(f"two equipment in slot {s}")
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
    for _ in range(k):
        cnt = collections.Counter(cards)
        if not any(cnt[c] < limit(c, m) for c in cand):
            break  # 候補が全部上限（同名 3 枚・Legendary 1 枚）に達した: 候補が少ないときはここで止める
        out = cards.pop(rng.randrange(len(cards)))
        cnt = collections.Counter(cards)
        if not any(c != out and cnt[c] < limit(c, m) for c in cand):
            cards.append(out)  # 抜いたカードしか候補が残っていない: 戻して止める
            break
        if pos is None:
            new = rng.choice([c for c in cand if c != out and cnt[c] < limit(c, m)])
        else:
            while True:
                new = cand[pos % len(cand)]
                pos += 1
                if new != out and cnt[new] < limit(new, m):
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
