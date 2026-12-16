#!/usr/bin/env python3
"""人間の **Viserai 対 Levia**（CC）の対局から、相手の Levia リストと、Viserai 側の出発点のリストを data/decks/ に取り込む。

使い方:
  python3 tools/talishar/import_viserai_lists.py            # data/decks/levia_vs_viserai_1207/（相手の Levia）、data/decks/viserai_vs_levia_1207/（Viserai 側）、
                                                            # data/decks_meta/levia_vs_viserai_1207.json・viserai_vs_levia_1207.json
  python3 tools/talishar/import_viserai_lists.py --report   # 集計だけ

考え方は import_levia_lists.py と同じ（ユーザーの指示）:
- 相手の Levia は、人間が Viserai に対して使ったリストを**そのまま**使う。holdout はメインの中身のハッシュを 3 で割った余りが 0 のもの。
- Viserai 側は探索・学習の出発点（全部 train。最終確認は Levia の holdout に対して測る）。
- エンジンで全カードが賄えるリストだけを書く。人間のリストは相手・出発点としてだけ使い、学習の教師にはしない。プレイヤー名は書かない。

出どころ: 2026-12-07〜12-12 の Talishar CC の対局を 1 局 2 側の組にしたもの（前のスレッドが作った。res = この側の勝ち、
eq の先頭 = 開始時のヒーロー、残りが武器と装備）:
  /mnt/project-files/runs/viserai_levia/data/vl_games_1207_12.json
"""
import argparse
import collections
import hashlib
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, ROOT)
SRC = "/mnt/project-files/runs/viserai_levia/data/vl_games_1207_12.json"
VISERAI = "viserai_the_forsaken"
LEVIA = "levia_shadowborn_abomination"
D0, D1 = "2026-12-07", "2026-12-12"
HOLDOUT_EVERY = 3
SLOT_ORDER = ["Head", "Chest", "Arms", "Legs", "Off-Hand"]


def who(s):
    return VISERAI if s["hero"].startswith("viserai") else LEVIA


def side(s, db):
    if not s.get("eq") or not s.get("deck"):
        return None
    hero = s["eq"][0]
    weapons, equip = [], []
    for cid in s["eq"][1:]:
        info = db.get(cid)
        (weapons if info is not None and info.get("type") == "W" else equip).append(cid)
    return {"hero": hero, "weapons": sorted(weapons), "equip": equip, "deck": dict(s["deck"])}


def key_of(x):
    return json.dumps([x["weapons"], sorted(x["equip"]), sorted(x["deck"].items())])


def main():
    from train import decks as D
    ap = argparse.ArgumentParser()
    ap.add_argument("--report", action="store_true")
    a = ap.parse_args()
    db = D.CardDB.load()
    games = json.load(open(SRC))["games"]
    vis = [next(s for s in g if who(s) == VISERAI) for g in games]
    vw = sum(s["res"] for s in vis)
    rep = [f"Viserai 対 Levia（{D0}〜{D1}）: {len(games)} 局、Viserai {vw} 勝（{100 * vw / max(1, len(games)):.1f}%）"]
    outs = {}
    for hero, tag, name in ((LEVIA, "l", "levia_vs_viserai_1207"), (VISERAI, "v", "viserai_vs_levia_1207")):
        groups = collections.defaultdict(list)
        nolist, bad, miss = 0, [], collections.Counter()
        for g in games:
            s = next(s for s in g if who(s) == hero)
            x = side(s, db)
            if x is None:
                nolist += 1
                continue
            errs = D.validate(x, db)
            if errs:
                bad.append(errs)
                for c in set(x["deck"]) | set(x["equip"]) | set(x["weapons"]):
                    if not db.usable(c):
                        miss[c] += 1
                continue
            groups[key_of(x)].append((x, s["res"]))
        n_all = sum(len(v) for v in groups.values()) + len(bad)
        lists = sorted(groups.values(), key=lambda v: (-len(v), -sum(r for _, r in v), key_of(v[0][0])))
        wr_ok = sum(r for v in lists for _, r in v) / max(1, n_all - len(bad))
        rep.append(f"{hero}: リストの分かる登場 {n_all}（リスト無し {nolist}）、エンジンで使える {n_all - len(bad)} 登場・{len(lists)} リスト（その勝率 {100 * wr_ok:.1f}%）、"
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

        def main_hash(x):
            return int(hashlib.sha1(json.dumps(sorted(x["deck"].items())).encode()).hexdigest(), 16)
        hold = {i for i, v in enumerate(lists) if main_hash(v[0][0]) % HOLDOUT_EVERY == 0} if tag == "l" else set()
        total = sum(len(v) for v in lists)
        weights, split = {}, {"train": [], "holdout": []}
        idx = [f"# {hero} の人間リスト（Viserai 対 Levia の対局、Talishar CC {D0}〜{D1}）", "",
               "`python3 tools/talishar/import_viserai_lists.py` が作る。そのまま使う（カード・装備を差し替えない）。学習の教師にはしない。",
               f"重みは使用回数に比例、`split` は `data/decks_meta/{name}.json`（holdout は最終確認だけ）。勝-敗はこのリストの側から見た人間どうしの結果。", "",
               "## 集計", ""] + ["- " + l for l in rep] + ["",
               "| file | 用途 | 使用 | 勝-敗 | メイン | 武器 | 装備 |", "|---|---|---|---|---|---|---|"]
        for i, v in enumerate(lists):
            x = dict(v[0][0])
            x["equip"] = sorted(x["equip"], key=lambda c: (SLOT_ORDER.index(db.slot(c)) if db.slot(c) in SLOT_ORDER else 9, c))
            x["deck"] = dict(sorted(x["deck"].items(), key=lambda kv: (-kv[1], kv[0])))
            w = sum(r for _, r in v)
            size = sum(x["deck"].values())
            fn = f"{tag}{i + 1:02d}.json"
            out = {"name": f"{'Levia' if tag == 'l' else 'Viserai'} 人間リスト {fn[:-5]}（Talishar {D0[5:]}〜{D1[5:]}、Viserai 対 Levia で使用 {len(v)} 回、"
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
