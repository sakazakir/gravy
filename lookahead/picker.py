"""対戦画面（play/）の AI 用: 1 局の VecEnv の今の局面で、今のターンの終わりまで先読みして手を選ぶ。

    pick = EnvPicker(agent, pool)      # agent = train.evaluate.load_agent(ckpt)
    a = pick(env)                      # env は 1 局の GravyVecEnv。AI（env.seat[0]）の番で呼ぶ。env は変えない

迷っていない局面（確率 p_min 以上の手が 1 つ）は最大確率の手。本当の隠れ札は読まない（turn.py）。
"""
from __future__ import annotations

import torch

from train.ladder import norm_cap

from .turn import SearchConfig, TurnSearcher, _layout_offset, split_records


class EnvPicker:
    def __init__(self, agent, pool: list[str], cfg: SearchConfig | None = None, cap: dict | None = None, threads: int = 1):
        self.agent = agent
        self.searcher = TurnSearcher(agent, cfg or SearchConfig(), norm_cap(cap), pool, threads)
        self.off_mt = _layout_offset("my_turn")

    @torch.inference_mode()
    def __call__(self, env, i: int = 0) -> int:
        base, recs = split_records(env.get_state())
        lg = self.agent.logits(torch.from_numpy(env.obs[i:i + 1]), torch.from_numpy(env.mask[i:i + 1])).float()[0]
        root = dict(rec=recs[i], base_seed=base, me=int(env.seat[i]), my_turn=int(env.obs[i, self.off_mt]), logits=lg)
        return int(self.searcher.choose([root])[0])
