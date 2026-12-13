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


# 環境の種類 → gravy_py のクラス名。本物のエンジンを繋いだら "gravy": "GravyVecEnv" を足す。
ENV_KINDS = {
    "toy": "ToyVecEnv",
    "toy_big": "ToyBigVecEnv",
}


def env_class(kind: str):
    g = _import_gravy_py()
    if kind not in ENV_KINDS:
        raise ValueError(f"環境の種類 {kind!r} は無い（{sorted(ENV_KINDS)}）")
    return getattr(g, ENV_KINDS[kind])


def make_env(kind: str, n_envs: int, n_threads: int = 1, seed: int = 0):
    return env_class(kind)(n_envs, n_threads, seed)


def dims(kind: str):
    c = env_class(kind)
    return c.OBS_DIM, c.COBS_DIM, c.N_ACTIONS
