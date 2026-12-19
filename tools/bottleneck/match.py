"""生徒（ボトルネック入り）対 先生の対局。holdout のリスト、50 ラウンド＋ライフの多い方の勝ち（rule A）、確率どおりに打つ。

    python3 -m tools.bottleneck.match CKPT /tmp/bn/st/bn_k2.pt --pairs 128 --out /tmp/bn/match_k2.json
"""
from __future__ import annotations

import argparse
import copy
import json
import time

import torch
import torch.nn as nn

from train.evaluate import load_agent
from train.ladder import deck_pairs, play_ab, summarize
from train.model import Agent

from .distill import Bottleneck


def student(teacher: Agent, bn_path: str) -> Agent:
    ck = torch.load(bn_path, map_location="cpu", weights_only=False)
    bn = Bottleneck(ck["k"], ck["width"])
    bn.load_state_dict(ck["state"])
    net = copy.deepcopy(teacher.net)
    net.pi[-1] = nn.Sequential(bn, net.pi[-1])
    net.eval()
    return Agent(net, "cpu")


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("ckpt")
    ap.add_argument("bn")
    ap.add_argument("--pairs", type=int, default=128)
    ap.add_argument("--seed", type=int, default=777)
    ap.add_argument("--meta", default="data/decks_meta/mirror_1207.json")
    ap.add_argument("--threads", type=int, default=2)
    ap.add_argument("--torch-threads", type=int, default=2)
    ap.add_argument("--out", required=True)
    a = ap.parse_args(argv)
    torch.set_num_threads(a.torch_threads)
    t = load_agent(a.ckpt)
    s = student(t, a.bn)
    decks, c, o, _, _ = deck_pairs(a.meta, a.pairs, a.seed, "holdout")
    t0 = time.time()
    rows = play_ab(s, t, decks, c, o, a.seed, a.threads, cap={"max_rounds": 50, "life_win": True})
    r = summarize(rows, a.pairs)
    r.pop("deal_means")
    r.update(bn=a.bn, sec=time.time() - t0)
    json.dump(r, open(a.out, "w"), indent=1)
    print(json.dumps({k: r[k] for k in ("games", "score", "se", "avg_turns", "sec")}))


if __name__ == "__main__":
    main()
