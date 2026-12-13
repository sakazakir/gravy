#!/usr/bin/env python3
"""trace（record.py の出力）の集計。

使い方:
  python3 tools/talishar/coverage.py traces/*.jsonl            # 表を出す
  python3 tools/talishar/coverage.py traces/*.jsonl --json     # 機械向け
  python3 tools/talishar/coverage.py traces/*.jsonl --missing  # プールで一度も出ていないものだけ

集計するもの: 終局した割合・平均の手数、判断点の種類（$turn[0]）ごとの回数、入力の種類ごとの回数、
カードごとのプレイ・ピッチ・ブロック・能力の起動の回数、プロンプトの分岐（はい/いいえ、ボタン、選ばない）の回数、
検査（--check）の結果、乱数を使った入力の回数。プール（data/pool.txt ∪ data/pool_v11.txt）のカードの使用回数と、一度も使われていないもの・--min 未満のものを挙げる。
"""
import argparse
import collections
import json
import os
import re

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def load_pool(names=("pool.txt", "pool_v11.txt")):
    """プール（既定は v1 の data/pool.txt と v1.1 の data/pool_v11.txt の和）。"""
    out = []
    for n in names:
        path = os.path.join(ROOT, "data", n)
        if not os.path.exists(path):
            continue
        for l in open(path):
            l = l.strip()
            if l and not l.startswith("#") and l not in out:
                out.append(l)
    return out


def clean_help(t):
    """ヘルプ文から HTML とカード名の部分を落として短くする（集計のキー用）。"""
    t = re.sub(r"<[^>]*>", "", t or "-")
    t = re.sub(r"_?(shows|among|are)_.*$", r"_\1_…", t)
    return t[:70]


def summarize(paths):
    c = collections.defaultdict(collections.Counter)
    games = finished = moves = 0
    ctx_examples = {}
    for path in paths:
        games += 1
        last = None
        for line in open(path):
            r = json.loads(line)
            if "v" in r:
                continue
            last = r
            if r["input"] is None:
                continue
            moves += 1
            s, inp = r["state"], r["input"]
            ph = s["phase"]
            c["phase"][ph] += 1
            c["input_type"][inp["t"]] += 1
            key = None
            if inp["t"] == "play":
                speed = "M" if ph in ("M", "ARS") else "instant"   # メインで出したか、インスタントの速さで出したか
                key = f'play:{inp.get("from")}:{speed}:{inp["card"]}'
            elif inp["t"] == "block":
                key = f'block:{inp.get("from")}:{inp["card"]}'
            elif inp["t"] in ("pitch", "arsenal", "bottom", "item", "aura"):
                key = f'{inp["t"]}:{inp["card"]}'
            elif inp["t"] == "ability":
                key = f'ability:{inp["card"]}'
            elif inp["t"] == "ally":
                key = f'ally:{inp["card"]}'
            if key:
                c["card_action"][key] += 1
            if ph not in ("M", "A", "D", "B", "P", "INSTANT", "ARS", "PDECK"):
                help_ = clean_help(s.get('dq_context', '-'))
                # 効果の元: EffectContext（攻撃の対象の選択では前のカードが残っているので出さない）
                src = "-" if "target_for_the_attack" in help_ else (s.get("dq_card") or s.get("x", {}).get("context") or "-")
                pk = f"{ph}|{src}|{help_}"
                if inp["t"] in ("yes", "no", "pass", "ok"):
                    ans = inp["t"]
                elif inp["t"] == "button":
                    ans = "button:" + inp["label"]
                elif inp["t"] == "choose":
                    ans = "choose:" + inp["zone"]
                elif inp["t"] == "multi":
                    ans = f'multi:{len(inp["items"])}'
                else:
                    ans = inp["t"]
                c["prompt"][pk] += 1
                c["prompt_answer"][f"{pk} -> {ans}"] += 1
                ctx_examples.setdefault(pk, {"file": os.path.basename(path), "k": r["k"], "options": s.get("options"),
                                             "legal": r["legal"][:6]})
            if r.get("unsettled"):
                c["flags"]["unsettled"] += 1
            if r.get("rand"):
                c["flags"]["rand"] += 1
            if r.get("shuffled"):
                c["flags"]["shuffled"] += 1
            ch = r.get("check")
            if ch:
                c["check"]["points"] += 1
                c["check"]["listed"] += ch["listed"]
                c["check"]["unlisted"] += ch["unlisted"]
                c["check"]["bad"] += len(ch["bad"])
                for e in ch["excluded"]:
                    c["excluded"][e["kind"]] += 1
            for line_ in r.get("log", []):
                # 効果の出方の目安: ログの行を型にして数える（数字とプレイヤー番号を伏せる）
                tpl = re.sub(r"\d+", "#", re.sub(r"Player \d", "Player N", line_))[:100]
                c["log"][tpl] += 1
        if last is not None and last["input"] is None and last["state"]["winner"] != 0:
            finished += 1
    return {"games": games, "finished": finished, "moves": moves, "counters": {k: dict(v) for k, v in c.items()},
            "prompt_examples": ctx_examples}


def card_use(summary):
    """カードごとの使用回数（プレイ・ピッチ・ブロック・起動・アーセナル・デッキの下・Ally）。"""
    used = collections.Counter()
    for k, v in summary["counters"].get("card_action", {}).items():
        used[k.split(":")[-1]] += v
    return used


def missing(summary, pool, at_least=1):
    # Gold・Goldkiss Rum はアイテム、装備とヒーローは ability／block で数える
    used = card_use(summary)
    return [p for p in pool if used[p] < at_least]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("paths", nargs="+")
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--missing", action="store_true")
    ap.add_argument("--min", type=int, default=30, help="「少ないカード」の目安（使用回数がこれ未満のものを挙げる）")
    a = ap.parse_args()
    s = summarize(a.paths)
    pool = load_pool()
    miss = missing(s, pool)
    few = missing(s, pool, a.min)
    if a.json:
        s["missing_pool_cards"] = miss
        print(json.dumps(s, indent=1, ensure_ascii=False))
        return
    if a.missing:
        print("\n".join(miss))
        return
    g = max(1, s["games"])
    print(f"対局 {s['games']}、終局 {s['finished']}（{100 * s['finished'] / g:.0f}%）、判断点 {s['moves']}（平均 {s['moves'] / g:.1f}）")
    for name in ["phase", "input_type", "flags", "check", "excluded"]:
        d = s["counters"].get(name, {})
        print(f"\n## {name}")
        for k, v in sorted(d.items(), key=lambda kv: -kv[1]):
            print(f"  {v:7d}  {k}")
    print("\n## card_action（カード×行動）")
    for k, v in sorted(s["counters"].get("card_action", {}).items()):
        print(f"  {v:7d}  {k}")
    print("\n## prompt（判断点|効果の元|ヘルプ文 → 答え）")
    for k, v in sorted(s["counters"].get("prompt_answer", {}).items()):
        print(f"  {v:7d}  {k}")
    print("\n## 効果のログ（カード名を含む行の型。誘発・命中時の効果などプロンプトにならない分岐の目安）")
    for k, v in sorted(s["counters"].get("log", {}).items(), key=lambda kv: -kv[1]):
        if any(w in k for w in ("hit effect", "created", "Gold", "gain", "prevent", "dragged", "sunken treasure", "reveals",
                                "destroyed", "stole", "steal", "go again", "action point")):
            print(f"  {v:7d}  {k}")
    print("\n## カードごとの使用回数（プール data/pool.txt ∪ data/pool_v11.txt の順。プレイ・ピッチ・ブロック・起動などの合計）")
    used = card_use(s)
    for p in pool:
        print(f"  {used[p]:7d}  {p}")
    print("\n## プールで一度も使われていないカード")
    print("  " + (", ".join(miss) if miss else "なし"))
    print(f"\n## 使用回数が {a.min} 未満のカード")
    print("  " + (", ".join(f"{p}({used[p]})" for p in few) if few else "なし"))
    # プロンプトの分岐: 同じ「判断点|効果の元|ヘルプ文」で答えが 1 種類しか出ていないもの（両方向が出ていない）
    # 効果の元（dq_card）は古い値が残ることがあるので、判断点|ヘルプ文 でまとめる
    ans, cnt = collections.defaultdict(collections.Counter), collections.Counter()
    for k, v in s["counters"].get("prompt_answer", {}).items():
        pk, a_ = k.rsplit(" -> ", 1)
        ph, _src, help_ = pk.split("|", 2)
        ans[f"{ph}|{help_}"][a_] += v
        cnt[f"{ph}|{help_}"] += v
    one = [f"{pk} -> {next(iter(v))}（{cnt[pk]}）" for pk, v in sorted(ans.items()) if len(v) == 1]
    print("\n## 答えが 1 種類しか出ていないプロンプト（判断点|ヘルプ文。選択肢が 1 つしか無いもの・必ず選ぶものを含む）")
    for l in one:
        print("  " + l)


if __name__ == "__main__":
    main()
