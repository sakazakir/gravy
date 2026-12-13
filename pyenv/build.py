"""gravy_py（Rust の VecEnv）をビルドして pyenv/gravy_py.so に置く。

    python3 pyenv/build.py          # cargo build --release -j 2（変更が無ければ数秒）
    python3 pyenv/build.py --check  # .so が src より新しければ何もしない（テストの最初に呼ぶ）
"""
import os
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SO = os.path.join(HERE, "gravy_py.so")


def _newest_source() -> float:
    # pyenv の src と、依存するエンジン（../engine）の src・Cargo.toml を見る
    eng = os.path.join(os.path.dirname(HERE), "engine")
    t = os.path.getmtime(os.path.join(HERE, "Cargo.toml"))
    if os.path.exists(os.path.join(eng, "Cargo.toml")):
        t = max(t, os.path.getmtime(os.path.join(eng, "Cargo.toml")))
    for d in (os.path.join(HERE, "src"), os.path.join(eng, "src")):
        for root, _, files in os.walk(d):
            for f in files:
                t = max(t, os.path.getmtime(os.path.join(root, f)))
    return t


def ensure(check_only: bool = True) -> str:
    """必要ならビルドし、.so のパスを返す。"""
    if check_only and os.path.exists(SO) and os.path.getmtime(SO) >= _newest_source():
        return SO
    jobs = os.environ.get("CARGO_BUILD_JOBS", "2")
    subprocess.run(["cargo", "build", "--release", "-q", "-j", jobs], cwd=HERE, check=True)
    tmp = SO + ".tmp"
    shutil.copyfile(os.path.join(HERE, "target", "release", "libgravy_py.so"), tmp)
    os.replace(tmp, SO)  # 読み込み中の .so を壊さないよう置き換える
    return SO


if __name__ == "__main__":
    print(ensure(check_only="--check" in sys.argv))
