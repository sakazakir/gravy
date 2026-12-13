#!/usr/bin/env python3
"""人間の Gravy リスト（Talishar の CC の集計済みファイル）から、**ミラー（Gravy 対 Gravy）用の相手のリスト**を data/decks/ に取り込む。

使い方:
  python3 tools/talishar/import_human_lists.py            # data/decks/mirror_1207/ に m??.json・s???.json・INDEX.md、
                                                          # data/decks_meta/mirror_1207.json に重みと train/holdout の分け方
  python3 tools/talishar/import_human_lists.py --report   # 集計だけ出す（ファイルは書かない）

考え方（ユーザーの指示、2026-12-13）:
- FaB にはサイドボードがあり、特定の対面にしか効かないカード（Arcane Barrier の装備など）がある。相手を問わない全 Gravy リストの集計には
  それが混ざるので、**ミラーの対局で実際に使われたリストを優先**する（ファイル m??）。
- ミラーの対局は少ないので、**ほかの対面で使われた Gravy リストで補う**（ファイル s???）。ただしミラーに弱いカードが入っていないかを調べ、
  次の両方を満たすリストだけを使う:
  (1) 入っているカード（メインと装備）が全部、改定後のミラーの対局のリストに 1 回以上出ている。
  (2) ミラーで使用が少なすぎるカード（全 Gravy リストでの使用率に比べて、ミラーのリストでの使用が半分未満で、偶然では説明しにくいもの。underused()）を含まない。
- どちらも、エンジンのプール（data/pool.txt ∪ data/pool_v11.txt）で全カードが賄えるリストだけを書く（リストはそのまま。カードを差し替えない）。

出どころ: /mnt/project-files/runs/talishar_data/cc_lists/cc_2026-12-*.jsonl.gz の 12/7〜12/12（禁止改定後）。
  1 行 1 デッキ（hero、deck: {カード ID: 枚数}、eq: 装備（ヒーローを含む）、res: 1 勝ち／0 負け、seat、win: 勝った席）。
  1 局は「seat 1 の行、seat 2 の行」の順に並んでいる（game id は空なので、並びで組にする。両方の行の win が同じことを確かめる）。
- 最終確認用のリスト（holdout）を最初から分けておく（学習・探索で使うのは train だけ、最後の確認は holdout で）。
- デッキのディレクトリにはデッキの .json だけを置く（中の *.json を全部デッキとして読む道具があるため）。重みと分け方は data/decks_meta/ に置く。
人間のリストは「相手のデッキ」「探索の出発点」として使う。学習の教師にはしない。プレイヤー名（p）は書かない。
"""
import argparse
import collections
import glob
import gzip
import hashlib
import json
import math
import os

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
SRC = "/mnt/project-files/runs/talishar_data/cc_lists/"
HERO = "gravy_bones_shipwrecked_looter"
SLOT_ORDER = ["Head", "Chest", "Arms", "Legs", "Off-Hand"]
ENGINE_MAX_DECK = 80   # engine/src/game.rs MAX_DECK（メインがこれを超えるリストはエンジンに入らない）
MIRROR_SHARE = 0.5     # 学習・評価で相手を選ぶ重みのうち、ミラーのリストの合計（残りが補うリスト）。リストの中は使用回数に比例
HOLDOUT_EVERY = 3      # リストの 3 つに 1 つを最終確認用（holdout）にする（リストの中身のハッシュの順。作り直しても変わらない）


def read_pool(*names):
    out = []
    for n in names:
        for l in open(os.path.join(ROOT, "data", n)):
            l = l.strip()
            if l and not l.startswith("#"):
                out.append(l)
    return out


def load_games(d0, d1):
    """[(日付, seat 1 の行, seat 2 の行)]。並びで組にし、組になっていることを確かめる。"""
    out = []
    for f in sorted(glob.glob(os.path.join(SRC, "cc_2026-1*.jsonl.gz"))):
        day = os.path.basename(f)[3:13]
        if not (d0 <= day <= d1):
            continue
        rows = [json.loads(l) for l in gzip.open(f, "rt")]
        assert len(rows) % 2 == 0, f
        for i in range(0, len(rows), 2):
            a, b = rows[i], rows[i + 1]
            assert a["seat"] == 1 and b["seat"] == 2 and a["win"] == b["win"] and a["res"] + b["res"] == 1, (f, i)
            out.append((day, a, b))
    return out


def gravy_rows(games):
    """(ミラーの行, ほかの対面の行)。行 = (デッキの行, 相手のヒーロー)。"""
    mir, oth = [], []
    for _, a, b in games:
        for r, o in ((a, b), (b, a)):
            if r.get("hero") == HERO and r.get("deck"):
                (mir if o.get("hero") == HERO else oth).append((r, o.get("hero")))
    return mir, oth


def cards_of(r):
    return set(r["deck"]) | {e for e in r["eq"] if e not in (HERO, "NONE00")}


def key_of(r):
    return (tuple(sorted(r["deck"].items())), tuple(sorted(e for e in r["eq"] if e not in (HERO, "NONE00"))))


def group(rows):
    g = collections.defaultdict(list)
    for r, o in rows:
        g[key_of(r)].append((r, o))
    return sorted(g.items(), key=lambda kv: (-len(kv[1]), -sum(x[0]["res"] for x in kv[1]), kv[0]))


def binom_cdf(k, n, p):
    return sum(math.comb(n, i) * p ** i * (1 - p) ** (n - i) for i in range(k + 1))


def underused(mir_rows, all_rows, min_rate=0.02, alpha=0.05):
    """全 Gravy リストでの使用率から見て、ミラーのリストで少なすぎるカード（片側の二項検定。目安の表示用）。"""
    ua, um = collections.Counter(), collections.Counter()
    for r, _ in all_rows:
        for c in cards_of(r):
            ua[c] += 1
    for r, _ in mir_rows:
        for c in cards_of(r):
            um[c] += 1
    out = []
    for c, n in ua.most_common():
        p = n / len(all_rows)
        if p < min_rate:
            break
        pv = binom_cdf(um[c], len(mir_rows), p)
        if pv < alpha and um[c] / len(mir_rows) < 0.5 * p:
            out.append((c, p, um[c], pv))
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=os.path.join(ROOT, "data/decks/mirror_1207"))
    ap.add_argument("--report", action="store_true", help="集計だけ出し、ファイルは書かない")
    a = ap.parse_args()
    v1 = set(read_pool("pool.txt"))
    pool = v1 | set(read_pool("pool_v11.txt"))
    meta = {c["id"]: c for c in json.load(open(os.path.join(HERE, "pool_meta.json")))}

    post = load_games("2026-12-07", "2026-12-12")
    pre = load_games("2026-11-06", "2026-12-06")
    mir, oth = gravy_rows(post)
    mir_pre, oth_pre = gravy_rows(pre)
    seen = set().union(*[cards_of(r) for r, _ in mir])   # 改定後のミラーのリストに 1 回以上出たカード

    def usable(r):
        return cards_of(r) <= pool and sum(r["deck"].values()) <= ENGINE_MAX_DECK

    weak = underused(mir + mir_pre, mir + oth + mir_pre + oth_pre)
    weakset = {c for c, *_ in weak}
    mir_ok = [(r, o) for r, o in mir if usable(r)]
    elig1 = [(r, o) for r, o in oth if cards_of(r) <= seen]
    elig = [(r, o) for r, o in elig1 if not (cards_of(r) & weakset)]
    elig_ok = [(r, o) for r, o in elig if usable(r)]
    miss_mir, miss_elig = collections.Counter(), collections.Counter()
    for r, _ in mir:
        for c in cards_of(r) - pool:
            miss_mir[c] += 1
    for r, _ in elig:
        for c in cards_of(r) - pool:
            miss_elig[c] += 1
    opp_heroes = collections.Counter(o for _, o in elig_ok)

    def wr(rows):
        return 100 * sum(r["res"] for r, _ in rows) / max(1, len(rows))

    report = [
        f"改定後（12/7〜12/12）の Gravy のリスト: ミラーの対局 {len(mir)} 登場（{len(group(mir))} リスト）、ほかの対面 {len(oth)} 登場（{len(group(oth))} リスト）",
        f"ミラーのリストのうち、プール（{len(pool)} 枚）で全カードが賄える: {len(mir_ok)}/{len(mir)} 登場（{len(group(mir_ok))} リスト）。"
        f"足りないカード: {', '.join(f'{c}×{n}' for c, n in miss_mir.most_common()) or 'なし'}",
        f"ミラーのリストに 1 回以上出たカード: {len(seen)} 種",
        f"補うリスト: ほかの対面のうち (1) 入っているカードが全部ミラーのリストに出たもの {len(elig1)}/{len(oth)} 登場（{len(group(elig1))} リスト）、"
        f"そのうち (2) ミラーで少なすぎるカードを含まないもの {len(elig)} 登場（{len(group(elig))} リスト）。"
        f"うちプールで賄える: {len(elig_ok)} 登場（{len(group(elig_ok))} リスト、人間どうしの勝率 {wr(elig_ok):.1f}%）。"
        f"足りないカード: {', '.join(f'{c}×{n}' for c, n in miss_elig.most_common()) or 'なし'}",
        f"補うリストが使われた対面の上位: {', '.join(f'{h}×{n}' for h, n in opp_heroes.most_common(6))}",
        f"参考: 改定前（11/6〜12/6）はミラー {len(mir_pre)} 登場、ほかの対面 {len(oth_pre)} 登場（禁止改定の前なので相手のリストには使わない）",
        "ミラーで少なすぎるカード（全 Gravy リスト（11/6〜12/12）での使用率 → ミラーのリスト（改定前後 "
        f"{len(mir) + len(mir_pre)} 登場）での回数、偶然でそうなる確率）。これを含むリストは補うリストに使わない:",
    ]
    report += [f"  {c}: {100 * p:.1f}% → {k} 回（p={pv:.4f}）{'' if c in pool else '  ※プールに無い'}" for c, p, k, pv in weak]
    print("\n".join(report))
    if a.report:
        return

    os.makedirs(a.out, exist_ok=True)
    for f in glob.glob(os.path.join(a.out, "*.json")):
        os.remove(f)
    meta_path = os.path.join(ROOT, "data/decks_meta", os.path.basename(os.path.normpath(a.out)) + ".json")
    os.makedirs(os.path.dirname(meta_path), exist_ok=True)
    rel_meta = os.path.relpath(meta_path, ROOT)
    index = ["# ミラー用の相手のリスト（人間の Gravy リスト。Talishar CC、2026-12-07〜12-12、禁止改定後）",
             "",
             "`python3 tools/talishar/import_human_lists.py` が作る。相手のデッキ・探索の出発点として使う（学習の教師にはしない。リストはそのまま使い、カードを差し替えない）。",
             "",
             "- `m??.json`: **ミラー（Gravy 対 Gravy）の対局で使われたリスト**。使用回数の多い順。",
             "- `s???.json`: **補うリスト**。ほかの対面で使われた Gravy リストのうち、(1) 入っているカード（メインと装備）が全部ミラーのリストに 1 回以上出ていて、",
             "  (2) ミラーで少なすぎるカード（下の集計の表）を含まないもの（サイドボードの、特定の対面にしか効かないカードが入ったリストを除くため）。",
             "  使用回数の多い順（同数は勝ち数の多い順）。ミラー用の札（Balance of Justice、Oysten など）はミラーのリストより少ない。",
             "- どちらも、エンジンのプール（`data/pool.txt` ∪ `data/pool_v11.txt`）で全カードが賄えるリストだけ。同じリスト（メインと装備が同じ）は 1 つにまとめた。",
             f"- `{rel_meta}`（このディレクトリの外。ここにはデッキの .json だけを置く）: `weights` = 相手を選ぶ重みの既定（ミラーのリストの合計 {MIRROR_SHARE:.0%}、"
             f"補うリストの合計 {1 - MIRROR_SHARE:.0%}。それぞれの中は使用回数に比例）、",
             f"  `split` = `train`（学習・探索で相手に使う）と `holdout`（最終確認だけに使う。{HOLDOUT_EVERY} つに 1 つ）。重みは使う側の中で正規化する。",
             "- 勝率は人間どうしの対局のもの（m はミラーの中、s はそのリストが使われた対面）。",
             "",
             "## 集計", ""] + ["- " + l if not l.startswith("  ") else "  - " + l.strip() for l in report] + [""]
    weights = {}
    split = {"train": [], "holdout": []}

    def write(tag, fmt, rows, share, title):
        lists = group(rows)
        total = sum(len(v) for _, v in lists)
        index.extend([f"## {title}", "",
                      "| file | 用途 | 使用 | 勝-敗 | メイン | 装備（頭・胴・腕・脚・オフハンド） | v1 のプールに無いカード（枚数） |",
                      "|---|---|---|---|---|---|---|"])
        order = sorted(range(len(lists)), key=lambda i: hashlib.sha1(json.dumps(lists[i][0]).encode()).hexdigest())
        hold = {i for n, i in enumerate(order) if n % HOLDOUT_EVERY == 0}
        for n, (key, v) in enumerate(lists, 1):
            deck = dict(key[0])
            eq = sorted(key[1], key=lambda c: (SLOT_ORDER.index(meta.get(c, {}).get("subtype", "")) if meta.get(c, {}).get("subtype", "") in SLOT_ORDER else 9, c))
            w = sum(x[0]["res"] for x in v)
            size = sum(deck.values())
            fn = fmt.format(n)
            vs = "ミラー" if tag == "m" else "ほかの対面（" + ", ".join(sorted({o for _, o in v})) + "）"
            name = (f"Gravy 人間リスト {fn[:-5]}（Talishar 12/7-12/12、{vs}で使用 {len(v)} 回、{w} 勝 {len(v) - w} 敗、メイン {size} 枚。"
                    f"相手用・探索の出発点。学習の教師にはしない）")
            out = {"name": name, "hero": HERO, "weapons": [], "equip": eq,
                   "deck": dict(sorted(deck.items(), key=lambda kv: (-kv[1], kv[0])))}
            with open(os.path.join(a.out, fn), "w") as f:
                json.dump(out, f, indent=1, ensure_ascii=False)
                f.write("\n")
            weights[fn] = round(share * len(v) / total, 6)
            use = "holdout" if (n - 1) in hold else "train"
            split[use].append(fn)
            extra = ", ".join(f"{c}×{k}" for c, k in sorted(deck.items()) if c not in v1)
            index.append(f"| {fn} | {use} | {len(v)} | {w}-{len(v) - w} | {size} | {', '.join(eq)} | {extra or '-'} |")
        index.append("")
        return len(lists)

    n_m = write("m", "m{:02d}.json", mir_ok, MIRROR_SHARE, "ミラーの対局で使われたリスト")
    n_s = write("s", "s{:03d}.json", elig_ok, 1 - MIRROR_SHARE, "補うリスト（ほかの対面で使われ、ミラーに出たカードだけでできていて、ミラーで少なすぎるカードを含まないもの）")
    with open(meta_path, "w") as f:
        json.dump({"dir": os.path.relpath(a.out, ROOT), "mirror_share": MIRROR_SHARE, "split": split, "weights": weights}, f, indent=1)
        f.write("\n")
    with open(os.path.join(a.out, "INDEX.md"), "w") as f:
        f.write("\n".join(index) + "\n")
    print(f"ミラーのリスト {n_m}、補うリスト {n_s} を {a.out} に書いた（train {len(split['train'])}、holdout {len(split['holdout'])}。重みと分け方は {rel_meta}）")


if __name__ == "__main__":
    main()
