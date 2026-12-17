"""学習の本体（同期: 対局 → 価値 → GAE → 更新）。

    python3 -m train.run --env toy --out runs/toy1 --iters 50
    python3 -m train.run --out runs/toy1 --resume          # runs/toy1 の最新のチェックポイントから続ける
    python3 -m train.run --resume runs/toy1/ckpt_000040.pt --iters 80

ログは <out>/log.jsonl（1 反復 1 行）。時間の内訳（対局の env・推論、価値、GAE、更新、評価、保存、その他）を
実時間と突き合わせ、計っていない時間が大きければ警告を出す。
"""
from __future__ import annotations

import argparse
import glob
import json
import os
import random
import sys
import time
import warnings

import numpy as np
import torch

from .envs import action_table, add_cap_args, cap_kwargs, deck_card_names, deck_files_card_names, dims, make_env, obs_scale_vector, view_names
from .evaluate import RANDOM, play_match
from .league import League
from .model import Agent, net_from_config
from .ppo import Collector, PPOConfig, RolloutBuffer, compute_advantages, make_optimizer, ppo_update, value_diagnostics


def build_parser():
    # 略記（--res-block など）を受け付けない: 再開のときに明示した型の引数を argv から見つけるため（explicit_arch）
    ap = argparse.ArgumentParser(description="Gravy の 2 席自己対戦 PPO", allow_abbrev=False)
    ap.add_argument("--env", default="toy")
    ap.add_argument("--decks", nargs="+", default=None, help="gravy: デッキ JSON のパス（1 つなら両席、2 つなら席 0・席 1）")
    ap.add_argument("--max-decisions", type=int, default=None,
                    help="gravy: 1 局の判断の数の上限（超えたら打ち切り。既定 2000）")
    add_cap_args(ap)
    ap.add_argument("--fresh-env", action="store_true",
                    help="--resume のとき、チェックポイントの対局の途中の状態を戻さず、全局を最初から始める"
                         "（打ち切りの取り決めやエンジンを変えて続きを回すとき。状態のバイト列は版が違うと読めない）")
    # 学習用デッキの分布（gravy。train/deck_dist.py）
    ap.add_argument("--deck-pool", default=None, help="gravy: 基本のリストのディレクトリ（か 1 ファイル）。自分側はここから入れ替える")
    ap.add_argument("--opp-pool", default=None, help="gravy: 相手のリストのディレクトリ（か 1 ファイル）。そのまま・等確率で使う")
    ap.add_argument("--opps-meta", default=None,
                    help="gravy: 相手のリストのメタファイル（例 data/decks_meta/mirror_1207.json）。--opps-split の側を重みつきで相手に使う"
                         "（--opp-pool と同時には使えない）")
    ap.add_argument("--opps-split", choices=["train", "all"], default="train",
                    help="--opps-meta のどの側を使うか。学習は train だけ（holdout は最終確認用なので選べない。all は holdout も混ぜる）")
    ap.add_argument("--swap-max", type=int, default=3, help="自分側の入れ替えの最大枚数（0..この値を一様に）")
    ap.add_argument("--gear-swap", type=float, default=0.1, help="自分側の装備を 1 部位入れ替える確率")
    ap.add_argument("--deck-variants", type=int, default=64, help="作り直しごとの自分側の変種の数")
    ap.add_argument("--opp-frac", type=float, default=None,
                    help="--deck-seats mixed のときの相手のリストの重みの合計（既定 0.5。相手のリストが無ければ 0）")
    ap.add_argument("--deck-seats", choices=["split", "mixed"], default="split",
                    help="split: 席 0 = 自分側の変種、席 1 = 相手のリスト（どの局も 探す側 対 人間のリスト。既定）。"
                         "mixed: 両席が同じ混合から引く（古い作り）")
    ap.add_argument("--bases-from-opps", action="store_true",
                    help="相手のリスト（--opps-meta の train の側）を自分側の基本のリストにも足す（探索の出発点になるリストの近傍も学習する）")
    ap.add_argument("--swap-pool", default=None, help="入れ替え候補のプールのファイル（カンマ区切りで複数可。既定は data/pool.txt,data/pool_v11.txt。対 Levia の 5 枚は data/pool_levia.txt を足したときだけ）")
    ap.add_argument("--deck-every", type=int, default=1, help="この反復ごとに分布を作り直す")
    ap.add_argument("--card-view", default="all",
                    help="gravy: 観測と行動番号のカードのビュー（案 2）。all = 全カード（既定。今までと同じ観測）、pool = この実行のデッキ"
                         "（--decks・--deck-pool・--opps-meta の train の側・--opp-pool）と入れ替え候補（--swap-pool の本体・装備）＋トークン"
                         "（小さい観測と行動で速い）、またはカードの名前の JSON の列のファイル。再開はチェックポイントのビューのまま")
    ap.add_argument("--print-card-view", action="store_true",
                    help="学習せず、この引数の --card-view（all なら全カード）のビューの名前の列を JSON で出して終わる（train.remap --view-json 用）")
    ap.add_argument("--envs", type=int, default=4096)
    ap.add_argument("--threads", type=int, default=2, help="VecEnv のスレッド数")
    ap.add_argument("--torch-threads", type=int, default=0, help="0 なら torch の既定")
    ap.add_argument("--seed", type=int, default=0)
    ap.add_argument("--iters", type=int, default=100, help="この反復の番号まで進める（再開しても通しの番号）")
    ap.add_argument("--device", default="auto")
    # ネット
    ap.add_argument("--width", type=int, default=256)
    ap.add_argument("--depth", type=int, default=2)
    ap.add_argument("--v-width", type=int, default=None)
    ap.add_argument("--v-depth", type=int, default=None)
    ap.add_argument("--obs-scale", type=float, default=0.125, help="観測の係数（区間の表が無い環境だけ。gravy は 1/最大値の目安）")
    ap.add_argument("--head", choices=["linear", "shared"], default="linear",
                    help="方策の頭: linear（Linear(width, N_ACTIONS)）か shared（種類ごとのベクトル · カードの埋め込み）")
    ap.add_argument("--card-dim", type=int, default=32, help="--head shared のカードの埋め込みの次元")
    # 足す部品（既定は無し。学習済みのチェックポイントに後から足すのは train/surgery.py。再開のときはチェックポイントの型が使われる）
    ap.add_argument("--res-blocks", type=int, default=0, help="方策に足す残差 + LayerNorm のブロックの数（--v-res-blocks が無ければ価値にも同じ数）")
    ap.add_argument("--v-res-blocks", type=int, default=None)
    ap.add_argument("--res-expand", type=int, default=2, help="残差ブロックの中の幅の倍率")
    ap.add_argument("--attn-dim", type=int, default=0, help="カードのトークンの attention の枝の次元（0 = 足さない。gravy だけ）")
    ap.add_argument("--attn-heads", type=int, default=4)
    ap.add_argument("--attn-layers", type=int, default=1)
    ap.add_argument("--attn-expand", type=int, default=2)
    ap.add_argument("--amp", action="store_true")
    ap.add_argument("--compile", action="store_true")
    # PPO
    d = PPOConfig()
    ap.add_argument("--steps", type=int, default=d.n_steps)
    ap.add_argument("--gamma", type=float, default=d.gamma)
    ap.add_argument("--lam", type=float, default=d.lam)
    ap.add_argument("--epochs", type=int, default=d.epochs)
    ap.add_argument("--minibatch", type=int, default=d.minibatch)
    ap.add_argument("--clip", type=float, default=d.clip)
    ap.add_argument("--ent-coef", type=float, default=d.ent_coef)
    ap.add_argument("--vf-coef", type=float, default=d.vf_coef)
    ap.add_argument("--lr", type=float, default=None,
                    help=f"学習率（既定 {d.lr}）。再開のとき: 明示した値がチェックポイントの設定と違えば、その値でその時点から始める"
                         "（下げ方の設定があれば引き継ぐ。固定にするなら --lr-decay-iters 0 も付ける）。"
                         "無いか、同じ値（同じコマンドで起動し直した）なら、チェックポイントの設定をそのまま続ける")
    ap.add_argument("--lr-end", type=float, default=None,
                    help="学習率を下げていく先の値（開始の学習率以下）。--lr-decay-iters と組で使う: 下げ始めの反復 F（新しい学習は 0、"
                         "再開で指定を変えたときはチェックポイントの反復）から、反復 F+N でちょうどこの値になるよう毎反復同じ割合で下げ、"
                         "その後はこの値のまま（最初の反復 F+1 は、すでに 1 段下がった値）")
    ap.add_argument("--lr-decay-iters", type=int, default=None,
                    help="--lr-end まで下げるのにかける反復の数 N。0 = 下げない（再開のとき、下げている途中の設定を止めて今の値で固定する）")
    # 下げ始めの反復 F。中で決めてチェックポイントに残す（同じコマンドで起動し直しても、--resume だけで続けても同じ下げ方になる）
    ap.add_argument("--lr-decay-from", type=int, default=None, help=argparse.SUPPRESS)
    ap.add_argument("--max-grad-norm", type=float, default=d.max_grad_norm)
    ap.add_argument("--draw-value", type=float, default=None,
                    help="引き分け（打ち切りを含む）の局で両席が受ける報酬。無し・0 = 零和（勝ち +1・負け −1・引き分け 0）。"
                         "-0.3333 = 大会の勝ち点（勝ち 3・引き分け 1・負け 0）と同じ重みで、引き分けは両者とも損になる。"
                         "再開のときは、明示すればそれを使い、無ければチェックポイントの値")
    # リーグ
    ap.add_argument("--league-frac", type=float, default=0.25)
    ap.add_argument("--league-size", type=int, default=16)
    ap.add_argument("--snapshot-every", type=int, default=10)
    # 評価・保存
    ap.add_argument("--eval-every", type=int, default=10, help="無作為の方策との対戦（0 で無し）")
    ap.add_argument("--eval-envs", type=int, default=1024)
    ap.add_argument("--ckpt-every", type=int, default=10)
    ap.add_argument("--keep", type=int, default=5, help="残すチェックポイントの数（0 で全部）")
    ap.add_argument("--ckpt-no-league", action="store_true",
                    help="チェックポイントに league の相手（過去の重み）を入れない（1 個が小さくなる。再開すると league は空から溜め直す）")
    ap.add_argument("--max-hours", type=float, default=0.0,
                    help="この実行の実時間がこの時間を超えたら、その反復で保存して終わる（0 で無し。--iters より先に来た方で止まる）")
    ap.add_argument("--keep-age", type=float, default=300.0,
                    help="書いてからこの秒数たっていないチェックポイントは --keep を超えても消さない（Vast の退避 sync.py は 60 秒ごと。"
                         "その 5 倍の余裕）")
    ap.add_argument("--out", default="runs/default")
    ap.add_argument("--resume", nargs="?", const="latest", default=None,
                    help="チェックポイントのパス。値なしなら --out の最新")
    ap.add_argument("--warn-gap", type=float, default=0.10, help="計っていない時間が実時間のこの割合を超えたら警告")
    ap.add_argument("--quiet", action="store_true")
    return ap


DEFAULT_DECK = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "data", "decks", "gravy_best_1207.json")


def resolve_card_view(args, dist=None) -> list:
    """--card-view（pool かカードの名前の JSON のファイル）からビューのカードの名前の列（トークンはエンジンが足す）。
    pool: --decks（無ければ既定のデッキ）と学習用デッキの分布（基本・相手のリスト・入れ替え候補・装備の候補）の全カード。"""
    cv = args.card_view
    if cv == "pool":
        names = deck_files_card_names(args.decks or [DEFAULT_DECK])
        if dist is not None:
            names |= dist.card_names()
        return sorted(names)
    with open(cv, encoding="utf-8") as f:
        v = json.load(f)
    if not isinstance(v, list) or not all(isinstance(x, str) for x in v):
        raise ValueError(f"--card-view {cv}: カードの名前の JSON の列")
    return v


def obs_version(kind: str):
    if kind != "gravy":
        return None
    from .envs import _import_gravy_py

    return int(_import_gravy_py().GRAVY_OBS_VERSION)


def ppo_config(a) -> PPOConfig:
    return PPOConfig(n_steps=a.steps, gamma=a.gamma, lam=a.lam, epochs=a.epochs, minibatch=a.minibatch, clip=a.clip,
                     ent_coef=a.ent_coef, vf_coef=a.vf_coef, lr=a.lr if a.lr is not None else PPOConfig().lr,
                     max_grad_norm=a.max_grad_norm,
                     draw_value=float(getattr(a, "draw_value", None) or 0.0))


LR_ARGS = ("lr", "lr_end", "lr_decay_iters")


def lr_at(args, it: int) -> float:
    """反復 it の更新で使う学習率（反復の番号だけで決まるので、再開しても同じ列になる）。
    --lr-end と --lr-decay-iters（N）があれば、下げ始めの反復 F = lr_decay_from から等比で下げる: 反復 F+k は lr·(lr_end/lr)^(k/N)、
    反復 F+N 以降は lr_end。無ければ lr のまま。"""
    if args.lr_end is None or not args.lr_decay_iters:
        return float(args.lr)
    f = min(max((it - int(args.lr_decay_from or 0)) / args.lr_decay_iters, 0.0), 1.0)
    if f >= 1.0:  # 下げ終わった後は lr_end そのもの（べき乗の丸めで 1 ulp ずれた値を残さない）
        return float(args.lr_end)
    return float(args.lr * (args.lr_end / args.lr) ** f)


def latest_ckpt(out: str):
    c = sorted(glob.glob(os.path.join(out, "ckpt_*.pt")))
    return c[-1] if c else None


def _sync(dev):
    if dev.type == "cuda":
        torch.cuda.synchronize()


class Timer:
    def __init__(self, dev):
        self.dev, self.t = dev, {}

    def __call__(self, name):
        tm = self

        class _C:
            def __enter__(self):
                _sync(tm.dev)
                self.s = time.perf_counter()

            def __exit__(self, *e):
                _sync(tm.dev)
                tm.t[name] = tm.t.get(name, 0.0) + time.perf_counter() - self.s

        return _C()


def save_ckpt(path, it, agent, opt, env, league, args, net_config, deck_dist=None, surgery=None, remap=None):
    ck = {
        "iter": it,
        "model": agent.net.state_dict(),
        "opt": opt.state_dict(),
        "net_config": net_config,
        "args": vars(args),
        "env_state": bytes(env.get_state()),
        "league": None if getattr(args, "ckpt_no_league", False) else league.state_dict(),
        "rng_torch": torch.get_rng_state(),
        "rng_cuda": torch.cuda.get_rng_state_all() if torch.cuda.is_available() else None,
        "rng_np": np.random.get_state(),
        "rng_py": random.getstate(),
        "deck_dist": deck_dist,  # 学習用デッキの分布の設定（デッキの中身ごと）。無ければ None
    }
    if surgery:  # 型を作り替えた記録（train/surgery.py）。続きのチェックポイントにも残す
        ck["surgery"] = surgery
    if remap:  # 古い観測の版から写した記録（train/remap.py）。続きのチェックポイントにも残す
        ck["remap"] = remap
    tmp = path + ".tmp"
    torch.save(ck, tmp)
    os.replace(tmp, path)


def arch_signature(cfg: dict) -> dict:
    """ネットの型（重みの形を決める設定）を比べられる形にしたもの。再開のとき、引数から作った型とチェックポイントの型を比べる。"""
    rb = int(cfg.get("res_blocks") or 0)
    vrb = cfg.get("v_res_blocks")
    vrb = rb if vrb is None else int(vrb)
    at = cfg.get("attn")
    return dict(width=cfg.get("width"), depth=cfg.get("depth"), v_width=cfg.get("v_width") or cfg.get("width"),
                v_depth=cfg.get("v_depth") or cfg.get("depth"), head=cfg.get("head") or "linear", res_blocks=rb, v_res_blocks=vrb,
                res_expand=int(cfg.get("res_expand") or 2) if (rb or vrb) else None, attn_d=int(at["d"]) if at else 0,
                attn_heads=int(at.get("heads", 4)) if at else None, attn_layers=int(at.get("layers", 1)) if at else None,
                attn_expand=int(at.get("expand", 2)) if at else None)


def check_compat(saved: dict, now: dict):
    """チェックポイントのネットの設定が今のエンジンと合うか。観測の版・観測の次元・critic の次元・行動数のどれかが違えば
    はっきりしたエラーで止める（違う形の重みを黙って読まない。行動数はカードの実装で種類が増えると変わる）。"""
    bad = []
    for k, name in (("obs_version", "観測の版"), ("obs_dim", "観測の次元"), ("cobs_dim", "critic の追加の次元"), ("n_actions", "行動数")):
        if saved.get(k) != now.get(k):
            bad.append(f"{name}（{k}）: チェックポイント {saved.get(k)} / 今のエンジン {now.get(k)}")
    if bad:
        raise ValueError("チェックポイントが今のエンジンと合わない（新しく学習し直すか、古い観測の版なら python3 -m train.remap で"
                         "写してから --fresh-env で再開する）: " + "; ".join(bad))


def prune(out, keep, keep_age: float = 0.0, now: float | None = None):
    """新しい keep 個を残して古いチェックポイントを消す。ただし書いてから keep_age 秒たっていないものは消さない
    （台の外への退避 scripts/vast/sync.py は CKPT_SEC=60 秒ごとなので、それより速く消すと取りこぼす）。"""
    if keep <= 0:
        return
    now = time.time() if now is None else now
    for p in sorted(glob.glob(os.path.join(out, "ckpt_*.pt")))[:-keep]:
        try:
            if now - os.path.getmtime(p) < keep_age:
                continue
            os.remove(p)
        except OSError:
            pass


# 型を決める引数（再開のときに明示したら、チェックポイントの型と同じか確かめる）
ARCH_FLAGS = {"--width": "width", "--depth": "depth", "--v-width": "v_width", "--v-depth": "v_depth", "--head": "head",
              "--res-blocks": "res_blocks", "--v-res-blocks": "v_res_blocks", "--res-expand": "res_expand", "--attn-dim": "attn_dim",
              "--attn-heads": "attn_heads", "--attn-layers": "attn_layers", "--attn-expand": "attn_expand"}


def explicit_arch(argv) -> set:
    """argv の中で明示した、型を決める引数（args の名前）。"""
    return {ARCH_FLAGS[a.split("=")[0]] for a in argv if a.split("=")[0] in ARCH_FLAGS}


def train(args, explicit: set | frozenset = frozenset()) -> dict:
    """学習を回し、最後の反復のログ（dict）を返す。explicit は argv で明示した型の引数の名前（main が渡す。再開の確かめ用）。"""
    given = {k: getattr(args, k) for k in explicit}
    if args.torch_threads > 0:
        torch.set_num_threads(args.torch_threads)
    dev = torch.device(("cuda" if torch.cuda.is_available() else "cpu") if args.device == "auto" else args.device)
    os.makedirs(args.out, exist_ok=True)

    ck = None
    if args.resume:
        path = latest_ckpt(args.out) if args.resume == "latest" else args.resume
        if path is None:
            raise FileNotFoundError(f"{args.out} にチェックポイントが無い")
        ck = torch.load(path, map_location="cpu", weights_only=False)
        # 形に関わる設定はチェックポイントのものを使う（反復の上限・出力先・表示などは今の引数）
        # threads は結果に影響しない（局ごとの種で決まる）。max_hours・fresh_env は「今回の実行の」設定。
        keep_now = {"iters", "out", "resume", "quiet", "eval_every", "ckpt_every", "keep", "keep_age", "warn_gap", "device",
                    "torch_threads", "threads", "eval_envs", "max_hours", "fresh_env"}
        # 打ち切りの取り決めは、続きを回すときに引数で明示すればそれを使い、無ければチェックポイントのもの
        explicit = {"max_decisions", "max_rounds", "cap_win", "draw_value"}
        # 学習率の指定（--lr・--lr-end・--lr-decay-iters）: 何も明示していないか、明示した値がチェックポイントに残っている値と全部同じ
        # （同じコマンドで起動し直した）なら、チェックポイントの設定をそのまま続ける（下げている途中ならその続き）。
        # 1 つでも違えば、この時点から新しく始める（明示していない項目はチェックポイントの値。学習率は、その時点で使っていた値）
        ck_lr = {k: ck["args"].get(k) for k in LR_ARGS}
        lr_new = any(getattr(args, k) is not None and getattr(args, k) != ck_lr[k] for k in LR_ARGS)
        for k, v in ck["args"].items():
            if k in keep_now or not hasattr(args, k) or (k in explicit and getattr(args, k) is not None):
                continue
            if k == "ckpt_no_league" and getattr(args, k):
                continue  # 保存のしかたの設定: 再開時に付けたらそれを使う（付けなければチェックポイントの値を引き継ぐ）
            if lr_new and (k in LR_ARGS or k == "lr_decay_from"):
                continue
            setattr(args, k, v)
        if lr_new:
            if args.lr is None:
                args.lr = float(ck["opt"]["param_groups"][0]["lr"])
            if args.lr_end is None:
                args.lr_end = ck_lr["lr_end"]
            if args.lr_decay_iters is None:
                args.lr_decay_iters = ck_lr["lr_decay_iters"]
            args.lr_decay_from = int(ck["iter"])
            if int(ck["iter"]) >= args.iters:
                print(f"警告: --iters {args.iters} に達していて 1 反復も回らないので、学習率の新しい指定はチェックポイントに残らない", file=sys.stderr)
    if args.lr is None:
        args.lr = PPOConfig().lr
    if args.lr_decay_from is None:
        args.lr_decay_from = 0
    if args.lr_decay_iters == 0:  # 0 = 下げない
        args.lr_end, args.lr_decay_iters = None, None
    if (args.lr_end is None) != (args.lr_decay_iters is None):
        raise ValueError("--lr-end と --lr-decay-iters は組で指定する")
    if args.lr <= 0 or (args.lr_end is not None and (args.lr_end <= 0 or args.lr_decay_iters < 0)):
        raise ValueError("学習率は正の数、--lr-decay-iters は 0 以上")
    if args.lr_end is not None and args.lr_end > args.lr * (1 + 1e-9):
        raise ValueError(f"--lr-end {args.lr_end} が開始の学習率 {args.lr} より大きい（上げていく指定はできない。"
                         "下げるのをやめるなら --lr-decay-iters 0）")

    torch.manual_seed(args.seed)
    np.random.seed(args.seed)
    random.seed(args.seed)

    dist = None
    if ck is not None and ck.get("deck_dist") is not None:
        from .deck_dist import DeckDistribution

        dist = DeckDistribution.from_config(ck["deck_dist"])  # デッキの中身はチェックポイントのもの
    elif args.deck_pool or args.opp_pool or getattr(args, "opps_meta", None):
        if args.env != "gravy":
            raise ValueError("--deck-pool / --opp-pool / --opps-meta は gravy だけ")
        if args.opp_pool and args.opps_meta:
            raise ValueError("--opp-pool と --opps-meta は同時に使えない")
        from .deck_dist import DeckDistribution, load_dir, load_opps_meta
        from .decks import key as D_key

        bases = load_dir(args.deck_pool) if args.deck_pool else load_dir(args.decks[0] if args.decks else
                                                                         os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "data", "decks", "gravy_best_1207.json"))
        opp_w = None
        if args.opps_meta:
            if args.opps_split == "holdout":
                raise ValueError("学習に holdout は使わない（最終確認用）")
            opps, opp_w = load_opps_meta(args.opps_meta, args.opps_split)
        else:
            opps = load_dir(args.opp_pool) if args.opp_pool else []
        if args.bases_from_opps:
            have = {D_key(b) for b in bases}
            bases = bases + [o for o in opps if D_key(o) not in have]
        dist = DeckDistribution(bases, opps, args.swap_max, args.gear_swap, args.deck_variants, args.opp_frac,
                                args.swap_pool, args.seed, opp_weights=opp_w, seats=args.deck_seats)
    # カードのビュー（案 2）: 再開はチェックポイントのもの、新しく始めるときは --card-view から。all は env に渡さない（今までと同じ）
    view = None
    if ck is not None and ck["net_config"].get("card_view") is not None:
        view = list(ck["net_config"]["card_view"])
    elif args.env == "gravy" and (getattr(args, "card_view", None) or "all") != "all":
        view = resolve_card_view(args, dist)
    if getattr(args, "print_card_view", False):
        names = view_names(resolve_card_view(args, dist) if args.card_view != "all" else None)
        print(json.dumps(names, ensure_ascii=False))
        return {"card_view": names}
    if view is not None:
        # この実行のデッキ（--decks・分布の全カード）がビューに入っているか（入っていないと VecEnv がデッキを拒否する）
        have = set(view_names(view))
        need = deck_files_card_names(args.decks or [DEFAULT_DECK]) | (dist.card_names() if dist is not None else set())
        miss = sorted(need - have)
        if miss:
            raise ValueError(f"この実行のデッキ・入れ替え候補のカード {miss[:8]}{'…' if len(miss) > 8 else ''}（{len(miss)} 枚）が"
                             "チェックポイントのカードのビューに無い。同じ引数に --print-card-view を付けてビューを JSON に書き、"
                             "python3 -m train.remap SRC DST --view-json そのファイル で写してから --fresh-env で再開する")
    obs_dim, cobs_dim, n_actions = dims(args.env, view)
    net_config = dict(obs_dim=obs_dim, cobs_dim=cobs_dim, n_actions=n_actions, width=args.width, depth=args.depth,
                      v_width=args.v_width, v_depth=args.v_depth, obs_scale=args.obs_scale,
                      scale=obs_scale_vector(args.env, view=view), obs_version=obs_version(args.env), head=args.head,
                      action_table=action_table(args.env, view).tolist() if args.head == "shared" else None, card_dim=args.card_dim)
    if args.env == "gravy":
        net_config["card_view"] = view_names(view)
    # 足す部品の設定は、使うときだけ入れる（無ければ今までと同じ設定の dict。部品を知らないコードでも読める）
    if args.res_blocks or args.v_res_blocks:
        net_config.update(res_blocks=args.res_blocks, v_res_blocks=args.v_res_blocks, res_expand=args.res_expand)
    if args.attn_dim:
        from .surgery import attn_config

        net_config["attn"] = attn_config(args.env, args.attn_dim, args.attn_heads, args.attn_layers, args.attn_expand, view=view)
    if ck:
        check_compat(ck["net_config"], net_config)
        # 型はチェックポイントのものを使う。引数（とチェックポイントの args）から作った型と違えば止める
        # （例: 普通のチェックポイントに --res-blocks を付けて再開しても型は変わらない。作り替えは train/surgery.py）
        a_sig, c_sig = arch_signature(net_config), arch_signature(ck["net_config"])
        if given:  # 明示した型の引数は、チェックポイントの args より優先して比べる（args は再開で上書きされるため）
            cfg = dict(ck["net_config"])
            at = dict(cfg.get("attn") or {})
            for k, v in given.items():
                if k == "attn_dim":
                    at["d"] = int(v)
                elif k in ("attn_heads", "attn_layers", "attn_expand"):
                    at[k[len("attn_"):]] = int(v)
                else:
                    cfg[k] = v
            cfg["attn"] = at if at.get("d") else None
            a_sig = arch_signature(cfg)
        if a_sig != c_sig:
            diff = {k: (a_sig[k], c_sig[k]) for k in a_sig if a_sig[k] != c_sig[k]}
            raise ValueError(f"再開の引数の型がチェックポイントの型と違う（引数, チェックポイント）: {diff}。"
                             "型を変えるなら train/surgery.py で作り替えてから再開する")
        net_config = ck["net_config"]
    net = net_from_config(net_config)
    agent = Agent(net, dev, amp=args.amp, compile=args.compile)
    cfg = ppo_config(args)
    opt = make_optimizer(agent, cfg)
    # --fresh-env で全局を最初から始めるときは、局の種に開始の反復を混ぜる（反復 1 と同じ配牌の列を繰り返さない）
    env_seed = args.seed + (int(ck.get("iter", 0)) if (ck and args.fresh_env) else 0)
    env = make_env(args.env, args.envs, args.threads, env_seed, args.decks, **cap_kwargs(args), view=view)
    league = League(args.envs, args.league_frac, net_config, dev, args.league_size, args.snapshot_every, args.seed, args.amp)
    start = 1
    if ck:
        agent.net.load_state_dict(ck["model"])
        if ck.get("opt") is not None:  # 無ければ最適化の状態は空から（train/surgery.py は元のパラメーターの分を引き継いで入れる）
            opt.load_state_dict(ck["opt"])
        if not args.fresh_env:
            if ck.get("env_state") is None:  # train/remap.py で写したもの（対局の途中の状態は古い版の形で読めない）
                raise ValueError("このチェックポイントには対局の途中の状態が無い（train/remap.py で観測の版を写したもの）。--fresh-env を付けて再開する")
            env.set_state(ck["env_state"])
        if ck.get("league") is not None:  # --ckpt-no-league で保存したものは空から溜め直す
            league.load_state_dict(ck["league"])
        torch.set_rng_state(ck["rng_torch"])
        if ck["rng_cuda"] is not None and torch.cuda.is_available():
            torch.cuda.set_rng_state_all(ck["rng_cuda"])
        np.random.set_state(ck["rng_np"])
        random.setstate(ck["rng_py"])
        start = ck["iter"] + 1
    if dist is not None:
        every = max(args.deck_every, 1)
        n_pool = dist.apply(env, start - ((start - 1) % every))
        if not ck or args.fresh_env:
            env.reset()  # 最初の局から分布のデッキで
        if not args.quiet:
            print(f"学習用デッキの分布（席 {dist.seats}）: 基本 {len(dist.bases)}・相手 {len(dist.opps)}（mixed の重み {dist.opp_frac}）・"
                  f"変種 {dist.n_variants}（入れ替え 0..{dist.swap_max}、装備 {dist.gear_swap}）→ 集合 {n_pool} 個", file=sys.stderr)
    buf = RolloutBuffer(cfg.n_steps, args.envs, obs_dim, cobs_dim, n_actions, dev)
    col = Collector(env, agent, buf, league)
    eval_env = (make_env(args.env, args.eval_envs, args.threads, args.seed + 999_983, args.decks, **cap_kwargs(args), view=view)
                if args.eval_every > 0 else None)
    log_path = os.path.join(args.out, "log.jsonl")
    if not ck and os.path.exists(log_path):
        os.remove(log_path)
    if ck and os.path.exists(log_path):
        # 古いチェックポイントから再開したときは、その後の反復のログを捨てる（同じ反復が 2 行にならないように）
        with open(log_path) as f:
            lines = [x for x in f if x.strip() and json.loads(x)["iter"] <= ck["iter"]]
        with open(log_path, "w") as f:
            f.writelines(lines)
    logf = open(log_path, "a")
    if not args.quiet:
        n_par = sum(p.numel() for p in agent.net.parameters())
        print(f"device={dev} env={args.env} N={args.envs} T={cfg.n_steps} params={n_par:,} start={start}", file=sys.stderr)

    rec = {}
    run_t0 = time.perf_counter()
    sum_walls = 0.0
    total_steps = 0
    for it in range(start, args.iters + 1):
        tm = Timer(dev)
        w0 = time.perf_counter()
        with tm("league"):
            opp = league.pick_opponent()
        if dist is not None and it > start and (it - 1) % max(args.deck_every, 1) == 0:
            with tm("decks"):
                dist.apply(env, it)
        agent.net.eval()
        with tm("rollout"):
            cst = col.collect()
        with tm("value"):
            col.compute_values()
        with tm("gae"):
            adv, ret = compute_advantages(buf, cfg)
        with tm("vdiag"):
            vdiag = value_diagnostics(buf, ret, cfg)  # 更新の前の V で測る（ログだけ。損失・行動は変えない）
        agent.net.train()
        lr_now = lr_at(args, it)
        for g in opt.param_groups:  # チェックポイントから読んだ最適化の状態の値より、引数（とその下げ方）を優先する
            g["lr"] = lr_now
        with tm("update"):
            ust = ppo_update(agent, opt, buf, adv, ret, cfg)
        with tm("league"):
            league.maybe_snapshot(it, agent.net)
        ev = None
        if eval_env is not None and it % args.eval_every == 0:
            agent.net.eval()
            with tm("eval"):
                ev = play_match(eval_env, agent, RANDOM, games_per_env=1, seed=it)
        wall = time.perf_counter() - w0
        parts = dict(tm.t)
        parts["env"] = cst["t_env"]
        parts["infer"] = cst["t_inf"]
        parts["rollout_other"] = parts.pop("rollout") - cst["t_env"] - cst["t_inf"]
        total_steps += cst["steps"]
        rec = {
            "iter": it,
            "time": round(time.time(), 3),
            "wall": wall,
            "t_env": parts["env"],
            "t_infer": parts["infer"],
            "t_rollout_other": parts["rollout_other"],
            "t_value": parts.get("value", 0.0),
            "t_gae": parts.get("gae", 0.0),
            "t_vdiag": parts.get("vdiag", 0.0),
            "t_update": parts.get("update", 0.0),
            "t_eval": parts.get("eval", 0.0),
            "t_league": parts.get("league", 0.0),
            "t_decks": parts.get("decks", 0.0),
            "steps": cst["steps"],
            "steps_per_s": cst["steps"] / wall,
            "rollout_steps_per_s": cst["steps"] / max(cst["t_env"] + cst["t_inf"], 1e-9),
            "update_samples_per_s": ust["samples"] * cfg.epochs / max(parts.get("update", 0.0), 1e-9),
            "games": cst["games"],
            "seat0_score": cst["seat0_score"],
            "avg_ep_len": cst["avg_ep_len"],
            "avg_turns": cst["avg_turns"],
            "draws": cst["draws"],
            "truncated": cst["truncated"],
            "opponent_iter": opp,
            "league_games": cst["league_games"],
            "league_score": (cst["league_score"] / cst["league_games"]) if cst["league_games"] else None,
            "lr": lr_now,
            **ust,
            **vdiag,
        }
        if dist is not None:
            rec.update(dist.stats(cst["deck_id"], cst["deck_res"]))
        if ev is not None:
            rec.update(eval_random_score=ev["score"], eval_random_ci95=list(ev["ci95"]), eval_games=ev["games"],
                       eval_avg_len=ev["avg_len"], eval_draws=ev["draws"])
        # 保存（計る）
        t_ck = 0.0
        stop_now = args.max_hours > 0 and (time.perf_counter() - run_t0) >= args.max_hours * 3600
        if args.ckpt_every > 0 and (it % args.ckpt_every == 0 or it == args.iters or stop_now):
            c0 = time.perf_counter()
            save_ckpt(os.path.join(args.out, f"ckpt_{it:06d}.pt"), it, agent, opt, env, league, args, net_config,
                      dist.config() if dist is not None else None, ck.get("surgery") if ck else None,
                      ck.get("remap") if ck else None)
            prune(args.out, args.keep, args.keep_age)
            t_ck = time.perf_counter() - c0
        rec["t_ckpt"] = t_ck
        wall_all = time.perf_counter() - w0
        rec["wall"] = wall_all
        measured = sum(rec[k] for k in ("t_env", "t_infer", "t_rollout_other", "t_value", "t_gae", "t_vdiag", "t_update",
                                          "t_eval",
                                          "t_league", "t_decks", "t_ckpt"))
        rec["t_unaccounted"] = wall_all - measured
        if rec["t_unaccounted"] > max(args.warn_gap * wall_all, 0.05):
            warnings.warn(f"反復 {it}: 内訳の合計 {measured:.3f}s と実時間 {wall_all:.3f}s がずれている")
        sum_walls += wall_all
        logf.write(json.dumps(rec) + "\n")
        logf.flush()
        if not args.quiet:
            evs = f" vsRandom={ev['score']:.3f}" if ev else ""
            ls = f" league={rec['league_score']:.3f}" if rec["league_score"] is not None else ""
            el = f" len={cst['avg_ep_len']:.0f} turns={cst['avg_turns']:.1f} trunc={cst['truncated']}" if cst["avg_ep_len"] else ""
            lrs = f" lr={lr_now:.2e}" if args.lr_end is not None else ""  # 下げている間だけ出す
            evv = "".join(f" {k}={vdiag[k]:.3f}" for k in ("ev_ret", "ev_outcome") if vdiag[k] is not None)
            print(f"it {it} {rec['steps_per_s']:,.0f} 手/s (env {rec['t_env']:.2f}s 推論 {rec['t_infer']:.2f}s "
                  f"更新 {rec['t_update']:.2f}s) ent={ust['entropy']:.3f} kl={ust['kl']:.4f}{evv}{lrs} games={cst['games']}{el}{ls}{evs}",
                  file=sys.stderr)
        if stop_now:
            if not args.quiet:
                print(f"--max-hours {args.max_hours} に達したので反復 {it} で終わる", file=sys.stderr)
            break
    # 反復ごとの実時間の合計と、全体の実時間の突き合わせ
    elapsed = time.perf_counter() - run_t0
    if sum_walls > 0 and abs(elapsed - sum_walls) > max(args.warn_gap * elapsed, 0.5):
        warnings.warn(f"反復ごとの実時間の合計 {sum_walls:.2f}s と全体の実時間 {elapsed:.2f}s がずれている")
    logf.close()
    rec["elapsed"] = elapsed
    rec["total_steps"] = total_steps
    return rec


def main(argv=None):
    argv = sys.argv[1:] if argv is None else list(argv)
    args = build_parser().parse_args(argv)
    return train(args, explicit_arch(argv))


if __name__ == "__main__":
    main()
