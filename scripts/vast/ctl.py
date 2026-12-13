"""起動した台の状態・ログ・結果の取得・削除・一覧・安全網。

    python3 -m scripts.vast.ctl ls                      # Vast に残っている台（全部）と、このリポジトリの記録で閉じていないもの
    python3 -m scripts.vast.ctl status vast-123         # 台の状態、台の中の段（status.json）、準備の秒数、費用の見込み
    python3 -m scripts.vast.ctl logs   vast-123 -n 30   # stdout.txt の末尾（--file で他のファイル）
    python3 -m scripts.vast.ctl fetch  vast-123         # 結果を runs/vast/<id>/ に、チェックポイントは --ckpt latest|all|none
    python3 -m scripts.vast.ctl down   vast-123         # 結果を取ってから削除し、費用の実績を記録する
    python3 -m scripts.vast.ctl check                   # 安全網（下）。目を覚ますたびに 1 回

check が消すもの: 上限（max_hours・max_usd）を超えた台、止まった台（exited・stopped）、終わって（DONE）公開待ちを過ぎた台、
作成から --load-max-min 分たっても動き出さない台（そのマシンを 14 日借りない）、動き出してから --no-status-min 分たっても
台の状態が HF に届かない台。消えた台は結果を取り込み、費用の実績を pods.json に書く。結果はすべて HF 経由で読む（hfread.py）。
"""
from __future__ import annotations

import argparse
import json
import os
import sys
import time
import urllib.error

from . import api, hfread, state

RUNS = os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))), "runs", "vast")


def _rec(pid: str) -> dict:
    return state.load().get(pid, {})


def _hf_json(rec: dict, pid: str, path: str):
    if not (rec.get("out_repo") and hfread.have_token()):
        return None
    try:
        return hfread.get_json(rec["out_repo"], f"{pid}/{path}")
    except (urllib.error.URLError, OSError):
        return None


def _hf_text(rec: dict, pid: str, path: str) -> str | None:
    if not (rec.get("out_repo") and hfread.have_token()):
        return None
    try:
        b = hfread.get_bytes(rec["out_repo"], f"{pid}/{path}")
    except (urllib.error.URLError, OSError):
        return None
    return None if b is None else b.decode(errors="replace")


def cost_until(rec: dict, end: float) -> float:
    """作成から end までの費用（Vast はイメージの取得中も課金する。dph_total はディスク込み）。上限 max_usd で頭打ち。"""
    c = max(0.0, end - float(rec.get("created") or end)) / 3600 * float(rec.get("cost_per_hr") or 0)
    return min(c, float(rec.get("max_usd") or c))


def finalize(pid: str, ended: float | None = None, status: dict | None = None):
    """消えた台の費用の実績を書く。ended（消した時刻）が分かればそこまで。自分で消えた台は、自分の status.json が
    finished/deleting なら その時刻＋公開待ち＋300 秒まで、分からなければ上限（max_usd）で数える（月間上限は過大に見積もる側）。"""
    rec = _rec(pid)
    if not rec or rec.get("final_cost") is not None:
        return
    if ended is None:
        st = status if status is not None else _hf_json(rec, pid, "status.json")
        if isinstance(st, dict) and st.get("pod") == pid and st.get("state") in ("finished", "deleting") and st.get("at"):
            ended = float(st["at"]) + float(rec.get("keep_alive_min", 2)) * 60 + 300
    cost = cost_until(rec, ended) if ended is not None else float(rec.get("max_usd") or 0)
    state.update(pid, final_cost=round(cost, 3), closed=True, closed_at=time.time())


def fetch(pid: str, to: str | None = None, ckpt: str = "latest") -> str:
    rec = _rec(pid)
    to = to or os.path.join(RUNS, pid)
    if not rec.get("out_repo"):
        print(f"{pid}: 結果を HF に写していない台（HF_TOKEN なしで起動）。取れない")
        return to
    if not hfread.have_token():
        print("HF_TOKEN が無いので HF から読めない")
        return to
    files = hfread.list_files(rec["out_repo"], pid)
    for path, _ in files:
        hfread.download(rec["out_repo"], path, os.path.join(to, path[len(pid) + 1:]))
    print(f"{pid}: 結果 {len(files)} ファイルを {to} に")
    if ckpt != "none" and rec.get("ckpt"):
        repo, prefix = "/".join(rec["ckpt"].split("/")[:2]), "/".join(rec["ckpt"].split("/")[2:])
        cks = sorted((p, n) for p, n in hfread.list_files(repo, prefix) if p.endswith(".pt"))
        pick = cks if ckpt == "all" else latest_per_dir(cks)
        for path, n in pick:
            hfread.download(repo, path, os.path.join(to, "ckpt", path[len(prefix) + 1:]))
        print(f"{pid}: チェックポイント {len(pick)}/{len(cks)} 個（HF {rec['ckpt']}）")
    return to


def latest_per_dir(cks: list) -> list:
    best: dict = {}
    for p, n in cks:
        d = os.path.dirname(p)
        if d not in best or p > best[d][0]:
            best[d] = (p, n)
    return sorted(best.values())


def down(pid: str, no_fetch: bool = False) -> int:
    if not no_fetch:
        try:
            fetch(pid)
        except Exception as e:   # noqa: BLE001  取れなくても必ず消す
            print(f"{pid}: 結果の取得に失敗（消すのは続ける）: {api.redact(e)}")
    try:
        api.delete_instance(pid)
        print(f"{pid}: 削除した")
    except api.ApiError as e:
        if "404" not in str(e):
            print(f"{pid}: 削除に失敗: {api.redact(e)}")
            return 1
        print(f"{pid}: もう無い")
        finalize(pid)
        return 0
    finalize(pid, ended=time.time())
    return 0


def decide(rec: dict, inst: dict | None, st: dict | None, done: bool, now: float,
           load_max_min: float, no_status_min: float) -> str:
    """check の判断（純粋な関数。テストあり）。返り値: "" / over / stopped / done / stuck / mute。"""
    if inst is None:
        return ""
    created = float(rec.get("created") or now)
    hrs = (now - created) / 3600
    if hrs > float(rec.get("max_hours") or 1e9) or cost_until(dict(rec, max_usd=1e9), now) > float(rec.get("max_usd") or 1e9):
        return "over"
    s = api.status_of(inst)
    if s in ("exited", "stopped"):
        return "stopped"
    seen = isinstance(st, dict) and st.get("pod") == inst_pid(inst)
    if done and seen and now - float(st.get("at") or now) > float(rec.get("keep_alive_min", 2)) * 60 + 600:
        return "done"
    if not seen and not rec.get("running_seen") and s in ("loading", "created") and now - created > load_max_min * 60:
        return "stuck"
    if not seen and not rec.get("status_seen") and rec.get("running_seen") and now - float(rec["running_seen"]) > no_status_min * 60:
        return "mute"
    return ""


def inst_pid(inst: dict) -> str:
    return f"{api.PREFIX}{inst.get('id')}"


def check(load_max_min: float = 15, no_status_min: float = 20, no_fetch: bool = False) -> int:
    recs = {k: v for k, v in state.gravy_records(state.load()).items() if not v.get("closed")}
    if not recs:
        print("閉じていない gravy の台の記録は無い")
    rc = 0
    for pid, rec in recs.items():
        try:
            inst = api.get_instance(pid)
        except api.ApiError as e:
            if "404" in str(e):
                print(f"{pid}: もう存在しない（結果を取り込み、費用を記録）")
                if not no_fetch:
                    try:
                        fetch(pid)
                    except Exception as e2:   # noqa: BLE001
                        print(f"  取得に失敗: {api.redact(e2)}")
                finalize(pid)
                continue
            print(f"{pid}: {api.redact(e)}")
            rc = 1
            continue
        now = time.time()
        if api.status_of(inst) == "running" and not rec.get("running_seen"):
            rec = state.update(pid, running_seen=now)
        st = _hf_json(rec, pid, "status.json")
        if isinstance(st, dict) and st.get("pod") == pid and not rec.get("status_seen"):
            rec = state.update(pid, status_seen=now)
        done = (_hf_text(rec, pid, "DONE") or "").strip() == pid
        if not rec.get("out_repo") or not hfread.have_token():
            no_status = 0   # 状態を読めないときは「届かない」で消さない
        else:
            no_status = no_status_min
        why = decide(rec, inst, st, done, now, load_max_min, no_status or 1e9)
        print(f"{pid} {rec.get('name')} {api.status_of(inst)} {(now - rec['created']) / 3600:.2f}h "
              f"~${cost_until(rec, now):.2f} (max {rec.get('max_hours')}h ${rec.get('max_usd')}) "
              f"{(st or {}).get('state', '-')} {why}")
        if why:
            if why == "stuck":
                state.add_bad_machine(rec.get("machine_id") or inst.get("machine_id"), "動き出さない（イメージの取得）", pid)
            if not no_fetch and why != "stuck":
                try:
                    fetch(pid)
                except Exception as e:   # noqa: BLE001
                    print(f"  取得に失敗（消すのは続ける）: {api.redact(e)}")
            if down(pid, no_fetch=True):
                rc = 1
    return rc


def status(pid: str) -> int:
    rec = _rec(pid)
    try:
        inst = api.get_instance(pid)
        print(f"{pid} {inst.get('label')} {api.status_of(inst)} ${inst.get('dph_total')}/h "
              f"{inst.get('gpu_name')} vCPU {inst.get('cpu_cores_effective')} machine {inst.get('machine_id')}")
    except api.ApiError as e:
        print(f"{pid}: {api.redact(e)}")
    if rec:
        now = time.time()
        print(f"  記録: 作成から {(now - rec['created']) / 60:.0f} 分、~${cost_until(rec, now):.2f}"
              f"（上限 {rec.get('max_hours')}h ${rec.get('max_usd')}）final_cost={rec.get('final_cost')}")
    for f in ("status.json", "setup.txt", "results.json", "ckpt_synced.json", "self_delete.txt", "slow_host.txt"):
        t = _hf_text(rec, pid, f)
        if t:
            print(f"  {f}: {t.strip()[:600]}")
    if not rec.get("out_repo"):
        print("  （HF に写していない台なので台の中の状態は読めない）")
    return 0


def logs(pid: str, n: int, file: str) -> int:
    t = _hf_text(_rec(pid), pid, file)
    if t is None:
        print(f"{pid}/{file} は HF にまだ無い（大きいファイルは最大 10 分遅れ）")
        return 1
    print("\n".join(t.splitlines()[-n:]))
    return 0


def ls() -> int:
    try:
        insts = api.list_instances()
    except api.ApiError as e:
        print(f"一覧を取れない: {api.redact(e)}")
        return 1
    print(f"Vast に残っている台: {len(insts)}")
    for i in insts:
        print(f"  {inst_pid(i)} {i.get('label')} {api.status_of(i)} ${i.get('dph_total')}/h {i.get('gpu_name')}")
    open_recs = {k: v for k, v in state.gravy_records(state.load()).items() if not v.get("closed")}
    print(f"閉じていない gravy の記録: {len(open_recs)}" + ("（check で片付ける）" if open_recs else ""))
    for k, v in open_recs.items():
        print(f"  {k} {v.get('name')} 作成 {time.strftime('%m-%d %H:%M', time.gmtime(v['created']))}Z 上限 ${v.get('max_usd')}")
    s = state.load()
    print(f"今月の費用（pods.json 全体、iar-simu を含む）: ${state.month_spend(s):.2f}")
    return 0


def main(argv=None) -> int:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sp = p.add_subparsers(dest="cmd", required=True)
    sp.add_parser("ls")
    for c in ("status", "down"):
        x = sp.add_parser(c)
        x.add_argument("pod_id")
        if c == "down":
            x.add_argument("--no-fetch", action="store_true")
    x = sp.add_parser("logs")
    x.add_argument("pod_id")
    x.add_argument("-n", type=int, default=30)
    x.add_argument("--file", default="stdout.txt")
    x = sp.add_parser("fetch")
    x.add_argument("pod_id")
    x.add_argument("--to", default=None)
    x.add_argument("--ckpt", choices=("latest", "all", "none"), default="latest")
    x = sp.add_parser("check")
    x.add_argument("--load-max-min", type=float, default=15)
    x.add_argument("--no-status-min", type=float, default=20)
    x.add_argument("--no-fetch", action="store_true")
    a = p.parse_args(argv)
    if a.cmd == "ls":
        return ls()
    if a.cmd == "status":
        return status(a.pod_id)
    if a.cmd == "logs":
        return logs(a.pod_id, a.n, a.file)
    if a.cmd == "fetch":
        fetch(a.pod_id, a.to, a.ckpt)
        return 0
    if a.cmd == "down":
        return down(a.pod_id, a.no_fetch)
    return check(a.load_max_min, a.no_status_min, a.no_fetch)


if __name__ == "__main__":
    sys.exit(main())
