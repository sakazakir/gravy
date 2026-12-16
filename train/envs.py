"""環境（gravy_py の VecEnv）を作る入口。観測・行動の次元はクラスの定数から取る（Python 側に書かない）。"""
import os
import sys

_PYENV = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "pyenv")


def _import_gravy_py():
    if _PYENV not in sys.path:
        sys.path.insert(0, _PYENV)
    if os.environ.get("GRAVY_NO_BUILD") != "1":
        import importlib.util

        spec = importlib.util.spec_from_file_location("_gravy_build", os.path.join(_PYENV, "build.py"))
        build = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(build)
        build.ensure(check_only=True)
    import gravy_py

    return gravy_py


# 環境の種類 → gravy_py のクラス名。
ENV_KINDS = {
    "toy": "ToyVecEnv",
    "toy_big": "ToyBigVecEnv",
    "gravy": "GravyVecEnv",  # 本物のエンジン（観測は engine/src/obs.rs）
}
# 追加の設定（デッキ・判断の数の上限）を取る種類
CONFIGURABLE = {"gravy"}


def env_class(kind: str):
    g = _import_gravy_py()
    if kind not in ENV_KINDS:
        raise ValueError(f"環境の種類 {kind!r} は無い（{sorted(ENV_KINDS)}）")
    return getattr(g, ENV_KINDS[kind])


def make_env(kind: str, n_envs: int, n_threads: int = 1, seed: int = 0, decks=None, max_decisions=None,
             max_rounds=None, life_win=None, view=None):
    """decks（デッキ JSON のパス 1 つか [席0, 席1]）と max_decisions は gravy だけ（None なら既定）。
    max_rounds（ラウンドの上限。両者がその回数のターンを終えたら打ち切り）と life_win（打ち切りの局をライフの多い席の
    勝ちにする。既定は引き分け）も gravy だけ。view はカードのビュー（案 2。カードの名前の列。None なら全カード）も gravy だけ。
    観測・行動の次元は env.obs_dim・env.cobs_dim・env.n_actions（インスタンス。ビューで決まる）。"""
    kw = {}
    if view is not None:
        if kind not in CONFIGURABLE:
            raise ValueError(f"環境 {kind!r} は view を取らない")
        kw["view"] = list(view)
    if kind in CONFIGURABLE:
        if decks:
            kw["decks"] = list(decks) if not isinstance(decks, str) else decks
        if max_decisions:
            kw["max_decisions"] = int(max_decisions)
        if max_rounds:
            kw["max_rounds"] = int(max_rounds)
        if life_win:
            kw["life_win"] = True
    elif decks or max_decisions or max_rounds or life_win:
        raise ValueError(f"環境 {kind!r} は decks / max_decisions / max_rounds / life_win を取らない")
    return env_class(kind)(n_envs, n_threads, seed, **kw)


def cap_kwargs(args) -> dict:
    """argparse の結果から打ち切りの取り決め（make_env の引数）を取り出す。無い属性は既定。"""
    return dict(max_decisions=getattr(args, "max_decisions", None), max_rounds=getattr(args, "max_rounds", None) or 0,
                life_win=(getattr(args, "cap_win", None) or "draw") == "life")


def cap_spec(ck_args: dict | None = None, max_decisions=None, max_rounds=None, cap_win=None, draw_value=None) -> dict:
    """評価・探索・表示で使う打ち切りの取り決め {max_decisions, max_rounds, life_win, draw_value}。
    チェックポイントの学習の取り決め（args）を既定にして、引数で明示した分（None でない）で上書きする。
    学習と違う取り決めで評価すると、学習した方策の前提（上限で誰が勝つか）とずれるので、既定を学習に合わせる。
    draw_value は引き分けの報酬（零和なら 0）。対局には影響せず、デッキ評価の得点の数え方に使う（deck_eval._score）。"""
    a = ck_args or {}
    md = max_decisions if max_decisions is not None else a.get("max_decisions")
    mr = max_rounds if max_rounds is not None else a.get("max_rounds")
    cw = cap_win if cap_win is not None else a.get("cap_win")
    dv = draw_value if draw_value is not None else a.get("draw_value")
    return dict(max_decisions=int(md) if md else None, max_rounds=int(mr or 0), life_win=(cw or "draw") == "life",
                draw_value=float(dv or 0.0))


def cap_env_kwargs(spec) -> dict:
    """make_env に渡す打ち切りの引数。spec は None・判断の数の上限（int）・cap_spec の dict のどれか。"""
    if spec is None:
        return {}
    if isinstance(spec, dict):
        return dict(max_decisions=spec.get("max_decisions"), max_rounds=int(spec.get("max_rounds") or 0), life_win=bool(spec.get("life_win")))
    return dict(max_decisions=int(spec))


def add_cap_args(ap):
    """打ち切りの取り決めの引数（学習・評価・表示で同じ名前）。"""
    ap.add_argument("--max-rounds", type=int, default=None,
                    help="ラウンドの上限（gravy。無し・0 = 上限なし）。両者がこの回数のターンを終えたら打ち切る")
    ap.add_argument("--cap-win", choices=["draw", "life"], default=None,
                    help="打ち切りの局の結果（gravy）: draw = 引き分け（既定）、life = ライフの多い席の勝ち（同じなら引き分け）")


# ---------------------------------------------------------------- カードのビュー（案 2）

def deck_card_names(d: dict) -> set:
    """デッキ（dict。data/decks/*.json の形）の全カード（ヒーロー・武器・装備・メインの枚数 1 以上）の名前。"""
    out = {d["hero"]} | set(d.get("weapons") or []) | set(d.get("equip") or [])
    out |= {k for k, n in (d.get("deck") or {}).items() if n}
    return out


def deck_files_card_names(paths) -> set:
    """デッキ JSON のパス（かディレクトリ。その中の *.json）の全カードの名前。"""
    import glob
    import json

    out = set()
    for p in ([paths] if isinstance(paths, str) else list(paths or [])):
        files = sorted(glob.glob(os.path.join(p, "*.json"))) if os.path.isdir(p) else [p]
        for f in files:
            with open(f, encoding="utf-8") as fh:
                out |= deck_card_names(json.load(fh))
    return out


def view_info(view=None) -> dict:
    """カードのビューの情報（gravy_py.gravy_view_info）。cards はローカル番号の順の名前（0 = ""、全カードでなければ末尾に "<other>"）。"""
    return dict(_import_gravy_py().gravy_view_info(None if view is None else list(view)))


def view_names(view=None) -> list:
    """ビューのカードの名前（ローカル番号 1.. の順。トークンを含む）と末尾に「その他」の印（"<other>" か "<no-other>"）。
    チェックポイントの net_config["card_view"] に残す形で、view に渡すとカード表が増えた後も同じビューに戻る。None なら全カード。"""
    return list(view_info(view)["names"])


def _v(view):
    return None if view is None else list(view)


def obs_scale_vector(kind: str, default: float = 0.125, view=None):
    """観測＋critic 追加の各次元に掛ける係数（1/最大値の目安）。区間の表が無い種類は None（一律 default を使う）。"""
    if kind != "gravy":
        return None
    g = _import_gravy_py()
    out = []
    for lay in (g.gravy_obs_layout(_v(view)), g.gravy_critic_layout(_v(view))):
        for _name, n, mx in lay:
            out += [1.0 / max(int(mx), 1)] * n
    return out


def card_segments(kind: str, view=None) -> dict:
    """カードの種類ごとの区間（model.CardAttention の `segs`）。gravy だけ。戻り値は dict(n_cards, segs, v_segs):
    segs は方策の入力（観測）の中、v_segs は価値の入力（観測＋critic の追加）の中の [(開始位置, 種類), …]。
    種類 0 = 長さ n_cards の枚数の区間（obs.rs の `cards`。カード c は 開始 + c − 1）、
    種類 1 = 長さ n_cards + 1 の one-hot（obs.rs の `oh(…, NC + 1, …)`。カード c は 開始 + c）。
    n_cards はビューのカードの区間の幅（全カードのビューでは カード表の ID 1.. の数）。区間はエンジンの区間の種類（gravy_obs_seg_kinds）で見分ける。"""
    if kind != "gravy":
        raise ValueError("カードの区間は gravy だけ")
    g = _import_gravy_py()
    nc = int(view_info(view)["width"])
    kinds = list(g.gravy_obs_seg_kinds(_v(view)))
    out, off = [], 0
    n_obs = None
    j = 0
    for lay in (g.gravy_obs_layout(_v(view)), g.gravy_critic_layout(_v(view))):
        for _name, n, mx in lay:
            if kinds[j] == "count":
                out.append([off, 0])
            elif kinds[j] == "onehot":
                out.append([off, 1])
            off += n
            j += 1
        if n_obs is None:
            n_obs = off
    segs = [s for s in out if s[0] < n_obs]
    return dict(n_cards=nc, segs=segs, v_segs=out)


def obs_names(kind: str, view=None):
    """観測の各次元の名前（解析用）。gravy 以外は None。"""
    if kind != "gravy":
        return None
    g = _import_gravy_py()
    names = []
    for name, n, _ in g.gravy_obs_layout(_v(view)):
        names += [name if n == 1 else f"{name}[{i}]" for i in range(n)]
    return names


def dims(kind: str, view=None):
    """(観測, critic の追加, 行動数)。gravy はビュー（None なら全カード）で決まる。"""
    if kind == "gravy":
        info = view_info(view)
        return int(info["obs_dim"]), int(info["cobs_dim"]), int(info["n_actions"])
    if view is not None:
        raise ValueError(f"環境 {kind!r} は view を取らない")
    c = env_class(kind)
    return c.OBS_DIM, c.COBS_DIM, c.N_ACTIONS


def action_table(kind: str, view=None):
    """行動番号ごとの (種類, ゾーン, カード ID, その他の引数) の int32 の表 (N_ACTIONS, 4)。方策の共有の頭（--head shared）が使う
    （頭が見るのは最初の 3 列）。gravy はエンジンの `CardView::action_table()` そのもの（`gravy_py.action_table(view)`。
    view はカードのビュー（None なら全カード）。カードの列はビューのローカル番号（全カードのビューではカード ID））。
    カードに結び付かない行動のカード ID・A_CHOOSE 以外のゾーン・引数の無い行動のその他は −1。
    おもちゃは 攻撃 t（種類 1、札 t+1）・防御 u（種類 2、札 u+1）・パス（種類 0）で作る（toy_big の増えた行動は種類 99）。"""
    import numpy as np

    g = _import_gravy_py()
    if kind == "gravy":
        t = np.asarray(g.action_table(_v(view)), dtype=np.int32)
    else:
        n = env_class(kind).N_ACTIONS
        k = 6  # pyenv/src/toy.rs の K
        t = np.full((n, 4), -1, np.int32)
        t[:, 0] = 99
        for i in range(k):
            t[i] = (1, -1, i + 1, -1)
            t[k + i] = (2, -1, i + 1, -1)
        t[2 * k] = (0, -1, -1, -1)
    if t.shape != (dims(kind, view)[2], 4):
        raise ValueError(f"action_table の形 {t.shape} が (N_ACTIONS, 4) と合わない")
    return t
