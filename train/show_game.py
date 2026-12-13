"""学習した方策の対局を 1 局、人が読める形で書き出す（方策のおかしな手を人が読んで見つけるため）。

    python3 -m train.show_game runs/g1/ckpt_000030.pt                    # 両席とも同じ方策（確率どおりに選ぶ）
    python3 -m train.show_game runs/g1/ckpt_000030.pt --b random --seed 3 # 席 1 は無作為
    python3 -m train.show_game runs/g1/ckpt_000030.pt --greedy --out /tmp/game.txt

判断（合法手が 2 つ以上の判断点）ごとに 1 行: 判断の番号、ラウンド、判断する席（* はその席のターン）、フェイズ、ライフ、
選んだ手（エンジンの正規化入力: 種類とカード ID）、その確率、合法手の数、価値（critic: 手番の席から見た勝敗の期待値 −1..1。
critic は相手の手札など隠れ情報も見る）、方策の上位 3 手と確率（`--top 0` で出さない）。
各ターンの始め（最初の判断）には両者の局面（手札・Ally・Gold など）を出す。自動で進んだ判断点（合法手が 1 つ）は出ない。席は 0/1（エンジンの p1/p2）。
最後に 1 局の要約（ターンごとのライフ・ライフ差、出した Ally、作った Gold、ブロックに使った札の数、プレイ・ピッチした札）を Markdown の表で出す。
Gold はスナップショットの Gold の枚数の増分の合計（判断の間に作って使った分は数えない: 下限）。
"""
from __future__ import annotations

import argparse
import json
import sys

import numpy as np
import torch

from .envs import add_cap_args, cap_spec, make_env
from .evaluate import RANDOM, load_agent
from .ppo import EnvViews


def fmt_action(a: dict) -> str:
    t = a.get("t", "?")
    rest = [f"{k}={v}" for k, v in a.items() if k != "t"]
    return t + ("(" + ", ".join(rest) + ")" if rest else "")


def short(cards) -> str:
    from collections import Counter

    c = Counter(cards)
    return ", ".join(f"{k}×{n}" if n > 1 else k for k, n in sorted(c.items())) or "-"


def side_line(snap: dict, k: int) -> str:
    p = snap[f"p{k + 1}"]
    allies = [f"{a}" for a in p.get("allies", [])]
    items = p.get("items", [])
    return (f"  席{k}: life {p['life']}  手札[{short(p['hand'])}]  アーセナル[{short(p.get('arsenal', []))}]  "
            f"Ally[{short(allies)}]  アイテム[{short(items)}]  オーラ[{short(p.get('auras', []))}]  "
            f"墓地 {len(p.get('grave', []))} 枚  デッキ {len(p.get('deck', []))} 枚")


def _gold(snap_p) -> int:
    return sum(1 for x in snap_p.get("items", []) if (x if isinstance(x, str) else str(x)) == "gold")


def _ally_cards():
    from .decks import CardDB

    db = CardDB.load()
    return {k for k, v in db.info.items() if v.get("subtype") == "Ally"}


class TurnLog:
    """ターンごとの要約（ターン = (ラウンド, ターンの持ち主)）。"""

    def __init__(self):
        self.rows = []
        self.cur = None
        self.allies = _ally_cards()

    def start(self, turn, main, snap):
        self.cur = dict(turn=turn, main=main, life0=[snap["p1"]["life"], snap["p2"]["life"]], allies=[], gold=[0, 0],
                        blocks=[0, 0], plays=[], pitches=[[], []], decisions=[0, 0], gold_prev=[_gold(snap["p1"]), _gold(snap["p2"])])
        self.rows.append(self.cur)

    def snap(self, snap):
        if self.cur is None:
            return
        for k in (0, 1):
            g = _gold(snap[f"p{k + 1}"])
            if g > self.cur["gold_prev"][k]:
                self.cur["gold"][k] += g - self.cur["gold_prev"][k]
            self.cur["gold_prev"][k] = g
        self.cur["life1"] = [snap["p1"]["life"], snap["p2"]["life"]]

    def action(self, seat, phase, act: dict):
        if self.cur is None:
            return
        c = self.cur
        c["decisions"][seat] += 1
        t, card = act.get("t"), act.get("card")
        if t == "block":
            c["blocks"][seat] += 1
        elif t == "pitch" and card:
            c["pitches"][seat].append(card)
        elif t == "play" and card:
            c["plays"].append((seat, card))
            if card in self.allies:
                c["allies"].append((seat, card))

    def markdown(self) -> str:
        from collections import Counter

        def short_list(xs):
            cc = Counter(xs)
            return ", ".join(f"{k}×{n}" if n > 1 else k for k, n in cc.items()) or "-"

        L = ["| ラウンド | 持ち主 | ライフ 席0/席1（差） | 判断 | 出した Ally | Gold 作成 0/1 | ブロック 0/1 | プレイ（持ち主） |",
             "|---|---|---|---|---|---|---|---|"]
        for r in self.rows:
            l1 = r.get("life1", r["life0"])
            ally = short_list([f"{c}(席{s})" for s, c in r["allies"]])
            plays = short_list([c for s, c in r["plays"] if s == r["main"]])
            L.append(f"| {r['turn']} | 席{r['main']} | {l1[0]}/{l1[1]}（{l1[0] - l1[1]:+d}） | {sum(r['decisions'])} | {ally} | "
                     f"{r['gold'][0]}/{r['gold'][1]} | {r['blocks'][0]}/{r['blocks'][1]} | {plays} |")
        return "\n".join(L) + "\n"


def top_actions(p: torch.Tensor, legal: dict, k: int = 3) -> str:
    if k <= 0:
        return ""
    vals, idx = torch.topk(p, min(k, len(legal)))
    return "  上位: " + " / ".join(f"{fmt_action(legal.get(int(i), {'t': '?'}))} {float(v):.2f}" for v, i in zip(vals, idx))


@torch.inference_mode()
def show_game(pols, kind="gravy", seed=0, greedy=False, decks=None, max_decisions=None, out=sys.stdout, max_lines=100000,
              top=3, summary=True, max_rounds=None, life_win=None):
    """pols = [席 0 の方策, 席 1 の方策]（Agent か "random"）。結果の dict を返す。"""
    env = make_env(kind, 1, 1, seed, decks, max_decisions, max_rounds=max_rounds, life_win=life_win)
    tl = TurnLog()
    v = EnvViews(env)
    rng = np.random.default_rng(seed)
    gen = torch.Generator().manual_seed(seed)  # 確率どおりに選ぶときの乱数（同じ seed なら同じ局）
    acts = np.zeros(1, np.int64)
    last_round = -1
    n = 0
    while n < max_lines:
        d = json.loads(env.describe(0))
        seat = d["seat"]
        tl.snap(d["snapshot"])
        if (d["turn"], d["main"]) != last_round:
            last_round = (d["turn"], d["main"])
            tl.start(d["turn"], d["main"], d["snapshot"])
            print(f"--- ラウンド {d['turn']} 席{d['main']} のターン ---", file=out)
            for k in (0, 1):
                print(side_line(d["snapshot"], k), file=out)
        pol = pols[seat]
        legal = {x["index"]: x["action"] for x in d["legal"]}
        extra = ""
        if pol == RANDOM:
            idx = int(rng.choice(sorted(legal)))
            prob = 1.0 / len(legal)
        else:
            lg = pol.logits(v.obs.to(pol.device), v.mask.to(pol.device)).float()
            p = torch.softmax(lg, -1)[0].cpu()
            idx = int(p.argmax()) if greedy else int(torch.multinomial(p, 1, generator=gen))
            prob = float(p[idx])
            val = float(pol.value(v.obs.to(pol.device), v.cobs.to(pol.device)).float()[0])
            extra = f" V={val:+.2f}" + top_actions(p, legal, top)
        mine = "*" if d["main"] == seat else " "
        print(f"{n:4d} R{d['turn']:<2d} 席{seat}{mine} {d['phase']:<16s} life {d['life'][0]:>2}/{d['life'][1]:<2} "
              f"資源 {d['res'][seat]:>2} AP {d['ap']}  → {fmt_action(legal[idx])}  (p={prob:.2f}, 合法手 {len(legal)}){extra}",
              file=out)
        tl.action(seat, d["phase"], legal[idx])
        acts[0] = idx
        env.step(acts)
        n += 1
        if bool(v.done[0]):
            r = int(v.result[0])
            trunc = int(env.truncated_counts()[0]) > 0
            res = "席0 の勝ち" if r > 0 else "席1 の勝ち" if r < 0 else "引き分け"
            if trunc:
                res += "（上限で打ち切り" + ("。ライフの多い席の勝ち）" if r != 0 else "）")
            print(f"=== 終局: {res}、判断 {int(v.ep_len[0])}、ラウンド {int(env.last_turns()[0])} ===", file=out)
            if summary:
                print("\n## 1 局の要約（ターンごと）\n", file=out)
                print(tl.markdown(), file=out)
            return dict(result=r, truncated=trunc, decisions=int(v.ep_len[0]), rounds=int(env.last_turns()[0]))
    return dict(result=None, truncated=None, decisions=n, rounds=last_round[0] if last_round != -1 else 0)


def main(argv=None):
    ap = argparse.ArgumentParser(description="学習した方策の対局を 1 局書き出す")
    ap.add_argument("a", help='席 0 の方策（チェックポイントか "random"）')
    ap.add_argument("--b", default=None, help="席 1 の方策（既定は a と同じ）")
    ap.add_argument("--seed", type=int, default=0)
    ap.add_argument("--greedy", action="store_true", help="一番確率の高い手を選ぶ（既定は確率どおり）")
    ap.add_argument("--decks", nargs="+", default=None)
    ap.add_argument("--max-decisions", type=int, default=None)
    add_cap_args(ap)
    ap.add_argument("--top", type=int, default=3, help="各判断で方策の上位何手を出すか（0 で出さない）")
    ap.add_argument("--no-summary", action="store_true")
    ap.add_argument("--out", default=None)
    args = ap.parse_args(argv)
    pols, decks, ck_first = [], args.decks, None
    for p in (args.a, args.b or args.a):
        if p == RANDOM:
            pols.append(RANDOM)
        else:
            pols.append(load_agent(p))
            ck = torch.load(p, map_location="cpu", weights_only=False)["args"]
            decks = decks or ck.get("decks")
            ck_first = ck_first or ck
    f = open(args.out, "w") if args.out else sys.stdout
    # 打ち切りの取り決めは最初のチェックポイントの学習と同じ（引数で明示した分だけ変える）
    cap = cap_spec(ck_first, args.max_decisions, args.max_rounds, args.cap_win)
    r = show_game(pols, "gravy", args.seed, args.greedy, decks, cap["max_decisions"], f, top=args.top, summary=not args.no_summary,
                  max_rounds=cap["max_rounds"], life_win=cap["life_win"])
    if args.out:
        f.close()
        print(r)


if __name__ == "__main__":
    main()
