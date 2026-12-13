"""多数局のプレイの統計（「この AI は何をしているのか」を読むため）。Markdown と JSON で出す。

    python3 -m train.play_stats runs/g1/ckpt_000080.pt --envs 256 --games-per-env 2 --out /tmp/stats   # /tmp/stats.md と .json
    python3 -m train.play_stats runs/g1/ckpt_000080.pt --b random --deck a.json --opp b.json

出すもの:
- カードごと: プレイ（手札から / 墓地から = watery grave）・ピッチ・ブロック・アーセナルに置いた回数と割合、1 局あたりの回数
- 1 ターンの判断の数（ターンの持ち主の判断。合法手が 1 つで自動に進んだ所は数えない）の平均と分布
- 攻撃対象の選択で Ally を選んだ割合（Ally を選べた選択の中で）
- 装備の能力（Compass of Sunken Depths など、札ごと）・ヒーロー（Gravy Bones）の能力・Ally の起動（札ごと）・アイテム（Gold など）の
  使用・アーセナルからのプレイの 1 局あたりの回数
- Gold を作った数（1 局あたり。観測の me.gold_created の各ターンの最大の合計。判断の無いまま作ってターンが終わった分は数え漏れる: 推測で小さい）
- 先攻の勝率、ラウンド数の分布、打ち切りの割合

行動の意味は行動表（envs.action_table）とフェイズ（観測の phase の one-hot、名前は gravy_phase_names）から決める。
手札の札の行動は P = ピッチ、B = ブロック、それ以外 = プレイ。スロットの行動（装備・Ally）・アーセナル・攻撃対象の札は
VecEnv の action_cards（エンジンの状態から引く。装備が壊れるとスロットが詰まるので、デッキの並びからは決められない）。
"""
from __future__ import annotations

import argparse
import json
import os
import sys
from collections import Counter

import numpy as np
import torch

from . import decks as D
from .envs import _import_gravy_py, action_table, add_cap_args, cap_env_kwargs, cap_spec, make_env
from .evaluate import RANDOM, load_agent
from .ppo import EnvViews


def obs_fields():
    g = _import_gravy_py()
    off, out = 0, {}
    for name, n, _ in g.gravy_obs_layout():
        out.setdefault(name, (off, n))
        off += n
    return out


def kind_names():
    g = _import_gravy_py()
    n = g.GravyVecEnv.N_ACTIONS
    return [g.gravy_action_name(i).split(":")[0] for i in range(n)]


@torch.inference_mode()
def collect(pols, deck0: dict, deck1: dict, n_envs=256, games_per_env=2, seed=0, threads=2, max_decisions=None,
            greedy=False, max_steps=2_000_000) -> dict:
    """pols = [席 0 の方策, 席 1 の方策]（Agent か "random"）。各局で最初の games_per_env 局を数える。"""
    g = _import_gravy_py()
    db = D.CardDB.load()
    env = make_env("gravy", n_envs, threads, seed, **cap_env_kwargs(max_decisions))  # max_decisions は数か cap_spec の dict
    env.set_deck_pool(0, [D.dumps(deck0)])
    env.set_deck_pool(1, [D.dumps(deck1)])
    env.set_first_mode("alternate")
    env.reset()
    torch.manual_seed(seed)
    v = EnvViews(env)
    tab = action_table("gravy")
    kinds = np.array(kind_names())
    kind_of = kinds  # 行動番号 → 種類の名前
    arg_of = tab[:, 3]  # その他の引数（攻撃対象: 0 = ヒーロー、1+ = Ally のスロット）。エンジンの action_table の列
    names = g.gravy_card_ids()
    phases = g.gravy_phase_names()
    F = obs_fields()
    ph0, phn = F["phase"]
    myturn = F["my_turn"][0]
    turn_no = F["turn_no"][0]
    goldc = F["me.gold_created"][0]
    P, B = phases.index("P"), phases.index("B")
    ally_card = np.array([db.get(x) is not None and db.get(x).get("subtype") == "Ally" for x in names] + [False])
    hero_ids = {deck0["hero"], deck1["hero"]}
    tgt_idx = np.flatnonzero(kinds == "target")

    n = n_envs
    counted = np.zeros(n, np.int64)
    active = np.ones(n, bool)
    cnt = Counter()  # (席, 分類, 札) → 回数
    tgt_total = tgt_ally = tgt_avail = tgt_both = tgt_both_ally = 0
    turn_key = np.full(n, -1, np.int64)
    turn_dec = np.zeros(n, np.int64)
    per_turn = []  # 1 ターンの判断の数
    gold_turn_max = np.zeros((n, 2), np.int64)
    gold_total = np.zeros((n, 2), np.int64)
    games = []  # (先攻, 結果, ラウンド, 判断の数, 打ち切り, Gold 席0, Gold 席1)
    acts = np.zeros(n, np.int64)
    rnd = np.zeros(n, np.int64)
    tr_prev = env.truncated_counts().copy()
    step = 0
    while counted.min() < games_per_env and step < max_steps:
        obs = env.obs
        seat = env.seat.astype(np.int64)
        if RANDOM in pols:
            env.random_actions(rnd, seed * 1_000_003 + step)
        outs = []
        for pol in pols:
            if pol == RANDOM:
                outs.append(rnd.copy())
            else:
                a, _ = pol.act(v.obs.to(pol.device), v.mask.to(pol.device), greedy=greedy)
                outs.append(a.cpu().numpy())
        acts[:] = np.where(seat == 0, outs[0], outs[1])
        # 分類（数える局だけ）
        ph = obs[:, ph0:ph0 + phn].argmax(1)
        mt = obs[:, myturn].astype(bool)
        key = obs[:, turn_no].astype(np.int64) * 2 + np.where(mt, seat, 1 - seat)
        changed = (key != turn_key) & (turn_key >= 0)
        if changed.any():
            per_turn.extend(turn_dec[changed & active].tolist())
            gold_total[changed] += gold_turn_max[changed]
            gold_turn_max[changed] = 0
            turn_dec[changed] = 0
        turn_key = key
        turn_dec += mt & active
        gc = obs[:, goldc].astype(np.int64)
        gold_turn_max[np.arange(n), seat] = np.maximum(gold_turn_max[np.arange(n), seat], gc)
        k = kind_of[acts]
        c = env.action_cards(acts)  # スロット・アーセナル・攻撃対象も札に
        for i in np.flatnonzero(active):
            s, kk, cc = int(seat[i]), k[i], int(c[i])
            cname = names[cc] if cc >= 0 else "?"
            if kk == "hand":
                cat = "pitch" if ph[i] == P else "block" if ph[i] == B else "play"
                cnt[(s, cat, names[cc])] += 1
            elif kk == "grave":
                cnt[(s, "play_grave", names[cc])] += 1
            elif kk == "to_arsenal":
                cnt[(s, "arsenal", names[cc])] += 1
            elif kk == "arsenal_play":
                cnt[(s, "play", cname)] += 1
                cnt[(s, "from_arsenal", cname)] += 1
            elif kk == "equip":
                cat = "block" if ph[i] == B else ("hero_ability" if cname in hero_ids else "equip_ability")
                cnt[(s, cat, cname)] += 1
            elif kk == "item":
                cnt[(s, "item", cname)] += 1
            elif kk == "ally":
                cnt[(s, "ally_activate", cname)] += 1
            elif kk == "target":
                tgt_total += 1
                row = env.mask[i]
                ally_ok, hero_ok = bool(row[tgt_idx[1:]].any()), bool(row[tgt_idx[0]])
                is_ally = int(arg_of[acts[i]] > 0)
                if ally_ok:
                    tgt_avail += 1
                    tgt_ally += is_ally
                if ally_ok and hero_ok:
                    tgt_both += 1
                    tgt_both_ally += is_ally
        env.step(acts)
        step += 1
        d = env.done.astype(bool)
        if d.any():
            tr = env.truncated_counts()
            lt = env.last_turns()
            for i in np.flatnonzero(d & active):
                gold_total[i] += gold_turn_max[i]
                games.append((int(env.first[i]), int(env.result[i]), int(lt[i]), int(env.ep_len[i]),
                              int(tr[i] > tr_prev[i]), int(gold_total[i, 0]), int(gold_total[i, 1])))
            gold_total[d] = 0
            gold_turn_max[d] = 0
            turn_key[d] = -1
            turn_dec[d] = 0
            counted += d
            active = counted < games_per_env
            tr_prev = tr.copy()
    return dict(cnt=cnt, tgt=(tgt_total, tgt_avail, tgt_ally, tgt_both, tgt_both_ally), per_turn=np.array(per_turn), games=np.array(games),
                ally_card=ally_card, names=names, steps=step)


def summarize(col: dict, seat_names=("席0", "席1")) -> dict:
    G = col["games"]
    ng = len(G)
    cnt = col["cnt"]
    names = col["names"]
    cats = ["play", "play_grave", "pitch", "block", "arsenal"]
    cards = sorted({c for (_, cat, c) in cnt if cat in cats})
    table = []
    for c in cards:
        row = {"card": c}
        tot = 0
        for cat in cats:
            x = cnt[(0, cat, c)] + cnt[(1, cat, c)]
            row[cat] = x
            tot += x
        row["total"] = tot
        for cat in cats:
            row[cat + "_frac"] = row[cat] / tot if tot else 0.0
        row["per_game"] = tot / max(ng, 1)
        table.append(row)
    table.sort(key=lambda r: -r["total"])
    allies_played = sum(v for (s, cat, c), v in cnt.items() if cat in ("play", "play_grave") and c in names
                        and col["ally_card"][names.index(c)])
    other = {}
    for (s, cat, c), v in cnt.items():
        if cat in ("hero_ability", "equip_ability", "item", "ally_activate", "from_arsenal"):
            other.setdefault(f"{cat}:{c}", 0)
            other[f"{cat}:{c}"] += v
    tt, ta, tal, tb, tbal = col["tgt"]
    pt = col["per_turn"]
    fw = [(1 if (r > 0) == (f == 0) else 0) for f, r, *_ in G if r != 0]
    first_win = float(np.mean(fw)) if fw else float("nan")
    rounds = G[:, 2] if ng else np.zeros(0)
    out = dict(
        games=ng, steps=col["steps"], cards=table,
        per_game={k: v / max(ng, 1) for k, v in sorted(other.items())},
        allies_played_per_game=allies_played / max(ng, 1),
        gold_created_per_game=float(G[:, 5:7].sum() / max(ng, 1)) if ng else 0.0,
        target_decisions=tt, target_with_ally_option=ta, target_ally_frac=(tal / ta) if ta else float("nan"),
        target_with_both=tb, target_ally_frac_both=(tbal / tb) if tb else float("nan"),
        decisions_per_turn=dict(mean=float(pt.mean()) if len(pt) else float("nan"),
                                q=[float(x) for x in np.percentile(pt, [10, 50, 90])] if len(pt) else []),
        first_player_win=first_win,
        draws=int((G[:, 1] == 0).sum()) if ng else 0, truncated=int(G[:, 4].sum()) if ng else 0,
        seat0_score=float(((G[:, 1] + 1) / 2).mean()) if ng else float("nan"),
        rounds=dict(mean=float(rounds.mean()) if ng else float("nan"),
                    hist={int(k): int(v) for k, v in zip(*np.unique(rounds, return_counts=True))}),
        decisions_per_game=float(G[:, 3].mean()) if ng else float("nan"),
    )
    return out


def to_markdown(sm: dict, title="プレイの統計") -> str:
    pc = lambda x: f"{100 * x:.0f}"  # noqa: E731
    L = [f"# {title}", "",
         f"{sm['games']} 局。席 0 の得点率 {100 * sm['seat0_score']:.1f}%、先攻の勝率 {100 * sm['first_player_win']:.1f}%"
         f"（引き分けを除く）、引き分け {sm['draws']}（打ち切り {sm['truncated']}）。",
         f"平均 {sm['rounds']['mean']:.1f} ラウンド・{sm['decisions_per_game']:.0f} 判断。"
         f"1 ターンの判断の数 平均 {sm['decisions_per_turn']['mean']:.1f}（10/50/90% 点 {sm['decisions_per_turn']['q']}）。", "",
         f"- 1 局あたり: Ally を出した {sm['allies_played_per_game']:.1f} 回、Gold を作った {sm['gold_created_per_game']:.1f} 枚（推測: 下限）",
         f"- 攻撃対象の選択 {sm['target_decisions']} 回、そのうち Ally を選べた {sm['target_with_ally_option']} 回で Ally を選んだ割合 "
         f"{100 * sm['target_ally_frac']:.1f}%（ヒーローも選べた {sm['target_with_both']} 回では {100 * sm['target_ally_frac_both']:.1f}%）"]
    for k, x in sm["per_game"].items():
        L.append(f"- {k}: 1 局あたり {x:.2f} 回")
    L += ["", "## カードごとの使われ方（両席の合計。割合 %）", "",
          "| 札 | 回数/局 | プレイ | 墓地から | ピッチ | ブロック | アーセナル |", "|---|---|---|---|---|---|---|"]
    for r in sm["cards"]:
        L.append(f"| {r['card']} | {r['per_game']:.2f} | {pc(r['play_frac'])} | {pc(r['play_grave_frac'])} | "
                 f"{pc(r['pitch_frac'])} | {pc(r['block_frac'])} | {pc(r['arsenal_frac'])} |")
    L += ["", "## ラウンド数の分布", "", "| ラウンド | 局 |", "|---|---|"]
    for k, x in sm["rounds"]["hist"].items():
        L.append(f"| {k} | {x} |")
    return "\n".join(L) + "\n"


def main(argv=None):
    ap = argparse.ArgumentParser(description="多数局のプレイの統計")
    ap.add_argument("a", help='席 0 の方策（チェックポイントか "random"）')
    ap.add_argument("--b", default=None, help="席 1 の方策（既定は a と同じ）")
    ap.add_argument("--deck", default=D.DEFAULT_DECK)
    ap.add_argument("--opp", default=None, help="席 1 のデッキ（既定は --deck と同じ）")
    ap.add_argument("--envs", type=int, default=256)
    ap.add_argument("--games-per-env", type=int, default=2)
    ap.add_argument("--seed", type=int, default=0)
    ap.add_argument("--threads", type=int, default=2)
    ap.add_argument("--torch-threads", type=int, default=2)
    ap.add_argument("--max-decisions", type=int, default=None)
    add_cap_args(ap)
    ap.add_argument("--greedy", action="store_true")
    ap.add_argument("--out", default=None)
    a = ap.parse_args(argv)
    torch.set_num_threads(a.torch_threads)
    pa = RANDOM if a.a == RANDOM else load_agent(a.a)
    bb = a.b or a.a
    pb = pa if bb == a.a else (RANDOM if bb == RANDOM else load_agent(bb))
    deck0 = D.load(a.deck)
    deck1 = D.load(a.opp) if a.opp else deck0
    ck_args = {} if a.a == RANDOM else torch.load(a.a, map_location="cpu", weights_only=False).get("args", {})
    cap = cap_spec(ck_args, a.max_decisions, a.max_rounds, a.cap_win)  # 既定はチェックポイントの学習と同じ取り決め
    col = collect([pa, pb], deck0, deck1, a.envs, a.games_per_env, a.seed, a.threads, cap, a.greedy)
    sm = summarize(col)
    md = to_markdown(sm, f"プレイの統計（{os.path.basename(a.a)} vs {os.path.basename(bb)}）")
    if a.out:
        json.dump(sm, open(a.out + ".json", "w"), ensure_ascii=False, indent=1)
        open(a.out + ".md", "w").write(md)
        print(f"{a.out}.md / .json", file=sys.stderr)
    else:
        print(md)


if __name__ == "__main__":
    main()
