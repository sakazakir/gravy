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


def make_env(kind: str, n_envs: int, n_threads: int = 1, seed: int = 0, decks=None, max_decisions=None):
    """decks（デッキ JSON のパス 1 つか [席0, 席1]）と max_decisions は gravy だけ（None なら既定）。"""
    kw = {}
    if kind in CONFIGURABLE:
        if decks:
            kw["decks"] = list(decks) if not isinstance(decks, str) else decks
        if max_decisions:
            kw["max_decisions"] = int(max_decisions)
    elif decks or max_decisions:
        raise ValueError(f"環境 {kind!r} は decks / max_decisions を取らない")
    return env_class(kind)(n_envs, n_threads, seed, **kw)


def obs_scale_vector(kind: str, default: float = 0.125):
    """観測＋critic 追加の各次元に掛ける係数（1/最大値の目安）。区間の表が無い種類は None（一律 default を使う）。"""
    if kind != "gravy":
        return None
    g = _import_gravy_py()
    out = []
    for lay in (g.gravy_obs_layout(), g.gravy_critic_layout()):
        for _name, n, mx in lay:
            out += [1.0 / max(int(mx), 1)] * n
    return out


def obs_names(kind: str):
    """観測の各次元の名前（解析用）。gravy 以外は None。"""
    if kind != "gravy":
        return None
    g = _import_gravy_py()
    names = []
    for name, n, _ in g.gravy_obs_layout():
        names += [name if n == 1 else f"{name}[{i}]" for i in range(n)]
    return names


def dims(kind: str):
    c = env_class(kind)
    return c.OBS_DIM, c.COBS_DIM, c.N_ACTIONS
