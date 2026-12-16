"""古い観測の版のチェックポイントを、今のエンジン（観測の並び・行動の表）で読めるように**名前で**写す。

    python3 -m train.remap SRC.pt DST.pt                                  # 写したチェックポイントを書く（続きの学習用）
    python3 -m train.run --out runs/x --resume DST.pt --fresh-env ...     # 続きを学習（対局の途中の状態は古い形なので --fresh-env が要る）
    python3 -m train.remap verify SRC.pt --old-pyenv /tmp/remap/main/pyenv  # 古いエンジンと今のエンジンで同じ局面の出力を比べる
    python3 -m train.remap dump-layout --worktree /tmp/remap/main          # 古いエンジンの観測の並びを data/obs_layouts/v{版}.json に書く

評価・対局（train/evaluate.py の load_agent。play/・lookahead/ もこれを使う）は、古い版のチェックポイントを渡されると中で自動で写す
（ファイルは書き換えない）。

なぜ要るか: カードを表に足すと、観測のカードの区間（枚数の区間・one-hot）の幅が広がって後ろの位置が全部ずれ、Ally・装備の one-hot の
「その他」の位置も動く。行動は既存の番号を変えずに後ろに足すが、念のため名前で写す。

やり方（train/surgery.py の約束にそろえる。surgery は同じ観測の型を左上に埋めるだけで、これは並びの違う観測の間で写す）:
- 観測（と critic の追加）の要素ごとに鍵 (区間の名前, 同じ名前の何番目の区間か, 中の位置) を作る。中の位置は、カードの区間なら
  カードの名前（Talishar のカード ID）、Ally・装備の one-hot ならカードの名前か「なし」「その他」、それ以外は添字。
  古い並び（data/obs_layouts/v{版}.json。古いエンジンから `dump-layout` で書き出したもの）と今のエンジンの並びで鍵が一致する要素を写す。
- 写す重み: 方策の幹の最初の Linear の列（観測）、価値の最初の Linear の列（観測＋critic の追加）。列の係数（model の scale）が
  新旧で違えば重みに比を掛けて、入力の生の値に対する関数を同じにする。新しい列は 0（新しい要素は最初は何も変えない）。
- 行動: 鍵 (種類, ゾーン, カードの名前, 引数) で写す。linear の頭は最後の Linear の行、shared の頭は種類ごとの q の行・カードの埋め込み・
  行動ごとのバイアス・カードに結び付かない行動の行。新しい行は 0（新しい行動の logit は最初 0）。
- model の buffer scale と net_config の obs_dim・cobs_dim・n_actions・obs_version（・shared の頭なら action_table）は今のエンジンのもの。
- Adam の状態: 写した成分はそのまま（係数の比を掛けた列は勾配の比に合わせる）、新しい成分は exp_avg 0・exp_avg_sq は元の平均。
- league の過去の重みも同じ写し方。ck["env_state"] は古い観測の形なので None にする（再開には --fresh-env が要る。run.py が止める）。
  ck["remap"] に記録を残す（run.py が続きのチェックポイントにも残す）。
- attention の枝（card_segments を持つ型）は写さない（エラー）。
- 最後に、無作為の入力（古い観測の要素を写した新しい観測）で元と写した後の出力が同じこと（surgery.TOL 以内）を確かめる（違えば止まる）。
"""
from __future__ import annotations

import argparse
import copy
import functools
import json
import os
import subprocess
import sys
import tempfile

import numpy as np
import torch

from .model import net_from_config
from .surgery import TOL

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LAYOUT_DIR = os.path.join(ROOT, "data", "obs_layouts")
DEFAULT_DECK = os.path.join(ROOT, "data", "decks", "gravy_best_1207.json")


# ---------------------------------------------------------------- 並び（新旧）

def saved_layout(version: int) -> dict:
    """data/obs_layouts/v{version}.json（古いエンジンの観測の並び・カード表・行動の表）。"""
    p = os.path.join(LAYOUT_DIR, f"v{int(version)}.json")
    if not os.path.exists(p):
        raise FileNotFoundError(f"観測の版 {version} の並び {p} が無い（その版のエンジンから "
                                f"`python3 -m train.remap dump-layout --worktree DIR` で書き出す）")
    with open(p, encoding="utf-8") as f:
        return json.load(f)


def current_layout(view=None) -> dict:
    """今のエンジン（pyenv の gravy_py と engine/src/cards_gen.rs）の、カードのビュー view（名前の列。None で全カード）の並び。"""
    return _layout_for(None if view is None else tuple(view))


@functools.lru_cache(maxsize=16)
def _layout_for(view) -> dict:
    from .engine_probe import layout_info
    from .envs import _import_gravy_py

    return layout_info(_import_gravy_py(), os.path.join(ROOT, "engine"), None if view is None else list(view))


def _canon_view(view) -> list:
    """ビュー（名前の列か None）を今のエンジンの正規の名前の列（ID 順、トークン込み、「その他」の印つき）に。"""
    from .envs import view_names

    return view_names(None if view is None else list(view))


def source_layout(cfg: dict) -> dict:
    """チェックポイント（net_config）の並び: 観測の版が今のエンジンと同じならそのビュー（card_view。無ければ全カード）の
    今のエンジンの並び、違えば data/obs_layouts/v{版}.json（古いエンジンから書き出したもの）。"""
    from .envs import _import_gravy_py

    if int(cfg["obs_version"]) == int(_import_gravy_py().GRAVY_OBS_VERSION):
        return current_layout(cfg.get("card_view"))
    return saved_layout(int(cfg["obs_version"]))


def _seg_keys(name: str, n: int, occ: int, info: dict, kind: str | None = None) -> list:
    """区間の要素の鍵。kind はエンジンの区間の種類（seg_kinds。カードのビューを持つ版の並びにある）。無ければ長さで見分ける。"""
    cards = info["cards"]
    nc = len(cards) - 1
    b = (name, occ)
    if kind is not None:
        if kind == "count":
            return [b + ("card", cards[i + 1]) for i in range(n)]
        if kind == "onehot":
            return [b + ("none",)] + [b + ("card", cards[i]) for i in range(1, n)]
        if kind == "index":
            return [b + ("i", i) for i in range(n)]
    if name.endswith("equip.card"):
        eq = info["equip_cards"]
        if n != len(eq) + 2:
            raise ValueError(f"{name} の長さ {n} が装備の数 {len(eq)} + 2 と違う")
        return [b + ("none",)] + [b + ("card", cards[c]) for c in eq] + [b + ("other",)]
    if name.endswith("ally.card"):
        al = info["ally_cards"]
        if n != len(al) + 1:
            raise ValueError(f"{name} の長さ {n} が Ally の数 {len(al)} + 1 と違う")
        return [b + ("card", cards[c]) for c in al] + [b + ("other",)]
    if n == nc:  # カードの枚数の区間（カード c は c − 1）
        return [b + ("card", cards[i + 1]) for i in range(nc)]
    if n == nc + 1:  # カードの one-hot（0 = なし、カード c は c）
        return [b + ("none",)] + [b + ("card", cards[i]) for i in range(1, nc + 1)]
    return [b + ("i", i) for i in range(n)]


# 添字の意味を変えずに末尾へ伸びてよい添字の区間（obs.rs の名前）。phase・turn2: PH_* の one-hot で、PH_* は追記だけ（v3 Viserai で 25 → 37）
GROWABLE_INDEX_SEGS = frozenset({"phase", "turn2"})


def element_keys(info: dict) -> list:
    """観測＋critic の追加（価値の入力の並び）の要素ごとの鍵。"""
    out, occ = [], {}
    kinds = info.get("seg_kinds")
    for j, (name, n, _mx) in enumerate(list(info["obs_layout"]) + list(info["critic_layout"])):
        k = occ.get(name, 0)
        occ[name] = k + 1
        out += _seg_keys(name, int(n), k, info, kinds[j] if kinds is not None else None)
    if len(out) != info["obs_dim"] + info["cobs_dim"]:
        raise ValueError(f"並びの長さ {len(out)} が obs_dim + cobs_dim {info['obs_dim'] + info['cobs_dim']} と違う")
    if len(set(out)) != len(out):
        raise ValueError("観測の要素の鍵が重複している")
    return out


def _seg_kind(keys_of_seg) -> str:
    return "card" if any(k[2] in ("card", "none", "other") for k in keys_of_seg) else "index"


def input_map(old: dict, new: dict):
    """(古い位置, 新しい位置) の組（価値の入力の並び。方策は obs_dim より前）と、写せなかった古い要素の鍵。"""
    ko, kn = element_keys(old), element_keys(new)
    # 同じ区間の種類（カードか添字か）が新旧で食い違えば止める（長さだけで見分けているため、偶然の一致を拾わない）
    so, sn = {}, {}
    for keys, s in ((ko, so), (kn, sn)):
        for k in keys:
            s.setdefault(k[:2], []).append(k)
    for seg in so.keys() & sn.keys():
        a, b = _seg_kind(so[seg]), _seg_kind(sn[seg])
        if a != b:
            raise ValueError(f"区間 {seg} の種類が新旧で違う（{a} / {b}）")
        if a == "index" and len(so[seg]) != len(sn[seg]):
            # 添字の意味が新旧で同じまま末尾に伸びた区間（フェイズの one-hot: PH_* の番号は追記だけ）は、共通の先頭を写し、
            # 伸びた分は新しい入力（重み 0）として扱う。縮んだ・名前の無い区間は今までどおり止める
            if not (seg[0] in GROWABLE_INDEX_SEGS and len(sn[seg]) > len(so[seg])):
                raise ValueError(f"カードの区間でない {seg} の長さが変わった（{len(so[seg])} → {len(sn[seg])}）: 写し方が決められない")
    pos = {k: j for j, k in enumerate(kn)}
    oi, ni, lost = [], [], []
    for i, k in enumerate(ko):
        j = pos.get(k)
        if j is None:
            lost.append(k)
            continue
        if (i < old["obs_dim"]) != (j < new["obs_dim"]):
            raise ValueError(f"要素 {k} が方策の観測と critic の追加の間で動いた")
        oi.append(i)
        ni.append(j)
    return np.array(oi, dtype=np.int64), np.array(ni, dtype=np.int64), lost


@functools.lru_cache(maxsize=1)
def _mode_zones() -> frozenset:
    """(A_CHOOSE で引数が選択肢の番号そのもののゾーン, その番号の数)（エンジンから。PR #30 レビュー 重大1）。"""
    from .envs import _import_gravy_py
    gp = _import_gravy_py()
    return frozenset(int(z) for z in gp.GRAVY_CHOOSE_MODE_ZONES), int(gp.GRAVY_CHOOSE_MODE_ARGS)  # 古い .so なら止める


def mode_args_of(info: dict) -> int:
    """その表で番号そのもののゾーンが使う番号の数。版 6 以前は 5（view.rs の N_MODE_ARGS。版 7 で Sonata Fantasmia の X/2 のために 16 に
    広げた）。古い表の 5..15 の行は合法にならないので写さない（新しい DYNPITCH の行へ学習されていない行を写さない。PR 32 のレビュー）。"""
    return 5 if int(info.get("obs_version", 7)) < 7 else _mode_zones()[1]


def _action_keys(info: dict) -> list:
    cards = info["cards"]
    out = []
    mz, n_mode = _mode_zones()[0], mode_args_of(info)
    for kind, zone, card, arg in (list(r[:3]) + [r[3] if len(r) > 3 else -1] for r in info["action_table"]):
        if zone in mz and card >= 0 and arg < 0:
            # 古い表（PR #30 より前・ビューの前）はこのゾーンの番号をカードの欄に入れていた → 今の形（カード -1、番号は引数）にそろえる
            card, arg = -1, card
        if zone in mz and arg >= n_mode:
            out.append(None)  # 使われない番号（モードは n_mode 個だけ。合法にならない。写さない）
            continue
        if card < 0:
            out.append((kind, zone, "-", arg))
        elif card == 0:  # カード ID 0（例: A_CHOOSE のデッキの上の見えないカード）
            out.append((kind, zone, "none", arg))
        elif 0 < card < len(cards) and cards[card]:
            out.append((kind, zone, cards[card], arg))
        else:
            out.append(None)  # 表に無いカードの番号（そのカードが無いので合法にならない。写さない）
    return out


def action_map(old: dict, new: dict):
    """(古い行動番号, 新しい行動番号) の組と、写せなかった古い行動の数（表に無いカードの番号を除く）。"""
    ko, kn = _action_keys(old), _action_keys(new)
    pos = {k: j for j, k in enumerate(kn) if k is not None}
    oi, ni, lost = [], [], 0
    for i, k in enumerate(ko):
        if k is None:
            continue
        j = pos.get(k)
        if j is None:
            lost += 1
            continue
        oi.append(i)
        ni.append(j)
    return np.array(oi, dtype=np.int64), np.array(ni, dtype=np.int64), lost


# ---------------------------------------------------------------- 重みの写し方

def _shared_head_maps(old: dict, new: dict, am, card_dim: int) -> dict:
    """shared の頭（model.SharedCardHead）の部品ごとの (古い添字, 新しい添字)。"""
    to = np.asarray([r[:3] for r in old["action_table"]], dtype=np.int64)
    tn = np.asarray([r[:3] for r in new["action_table"]], dtype=np.int64)

    def parts(t):
        is_card = t[:, 2] >= 0
        types = sorted({(int(k), int(z)) for k, z in t[is_card, :2].tolist()})
        cpos = np.full(len(t), -1)
        cpos[is_card] = np.arange(int(is_card.sum()))
        opos = np.full(len(t), -1)
        opos[~is_card] = np.arange(int((~is_card).sum()))
        return types, cpos, opos

    ty_o, cpos_o, opos_o = parts(to)
    ty_n, cpos_n, opos_n = parts(tn)
    tpos = {t: i for i, t in enumerate(ty_n)}
    q = [(i, tpos[t]) for i, t in enumerate(ty_o) if t in tpos]
    q_o = np.array([i * card_dim + d for i, _ in q for d in range(card_dim)], dtype=np.int64)
    q_n = np.array([j * card_dim + d for _, j in q for d in range(card_dim)], dtype=np.int64)
    cn = {c: i for i, c in enumerate(new["cards"]) if c}
    emb = [(0, 0)] + [(i, cn[c]) for i, c in enumerate(old["cards"]) if c and c in cn]  # ID 0 は「なし」
    ao, an = am
    cb = [(cpos_o[a], cpos_n[b]) for a, b in zip(ao, an) if cpos_o[a] >= 0 and cpos_n[b] >= 0]
    ot = [(opos_o[a], opos_n[b]) for a, b in zip(ao, an) if opos_o[a] >= 0]
    if any(opos_n[b] < 0 for a, b in zip(ao, an) if opos_o[a] >= 0):
        raise ValueError("カードに結び付かない行動がカードの行動に写った（行動の表の名前が合わない）")
    # カードの行動 → カードに結び付かない行動（PR #30: Levia の許可の選択の行は以前カード ID の欄にモードの番号を入れていた）。
    # 古い logit = q_t(h)·emb[c] + card_bias = h·(W_t^T emb[c]) + (b_t·emb[c] + card_bias) なので other の行に畳み込めば同じ関数
    tix = {t: i for i, t in enumerate(ty_o)}
    fold = [(tix[(int(to[a, 0]), int(to[a, 1]))], int(to[a, 2]), int(cpos_o[a]), int(opos_n[b]))
            for a, b in zip(ao, an) if cpos_o[a] >= 0 and cpos_n[b] < 0]
    arr = lambda xs, k: np.array([x[k] for x in xs], dtype=np.int64)  # noqa: E731
    return dict(q=(q_o, q_n), emb=(arr(emb, 0), arr(emb, 1)), card_bias=(arr(cb, 0), arr(cb, 1)), other=(arr(ot, 0), arr(ot, 1)),
                fold=fold)


def param_specs(cfg: dict, old: dict, new: dict) -> tuple[dict, dict]:
    """パラメーターの名前 → {0: (古い行, 新しい行), 1: (古い列, 新しい列), "cols_from": 列の係数の比を掛けるか}。
    書いていない次元は同じ大きさのまま。2 つめの戻り値は記録（写した数・写せなかったもの）。"""
    if cfg.get("attn") is not None:
        raise ValueError("attention の枝（card_segments）のある型は写せない（カードのトークンの区間が変わるため）")
    ii_o, ii_n, lost_in = input_map(old, new)
    am_o, am_n, lost_act = action_map(old, new)
    po = ii_o < old["obs_dim"]
    pi_in = (ii_o[po], ii_n[po])
    v_in = (ii_o, ii_n)
    depth = int(cfg.get("depth") or 0)
    head = cfg.get("head") or "linear"
    specs: dict = {}

    def add(name, dim, m):
        specs.setdefault(name, {})[dim] = m

    add("pi.0.weight", 1, pi_in)
    add("v.0.weight", 1, v_in)
    last = f"pi.{2 * depth}"
    if head == "linear":
        add(f"{last}.weight", 0, (am_o, am_n))
        add(f"{last}.bias", 0, (am_o, am_n))
    elif head == "shared":
        hm = _shared_head_maps(old, new, (am_o, am_n), int(cfg.get("card_dim") or 32))
        for nm in ("q.weight", "q.bias"):
            add(f"{last}.{nm}", 0, hm["q"])
        add(f"{last}.emb", 0, hm["emb"])
        add(f"{last}.card_bias", 0, hm["card_bias"])
        for nm in ("other.weight", "other.bias"):
            add(f"{last}.{nm}", 0, hm["other"])
        if hm["fold"]:
            specs["__fold__"] = (last, int(cfg.get("card_dim") or 32), hm["fold"])
    else:
        raise ValueError(f"頭の種類 {head}")
    rec = dict(inputs_moved=int(len(ii_o)), inputs_old=int(old["obs_dim"] + old["cobs_dim"]),
               inputs_new=int(new["obs_dim"] + new["cobs_dim"]), inputs_lost=[list(k) for k in lost_in],
               actions_moved=int(len(am_o)), actions_old=int(old["n_actions"]), actions_new=int(new["n_actions"]),
               actions_lost=int(lost_act))
    return specs, rec


def _move(old: torch.Tensor, shape, spec: dict | None, fill: float = 0.0, col_mul: torch.Tensor | None = None) -> torch.Tensor:
    """old の写した成分を shape のテンソルへ置く（残りは fill）。col_mul は写した列ごとに掛ける数（1 次元目の写し方の順）。"""
    if not spec:
        if tuple(old.shape) != tuple(shape):
            raise ValueError(f"形が変わるのに写し方が無い: {tuple(old.shape)} → {tuple(shape)}")
        return old.clone()
    out = torch.full(tuple(shape), float(fill), dtype=old.dtype)
    idx_o, idx_n = [], []
    for d in range(old.dim()):
        if d in spec:
            a, b = spec[d]
            idx_o.append(torch.as_tensor(a, dtype=torch.long))
            idx_n.append(torch.as_tensor(b, dtype=torch.long))
        else:
            if old.shape[d] != shape[d]:
                raise ValueError(f"{d} 次元目の大きさが変わるのに写し方が無い")
            idx_o.append(torch.arange(old.shape[d]))
            idx_n.append(torch.arange(shape[d]))
    if old.dim() == 1:
        out[idx_n[0]] = old[idx_o[0]]
    elif old.dim() == 2:
        sub = old[idx_o[0][:, None], idx_o[1][None, :]]
        if col_mul is not None:
            sub = sub * col_mul.to(sub.dtype)[None, :]
        out[idx_n[0][:, None], idx_n[1][None, :]] = sub
    else:
        raise ValueError("写せるのは 1・2 次元")
    return out


def _col_ratio(spec: dict | None, s_old: torch.Tensor, s_new: torch.Tensor):
    """列を写す重みの、列ごとの係数の比（古い scale / 新しい scale）。比がすべて 1 なら None。"""
    if not spec or 1 not in spec:
        return None
    a, b = spec[1]
    r = s_old[torch.as_tensor(a)] / s_new[torch.as_tensor(b)]
    return None if bool(torch.all(r == 1)) else r


def layout_scale(info: dict) -> torch.Tensor:
    """並びの各要素の係数 1/最大値（envs.obs_scale_vector と同じ）。"""
    return torch.tensor([1.0 / max(int(mx), 1) for lay in (info["obs_layout"], info["critic_layout"]) for _n, k, mx in lay
                         for _ in range(int(k))], dtype=torch.float32)


def new_config(cfg: dict, new: dict, scale) -> dict:
    out = dict(cfg)
    out.update(obs_dim=new["obs_dim"], cobs_dim=new["cobs_dim"], n_actions=new["n_actions"], obs_version=new["obs_version"],
               scale=list(scale))
    if new.get("card_view") is not None:
        out["card_view"] = list(new["card_view"])
    else:
        out.pop("card_view", None)
    if (cfg.get("head") or "linear") == "shared":
        out["action_table"] = [list(r) for r in new["action_table"]]
    return out


def _check_infos(cfg: dict, old: dict, new: dict):
    for k in ("obs_dim", "cobs_dim", "n_actions"):
        if int(cfg[k]) != int(old[k]):
            raise ValueError(f"チェックポイントの {k} {cfg[k]} が観測の版 {old['obs_version']} の並び（{old[k]}）と違う")
    if cfg.get("action_table") is not None:
        a = [list(r[:3]) for r in cfg["action_table"]]
        if a != [list(r[:3]) for r in old["action_table"]]:
            raise ValueError("チェックポイントの action_table が古い版の行動の表と違う")


def remap_net(cfg: dict, state: dict, old: dict | None = None, new: dict | None = None, check: bool = True, view=None):
    """(新しい net_config, 新しい state_dict, 記録)。old・new は並び（無ければチェックポイントの並び source_layout と、
    今のエンジンのビュー view（None で全カード）の並び）。"""
    old = old if old is not None else source_layout(cfg)
    new = new if new is not None else current_layout(view)
    _check_infos(cfg, old, new)
    specs, rec = param_specs(cfg, old, new)
    s_old = state["scale"].float()
    if cfg.get("scale") is not None:  # 次元ごとの係数（1/最大値。envs.obs_scale_vector と同じ）は新しい並びから
        s_new = layout_scale(new)
        ncfg = new_config(cfg, new, s_new.tolist())
    else:  # 一律の係数（obs_scale）で学習した型はそのまま一律
        s_new = torch.full((new["obs_dim"] + new["cobs_dim"],), float(cfg.get("obs_scale", 0.125)))
        ncfg = {**new_config(cfg, new, []), "scale": None}
    shapes = {k: tuple(v.shape) for k, v in net_from_config(ncfg).state_dict().items()}
    out = {}
    for k, v in state.items():
        if k == "scale":
            out[k] = s_new.clone()
            continue
        if k not in shapes:
            raise ValueError(f"写した型に無い重み: {k}")
        out[k] = _move(v, shapes[k], specs.get(k), 0.0, _col_ratio(specs.get(k), s_old, s_new))
    if "__fold__" in specs:
        _fold_card_rows(state, out, *specs["__fold__"])
    missing = set(shapes) - set(out)
    if missing:
        raise ValueError(f"元の型に無い重み: {sorted(missing)}")
    cm = _col_ratio(specs["v.0.weight"], s_old, s_new)  # 価値の入力 = 全要素
    rec["inputs_rescaled"] = 0 if cm is None else int((cm != 1).sum())
    if check:
        dl, dv = max_diff(cfg, state, ncfg, out, old, new)
        if not (dl < TOL and dv < TOL):
            raise RuntimeError(f"写す前後で出力が違う（無作為の入力）: logit の差 {dl:.2e}、価値の差 {dv:.2e}")
        rec.update(logit_diff=dl, value_diff=dv)
    return ncfg, out, rec


def _fold_card_rows(state: dict, out: dict, last: str, card_dim: int, fold: list) -> None:
    """shared の頭で、古いカードの行動の行を新しい other の行へ畳み込む（同じ関数になる）。"""
    W, b = state[f"{last}.q.weight"].float(), state[f"{last}.q.bias"].float()
    E, cb = state[f"{last}.emb"].float(), state[f"{last}.card_bias"].float()
    ow, ob = out[f"{last}.other.weight"], out[f"{last}.other.bias"]
    for t, c, cpos, j in fold:
        e = E[c]
        Wt, bt = W[t * card_dim:(t + 1) * card_dim], b[t * card_dim:(t + 1) * card_dim]
        ow[j] = (Wt.t() @ e).to(ow.dtype)
        ob[j] = (bt @ e + cb[cpos]).to(ob.dtype)


def remap_opt(opt: dict, cfg: dict, ncfg: dict, specs: dict, s_old, s_new) -> dict:
    """Adam の状態を写す。写した成分は引き継ぎ（係数の比 r を掛けた列は勾配が 1/r 倍なので exp_avg は 1/r、exp_avg_sq は 1/r² 倍）、
    新しい成分は exp_avg 0・exp_avg_sq は元のテンソルの平均。"""
    names = [n for n, _ in net_from_config(cfg).named_parameters()]
    new_params = dict(net_from_config(ncfg).named_parameters())
    groups = opt["param_groups"]
    if len(groups) != 1 or list(groups[0]["params"]) != list(range(len(names))):
        raise ValueError("最適化の状態の形が想定と違う（パラメーターの組は 1 つ、並びはネットの順）")
    if list(new_params) != names:
        raise ValueError("写した型のパラメーターの並びが元と違う")
    state = {}
    for j, name in enumerate(names):
        if j not in opt["state"]:
            continue
        sp = specs.get(name)
        cm = _col_ratio(sp, s_old, s_new)
        st = {}
        for k, v in opt["state"][j].items():
            if torch.is_tensor(v) and v.dim() > 0:
                fill = float(v.float().mean()) if k == "exp_avg_sq" else 0.0
                mul = None if cm is None else (1.0 / cm if k == "exp_avg" else 1.0 / cm**2 if k == "exp_avg_sq" else None)
                st[k] = _move(v, tuple(new_params[name].shape), sp, fill, mul)
            else:
                st[k] = copy.deepcopy(v)
        state[j] = st
    return {"state": state, "param_groups": copy.deepcopy(groups)}


def needs_remap(cfg: dict, view=None) -> bool:
    """チェックポイントの観測の版・カードのビュー・次元・行動数が、今のエンジンのビュー view（名前の列。None で全カード）と
    違うか（gravy の型だけ。obs_version の無い型は写さない）。版が同じでビューの無い net_config は全カードのビューとみなす。"""
    if cfg.get("obs_version") is None:
        return False
    from .envs import _import_gravy_py, view_info

    g = _import_gravy_py()
    if int(cfg["obs_version"]) != int(g.GRAVY_OBS_VERSION):
        return True
    try:
        src = _canon_view(cfg.get("card_view"))
    except ValueError:  # 今のカード表に無いカードを含むビュー（カードを表から消した）。写して落とす
        return True
    if src != _canon_view(view):
        return True
    info = view_info(view)
    return any(int(cfg.get(k) or -1) != int(info[k]) for k in ("obs_dim", "cobs_dim", "n_actions"))


def remap_ckpt(ck: dict, old: dict | None = None, new: dict | None = None, view=None) -> dict:
    """チェックポイント全体（model・net_config・opt・league）を写す。env_state は None（再開は --fresh-env）。
    写す先は今のエンジンのビュー view（名前の列。None で全カード）。"""
    cfg = ck["net_config"]
    old = old if old is not None else source_layout(cfg)
    new = new if new is not None else current_layout(view)
    ncfg, state, rec = remap_net(cfg, ck["model"], old, new)
    specs, _ = param_specs(cfg, old, new)
    out = dict(ck)
    out["model"] = state
    out["net_config"] = ncfg
    if ck.get("opt") is not None:
        out["opt"] = remap_opt(ck["opt"], cfg, ncfg, specs, ck["model"]["scale"].float(), state["scale"].float())
    lg = ck.get("league")
    if lg is not None and lg.get("pool"):
        lg = dict(lg)
        lg["pool"] = [{**e, "state": remap_net(cfg, e["state"], old, new, check=False)[1]} for e in lg["pool"]]
        out["league"] = lg
    out["env_state"] = None
    rec.update(iter=int(ck.get("iter", 0)), obs_version=[cfg.get("obs_version"), ncfg["obs_version"]],
               obs_dim=[cfg["obs_dim"], ncfg["obs_dim"]], cobs_dim=[cfg["cobs_dim"], ncfg["cobs_dim"]],
               n_actions=[cfg["n_actions"], ncfg["n_actions"]], old_layout_commit=old.get("commit"),
               card_view=[len(cfg.get("card_view") or []) or None, len(ncfg.get("card_view") or []) or None])
    out["remap"] = list(ck.get("remap") or []) + [rec]
    return out


# ---------------------------------------------------------------- 確かめ

def to_new_inputs(x_old: torch.Tensor, old: dict, new: dict) -> torch.Tensor:
    """古い並びの入力（観測＋critic の追加。(B, 古い次元)）を、写せる要素だけ新しい並びに置いたもの（残りは 0）。"""
    a, b, _ = input_map(old, new)
    out = x_old.new_zeros(x_old.shape[0], new["obs_dim"] + new["cobs_dim"])
    out[:, torch.as_tensor(b)] = x_old[:, torch.as_tensor(a)]
    return out


@torch.no_grad()
def compare(cfg, state, ncfg, nstate, old, new, xo: torch.Tensor, xn: torch.Tensor, mask: torch.Tensor | None = None) -> dict:
    """古いネット（古い並びの入力 xo）と写したネット（新しい並びの入力 xn）の、写した行動の logit と価値の差。
    mask（古い行動番号の合法手）があれば合法手だけで比べる。差は「出力の大きさ + 1」で割った割合と絶対値の両方。"""
    net_o, net_n = net_from_config(cfg), net_from_config(ncfg)
    net_o.load_state_dict(state)
    net_n.load_state_dict(nstate)
    net_o.eval()
    net_n.eval()
    ao, an, _ = action_map(old, new)
    ao, an = torch.as_tensor(ao), torch.as_tensor(an)
    do, dn = old["obs_dim"], new["obs_dim"]
    lo = net_o.logits(xo[:, :do], torch.ones(xo.shape[0], old["n_actions"], dtype=torch.uint8))[:, ao]
    ln = net_n.logits(xn[:, :dn], torch.ones(xn.shape[0], new["n_actions"], dtype=torch.uint8))[:, an]
    vo = net_o.value(xo[:, :do], xo[:, do:])
    vn = net_n.value(xn[:, :dn], xn[:, dn:])
    if mask is not None:
        m = mask[:, ao].bool()
        dl_abs = ((lo - ln).abs() * m).max()
        ref = (lo.abs() * m).max()
    else:
        dl_abs = (lo - ln).abs().max()
        ref = lo.abs().max()
    dv_abs = (vo - vn).abs().max()
    return dict(logit_diff=float(dl_abs / (1 + ref)), value_diff=float(dv_abs / (1 + vo.abs().max())),
                logit_abs=float(dl_abs), value_abs=float(dv_abs), n=int(xo.shape[0]))


def max_diff(cfg, state, ncfg, nstate, old, new, n: int = 256, seed: int = 0) -> tuple[float, float]:
    """無作為の入力（古い並びで各要素 0..最大値。半分は疎。写せない要素は 0）での差（surgery.max_diff と同じ割合）。"""
    g = torch.Generator().manual_seed(seed)
    hi = torch.tensor([max(int(mx), 1) for lay in (old["obs_layout"], old["critic_layout"]) for _n, k, mx in lay
                       for _ in range(int(k))], dtype=torch.float32)
    x = (torch.rand(n, hi.numel(), generator=g) * (hi + 1)).floor().clamp(max=255)
    x[n // 2:] *= (torch.rand(n - n // 2, hi.numel(), generator=g) < 0.1)
    # 写せない古い要素（新しいビューに無いカードの区間の要素）は 0: そのカードは新しいビューの対局に現れない（現れるデッキは
    # VecEnv が拒否する）ので、その入力で同じ出力になることだけを確かめる
    a, _, _ = input_map(old, new)
    lost = np.ones(hi.numel(), dtype=bool)
    lost[a] = False
    x[:, torch.as_tensor(lost)] = 0
    x = x.to(torch.uint8)
    r = compare(cfg, state, ncfg, nstate, old, new, x, to_new_inputs(x, old, new))
    return r["logit_diff"], r["value_diff"]


def _unpack(m: np.ndarray, n: int) -> np.ndarray:
    return np.unpackbits(m, axis=-1)[..., :n]


def verify_on_engine(src: str, old_pyenv: str | None = None, deck: str = DEFAULT_DECK, envs: int = 32, steps: int = 64, seed: int = 7,
                     policy: bool = True, workdir: str | None = None, view=None) -> dict:
    """古いエンジン（old_pyenv の gravy_py。None なら今のエンジンをチェックポイントのビューで）と今のエンジン（ビュー view。None で
    全カード）で、同じ seed・同じデッキ・同じ手順で局面を進め（手は古い側で選ぶ。policy なら src の方策の確率どおり、そうでなければ
    合法手から一様。今の側へは行動の名前で写した番号を打つ）、同じ局面で写す前と後のネットの出力を比べる。
    局面が同じことも確かめる（写せる観測の要素が全部一致し、合法手の集合が行動の名前で一致する）。"""
    ck = torch.load(src, map_location="cpu", weights_only=False)
    cfg = ck["net_config"]
    old = source_layout(cfg)
    new = current_layout(view)
    ncfg, nstate, _ = remap_net(cfg, ck["model"], old, new)
    from .engine_probe import run_probe

    same_version = old_pyenv is None
    old_pyenv = old_pyenv or os.path.join(ROOT, "pyenv")
    with tempfile.TemporaryDirectory(dir=workdir) as d:
        po, pn, pt = os.path.join(d, "old.npz"), os.path.join(d, "new.npz"), os.path.join(d, "acts.npz")
        vo, vn = os.path.join(d, "vo.json"), os.path.join(d, "vn.json")
        args = ["rollout", "--deck", os.path.abspath(deck), "--envs", str(envs), "--steps", str(steps), "--seed", str(seed)]
        ov = []
        if old.get("card_view") is not None and (same_version or cfg.get("card_view") is not None):
            json.dump(old["card_view"], open(vo, "w"))
            ov = ["--view", vo]
        run_probe(args + ["--pyenv", old_pyenv, "--out", po] + ov + (["--policy", os.path.abspath(src)] if policy else []))
        json.dump(new["card_view"], open(vn, "w"))
        # 古い側の手（古い番号）を行動の名前で今の番号へ
        ao_, an_, _ = action_map(old, new)
        tr = np.full(old["n_actions"], -1, dtype=np.int64)
        tr[ao_] = an_
        acts = tr[np.load(po)["actions"]]
        if (acts < 0).any():
            raise RuntimeError("古い側の手に今のビューで写せない行動がある（デッキのカードがビューに無い）")
        np.savez(pt, actions=acts)
        run_probe(args + ["--pyenv", os.path.join(ROOT, "pyenv"), "--actions", pt, "--out", pn, "--view", vn])
        ro, rn = dict(np.load(po)), dict(np.load(pn))
    T, E = ro["actions"].shape
    oo = ro["obs"].reshape(T * E, -1)
    co = ro["cobs"].reshape(T * E, -1)
    on = rn["obs"].reshape(T * E, -1)
    cn = rn["cobs"].reshape(T * E, -1)
    mo = _unpack(ro["mask"], old["n_actions"]).reshape(T * E, -1)
    mn = _unpack(rn["mask"], new["n_actions"]).reshape(T * E, -1)
    xo = torch.from_numpy(np.concatenate([oo, co], axis=1))
    xn = torch.from_numpy(np.concatenate([on, cn], axis=1))
    ia, ib, _ = input_map(old, new)
    ao, an, _ = action_map(old, new)
    same_obs = (xo[:, ia] == xn[:, ib]).all(1).numpy()
    unmapped_new = np.ones(new["n_actions"], dtype=bool)
    unmapped_new[an] = False
    same_mask = (mo[:, ao] == mn[:, an]).all(1) & (mo.sum(1) == mo[:, ao].sum(1)) & (mn[:, unmapped_new].sum(1) == 0)
    ok = same_obs & same_mask
    # 写していない新しい要素で 0 でないもの（新しい列は 0 なので出力には効かない。参考に数える）
    nz_new = int((xn.numpy()[:, np.setdiff1d(np.arange(xn.shape[1]), ib)] != 0).any(1).sum())
    idx = torch.from_numpy(np.flatnonzero(ok))
    r = compare(cfg, ck["model"], ncfg, nstate, old, new, xo[idx], xn[idx], torch.from_numpy(mo)[idx]) if len(idx) else {}
    return dict(positions=int(T * E), same=int(ok.sum()), obs_mismatch=int((~same_obs).sum()), mask_mismatch=int((~same_mask).sum()),
                new_elements_nonzero=nz_new, legal_mean=float(mo[ok].sum(1).mean()) if ok.any() else 0.0, **r)


# ---------------------------------------------------------------- 古いエンジンの用意

def prepare_old_engine(worktree: str, commit: str, jobs: int = 3) -> str:
    """worktree に commit のリポジトリを置いて pyenv をビルドし、pyenv のディレクトリを返す（終わったら remove_worktree で消す）。"""
    if not os.path.exists(worktree):
        subprocess.run(["git", "-C", ROOT, "worktree", "add", "--detach", worktree, commit], check=True, capture_output=True)
    env = dict(os.environ, CARGO_BUILD_JOBS=str(jobs))
    subprocess.run([sys.executable, "-I", os.path.join(worktree, "pyenv", "build.py")], check=True, env=env, cwd=worktree)
    return os.path.join(worktree, "pyenv")


def remove_worktree(worktree: str):
    subprocess.run(["git", "-C", ROOT, "worktree", "remove", "--force", worktree], check=False, capture_output=True)


def add_view_args(ap):
    ap.add_argument("--view-decks", nargs="+", default=None,
                    help="写す先のカードのビュー: このデッキ JSON（かディレクトリの *.json）の全カード＋トークン（無ければ全カード）")
    ap.add_argument("--view-json", default=None, help="写す先のカードのビュー: カードの名前の JSON の列のファイル")


def view_from_args(a):
    if a.view_json:
        with open(a.view_json, encoding="utf-8") as f:
            return json.load(f)
    if a.view_decks:
        from .envs import deck_files_card_names

        return sorted(deck_files_card_names(a.view_decks))
    return None


def main(argv=None):
    argv = list(sys.argv[1:] if argv is None else argv)
    if argv and argv[0] == "verify":
        ap = argparse.ArgumentParser(prog="train.remap verify", description="古いエンジンと今のエンジンの同じ局面で、写す前後の出力を比べる")
        ap.add_argument("src")
        ap.add_argument("--old-pyenv", default=None, help="古いエンジンの pyenv（gravy_py.so のあるディレクトリ）。観測の版が今と同じ"
                        "チェックポイント（ビューだけ違う）なら省略して今のエンジンで")
        add_view_args(ap)
        ap.add_argument("--deck", default=DEFAULT_DECK)
        ap.add_argument("--envs", type=int, default=32)
        ap.add_argument("--steps", type=int, default=64)
        ap.add_argument("--seed", type=int, default=7)
        ap.add_argument("--random-actions", action="store_true", help="手を方策でなく合法手から一様に選ぶ")
        a = ap.parse_args(argv[1:])
        r = verify_on_engine(a.src, a.old_pyenv, a.deck, a.envs, a.steps, a.seed, policy=not a.random_actions, view=view_from_args(a))
        print(json.dumps(r, ensure_ascii=False))
        ok = r["same"] > 0 and r["logit_diff"] < TOL and r["value_diff"] < TOL
        print(f"局面 {r['positions']}（同じ局面 {r['same']}）: logit の差 {r.get('logit_diff', float('nan')):.2e}・"
              f"価値の差 {r.get('value_diff', float('nan')):.2e} → {'合格' if ok else '不合格'}")
        return r
    if argv and argv[0] == "dump-layout":
        ap = argparse.ArgumentParser(prog="train.remap dump-layout", description="古いエンジンの観測の並びを data/obs_layouts/ に書く")
        ap.add_argument("--worktree", required=True, help="古いエンジンのリポジトリ（無ければ --commit で git worktree add する）")
        ap.add_argument("--commit", default=None)
        ap.add_argument("--keep", action="store_true", help="終わっても worktree を消さない")
        a = ap.parse_args(argv[1:])
        commit = a.commit or subprocess.run(["git", "-C", a.worktree, "rev-parse", "--short", "HEAD"], check=True,
                                            capture_output=True, text=True).stdout.strip()
        pyenv = prepare_old_engine(a.worktree, commit)
        tmp = os.path.join(tempfile.mkdtemp(), "layout.json")
        from .engine_probe import run_probe

        run_probe(["layout", "--pyenv", pyenv, "--engine", os.path.join(a.worktree, "engine"), "--commit", commit, "--out", tmp])
        info = json.load(open(tmp, encoding="utf-8"))
        dst = os.path.join(LAYOUT_DIR, f"v{info['obs_version']}.json")
        os.makedirs(LAYOUT_DIR, exist_ok=True)
        os.replace(tmp, dst)
        if not a.keep:
            remove_worktree(a.worktree)
        print(dst)
        return dst
    ap = argparse.ArgumentParser(description="古い観測の版・別のカードのビューのチェックポイントを今のエンジン（のビュー）へ名前で写す")
    ap.add_argument("src")
    ap.add_argument("dst")
    add_view_args(ap)
    a = ap.parse_args(argv)
    view = view_from_args(a)
    ck = torch.load(a.src, map_location="cpu", weights_only=False)
    if not needs_remap(ck["net_config"], view):
        raise SystemExit("今のエンジン（のビュー）と同じ観測・行動の型なので写す必要がない")
    out = remap_ckpt(ck, view=view)
    torch.save(out, a.dst)
    r = out["remap"][-1]
    print(f"{a.src} → {a.dst}: 観測の版 {r['obs_version'][0]} → {r['obs_version'][1]}、入力 {r['inputs_moved']}/{r['inputs_old']} 要素"
          f"（新しい並び {r['inputs_new']}）、行動 {r['actions_moved']}/{r['actions_old']}（新しい表 {r['actions_new']}）を写した。"
          f"出力の差 logit {r['logit_diff']:.1e} / 価値 {r['value_diff']:.1e}。再開は --fresh-env で")
    return out


if __name__ == "__main__":
    main()
