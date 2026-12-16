"""エンジン（gravy_py）の観測の並び・カード表・行動の表を取り出す道具と、同じ手順で局面を進めて観測を記録する道具。

train/remap.py（古い観測の版のチェックポイントを今のエンジンへ名前で写す）が使う。別の版のエンジン（例: main の worktree で
ビルドした pyenv）をサブプロセスで動かせるように、このファイルは train の他のモジュールを import しない（numpy と gravy_py だけ。
--policy のときだけ torch と train.model）。

    # 観測の並びなどを JSON に書き出す（--pyenv の gravy_py.so、--engine の cards_gen.rs を読む）
    python3 -I train/engine_probe.py layout --pyenv /tmp/remap/main/pyenv --engine /tmp/remap/main/engine --out data/obs_layouts/v3.json
    # 同じ seed・同じデッキで局面を進めて観測・マスクを記録する（--actions を渡すとその手を順に打つ。無ければ選んで記録する）
    python3 -I train/engine_probe.py rollout --pyenv DIR --deck data/decks/gravy_best_1207.json --out a.npz
"""
from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys

import numpy as np


def _import(pyenv: str | None):
    if pyenv is not None:
        sys.path.insert(0, os.path.abspath(pyenv))
    import gravy_py

    if pyenv is not None and os.path.dirname(os.path.abspath(gravy_py.__file__)) != os.path.abspath(pyenv):
        raise RuntimeError(f"別の gravy_py を読んだ: {gravy_py.__file__}（期待 {pyenv}）")
    return gravy_py


def _card_lists(engine_dir: str) -> dict:
    """cards_gen.rs の ALLY_CARDS・EQUIP_CARDS（観測の Ally・装備のスロットの one-hot の並び）を ID の列で返す。"""
    src = open(os.path.join(engine_dir, "src", "cards_gen.rs"), encoding="utf-8").read()
    # カード ID は CardId（u16。以前の版は u8）
    consts = {m.group(1): int(m.group(2)) for m in re.finditer(r"^pub const ([A-Z0-9_]+): (?:CardId|u8) = (\d+);", src, re.M)}
    out = {}
    for name in ("ALLY_CARDS", "EQUIP_CARDS"):
        m = re.search(rf"^pub const {name}: \[(?:CardId|u8); (\d+)\] = \[([^\]]*)\];", src, re.M)
        if m is None:
            raise ValueError(f"{name} が cards_gen.rs に無い")
        ids = [consts[x.strip()] for x in m.group(2).split(",") if x.strip()]
        if len(ids) != int(m.group(1)):
            raise ValueError(f"{name} の長さが合わない")
        out[name.lower()] = ids
    return out


def layout_info(g, engine_dir: str, view=None) -> dict:
    """観測の並び（区間の名前・長さ・最大値）、critic の追加の並び、カード表（ID 順の Talishar のカード ID）、
    Ally・装備の one-hot の並び（カード ID）、行動の表。
    カードのビュー（案 2）を持つエンジン（gravy_view_info がある版）では view（名前の列。None で全カード）の並びで、
    cards はローカル番号の順の名前（0 = ""、「その他」があれば末尾に "<other>"）、ally_cards・equip_cards はローカル番号、
    行動の表のカードの列はローカル番号。区間の種類（seg_kinds）とビューの名前の列（card_view）も入れる。"""
    if hasattr(g, "gravy_view_info"):
        v = None if view is None else list(view)
        vi = g.gravy_view_info(v)
        return dict(
            obs_version=int(g.GRAVY_OBS_VERSION),
            obs_dim=int(vi["obs_dim"]),
            cobs_dim=int(vi["cobs_dim"]),
            n_actions=int(vi["n_actions"]),
            cards=[str(c) for c in vi["cards"]],
            ally_cards=[int(c) for c in vi["ally_cards"]],
            equip_cards=[int(c) for c in vi["equip_cards"]],
            obs_layout=[[str(n), int(k), int(m)] for n, k, m in g.gravy_obs_layout(v)],
            critic_layout=[[str(n), int(k), int(m)] for n, k, m in g.gravy_critic_layout(v)],
            seg_kinds=[str(k) for k in g.gravy_obs_seg_kinds(v)],
            card_view=[str(c) for c in vi["names"]],
            action_table=np.asarray(g.action_table(v)).astype(int).tolist(),
        )
    if view is not None:
        raise RuntimeError("このエンジンはカードのビューを持たない（案 2 の前の版）")
    cl = _card_lists(engine_dir)
    return dict(
        obs_version=int(g.GRAVY_OBS_VERSION),
        obs_dim=int(g.GravyVecEnv.OBS_DIM),
        cobs_dim=int(g.GravyVecEnv.COBS_DIM),
        n_actions=int(g.GravyVecEnv.N_ACTIONS),
        cards=[c["id"] for c in g.gravy_card_table()],
        ally_cards=cl["ally_cards"],
        equip_cards=cl["equip_cards"],
        obs_layout=[[str(n), int(k), int(m)] for n, k, m in g.gravy_obs_layout()],
        critic_layout=[[str(n), int(k), int(m)] for n, k, m in g.gravy_critic_layout()],
        action_table=np.asarray(g.action_table()).astype(int).tolist(),
    )


def rollout(g, deck: str, envs: int, steps: int, seed: int, actions=None, policy: str | None = None, threads: int = 1,
            view=None) -> dict:
    """GravyVecEnv（envs 局、seed）を steps 手進め、各手の前の obs・cobs・mask と打った手を返す。
    actions（(steps, envs)）があればその手を打つ。無ければ policy（チェックポイント）の確率どおりか、合法手から一様に選ぶ。
    view はカードのビュー（名前の列。None で全カード。ビューを持つエンジンだけ）。"""
    env = g.GravyVecEnv(envs, threads, seed, decks=deck, **({} if view is None else {"view": list(view)}))
    env.reset()
    rng = np.random.default_rng(seed)
    net = None
    if policy is not None and actions is None:
        import torch

        sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
        from train.model import net_from_config, sample_masked

        torch.manual_seed(seed)
        ck = torch.load(policy, map_location="cpu", weights_only=False)
        net = net_from_config(ck["net_config"])
        net.load_state_dict(ck["model"])
        net.eval()
    O, C, M, A = [], [], [], []
    for t in range(steps):
        O.append(env.obs.copy())
        C.append(env.cobs.copy())
        M.append(env.mask.copy())
        if actions is not None:
            a = np.asarray(actions[t], dtype=np.int64)
        elif net is not None:
            import torch

            with torch.inference_mode():
                a = sample_masked(net.logits(torch.from_numpy(env.obs), torch.from_numpy(env.mask)))[0].numpy().astype(np.int64)
        else:
            m = env.mask
            a = np.array([rng.choice(np.flatnonzero(m[i])) for i in range(envs)], dtype=np.int64)
        A.append(a)
        env.step(a)
    return dict(obs=np.stack(O), cobs=np.stack(C), mask=np.packbits(np.stack(M), axis=-1), n_actions=np.int64(M[0].shape[1]),
                actions=np.stack(A))


def run_probe(python_args: list[str], timeout: float = 1800) -> None:
    """このファイルを別のプロセス（-I: カレントディレクトリや PYTHONPATH の gravy_py を拾わない）で動かす。"""
    subprocess.run([sys.executable, "-I", os.path.abspath(__file__), *python_args], check=True, timeout=timeout)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    a1 = sub.add_parser("layout")
    a1.add_argument("--pyenv", required=True)
    a1.add_argument("--engine", required=True)
    a1.add_argument("--commit", default=None, help="記録に残すエンジンの版（git のコミット）")
    a1.add_argument("--view", default=None, help="カードのビュー（名前の JSON の列のファイル。無ければ全カード）")
    a1.add_argument("--out", required=True)
    a2 = sub.add_parser("rollout")
    a2.add_argument("--pyenv", required=True)
    a2.add_argument("--deck", required=True)
    a2.add_argument("--envs", type=int, default=32)
    a2.add_argument("--steps", type=int, default=64)
    a2.add_argument("--seed", type=int, default=0)
    a2.add_argument("--actions", default=None, help="この npz の actions を打つ（別のエンジンで記録したもの）")
    a2.add_argument("--policy", default=None, help="手をこのチェックポイントの方策で選ぶ（無ければ合法手から一様）")
    a2.add_argument("--view", default=None, help="カードのビュー（名前の JSON の列のファイル。無ければ全カード）")
    a2.add_argument("--out", required=True)
    a = ap.parse_args(argv)
    g = _import(a.pyenv)
    view = None
    if a.view:
        with open(a.view, encoding="utf-8") as f:
            view = json.load(f)
    if a.cmd == "layout":
        info = layout_info(g, a.engine, view)
        if a.commit:
            info = {"commit": a.commit, **info}
        os.makedirs(os.path.dirname(os.path.abspath(a.out)), exist_ok=True)
        with open(a.out, "w", encoding="utf-8") as f:
            # 行動の表は 1 行 1 要素に詰める（差分を読みやすく）
            body = json.dumps({k: v for k, v in info.items() if k != "action_table"}, ensure_ascii=False, indent=1)
            rows = ",\n  ".join(json.dumps(r) for r in info["action_table"])
            f.write(body[:-2] + ',\n "action_table": [\n  ' + rows + "\n ]\n}\n")
    else:
        acts = np.load(a.actions)["actions"] if a.actions else None
        steps = acts.shape[0] if acts is not None else a.steps
        r = rollout(g, a.deck, a.envs, steps, a.seed, acts, a.policy, view=view)
        np.savez_compressed(a.out, **r)


if __name__ == "__main__":
    main()
