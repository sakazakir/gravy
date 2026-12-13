"""deck_eval（候補×相手の評価）と deck_search（リッジ・縮小・3 段）の道具のテスト。"""
import json

import numpy as np

from train import decks as D
from train.deck_eval import evaluate, paired, play_decks, shrink, summarize, to_markdown
from train.deck_search import ridge, search

DB = D.CardDB.load()
BASE = D.load(D.DEFAULT_DECK)


def cands(n=3, seed=0):
    rng = np.random.default_rng(seed)
    return [dict(BASE, name="base")] + D.sample_neighbors(BASE, n - 1, 2, DB.main_pool(), rng, DB)


def test_play_decks_balance_and_reproducible():
    c = cands(3)
    opps = [BASE, c[1]]
    rec = play_decks("random", c, opps, games=8, games_per_env=2, seed=3, max_decisions=200)
    assert len(rec["result"]) == 3 * 2 * 8
    for ci in range(3):
        for oi in range(2):
            m = (rec["cand"] == ci) & (rec["opp"] == oi)
            assert m.sum() == 8 and (rec["first"][m] == 0).sum() == 4, "先攻・後攻が同数"
    rec2 = play_decks("random", c, opps, games=8, games_per_env=2, seed=3, max_decisions=200, threads=1)
    for k in ("result", "cand", "opp", "first", "len"):
        np.testing.assert_array_equal(rec[k], rec2[k])
    # 共通の種: 同じ (相手, 複製, 何局目か) の先攻は候補に依らず同じ
    key = rec["opp"] * 1000 + rec["rep"] * 10 + rec["ep"]
    for k_ in np.unique(key):
        assert len(np.unique(rec["first"][key == k_])) == 1


def test_summarize_and_paired():
    c = cands(4, 1)
    sm = evaluate("random", c, [BASE], games=8, seed=5, max_decisions=200, ref=0)
    assert len(sm["cands"]) == 4 and sorted(sm["rank"]) == [0, 1, 2, 3]
    assert sm["pairs"][0]["verdict"] == "基準" and sm["pairs"][0]["diff"] == 0
    for x in sm["cands"]:
        assert x["first"]["games"] == x["second"]["games"] == 4
        lo, hi = x["ci95"]
        assert lo <= x["score"] <= hi
    md = to_markdown(sm)
    assert "対比較" in md and "| 順位 |" in md
    json.dumps(sm)  # JSON にできる


def test_paired_synthetic():
    # 候補 1 は基準より常に 1 局おきに勝つ → 差 +0.5
    n = 40
    rec = dict(cand=np.r_[np.zeros(n, int), np.ones(n, int)], opp=np.zeros(2 * n, int),
               rep=np.r_[np.arange(n), np.arange(n)], ep=np.zeros(2 * n, int),
               result=np.r_[-np.ones(n, int), np.where(np.arange(n) % 2 == 0, 1, -1)])
    p = paired(rec, 0, 2)
    assert abs(p[1]["diff"] - 0.5) < 1e-12 and p[1]["verdict"] == "良い"


def test_shrink():
    b = np.array([0.4, 0.5, 0.6, 0.5, 0.45])
    se = np.full(5, 0.2)  # 誤差が大きい → ばらつきはすべて雑音 → 全部平均に縮む
    sh, tau2, w = shrink(b, se)
    assert tau2 == 0 and np.allclose(sh, sh[0])
    se2 = np.full(5, 0.001)
    sh2, tau2b, _ = shrink(b, se2)
    assert tau2b > 0 and np.allclose(sh2, b, atol=1e-3)


def test_ridge_recovers_values():
    rng = np.random.default_rng(0)
    true = np.array([0.05, -0.03, 0.0, 0.02])
    X = rng.integers(-2, 3, size=(400, 4)).astype(float)
    y = 0.5 + X @ true + rng.normal(0, 0.01, 400)
    b, se, icpt = ridge(X, y, np.ones(400), 1e-3)
    assert np.allclose(b, true, atol=0.005) and abs(icpt - 0.5) < 0.01
    assert (se > 0).all() and (se < 0.01).all()


def test_search_smoke(tmp_path):
    res = search("random", BASE, [BASE], DB.main_pool(), DB, n_cands=10, kmax=2, games1=4, top=3, games2=4, games3=8,
                 seed=2, max_decisions=150, out=str(tmp_path / "s"), log=lambda s: None)
    assert res["stage3"]["verdict"] in ("良い", "悪い", "差なし")
    for f in ("stage1.md", "stage2.json", "stage3.md", "card_values.csv", "best.json", "best_fabrary.txt", "summary.md"):
        assert (tmp_path / "s" / f).exists(), f
    best = D.load(str(tmp_path / "s" / "best.json"))
    assert D.validate(best, DB) == []
