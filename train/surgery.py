"""学習済みのチェックポイントを、関数を変えずに大きい型へ作り替える（作り替えた直後の方策・価値は元と同じ。そこから続きを学習する）。

    python3 -m train.surgery SRC.pt DST.pt --width 1024                    # 幅を広げる
    python3 -m train.surgery SRC.pt DST.pt --res-blocks 2                  # 残差 + LayerNorm のブロックを足す
    python3 -m train.surgery SRC.pt DST.pt --attn-dim 64                   # カードのトークンの attention の枝を足す（gravy）
    python3 -m train.surgery SRC.pt DST.pt --redo                          # 働いていないユニットを作り直す（型は同じ）
    python3 -m train.run --out runs/x --resume DST.pt --fresh-env ...      # 続きを学習（型はチェックポイントのものが使われる）

やり方:
- 元の重みは同じ名前の所へそのまま写す。幅を広げた層は、元の重みを左上に置き、「元のユニットが新しいユニットを読む」重みを 0 にする
  （新しいユニットは無作為の重みで入力を読むが、元のユニットと出力には最初は届かない）。
- 足した部品（model.ResBlock・model.CardAttention）は出力に 0 で始まるスカラーを掛けるので、足した直後は何も変えない。
- 働いていないユニットの作り直し（--redo）: チェックポイントの方策で対局を少し進めて局面を集め、そのどれでも出力が 0 の隠れユニットについて、
  入ってくる重みを初期値に戻し、出ていく重みを 0 にする（集めた局面では出力は変わらない。そのユニットは勾配が届かず学習できなく
  なっていたので、使える状態に戻す）。判定に使わなかった局面（同じ対局をさらに進めたもの）で方策の KL と価値の差を測って記録し、
  大きければ止める（判定の局面に偏りがあると、よそで働いていたユニットまで作り直してしまうため）。他の変更と一緒に指定したら、作り直しが先。
- 最適化（Adam）の状態は、元のパラメーターの分を引き継ぐ（広げた層は左上に置く）。同じテンソルの中の新しい成分（広げた分・作り直した分）は、
  勾配の平均を 0、勾配の 2 乗の平均を「そのテンソルの元の成分の平均」にする（0 にすると、ステップ数が大きく偏りの補正が効かないので、
  最初の数百回の更新が他の成分の数倍の大きさになる）。新しいテンソル（足した部品）は空から（ふつうの Adam の始まり方）。
- league の過去の重みも同じ型へ写す（新しい部分は 0）。対局の途中の状態・乱数・反復の番号はそのまま。
- 最後に、無作為の入力で元と新しいネットの出力が同じことを確かめる（違えば止まる）。
"""
from __future__ import annotations

import argparse
import copy

import torch

from .model import net_from_config

# 作り替えの前後の出力の差の許容（出力の大きさに対する割合。float32 の丸めと、行列の大きさで変わる足し算の順の分）
TOL = 1e-4


def _embed(old: torch.Tensor, new: torch.Tensor, zero_new_rows: bool) -> torch.Tensor:
    """old を new の左上（先頭）に置いた、new と同じ形のテンソル。
    2 次元（重み）: 右上（元の出力 × 新しい入力）は 0。下の行（新しい出力）は new のまま（zero_new_rows なら 0）。
    1 次元（バイアス）: 後ろ（新しい出力）は new のまま（zero_new_rows なら 0）。"""
    if old.shape == new.shape:
        return old.clone()
    if old.dim() != new.dim() or any(o > n for o, n in zip(old.shape, new.shape)):
        raise ValueError(f"形が合わない（小さくはできない）: {tuple(old.shape)} → {tuple(new.shape)}")
    out = torch.zeros_like(new) if zero_new_rows else new.clone()
    if old.dim() == 2:
        o, i = old.shape
        out[:o, :] = 0
        out[:o, :i] = old
    elif old.dim() == 1:
        out[: old.shape[0]] = old
    else:
        raise ValueError(f"広げられるのは重み（2 次元）とバイアス（1 次元）だけ: {tuple(old.shape)}")
    return out


def convert_state(old_state: dict, new_net: torch.nn.Module, zero_new: bool = False) -> dict:
    """old_state（元の型の state_dict）を new_net の型へ写した state_dict。new_net の今の値（作りたての初期値）が新しい部分の値になる。
    zero_new なら、広げた層の新しいユニットの重みも 0 にする（league の過去の重み用。関数は同じ）。"""
    new_state = {k: v.clone() for k, v in new_net.state_dict().items()}
    missing = [k for k in old_state if k not in new_state]
    if missing:
        raise ValueError(f"新しい型に無い重みがある: {missing}")
    for k, v in old_state.items():
        new_state[k] = _embed(v, new_state[k], zero_new)
    return new_state


def convert_opt(old_opt: dict, old_net: torch.nn.Module, new_net: torch.nn.Module) -> dict:
    """Adam の状態を新しい型のパラメーターの並びへ写す。元にあるパラメーターは状態（step・exp_avg・exp_avg_sq）を引き継ぎ
    （広げた層は左上に置いて残りは 0）、新しいパラメーターは状態なし（最初の更新で作られる）。"""
    old_names = [n for n, _ in old_net.named_parameters()]
    new_params = list(new_net.named_parameters())
    old_idx = {n: i for i, n in enumerate(old_names)}
    groups = old_opt["param_groups"]
    if len(groups) != 1 or list(groups[0]["params"]) != list(range(len(old_names))):
        raise ValueError("最適化の状態の形が想定と違う（パラメーターの組は 1 つ、並びはネットの順）")
    state = {}
    for j, (name, p) in enumerate(new_params):
        if name not in old_idx or old_idx[name] not in old_opt["state"]:
            continue
        st = old_opt["state"][old_idx[name]]
        out = {}
        for k, v in st.items():
            if torch.is_tensor(v) and v.dim() > 0:
                # 広げた分: 勾配の平均（exp_avg）は 0、勾配の 2 乗の平均（exp_avg_sq）は元の成分の平均
                fill = float(v.mean()) if (k == "exp_avg_sq" and v.shape != p.shape) else 0.0
                out[k] = _embed(v, torch.full_like(p, fill), False)
                if v.dim() == 2 and v.shape != p.shape:
                    out[k][: v.shape[0], v.shape[1]:] = fill  # _embed は右上を 0 にするので埋め直す
            else:
                out[k] = copy.deepcopy(v)
        state[j] = out
    g = {k: copy.deepcopy(v) for k, v in groups[0].items() if k != "params"}
    g["params"] = list(range(len(new_params)))
    return {"state": state, "param_groups": [g]}


@torch.no_grad()
def max_diff(old_net, new_net, n: int = 256, seed: int = 0) -> tuple[float, float]:
    """無作為の入力（各次元 0..その次元の最大値の目安）での、logit（塞ぐ前）と価値（tanh の前）の差の最大（出力の大きさ + 1 で割った割合）。"""
    g = torch.Generator().manual_seed(seed)
    hi = (1.0 / old_net.scale.clamp_min(1e-6)).round().clamp(1, 255)
    x = (torch.rand(n, hi.numel(), generator=g) * (hi + 1)).floor().clamp(max=255)
    # 実際の観測は疎（ほとんど 0）なので、半分の次元を 0 にした入力も混ぜる
    x[n // 2:] *= (torch.rand(n - n // 2, hi.numel(), generator=g) < 0.1)
    x = x * old_net.scale
    xo = x[:, : old_net.obs_dim]
    old_net.eval()
    new_net.eval()
    lo, ln = old_net._pi_forward(xo).float(), new_net._pi_forward(xo).float()
    vo, vn = old_net._v_forward(x).float(), new_net._v_forward(x).float()
    dl = (lo - ln).abs().max() / (1.0 + lo.abs().max())
    dv = (vo - vn).abs().max() / (1.0 + vo.abs().max())
    return float(dl), float(dv)


def _hidden_layers(seq):
    """Sequential（Linear, ReLU, …, 頭）の隠れ層ごとの (入ってくる Linear, 出ていく側のモジュール)。"""
    mods = list(seq)
    out = []
    for i, m in enumerate(mods[:-1]):
        if isinstance(m, torch.nn.ReLU):
            out.append((mods[i - 1], mods[i + 1]))
    return out


@torch.no_grad()
def alive_units(net, obs: torch.Tensor, cobs: torch.Tensor, chunk: int = 8192) -> dict:
    """各隠れ層（ReLU の出力）のユニットが、与えた局面のどれかで正の値を出すか。{"pi": [bool (幅,) …], "v": […]}。"""
    net.eval()
    res = {"pi": None, "v": None}
    for i in range(0, obs.shape[0], chunk):
        o, c = obs[i : i + chunk], cobs[i : i + chunk]
        xv = torch.cat([o, c], dim=-1).float() * net.scale
        for key, seq, x in (("pi", net.pi, xv[:, : net.obs_dim]), ("v", net.v, xv)):
            cur, h = [], x
            for m in list(seq)[:-1]:
                h = m(h)
                if isinstance(m, torch.nn.ReLU):
                    cur.append((h > 0).any(0))
            res[key] = cur if res[key] is None else [a | b for a, b in zip(res[key], cur)]
    return res


# 作り直しの確かめ: 判定に使わなかった局面での、方策の KL（平均）と価値（tanh の後）の差（最大）の上限
REDO_MAX_KL = 1e-3
REDO_MAX_DV = 0.05


@torch.no_grad()
def compare_on(old_net, new_net, obs: torch.Tensor, cobs: torch.Tensor, mask: torch.Tensor, chunk: int = 8192) -> dict:
    """局面ごとの方策の KL(元 || 新) の平均・最大と、価値の差の最大。"""
    kls, dvs = [], []
    for i in range(0, obs.shape[0], chunk):
        o, c, m = obs[i : i + chunk], cobs[i : i + chunk], mask[i : i + chunk]
        lo, ln = old_net.logits(o, m), new_net.logits(o, m)
        po = torch.softmax(lo, -1)
        kls.append((po * (torch.log_softmax(lo, -1) - torch.log_softmax(ln, -1))).sum(-1))
        dvs.append((old_net.value(o, c) - new_net.value(o, c)).abs())
    kl, dv = torch.cat(kls), torch.cat(dvs)
    return dict(kl_mean=float(kl.mean()), kl_max=float(kl.max()), dv_max=float(dv.max()), n=int(kl.numel()))


def redo(ck: dict, obs: torch.Tensor, cobs: torch.Tensor, seed: int = 0, val=None) -> dict:
    """働いていないユニット（obs・cobs のどの局面でも出力が 0）を作り直したチェックポイント（dict）を返す。型は変えない。
    入ってくる重みは作りたてと同じ分布（直交、gain √2）・バイアス 0、出ていく重みは 0。与えた局面では出力は変わらない。
    val = (obs, cobs, mask) を渡すと、その局面（判定に使っていないもの）で方策の KL と価値の差を測って記録し、上限を超えたら止める。"""
    cfg = ck["net_config"]
    if cfg.get("res_blocks") or cfg.get("v_res_blocks") or cfg.get("attn") is not None:
        raise ValueError("作り直しは、部品を足す前の型にだけ使える（--redo と他の変更を一緒に指定すれば、作り直しが先になる）")
    net = net_from_config(cfg)
    net.load_state_dict(ck["model"])
    old = copy.deepcopy(net)
    alive = alive_units(net, obs, cobs)
    g = torch.Generator().manual_seed(seed)
    names = {id(p): n for n, p in net.named_parameters()}
    reset = {}  # パラメーターの名前 → 作り直した成分（True）のマスク
    counts = {}
    with torch.no_grad():
        for key, seq in (("pi", net.pi), ("v", net.v)):
            counts[key] = []
            for (lin, nxt), al in zip(_hidden_layers(seq), alive[key]):
                dead = ~al
                counts[key].append([int(dead.sum()), int(dead.numel())])
                if not dead.any():
                    continue
                fresh = torch.empty_like(lin.weight)
                torch.nn.init.orthogonal_(fresh, gain=2**0.5, generator=g)
                lin.weight[dead] = fresh[dead]
                lin.bias[dead] = 0
                rows = dead[:, None].expand_as(lin.weight)
                reset[names[id(lin.weight)]] = reset.get(names[id(lin.weight)], torch.zeros_like(rows)) | rows
                reset[names[id(lin.bias)]] = dead.clone()
                # 出ていく重み: 次の Linear（共有の頭なら、その中で隠れ状態を読む Linear 全部）の、そのユニットの列
                outs = [nxt] if isinstance(nxt, torch.nn.Linear) else [m for m in nxt.modules() if isinstance(m, torch.nn.Linear)]
                for m in outs:
                    m.weight[:, dead] = 0
                    cols = dead[None, :].expand_as(m.weight)
                    reset[names[id(m.weight)]] = reset.get(names[id(m.weight)], torch.zeros_like(cols)) | cols
    xo, xc = obs[:4096], cobs[:4096]
    with torch.no_grad():
        x = torch.cat([xo, xc], dim=-1).float() * net.scale
        lo, ln = old._pi_forward(x[:, : net.obs_dim]).float(), net._pi_forward(x[:, : net.obs_dim]).float()
        vo, vn = old._v_forward(x).float(), net._v_forward(x).float()
        dl = float((lo - ln).abs().max() / (1.0 + lo.abs().max()))
        dv = float((vo - vn).abs().max() / (1.0 + vo.abs().max()))
    if not (dl < TOL and dv < TOL):
        raise RuntimeError(f"作り直しの前後で出力が違う: logit の差 {dl:.2e}、価値の差 {dv:.2e}")
    check = None
    if val is not None:
        check = compare_on(old, net, *val)
        if check["kl_mean"] > REDO_MAX_KL or check["dv_max"] > REDO_MAX_DV:
            raise RuntimeError(f"作り直しで、判定に使わなかった局面の出力が変わりすぎる（KL の平均 {check['kl_mean']:.2e}、"
                               f"価値の差の最大 {check['dv_max']:.3f}）。局面の集め方を見直す（局の後半の局面も入れる）")
    out = dict(ck)
    out["model"] = net.state_dict()
    if ck.get("opt") is not None:
        opt = copy.deepcopy(ck["opt"])
        for j, (name, _p) in enumerate(net.named_parameters()):
            if name in reset and j in opt["state"]:
                st, m = opt["state"][j], reset[name]
                if "exp_avg" in st:
                    st["exp_avg"][m] = 0
                if "exp_avg_sq" in st and (~m).any():
                    st["exp_avg_sq"][m] = float(st["exp_avg_sq"][~m].mean())
        out["opt"] = opt
    out["surgery"] = list(ck.get("surgery") or []) + [dict(
        iter=int(ck.get("iter", 0)), redo=counts, states=int(obs.shape[0]), logit_diff=dl, value_diff=dv, seed=seed, heldout=check)]
    return out


@torch.no_grad()
def sample_states(ck: dict, snapshots: int = 8, every: int = 8, threads: int = 4, fresh: int = 0):
    """チェックポイントの方策で対局を進めて局面を集める（作り直しの判定用）。チェックポイントが持っている対局の途中の状態から始め、
    every 手ごとに全局の観測を snapshots 回取る。fresh > 0 なら、途中の状態を使わずに全局を最初から始めて fresh 手進めてから集める
    （途中の状態はエンジンの版が違うと読めない。そのときは局の後半も入るよう every を大きくする）。
    戻り値は (obs, cobs, mask) の u8 のテンソル（局面は取った順に並ぶ）。"""
    import argparse as _ap

    import numpy as np

    from .envs import cap_kwargs, make_env
    from .model import Agent

    a = ck.get("args") or {}
    kind = a.get("env", "toy")
    env = make_env(kind, int(a.get("envs", 256)), threads, int(a.get("seed", 0)) + 77_777, a.get("decks"),
                   **cap_kwargs(_ap.Namespace(**a)), view=ck["net_config"].get("card_view") if kind == "gravy" else None)
    if ck.get("deck_dist") is not None:
        from .deck_dist import DeckDistribution

        DeckDistribution.from_config(ck["deck_dist"]).apply(env, int(ck.get("iter", 0)))
    if fresh > 0:
        env.reset()
    else:
        env.set_state(ck["env_state"])
    net = net_from_config(ck["net_config"])
    net.load_state_dict(ck["model"])
    ag = Agent(net, "cpu")
    acts = np.zeros(env.n_envs, dtype=np.int64)
    O, C, K = [], [], []
    for t in range(max(fresh, 0) + (snapshots - 1) * every + 1):
        obs, mask = torch.from_numpy(env.obs), torch.from_numpy(env.mask)
        if t >= fresh and (t - fresh) % every == 0:
            O.append(obs.clone())
            C.append(torch.from_numpy(env.cobs).clone())
            K.append(mask.clone())
        if t == fresh + (snapshots - 1) * every:
            break
        acts[:] = ag.act(obs, mask)[0].numpy()
        env.step(acts)
    return torch.cat(O), torch.cat(C), torch.cat(K)


def grow(ck: dict, *, width: int | None = None, v_width: int | None = None, res_blocks: int | None = None,
         v_res_blocks: int | None = None, res_expand: int | None = None, attn: dict | None = None, seed: int = 0) -> dict:
    """チェックポイント（dict）を作り替えた新しい dict を返す。指定しなかった項目は元のまま。"""
    old_cfg = ck["net_config"]
    new_cfg = dict(old_cfg)
    if width is not None:
        new_cfg["width"] = int(width)
    if v_width is not None:
        new_cfg["v_width"] = int(v_width)
    if res_blocks is not None or v_res_blocks is not None:
        if old_cfg.get("res_blocks") or old_cfg.get("v_res_blocks"):
            raise ValueError("残差ブロックのあるチェックポイントへの足し直しはできない")
        new_cfg["res_blocks"] = int(res_blocks or 0)
        new_cfg["v_res_blocks"] = None if v_res_blocks is None else int(v_res_blocks)
        new_cfg["res_expand"] = int(res_expand or 2)
    if attn is not None:
        if old_cfg.get("attn") is not None:
            raise ValueError("attn のあるチェックポイントへの足し直しはできない")
        new_cfg["attn"] = attn
    if new_cfg == old_cfg:
        raise ValueError("何も変えていない（--width・--res-blocks・--attn-dim のどれかを指定する）")
    old_net = net_from_config(old_cfg)
    old_net.load_state_dict(ck["model"])
    rng = torch.get_rng_state()
    torch.manual_seed(seed)  # 新しい部分の初期値
    new_net = net_from_config(new_cfg)
    torch.set_rng_state(rng)
    new_net.load_state_dict(convert_state(ck["model"], new_net))
    dl, dv = max_diff(old_net, new_net)
    if not (dl < TOL and dv < TOL):
        raise RuntimeError(f"作り替えの前後で出力が違う: logit の差 {dl:.2e}、価値の差 {dv:.2e}")
    out = dict(ck)
    out["model"] = new_net.state_dict()
    out["net_config"] = new_cfg
    out["opt"] = convert_opt(ck["opt"], old_net, new_net) if ck.get("opt") is not None else None
    args = dict(ck.get("args") or {})
    for k in ("width", "v_width", "res_blocks", "v_res_blocks", "res_expand"):
        if k in new_cfg and (k in args or new_cfg[k] is not None):
            args[k] = new_cfg[k]
    if attn is not None:  # 再開のときの型の確かめ（run.arch_signature）が args と net_config で合うように
        args.update(attn_dim=int(attn["d"]), attn_heads=int(attn.get("heads", 4)), attn_layers=int(attn.get("layers", 1)),
                    attn_expand=int(attn.get("expand", 2)))
    out["args"] = args
    lg = ck.get("league")
    if lg is not None and lg.get("pool"):
        lg = dict(lg)
        lg["pool"] = [{**e, "state": convert_state(e["state"], new_net, zero_new=True)} for e in lg["pool"]]
        out["league"] = lg
    n_old = sum(p.numel() for p in old_net.parameters())
    n_new = sum(p.numel() for p in new_net.parameters())
    out["surgery"] = list(ck.get("surgery") or []) + [dict(
        iter=int(ck.get("iter", 0)), params_before=n_old, params_after=n_new, logit_diff=dl, value_diff=dv, seed=seed,
        changes={k: new_cfg.get(k) for k in ("width", "v_width", "res_blocks", "v_res_blocks", "res_expand")}
        | ({"attn": {k: v for k, v in attn.items() if k not in ("segs", "v_segs", "action_table")}} if attn is not None else {}),
    )]
    return out


def attn_config(env: str, d: int = 64, heads: int = 4, layers: int = 1, expand: int = 2, value: bool = True,
                card_logits: bool = True, view=None) -> dict:
    """attention の枝の設定（PolicyValue の `attn`）を、環境の観測の区間と行動の表から作る。view はカードのビュー（None で全カード）。"""
    from .envs import action_table, card_segments

    cs = card_segments(env, view)
    cfg = dict(n_cards=cs["n_cards"], segs=cs["segs"], v_segs=cs["v_segs"] if value else None, d=d, heads=heads, layers=layers,
               expand=expand, card_logits=bool(card_logits))
    if card_logits:
        cfg["action_table"] = action_table(env, view).tolist()
    return cfg


def main(argv=None):
    ap = argparse.ArgumentParser(description="チェックポイントを、関数を変えずに大きい型へ作り替える")
    ap.add_argument("src")
    ap.add_argument("dst")
    ap.add_argument("--width", type=int, default=None, help="隠れ層の幅（方策。--v-width が無く、元も無ければ価値も同じ幅）")
    ap.add_argument("--v-width", type=int, default=None)
    ap.add_argument("--res-blocks", type=int, default=None, help="方策に足す残差ブロックの数（--v-res-blocks が無ければ価値にも同じ数）")
    ap.add_argument("--v-res-blocks", type=int, default=None)
    ap.add_argument("--res-expand", type=int, default=2, help="残差ブロックの中の幅の倍率")
    ap.add_argument("--attn-dim", type=int, default=0, help="カードのトークンの attention の枝の次元（0 = 足さない）")
    ap.add_argument("--attn-heads", type=int, default=4)
    ap.add_argument("--attn-layers", type=int, default=1)
    ap.add_argument("--attn-expand", type=int, default=2)
    ap.add_argument("--attn-no-value", action="store_true", help="価値の側には attention の枝を足さない")
    ap.add_argument("--attn-no-card-logits", action="store_true", help="カードに結び付く行動の logit には足さない（隠れ状態にだけ足す）")
    ap.add_argument("--redo", action="store_true", help="働いていないユニット（集めた局面のどれでも出力 0）を作り直す。他の変更より先に行う")
    ap.add_argument("--redo-snapshots", type=int, default=8, help="--redo: 全局の観測を取る回数（局面の数 = 回数 × チェックポイントの envs）")
    ap.add_argument("--redo-every", type=int, default=8, help="--redo: 何手ごとに取るか")
    ap.add_argument("--redo-fresh", type=int, default=0,
                    help="--redo: チェックポイントの対局の途中の状態を使わず、全局を最初から始めてこの手数だけ進めてから集める（0 = 途中の状態から）。"
                         "局の後半も入るよう --redo-every を大きく（数十）する")
    ap.add_argument("--redo-val", type=int, default=2,
                    help="--redo: 判定の後にさらに集める回数（判定に使わない局面。ここでの KL と価値の差を記録し、大きければ止める）")
    ap.add_argument("--threads", type=int, default=4, help="--redo: 局面を集めるときの VecEnv のスレッド数")
    ap.add_argument("--seed", type=int, default=0, help="新しい部分の初期値の種")
    a = ap.parse_args(argv)
    ck = torch.load(a.src, map_location="cpu", weights_only=False)
    msgs = []
    if a.redo:
        obs, cobs, mask = sample_states(ck, a.redo_snapshots + a.redo_val, a.redo_every, a.threads, a.redo_fresh)
        n = obs.shape[0] * a.redo_snapshots // (a.redo_snapshots + a.redo_val)
        val = (obs[n:], cobs[n:], mask[n:]) if a.redo_val > 0 else None
        ck = redo(ck, obs[:n], cobs[:n], seed=a.seed, val=val)
        r = ck["surgery"][-1]
        h = r["heldout"]
        hs = f"、判定に使わなかった {h['n']:,} 局面で KL 平均 {h['kl_mean']:.1e}・最大 {h['kl_max']:.1e}、価値の差の最大 {h['dv_max']:.1e}" if h else ""
        msgs.append(f"作り直し（{r['states']:,} 局面で一度も働かないユニット / 全体）: 方策 {r['redo']['pi']}、価値 {r['redo']['v']}、"
                    f"出力の差 logit {r['logit_diff']:.1e} / 価値 {r['value_diff']:.1e}{hs}")
    attn = None
    if a.attn_dim:
        env = (ck.get("args") or {}).get("env", "gravy")
        attn = attn_config(env, a.attn_dim, a.attn_heads, a.attn_layers, a.attn_expand, value=not a.attn_no_value,
                           card_logits=not a.attn_no_card_logits, view=ck["net_config"].get("card_view") if env == "gravy" else None)
    res = a.res_blocks is not None or a.v_res_blocks is not None
    out = ck
    if a.width is not None or a.v_width is not None or res or attn is not None or not a.redo:
        out = grow(ck, width=a.width, v_width=a.v_width, res_blocks=a.res_blocks, v_res_blocks=a.v_res_blocks,
                   res_expand=a.res_expand if res else None, attn=attn, seed=a.seed)
        s = out["surgery"][-1]
        msgs.append(f"パラメーター {s['params_before']:,} → {s['params_after']:,}、出力の差 logit {s['logit_diff']:.1e} / "
                    f"価値 {s['value_diff']:.1e}、変更 {s['changes']}")
    torch.save(out, a.dst)
    print(f"{a.src} → {a.dst}: 反復 {int(out.get('iter', 0))}。" + " / ".join(msgs))
    return out


if __name__ == "__main__":
    main()
