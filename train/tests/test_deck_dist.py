"""学習用デッキの分布（train/deck_dist.py）と run.py の --deck-pool / --opp-pool: 決定性、重み、合法性、保存→再開。"""
import json
import os

import numpy as np
import torch

from train import decks as D
from train import run
from train.deck_dist import DeckDistribution, deck_int_id
from train.envs import make_env

DB = D.CardDB.load()
BASE = D.load(D.DEFAULT_DECK)


def opp_list():
    x = json.loads(D.dumps(BASE))
    x["deck"]["avast_ye_blue"] -= 1
    x["deck"]["back_alley_breakline_blue"] += 1
    x["name"] = "opp"
    return x


def test_build_deterministic_and_weights():
    dist = DeckDistribution([BASE], [opp_list()], swap_max=3, gear_swap=0.5, n_variants=32, seed=3, db=DB)
    a, b = dist.build(5), dist.build(5)
    assert [D.key(x) for x in a[0]] == [D.key(x) for x in b[0]] and a[1] == b[1] and a[2] == b[2]
    c = dist.build(6)
    assert [D.key(x) for x in a[0]] != [D.key(x) for x in c[0]]
    decks, w, ids = a
    assert abs(sum(w) - 1) < 1e-9
    assert len(set(ids)) == len(ids)
    oid = deck_int_id(D.normalize(opp_list()))
    assert dist.kind(oid) == "opp" and w[ids.index(oid)] >= 0.5 - 1e-9
    for x in decks:
        assert D.validate(x, DB) == []
        assert D.distance(BASE, x) <= 3 + 1 or D.key(x) == D.key(opp_list())
    # 装備は v1 のプールに部位ごとの候補が 1 つしか無いので入れ替わらない（候補が増えれば入れ替わる）
    dist0 = DeckDistribution([BASE], None, swap_max=0, gear_swap=0.0, n_variants=8, seed=0, db=DB)
    d0, w0, _ = dist0.build(1)
    assert len(d0) == 1 and abs(w0[0] - 1) < 1e-9 and dist0.opp_frac == 0


def test_apply_split_seats():
    # 既定（split）: 席 0 = 自分側の変種、席 1 = 相手のリスト。どの局も「探す側 対 人間のリスト」になる
    dist = DeckDistribution([BASE], [opp_list()], swap_max=2, n_variants=16, seed=1, db=DB)
    assert dist.seats == "split" and DeckDistribution.from_config(dist.config()).seats == "split"
    env = make_env("gravy", 256, 2, 0, None, 60)
    n = dist.apply(env, 1)
    env.reset()
    oid = deck_int_id(D.normalize(opp_list()))
    (md, mw, mi), (od, ow, oi) = dist.build_parts(1)
    assert n == len(md) + len(od) and abs(sum(mw) - 1) < 1e-9 and abs(sum(ow) - 1) < 1e-9
    assert env.deck_pool_ids(0) == mi and env.deck_pool_ids(1) == oi == [oid]
    assert (env.deck_id[:, 1] == oid).all() and np.isin(env.deck_id[:, 0], mi).all()
    assert oid not in mi  # この seed の変種に相手のリストと同じ中身は無い（あれば席 0 にも出てよいが、ここでは分けて確かめる）
    for x in md:
        assert D.validate(x, DB) == [] and D.distance(BASE, x) <= 2 + 1
    # 変種は混合（mixed）のときと同じ乱数で作る（席の分け方を変えても同じ変種）
    mixed = DeckDistribution([BASE], [opp_list()], swap_max=2, n_variants=16, seed=1, db=DB, seats="mixed")
    assert {D.key(x) for x in md} | {D.key(D.normalize(opp_list()))} == {D.key(x) for x in mixed.build(1)[0]}
    st = dist.stats(env.deck_id.copy(), np.ones(256, np.int8))
    assert st["deck_games"] == 256 and st["variant_vs_opp_games"] == 256 and st["variant_vs_opp_score"] == 1.0
    st = dist.stats(env.deck_id.copy(), -np.ones(256, np.int8))
    assert st["variant_vs_opp_score"] == 0.0
    # 古いチェックポイント（seats を持たない設定）は mixed として読む
    c = dist.config()
    del c["seats"]
    assert DeckDistribution.from_config(c).seats == "mixed"
    # 相手のリストが無ければ両席とも変種
    d0 = DeckDistribution([BASE], None, swap_max=1, n_variants=4, seed=0, db=DB)
    n0 = d0.apply(env, 1)
    assert env.deck_pool_ids(0) == env.deck_pool_ids(1) and len(env.deck_pool_ids(0)) == n0


def test_apply_and_stats():
    dist = DeckDistribution([BASE], [opp_list()], swap_max=2, n_variants=16, seed=1, db=DB, seats="mixed")
    env = make_env("gravy", 256, 2, 0, None, 60)
    n = dist.apply(env, 1)
    env.reset()
    assert len(env.deck_pool_ids(0)) == n and env.deck_pool_ids(0) == env.deck_pool_ids(1)
    oid = deck_int_id(D.normalize(opp_list()))
    frac = (env.deck_id == oid).mean()
    assert 0.4 < frac < 0.6  # 相手のリストの重み 0.5
    st = dist.stats(env.deck_id.copy(), np.ones(256, np.int8))
    assert st["deck_games"] == 256 and 0 <= st["variant_vs_opp_score"] <= 1


SMALL = ["--env", "gravy", "--envs", "64", "--steps", "8", "--width", "32", "--depth", "1", "--minibatch", "256",
         "--epochs", "1", "--threads", "2", "--league-frac", "0.5", "--snapshot-every", "1", "--eval-every", "0",
         "--max-decisions", "12", "--quiet", "--deck-variants", "8", "--swap-max", "2", "--deck-every", "1"]


def test_run_with_deck_pool_resume_identical(tmp_path):
    pool = tmp_path / "pool"
    opp = tmp_path / "opp"
    D.save(BASE, str(pool / "base.json"))
    D.save(opp_list(), str(opp / "opp.json"))
    extra = ["--deck-pool", str(pool), "--opp-pool", str(opp)]
    a, b = str(tmp_path / "a"), str(tmp_path / "b")
    run.main(SMALL + extra + ["--out", a, "--iters", "4", "--ckpt-every", "2"])
    run.main(SMALL + extra + ["--out", b, "--iters", "2", "--ckpt-every", "2"])
    os.remove(str(opp / "opp.json"))  # 再開はチェックポイントの中のデッキを使う
    run.main(["--out", b, "--iters", "4", "--resume", "--quiet"])
    ma = torch.load(os.path.join(a, "ckpt_000004.pt"), weights_only=False)
    mb = torch.load(os.path.join(b, "ckpt_000004.pt"), weights_only=False)
    for k in ma["model"]:
        assert torch.equal(ma["model"][k], mb["model"][k]), k
    assert ma["deck_dist"]["swap_max"] == 2 and len(ma["deck_dist"]["opps"]) == 1
    rec = [json.loads(x) for x in open(os.path.join(a, "log.jsonl"))]
    assert any("deck_games" in r for r in rec)


# ---- 相手のリストのメタファイル（ミラー用 mirror_1207 と同じ形。テストは v1 だけの小さな組 mini_meta） ----

from train.deck_dist import DEFAULT_OPPS_META, load_opps_meta  # noqa: E402
from train.tests import mini_meta  # noqa: E402


def test_load_opps_meta_splits_and_weights(tmp_path):
    for rel in (False, True):
        meta = mini_meta.make(tmp_path / ("r" if rel else "a"), rel=rel)
        tr, wt = load_opps_meta(meta, "train")
        ho, wh = load_opps_meta(meta, "holdout")
        al, wa = load_opps_meta(meta, "all")
        assert [x["name"] for x in tr] == ["m01", "m02", "s001"] and [x["name"] for x in ho] == ["m03", "s002"]
        assert len(al) == 5 and abs(sum(wt) - 1) < 1e-12 and abs(sum(wh) - 1) < 1e-12 and abs(sum(wa) - 1) < 1e-12
        # 重みは選んだ側の中で正規化（比は保つ）
        assert abs(wt[0] / wt[1] - 0.5 / 0.2) < 1e-9 and abs(wh[0] - 0.15 / 0.20) < 1e-9
        assert not ({D.key(x) for x in tr} & {D.key(x) for x in ho})
    import pytest

    with pytest.raises(ValueError):
        load_opps_meta(meta, "test")


def test_real_mirror_meta_shape():
    """本物の data/decks_meta/mirror_1207.json: train と holdout が重ならず、全リストに重みがあり、ファイルがある。
    （v1.1 のカードが統合されるまで VecEnv には入らないので、ここでは読めることだけを確かめる）"""
    tr, wt = load_opps_meta(DEFAULT_OPPS_META, "train")
    ho, wh = load_opps_meta(DEFAULT_OPPS_META, "holdout")
    assert len(tr) >= 30 and len(ho) >= 10
    assert not ({x["name"] for x in tr} & {x["name"] for x in ho})
    assert abs(sum(wt) - 1) < 1e-9 and abs(sum(wh) - 1) < 1e-9


def test_distribution_uses_meta_weights(tmp_path):
    meta = mini_meta.make(tmp_path)
    opps, w = load_opps_meta(meta, "train")
    dist = DeckDistribution([BASE], opps, swap_max=1, n_variants=4, opp_frac=0.8, seed=2, db=DB, opp_weights=w, seats="mixed")
    decks, weights, ids = dist.build(1)
    for o, wo in zip(opps, w):
        k = ids.index(deck_int_id(D.normalize(o)))
        assert abs(weights[k] - 0.8 * wo) < 1e-9 or D.key(o) in {D.key(x) for x in decks[:4]}
    c = dist.config()
    assert c["opp_weights"] == dist.opp_weights
    d2 = DeckDistribution.from_config(c)
    assert d2.build(1)[1] == weights
    # 古いチェックポイント（opp_weights なし）は等確率
    c.pop("opp_weights")
    assert DeckDistribution.from_config(c).opp_weights == [1 / 3] * 3
    # 実際の頻度（env）が重みどおり
    env = make_env("gravy", 2048, 2, 0, None, 60)
    dist.apply(env, 1)
    env.reset()
    for o, wo in zip(opps, w):
        f = (env.deck_id == deck_int_id(D.normalize(o))).mean()
        assert abs(f - 0.8 * wo) < 0.05, (o["name"], f, 0.8 * wo)
    # 席を分ける既定（split）: 席 1 の中の頻度がメタの重みどおり（席 0 には相手のリストは出ない）
    ds = DeckDistribution([BASE], opps, swap_max=1, n_variants=4, seed=2, db=DB, opp_weights=w)
    ds.apply(env, 1)
    env.reset()
    for o, wo in zip(opps, w):
        oid = deck_int_id(D.normalize(o))
        f = (env.deck_id[:, 1] == oid).mean()
        assert abs(f - wo) < 0.05, (o["name"], f, wo)


def test_run_with_opps_meta_train_only(tmp_path):
    import pytest

    meta = mini_meta.make(tmp_path)
    a = str(tmp_path / "a")
    run.main(SMALL + ["--opps-meta", meta, "--out", a, "--iters", "2", "--ckpt-every", "2"])
    ck = torch.load(os.path.join(a, "ckpt_000002.pt"), weights_only=False)
    names = sorted(D.key(x) for x in ck["deck_dist"]["opps"])
    tr, _ = load_opps_meta(meta, "train")
    assert names == sorted(D.key(x) for x in tr), "学習の相手は train の側だけ"
    assert abs(sum(ck["deck_dist"]["opp_weights"]) - 1) < 1e-9
    with pytest.raises(SystemExit):  # holdout は選べない（argparse の choices）
        run.main(SMALL + ["--opps-meta", meta, "--opps-split", "holdout", "--out", str(tmp_path / "b"), "--iters", "1"])


def test_gear_swap_keeps_one_item_per_slot():
    """プールに無い装備（Quickdodge Flexors）を付けた基本のリストでも、装備の入れ替えで同じ部位が 2 つにならない
    （Viserai 対 Levia の学習の予行で「装備の部位が重なる: spellbound_creepers」で止まった）。"""
    root = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    bases = [D.load(os.path.join(root, "data/decks/viserai_vs_levia_1207", f)) for f in ("v01.json", "v02.json", "v03.json")]
    assert any("quickdodge_flexors" in b["equip"] for b in bases)
    dist = DeckDistribution(bases, None, swap_max=0, gear_swap=1.0, n_variants=64, pool_file=os.path.join(root, "data/pool_viserai.txt"),
                            seed=1, db=DB)
    for x in dist._variants(1):
        slots = [DB.slot(e) for e in x["equip"]]
        assert len(slots) == len(set(slots)), x["equip"]
