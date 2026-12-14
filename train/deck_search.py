"""デッキ探索（3 段）: 近傍を多数少ない局数で測ってリッジ回帰 → 上位を新しい seed で決勝 → 別の seed（・別の相手）で最終確認。

    python3 -m train.deck_search runs/g1/ckpt_000080.pt --base data/decks/gravy_best_1207.json \\
        --opps data/decks/gravy_best_1207.json --n-cands 96 --kmax 3 --games1 16 --top 8 --games2 64 --games3 256 \\
        --out runs/search1
    python3 -m train.deck_search ... --onecard 6        # 回帰の「1 枚の価値」の符号を直接の対比較（1 枚入れ替え）で確かめる

方策は固定（チェックポイント 1 つ、両席同じ）。評価は train/deck_eval.py（共通の種・先攻後攻を均等）。

- 第 1 段（screen）: 基本のリスト＋1..kmax 枚入れ替えの近傍 n_cands 個を、相手の集合に games1 局ずつ。
  説明変数 = カードごとの枚数の基本との差、目的変数 = 得点率（重み = 局数）でリッジ回帰（λ = --ridge）。
  メインの枚数は一定なので、係数は「平均的な 1 枚に対する、その札 1 枚の価値」（定数ぶんは決まらない）。
  入れ替え「−Y +X」の予測は b_X − b_Y。順位は回帰の予測（--rank-by reg、既定）か縮小推定（shrunk）。
- 第 2 段（final）: 上位 top 個＋基本のリストを新しい seed で games2 局ずつ。基本との対比較（同じ種）と縮小推定の順位。
- 第 3 段（confirm）: 決勝の 1 位と基本のリストを、別の seed（と --confirm-opps があれば別の相手）で games3 局ずつ対比較。
  区間が 0 をまたげば「差なし」（基本のリストのまま）。
- 相手のリスト（ユーザーの決定 2026-12-13）: 既定はミラー用の data/decks/mirror_1207/（メタ data/decks_meta/mirror_1207.json）。
  **第 1・2 段は train の側だけ**（重みつき）、**第 3 段（最終確認・報告の数字）は holdout の側だけ**（重みつき）で測る。
  holdout は探索の途中で見ない（第 1・2 段の選択に使わない）。--opps / --opp-dir を渡したときはそれを使い（等確率）、
  第 3 段は --confirm-opps（無ければ同じ相手）。
- 出力（--out）: stage1.json/md、card_values.csv（札・係数・標準誤差）、stage2.json/md、stage3.json/md、
  best.json（エンジンに渡せるデッキ）、best_fabrary.txt（Fabrary に貼れるテキスト）、summary.md。
"""
from __future__ import annotations

import argparse
import json
import math
import os
import sys
import time

import numpy as np
import torch

from . import decks as D
from .deck_eval import RANDOM, _ckpt_args, evaluate, load_decks, to_markdown
from .envs import add_cap_args, cap_spec
from .evaluate import load_agent


def ridge(X: np.ndarray, y: np.ndarray, w: np.ndarray, lam: float):
    """重み付きリッジ（X・y は重み付き平均で中心化）。戻り値は (係数, サンドイッチの標準誤差, 切片)。"""
    w = w / w.sum()
    xm = (w[:, None] * X).sum(0)
    ym = float((w * y).sum())
    Xc, yc = X - xm, y - ym
    W = w * len(y)
    A = Xc.T @ (W[:, None] * Xc) + lam * np.eye(X.shape[1])
    Ainv = np.linalg.inv(A)
    b = Ainv @ (Xc.T @ (W * yc))
    r = yc - Xc @ b
    meat = (Xc * ((W * r) ** 2)[:, None]).T @ Xc
    cov = Ainv @ meat @ Ainv
    return b, np.sqrt(np.maximum(np.diag(cov), 0)), ym - float(xm @ b)


def card_values(cands: list[dict], scores: np.ndarray, games: np.ndarray, base: dict, lam: float):
    """候補の枚数の差を説明変数にしたリッジ。戻り値は (札の列, 係数, 標準誤差, 予測)。動かない札は除く。"""
    cards = sorted({c for x in cands for c in x["deck"]})
    X = np.stack([D.count_vector(x, cards) - D.count_vector(base, cards) for x in cands])
    keep = np.abs(X).sum(0) > 0
    cards = [c for c, k in zip(cards, keep) if k]
    X = X[:, keep]
    b, se, icpt = ridge(X, scores, games.astype(np.float64), lam)
    pred = icpt + X @ b
    return cards, b, se, pred


def stage_md(title, sm):
    return to_markdown(sm, title)


def onecard(policy, base: dict, swaps: list[tuple[str, str]], opps: list[dict], games: int, seed: int, threads: int,
            max_decisions, opp_weights=None) -> list[dict]:
    """1 枚入れ替え（−Y +X）を基本のリストと直接比べる（同じ種の対比較）。戻り値は入れ替えごとの差と区間。"""
    cands = [dict(base, name="base")]
    for x, y in swaps:
        d = json.loads(json.dumps(base))
        d["deck"][y] -= 1
        if d["deck"][y] == 0:
            del d["deck"][y]
        d["deck"][x] = d["deck"].get(x, 0) + 1
        d["name"] = f"-{y} +{x}"
        cands.append(d)
    sm = evaluate(policy, cands, opps, games, seed, threads, max_decisions, ref=0, opp_weights=opp_weights)
    out = []
    for k, (x, y) in enumerate(swaps):
        p = sm["pairs"][k + 1]
        out.append(dict(add=x, remove=y, diff=p["diff"], ci95=p["ci95"], verdict=p["verdict"], n=p["n"]))
    return out, sm


def search(policy, base: dict, opps: list[dict], candidates: list[str], db: D.CardDB, n_cands=64, kmax=3, games1=16,
           top=8, games2=64, games3=256, seed=1, threads=2, max_decisions=None, lam=1.0, rank_by="reg",
           confirm_opps=None, out=None, log=print, opp_weights=None, confirm_weights=None) -> dict:
    """opps・opp_weights は第 1・2 段の相手（train の側）、confirm_opps・confirm_weights は第 3 段の相手（holdout の側。
    None なら opps と同じ）。重みが None なら等確率。"""
    rng = np.random.default_rng(seed)
    base = D.normalize(base)
    base["name"] = "base"
    res = {"seed": seed, "n_cands": n_cands, "kmax": kmax, "games": [games1, games2, games3], "ridge": lam}
    res["cap"] = max_decisions if isinstance(max_decisions, dict) else {"max_decisions": max_decisions}  # 打ち切りの取り決め
    # 第 1 段
    t0 = time.perf_counter()
    cands = [base] + D.sample_neighbors(base, n_cands, kmax, candidates, rng, db)
    for x in cands:
        D.check(x, db)
    s1 = evaluate(policy, cands, opps, games1, seed * 7 + 1, threads, max_decisions, ref=0, opp_weights=opp_weights)
    sc = np.array([x["score"] for x in s1["cands"]])
    gm = np.array([x["games"] for x in s1["cands"]])
    cards, b, se, pred = card_values(cands, sc, gm, base, lam)
    order_cards = np.argsort(-b)
    res["card_values"] = [dict(card=cards[i], value=float(b[i]), se=float(se[i])) for i in order_cards]
    key1 = pred if rank_by == "reg" else np.array([x["shrunk"] for x in s1["cands"]])
    rank1 = [int(i) for i in np.argsort(-key1, kind="stable") if i != 0][:top]
    res["stage1"] = dict(seconds=time.perf_counter() - t0, n=len(cands), top=rank1, pred=pred.tolist())
    log(f"第 1 段: {len(cands)} デッキ × {games1} 局 × 相手 {len(opps)}（{s1['seconds']:.1f} 秒）")
    # 第 2 段
    t0 = time.perf_counter()
    fin = [base] + [cands[i] for i in rank1]
    s2 = evaluate(policy, fin, opps, games2, seed * 7 + 2, threads, max_decisions, ref=0, opp_weights=opp_weights)
    best2 = max(range(1, len(fin)), key=lambda k: s2["cands"][k]["shrunk"]) if len(fin) > 1 else 0
    res["stage2"] = dict(seconds=time.perf_counter() - t0, best=best2, names=[x["name"] for x in fin])
    log(f"第 2 段: {len(fin)} デッキ × {games2} 局（{s2['seconds']:.1f} 秒）。1 位 {fin[best2]['name']}")
    # 第 3 段
    t0 = time.perf_counter()
    copps, cw = (confirm_opps, confirm_weights) if confirm_opps else (opps, opp_weights)
    s3 = evaluate(policy, [base, fin[best2]], copps, games3, seed * 7 + 3, threads, max_decisions, ref=0, opp_weights=cw)
    res["confirm_opps"] = [x.get("name", "") for x in copps]
    p = s3["pairs"][1]
    adopt = p["verdict"] == "良い"
    best = fin[best2] if adopt else base
    res["stage3"] = dict(seconds=time.perf_counter() - t0, diff=p["diff"], ci95=p["ci95"], verdict=p["verdict"], adopt=adopt)
    log(f"第 3 段: {fin[best2]['name']} − 基本 = {100 * p['diff']:+.1f}%pt [{100 * p['ci95'][0]:+.1f}, {100 * p['ci95'][1]:+.1f}] → {p['verdict']}")
    res["best"] = best
    if out:
        os.makedirs(out, exist_ok=True)
        for k, sm, title in ((1, s1, "第 1 段（screen）"), (2, s2, "第 2 段（決勝）"), (3, s3, "第 3 段（最終確認）")):
            json.dump(sm, open(os.path.join(out, f"stage{k}.json"), "w"), ensure_ascii=False, indent=1)
            open(os.path.join(out, f"stage{k}.md"), "w").write(stage_md(title, sm))
        with open(os.path.join(out, "card_values.csv"), "w") as f:
            f.write("card,value,se\n")
            for r in res["card_values"]:
                f.write(f"{r['card']},{r['value']:.5f},{r['se']:.5f}\n")
        D.save(best, os.path.join(out, "best.json"), name=f"deck_search seed {seed}: {D.diff_text(base, best)}")
        open(os.path.join(out, "best_fabrary.txt"), "w").write(D.fabrary_text(dict(best, name="deck_search best"), db))
        open(os.path.join(out, "summary.md"), "w").write(summary_md(res, base, s1))
        json.dump({k: v for k, v in res.items() if k != "best"}, open(os.path.join(out, "search.json"), "w"),
                  ensure_ascii=False, indent=1)
    return res


def summary_md(res, base, s1) -> str:
    L = ["# デッキ探索の要約", "",
         f"seed {res['seed']}、近傍 {res['n_cands']}（1..{res['kmax']} 枚入れ替え）、局数 {res['games']}、リッジ λ={res['ridge']}。", "",
         "## 1 枚あたりの価値（第 1 段のリッジ。平均的な 1 枚に対する得点率の差 %pt）", "", "| 札 | 価値 | 標準誤差 |", "|---|---|---|"]
    for r in res["card_values"]:
        L.append(f"| {r['card']} | {100 * r['value']:+.2f} | {100 * r['se']:.2f} |")
    st3 = res["stage3"]
    L += ["", "## 結論", "",
          f"決勝の 1 位: {res['stage2']['names'][res['stage2']['best']]}。最終確認の差 {100 * st3['diff']:+.1f}%pt "
          f"[{100 * st3['ci95'][0]:+.1f}, {100 * st3['ci95'][1]:+.1f}] → {st3['verdict']}"
          f"（{'採用' if st3['adopt'] else '基本のリストのまま'}）。", "",
          f"最終のデッキ: {D.diff_text(base, res['best'])}"]
    return "\n".join(L) + "\n"


def main(argv=None):
    ap = argparse.ArgumentParser(description="デッキ探索（近傍 → 決勝 → 最終確認）")
    ap.add_argument("policy", help='チェックポイントか "random"')
    ap.add_argument("--base", default=D.DEFAULT_DECK)
    ap.add_argument("--opps", nargs="*", default=[])
    ap.add_argument("--opp-dir", nargs="*", default=[])
    ap.add_argument("--confirm-opps", nargs="*", default=[], help="第 3 段の相手（--opps のとき。既定は --opps と同じ）")
    ap.add_argument("--opps-meta", default=None,
                    help="相手のリストのメタファイル（--opps / --opp-dir が無ければ data/decks_meta/mirror_1207.json）")
    ap.add_argument("--opps-split", choices=["train", "all"], default="train",
                    help="第 1・2 段の相手の側（holdout は最終確認用なので選べない）")
    ap.add_argument("--confirm-split", choices=["holdout", "train", "all"], default="holdout",
                    help="第 3 段（最終確認）の相手の側（既定 holdout）")
    ap.add_argument("--pool", default=None, help="入れ替え候補のプールのファイル（カンマ区切りで複数可。既定は data/pool.txt,data/pool_v11.txt。対 Levia の 5 枚は data/pool_levia.txt を足したときだけ）")
    ap.add_argument("--n-cands", type=int, default=64)
    ap.add_argument("--kmax", type=int, default=3)
    ap.add_argument("--games1", type=int, default=16)
    ap.add_argument("--top", type=int, default=8)
    ap.add_argument("--games2", type=int, default=64)
    ap.add_argument("--games3", type=int, default=256)
    ap.add_argument("--ridge", type=float, default=1.0)
    ap.add_argument("--rank-by", choices=["reg", "shrunk"], default="reg")
    ap.add_argument("--onecard", type=int, default=0,
                    help="回帰の上位・下位の札から K 個の入れ替え（−下位 +上位 と −上位 +下位）を直接比べ、符号の一致を見る")
    ap.add_argument("--games-onecard", type=int, default=256)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--threads", type=int, default=2)
    ap.add_argument("--torch-threads", type=int, default=2)
    ap.add_argument("--device", default="cpu", help="方策の推論の場所: cpu（既定）・cuda・auto（GPU があれば使う）。同じ seed でも device を変えると対局は変わる")
    ap.add_argument("--draw-value", type=float, default=None,
                    help="引き分けの数え方（勝ち 1・負け 0・引き分け (値+1)/2）。既定はチェックポイントの学習の値（零和なら 0 = 0.5 点）")
    ap.add_argument("--max-decisions", type=int, default=None)
    add_cap_args(ap)
    ap.add_argument("--out", default=None)
    a = ap.parse_args(argv)
    torch.set_num_threads(a.torch_threads)
    db = D.CardDB.load()
    base = D.load(a.base)
    from .deck_dist import DEFAULT_OPPS_META, check_opps, load_opps_meta

    ow = cw = None
    if a.opps or a.opp_dir:
        if a.opps_meta:
            raise SystemExit("--opps-meta と --opps / --opp-dir は同時に使えない")
        opps = load_decks(a.opps, a.opp_dir)
        copps = load_decks(a.confirm_opps) or None
    else:
        meta = a.opps_meta or DEFAULT_OPPS_META
        opps, ow = load_opps_meta(meta, a.opps_split)
        copps, cw = load_opps_meta(meta, a.confirm_split)
    check_opps(opps, db, "第 1・2 段の相手のリスト")
    if copps:
        check_opps(copps, db, "第 3 段の相手のリスト")
    pol = RANDOM if a.policy == RANDOM else load_agent(a.policy, a.device)
    # 打ち切りの取り決めはチェックポイントの学習と同じ（引数で明示した分だけ変える）
    maxd = cap_spec(_ckpt_args(a.policy), a.max_decisions, a.max_rounds, a.cap_win, a.draw_value)
    log = lambda s: print(s, file=sys.stderr, flush=True)  # noqa: E731
    res = search(pol, base, opps, db.main_pool(a.pool), db, a.n_cands, a.kmax, a.games1, a.top, a.games2, a.games3, a.seed,
                 a.threads, maxd, a.ridge, a.rank_by, copps, a.out, log, ow, cw)
    if a.onecard > 0:
        res["onecard"] = check_onecard(pol, D.normalize(base), res["card_values"], opps, a.onecard, a.games_onecard,
                                       a.seed * 7 + 5, a.threads, maxd, db, a.out, log, ow)
    print(json.dumps({k: res[k] for k in ("stage1", "stage2", "stage3")}, ensure_ascii=False)[:2000])


def check_onecard(pol, base, values, opps, k, games, seed, threads, maxd, db, out=None, log=print, opp_weights=None):
    """回帰の係数の差 b_X − b_Y の符号と、直接の対比較（−Y +X）の符号を比べる。入れ替えは上位 X・下位 Y の組から合法なものを k 個。"""
    vals = {r["card"]: r["value"] for r in values}
    hi = [r["card"] for r in values]
    swaps = []
    for x in hi:
        for y in reversed(hi):
            if len(swaps) >= k:
                break
            if x == y or (x, y) in swaps or (y, x) in swaps:
                continue
            if base["deck"].get(y, 0) > 0 and D.can_add(base, x, db):
                swaps.append((x, y))
            elif base["deck"].get(x, 0) > 0 and D.can_add(base, y, db):
                swaps.append((y, x))
    rows, sm = onecard(pol, base, swaps, opps, games, seed, threads, maxd, opp_weights)
    agree = 0
    decided = 0
    for r in rows:
        r["pred"] = vals[r["add"]] - vals[r["remove"]]
        if r["verdict"] in ("良い", "悪い"):
            decided += 1
            agree += (r["pred"] > 0) == (r["diff"] > 0)
        r["sign_agree"] = (r["pred"] > 0) == (r["diff"] > 0)
    log(f"onecard: {len(rows)} 個、符号の一致 {sum(r['sign_agree'] for r in rows)}/{len(rows)}、区間が 0 をまたがないもの {decided} 個のうち一致 {agree}")
    if out:
        L = ["# 1 枚入れ替えの直接比較（回帰の符号の確認）", "", "| 入れ替え | 回帰の予測 %pt | 直接の差 %pt [95%] | 判定 | 符号一致 |",
             "|---|---|---|---|---|"]
        for r in rows:
            L.append(f"| −{r['remove']} +{r['add']} | {100 * r['pred']:+.2f} | {100 * r['diff']:+.1f} "
                     f"[{100 * r['ci95'][0]:+.1f}, {100 * r['ci95'][1]:+.1f}] | {r['verdict']} | {'○' if r['sign_agree'] else '×'} |")
        open(os.path.join(out, "onecard.md"), "w").write("\n".join(L) + "\n")
        json.dump(rows, open(os.path.join(out, "onecard.json"), "w"), ensure_ascii=False, indent=1)
    return rows


if __name__ == "__main__":
    main()
