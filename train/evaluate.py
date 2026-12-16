"""2 つの方策の対戦（席を入れ替えて同数）と、無作為の方策との対戦。

    python3 -m train.evaluate runs/x/ckpt_000100.pt random --games 4096
    python3 -m train.evaluate runs/x/ckpt_000100.pt runs/x/ckpt_000050.pt

局 i では方策 A が席 i%2、方策 B が反対の席を持つ。各局で最初の g 局だけ数える（短い局に偏らない。席の数も同じ）。
勝ち=1、引き分け=0.5 で A の得点率と 95% 区間（Wilson）を出す。
"""
from __future__ import annotations

import argparse
import math

import numpy as np
import torch

from .envs import add_cap_args, cap_env_kwargs, cap_spec, make_env
from .model import Agent
from .ppo import EnvViews

RANDOM = "random"


def wilson(score: float, n: int, z: float = 1.96):
    if n == 0:
        return float("nan"), float("nan")
    p = score / n
    den = 1 + z * z / n
    c = (p + z * z / (2 * n)) / den
    h = z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n)) / den
    return c - h, c + h


@torch.inference_mode()
def play_match(env, pol_a, pol_b, games_per_env: int = 1, greedy: bool = False, seed: int = 0, max_steps: int = 100000) -> dict:
    """pol_a / pol_b は Agent か "random"。env は作りたての VecEnv（reset して使う）。"""
    env.reset()
    v = EnvViews(env)
    n = env.n_envs
    a_seat = (torch.arange(n) % 2).to(torch.uint8)
    counted = torch.zeros(n, dtype=torch.int64)
    score = torch.zeros(n, dtype=torch.float64)
    wins = torch.zeros(n, dtype=torch.int64)
    draws = torch.zeros(n, dtype=torch.int64)
    lens = []
    turns = []
    has_turns = hasattr(env, "last_turns")
    acts = np.zeros(n, dtype=np.int64)
    rnd = np.zeros(n, dtype=np.int64)
    step = 0

    def choose(pol, dev_obs, dev_mask):
        if pol == RANDOM:
            return None
        o = dev_obs.to(pol.device)
        m = dev_mask.to(pol.device)
        a, _ = pol.act(o, m, greedy=greedy)
        return a.cpu()

    while int(counted.min()) < games_per_env and step < max_steps:
        need_rand = pol_a == RANDOM or pol_b == RANDOM
        if need_rand:
            env.random_actions(rnd, seed * 1_000_003 + step)
        aa = choose(pol_a, v.obs, v.mask)
        ab = choose(pol_b, v.obs, v.mask)
        ta = torch.from_numpy(rnd) if aa is None else aa
        tb = torch.from_numpy(rnd) if ab is None else ab
        a_turn = v.seat == a_seat
        acts[:] = torch.where(a_turn, ta, tb).numpy()
        env.step(acts)
        step += 1
        d = v.done.bool() & (counted < games_per_env)
        if bool(d.any()):
            r0 = v.result.to(torch.float64)
            ra = torch.where(a_seat == 0, r0, -r0)
            score += torch.where(d, (ra + 1) / 2, 0.0)
            wins += (d & (ra > 0)).long()
            draws += (d & (ra == 0)).long()
            counted += d.long()
            lens.append(v.ep_len[d].double())
            if has_turns:
                turns.append(torch.from_numpy(env.last_turns().astype(np.float64))[d])
    total = int(counted.sum())
    sc = float(score.sum())
    lo, hi = wilson(sc, total)
    lens_t = torch.cat(lens) if lens else torch.zeros(1)
    turns_t = torch.cat(turns) if turns else torch.zeros(1)
    return dict(games=total, score=sc / max(total, 1), ci95=(lo, hi), wins=int(wins.sum()), draws=int(draws.sum()),
                avg_len=float(lens_t.mean()), avg_turns=float(turns_t.mean()), med_len=float(lens_t.median()),
                med_turns=float(turns_t.median()), steps=step)


def pick_device(device: str = "cpu") -> str:
    """"auto" は GPU があれば cuda、無ければ cpu。"""
    if device == "auto":
        return "cuda" if torch.cuda.is_available() else "cpu"
    return device


def load_agent(path: str, device="cpu", view=None) -> Agent:
    """チェックポイントの方策を読む。device は "cpu"（既定）・"cuda"・"auto"。
    GPU では、学習が混合精度（チェックポイントの args の amp）だったときだけ同じ混合精度で推論する。
    CPU と GPU では方策のサンプリングの乱数の列が違うので、同じ seed でも device を変えると対局は変わる。
    観測の版・次元・行動数が今のエンジンと違う古いチェックポイントと、カードのビュー（案 2）が view（名前の列。None で全カード =
    評価・対局・先読みの VecEnv の既定）と違うチェックポイントは、ここで今のエンジンのそのビューの並びへ名前で写す
    （train/remap.py。ファイルは変えない。ビューに無いカードの重みは捨て、新しいカードは 0）。"""
    from .model import net_from_config
    from .remap import needs_remap, remap_net

    ck = torch.load(path, map_location="cpu", weights_only=False)
    cfg, state = ck["net_config"], ck["model"]
    if needs_remap(cfg, view):
        cfg, state, _ = remap_net(cfg, state, view=view)
    net = net_from_config(cfg)
    net.load_state_dict(state)
    net.eval()
    dev = pick_device(device)
    return Agent(net, dev, amp=str(dev).startswith("cuda") and bool((ck.get("args") or {}).get("amp")))


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("a")
    ap.add_argument("b", help='チェックポイントか "random"')
    ap.add_argument("--env", default=None, help="既定はチェックポイントの環境の種類")
    ap.add_argument("--envs", type=int, default=2048)
    ap.add_argument("--games-per-env", type=int, default=2)
    ap.add_argument("--threads", type=int, default=2)
    ap.add_argument("--torch-threads", type=int, default=2,
                    help="推論のスレッド数。env のスレッドと合わせてコア数を超えると極端に遅くなる（4 コアで 3+4 は 3 倍以上遅い）")
    ap.add_argument("--greedy", action="store_true")
    ap.add_argument("--seed", type=int, default=12345)
    ap.add_argument("--decks", nargs="+", default=None, help="gravy: 既定はチェックポイントの設定")
    ap.add_argument("--max-decisions", type=int, default=None)
    add_cap_args(ap)
    args = ap.parse_args(argv)
    torch.set_num_threads(args.torch_threads)
    kind = args.env
    decks, ck_first = args.decks, None
    pols = []
    for p in (args.a, args.b):
        if p == RANDOM:
            pols.append(RANDOM)
        else:
            pols.append(load_agent(p))
            ck_args = torch.load(p, map_location="cpu", weights_only=False)["args"]
            if kind is None:
                kind = ck_args["env"]
            decks = decks or ck_args.get("decks")
            ck_first = ck_first or ck_args
    # 打ち切りの取り決めは最初のチェックポイントの学習と同じ（引数で明示した分だけ変える）
    cap = cap_spec(ck_first, args.max_decisions, args.max_rounds, args.cap_win)
    env = make_env(kind or "toy", args.envs, args.threads, args.seed, decks, **cap_env_kwargs(cap))
    r = play_match(env, pols[0], pols[1], args.games_per_env, args.greedy, args.seed)
    print(f"A の得点率 {r['score']:.4f}  95%区間 [{r['ci95'][0]:.4f}, {r['ci95'][1]:.4f}]  "
          f"{r['games']} 局（勝 {r['wins']}、分 {r['draws']}）平均 {r['avg_len']:.1f} 判断・{r['avg_turns']:.1f} ラウンド（中央値 {r['med_len']:.0f} 判断・{r['med_turns']:.0f} ラウンド）")


if __name__ == "__main__":
    main()
