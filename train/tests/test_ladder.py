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
        return dict(a=a, b=b, deal_means=pm, games=2 * len(pm), score=float(np.mean(pm)), se=0.05, seed=1,
                    a_iter=int(a[2:]), b_iter=int(b[2:]))
    ms = [m("it002000", "it001000", [0.75, 0.5, 0.75, 1.0]), m("it003000", "it002000", [0.5, 0.75, 0.5, 0.75]),
          m("it003000", "it001000", [1.0, 0.75, 0.75, 0.75])]
    r = ladder.fit(ms, boot=20)
    elo = {p["name"]: p["elo"] for p in r["players"]}
    assert r["anchor"] == "it001000" and elo["it001000"] == 0.0
    assert elo["it003000"] > elo["it002000"] > 0
    assert r["total_games"] == 24
    assert {p["name"]: p["iter"] for p in r["players"]}["it003000"] == 3000
    assert r["last"] == "it003000" and [x["vs"] for x in r["mono"]] == ["it001000", "it002000"]
    assert all(abs(x["z"]) < 3 for x in r["matches"]) and r["max_abs_z"] >= 0
    for p in r["players"]:
        assert p["lo"] <= p["elo"] <= p["hi"] or p["name"] == "it001000"
    exp = {(x["a"], x["b"]): x["expected"] for x in r["matches"]}
    assert 0.5 < exp[("it002000", "it001000")] < 1


def test_schedule_and_tag():
    assert ladder.schedule([3000, 1000, 2000]) == [(2000, 1000), (3000, 2000), (3000, 1000)]
    # アンカー（固定の相手）への辺を足す。重なる辺は 1 回だけ
    its = [1000 * i for i in range(1, 13)]
    sc = ladder.schedule(its, anchors=(1000, 10000))
    assert len(sc) == len(set(sc)) and (12000, 1000) in sc and (12000, 10000) in sc and (10000, 6000) in sc and (10000, 3000) in sc
    assert all(a > b for a, b in sc)
    # 辺ごとに種が違う
    assert len({ladder.edge_seed(a, b) for a, b in sc}) == len(sc) and ladder.edge_seed(2000, 1000, 1) != ladder.edge_seed(2000, 1000)
    assert ladder.tag("/x/run/ckpt_012000.pt") == "it012000" and ladder.tag(RANDOM) == RANDOM


def test_deck_pairs_holdout_without_train_duplicates():
    from train import decks as D
    from train.deck_dist import load_opps_meta

    d1, c1, o1, n1, dropped = ladder.deck_pairs(META, 16, 7)
    d2, c2, o2, _, _ = ladder.deck_pairs(META, 16, 7)
    assert (c1 == c2).all() and (o1 == o2).all() and len(d1) == len(n1)
    assert c1.max() < len(d1) and len(set(c1.tolist()) | set(o1.tolist())) > 4
    hold, _ = load_opps_meta(META, "holdout")
    train, _ = load_opps_meta(META, "train")
    tk = {D.key(x) for x in train}
    assert len(d1) + len(dropped) == len(hold) and all(D.key(x) not in tk for x in d1)   # 学習用と同じ中身は除く
    assert set(n1) <= {x["name"] for x in hold}
    dt, _, _, nt, dr = ladder.deck_pairs(META, 4, 7, split="train")
    assert len(dt) == len(train) and dr == []
    with pytest.raises(ValueError):
        ladder.deck_pairs(META, 4, 7, split="all")


def test_play_ab_rows_are_complete_and_paired():
    decks, c, o, _, _ = ladder.deck_pairs(META, 3, 1)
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
    assert sm["games"] == 12 and sm["wins"] + sm["draws"] + sm["losses"] == 12
    assert sm["deals"] == 6 and len(sm["deal_means"]) == 6 and 0 <= sm["trunc_rate"] <= 1    # 配牌 = 組 × 先攻の 2 通り
    # 配牌の平均 = A/B を入れ替えた 2 局の平均
    s_all = ladder.score_a(rows)
    for i in range(3):
        for e in (0, 1):
            sel = (rows["pair"] == i) & (rows["ep"] == e)
            assert sel.sum() == 2 and abs(sm["deal_means"][i * 2 + e] - s_all[sel].mean()) < 1e-12
    # A の得点は席で符号を直す
    s = ladder.score_a(dict(result=np.array([1, 1, -1, 0]), a_seat=np.array([0, 1, 1, 0])))
    assert s.tolist() == [1.0, 0.0, 1.0, 0.5]


def test_cap_rule_is_passed_and_kept_apart(tmp_path):
    # 打ち切りの取り決め（ラウンドの上限・ライフの多い席の勝ち）が対局に効き、取り決めの違う結果は別のファイル・別の Elo になる
    decks, c, o, _, _ = ladder.deck_pairs(META, 3, 1)
    cap = ladder.norm_cap(dict(max_rounds=3, life_win=True), 100000)
    r_life = ladder.play_ab(RANDOM, RANDOM, decks, c, o, seed=5, threads=2, cap=cap)
    r_draw = ladder.play_ab(RANDOM, RANDOM, decks, c, o, seed=5, threads=2, cap=dict(cap, life_win=False))
    assert r_life["turns"].max() <= 3 and r_life["trunc"].sum() >= 10
    assert (r_draw["result"][r_draw["trunc"] > 0] == 0).all()
    assert (r_life["result"] != 0).sum() > (r_draw["result"] != 0).sum()
    # 判断の数の上限は、既定（ラウンドの上限つきで 6000）と違うときだけ名前に入る（上限の違う結果を同じファイルとして読み直さない）
    assert ladder.cap_tag(None) == "" and ladder.cap_tag(cap) == "_R3L_D100000" and ladder.cap_tag(ladder.DEFAULT_CAP) == "_R50L"
    assert ladder.cap_tag(dict(cap, max_decisions=ladder.DEFAULT_CAP["max_decisions"])) == "_R3L"
    assert ladder.cap_tag(ladder.norm_cap(None, 2000)) == "_D2000"
    assert ladder.match_path("d", "a.pt", "b.pt", "holdout", 0, False, cap) != ladder.match_path("d", "a.pt", "b.pt", "holdout")
    # load_matches は取り決めで選り分ける
    import json
    base = dict(a="x", b="y", greedy=False, split="holdout")
    for name, cp in (("m_1.json", None), ("m_2.json", cap)):
        rec = dict(base) if cp is None else dict(base, cap=cp)
        with open(tmp_path / name, "w") as f:
            json.dump(rec, f)
    assert len(ladder.load_matches(str(tmp_path))) == 1 and len(ladder.load_matches(str(tmp_path), cap=cap)) == 1
    assert ladder.load_matches(str(tmp_path), cap=cap)[0]["cap"]["max_rounds"] == 3
