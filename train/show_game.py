"""学習した方策の対局を 1 局、人が読める形で書き出す（方策のおかしな手を人が読んで見つけるため）。

    python3 -m train.show_game runs/g1/ckpt_000030.pt                    # 両席とも同じ方策（確率どおりに選ぶ）
    python3 -m train.show_game runs/g1/ckpt_000030.pt --b random --seed 3 # 席 1 は無作為
    python3 -m train.show_game runs/g1/ckpt_000030.pt --greedy --out /tmp/game.txt

判断（合法手が 2 つ以上の判断点）ごとに 1 行: 判断の番号、ラウンド、判断する席（* はその席のターン）、フェイズ、ライフ、
選んだ手（エンジンの正規化入力: 種類とカード ID）、その確率、合法手の数。各ターンの始め（最初の判断）には両者の局面（手札・Ally・Gold など）を出す。
自動で進んだ判断点（合法手が 1 つ）は出ない。席は 0/1（エンジンの p1/p2）。
"""
from __future__ import annotations

import argparse
import json
import sys

import numpy as np
import torch

from .envs import make_env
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


@torch.inference_mode()
def show_game(pols, kind="gravy", seed=0, greedy=False, decks=None, max_decisions=None, out=sys.stdout, max_lines=100000):
    """pols = [席 0 の方策, 席 1 の方策]（Agent か "random"）。結果の dict を返す。"""
    env = make_env(kind, 1, 1, seed, decks, max_decisions)
    v = EnvViews(env)
    rng = np.random.default_rng(seed)
    gen = torch.Generator().manual_seed(seed)  # 確率どおりに選ぶときの乱数（同じ seed なら同じ局）
    acts = np.zeros(1, np.int64)
    last_round = -1
    n = 0
    while n < max_lines:
        d = json.loads(env.describe(0))
        seat = d["seat"]
        if (d["turn"], d["main"]) != last_round:
            last_round = (d["turn"], d["main"])
            print(f"--- ラウンド {d['turn']} 席{d['main']} のターン ---", file=out)
            for k in (0, 1):
                print(side_line(d["snapshot"], k), file=out)
        pol = pols[seat]
        legal = {x["index"]: x["action"] for x in d["legal"]}
        if pol == RANDOM:
            idx = int(rng.choice(sorted(legal)))
            prob = 1.0 / len(legal)
        else:
            lg = pol.logits(v.obs.to(pol.device), v.mask.to(pol.device)).float()
            p = torch.softmax(lg, -1)[0].cpu()
            idx = int(p.argmax()) if greedy else int(torch.multinomial(p, 1, generator=gen))
            prob = float(p[idx])
        mine = "*" if d["main"] == seat else " "
        print(f"{n:4d} R{d['turn']:<2d} 席{seat}{mine} {d['phase']:<16s} life {d['life'][0]:>2}/{d['life'][1]:<2} "
              f"資源 {d['res'][seat]:>2} AP {d['ap']}  → {fmt_action(legal[idx])}  (p={prob:.2f}, 合法手 {len(legal)})",
              file=out)
        acts[0] = idx
        env.step(acts)
        n += 1
        if bool(v.done[0]):
            r = int(v.result[0])
            trunc = int(env.truncated_counts()[0]) > 0
            res = "引き分け（判断の数の上限で打ち切り）" if trunc else ("席0 の勝ち" if r > 0 else "席1 の勝ち" if r < 0 else "引き分け")
            print(f"=== 終局: {res}、判断 {int(v.ep_len[0])}、ラウンド {int(env.last_turns()[0])} ===", file=out)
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
    ap.add_argument("--out", default=None)
    args = ap.parse_args(argv)
    pols, decks, maxd = [], args.decks, args.max_decisions
    for p in (args.a, args.b or args.a):
        if p == RANDOM:
            pols.append(RANDOM)
        else:
            pols.append(load_agent(p))
            ck = torch.load(p, map_location="cpu", weights_only=False)["args"]
            decks = decks or ck.get("decks")
            maxd = maxd or ck.get("max_decisions")
    f = open(args.out, "w") if args.out else sys.stdout
    r = show_game(pols, "gravy", args.seed, args.greedy, decks, maxd, f)
    if args.out:
        f.close()
        print(r)


if __name__ == "__main__":
    main()
