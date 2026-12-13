"""チェックポイント同士の対戦（train/ladder.py）: Elo の当てはめ、対戦の数え方、デッキの組。"""
import math
import os

import numpy as np
import pytest

from train import ladder
from train.evaluate import RANDOM

META = os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))), "data", "decks_meta", "mirror_1207.json")


def test_fit_bt_recovers_known_strengths():
    true = np.array([0.0, 100.0, 180.0, 240.0, 280.0])   # Elo
    games = []
    for a, b in ladder.schedule(list(range(5)), offsets=(1, 2, 4)):
        p = 1 / (1 + 10 ** (-(true[a] - true[b]) / 400))
        games.append((a, b, p * 100000, 100000))          # 期待値どおりの結果（局数が多い）
    d = ladder.fit_bt(5, games, ridge=1e-6)
    elo = (d - d[0]) * ladder.ELO
    assert np.allclose(elo, true, atol=0.5)
    # 全勝の組があっても発散しない（弱い事前）
    d2 = ladder.fit_bt(2, [(0, 1, 64.0, 64.0)])
    assert np.isfinite(d2).all() and d2[0] > d2[1]


def test_fit_uses_pair_means_and_anchor():
    def m(a, b, pm):
        return dict(a=a, b=b, pair_means=pm, games=4 * len(pm), score=float(np.mean(pm)), se_pair=0.01, seed=1)
    ms = [m("it002000", "it001000", [0.75, 0.5, 0.75, 1.0]), m("it003000", "it002000", [0.5, 0.75, 0.5, 0.75]),
          m("it003000", "it001000", [1.0, 0.75, 0.75, 0.75])]
    r = ladder.fit(ms, boot=20)
    elo = {p["name"]: p["elo"] for p in r["players"]}
    assert r["anchor"] == "it001000" and elo["it001000"] == 0.0
    assert elo["it003000"] > elo["it002000"] > 0
    assert r["total_games"] == 48
    for p in r["players"]:
        assert p["lo"] <= p["elo"] <= p["hi"] or p["name"] == "it001000"
    exp = {(x["a"], x["b"]): x["expected"] for x in r["matches"]}
    assert 0.5 < exp[("it002000", "it001000")] < 1


def test_schedule_and_tag():
    assert ladder.schedule([3000, 1000, 2000]) == [(2000, 1000), (3000, 2000), (3000, 1000)]
    assert ladder.tag("/x/run/ckpt_012000.pt") == "it012000" and ladder.tag(RANDOM) == RANDOM


def test_deck_pairs_fixed_and_train_only():
    d1, c1, o1, n1 = ladder.deck_pairs(META, 16, 7)
    d2, c2, o2, _ = ladder.deck_pairs(META, 16, 7)
    assert (c1 == c2).all() and (o1 == o2).all() and len(d1) == len(n1)
    assert c1.max() < len(d1) and len(set(c1.tolist()) | set(o1.tolist())) > 4
    with pytest.raises(ValueError):
        ladder.deck_pairs(META, 4, 7, split="holdout")


def test_play_ab_rows_are_complete_and_paired():
    decks, c, o, _ = ladder.deck_pairs(META, 3, 1)
    rows = ladder.play_ab(RANDOM, RANDOM, decks, c, o, seed=5, threads=2, max_decisions=300)
    assert len(rows["result"]) == 3 * 4                       # 組 × 4 局
    key = sorted(zip(rows["pair"].tolist(), rows["a_seat"].tolist(), rows["ep"].tolist()))
    assert key == sorted((i, s, e) for i in range(3) for s in (0, 1) for e in (0, 1))
    first = {(p, s, e): f for p, s, e, f in zip(rows["pair"].tolist(), rows["a_seat"].tolist(), rows["ep"].tolist(), rows["first"].tolist())}
    for i in range(3):
        for s in (0, 1):
            assert first[(i, s, 0)] != first[(i, s, 1)]       # 先攻は 2 局で入れ替わる
        assert first[(i, 0, 0)] == first[(i, 1, 0)]           # 席を入れ替えた側も同じ種（同じ先攻の順）
    assert set(rows["result"].tolist()) <= {-1, 0, 1}
    sm = ladder.summarize(rows, 3)
    assert sm["games"] == 12 and sm["wins"] + sm["draws"] + sm["losses"] == 12 and len(sm["pair_means"]) == 3
    # A の得点は席で符号を直す
    s = ladder.score_a(dict(result=np.array([1, 1, -1, 0]), a_seat=np.array([0, 1, 1, 0])))
    assert s.tolist() == [1.0, 0.0, 1.0, 0.5]
