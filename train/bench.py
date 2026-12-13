"""速さの計測（CPU）。数値は他の負荷でぶれるので参考値。条件（スレッド数）と一緒に読む。

    python3 -m train.bench env                     # 配管: n × スレッド数 の 手/秒
    python3 -m train.bench mlp --widths 256 512    # MLP の大きさごとの 推論・更新の サンプル/秒（観測 600・行動 400 を想定）
    python3 -m train.bench train --iters 6         # 学習全体（おもちゃ）の 手/秒 と内訳
    python3 -m train.bench mlp --heads linear shared --table gravy            # 方策の頭（今の gravy の行動表）
    python3 -m train.bench mlp --heads linear shared --table synth --cards 128 # カード ID 上限 128 の仮の行動表（数千の行動）

    python3 -m train.bench mlp --device cuda --table gravy --heads linear shared --amp-both --json gpu.json  # GPU で測る（Vast の予行）

mlp の GPU の見込み（gpu_*_est）は FLOPs からの概算（推測）。--device cuda なら実測（infer_per_s など）も GPU の値。
"""
from __future__ import annotations

import argparse
import json
import time

import numpy as np
import torch

from .envs import env_class
from .model import Agent, PolicyValue, masked_entropy

# GPU の見込みに使う仮定（推測）: RTX 4090 の bf16 テンソルコアの密な演算の公称 約 165 TFLOP/s、MLP の実効はその 30%。
GPU_PEAK_FLOPS = 165e12
GPU_EFF = 0.30


def bench_env(kinds, ns, threads, steps):
    rows = []
    for kind in kinds:
        cls = env_class(kind)
        for n in ns:
            for t in threads:
                e = cls(n, t, 1)
                a = np.zeros(n, np.int64)
                e.random_actions(a, 0)
                e.step(a)
                # (1) Python から step（行動は先に作る。step＋観測・マスクの書き込みだけを計る）
                tot = 0.0
                for i in range(steps):
                    e.random_actions(a, i + 1)
                    s = time.perf_counter()
                    e.step(a)
                    tot += time.perf_counter() - s
                py_rate = n * steps / tot
                # (2) Rust の中だけで回す（行動の選択も Rust。Python の呼び出しなし）
                s = time.perf_counter()
                e.run_random(steps, 7)
                rs_rate = n * steps / (time.perf_counter() - s)
                r = dict(kind=kind, n=n, threads=t, py_step_per_s=py_rate, rust_loop_per_s=rs_rate,
                         obs_dim=cls.OBS_DIM, n_actions=cls.N_ACTIONS)
                rows.append(r)
                print(f"{kind:8s} n={n:6d} threads={t}  step(Python から) {py_rate / 1e6:6.2f} M手/s   "
                      f"Rust 内ループ {rs_rate / 1e6:6.2f} M手/s", flush=True)
    return rows


def synth_table(n_cards: int):
    """カード ID の上限 n_cards の仮の行動表（gravy の種類の並び: パス、手札、装備 8、アイテム、Ally 16、墓地、アーセナル、
    アーセナルへ、デッキの下へ、はい、いいえ、選択（8 ゾーン）、攻撃対象 16、ボタン 4、並び 32、効果 32）。"""
    rows = [(0, -1, -1)]
    rows += [(1, -1, c) for c in range(n_cards)]
    rows += [(2, -1, -1)] * 8
    rows += [(3, -1, c) for c in range(n_cards)]
    rows += [(4, -1, -1)] * 16
    rows += [(5, -1, c) for c in range(n_cards)]
    rows += [(6, -1, -1)]
    rows += [(7, -1, c) for c in range(n_cards)]
    rows += [(8, -1, c) for c in range(n_cards)]
    rows += [(9, -1, -1), (10, -1, -1)]
    rows += [(11, z, c) for z in range(8) for c in range(n_cards)]
    rows += [(12, -1, -1)] * 16 + [(13, -1, -1)] * 4 + [(14, -1, -1)] * 32 + [(15, -1, -1)] * 32
    return np.array(rows, np.int32)


def mlp_flops(net: PolicyValue):
    """1 サンプルの前向きの FLOPs（行列積だけ。2×重みの数）。方策と価値の別。共有の頭は q・その他・q·e の積を足す。"""
    pi = 0
    for m in net.pi.modules():
        if isinstance(m, torch.nn.Linear):
            pi += 2 * m.in_features * m.out_features
        elif m.__class__.__name__ == "SharedCardHead":
            pi += 2 * m.n_types * m.n_cards * m.card_dim
    v = sum(2 * m.in_features * m.out_features for m in net.v if isinstance(m, torch.nn.Linear))
    return pi, v


def _sync(dev):
    if torch.device(dev).type == "cuda":
        torch.cuda.synchronize()


def bench_mlp(widths, depths, obs_dim, cobs_dim, n_actions, batch, upd_samples, minibatch, amp, reps, heads=("linear",),
              table=None, card_dim=32, device="cpu", amps=None):
    """amps を渡すと AMP なし・ありの両方など、その列ごとに測る（既定は [amp]）。device は cpu か cuda。"""
    rows = []
    dev = torch.device(device)
    for w, d, head, amp in [(w, d, h, m) for w in widths for d in depths for h in heads for m in (amps or [amp])]:
        if True:
            torch.manual_seed(0)
            net = PolicyValue(obs_dim, cobs_dim, n_actions, width=w, depth=d, head=head,
                              action_table=table.tolist() if table is not None else None, card_dim=card_dim)
            ag = Agent(net, dev, amp=amp)
            n_par = sum(p.numel() for p in net.parameters())
            obs = torch.randint(0, 5, (batch, obs_dim), dtype=torch.uint8, device=dev)
            cobs = torch.randint(0, 5, (batch, cobs_dim), dtype=torch.uint8, device=dev)
            mask = (torch.rand(batch, n_actions, device=dev) < 0.05).to(torch.uint8)
            mask[:, -1] = 1
            ag.act(obs, mask)
            _sync(dev)
            s = time.perf_counter()
            for _ in range(reps):
                ag.act(obs, mask)
            _sync(dev)
            inf_rate = batch * reps / (time.perf_counter() - s)
            with torch.inference_mode():
                ag.value(obs, cobs)
                _sync(dev)
                s = time.perf_counter()
                for _ in range(reps):
                    ag.value(obs, cobs)
                _sync(dev)
                val_rate = batch * reps / (time.perf_counter() - s)
            # 更新: upd_samples を minibatch ずつ 1 エポック（方策＋価値の前向き・後ろ向き・Adam）
            M = upd_samples
            o = torch.randint(0, 5, (M, obs_dim), dtype=torch.uint8, device=dev)
            c = torch.randint(0, 5, (M, cobs_dim), dtype=torch.uint8, device=dev)
            mk = (torch.rand(M, n_actions, device=dev) < 0.05).to(torch.uint8)
            mk[:, -1] = 1
            act = torch.full((M,), n_actions - 1, dtype=torch.int64, device=dev)
            oldlp = torch.full((M,), -1.0, device=dev)
            adv = torch.randn(M, device=dev)
            ret = torch.rand(M, device=dev) * 2 - 1
            opt = torch.optim.Adam(net.parameters(), lr=1e-4)

            def epoch():
                perm = torch.randperm(M, device=dev)
                for i in range(0, M, minibatch):
                    mb = perm[i : i + minibatch]
                    lg = ag.logits(o[mb], mk[mb])
                    v = ag.value(o[mb], c[mb]).float()
                    lp = torch.log_softmax(lg.float(), -1).gather(-1, act[mb][:, None]).squeeze(-1)
                    r = (lp - oldlp[mb]).exp()
                    pg = -torch.min(r * adv[mb], r.clamp(0.8, 1.2) * adv[mb]).mean()
                    loss = pg + 0.5 * (v - ret[mb]).pow(2).mean() - 0.01 * masked_entropy(lg).mean()
                    opt.zero_grad(set_to_none=True)
                    loss.backward()
                    torch.nn.utils.clip_grad_norm_(net.parameters(), 1.0)
                    opt.step()

            epoch()
            _sync(dev)
            s = time.perf_counter()
            epoch()
            _sync(dev)
            upd_rate = M / (time.perf_counter() - s)
            fpi, fv = mlp_flops(net)
            # 推論 = 方策の前向き、更新 = (方策＋価値) × 3（前向き＋後ろ向き 2 倍）
            gpu_inf = GPU_PEAK_FLOPS * GPU_EFF / fpi
            gpu_upd = GPU_PEAK_FLOPS * GPU_EFF / (3 * (fpi + fv))
            r = dict(width=w, depth=d, head=head, n_actions=n_actions, params=n_par, infer_per_s=inf_rate, value_per_s=val_rate, update_per_s=upd_rate,
                     flops_pi=fpi, flops_v=fv, gpu_infer_est=gpu_inf, gpu_update_est=gpu_upd,
                     cpu_threads=torch.get_num_threads(), amp=amp, device=str(dev), batch=batch,
                     gpu_name=torch.cuda.get_device_name(dev) if dev.type == "cuda" else None)
            rows.append(r)
            print(f"[{dev.type}{' amp' if amp else ''}] {head:6s} 行動 {n_actions} 幅 {w:5d} 深さ {d}  params {n_par / 1e6:5.2f}M  推論 {inf_rate / 1e3:8.1f}k/s  価値 {val_rate / 1e3:8.1f}k/s  "
                  f"更新(1エポック) {upd_rate / 1e3:7.1f}k/s   | GPU 見込み(推測) 推論 {gpu_inf / 1e6:6.1f}M/s 更新 {gpu_upd / 1e6:6.2f}M/s",
                  flush=True)
    return rows


def bench_train(env, envs, threads, steps, iters, width, depth, minibatch, epochs, amp=False, head="linear"):
    import tempfile

    from . import run

    with tempfile.TemporaryDirectory() as d:
        argv = ["--env", env, "--envs", str(envs), "--threads", str(threads), "--steps", str(steps), "--iters", str(iters),
                "--width", str(width), "--depth", str(depth), "--minibatch", str(minibatch), "--epochs", str(epochs),
                "--eval-every", "0", "--ckpt-every", "0", "--out", d, "--quiet", "--head", head] + (["--amp"] if amp else [])
        run.main(argv)
        recs = [json.loads(x) for x in open(f"{d}/log.jsonl")]
    recs = recs[1:] if len(recs) > 1 else recs  # 1 反復目（暖機）は除く
    keys = ["t_env", "t_infer", "t_rollout_other", "t_value", "t_gae", "t_update", "t_league", "t_ckpt", "t_unaccounted"]
    wall = sum(r["wall"] for r in recs)
    stp = sum(r["steps"] for r in recs)
    parts = {k: sum(r[k] for r in recs) for k in keys}
    print(f"学習全体 env={env} head={head} N={envs} T={steps} 幅{width}×{depth} amp={amp} 環境スレッド {threads} torch スレッド {torch.get_num_threads()}: "
          f"{stp / wall:,.0f} 手/秒（{len(recs)} 反復の平均）")
    print("  内訳: " + "  ".join(f"{k[2:]} {100 * v / wall:4.1f}%" for k, v in parts.items()))
    return dict(env=env, head=head, envs=envs, width=width, depth=depth, amp=amp, steps_per_s=stp / wall, parts={k: v / wall for k, v in parts.items()})


def main(argv=None):
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    e = sub.add_parser("env")
    e.add_argument("--kinds", "--env", nargs="+", default=["toy", "toy_big"])
    e.add_argument("--ns", nargs="+", type=int, default=[4096, 16384, 65536])
    e.add_argument("--threads", nargs="+", type=int, default=[1, 2, 3, 4])
    e.add_argument("--steps", type=int, default=30)
    m = sub.add_parser("mlp")
    m.add_argument("--widths", nargs="+", type=int, default=[256, 512, 1024])
    m.add_argument("--depths", nargs="+", type=int, default=[2, 3, 4])
    m.add_argument("--obs", type=int, default=600)
    m.add_argument("--cobs", type=int, default=100)
    m.add_argument("--actions", type=int, default=400)
    m.add_argument("--batch", type=int, default=8192)
    m.add_argument("--update-samples", type=int, default=32768)
    m.add_argument("--minibatch", type=int, default=8192)
    m.add_argument("--reps", type=int, default=3)
    m.add_argument("--amp", action="store_true")
    m.add_argument("--amp-both", action="store_true", help="AMP なし・ありの両方を測る")
    m.add_argument("--device", default="cpu", help="cpu か cuda（cuda:0 など）")
    m.add_argument("--heads", nargs="+", default=["linear"], choices=["linear", "shared"])
    m.add_argument("--table", default=None, choices=[None, "gravy", "synth"],
                   help="行動表（shared に要る）: gravy = 今のエンジン（観測・行動の次元も gravy にする）、synth = --cards の仮の表")
    m.add_argument("--cards", type=int, default=128)
    m.add_argument("--card-dim", type=int, default=32)
    t = sub.add_parser("train")
    t.add_argument("--env", default="toy")
    t.add_argument("--envs", type=int, default=4096)
    t.add_argument("--threads", type=int, default=2)
    t.add_argument("--steps", type=int, default=32)
    t.add_argument("--iters", type=int, default=6)
    t.add_argument("--width", type=int, default=128)
    t.add_argument("--depth", type=int, default=2)
    t.add_argument("--minibatch", type=int, default=32768)
    t.add_argument("--epochs", type=int, default=2)
    t.add_argument("--amp", action="store_true")
    t.add_argument("--head", choices=["linear", "shared"], default="linear")
    for p in (e, m, t):
        p.add_argument("--torch-threads", type=int, default=2)
        p.add_argument("--json", default=None, help="結果を JSON で書く")
    a = ap.parse_args(argv)
    torch.set_num_threads(a.torch_threads)
    if a.cmd == "env":
        rows = bench_env(a.kinds, a.ns, a.threads, a.steps)
    elif a.cmd == "mlp":
        table = None
        obs, cobs, acts = a.obs, a.cobs, a.actions
        if a.table == "gravy":
            from .envs import action_table, dims

            table = action_table("gravy")
            obs, cobs, acts = dims("gravy")
        elif a.table == "synth":
            table = synth_table(a.cards)
            acts = len(table)
        rows = bench_mlp(a.widths, a.depths, obs, cobs, acts, a.batch, a.update_samples, a.minibatch, a.amp, a.reps,
                         a.heads, table, a.card_dim, a.device, [False, True] if a.amp_both else None)
    else:
        rows = bench_train(a.env, a.envs, a.threads, a.steps, a.iters, a.width, a.depth, a.minibatch, a.epochs, a.amp, a.head)
    if a.json:
        with open(a.json, "w") as f:
            json.dump(rows, f, indent=1)


if __name__ == "__main__":
    main()
