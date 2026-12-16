#!/usr/bin/env python3
"""学習した方策の手で、Talishar（正解）とエンジン（engine/target/release/policy_serve）を 1 手ずつ並走させて照合する（policy fuzz）。

無作為の手（record.py・engine/tools/lockstep.py）では通りにくい「上手い方策が選ぶ筋」で、エンジンが Talishar とずれていないかを見る。

使い方:
  cd engine && cargo build --release -j 2 --bin policy_serve
  python3 tools/talishar/policy_fuzz.py --ckpt ckpt.pt --decks data/decks/gravy_best_1207.json \\
      --games 96 --seed0 7000 --jobs 2 --out /tmp/x/fuzz/
  python3 tools/talishar/policy_fuzz.py --replay /tmp/x/fuzz/mismatch_g7003.json      # ずれた局を再現（方策は不要）
  python3 tools/talishar/policy_fuzz.py --summarize /tmp/x/fuzz/                        # 局ごとの結果（g*.json）をまとめ直す
  python3 tools/talishar/policy_fuzz.py --stats-traces /home/user/gravy/traces2/        # 無作為の記録の筋の集計（比較用）

1 局の流れ（毎判断点）:
  1. Talishar に {"legal":true} を聞く（状態と合法な正規化入力の一覧）。
  2. エンジンに {"check": Talishar の状態} を送る。エンジンはデッキ順の同期（Talishar がシャッフルしたとき。replay と同じ）の後、
     replay と同じ厳しさ（主な項目 → 一致なら state.x）で比べた差と、自分の合法手・方策の観測を返す。差があれば止める。
  3. 合法手の集合（正規化入力）を比べる。違えば止める。
  4. 合法手が 1 つならそのまま（学習時の step_auto と同じ。方策は呼ばない）、2 つ以上なら方策で選ぶ
     （確率に従ってサンプル。--temp、--greedy、--epsilon の確率で一様に無作為）。
  5. 同じ正規化入力を Talishar（Talishar.step_norm）とエンジン（{"a": 行動番号}）に送る。エンジンには Talishar のその手のログと
     次の状態も渡し、無作為の結果（ダイス・無作為に捨てる・追放する）を合わせる（replay と同じ rig）。

ずれた局は、開始のシナリオとそこまでの入力列・両者の状態・差・Talishar の直近のログを mismatch_g<seed>.json に保存する（--replay で再現）。
ずれた後は Talishar 側の状態で続けられないので、その局は止める（巻き戻して別の手で続けるのは未実装）。

チェックポイントの観測の版（net_config["obs_version"]）・次元がエンジン（policy_serve の obs_version・obs_dim）と違えば止まる。
チェックポイントの行動数がエンジンの N_ACTIONS より少ないとき（行動の種類はエンジンの区間の後ろに足すので、同じ観測の版の中では
番号は前方互換。観測の版 2 で番号の割り当て自体が変わったので、版 1 のチェックポイントは観測の版の検査で止まる）は、
方策が出さない番号の合法手があればその判断点だけ合法手から一様に選ぶ（件数は結果の "uniform_fallback"）。
"""
import argparse
import glob
import json
import math
import os
import random
import subprocess
import sys
import time
from collections import Counter, defaultdict

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)
from make_scenario import scenario  # noqa: E402
from record import Talishar, talishar_commit  # noqa: E402

ENGINE = os.path.join(ROOT, "engine", "target", "release", "policy_serve")
DEFAULT_DECK = os.path.join(ROOT, "data", "decks", "gravy_best_1207.json")
LOG_KEEP = 8  # ずれた局に残す Talishar のログ（直近の手数）


def key(n):
    return json.dumps(n, sort_keys=True)


class Engine:
    """policy_serve の常駐プロセス。"""

    def __init__(self, sc, engine=ENGINE):
        self.p = subprocess.Popen([engine], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
        self.hello = self.send({"scenario": sc})
        if "error" in self.hello and "state" not in self.hello:
            raise RuntimeError(f"policy_serve が開始できない: {self.hello['error']}")

    def send(self, obj):
        self.p.stdin.write(json.dumps(obj) + "\n")
        self.p.stdin.flush()
        line = self.p.stdout.readline()
        if not line:
            raise RuntimeError("policy_serve が終了した")
        return json.loads(line)

    def close(self):
        try:
            self.p.stdin.write("\n")
            self.p.stdin.close()
            self.p.wait(timeout=10)
        except Exception:
            self.p.kill()


# ---------------------------------------------------------------- 方策

class Policy:
    """train/ のチェックポイント（net_config・model）を読み、u8 の観測とマスクから行動番号を選ぶ。"""

    def __init__(self, path, temp=1.0, greedy=False, epsilon=0.0, threads=1):
        import torch

        sys.path.insert(0, ROOT)
        from train.model import net_from_config

        torch.set_num_threads(threads)
        self.torch = torch
        ck = torch.load(path, map_location="cpu", weights_only=False)
        # 古い観測の版のチェックポイントは今のエンジンの形へ名前で写す（train/remap.py。PR #22 再レビュー R8）
        # 写すのは観測の版が違い、その版の並び（data/obs_layouts/v{版}.json）があるときだけ。並びの無い版は check_engine が
        # はっきり止め、同じ版で行動数だけ少ないものは写さずに外の番号を一様に選ぶ（uniform_fallback。test_policy_fuzz）
        from train.remap import LAYOUT_DIR, needs_remap, remap_ckpt
        ov = ck["net_config"].get("obs_version")
        # 観測の版が今と同じでカードのビュー（案 2）だけ違うものは、今のエンジンの全カードのビュー（policy_serve の観測）へ写す
        from train.envs import _import_gravy_py
        if (ov is not None and (int(ov) == int(_import_gravy_py().GRAVY_OBS_VERSION)
                                or os.path.exists(os.path.join(LAYOUT_DIR, f"v{int(ov)}.json")))
                and needs_remap(ck["net_config"])):
            ck = remap_ckpt(ck)
        self.cfg = dict(ck["net_config"])
        self.net = net_from_config(ck["net_config"])
        self.net.load_state_dict(ck["model"])
        self.net.eval()
        self.iter = ck.get("iter")
        self.n_actions = int(self.cfg["n_actions"])
        self.temp, self.greedy, self.epsilon = temp, greedy, epsilon

    def check_engine(self, hello):
        """観測の版・次元が違えばはっきり止める。"""
        cv, cd = self.cfg.get("obs_version"), int(self.cfg["obs_dim"])
        ev, ed = hello["obs_version"], hello["obs_dim"]
        if cv != ev or cd != ed:
            raise SystemExit(f"観測の版が違う: チェックポイント 版 {cv}・{cd} 次元 / エンジン 版 {ev}・{ed} 次元。"
                             f"同じ版のエンジンでビルドした policy_serve を使うこと")
        if self.n_actions > hello["n_actions"]:
            raise SystemExit(f"チェックポイントの行動数 {self.n_actions} > エンジンの N_ACTIONS {hello['n_actions']}")

    def choose(self, obs, idxs, rng):
        """idxs: 合法手の行動番号。戻り値 (選んだ番号, 種類 'policy'/'epsilon'/'uniform_fallback', その確率)。"""
        if self.epsilon > 0 and rng.random() < self.epsilon:
            return rng.choice(idxs), "epsilon", 1.0 / len(idxs)
        if any(i >= self.n_actions for i in idxs):
            return rng.choice(idxs), "uniform_fallback", 1.0 / len(idxs)
        torch = self.torch
        o = torch.tensor(obs, dtype=torch.uint8)[None]
        m = torch.zeros(1, self.n_actions, dtype=torch.uint8)
        m[0, idxs] = 1
        with torch.inference_mode():
            lg = self.net.logits(o, m)[0].double()
        sub = lg[idxs]
        if self.greedy:
            j = int(sub.argmax())
            return idxs[j], "policy", 1.0
        p = torch.softmax(sub / max(self.temp, 1e-6), dim=0).tolist()
        u = rng.random()
        acc = 0.0
        for j, pj in enumerate(p):
            acc += pj
            if u < acc:
                return idxs[j], "policy", pj
        return idxs[-1], "policy", p[-1]


class Scripted:
    """--replay 用: 記録した入力列をそのまま流す。"""

    def __init__(self, inputs):
        self.inputs = inputs


# ---------------------------------------------------------------- 1 局

def classify(diff):
    names = [d[0] for d in diff]
    if any(n in ("phase", "current") for n in names):
        return "判断点（フェイズ・手番）"
    if any(n.startswith("x.") for n in names):
        return "state.x（" + names[0].split(".")[1] + (("." + names[0].split(".")[2]) if names[0].count(".") >= 2 and names[0].split(".")[1] in ("p1", "p2") else "") + "）"
    if any(n.endswith(("char", "ally_state")) for n in names):
        return "装備・Ally の状態"
    if any(n in ("layers", "chain", "chain_owner", "links", "past_links") for n in names):
        return "層・チェイン"
    if any(n.endswith(("hand", "deck", "grave", "pitch", "arsenal", "items", "auras", "allies", "banish")) for n in names):
        return "ゾーン"
    if any(n.endswith(("life", "resources")) or n == "ap" for n in names):
        return "数値（ライフ・資源・AP）"
    if "winner" in names:
        return "終局"
    return "その他"


def play_game(seed, sc, chooser, tal_dir, engine, max_steps, verbose=False, rng=None, engine_sc=None, prefix=None,
              avoid=None):
    """1 局を並走させる。chooser は Policy か Scripted。戻り値は結果の辞書（"record" に入力列など）。
    engine_sc: エンジンにだけ別のシナリオを渡す（テストでずれを人工的に作る用）。
    prefix: 先頭の手をこの入力列のとおりに進める（巻き戻し）。avoid: prefix の直後の判断点で避ける正規化入力（別の手で続ける）。"""
    rng = rng or random.Random(seed * 1000003 + 17)
    tal = Talishar(sc, tal_dir)
    eng = Engine(engine_sc or sc, engine)
    if isinstance(chooser, Policy):
        chooser.check_engine(eng.hello)
    res = {"seed": seed, "steps": 0, "decisions": 0, "stop": None, "winner": 0, "turns": 0, "uniform_fallback": 0,
           "epsilon": 0, "synced": 0}
    inputs = []      # [{"k", "n", "idx", "how", "p"}]
    logs = []        # 直近の Talishar のログ
    rows = []        # 集計用（状態の要約と入力）
    t0 = time.time()
    multi = None     # 複数選択（multi_pool）の途中: {"pool": Talishar の 1 手, "picked": [(card, zone)…]}。エンジンは 1 枚ずつ選ぶ
    try:
        for k in range(max_steps):
            if multi is not None:
                # 複数選択の途中: Talishar はまだ進めない（組を 1 回で送る）。エンジンだけ 1 枚ずつ進める
                er = eng.send({})
                pn = multi["pool"]["n"]
                emap = {key(n): (i, n) for i, n in er["legal"]}
                left = [it for it in multi["left"]]
                ok_keys = {key({"card": it["card"], "t": "choose", "zone": it["zone"]}) for it in left}
                if len(multi["picked"]) >= pn["min"]:
                    ok_keys.add(key({"t": "pass"}))
                if not set(emap) <= ok_keys or not emap:
                    res["stop"] = {"kind": "legal", "class": "合法手の一覧", "k": k, "phase": ts["phase"] + "（複数選択の途中）",
                                   "engine_only": sorted(set(emap) - ok_keys), "talishar_only": sorted(ok_keys - set(emap))}
                    res["at"] = {"talishar": ts, "engine": er["state"], "engine_x": er["x"]}
                    break
            else:
                tq = tal.send({"legal": True})
                ts, tlegal = tq["state"], tq["legal"]
                er = eng.send({"check": ts})
            if multi is None and er.get("synced"):
                res["synced"] += 1
            res["turns"] = ts.get("turn", 0)
            if multi is None and len(tlegal) == 1 and tlegal[0]["n"]["t"] == "multi_pool":
                # 複数選択の始まり（record.py と同じく legal.php は選べるカードの一覧と枚数の範囲だけを返す）。エンジンの選択肢
                # （1 枚ずつの choose とパス）が一覧のカードの集合と同じかを比べてから、1 枚ずつ選ぶ
                pn = tlegal[0]["n"]
                pool_keys = {key({"card": it["card"], "t": "choose", "zone": it["zone"]}) for it in pn["items"]}
                if pn["min"] == 0:
                    pool_keys.add(key({"t": "pass"}))
                ekeys = {key(n) for _, n in er["legal"]}
                # エンジンは組を 1 通りに数えるため、カード ID の昇順に選ぶ（後に組を作れるだけ残るカードだけを出す。viserai_h::legal_multi）。
                # なので一覧の一部だけを出すことがある。一覧そのものの一致は replay が opts で比べる。ここは「一覧の外を出さない」だけを見る
                if not er["diff"] and (not ekeys or not ekeys <= pool_keys):
                    res["stop"] = {"kind": "legal", "class": "合法手の一覧", "k": k, "phase": ts["phase"] + "（複数選択）",
                                   "engine_only": sorted(ekeys - pool_keys), "talishar_only": sorted(pool_keys - ekeys)}
                    res["at"] = {"talishar": ts, "engine": er["state"], "engine_x": er["x"]}
                    break
                if not er["diff"]:
                    multi = {"pool": tlegal[0], "picked": [], "left": list(pn["items"])}
                    er["diff"] = []
            if multi is None and er["diff"]:
                res["stop"] = {"kind": "state", "class": classify(er["diff"]), "k": k, "diff": er["diff"][:8]}
                res["at"] = {"talishar": ts, "engine": er["state"], "engine_x": er["x"],
                             "talishar_legal": [x["n"] for x in tlegal], "engine_legal": [n for _, n in er["legal"]]}
                break
            if ts["winner"] != 0 or ts["phase"] == "OVER":
                res["stop"] = {"kind": "end", "winner": ts["winner"], "k": k}
                res["winner"] = ts["winner"]
                break
            emap = {key(n): (i, n) for i, n in er["legal"]}
            tmap = {key(x["n"]): x for x in tlegal} if multi is None else emap
            if set(tmap) != set(emap):
                res["stop"] = {"kind": "legal", "class": "合法手の一覧", "k": k, "phase": ts["phase"],
                               "engine_only": sorted(set(emap) - set(tmap)), "talishar_only": sorted(set(tmap) - set(emap))}
                res["at"] = {"talishar": ts, "engine": er["state"], "engine_x": er["x"]}
                break
            if not tlegal:
                res["stop"] = {"kind": "legal", "class": "合法手が空", "k": k, "phase": ts["phase"]}
                break
            # 行動を選ぶ
            if prefix is not None and k < len(prefix):
                want = key(prefix[k]["n"])
                if want not in emap:
                    res["stop"] = {"kind": "script_mismatch", "k": k, "want": want}
                    break
                idx, n = emap[want]
                how, prob = prefix[k].get("how", "script"), None
            elif isinstance(chooser, Scripted):
                if k >= len(chooser.inputs):
                    res["stop"] = {"kind": "script_end", "k": k}
                    break
                want = key(chooser.inputs[k]["n"])
                if want not in emap:
                    res["stop"] = {"kind": "script_mismatch", "k": k, "want": want}
                    break
                idx, n = emap[want]
                how, prob = chooser.inputs[k].get("how", "script"), None
            elif len(er["legal"]) == 1:
                idx, n = er["legal"][0]
                how, prob = "auto", 1.0
            else:
                idxs = [i for i, _ in er["legal"]]
                if avoid is not None and prefix is not None and k == len(prefix):
                    idxs = [i for i, nn in er["legal"] if key(nn) != key(avoid)] or idxs
                idx, how, prob = chooser.choose(er["obs"], idxs, rng)
                n = next(nn for i, nn in er["legal"] if i == idx)
                res["decisions"] += 1
                if how in ("uniform_fallback", "epsilon"):
                    res[how] += 1
            if verbose:
                print(f"  #{k} {ts['phase']} p{ts['current']} t{ts['turn']} [{how}] -> {key(n)}", flush=True)
            rows.append({"phase": ts["phase"], "current": ts["current"], "main": ts["main"], "turn": ts["turn"],
                         "allies": [len(ts["p1"]["allies"]), len(ts["p2"]["allies"])],
                         "gold": [ts["p1"]["items"].count("gold"), ts["p2"]["items"].count("gold")], "n": n})
            inputs.append({"k": k, "n": n, "idx": idx, "how": how, "p": prob})
            if multi is not None:
                pn = multi["pool"]["n"]
                if n.get("t") == "choose":
                    it = next(x for x in multi["left"] if x["card"] == n.get("card") and x["zone"] == n.get("zone"))
                    multi["left"].remove(it)
                    multi["picked"].append(it)
                    if pn.get("distinct"):
                        nm = lambda c: c.rsplit("_", 1)[0] if c.rsplit("_", 1)[-1] in ("red", "yellow", "blue") else c
                        multi["left"] = [x for x in multi["left"] if nm(x["card"]) != nm(it["card"])]
                final = n.get("t") != "choose" or len(multi["picked"]) >= pn["max"] or not multi["left"]
                if not final:
                    e2 = eng.send({"a": idx})
                    if "error" in e2:
                        res["stop"] = {"kind": "engine_error", "k": k, "error": e2["error"], "n": n}
                        break
                    res["steps"] = k + 1
                    continue
                # 組を Talishar の生の入力に（同じ正規化のカードは一覧の前のものから使う。record.py と同じ）
                raw_r, used, chk = multi["pool"]["r"], set(), []
                for it in multi["picked"]:
                    j = next(j for j, x in enumerate(pn["items"]) if j not in used and x == it)
                    used.add(j)
                    chk.append((j, raw_r["pool"][j]))
                # 画面の入力（チェックボックス）は一覧の順で送られる（record.py も一覧の順に並べる）
                chk = [c for _, c in sorted(chk)]
                multi = None
                r = tal.send({"p": raw_r["p"], "mode": 19, "chk": chk})
            else:
                r = tal.step_norm(n)
            logs.append({"k": k, "n": n, "log": r.get("log", [])})
            del logs[:-LOG_KEEP]
            if "error" in r:
                res["stop"] = {"kind": "talishar_error", "k": k, "error": r["error"], "n": n}
                break
            # Talishar が無作為に選んだ結果（ダイス・無作為に捨てる・追放する）をエンジンに合わせる（replay と同じ）
            e2 = eng.send({"a": idx, "rig": {"log": r.get("log", []), "next": r.get("state", {})}})
            if "error" in e2:
                res["stop"] = {"kind": "engine_error", "k": k, "error": e2["error"], "n": n}
                break
            res["steps"] = k + 1
        else:
            res["stop"] = {"kind": "max_steps", "k": max_steps}
    finally:
        tal.close()
        eng.close()
    res["sec"] = round(time.time() - t0, 2)
    res["record"] = {"scenario": sc, "inputs": inputs, "talishar_logs": logs}
    res["stats"] = game_stats(rows)
    return res


# ---------------------------------------------------------------- 筋の集計（方策と無作為の記録で同じ関数）

def game_stats(rows):
    """rows: [{"phase","current","main","turn","allies":[a1,a2],"gold":[g1,g2],"n":入力}]。"""
    per_turn = Counter()       # (turn) -> 手番の席のパス以外の入力数
    kinds = Counter()
    max_allies = 0
    max_gold = 0
    gold_hist = Counter()      # 判断点ごとの「手番の席の Gold の数」
    ally_hist = Counter()
    for r in rows:
        n = r["n"]
        t = n.get("t")
        kk = t + (":" + n["from"] if "from" in n else "") + (":" + n["zone"] if "zone" in n and t == "choose" else "")
        kinds[kk] += 1
        if t != "pass" and r["current"] == r["main"] and r["phase"] in ("M", "A", "INSTANT"):
            per_turn[r["turn"]] += 1
        m = r["main"] - 1
        max_allies = max(max_allies, max(r["allies"]))
        max_gold = max(max_gold, max(r["gold"]))
        gold_hist[r["gold"][m]] += 1
        ally_hist[r["allies"][m]] += 1
    turns = sorted({r["turn"] for r in rows})
    acts = [per_turn.get(t, 0) for t in turns]
    return {"kinds": dict(kinds), "acts_per_turn": acts, "max_allies": max_allies, "max_gold": max_gold,
            "gold_hist": dict(gold_hist), "ally_hist": dict(ally_hist), "turns": len(turns), "rows": len(rows)}


def merge_stats(stats):
    kinds, gold, ally = Counter(), Counter(), Counter()
    acts, max_allies, max_gold, turns, rows = [], [], [], [], 0
    for s in stats:
        kinds.update(s["kinds"])
        gold.update({int(k): v for k, v in s["gold_hist"].items()})
        ally.update({int(k): v for k, v in s["ally_hist"].items()})
        acts += s["acts_per_turn"]
        max_allies.append(s["max_allies"])
        max_gold.append(s["max_gold"])
        turns.append(s["turns"])
        rows += s["rows"]

    def mean(x):
        return round(sum(x) / len(x), 2) if x else 0

    tot = sum(kinds.values()) or 1
    return {
        "games": len(stats), "inputs": rows, "turns_mean": mean(turns),
        "acts_per_turn_mean": mean(acts), "acts_per_turn_hist": dict(sorted(Counter(min(a, 10) for a in acts).items())),
        "max_allies_hist": dict(sorted(Counter(max_allies).items())), "max_gold_hist": dict(sorted(Counter(max_gold).items())),
        "gold_at_decision": {k: round(v / max(1, sum(gold.values())), 3) for k, v in sorted(gold.items())},
        "allies_at_decision": {k: round(v / max(1, sum(ally.values())), 3) for k, v in sorted(ally.items())},
        "kinds_per_game": {k: round(v / max(1, len(stats)), 1) for k, v in kinds.most_common()},
        "kinds_share": {k: round(v / tot, 4) for k, v in kinds.most_common()},
    }


def stats_from_trace(path):
    rows = []
    with open(path) as f:
        next(f)
        for line in f:
            r = json.loads(line)
            if r.get("input") is None:
                continue
            ts = r["state"]
            rows.append({"phase": ts["phase"], "current": ts["current"], "main": ts["main"], "turn": ts["turn"],
                         "allies": [len(ts["p1"]["allies"]), len(ts["p2"]["allies"])],
                         "gold": [ts["p1"]["items"].count("gold"), ts["p2"]["items"].count("gold")], "n": r["input"]})
    return game_stats(rows)


# ---------------------------------------------------------------- 実行・まとめ

_POLICY = None


def decks_for(cfg, seed):
    """その局の (p1, p2) のデッキ JSON。--decks-dir なら、フォルダのリストから seed で決まる 2 つ（同じ seed は同じ組）。"""
    files = cfg.get("deck_files")
    if files:
        r = random.Random(seed * 1000003 + 17)
        d1 = r.choice(files)
        return d1, r.choice(cfg.get("deck_files2") or files)
    return cfg["deck"], cfg["deck2"] or cfg["deck"]


def _worker(args):
    global _POLICY
    seed, a = args
    if _POLICY is None:
        _POLICY = Policy(a["ckpt"], a["temp"], a["greedy"], a["epsilon"], threads=a["threads"])
    d1, d2 = decks_for(a, seed)
    sc = scenario(d1, d2, seed)
    try:
        r = play_game(seed, sc, _POLICY, a["talishar"], a["engine"], a["max_steps"])
    except Exception as e:  # プロセスの異常終了など。局ごとに残して先へ進む
        r = {"seed": seed, "steps": 0, "decisions": 0, "stop": {"kind": "crash", "error": repr(e)}, "record": {"scenario": sc, "inputs": []},
             "stats": game_stats([])}
    # 巻き戻し: ずれた局は最後に一致した判断点（ずれの 1 手前の入力の前）まで同じ手で進め、そこから別の手で続ける
    branches = []
    cur = r
    for b in range(1, a.get("branches", 0) + 1):
        if cur["stop"]["kind"] not in ("state", "legal") or cur["stop"]["k"] < 1:
            break
        k = cur["stop"]["k"]
        prefix = cur["record"]["inputs"][:k - 1]
        avoid = cur["record"]["inputs"][k - 1]["n"]
        try:
            br = play_game(seed, sc, _POLICY, a["talishar"], a["engine"], a["max_steps"], prefix=prefix, avoid=avoid,
                           rng=random.Random(seed * 7919 + b))
        except Exception as e:
            break
        br["seed"] = seed
        br["branch"] = b
        br["from_k"] = k - 1
        save_game(br, a, suffix=f"_b{b}")
        branches.append({kk: br[kk] for kk in ("branch", "from_k", "steps", "decisions", "stop")})
        cur = br
    r["branches"] = branches
    save_game(r, a)
    return {k: v for k, v in r.items() if k not in ("record", "at")}


def replay_cmd(a, path):
    rel = os.path.relpath(path, ROOT) if path.startswith(ROOT) else path
    return f"python3 tools/talishar/policy_fuzz.py --replay {rel}"


def save_game(r, a, suffix=""):
    out = a["out"]
    summary = {k: v for k, v in r.items() if k not in ("record", "at")}
    summary["ckpt"] = a["ckpt"]
    if not suffix:
        with open(os.path.join(out, f"g{r['seed']}.json"), "w") as f:
            json.dump(summary, f, ensure_ascii=False)
    if r["stop"]["kind"] not in ("end", "max_steps"):
        mm = {"v": 1, "seed": r["seed"], "talishar_commit": a.get("commit"), "ckpt": a["ckpt"],
              "args": {k: a[k] for k in ("temp", "greedy", "epsilon")}, "stop": r["stop"], "at": r.get("at"),
              "scenario": r["record"]["scenario"], "inputs": r["record"]["inputs"],
              "talishar_logs": r["record"].get("talishar_logs", [])}
        p = os.path.join(out, f"mismatch_g{r['seed']}{suffix}.json")
        with open(p, "w") as f:
            json.dump(mm, f, ensure_ascii=False)


def summarize(results, out):
    results = sorted(results, key=lambda r: r["seed"])
    kinds = Counter()
    groups = defaultdict(list)
    for r in results:
        st = r["stop"]
        if st["kind"] in ("state", "legal"):
            label = f"{st['kind']}: {st.get('class')}"
            if st["kind"] == "state":
                label += " / " + ",".join(sorted({d[0] for d in st["diff"]}))[:120]
            else:
                label += f" / {st.get('phase')}"
            groups[label].append(r["seed"])
            kinds[f"{st['kind']}: {st.get('class')}"] += 1
        else:
            kinds[st["kind"]] += 1
    full = sum(1 for r in results if r["stop"]["kind"] in ("end", "max_steps"))
    lines = [f"局 {len(results)}、最後まで一致 {full} 局（終局 {kinds.get('end', 0)}、打ち切り {kinds.get('max_steps', 0)}）、"
             f"一致した判断点 {sum(r['steps'] for r in results)}（うち方策が選んだ {sum(r['decisions'] for r in results)}）",
             f"停止の内訳: {dict(kinds)}",
             f"一様に選んだ判断点（チェックポイントの行動数の外）: {sum(r.get('uniform_fallback', 0) for r in results)}、"
             f"epsilon: {sum(r.get('epsilon', 0) for r in results)}、Talishar のシャッフルに合わせた回数: {sum(r.get('synced', 0) for r in results)}"]
    w = Counter(r.get("winner", 0) for r in results if r["stop"]["kind"] == "end")
    lines.append(f"勝者（終局した局）: p1 {w.get(1, 0)}、p2 {w.get(2, 0)}、平均ターン {sum(r.get('turns', 0) for r in results) / max(1, len(results)):.1f}")
    for label, seeds in sorted(groups.items(), key=lambda x: -len(x[1])):
        lines.append(f"- {len(seeds)} 局: {label}")
        for s in seeds:
            r = next(x for x in results if x["seed"] == s)
            st = r["stop"]
            detail = st.get("diff", [])[:2] if st["kind"] == "state" else {"engine_only": st.get("engine_only"), "talishar_only": st.get("talishar_only")}
            lines.append(f"    g{s} #{st['k']}: {json.dumps(detail, ensure_ascii=False)[:400]}")
            lines.append(f"      再現: {replay_cmd(None, os.path.join(out, f'mismatch_g{s}.json'))}")
    for r in results:
        for b in r.get("branches", []):
            st = b["stop"]
            detail = st.get("diff", [])[:2] if st["kind"] == "state" else {k: st.get(k) for k in ("engine_only", "talishar_only", "error") if k in st}
            lines.append(f"- 巻き戻し g{r['seed']}_b{b['branch']}（#{b['from_k']} から別の手）: 一致 {b['steps']} 手、停止 {st['kind']} {st.get('class', '')}"
                         f" #{st.get('k')}: {json.dumps(detail, ensure_ascii=False)[:300]}")
            if st["kind"] in ("state", "legal"):
                mp = os.path.join(out, f"mismatch_g{r['seed']}_b{b['branch']}.json")
                lines.append(f"      再現: {replay_cmd(None, mp)}")
    others = [r for r in results if r["stop"]["kind"] not in ("end", "max_steps", "state", "legal")]
    for r in others:
        lines.append(f"- g{r['seed']}: {json.dumps(r['stop'], ensure_ascii=False)[:300]}")
    stats = merge_stats([r["stats"] for r in results if r.get("stats")])
    lines.append("筋の集計（方策）: " + json.dumps(stats, ensure_ascii=False))
    text = "\n".join(lines)
    with open(os.path.join(out, "summary.txt"), "w") as f:
        f.write(text + "\n")
    with open(os.path.join(out, "summary.json"), "w") as f:
        json.dump({"kinds": dict(kinds), "groups": groups, "full": full, "games": len(results),
                   "steps": sum(r["steps"] for r in results), "decisions": sum(r["decisions"] for r in results),
                   "stats": stats}, f, ensure_ascii=False)
    return text


def do_replay(path, a):
    mm = json.load(open(path))
    sc = mm["scenario"]
    r = play_game(mm["seed"], sc, Scripted(mm["inputs"]), a.talishar, a.engine, len(mm["inputs"]) + 1, verbose=a.verbose)
    st = r["stop"]
    print(f"g{mm['seed']}: 一致 {r['steps']} 手、停止 {json.dumps(st, ensure_ascii=False)[:3000]}")
    if r.get("at") and st["kind"] in ("state", "legal"):
        t, e = r["at"]["talishar"], r["at"]["engine"]
        print("  talishar:", json.dumps({k: t[k] for k in ("phase", "current", "main", "turn", "ap", "layers", "options")}, ensure_ascii=False))
        print("  engine:  ", json.dumps({k: e[k] for k in ("phase", "current", "main", "turn", "ap", "layers", "options")}, ensure_ascii=False))
        for lg in r["record"]["talishar_logs"][-4:]:
            print(f"  log #{lg['k']} {key(lg['n'])}: {lg['log'][-6:]}")
    return r


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--ckpt")
    ap.add_argument("--decks", default=DEFAULT_DECK, help="デッキ JSON。2 つならカンマ区切りで p1,p2")
    ap.add_argument("--decks-dir", default=None,
                    help="デッキ JSON のフォルダ（例 data/decks/mirror_1207）。局ごとに seed で決まる 2 つのリストを p1・p2 に使う（--decks の代わり）")
    ap.add_argument("--decks-dir2", default=None,
                    help="p2 のリストのフォルダ（v2: 例 --decks-dir data/decks/gravy_vs_levia_1207 --decks-dir2 data/decks/levia_1207）")
    ap.add_argument("--games", type=int, default=96)
    ap.add_argument("--seed0", type=int, default=7000)
    ap.add_argument("--jobs", type=int, default=2)
    ap.add_argument("--threads", type=int, default=1, help="1 プロセスの torch のスレッド数")
    ap.add_argument("--out", default="/tmp/policy_fuzz")
    ap.add_argument("--talishar", default="/tmp/Talishar")
    ap.add_argument("--engine", default=ENGINE)
    ap.add_argument("--max-steps", type=int, default=4000)
    ap.add_argument("--temp", type=float, default=1.0)
    ap.add_argument("--greedy", action="store_true")
    ap.add_argument("--epsilon", type=float, default=0.0)
    ap.add_argument("--branches", type=int, default=2, help="ずれた局を最後の一致点まで巻き戻して別の手で続ける回数")
    ap.add_argument("--replay", help="mismatch_g<seed>.json を再現する")
    ap.add_argument("--verbose", action="store_true")
    ap.add_argument("--summarize", help="出力フォルダの g*.json をまとめ直す")
    ap.add_argument("--stats-traces", help="無作為の記録（g*.jsonl のフォルダ）の筋を集計する")
    a = ap.parse_args(argv)

    if a.replay:
        r = do_replay(a.replay, a)
        return 0 if r["stop"]["kind"] in ("end", "script_end") else 1
    if a.summarize:
        res = [json.load(open(p)) for p in sorted(glob.glob(os.path.join(a.summarize, "g*.json")))]
        print(summarize(res, a.summarize))
        return 0
    if a.stats_traces:
        st = [stats_from_trace(p) for p in sorted(glob.glob(os.path.join(a.stats_traces, "g*.jsonl")))]
        print(json.dumps(merge_stats(st), ensure_ascii=False))
        return 0
    if not a.ckpt:
        ap.error("--ckpt が要る")
    if not os.path.exists(a.engine):
        raise SystemExit(f"{a.engine} が無い（cd engine && cargo build --release -j 2 --bin policy_serve）")
    os.makedirs(a.out, exist_ok=True)
    decks = a.decks.split(",")
    cfg = {"ckpt": os.path.abspath(a.ckpt), "deck": decks[0], "deck2": decks[1] if len(decks) > 1 else None,
           "talishar": a.talishar, "engine": a.engine, "max_steps": a.max_steps, "temp": a.temp, "greedy": a.greedy,
           "epsilon": a.epsilon, "threads": a.threads, "out": a.out, "branches": a.branches, "commit": talishar_commit(a.talishar)}
    if a.decks_dir:
        cfg["deck_files"] = sorted(glob.glob(os.path.join(a.decks_dir, "*.json")))
        if not cfg["deck_files"]:
            raise SystemExit(f"{a.decks_dir} にデッキ JSON が無い")
        if a.decks_dir2:
            cfg["deck_files2"] = sorted(glob.glob(os.path.join(a.decks_dir2, "*.json")))
            if not cfg["deck_files2"]:
                raise SystemExit(f"{a.decks_dir2} にデッキ JSON が無い")
        cfg["deck"], cfg["deck2"] = decks_for(cfg, a.seed0)
    # 先に版を確かめる（全局が同じ理由で落ちないように）
    pol = Policy(cfg["ckpt"], a.temp, a.greedy, a.epsilon, threads=a.threads)
    sc0 = scenario(cfg["deck"], cfg["deck2"] or cfg["deck"], a.seed0)
    e0 = Engine(sc0, a.engine)
    pol.check_engine(e0.hello)
    e0.close()
    del pol
    jobs = [(s, cfg) for s in range(a.seed0, a.seed0 + a.games)]
    results = []
    if a.jobs > 1:
        from concurrent.futures import ProcessPoolExecutor

        with ProcessPoolExecutor(a.jobs) as ex:
            for r in ex.map(_worker, jobs):
                results.append(r)
                print(f"g{r['seed']}: 一致 {r['steps']} 手（方策 {r['decisions']}）、{r['sec']} 秒、停止 {json.dumps(r['stop'], ensure_ascii=False)[:300]}", flush=True)
    else:
        for j in jobs:
            r = _worker(j)
            results.append(r)
            print(f"g{r['seed']}: 一致 {r['steps']} 手（方策 {r['decisions']}）、{r.get('sec')} 秒、停止 {json.dumps(r['stop'], ensure_ascii=False)[:300]}", flush=True)
    res = [json.load(open(p)) for p in sorted(glob.glob(os.path.join(a.out, "g*.json")))]
    print(summarize(res, a.out))
    return 0


if __name__ == "__main__":
    sys.exit(main())
