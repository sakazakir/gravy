#!/usr/bin/env python3
"""人間の **Gravy 対 Levia** の対局から、相手の Levia リストと、Gravy 側の出発点のリストを data/decks/ に取り込む。

使い方:
  python3 tools/talishar/import_levia_lists.py            # data/decks/levia_1207/（相手の Levia）、data/decks/gravy_vs_levia_1207/（Gravy 側）、
                                                          # data/decks_meta/levia_1207.json・gravy_vs_levia_1207.json（重みと train/holdout）
  python3 tools/talishar/import_levia_lists.py --report   # 集計だけ

考え方（ユーザーの指示）:
- 相手のリストは、その対面（Gravy 対 Levia Shadowborn Abomination）で人間が Gravy に対して使ったリストを**そのまま**使う（カードも装備も差し替えない）。
- エンジンで全カードが賄えるリストだけを書く（train.decks.validate が通るもの）。賄えないリストの数は集計に出す。
- 相手の Levia リストは最終確認用（holdout）を最初から分ける（メインの中身のハッシュを 3 で割った余りが 0 のもの。リストごとに
  決まるので、データを足して作り直しても前からあるリストの側は変わらない。装備だけ違う同じメインは同じ側）。
  Gravy 側は全部 train（探索の出発点。最終確認は Levia の holdout に対して測る）。
- Gravy 側のリストは探索の出発点（自分側の基本のリスト）。これも同じ対面で人間が使ったものだけ。
- 人間のリストは相手・出発点としてだけ使う。学習の教師にはしない。プレイヤー名（p）は書かない。

出どころ（Gravy 側の視点の 1 行 1 局。me = Gravy、opp = 相手。cardResults = メイン、character = ヒーロー・武器・装備）:
  /mnt/project-files/runs/talishar_data/gravy_cc/play/gravy_post.jsonl.gz（12/7〜12/12）
  /mnt/project-files/runs/gravy_levia/data/gravy_2026-12-13.jsonl.gz（12/13）
"""
import argparse
import collections
import gzip
import hashlib
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, ROOT)
SRCS = ["/mnt/project-files/runs/talishar_data/gravy_cc/play/gravy_post.jsonl.gz",
        "/mnt/project-files/runs/gravy_levia/data/gravy_2026-12-13.jsonl.gz"]
GRAVY = "gravy_bones_shipwrecked_looter"
LEVIA = "levia_shadowborn_abomination"
D0, D1 = "2026-12-07", "2026-12-13"
HOLDOUT_EVERY = 3
SLOT_ORDER = ["Head", "Chest", "Arms", "Legs", "Off-Hand"]


def load_games():
    seen, out = set(), []
    for f in SRCS:
        for l in gzip.open(f, "rt"):
            r = json.loads(l)
            if not (D0 <= str(r.get("date", ""))[:10] <= D1):
                continue
            if r["me"].get("playerHero") != GRAVY or r["me"].get("opposingHero") != LEVIA:
                continue
            k = r.get("g") or json.dumps([r.get("t"), r.get("date"), r["me"].get("turns"), r["me"].get("result")])
            if k in seen:
                continue
            seen.add(k)
            out.append(r)
    return out


def side(d, hero, db):
    if not d.get("cardResults") or not d.get("character"):
        return None
    deck = {c["cardId"]: c["numCopies"] for c in d["cardResults"]}
    weapons, equip = [], []
    for c in d["character"]:
        cid = c["cardId"]
        if cid == hero or cid == "NONE00":
            continue
        info = db.get(cid)
        if info is not None and info.get("type") == "W":
            weapons += [cid] * c.get("numCopies", 1)
        else:
            equip.append(cid)
    return {"hero": hero, "weapons": sorted(weapons), "equip": equip, "deck": deck}


def key_of(x):
    return json.dumps([x["weapons"], sorted(x["equip"]), sorted(x["deck"].items())])


def main():
    from train import decks as D
    ap = argparse.ArgumentParser()
    ap.add_argument("--report", action="store_true")
    a = ap.parse_args()
    db = D.CardDB.load()
    games = load_games()
    gw = sum(r["me"]["result"] for r in games)
    rep = [f"Gravy 対 {LEVIA}（{D0}〜{D1}）: {len(games)} 局、Gravy {gw} 勝（{100 * gw / max(1, len(games)):.1f}%）、"
           f"先攻の勝ち {sum(r['me']['firstPlayer'] == r['me']['result'] for r in games)}"]
    outs = {}
    for who, hero, tag, name in (("opp", LEVIA, "l", "levia_1207"), ("me", GRAVY, "g", "gravy_vs_levia_1207")):
        groups = collections.defaultdict(list)
        nolist, bad, miss = 0, [], collections.Counter()
        for r in games:
            x = side(r[who], hero, db)
            if x is None:
                nolist += 1
                continue
            res = r["me"]["result"] if who == "me" else 1 - r["me"]["result"]
            errs = D.validate(x, db)
            if errs:
                bad.append(errs)
                for c in set(x["deck"]) | set(x["equip"]) | set(x["weapons"]):
                    if not db.usable(c):
                        miss[c] += 1
                continue
            groups[key_of(x)].append((x, res))
        n_all = sum(len(v) for v in groups.values()) + len(bad)
        lists = sorted(groups.values(), key=lambda v: (-len(v), -sum(s for _, s in v), key_of(v[0][0])))
        rep.append(f"{hero}: リストの分かる登場 {n_all}（リスト無し {nolist}）、エンジンで使える {n_all - len(bad)} 登場・{len(lists)} リスト、"
                   f"使えない {len(bad)} 登場。使えない理由のカード上位: "
                   + ", ".join(f"{c}×{n}" for c, n in sorted(miss.items(), key=lambda kv: (-kv[1], kv[0]))[:12]))
        outs[(tag, name, hero)] = lists
    print("\n".join(rep))
    if a.report:
        return
    for (tag, name, hero), lists in outs.items():
        d = os.path.join(ROOT, "data/decks", name)
        os.makedirs(d, exist_ok=True)
        for f in os.listdir(d):
            if f.endswith(".json"):
                os.remove(os.path.join(d, f))
        # holdout は相手（Levia）の側だけ。Gravy 側は探索の出発点なので全部 train（最終確認は Levia の holdout で測る）。
        # 分け方はメインの中身だけのハッシュで、リストごとに決まる値（リストが増えても他のリストの側は変わらない。
        # 装備だけ違う同じメインは同じ側に入る）
        def main_hash(x):
            return int(hashlib.sha1(json.dumps(sorted(x["deck"].items())).encode()).hexdigest(), 16)
        hold = {i for i, v in enumerate(lists) if main_hash(v[0][0]) % HOLDOUT_EVERY == 0} if tag == "l" else set()
        total = sum(len(v) for v in lists)
        weights, split = {}, {"train": [], "holdout": []}
        idx = [f"# {hero} の人間リスト（Gravy 対 Levia の対局、Talishar CC {D0}〜{D1}）", "",
               "`python3 tools/talishar/import_levia_lists.py` が作る。そのまま使う（カード・装備を差し替えない）。学習の教師にはしない。",
               f"重みは使用回数に比例、`split` は `data/decks_meta/{name}.json`（holdout は最終確認だけ）。勝-敗はこのリストの側から見た人間どうしの結果。", "",
               "## 集計", ""] + ["- " + l for l in rep] + ["",
               "| file | 用途 | 使用 | 勝-敗 | メイン | 武器 | 装備 |", "|---|---|---|---|---|---|---|"]
        for i, v in enumerate(lists):
            x = dict(v[0][0])
            x["equip"] = sorted(x["equip"], key=lambda c: (SLOT_ORDER.index(db.slot(c)) if db.slot(c) in SLOT_ORDER else 9, c))
            x["deck"] = dict(sorted(x["deck"].items(), key=lambda kv: (-kv[1], kv[0])))
            w = sum(s for _, s in v)
            size = sum(x["deck"].values())
            fn = f"{tag}{i + 1:02d}.json"
            out = {"name": f"{'Levia' if tag == 'l' else 'Gravy'} 人間リスト {fn[:-5]}（Talishar {D0[5:]}〜{D1[5:]}、Gravy 対 Levia で使用 {len(v)} 回、"
                           f"{w} 勝 {len(v) - w} 敗、メイン {size} 枚。そのまま使う。学習の教師にはしない）",
                   "hero": hero, "weapons": x["weapons"], "equip": x["equip"], "deck": x["deck"]}
            with open(os.path.join(d, fn), "w") as f:
                json.dump(out, f, indent=1, ensure_ascii=False)
                f.write("\n")
            weights[fn] = round(len(v) / total, 6)
            use = "holdout" if i in hold else "train"
            split[use].append(fn)
            idx.append(f"| {fn} | {use} | {len(v)} | {w}-{len(v) - w} | {size} | {', '.join(x['weapons']) or '-'} | {', '.join(x['equip'])} |")
        with open(os.path.join(d, "INDEX.md"), "w") as f:
            f.write("\n".join(idx) + "\n")
        with open(os.path.join(ROOT, "data/decks_meta", name + ".json"), "w") as f:
            json.dump({"dir": f"data/decks/{name}", "split": split, "weights": weights}, f, indent=1)
            f.write("\n")
        print(f"{name}: {len(lists)} リスト（train {len(split['train'])}、holdout {len(split['holdout'])}）")


if __name__ == "__main__":
    main()
