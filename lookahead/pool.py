"""道の溜まり（RolloutPool）を使う先読み: PoolSearcher と、多数の本局を同時に進める対局ループ。

意味は lookahead/turn.py の TurnSearcher と同じ（候補 = 方策の上位 K 手、N 個の決定化した世界、今のターンの終わりまで両者の
方策で試し打ち、葉は価値ネット）。違いは
- 試し打ちの道を溜まり（pool）が持ち、終わった道の枠に次の道を詰める（根をまとめて待たない）。
- 試し打ちの中の抽選は Gumbel-max。雑音は道ごとの種（pool の pol_key）と行動の番号の整数ハッシュで決まり、バッチの並びに依らない。
  抽選は推論の後に torch でまとめて行い、デバイス（cpu / cuda）の上で済む。
- 対局ループ（play_pool）は先読みが要る局の根を submit して待ち、その間ほかの局を進める。本局の方策の行と試し打ちの方策の行は
  1 回の推論にまとめる（価値の行は別の 1 回）。

pool は gravy_py.RolloutPool（Rust）でも lookahead.pool_ref.PyRolloutPool（参照実装）でも差し替えられる（口は同じ）。

    python3 -m lookahead.pool CKPT --a search --b plain0 --pairs 8 --pool ref --out /tmp/pool_work/p.json
"""
from __future__ import annotations

import argparse
import json
import os
import time

import numpy as np
import torch

from train import decks as D
from train.envs import _import_gravy_py, cap_env_kwargs, make_env
from train.ladder import DEFAULT_CAP, norm_cap

from .turn import SearchConfig, SearchStats, _layout_offset, split_records

# ---- 抽選（Gumbel-max、雑音は (種, 行動) の整数ハッシュ） ----
_M32 = 0xFFFFFFFF


def _mul32(x: torch.Tensor, c: int) -> torch.Tensor:
    """(x * c) mod 2^32（x は 0..2^32 の int64）。int64 で桁あふれしないように c を 16 ビットずつに分ける。"""
    lo, hi = c & 0xFFFF, c >> 16
    return (x * lo + (((x * hi) & 0xFFFF) << 16)) & _M32


def _fmix32(h: torch.Tensor) -> torch.Tensor:
    """murmur3 の 32 ビットの仕上げ（値は 0..2^32 の int64 に入れて持つ）。"""
    h = h ^ (h >> 16)
    h = _mul32(h, 0x85EBCA6B)
    h = h ^ (h >> 13)
    h = _mul32(h, 0xC2B2AE35)
    return h ^ (h >> 16)


def _gumbel(keys: torch.Tensor, actions: torch.Tensor) -> torch.Tensor:
    """keys（int64、u64 を同じビットで持つ）と行動の番号（同じ形に広げられるもの）→ Gumbel の雑音（float32）。
    u = (24 ビットのハッシュ + 0.5) / 2^24 ∈ (0, 1)、g = −log(−log u)。CPU でも CUDA でも同じ値になる（整数演算だけで u を作る）。"""
    lo = keys & _M32
    hi = (keys >> 32) & _M32
    h = _fmix32(lo ^ 0x9E3779B9)
    h = _fmix32(h ^ hi)
    h = _fmix32(h ^ _mul32(actions.to(torch.int64) & _M32, 0x27D4EB2F))
    u = ((h >> 8).to(torch.float32) + 0.5) * (1.0 / (1 << 24))
    return -torch.log(-torch.log(u))


def gumbel_from_keys(keys: torch.Tensor, n_actions: int) -> torch.Tensor:
    """keys: LongTensor[P]（pol_key を int64 に読み替えたもの）→ Gumbel の雑音 Tensor[P, n_actions]（keys と同じデバイス）。"""
    a = torch.arange(n_actions, device=keys.device, dtype=torch.int64)
    return _gumbel(keys[:, None], a[None, :])


def keys_to_tensor(keys: np.ndarray, device) -> torch.Tensor:
    """u64 の numpy → 同じビットの int64 の Tensor。"""
    return torch.from_numpy(np.ascontiguousarray(keys, dtype=np.uint64).view(np.int64)).to(device)


def sample_gumbel(logits: torch.Tensor, keys: torch.Tensor, mask: torch.Tensor | None = None) -> torch.Tensor:
    """argmax(logits + g)（g = gumbel_from_keys）。mask（0 = 非合法）を渡すと合法手の所だけハッシュする（行動が多く合法手が少ないとき速い。
    結果は密な形と同じ: 非合法手は logits がマスク値なので選ばれない）。"""
    if logits.shape[0] == 0:
        return torch.zeros(0, dtype=torch.int64, device=logits.device)
    if mask is None:
        return (logits + gumbel_from_keys(keys, logits.shape[-1])).argmax(-1)
    ri, ai = torch.nonzero(mask, as_tuple=True)
    sc = torch.full_like(logits, float("-inf"))
    sc[ri, ai] = logits[ri, ai] + _gumbel(keys[ri], ai)
    return sc.argmax(-1)


# numpy の型 → (torch の型, numpy で見るときの型)。u16・u64 は torch の対応が薄いので同じ幅の符号つきで持ち、numpy では符号なしで見る
# （列 < 5808、行動 < 3260 なので int16 で正しい。鍵は同じビットの int64）。
_TORCH_DT = {np.dtype(np.uint8): torch.uint8, np.dtype(np.uint16): torch.int16, np.dtype(np.int32): torch.int32,
             np.dtype(np.uint64): torch.int64, np.dtype(np.float32): torch.float32, np.dtype(np.int64): torch.int64}


# ---- 溜まりを作る ----
def make_pool(kind: str, capacity: int, threads: int, seed: int, cap_kw: dict, deck_pool: list[str]):
    """kind: "ref"（PyRolloutPool）か "rust"（gravy_py.RolloutPool）。"""
    kw = {k: v for k, v in cap_env_kwargs(cap_kw).items() if v is not None}
    if kind == "ref":
        from .pool_ref import PyRolloutPool

        p = PyRolloutPool(capacity, threads, seed, **kw)
    elif kind == "rust":
        p = _import_gravy_py().RolloutPool(capacity, threads, seed, **kw)
    else:
        raise ValueError(kind)
    p.set_deck_pool(-1, deck_pool)  # 試し打ちの中で終局したときの次の局のため（その後の手は数えない）
    return p


class PoolSearcher:
    """TurnSearcher と同じ choose(roots) の口。step() で溜まりを 1 回進め、外の方策の行も同じ推論にまとめられる。"""

    def __init__(self, agent, cfg: SearchConfig, cap_kw: dict, deck_pool: list[str], threads: int = 1, pool=None,
                 pool_kind: str = "ref", capacity: int = 256, device=None, fast: bool = False, hand_model=None):
        self.agent = agent
        self.cfg = cfg
        self.device = torch.device(device) if device is not None else getattr(agent, "device", torch.device("cpu"))
        self.pool = pool if pool is not None else make_pool(pool_kind, capacity, threads, cfg.seed, cap_kw, deck_pool)
        self.stats = SearchStats()
        self.prof = dict(infer_calls=0, infer_rows=0, pol_rows=0, val_calls=0, val_rows=0, t_pool=0.0, t_net=0.0, t_sample=0.0)
        self._n_submit = 0
        self._ans_pol = np.zeros(0, np.int64)
        self._ans_val = np.zeros(0, np.float32)
        self._roots: dict[int, dict] = {}
        self._any_greedy_me = False  # 根ごとの cfg（r["cfg"]）に rollout_greedy_me があるか
        # fast: 溜まりから疎な形（観測の非零・合法手のリスト）で受け取り、使い回す（cuda なら pinned の）配列で GPU に送る。
        # 選ぶ手は遅い形と同じ（同じ入力・同じ雑音・同点なら番号の小さい手）。rust の溜まりだけ（write_csr）。
        self.fast = bool(fast)
        if self.fast and not hasattr(self.pool, "write_csr"):
            raise ValueError("fast は rust の溜まり（write_csr）だけ")
        self.hand_model = hand_model  # lookahead.handmodel.HandModel（cfg.hand_m > 0 の根で世界を選び直す）。根に r["obs"] が要る
        self._buf: dict[str, np.ndarray] = {}
        self._tbuf: dict[str, torch.Tensor] = {}

    # ---- 推論 ----
    @torch.inference_mode()
    def logits(self, obs: np.ndarray, mask: np.ndarray) -> torch.Tensor:
        dev = self.device
        return self.agent.logits(torch.from_numpy(obs).to(dev), torch.from_numpy(mask).to(dev)).float()

    @torch.inference_mode()
    def value(self, obs: np.ndarray, cobs: np.ndarray) -> np.ndarray:
        dev = self.device
        return self.agent.value(torch.from_numpy(obs).to(dev), torch.from_numpy(cobs).to(dev)).float().cpu().numpy()

    # ---- 根 ----
    def candidates(self, logits_row, cfg: SearchConfig | None = None) -> np.ndarray:
        """logits_row: (A,) の logits か、(上位の手の番号, その log π)（確率の大きい順、play_pool が GPU で topk したもの）。"""
        cfg = cfg or self.cfg
        if isinstance(logits_row, tuple):
            idx, lp = logits_row
            p = np.exp(np.asarray(lp, np.float64))
            keep = [int(idx[0])] + [int(a) for a, q in zip(idx[1: cfg.k], p[1: cfg.k]) if q >= cfg.p_min and q > 0.0]
            return np.asarray(keep, dtype=np.int64)
        p = torch.softmax(logits_row.detach().float().cpu(), -1).numpy()
        order = np.argsort(-p)[: cfg.k]
        keep = [order[0]] + [a for a in order[1:] if p[a] >= cfg.p_min and p[a] > 0.0]
        return np.asarray(keep, dtype=np.int64)

    def submit(self, r: dict) -> int | None:
        """根 r（rec, base_seed, me, my_turn, logits）を入れる。迷っていなければ入れずに None（r["action"] に最大確率の手）。
        r["cfg"]（SearchConfig）があればその根だけ k・n・p_min・c_q・max_steps をそれで決める（新旧の探索の直接対戦用。
        rollout_greedy と seed は溜まり全体で self.cfg のもの）。"""
        cfg = r.get("cfg") or self.cfg
        cands = self.candidates(r["top"] if "top" in r else r["logits"], cfg)
        if r.get("cfg") is not None and r["cfg"].rollout_greedy_me:
            self._any_greedy_me = True
        r["cands"] = cands
        if len(cands) < 2:
            r["action"] = int(cands[0])
            self.stats.skipped += 1
            return None
        self.stats.searches += 1
        me = int(r["me"])
        owner = me if r["my_turn"] else 1 - me
        seed = self._seed_for(r, 0)
        ws = self._hand_worlds(r, cfg, me, seed)
        if ws is not None:
            rid = self.pool.submit(r["rec"], r["base_seed"], me, owner, cands, cfg.n, seed, cfg.max_steps * cfg.turns, world_seeds=ws, turns=cfg.turns)
        elif r.get("oracle"):  # 診断専用（lookahead/diag_oracle.py）: 決定化せず本物の局面で試し打ち
            rid = self.pool.submit(r["rec"], r["base_seed"], me, owner, cands, cfg.n, seed, cfg.max_steps * cfg.turns, oracle=True, turns=cfg.turns)
        else:
            rid = self.pool.submit(r["rec"], r["base_seed"], me, owner, cands, cfg.n, seed, cfg.max_steps * cfg.turns, turns=cfg.turns)
        self._roots[rid] = r
        return rid

    @torch.inference_mode()
    def _hand_worlds(self, r: dict, cfg: SearchConfig, me: int, seed: int) -> np.ndarray | None:
        """手札の推理（cfg.hand_m > 0）: 一様な世界 hand_m 個の相手の手札側を手札モデルで点数にし、重みで cfg.n 個を選び直した
        決定化の種。しないときは None。"""
        if cfg.hand_m > 0 and self.hand_model is None and not r.get("oracle"):
            raise ValueError("cfg.hand_m > 0 には hand_model が要る（bench_pool h2h --hand-model）")
        if cfg.hand_m <= 0 or self.hand_model is None or r.get("oracle"):
            return None
        from .handmodel import resample
        from .pool_ref import splitmix64

        seeds = np.asarray(self.pool.world_seeds(seed, cfg.hand_m), np.uint64)
        hands = self.pool.world_hands(r["rec"], me, seeds)
        hm = self.hand_model
        dev = next(hm.parameters()).device
        s = hm.card_scores(torch.from_numpy(np.ascontiguousarray(r["obs"])[None]).to(dev))
        logw = hm.score(s, torch.from_numpy(hands)[None].to(dev))[0].float().cpu().numpy().astype(np.float64)
        u0 = (splitmix64(seed ^ 0x68616E64) >> 11) / float(1 << 53)
        self.stats.hand_resampled += 1
        return seeds[resample(logw, cfg.n, u0)]

    def _seed_for(self, r: dict, part: int) -> int:
        """根の種。r["seed_key"]（整数の組。play_pool は (局の番号, その局の何局目, その局の何手目)）があればそれと part
        （0 = 最初の世界、1 = 足した世界）から決める → 枠の大きさ・局数・進め方に依らない。無ければ submit の通し番号から。"""
        key = r.get("seed_key")
        if key is None:
            seed = self.root_seed(self._n_submit)
            self._n_submit += 1
            return seed
        from .pool_ref import splitmix64

        h = splitmix64(self.cfg.seed & ((1 << 64) - 1))
        for x in (*key, part):
            h = splitmix64(h ^ (int(x) & ((1 << 64) - 1)))
        return h & ((1 << 63) - 1)

    def root_seed(self, i: int) -> int:
        """i 番目に入れた根の種（決定化の世界は world_seed(root_mix(プールの種, この種), w)、rust と ref で同じ）。"""
        return (self.cfg.seed * 0x9E3779B1 + i * 1_000_003 + 12345) & ((1 << 63) - 1)

    def _resolve(self, rid: int, q: np.ndarray, v: np.ndarray | None = None) -> dict | None:
        """根が終わった。cfg.n_extra > 0 で僅差なら、別の種の世界を足して submit し直して None（終わるまで待つ）。"""
        r = self._roots.pop(rid)
        cfg = r.get("cfg") or self.cfg
        if "top" in r:
            lpd = dict(zip(np.asarray(r["top"][0]).tolist(), np.asarray(r["top"][1], np.float64).tolist()))
            logp = np.array([lpd[int(c)] for c in r["cands"]])
        else:
            logp = torch.log_softmax(r["logits"].detach().float().cpu(), -1).numpy()[r["cands"]]
        K = len(r["cands"])
        if v is not None and (cfg.n_extra > 0 or cfg.z_gate > 0):
            v = np.asarray(v, np.float64).reshape(K, -1)
            if "v_prev" in r:
                v = np.concatenate([r.pop("v_prev"), v], axis=1)
            q = v.mean(1)
            sc = logp + cfg.c_q * q
            order = np.argsort(-sc, kind="stable")  # 同点は先頭（argmax と同じ）
            b, s2 = int(order[0]), int(order[1])
            nw = v.shape[1]

            def se(i, j):
                return float((v[i] - v[j]).std(ddof=1) / np.sqrt(nw)) if nw > 1 else float("inf")

            if cfg.n_extra > 0 and not r.get("extended") and sc[b] - sc[s2] < cfg.z_extend * cfg.c_q * se(b, s2):
                r["v_prev"] = v
                r["extended"] = True
                self.stats.extended += 1
                me = int(r["me"])
                owner = me if r["my_turn"] else 1 - me
                seed = self._seed_for(r, 1)
                nrid = self.pool.submit(r["rec"], r["base_seed"], me, owner, r["cands"], cfg.n_extra, seed, cfg.max_steps * cfg.turns, turns=cfg.turns,
                                        **({"oracle": True} if r.get("oracle") else {}))
                self._roots[nrid] = r
                return None
            if cfg.z_gate > 0 and b != 0 and sc[b] - sc[0] <= cfg.z_gate * cfg.c_q * se(b, 0):
                b = 0  # 方策の 1 位（候補の先頭）との差が雑音の内 → 替えない
                self.stats.gated += 1
            best = b
        else:
            best = int(np.argmax(logp + cfg.c_q * q))
        r["q"] = np.asarray(q, np.float64)
        r["action"] = int(r["cands"][best])
        if best != 0:
            self.stats.changed += 1
        return r

    def _greedy_me_rows(self, out: dict) -> np.ndarray | None:
        """rollout_greedy_me の根の、me の席の方策の行（bool (P,)）。どの根も使っていなければ None。
        根ごとに (r["cfg"] か self.cfg) を見る（h2h で A だけ self.cfg に付けたとき B の根に効かないように）。"""
        return self._greedy_me_mask(out["pol_own"], out["pol_rid"])

    def _greedy_me_mask(self, own: np.ndarray, rids: np.ndarray) -> np.ndarray | None:
        if not (self.cfg.rollout_greedy_me or self._any_greedy_me):
            return None
        flag = np.array([bool((self._roots[int(x)].get("cfg") or self.cfg).rollout_greedy_me) for x in rids], bool)
        return own.astype(bool) & flag

    def busy(self) -> bool:
        return bool(self._roots)

    # ---- 溜まりを 1 回進める ----
    @torch.inference_mode()
    def step(self, extra_obs: np.ndarray | None = None, extra_mask: np.ndarray | None = None):
        """pump 1 回 + その行の推論と抽選（答えは次の step で渡す）。pump は道が残っていても 0 行を返すことがある
        （終わるかどうかは busy() / pool.pending() で見る）。extra_obs/mask（本局の方策の行）を渡すと同じ推論にまとめ、
        その logits（cpu）を返す。戻り値: (終わった根の dict のリスト, extra の logits か None)。"""
        if self.fast:
            return self._step_fast(extra_obs, extra_mask)
        t0 = time.time()
        out = self.pool.pump(self._ans_pol, self._ans_val)
        t1 = time.time()
        self.prof["t_pool"] += t1 - t0
        self.stats.rollout_steps += 1
        done = [r for r in (self._resolve(rid, q, v) for rid, q, v in out["done"]) if r is not None]
        po, pm = out["pol_obs"], out["pol_mask"]
        P = len(po)
        E = 0 if extra_obs is None else len(extra_obs)
        self.stats.lane_steps += P + len(out["val_obs"])
        extra_lg = None
        acts = np.zeros(0, np.int64)
        if P + E:
            obs = po if E == 0 else (extra_obs if P == 0 else np.concatenate([extra_obs, po]))
            mask = pm if E == 0 else (extra_mask if P == 0 else np.concatenate([extra_mask, pm]))
            lg = self.logits(obs, mask)
            t2 = time.time()
            self.prof["t_net"] += t2 - t1
            self.prof["infer_calls"] += 1
            self.prof["infer_rows"] += P + E
            self.prof["pol_rows"] += P
            if E:
                extra_lg = lg[:E].cpu()
            if P:
                if self.cfg.rollout_greedy:
                    a = lg[E:].argmax(-1)
                else:
                    a = sample_gumbel(lg[E:], keys_to_tensor(out["pol_key"], self.device),
                                      torch.from_numpy(pm).to(self.device))
                    gm = self._greedy_me_rows(out)
                    if gm is not None:
                        g = torch.from_numpy(gm).to(self.device)
                        a = torch.where(g, lg[E:].argmax(-1), a)
                acts = a.cpu().numpy().astype(np.int64)
            t1 = time.time()
            self.prof["t_sample"] += t1 - t2
        vals = np.zeros(0, np.float32)
        if len(out["val_obs"]):
            vals = self.value(out["val_obs"], out["val_cobs"]).astype(np.float32)
            self.prof["val_calls"] += 1
            self.prof["val_rows"] += len(vals)
            self.stats.leaves_value += len(vals)
            t2 = time.time()
            self.prof["t_net"] += t2 - t1
        self._ans_pol, self._ans_val = acts, vals
        return done, extra_lg

    # ---- 速い形 ----
    def _arr(self, name: str, n: int, dtype, cols: int | None = None) -> np.ndarray:
        """使い回す配列（足りなければ 1.5 倍に広げて作り直す）。cuda なら pinned のメモリー。"""
        shape = (n,) if cols is None else (n, cols)
        a = self._buf.get(name)
        if a is None or a.shape[0] < n:
            m = max(n, int((a.shape[0] if a is not None else 0) * 1.5), 16)
            full = (m,) if cols is None else (m, cols)
            t = torch.empty(full, dtype=_TORCH_DT[np.dtype(dtype)], pin_memory=self.device.type == "cuda")
            self._tbuf[name] = t
            a = t.numpy().view(dtype)
            self._buf[name] = a
        return a

    def _dev(self, name: str, n: int) -> torch.Tensor:
        """使い回す配列の先頭 n 行をデバイスへ（cuda なら非同期）。"""
        return self._tbuf[name][:n].to(self.device, non_blocking=True)

    @torch.inference_mode()
    def _step_fast(self, extra_obs, extra_mask):
        t0 = time.time()
        P, V, dl = self.pool.pump_only(self._ans_pol, self._ans_val)
        OBS, COBS, A = self.pool.OBS_DIM, self.pool.COBS_DIM, self.pool.N_ACTIONS
        nnz_guess, leg_guess = max(P * 160, 16), max(P * 8, 16)
        while True:
            b = dict(cols=self._arr("cols", nnz_guess, np.uint16), vals=self._arr("vals", nnz_guess, np.uint8),
                     ptr=self._arr("ptr", P + 1, np.int32), lact=self._arr("lact", leg_guess, np.uint16),
                     lptr=self._arr("lptr", P + 1, np.int32), keys=self._arr("keys", max(P, 1), np.uint64),
                     own=self._arr("own", max(P, 1), np.uint8), rid=self._arr("rid", max(P, 1), np.uint64),
                     vobs=self._arr("vobs", max(V, 1), np.uint8, OBS), vcobs=self._arr("vcobs", max(V, 1), np.uint8, COBS))
            ok, nnz, nleg = self.pool.write_csr(b["cols"], b["vals"], b["ptr"], b["lact"], b["lptr"], b["keys"], b["own"],
                                                b["rid"], b["vobs"], b["vcobs"])
            if ok:
                break
            nnz_guess, leg_guess = max(nnz, nnz_guess), max(nleg, leg_guess)
        t1 = time.time()
        self.prof["t_pool"] += t1 - t0
        self.stats.rollout_steps += 1
        self.stats.lane_steps += P + V
        done = [r for r in (self._resolve(rid, q, v) for rid, q, v in dl) if r is not None]
        dev = self.device
        E = 0 if extra_obs is None else len(extra_obs)
        extra_lg = None
        acts_t = vals_t = None
        if P + E:
            parts_o, parts_m = [], []
            if E:
                parts_o.append(torch.from_numpy(np.ascontiguousarray(extra_obs)).to(dev, non_blocking=True))
                parts_m.append(torch.from_numpy(np.ascontiguousarray(extra_mask)).to(dev, non_blocking=True))
            if P:
                ptr = self._dev("ptr", P + 1).long()
                lptr = self._dev("lptr", P + 1).long()
                ar = torch.arange(P, device=dev)
                row = torch.repeat_interleave(ar, ptr[1:] - ptr[:-1], output_size=nnz)
                lrow = torch.repeat_interleave(ar, lptr[1:] - lptr[:-1], output_size=nleg)
                cols = self._dev("cols", nnz).to(torch.int64)
                lact = self._dev("lact", nleg).to(torch.int64)
                o = torch.zeros(P * OBS, dtype=torch.uint8, device=dev)
                o[row * OBS + cols] = self._dev("vals", nnz)
                m = torch.zeros(P * A, dtype=torch.uint8, device=dev)
                m[lrow * A + lact] = 1
                parts_o.append(o.view(P, OBS))
                parts_m.append(m.view(P, A))
            obs = parts_o[0] if len(parts_o) == 1 else torch.cat(parts_o)
            mask = parts_m[0] if len(parts_m) == 1 else torch.cat(parts_m)
            lg = self.agent.logits(obs, mask).float()
            self.prof["infer_calls"] += 1
            self.prof["infer_rows"] += P + E
            self.prof["pol_rows"] += P
            if E:
                extra_lg = lg[:E]
            if P:
                lp = lg[E:]
                if self.cfg.rollout_greedy:
                    acts_t = lp.argmax(-1)
                else:
                    keys = self._dev("keys", P)
                    sc = torch.full_like(lp, float("-inf"))
                    sc[lrow, lact] = lp[lrow, lact] + _gumbel(keys[lrow], lact)
                    acts_t = sc.argmax(-1)
                    gm = self._greedy_me_mask(self._buf["own"][:P], self._buf["rid"][:P])
                    if gm is not None:
                        acts_t = torch.where(torch.from_numpy(gm).to(dev), lp.argmax(-1), acts_t)
        if V:
            vals_t = self.agent.value(self._dev("vobs", V), self._dev("vcobs", V)).float()
            self.prof["val_calls"] += 1
            self.prof["val_rows"] += V
            self.stats.leaves_value += V
        # 同期はここで 1 回（手と価値を一緒に戻す）
        self._ans_pol = acts_t.cpu().numpy().astype(np.int64) if acts_t is not None else np.zeros(0, np.int64)
        self._ans_val = vals_t.cpu().numpy().astype(np.float32) if vals_t is not None else np.zeros(0, np.float32)
        self.prof["t_net"] += time.time() - t1
        return done, extra_lg

    def choose(self, roots: list[dict]) -> list[int]:
        """roots: [{rec, base_seed, me, my_turn, logits (A,)}]。各根の選んだ手。探索した根には q と cands が入る。"""
        t0 = time.time()
        for r in roots:
            self.submit(r)
        while self.busy():
            self.step()
        self.stats.sec += time.time() - t0
        return [int(r["action"]) for r in roots]

    def prof_dict(self) -> dict:
        d = dict(self.prof)
        d["rows_per_infer"] = d["infer_rows"] / max(d["infer_calls"], 1)
        d["rows_per_value"] = d["val_rows"] / max(d["val_calls"], 1)
        st = getattr(self.pool, "stats", None)
        if callable(st):  # rust の RolloutPool はメソッド、ref は dict
            st = st()
        if isinstance(st, dict):
            n_lanes = st.get("lanes", st.get("lanes_done", 0))
            if n_lanes:
                d["depth_mean"] = st["depth_sum"] / n_lanes
                d.update({k: st[k] for k in ("leaves_terminal", "leaves_cap") if k in st})
        return d


# ---- 対局ループ ----
@torch.inference_mode()
def play_pool(agent, arm_a: str, arm_b: str, decks, c_idx, o_idx, seed: int, cfg: SearchConfig, threads: int = 1, cap=None,
              log=None, pool_kind: str = "ref", capacity: int = 256, device=None, pool=None, a_seat0_only: bool = False,
              cfg_b: SearchConfig | None = None, oracle_a: bool = False, fast: bool = False, hand_model=None) -> dict:
    """lookahead.compare.play と同じ対局・同じ結果の形。先読み（search / search1）は 1 つの PoolSearcher を両腕で共有し（両腕とも探索のとき out["search"] は 2 腕の合計）、
    根を submit して待つ間ほかの局を進める（待っている局は行動 −1 で進めない）。
    a_seat0_only: 席を入れ替えた側（A が席 1）を打たない（A が席 0 = c のリストの局だけ。局の数は半分）。
    cfg_b: B の腕（arm_b が search / search1）の根だけこの設定で探索する（k・n・p_min・c_q・max_steps。新旧の直接対戦用）。
    oracle_a: 診断専用。A の腕の根を決定化せず本物の局面で試し打ちする（隠れ情報を使う天井。報告の数字には使わない）。"""
    K = len(c_idx)
    n, G = (K if a_seat0_only else 2 * K), 1
    cap = norm_cap(cap or DEFAULT_CAP)
    env = make_env("gravy", n, threads, seed, **cap_env_kwargs(cap))
    dpool = [D.dumps(x) for x in decks]
    env.set_deck_pool(0, dpool)
    env.set_deck_pool(1, dpool)
    ci, oi = np.concatenate([c_idx, c_idx])[:n], np.concatenate([o_idx, o_idx])[:n]
    env.set_deck_assign(0, ci.astype(np.int32))
    env.set_deck_assign(1, oi.astype(np.int32))
    env.set_first_mode("alternate")
    env.set_seed_slots(np.concatenate([np.arange(K), np.arange(K)])[:n].astype(np.uint64))
    env.reset()
    for arm in (arm_a, arm_b):
        if arm not in ("plain0", "plain1", "search", "search1"):
            raise ValueError(arm)
    torch.manual_seed(seed)
    gen = torch.Generator().manual_seed(seed)
    S = None
    if arm_a.startswith("search") or arm_b.startswith("search"):
        S = PoolSearcher(agent, cfg, cap, dpool, threads, pool=pool, pool_kind=pool_kind, capacity=capacity, device=device,
                         fast=fast, hand_model=hand_model)
    k_top = max(cfg.k, cfg_b.k if cfg_b is not None else 0)
    off_mt = _layout_offset("my_turn")
    a_seat = np.concatenate([np.zeros(K), np.ones(K)])[:n].astype(np.uint8)
    pair = np.concatenate([np.arange(K), np.arange(K)])[:n]
    counted = np.zeros(n, np.int64)
    rows = {k: [] for k in ("env", "ep", "pair", "a_seat", "first", "result", "len", "turns", "trunc")}
    pend = np.full(n, -1, np.int64)  # 決まった次の手（−1 = まだ）
    n_dec = np.zeros(n, np.int64)  # 局ごとの判断の数（根の種に使う。局が終わったら 0 に戻す）
    waiting = np.zeros(n, bool)  # 根を submit して待っている
    rid_game: dict[int, int] = {}
    tr_prev = env.truncated_counts().copy()
    step = 0
    loops = 0
    t0 = time.time()
    t_main_net = 0.0
    max_steps = 1_000_000
    while counted.min() < G and step < max_steps:
        loops += 1
        active = counted < G
        need = np.flatnonzero(active & ~waiting & (pend < 0))
        t1 = time.time()
        if S is not None:
            done_roots, lg_all = S.step(env.obs[need] if len(need) else None, env.mask[need] if len(need) else None)
            for r in done_roots:
                gi = rid_game.pop(r["_rid"])
                pend[gi] = r["action"]
                waiting[gi] = False
        else:
            lg_all = agent.logits(torch.from_numpy(env.obs[need]).to(agent.device),
                                  torch.from_numpy(env.mask[need]).to(agent.device)).float().cpu() if len(need) else None
            t_main_net += time.time() - t1
        if len(need):
            a_turn = env.seat[need] == a_seat[need]
            blob = None
            for arm, m in ((arm_a, a_turn), (arm_b, ~a_turn)):
                ks = np.flatnonzero(m)
                if not len(ks):
                    continue
                idx = need[ks]
                lg = lg_all[torch.from_numpy(ks).to(lg_all.device)]
                if arm == "plain0":
                    pend[idx] = lg.argmax(-1).cpu().numpy()
                elif arm == "plain1":
                    pend[idx] = torch.multinomial(torch.softmax(lg.cpu(), -1), 1, generator=gen).squeeze(-1).numpy()
                else:
                    # 候補と log π は上位 k_top 手だけ使う → デバイスの上で topk して小さい配列だけ戻す
                    tv, ti = torch.topk(torch.log_softmax(lg, -1), min(k_top, lg.shape[-1]), dim=-1)
                    tv, ti = tv.cpu().numpy(), ti.cpu().numpy()
                    if blob is None:
                        base_seed, recs = split_records(env.get_state())
                        blob = True
                    obs_mt = env.obs[idx, off_mt]
                    samp = torch.multinomial(torch.softmax(lg.cpu(), -1), 1, generator=gen).squeeze(-1).numpy() \
                        if arm == "search1" else None
                    for k, j in enumerate(idx):
                        r = dict(rec=recs[int(j)], base_seed=base_seed, me=int(env.seat[j]), my_turn=int(obs_mt[k]), top=(ti[k], tv[k]),
                                 seed_key=(int(j), int(counted[j]), int(n_dec[j])))
                        if cfg_b is not None and m is not a_turn:  # B の腕の根だけ cfg_b
                            r["cfg"] = cfg_b
                        if oracle_a and m is a_turn:
                            r["oracle"] = True
                        if hand_model is not None:
                            r["obs"] = env.obs[j].copy()
                        rid = S.submit(r)
                        if rid is None:
                            pend[j] = int(samp[k]) if samp is not None else r["action"]
                        else:
                            r["_rid"] = rid
                            rid_game[rid] = int(j)
                            waiting[j] = True
        go = pend >= 0
        if not go.any():
            continue
        env.step(np.where(go, pend, -1), skip_neg=True)  # 待っている局（−1）は今回は進めない。ほかの非合法はエラー
        n_dec += go
        pend[go] = -1
        step += 1
        d = env.done.astype(bool) & go
        if d.any():
            tr = env.truncated_counts()
            idx = np.flatnonzero(d & active)
            if len(idx):
                did = env.deck_id[idx]
                assert (did[:, 0] == ci[idx]).all() and (did[:, 1] == oi[idx]).all(), "deck_id が固定と違う"
                rows["env"].append(idx)
                rows["ep"].append(counted[idx].copy())
                rows["pair"].append(pair[idx])
                rows["a_seat"].append(a_seat[idx].astype(np.int64))
                rows["first"].append(env.first[idx].astype(np.int64))
                rows["result"].append(env.result[idx].astype(np.int64))
                rows["len"].append(env.ep_len[idx].astype(np.int64))
                rows["turns"].append(env.last_turns()[idx].astype(np.int64))
                rows["trunc"].append((tr[idx] > tr_prev[idx]).astype(np.int64))
            counted += d & active
            n_dec[d] = 0
            tr_prev = tr.copy()
        if log and step % 200 == 0:
            log(f"step {step} loops {loops} done {int((counted >= G).sum())}/{n} "
                f"searches {S.stats.searches if S else 0} {time.time() - t0:.0f}s")
    if counted.min() < G:
        raise RuntimeError(f"{max_steps} 手で終わらない局がある")
    out = {k: np.concatenate(x) if x else np.zeros(0, np.int64) for k, x in rows.items()}
    out["steps"] = step
    out["loops"] = loops
    out["sec"] = time.time() - t0
    out["search"] = {}
    if S is not None:
        st = S.stats.as_dict()
        st.update(S.prof_dict())
        out["search"] = {a: st for a in {arm_a, arm_b} if a.startswith("search")}
    return out


def main(argv=None):
    from train.evaluate import load_agent
    from train.ladder import deck_pairs, summarize

    from .compare import META

    ap = argparse.ArgumentParser()
    ap.add_argument("ckpt")
    ap.add_argument("--a", default="search")
    ap.add_argument("--b", default="plain0")
    ap.add_argument("--pairs", type=int, default=32)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--split", default="holdout")
    ap.add_argument("--meta", default=META)
    ap.add_argument("--k", type=int, default=6)
    ap.add_argument("--n", type=int, default=8)
    ap.add_argument("--p-min", type=float, default=0.01)
    ap.add_argument("--c-q", type=float, default=100.0)
    ap.add_argument("--max-steps", type=int, default=200)
    ap.add_argument("--pool", default="ref", choices=["ref", "rust"])
    ap.add_argument("--capacity", type=int, default=256)
    ap.add_argument("--device", default="cpu", help="cpu / cuda")
    ap.add_argument("--threads", type=int, default=1)
    ap.add_argument("--torch-threads", type=int, default=2)
    ap.add_argument("--out", required=True)
    a = ap.parse_args(argv)
    torch.set_num_threads(a.torch_threads)
    agent = load_agent(a.ckpt, device=a.device)
    cfg = SearchConfig(k=a.k, n=a.n, p_min=a.p_min, c_q=a.c_q, max_steps=a.max_steps, seed=a.seed * 7919 + 17)
    decks, c_idx, o_idx, _, _ = deck_pairs(a.meta, a.pairs, 900_000 + a.seed, a.split)
    rows = play_pool(agent, a.a, a.b, decks, c_idx, o_idx, 900_000 + a.seed, cfg, a.threads, log=print, pool_kind=a.pool,
                     capacity=a.capacity, device=a.device)
    sm = summarize(rows, a.pairs)
    os.makedirs(os.path.dirname(os.path.abspath(a.out)), exist_ok=True)
    rec = dict(a=a.a, b=a.b, score=sm["score"], se=sm["se"], games=sm["games"], sec=rows["sec"], search=rows["search"])
    with open(a.out, "w") as f:
        json.dump(rec, f, default=float)
    print(json.dumps(rec, ensure_ascii=False, default=float))


if __name__ == "__main__":
    main()
