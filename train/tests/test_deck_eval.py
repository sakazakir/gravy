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


def test_weighted_summary_synthetic():
    """相手の重みつきの成績: 相手ごとの得点率の重みつき平均。対比較の差も相手ごとの差の重みつき平均。"""
    from train.deck_eval import summarize

    # 候補 2 × 相手 2 × 4 局。候補 0 は相手 0 に全勝・相手 1 に全敗、候補 1 は全部引き分け
    rows = []
    for c in range(2):
        for o in range(2):
            for r in range(4):
                res = (1 if o == 0 else -1) if c == 0 else 0
                rows.append((c, o, r // 2, r % 2, r % 2, res))
    rec = {k: np.array([x[i] for x in rows]) for i, k in enumerate(("cand", "opp", "rep", "ep", "first", "result"))}
    rec.update(len=np.ones(len(rows), np.int64), turns=np.ones(len(rows), np.int64), trunc=np.zeros(len(rows), np.int64))
    cs = [dict(BASE, name="a"), dict(BASE, name="b")]
    sm = summarize(rec, cs, [BASE, BASE], ref=1, opp_weights=[0.75, 0.25])
    assert abs(sm["cands"][0]["score"] - 0.75) < 1e-12 and sm["cands"][0]["score_unweighted"] == 0.5
    assert abs(sm["cands"][1]["score"] - 0.5) < 1e-12
    assert abs(sm["pairs"][0]["diff"] - (0.75 * 0.5 + 0.25 * -0.5)) < 1e-12
    sm0 = summarize(rec, cs, [BASE, BASE], ref=1)  # 重みなしは今までどおり
    assert sm0["cands"][0]["score"] == 0.5 and "opp_weights" not in sm0


def test_search_with_meta_confirms_on_holdout(tmp_path):
    """deck_search の既定の流れ: 第 1・2 段は train の側、第 3 段（最終確認）は holdout の側だけ。"""
    from train import deck_search
    from train.tests import mini_meta

    meta = mini_meta.make(tmp_path)
    out = tmp_path / "s"
    deck_search.main(["random", "--opps-meta", meta, "--n-cands", "4", "--kmax", "1", "--games1", "2", "--top", "2",
                      "--games2", "2", "--games3", "2", "--max-decisions", "120", "--threads", "2", "--out", str(out)])
    s1 = json.load(open(out / "stage1.json"))
    s3 = json.load(open(out / "stage3.json"))
    assert s1["opp_names"] == ["m01", "m02", "s001"] and len(s1["opp_weights"]) == 3
    assert s3["opp_names"] == ["m03", "s002"] and abs(s3["opp_weights"][0] - 0.75) < 1e-9
    assert json.load(open(out / "search.json"))["confirm_opps"] == ["m03", "s002"]


def test_draw_value_scoring():
    """引き分けの数え方: 学習の引き分けの報酬（draw_value）と同じ重み。0 なら 0.5 点、−1/3 なら 1/3 点（勝ち 1・負け 0）。"""
    from train.deck_eval import _score
    from train.envs import cap_env_kwargs, cap_spec

    res = np.array([1.0, 0.0, -1.0, 0.0])
    np.testing.assert_allclose(_score(res), [1, 0.5, 0, 0.5])
    np.testing.assert_allclose(_score(res, -1 / 3), [1, 1 / 3, 0, 1 / 3])
    # 候補 0 は 1 勝 1 分、候補 1 は 2 分。零和では同点の差 0.25、−1/3 では 1/3
    rec = dict(cand=np.array([0, 0, 1, 1]), opp=np.zeros(4, int), rep=np.zeros(4, int), ep=np.array([0, 1, 0, 1]),
               first=np.array([0, 1, 0, 1]), result=np.array([1, 0, 0, 0]), turns=np.full(4, 9), len=np.full(4, 99),
               trunc=np.array([0, 1, 1, 1]))
    cs = [dict(BASE, name="a"), dict(BASE, name="b")]
    for dv, sa, sb in ((0.0, 0.75, 0.5), (-1 / 3, 2 / 3, 1 / 3)):
        sm = summarize(rec, cs, [BASE], ref=1, draw_value=dv)
        assert abs(sm["cands"][0]["score"] - sa) < 1e-9 and abs(sm["cands"][1]["score"] - sb) < 1e-9
        assert sm["cands"][0]["wins"] == 1 and sm["cands"][0]["draws"] == 1 and sm["cands"][1]["draws"] == 2
        assert abs(sm["pairs"][0]["diff"] - (sa - sb)) < 1e-9
        # 先攻の席から見た得点: 先攻の局は（1 勝・1 分）、後攻の局は 2 分。引き分けは先攻・後攻とも同じ点
        d = (dv + 1) / 2
        assert abs(sm["seat_first_score"] - (1 + 3 * d) / 4) < 1e-9
        assert abs(sm["cands"][0]["first"]["score"] - 1.0) < 1e-9 and abs(sm["cands"][0]["second"]["score"] - d) < 1e-9
    # 勝ち・引き分けの数は結果から数える（引き分けの点が 0 や 1 になる端の値でも変わらない）
    for dv in (-1.0, 1.0):
        sm = summarize(rec, cs, [BASE], ref=1, draw_value=dv)
        assert sm["cands"][0]["wins"] == 1 and sm["cands"][0]["draws"] == 1 and sm["cands"][1]["wins"] == 0 and sm["cands"][1]["draws"] == 2
        smw = summarize(rec, cs, [BASE], ref=1, draw_value=dv, opp_weights=[1.0])
        assert smw["cands"][0]["wins"] == 1 and smw["cands"][0]["draws"] == 1 and smw["cands"][1]["draws"] == 2
    # cap_spec: チェックポイントの値が既定、明示すれば上書き。make_env に渡す引数には入らない
    assert cap_spec({"draw_value": -0.3333, "max_rounds": 30, "cap_win": "draw"})["draw_value"] == -0.3333
    assert cap_spec({"draw_value": -0.3333}, draw_value=0.0)["draw_value"] == 0.0
    assert cap_spec({})["draw_value"] == 0.0 and cap_spec(None)["draw_value"] == 0.0
    assert "draw_value" not in cap_env_kwargs(cap_spec({"draw_value": -0.3333, "max_rounds": 30}))
    # evaluate: cap_spec の dict を渡すと、その draw_value で数える（無作為の方策、2 ラウンドで打ち切り = ほぼ全部引き分け）
    spec = cap_spec({"draw_value": -1 / 3, "max_rounds": 2, "cap_win": "draw", "max_decisions": 100000})
    sm = evaluate("random", cs, [BASE], games=4, seed=1, max_decisions=spec)
    assert abs(sm["draw_value"] + 1 / 3) < 1e-12
    x = sm["cands"][0]
    assert x["draws"] >= 3 and abs(x["score"] - (x["wins"] + x["draws"] / 3) / x["games"]) < 1e-9
    assert "引き分けは 0.333 点" in to_markdown(sm)
