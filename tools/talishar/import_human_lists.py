#!/usr/bin/env python3
"""人間の Gravy リスト（Talishar の CC の集計済みファイル）を data/decks/ のデッキ JSON に取り込む。

使い方:
  python3 tools/talishar/import_human_lists.py                       # data/decks/human_1207/ に上位 40 リストと INDEX.md
  python3 tools/talishar/import_human_lists.py --top 40 --report     # 集計（プールで賄える割合、足りないカード）だけ出す

- 出どころ: /mnt/project-files/runs/talishar_data/cc_lists/cc_2026-12-*.jsonl.gz の 12/7〜12/12（禁止改定後）。
  1 行 1 デッキ（hero、deck: {カード ID: 枚数}、eq: 装備（ヒーローを含む）、res: 1 勝ち／0 負け）。
- 同じリスト（メインと装備が同じ）をまとめ、使用回数の多い順（同数は勝ち数の多い順、次にリストの中身の順）に並べ、
  プール（data/pool.txt ∪ data/pool_v11.txt）で全カードが賄えるものから上位 --top 件を書く。
- 人間のリストは「相手のデッキ」「候補プールの出どころ」として使う。学習の教師にはしない。プレイヤー名（p）は書かない。
"""
import argparse
import collections
import glob
import gzip
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
SRC = "/mnt/project-files/runs/talishar_data/cc_lists/"
HERO = "gravy_bones_shipwrecked_looter"
SLOT_ORDER = ["Head", "Chest", "Arms", "Legs", "Off-Hand"]
ENGINE_MAX_DECK = 64   # engine/src/game.rs MAX_DECK（開始時の手札を引く前のメインがこれを超えると入らない）


def read_pool(*names):
    out = []
    for n in names:
        for l in open(os.path.join(ROOT, "data", n)):
            l = l.strip()
            if l and not l.startswith("#"):
                out.append(l)
    return out


def load_rows(d0="2026-12-07", d1="2026-12-12"):
    rows = []
    for f in sorted(glob.glob(os.path.join(SRC, "cc_2026-12-*.jsonl.gz"))):
        day = os.path.basename(f)[3:13]
        if not (d0 <= day <= d1):
            continue
        for l in gzip.open(f, "rt"):
            r = json.loads(l)
            if r.get("hero") == HERO and r.get("deck"):
                rows.append(r)
    return rows


def group(rows):
    g = collections.defaultdict(list)
    for r in rows:
        eq = tuple(sorted(e for e in r["eq"] if e not in (HERO, "NONE00")))
        g[(tuple(sorted(r["deck"].items())), eq)].append(r)
    return sorted(g.items(), key=lambda kv: (-len(kv[1]), -sum(x["res"] for x in kv[1]), kv[0]))


def slot_of(card, meta):
    return meta.get(card, {}).get("subtype", "")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--top", type=int, default=40)
    ap.add_argument("--out", default=os.path.join(ROOT, "data/decks/human_1207"))
    ap.add_argument("--report", action="store_true", help="集計だけ出し、ファイルは書かない")
    a = ap.parse_args()
    v1 = set(read_pool("pool.txt"))
    pool = v1 | set(read_pool("pool_v11.txt"))
    meta = {c["id"]: c for c in json.load(open(os.path.join(HERE, "pool_meta.json")))}
    rows = load_rows()
    lists = group(rows)

    def cards(key):
        return set(dict(key[0])) | set(key[1])

    cov_rows = sum(len(v) for k, v in lists if cards(k) <= pool)
    cov_v1 = sum(len(v) for k, v in lists if cards(k) <= v1)
    cov_v1_main = sum(len(v) for k, v in lists if set(dict(k[0])) <= v1)
    cov_lists = sum(1 for k, v in lists if cards(k) <= pool)
    miss_rows, miss_lists = collections.Counter(), collections.Counter()
    for k, v in lists:
        for c in cards(k) - pool:
            miss_rows[c] += len(v)
            miss_lists[c] += 1
    report = [f"対局（デッキの登場）{len(rows)}、異なるリスト {len(lists)}",
              f"プール（{len(pool)} 枚）で全カードが賄える: 登場 {cov_rows}/{len(rows)}（{100 * cov_rows / len(rows):.1f}%）、"
              f"リスト {cov_lists}/{len(lists)}（{100 * cov_lists / len(lists):.1f}%）",
              f"v1 プール（{len(v1)} 枚）だけで賄える: 登場 {cov_v1}/{len(rows)}（{100 * cov_v1 / len(rows):.1f}%）",
              f"v1 プールでメインだけ賄える（装備は問わない）: 登場 {cov_v1_main}/{len(rows)}（{100 * cov_v1_main / len(rows):.1f}%）",
              "賄えないリストで足りないカードの上位（登場数／リスト数）:"]
    report += [f"  {c}: {n}／{miss_lists[c]}" for c, n in miss_rows.most_common(20)]
    print("\n".join(report))
    if a.report:
        return

    os.makedirs(a.out, exist_ok=True)
    for f in glob.glob(os.path.join(a.out, "h*.json")):
        os.remove(f)
    index = ["# 人間の Gravy リスト（Talishar CC、2026-12-07〜12-12、禁止改定後）",
             "",
             "`python3 tools/talishar/import_human_lists.py` が作る。相手のデッキ・候補プールの出どころとして使う（学習の教師にはしない）。",
             "同じリスト（メインと装備が同じ）をまとめ、使用回数の多い順に、プール（`data/pool.txt` ∪ `data/pool_v11.txt`）で全カードが賄える上位を置いた。",
             f"勝率は人間どうしの対局（相手のヒーローは問わない）。メインが {ENGINE_MAX_DECK} 枚を超えるリストはエンジン（`MAX_DECK`）に入らない（印 ×）。",
             "",
             "## 集計", ""] + ["- " + l if not l.startswith("  ") else "  - " + l.strip() for l in report] + [
             "",
             "## 一覧", "",
             "| file | 使用 | 勝-敗 | 勝率 | メイン | v1 プールだけ | 装備（頭・胴・腕・脚・オフハンド） | v1.1 の追加カード（枚数） |",
             "|---|---|---|---|---|---|---|---|"]
    n = 0
    for key, v in lists:
        if not cards(key) <= pool:
            continue
        n += 1
        deck = dict(key[0])
        eq = sorted(key[1], key=lambda c: (SLOT_ORDER.index(slot_of(c, meta)) if slot_of(c, meta) in SLOT_ORDER else 9, c))
        w = sum(x["res"] for x in v)
        size = sum(deck.values())
        name = (f"Gravy 人間リスト #{n:02d}（Talishar 12/7-12/12、使用 {len(v)} 回、{w} 勝 {len(v) - w} 敗、メイン {size} 枚。"
                f"相手用・候補プールの出どころ。学習の教師にはしない）")
        out = {"name": name, "hero": HERO, "weapons": [], "equip": eq,
               "deck": dict(sorted(deck.items(), key=lambda kv: (-kv[1], kv[0])))}
        fn = f"h{n:02d}.json"
        with open(os.path.join(a.out, fn), "w") as f:
            json.dump(out, f, indent=1, ensure_ascii=False)
            f.write("\n")
        extra = ", ".join(f"{c}×{k}" for c, k in sorted(deck.items()) if c not in v1)
        mark = "" if size <= ENGINE_MAX_DECK else " ×"
        index.append(f"| {fn} | {len(v)} | {w}-{len(v) - w} | {100 * w / len(v):.0f}% | {size}{mark} | "
                     f"{'○' if cards(key) <= v1 else '-'} | {', '.join(eq)} | {extra or '-'} |")
        if n >= a.top:
            break
    with open(os.path.join(a.out, "INDEX.md"), "w") as f:
        f.write("\n".join(index) + "\n")
    print(f"{n} リストを {a.out} に書いた")


if __name__ == "__main__":
    main()
