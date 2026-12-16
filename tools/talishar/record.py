#!/usr/bin/env python3
"""Talishar（PHP、正解）で無作為対局を進め、判断点ごとに「合法な入力・選んだ入力・状態」を JSONL に記録する。

使い方:
  python3 tools/talishar/record.py --deck data/decks/gravy_best_1207.json --games 8 --seed0 100 --out traces/ --jobs 2
  python3 tools/talishar/record.py --games 1 --seed0 7 --out /tmp/x --check 1.0   # 全判断点で列挙を検査

- 開始局面は make_scenario.py と同じ（seed でデッキを切り、先攻も seed で決める）。
- 入力は runner.php の {"legal":true}（legal.php）が返す一覧からだけ選ぶ。選び方は seed つきの重みつき無作為。
- --check P: 確率 P の判断点で列挙を検査する。(a) 一覧の入力はすべて受け付けられる、(b) 一覧に無い候補
  （同じゾーンの他のカード、パスなど）は受け付けられない。runner の {"probe":[...]} で 1 つずつ試し、
  試すたびに状態を書き戻す。結果は trace の各行の "check" と、終わりの集計に出る。
- 形式は docs/TALISHAR_PROTOCOL.md の「trace の形式」。1 局 1 ファイル（<out>/g<seed>.jsonl）。
"""
import argparse
import json
import os
import random
import re
import subprocess
import sys
from concurrent.futures import ProcessPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)
from make_scenario import scenario  # noqa: E402
import decks as decklib  # noqa: E402

PRIORITY = {"M", "A", "D", "B", "P", "INSTANT", "ARS", "PDECK"}
# 一覧に無いが Talishar が受け付ける入力のうち、仕様で数えないもの（docs/TALISHAR_PROTOCOL.md「数えない入力」）
EXCLUDED_PASS_PROMPTS = {"YESNO", "DOCRANK", "BUTTONINPUT", "CHOOSEARCANE", "CHOOSENUMBER", "CHOOSETRIGGERS", "PDECK",
                         "ORDERTRIGGERS", "OPT"}


def talishar_commit(tal):
    try:
        return subprocess.check_output(["git", "-C", tal, "rev-parse", "HEAD"], text=True).strip()
    except Exception:
        return "unknown"


class Talishar:
    """runner.php --serve の常駐プロセス。1 行送って 1 行受け取る。"""

    def __init__(self, sc, tal):
        self.p = subprocess.Popen(["php", os.path.join(HERE, "runner.php"), tal, "--serve"], stdin=subprocess.PIPE,
                                  stdout=subprocess.PIPE, text=True, bufsize=1)
        self.first = self.send(sc)

    def send(self, obj):
        self.p.stdin.write(json.dumps(obj) + "\n")
        self.p.stdin.flush()
        line = self.p.stdout.readline()
        if not line:
            raise RuntimeError("runner.php が終了した")
        return json.loads(line)

    def step_norm(self, n):
        """正規化入力で 1 手進める（runner.php が生の入力に直す）。返り値に "raw" が付く。"""
        return self.send({"n": n})

    def close(self):
        try:
            self.p.stdin.write("\n")
            self.p.stdin.close()
            self.p.wait(timeout=10)
        except Exception:
            self.p.kill()


def choose(rng, phase, legal):
    """重みつき無作為。行動できるときは多めに行動し、パスばかりの対局にしない。"""
    acts = [i for i, x in enumerate(legal) if x["n"]["t"] != "pass"]
    passes = [i for i, x in enumerate(legal) if x["n"]["t"] == "pass"]
    if not acts:
        return passes[0]
    if not passes:
        return rng.choice(acts)
    if phase == "B":
        p_act = 0.35          # ブロックは時々（1 枚ずつ聞かれるので、続けて足す確率は下がっていく）
        # v1.1 の装備でブロックできるときは多めに（部位ごとに候補が多く、1 局に 1〜2 回しか出ないので）。v1 のデッキの局は変わらない。
        if any(legal[i]["n"].get("from") == "char" and legal[i]["n"].get("card") in V11 for i in acts):
            p_act = 0.7
    elif phase in PRIORITY:
        p_act = 0.8
    else:
        p_act = 0.6           # 「選ばない」もときどき選ぶ
    if rng.random() >= p_act:
        return passes[0]
    w = [weight(legal[i]["n"]) for i in acts]
    return rng.choices(acts, weights=w)[0]


# 行動の重み。何度でも起動できる能力（Compass など）ばかり選んで対局が長くならないように、カードのプレイを重くする。
# Gravy の能力は Gold を壊すので軽くする（Gold が残らないと Tip the Barkeep などの分岐が出ない）。
TYPE_WEIGHT = {"play": 3.0, "ally": 2.0, "item": 1.5, "block": 1.0, "ability": 1.0}
CARD_WEIGHT = {"compass_of_sunken_depths": 0.3, "gravy_bones_shipwrecked_looter": 0.4}


# v1.1 で足したカード・装備（data/pool_v11.txt）は重くする（96 局で各カードが 30 回以上出るように）。v1 のプールだけの局の重みは変わらない。
V11 = set(decklib.read_pool("pool_v11.txt")) - set(decklib.read_pool("pool.txt"))
# v2（Levia）のカードも同じ重みにする（Gravy 対 Levia の記録で、相手のカード・武器・装備の起動が多く出るように）
V11 |= set(decklib.read_pool("pool_levia.txt")) - set(decklib.read_pool("pool.txt"))
# v3（Viserai）のカードも同じ
V11 |= set(decklib.read_pool("pool_viserai.txt")) - set(decklib.read_pool("pool.txt"))
V11_WEIGHT = 2.0
V11_EQUIP_BLOCK_WEIGHT = 6.0


def weight(n):
    w = TYPE_WEIGHT.get(n["t"], 1.0) * CARD_WEIGHT.get(n.get("card"), 1.0)
    if n.get("card") in V11:
        w *= V11_EQUIP_BLOCK_WEIGHT if (n["t"] == "block" and n.get("from") == "char") else V11_WEIGHT
    return w


def check_point(t, legal, cands, phase):
    """(a)(b) の検査。結果の辞書を返す（問題が無ければ bad は空）。"""
    legal = [x for x in legal if x["n"]["t"] != "multi_pool"]  # gravy（v2 K2）: 組を選ぶ前の一覧は試さない
    listed = {json.dumps(x["n"], sort_keys=True) for x in legal}
    listed_raw = {json.dumps(x["r"], sort_keys=True) for x in legal}
    others = []
    seen = set()
    for c in cands:
        k = json.dumps(c["n"], sort_keys=True)
        if k in listed or k in seen or json.dumps(c["r"], sort_keys=True) in listed_raw:
            continue
        seen.add(k)
        others.append(c)
    raws = [x["r"] for x in legal] + [c["r"] for c in others]
    res = t.send({"probe": raws})["probe"]
    bad = []
    excluded = []
    for x, r in zip(legal, res[:len(legal)]):
        if not r["ok"] or not r.get("alive", True):
            bad.append({"kind": "listed_rejected", "n": x["n"], "r": x["r"], "error": r["error"]})
    for c, r in zip(others, res[len(legal):]):
        if r["ok"] and not r.get("same_as_null"):
            if c.get("shortcut"):
                excluded.append({"kind": "resolution_shortcut", "n": c["n"]})
            elif not r.get("alive", True):
                excluded.append({"kind": "dead_end", "n": c["n"]})
            elif c["n"]["t"] == "pass" and phase in EXCLUDED_PASS_PROMPTS:
                excluded.append({"kind": "pass_shortcut", "n": c["n"]})
            else:
                bad.append({"kind": "unlisted_accepted", "n": c["n"], "r": c["r"], "phase_after": r["phase"]})
    return {"listed": len(legal), "unlisted": len(others), "bad": bad, "excluded": excluded}


def play_game(args_tuple):
    """1 局を記録する。args_tuple = (seed, deck, out, tal, max_moves, check_p[, spec])。
    spec（省略可）: {"decks": [パス…], "swap_max": int か None, "swap_from": "all"/"v11"/"v1"}。
    spec があれば局ごと・席ごとのデッキを seed から選ぶ（入力の選び方の乱数とは別の乱数。spec なしの局は以前と同じ）。"""
    seed, deck, out, tal, max_moves, check_p = args_tuple[:6]
    spec = args_tuple[6] if len(args_tuple) > 6 else None
    deck2 = args_tuple[7] if len(args_tuple) > 7 else None
    rng = random.Random(seed * 7919 + 1)
    deck_info = None
    if spec:
        drng = random.Random(seed * 104729 + 17)
        d1, d2, deck_info = decklib.pick_decks(seed, drng, spec["decks"], spec.get("swap_max"), spec.get("swap_from", "all"))
        sc = scenario(d1, d2, seed)
    elif deck2:
        sc = scenario(deck, deck2, seed)   # v2: 席ごとのデッキ（p1 = --deck、p2 = --deck2）
    else:
        sc = scenario(deck, deck, seed)
    t = Talishar(sc, tal)
    commit = talishar_commit(tal)
    path = os.path.join(out, f"g{seed}.jsonl")
    stats = {"seed": seed, "moves": 0, "winner": 0, "errors": [], "check_points": 0, "check_bad": 0, "excluded": 0}
    with open(path, "w") as f:
        # 版 2（PR #22 レビュー 重大3・4）: legal.php が追放のカード・今ターンの効果を状態の組で分ける（2 組目以降に "i"）
        head = {"v": 2, "talishar_commit": commit, "seed": seed, "scenario": sc}
        if deck_info:
            head["decks"] = deck_info   # どのリストから作ったか・入れ替えた札（エンジンは scenario だけを読む）
        f.write(json.dumps(head) + "\n")
        k = 0
        while True:
            do_check = check_p > 0 and rng.random() < check_p
            q = t.send({"legal": True, "candidates": do_check})
            state, legal = q["state"], q["legal"]
            if state["winner"] != 0 or state["phase"] == "OVER" or not legal:
                f.write(json.dumps({"k": k, "state": state, "legal": [], "input": None}) + "\n")
                stats["winner"] = state["winner"]
                if not legal and state["winner"] == 0:
                    stats["errors"].append({"k": k, "error": "no legal input", "phase": state["phase"]})
                break
            if k >= max_moves:
                # 打ち切り（両者のデッキが尽きてパスを続けるなど、Talishar は終局しないことがある）。最終行に印を付ける。
                f.write(json.dumps({"k": k, "state": state, "legal": [x["n"] for x in legal], "input": None, "stop": "max_moves"}) + "\n")
                stats["errors"].append({"k": k, "error": "max_moves"})
                break
            rec = {"k": k, "state": state, "legal": [x["n"] for x in legal]}
            if q.get("unsettled"):
                rec["unsettled"] = True   # Talishar の自動処理が途中で止まっている（PROTOCOL「自動処理の 10 回の上限」）
                stats["unsettled"] = stats.get("unsettled", 0) + 1
            if do_check:
                c = check_point(t, legal, q["candidates"], state["phase"])
                stats["check_points"] += 1
                stats["check_bad"] += len(c["bad"])
                stats["excluded"] += len(c["excluded"])
                rec["check"] = c
            i = choose(rng, state["phase"], legal)
            rec["input"] = legal[i]["n"]
            rec["raw"] = legal[i]["r"]
            if legal[i]["n"]["t"] == "multi_pool":
                # gravy（v2 K2）: 複数選択は legal.php が選べるカードの一覧だけを返すので、ここで組を選ぶ
                n, r = legal[i]["n"], legal[i]["r"]
                size = rng.randint(n["min"], n["max"])
                js = sorted(rng.sample(range(len(r["pool"])), size))
                if n.get("distinct"):
                    # gravy（v3 担当 H）: 名前の違う組だけ（Call for Backup。名前は CardName = 色を除いた ID で比べる）
                    nm = lambda j: re.sub(r"_(red|yellow|blue)$", "", n["items"][j]["card"])
                    byname = {}
                    for j in range(len(r["pool"])):
                        byname.setdefault(nm(j), j)
                    js = sorted(rng.sample(sorted(byname.values()), min(size, len(byname))))
                # v3 I: Spoiled Skull（MULTICHOOSEBANISH）は同じ名前を 2 枚選ぶと Talishar が巻き戻す（DTDCards.php:2541-2545。
                # 行き止まり）ので、名前（色の接尾辞を除いた ID）が違う組だけを選ぶ
                if state["phase"] == "MULTICHOOSEBANISH":
                    nm = lambda j: re.sub(r"_(red|yellow|blue)$", "", n["items"][j]["card"])
                    for _ in range(200):
                        if len({nm(j) for j in js}) == len(js):
                            break
                        js = sorted(rng.sample(range(len(r["pool"])), size))
                # 同じ正規化のカードは前のものから使う（エンジンは名前で選び、先頭の同名のカードを取る: levia_k2.rs OP_K2_SH_PICK）
                key = lambda j: json.dumps(n["items"][j], sort_keys=True)
                want = sorted(key(j) for j in js)
                js = []
                for j in range(len(r["pool"])):
                    if key(j) in want:
                        want.remove(key(j))
                        js.append(j)
                items = sorted((n["items"][j] for j in js), key=lambda x: json.dumps(x, separators=(",", ":"), ensure_ascii=False))
                rec["input"] = {"t": "multi", "items": items}
                rec["raw"] = {"p": r["p"], "mode": 19, "chk": [r["pool"][j] for j in js]}
            res = t.send(rec["raw"])
            rec["log"] = res.get("log", [])
            # Talishar が乱数を使ったか（シャッフル・無作為の効果）。シャッフルはログの行で誰のデッキかを見る。
            sh = sorted({int(l.split("Player ")[1][0]) for l in rec["log"] if "deck was shuffled" in l and "Player " in l})
            if sh:
                rec["shuffled"] = sh
            if res.get("rand"):
                rec["rand"] = True
            if "error" in res:
                rec["error"] = res["error"]
                stats["errors"].append({"k": k, "error": res["error"], "input": rec["input"], "phase": state["phase"]})
                f.write(json.dumps(rec) + "\n")
                break
            f.write(json.dumps(rec) + "\n")
            k += 1
        stats["moves"] = k
    t.close()
    return stats


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--deck", default=os.path.join(ROOT, "data/decks/gravy_best_1207.json"))
    ap.add_argument("--deck2", default=None, help="p2 のデッキ（v2: Gravy 対 Levia。省略すると両者 --deck）")
    ap.add_argument("--decks", nargs="+", help="デッキのディレクトリか複数のファイル。局ごと・席ごとに seed で選ぶ（--deck より優先）")
    ap.add_argument("--swap", type=int, default=None, metavar="K",
                    help="入れ替えデッキ: 選んだリストから 0〜K 枚をプールの他のカードに入れ替え、装備も部位ごとに無作為に選ぶ")
    ap.add_argument("--swap-from", default="all",
                    help="入れ替えで足すカードの出どころ: all / v1 / v11 / カード ID のカンマ区切り（少ない分岐を狙う記録用）")
    ap.add_argument("--games", type=int, default=8)
    ap.add_argument("--seed0", type=int, default=100)
    ap.add_argument("--out", default=os.path.join(ROOT, "traces"))
    ap.add_argument("--jobs", type=int, default=2)
    ap.add_argument("--talishar", default="/tmp/Talishar")
    ap.add_argument("--max-moves", type=int, default=4000)
    ap.add_argument("--check", type=float, default=0.0, help="列挙を検査する判断点の割合（0〜1）")
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    spec = None
    if a.decks or a.swap is not None:
        paths = decklib.deck_paths(a.decks or [a.deck])
        ok = []
        for p_ in paths:
            n = sum(json.load(open(p_))["deck"].values())
            if a.swap is None and n > decklib.ENGINE_MAX_DECK:
                print(f"skip {p_}: main {n} > {decklib.ENGINE_MAX_DECK}（エンジンの MAX_DECK）", file=sys.stderr)
                continue
            ok.append(p_)
        spec = {"decks": ok, "swap_max": a.swap, "swap_from": a.swap_from}
    jobs = [(s, a.deck, a.out, a.talishar, a.max_moves, a.check, spec, a.deck2) for s in range(a.seed0, a.seed0 + a.games)]
    if a.jobs > 1:
        with ProcessPoolExecutor(a.jobs) as ex:
            results = list(ex.map(play_game, jobs))
    else:
        results = [play_game(j) for j in jobs]
    done = sum(1 for r in results if r["winner"] != 0)
    for r in results:
        line = f"g{r['seed']}: moves={r['moves']} winner={r['winner']}"
        if a.check:
            line += f" checked={r['check_points']} bad={r['check_bad']} excluded={r['excluded']}"
        if r["errors"]:
            line += f" errors={json.dumps(r['errors'])[:300]}"
        print(line)
    print(f"終局 {done}/{len(results)}、平均手数 {sum(r['moves'] for r in results) / max(1, len(results)):.1f}")
    if any(r["errors"] for r in results) or any(r["check_bad"] for r in results):
        sys.exit(1)


if __name__ == "__main__":
    main()
