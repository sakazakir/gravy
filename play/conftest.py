import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "pyenv"))
import build  # noqa: E402

build.ensure(check_only=True)   # gravy_py.so が古ければ作り直す
