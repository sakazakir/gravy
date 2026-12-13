"""手元から HF の非公開データセット（台が sync.py で写した結果・チェックポイント）を読む（標準ライブラリだけ）。

クラウドのセッションは 443 番しか出られず、台の http://IP:ポート は読めないので、結果はすべて HF 経由で読む。
トークンは環境変数 HF_TOKEN（値は表示しない）。
"""
from __future__ import annotations

import json
import os
import urllib.error
import urllib.parse
import urllib.request

HF = os.environ.get("HF_ENDPOINT", "https://huggingface.co")
TOKEN_ENV = "HF_TOKEN"


def have_token() -> bool:
    return bool(os.environ.get(TOKEN_ENV))


def _req(url: str, timeout: float = 60):
    r = urllib.request.Request(url, headers={"user-agent": "gravy-train/0.1"})
    t = os.environ.get(TOKEN_ENV)
    if t:
        r.add_header("authorization", f"Bearer {t}")
    return urllib.request.urlopen(r, timeout=timeout)


def _q(path: str) -> str:
    return urllib.parse.quote(path.strip("/"), safe="/")


def get_bytes(repo: str, path: str, timeout: float = 120) -> bytes | None:
    """ファイルの中身。無ければ None（404）。他の誤りは例外。"""
    try:
        with _req(f"{HF}/datasets/{repo}/resolve/main/{_q(path)}", timeout) as f:
            return f.read()
    except urllib.error.HTTPError as e:
        if e.code == 404:
            return None
        raise


def get_json(repo: str, path: str):
    b = get_bytes(repo, path)
    if b is None:
        return None
    try:
        return json.loads(b.decode(errors="replace") or "null")
    except ValueError:
        return None


def list_files(repo: str, prefix: str) -> list:
    """prefix の下のファイル [(パス, 大きさ)]（再帰）。無ければ空。"""
    try:
        with _req(f"{HF}/api/datasets/{repo}/tree/main/{_q(prefix)}?recursive=true") as f:
            items = json.loads(f.read())
    except urllib.error.HTTPError as e:
        if e.code == 404:
            return []
        raise
    return [(i["path"], int(i.get("size") or 0)) for i in items if isinstance(i, dict) and i.get("type") == "file"]


def download(repo: str, path: str, dest: str) -> int:
    """大きいファイル（チェックポイント）も読めるように少しずつ書く。書いた大きさを返す。"""
    os.makedirs(os.path.dirname(dest) or ".", exist_ok=True)
    n = 0
    tmp = dest + ".part"
    with _req(f"{HF}/datasets/{repo}/resolve/main/{_q(path)}", 600) as f, open(tmp, "wb") as g:
        while True:
            b = f.read(1 << 20)
            if not b:
                break
            g.write(b)
            n += len(b)
    os.replace(tmp, dest)
    return n
