"""費用の記録（pods.json）と、遅い・壊れたマシンの記録（vast_bad_machines.json）。

どちらも iar-simu の scripts/runpod/run.py と同じファイル・同じ形を使う（既存の約束。月間上限は全スレッド・全プロジェクトの合計で効く）:
- pods.json: {"vast-<番号>": {name, created, max_hours, max_usd, commit, variants, out_repo, keep_alive_min, kind,
  cost_per_hr, cloud, machine_id, final_cost, closed, ...}}。このリポジトリの記録は project="gravy"、kind="gravy"。
  終わった台は final_cost（実績）、動いている台は max_usd（上限）で今月の費用に数える（過大に見積もる側）。
- vast_bad_machines.json: {"<machine_id>": {at, why, pod}}。14 日以内の記録のマシンは借りない。
置き場所は共有フォルダ（/mnt/project-files/runs/runpod_budget/）。無ければ ~/.gravy_vast/。GRAVY_VAST_STATE で上書き（テスト用）。
"""
from __future__ import annotations

import contextlib
import fcntl
import json
import os
import socket
import time

SHARED_DIR = "/mnt/project-files"
BAD_TTL_DAYS = 14


def state_path() -> str:
    p = os.environ.get("GRAVY_VAST_STATE")
    if p:
        return p
    if os.path.isdir(SHARED_DIR):
        return os.path.join(SHARED_DIR, "runs", "runpod_budget", "pods.json")
    return os.path.expanduser("~/.gravy_vast/pods.json")


def bad_path() -> str:
    return os.path.join(os.path.dirname(state_path()), "vast_bad_machines.json")


def load(strict: bool = False) -> dict:
    try:
        with open(state_path()) as f:
            return json.load(f)
    except OSError:
        return {}
    except json.JSONDecodeError:
        if strict:
            raise RuntimeError(f"{state_path()} が壊れているので上書きしない（直すか退避してからやり直す）")
        return {}


@contextlib.contextmanager
def lock():
    """同じコンテナ内の排他（別コンテナとは効かないので、書くときは読み直してから 1 件だけ書き換える）。"""
    p = state_path()
    os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(p + ".lock", "a") as lf:
        fcntl.flock(lf, fcntl.LOCK_EX)
        try:
            yield
        finally:
            fcntl.flock(lf, fcntl.LOCK_UN)


def update(pid: str, **fields) -> dict:
    """1 件を読み直して書き換える（他の記録は触らない）。"""
    with lock():
        s = load(strict=True)
        rec = dict(s.get(pid, {}), **fields)
        s[pid] = rec
        p = state_path()
        tmp = f"{p}.{socket.gethostname()}.{os.getpid()}.tmp"
        with open(tmp, "w") as f:
            json.dump(s, f, indent=1)
        os.replace(tmp, p)
        return rec


def month_key(ts: float | None = None) -> str:
    return time.strftime("%Y-%m", time.gmtime(ts if ts is not None else time.time()))


def month_spend(s: dict, month: str | None = None) -> float:
    month = month or month_key()
    total = 0.0
    for rec in s.values():
        if not isinstance(rec, dict) or month_key(rec.get("created", 0)) != month:
            continue
        v = rec.get("final_cost")
        total += float(v) if v is not None else float(rec.get("max_usd") or 0)
    return total


def gravy_records(s: dict) -> dict:
    return {k: v for k, v in s.items() if isinstance(v, dict) and v.get("project") == "gravy"}


def bad_machines(now: float | None = None) -> list:
    try:
        with open(bad_path()) as f:
            d = json.load(f)
    except (OSError, ValueError):
        return []
    now = now or time.time()
    return sorted(int(m) for m, r in d.items()
                  if str(m).isdigit() and isinstance(r, dict) and now - float(r.get("at", 0)) < BAD_TTL_DAYS * 86400)


def add_bad_machine(machine_id, why: str, pod: str = ""):
    if not str(machine_id or "").isdigit():
        return
    p = bad_path()
    with lock():
        try:
            with open(p) as f:
                d = json.load(f)
        except (OSError, ValueError):
            d = {}
        d[str(int(machine_id))] = dict(at=time.time(), why=why[:120], pod=pod)
        tmp = p + f".{os.getpid()}.tmp"
        with open(tmp, "w") as f:
            json.dump(d, f, ensure_ascii=False, indent=0)
        os.replace(tmp, p)
