"""台の中で out/ を Hugging Face の非公開データセットへ逃がす（台の中で動く。huggingface_hub を使う）。

    python3 sync.py loop  <out> <pod>   # 裏で回し続ける（pod.sh が起動する）
    python3 sync.py final <out> <pod>   # 終わりに 1 回、全部を上げる

- 文字の結果（status.json・log.jsonl・stdout.txt・bench の JSON など）→ <OUT_REPO>/<pod>/<相対パス>。
  SYNC_SEC（既定 120 秒）ごとに変わったものを 1 コミットで。BIG（256KB）を超えるものは BIG_SEC（既定 600 秒）ごと、
  TAIL_MAX（2MB）を超えるものは末尾だけ。iar-simu の outsync と同じ置き場所・同じ形なので、iar-simu の `check` も読める。
  TAIL_MAX を超えた .jsonl（学習のログ）は、全体も <相対パス>.full として FULL_SEC（既定 1800 秒）ごとと終わりに上げる。
- チェックポイント（ckpt_*.pt。書きかけの .tmp は見ない）→ <CKPT_REPO>/<CKPT_PREFIX>/<相対パス>。
  新しいものが出たら CKPT_SEC（既定 60 秒）以内に上げ、**消さずに残す**（台の自動削除・学習側の --keep で手元から消えても HF に残る）。
  上げたものの一覧を out/ckpt_synced.json に書く（これも文字なので外から見える）。
- 1 回の失敗では止まらない。ログは標準出力（pod.sh が $W/sync.txt に書く。out/ に置くと毎回変わって写し続けるので）。
環境変数: OUT_REPO CKPT_REPO CKPT_PREFIX HF_TOKEN（値は表示しない）SYNC_SEC BIG_SEC CKPT_SEC。
推測: HF のコミットの毎時の上限（数百/時と見ている）に対し、この間隔なら 1 台で毎時 30〜90 コミット。
"""
from __future__ import annotations

import json
import os
import sys
import time

BIG = 256 * 1024
TAIL_MAX = 2 * 1024 * 1024
SKIP_EXT = (".pt", ".tmp", ".so", ".npz", ".npy", ".gz", ".tar", ".zip", ".pid", ".lock", ".bin")
CKPT_LIST = "ckpt_synced.json"
FULL_EXT = (".jsonl",)            # 末尾だけでは足りない記録（学習のログ）。TAIL_MAX を超えたら全体も <相対パス>.full で上げる
FULL_MAX = 512 * 1024 * 1024


def text_candidates(out: str) -> dict:
    """写す文字のファイル {相対パス: (大きさ, 更新時刻)}。隠し・バイナリの拡張子・ckpt は除く。"""
    got = {}
    for root, dirs, files in os.walk(out):
        dirs[:] = sorted(d for d in dirs if not d.startswith("."))
        for f in files:
            if f.startswith(".") or f.endswith(SKIP_EXT) or f.startswith("ckpt_"):
                continue
            p = os.path.join(root, f)
            try:
                s = os.stat(p)
            except OSError:
                continue
            got[os.path.relpath(p, out).replace(os.sep, "/")] = (s.st_size, s.st_mtime)
    return got


def ckpt_candidates(out: str) -> dict:
    got = {}
    for root, dirs, files in os.walk(out):
        dirs[:] = sorted(d for d in dirs if not d.startswith("."))
        for f in files:
            if f.startswith("ckpt_") and f.endswith(".pt"):
                p = os.path.join(root, f)
                try:
                    got[os.path.relpath(p, out).replace(os.sep, "/")] = os.path.getsize(p)
                except OSError:
                    pass
    return got


def pick_text(cands: dict, sent: dict, big_due: bool) -> list:
    return sorted(p for p, v in cands.items() if sent.get(p) != v and (v[0] <= BIG or big_due))


def read_text(out: str, rel: str) -> bytes | None:
    """中身（TAIL_MAX を超えれば末尾を行の頭から）。NUL を含む（バイナリ）なら None。"""
    try:
        with open(os.path.join(out, rel), "rb") as f:
            f.seek(0, 2)
            n = f.tell()
            f.seek(max(0, n - TAIL_MAX))
            b = f.read()
    except OSError:
        return None
    if n > TAIL_MAX and b"\n" in b:
        b = b[b.index(b"\n") + 1:]
    return None if b"\0" in b else b


class Syncer:
    def __init__(self, out: str, pod: str, api=None, op=None):
        self.out, self.pod = out, pod
        self.out_repo = os.environ.get("OUT_REPO", "")
        self.ckpt_repo = os.environ.get("CKPT_REPO", "")
        self.ckpt_prefix = os.environ.get("CKPT_PREFIX", "").strip("/")
        self.sent_text: dict = {}
        self.sent_ckpt: dict = {}
        self.sent_full: dict = {}
        self.last_big = 0.0
        self.last_full = 0.0
        if api is None:
            from huggingface_hub import HfApi   # 台の中だけで使う（pod.sh が pip で入れる）
            api = HfApi(token=os.environ.get("HF_TOKEN"))
        if op is None:
            from huggingface_hub import CommitOperationAdd as op
        self.api, self.op = api, op

    def _commit(self, repo: str, ops: list, msg: str):
        self.api.create_commit(repo_id=repo, repo_type="dataset", operations=ops, commit_message=msg)

    def push_text(self, big_due: bool) -> int:
        if not self.out_repo:
            return 0
        cands = text_candidates(self.out)
        todo = pick_text(cands, self.sent_text, big_due)
        ops, done = [], []
        for rel in todo:
            b = read_text(self.out, rel)
            if b is None:
                continue
            ops.append(self.op(path_in_repo=f"{self.pod}/{rel}", path_or_fileobj=b))
            done.append(rel)
        if ops:
            self._commit(self.out_repo, ops, f"{self.pod}: out {len(ops)} files")
            for rel in done:
                self.sent_text[rel] = cands[rel]
        return len(ops)

    def push_full(self) -> int:
        """TAIL_MAX を超えた .jsonl は push_text では末尾しか上がらないので、全体を <相対パス>.full として別に上げる
        （FULL_SEC ごとと終わりに。8 時間の学習の log.jsonl は 20 MB を超える）。書いている途中のファイルを読むので、
        読んだ時点の最後の改行までを上げる。"""
        if not self.out_repo:
            return 0
        cands = text_candidates(self.out)
        todo = sorted(p for p, v in cands.items()
                      if p.endswith(FULL_EXT) and TAIL_MAX < v[0] <= FULL_MAX and self.sent_full.get(p) != v)
        ops, done = [], []
        for rel in todo:
            try:
                with open(os.path.join(self.out, rel), "rb") as f:
                    b = f.read()
            except OSError:
                continue
            ops.append(self.op(path_in_repo=f"{self.pod}/{rel}.full", path_or_fileobj=b[: b.rfind(b"\n") + 1]))
            done.append(rel)
        if ops:
            self._commit(self.out_repo, ops, f"{self.pod}: full {len(ops)} files")
            for rel in done:
                self.sent_full[rel] = cands[rel]
        return len(ops)

    def push_ckpt(self) -> int:
        if not (self.ckpt_repo and self.ckpt_prefix):
            return 0
        cands = ckpt_candidates(self.out)
        todo = sorted(p for p, n in cands.items() if self.sent_ckpt.get(p) != n)
        if not todo:
            return 0
        ops = [self.op(path_in_repo=f"{self.ckpt_prefix}/{rel}", path_or_fileobj=os.path.join(self.out, rel))
               for rel in todo]
        self._commit(self.ckpt_repo, ops, f"{self.pod}: ckpt {', '.join(todo)[:200]}")
        for rel in todo:
            self.sent_ckpt[rel] = cands[rel]
        with open(os.path.join(self.out, CKPT_LIST), "w") as f:
            json.dump(dict(repo=self.ckpt_repo, prefix=self.ckpt_prefix, files=sorted(self.sent_ckpt), at=time.time()), f)
        return len(ops)

    def step(self, now: float, text_due: bool, ckpt_due: bool) -> None:
        if ckpt_due:
            try:
                n = self.push_ckpt()
                if n:
                    print(f"[{time.strftime('%H:%M:%S')}] ckpt {n}", flush=True)
            except Exception as e:   # noqa: BLE001  1 回の失敗では止めない（次の周でまた上げる）
                print(f"[{time.strftime('%H:%M:%S')}] ckpt failed: {type(e).__name__}: {str(e)[:200]}", flush=True)
        if text_due:
            big_due = now - self.last_big >= float(os.environ.get("BIG_SEC", 600))
            try:
                n = self.push_text(big_due)
                if big_due:
                    self.last_big = now
                if n:
                    print(f"[{time.strftime('%H:%M:%S')}] text {n}", flush=True)
            except Exception as e:   # noqa: BLE001
                print(f"[{time.strftime('%H:%M:%S')}] text failed: {type(e).__name__}: {str(e)[:200]}", flush=True)
            if now - self.last_full >= float(os.environ.get("FULL_SEC", 1800)):
                self.last_full = now
                try:
                    n = self.push_full()
                    if n:
                        print(f"[{time.strftime('%H:%M:%S')}] full {n}", flush=True)
                except Exception as e:   # noqa: BLE001
                    print(f"[{time.strftime('%H:%M:%S')}] full failed: {type(e).__name__}: {str(e)[:200]}", flush=True)

    def loop(self):
        sync_sec = float(os.environ.get("SYNC_SEC", 120))
        ckpt_sec = float(os.environ.get("CKPT_SEC", 60))
        last_t = last_c = 0.0
        while True:
            now = time.time()
            td, cd = now - last_t >= sync_sec, now - last_c >= ckpt_sec
            self.step(now, td, cd)
            last_t = now if td else last_t
            last_c = now if cd else last_c
            time.sleep(10)

    def final(self) -> bool:
        ok = True
        for name, fn in (("ckpt", self.push_ckpt), ("text", lambda: self.push_text(True)), ("full", self.push_full)):
            for i in range(3):
                try:
                    fn()
                    break
                except Exception as e:   # noqa: BLE001
                    print(f"final {name} try {i + 1} failed: {type(e).__name__}: {str(e)[:200]}", flush=True)
                    time.sleep(10)
            else:
                ok = False
        return ok


def main(argv):
    if len(argv) != 3 or argv[0] not in ("loop", "final"):
        print(__doc__)
        return 2
    s = Syncer(argv[1], argv[2])
    if argv[0] == "loop":
        s.loop()
        return 0
    return 0 if s.final() else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
