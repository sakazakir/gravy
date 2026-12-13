#!/usr/bin/env python3
"""エンジンと Talishar を 1 手ずつ並べて動かし、毎手の Snapshot と合法手の一覧を比べる（自己照合）。

同じ開始局面（tools/talishar/make_scenario.py の seed）をエンジン（engine/target/release/serve）と
runner.php（--serve）に入れ、エンジンの合法手から無作為に 1 手選んで両方に送る。Talishar 側へは
正規化入力（docs/TALISHAR_PROTOCOL.md §4）の一致する生の入力を送る（runner の {"legal":true} の一覧から引く）。

使い方:
  cd engine && cargo build --release
  python3 tools/lockstep.py --games 5 --seed0 1                 # 5 局。食い違いで局を止めて分類を出す
  python3 tools/lockstep.py --games 1 --seed0 3 --verbose        # 1 手ずつ表示
  python3 tools/lockstep.py --runner /tmp/agentC/run2/runner.php # runner.php の場所（既定は tools/talishar/runner.php）
  python3 tools/lockstep.py --games 12 --seed0 801 --mod defend   # 偏った方策と作った局面（tools/lockstep_mods/defend.py）
  python3 tools/lockstep.py --games 20 --seed0 701 --policy aggro # 方策だけ偏らせる（random / aggro）

方策（--policy）: random（合法手から一様）、aggro（パスしない・墓地から出す・Ally を出す・Ally を攻撃対象にする・ブロックしない。
30% は無作為）。--mod は tools/lockstep_mods/<名前>.py かファイルのパスで、`mod(scenario, seed)` が開始局面を書き換え、
`policy(el, ts, rng)` があれば方策も差し替える（deckout・lowlife・many・wg・defend。PR #1 の第三者レビューの道具を取り込んだもの）。
無作為では出にくい筋（多数ブロック・多数の Ally・墓地からの連続プレイ・リーサル前後）を学習の前の確認で回す。

比べる項目（KEYS）は手番・フェイズ・層・チェイン・各ゾーン・ライフ・資源・装備と Ally の状態。options はプロンプトのときだけ。
layer_cards・dq_context・option_cards などは比べない（エンジンが持たない文字列）。
既定では replay と同じ厳しさで state.x（今ターンの効果、class state、墓地の裏向き、Ally・装備の状態、combat chain state の一部）も
比べる（serve の {"x": Talishar の state} → snapshot::diff_x。--loose で外す）。エンジンの合法手の行動番号が重なったとき・
ゾーンや Ally が上限を超えたとき（serve の "overflow"）も止める（エンジンの上限。PR #1 レビュー 重大3）。
Talishar がデッキを切り混ぜた（Call to the Grave）ときは、Talishar のデッキ順をエンジンに上書きする（同じ枚数のときだけ）。
"""
import argparse
import json
import os
import random
import subprocess
import sys
from collections import Counter

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, os.path.join(ROOT, "tools", "talishar"))
from make_scenario import scenario  # noqa: E402

KEYS = ["phase", "current", "main", "winner", "ap", "layers", "chain", "chain_owner", "links", "turn", "past_links"]
PKEYS = ["life", "hand", "deck", "grave", "banish", "pitch", "arsenal", "auras", "items", "allies", "resources",
         "ally_state", "char"]
PROMPTS = {"CHOOSEHAND", "MAYCHOOSEHAND", "CHOOSEMULTIZONE", "MAYCHOOSEMULTIZONE", "MAYCHOOSEDECK", "BUTTONINPUT"}


class Proc:
    def __init__(self, cmd, first):
        self.p = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.last = self.send(first)

    def send(self, obj):
        self.p.stdin.write(json.dumps(obj) + "\n")
        self.p.stdin.flush()
        line = self.p.stdout.readline()
        if not line:
            raise RuntimeError("process died")
        return json.loads(line)

    def close(self):
        try:
            self.p.stdin.write("\n")
            self.p.stdin.flush()
            self.p.wait(5)
        except Exception:
            self.p.kill()


def key(n):
    return json.dumps(n, sort_keys=True)


def diff_state(e, t):
    out = []
    for k in KEYS:
        if e.get(k) != t.get(k):
            out.append((k, e.get(k), t.get(k)))
    if t.get("phase") in PROMPTS and e.get("options") != t.get("options"):
        out.append(("options", e.get("options"), t.get("options")))
    for p in ("p1", "p2"):
        for k in PKEYS:
            if e[p].get(k) != t[p].get(k):
                out.append((f"{p}.{k}", e[p].get(k), t[p].get(k)))
    return out


def classify(diffs):
    """食い違いのおおまかな分類（最初の項目から）。"""
    names = [d[0] for d in diffs]
    if any(n in ("phase", "current") for n in names):
        return "判断点（フェイズ・手番）"
    if any(n.endswith(("char", "ally_state")) for n in names):
        return "装備・Ally の状態"
    if any(n in ("layers", "chain", "chain_owner", "links", "past_links") for n in names):
        return "層・チェイン"
    if any(n.endswith(("hand", "deck", "grave", "pitch", "arsenal", "items", "auras", "allies", "banish")) for n in names):
        return "ゾーン"
    if any(n.endswith(("life", "resources")) or n == "ap" for n in names):
        return "数値（ライフ・資源・AP）"
    return "その他"


def play_game(seed, deck, runner, talishar, engine, max_steps, verbose, rng, strict=True):
    sc = scenario(deck, deck, seed)
    if MOD:
        MOD(sc, seed)
    tal = Proc(["php", runner, talishar, "--serve"], sc)
    eng = Proc([engine], sc)
    res = {"seed": seed, "steps": 0, "stop": None}
    try:
        for step in range(max_steps):
            tl = tal.send({"legal": True})
            ts = tl["state"]
            es, el = eng.last["state"], eng.last["legal"]
            d = diff_state(es, ts)
            if not d and strict and "x" in ts:
                eng.last = eng.send({"x": ts})
                es, el = eng.last["state"], eng.last["legal"]
                xd = eng.last.get("xdiff", [])
                if xd:
                    res["stop"] = ("state", "state.x（厳しい照合）", xd[:6])
                    break
            if eng.last.get("overflow"):
                res["stop"] = ("engine_limit", "ゾーンか Ally が上限を超えた（Game::overflowed）")
                break
            idxs = [i for i, _ in el]
            if len(set(idxs)) != len(idxs):
                res["stop"] = ("engine_limit", "合法手の行動番号が重なる", [key(n) for i, n in el if idxs.count(i) > 1])
                break
            if d:
                res["stop"] = ("state", classify(d), d[:6])
                if verbose:
                    print("  talishar:", "unsettled" if tl.get("unsettled") else "", json.dumps({k: ts[k] for k in ("phase", "current", "layers", "options")}),
                          [key(x["n"]) for x in tl["legal"]])
                    for pp in ("p1", "p2"):
                        print("   ", pp, {k: ts[pp][k] for k in ("hand", "items", "ally_state", "char", "resources", "arsenal")})
                    if os.environ.get("HPC"):
                        print("  hpc:", tal.send({"hpc": ts["current"]}))
                    if os.environ.get("PROBE"):
                        r = tal.send(json.loads(os.environ["PROBE"]))
                        print("  probe:", r.get("error"), json.dumps({k: r["state"][k] for k in ("phase", "current", "layers", "options")}) if "state" in r else "", r.get("state", {}).get("p2", {}).get("hand"))
                        r2 = tal.send({"legal": True})
                        print("  probe legal:", [key(x["n"]) for x in r2["legal"]], r2.get("unsettled"))
                    print("  talishar x.layers:", ts.get("x", {}).get("layers"))
                    print("  engine:  ", json.dumps({k: es[k] for k in ("phase", "current", "layers", "options")}), [key(n) for _, n in el])
                break
            if ts["winner"] != 0:
                res["stop"] = ("end", ts["winner"])
                break
            tmap = {key(x["n"]): x["r"] for x in tl["legal"]}
            emap = {key(n): i for i, n in el}
            if set(tmap) != set(emap):
                if verbose:
                    print("  unsettled:", tl.get("unsettled"), "talishar ccs:", {k: v for k, v in ts.get("x", {}).get("ccs", {}).items() if "Target" in k}, ts.get("x", {}).get("p1", {}).get("allies"))
                    print("  talishar effects:", ts["phase"], ts["current"], ts["ap"], ts["layers"], ts.get("x", {}).get("effects"), "grave", ts["p1"]["grave"], ts["p2"]["grave"], {pp: {k: ts[pp][k] for k in ("hand", "items", "ally_state", "resources", "arsenal")} for pp in ("p1", "p2")})
                    if os.environ.get("HPC"):
                        print("  hpc:", tal.send({"hpc": ts["current"]}))
                    if os.environ.get("PROBE"):
                        r = tal.send(json.loads(os.environ["PROBE"]))
                        print("  probe:", r.get("error"), json.dumps({k: r["state"][k] for k in ("phase", "current", "layers", "options")}) if "state" in r else "", r.get("state", {}).get("p2", {}).get("hand"))
                        r2 = tal.send({"legal": True})
                        print("  probe legal:", [key(x["n"]) for x in r2["legal"]], r2.get("unsettled"))
                res["stop"] = ("legal", "合法手の一覧", {"engine_only": sorted(set(emap) - set(tmap)),
                                                     "talishar_only": sorted(set(tmap) - set(emap)), "phase": ts["phase"]})
                break
            if not el:
                res["stop"] = ("legal", "合法手が空", ts["phase"])
                break
            idx, n = POLICY(el, ts, rng)
            raw = tmap[key(n)]
            if verbose:
                print(f"  #{step} {ts['phase']} p{ts['current']} -> {key(n)}")
            r = tal.send(raw)
            if "error" in r:
                res["stop"] = ("talishar_error", r["error"], key(n))
                break
            eng.last = eng.send({"a": idx})
            res["steps"] = step + 1
            # Talishar の切り混ぜ（Call to the Grave）: デッキ順を合わせる
            tsn = r["state"]
            for p in (1, 2):
                td, ed = tsn[f"p{p}"]["deck"], eng.last["state"][f"p{p}"]["deck"]
                if td != ed and Counter(td) == Counter(ed) and n.get("t") == "choose" and n.get("zone") == "mydeck":
                    eng.last = eng.send({"deck": [p, td]})
        else:
            res["stop"] = ("max_steps", max_steps)
    finally:
        tal.close()
        eng.close()
    return res


def pol_random(el, ts, rng):
    return el[rng.randrange(len(el))]


def aggro_score(n):
    t = n.get("t")
    s = 0
    if t == "pass":
        s = -5
    if t == "play" and n.get("from") == "grave":
        s = 6
    if t == "ally":
        s = 4
    if t == "play":
        s += 3
    if t == "item":
        s += 2
    if t == "ability":
        s += 2
    if t == "block":
        s = -10
    if t == "choose" and n.get("zone") == "theirally":
        s = 8
    if t == "yes":
        s = 1
    if t == "button" and n.get("label") == "Attack":
        s = 3
    return s


def pol_aggro(el, ts, rng):
    """攻め寄り: 70% は点の一番高い手（同点は無作為）、30% は無作為。"""
    if rng.random() < 0.3:
        return el[rng.randrange(len(el))]
    best = max(aggro_score(n) for _, n in el)
    c = [x for x in el if aggro_score(x[1]) == best]
    return c[rng.randrange(len(c))]


POLICY = pol_random
MOD = None


def load_mod(name):
    """--mod: tools/lockstep_mods/<name>.py かファイルのパス。mod(sc, seed) と、あれば policy(el, ts, rng)。"""
    import importlib.util
    path = name if os.path.exists(name) else os.path.join(HERE, "lockstep_mods", name + ".py")
    spec = importlib.util.spec_from_file_location("lockstep_mod", path)
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


def main():
    global POLICY, MOD
    ap = argparse.ArgumentParser()
    ap.add_argument("--games", type=int, default=5)
    ap.add_argument("--seed0", type=int, default=1)
    ap.add_argument("--deck", default=os.path.join(ROOT, "data", "decks", "gravy_best_1207.json"))
    ap.add_argument("--runner", default=os.path.join(ROOT, "tools", "talishar", "runner.php"))
    ap.add_argument("--talishar", default="/tmp/Talishar")
    ap.add_argument("--engine", default=os.path.join(ROOT, "engine", "target", "release", "serve"))
    ap.add_argument("--max-steps", type=int, default=3000)
    ap.add_argument("--policy-seed", type=int, default=0)
    ap.add_argument("--verbose", action="store_true")
    ap.add_argument("--policy", default="random", choices=["random", "aggro"])
    ap.add_argument("--mod", default="", help="tools/lockstep_mods/<名前>.py の名前かファイルのパス")
    ap.add_argument("--loose", action="store_true", help="state.x（厳しい照合）を比べない")
    a = ap.parse_args()
    POLICY = {"random": pol_random, "aggro": pol_aggro}[a.policy]
    if a.mod:
        m = load_mod(a.mod)
        MOD = m.mod
        if hasattr(m, "policy"):
            POLICY = m.policy
    total = 0
    kinds = Counter()
    for g in range(a.games):
        seed = a.seed0 + g
        rng = random.Random(a.policy_seed * 100003 + seed)
        r = play_game(seed, a.deck, a.runner, a.talishar, a.engine, a.max_steps, a.verbose, rng, strict=not a.loose)
        total += r["steps"]
        st = r["stop"]
        kinds[st[0] if st[0] not in ("state", "legal") else f"{st[0]}: {st[1]}"] += 1
        print(f"seed {seed}: 一致 {r['steps']} 手, 停止 {json.dumps(st, ensure_ascii=False)[:1500]}")
        sys.stdout.flush()
    print(f"合計 一致 {total} 手 / {a.games} 局。停止の内訳: {dict(kinds)}")


if __name__ == "__main__":
    main()
