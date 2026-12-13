#!/usr/bin/env python3
"""Talishar の記録取り・fuzz など「CPU で待つ作業」を Vast.ai で借りた CPU の多い機械（箱）で回す。

iar-simu の scripts/cpubox.py を、このリポジトリ用に 1 ファイルで書き直したもの。違い:
- コードは GitHub から取らない。手元の git の任意の ref（push していないブランチでもよい。--dirty で作業中の変更も）を
  tar.gz にして HF に置き、箱はそれを取り出す。だから箱は push を待たずに使える。
- 箱の中の worker はこのファイル自身（起動台本に埋め込んで送る）。
- 結果は job の out/ を tar.gz にして返す（HF の LFS なので大きくてよい）。

指示と結果は HF の非公開データセット（REPO の gravy-tbox/<箱>/）でやり取りする（クラウドのセッションは 443 番しか出られない）:
  src/<sha>.tar.gz      コード（同じ中身なら使い回す）
  put/<id>/<名前>       job に渡す手元のファイル（チェックポイントなど）
  jobs/<id>.json        指示 {cmd, src, puts, timeout}
  results/<id>/         log.txt（実行中も約 5 分ごと）・rc・out.tar.gz（job の out/ の中身）
  status.json           箱の生存報告（約 3 分ごと）

使い方（VAST_API_KEY・HF_TOKEN（書き込み可）が要る。値は表示しない。手元に pip install huggingface_hub）:
  python3 scripts/tbox.py up --box t1 --max-hours 2 --max-usd 1.5            # 64 スレッド以上を 1 スレッドあたり最安で。約 3〜5 分で ready
  python3 scripts/tbox.py record --box t1 --ref claude/v11 --games 200 --seed0 100 --out traces_v11b/ -- --decks data/decks/mirror_1207
  python3 scripts/tbox.py run --box t1 --ref HEAD --cmd 'python3 tools/talishar/record.py --games 8 --jobs "$VCPUS" --out out/t --talishar "$TALISHAR_DIR"'
  python3 scripts/tbox.py wait --box t1 <id> && python3 scripts/tbox.py get --box t1 <id> --out /tmp/res/
  python3 scripts/tbox.py down --box t1        # 消す（--all で tbox- の全部）
  python3 scripts/tbox.py ls                   # 自分の Vast インスタンス（最後に必ず見る）

job の中: cwd はコードを展開した場所、out/ に書いたものが返る。環境変数 VCPUS（借りた出品のスレッド数）、TALISHAR_DIR
（tools/talishar/TALISHAR_COMMIT の版。job の src の版と違えばその版を取り出す）。up --full で rust と CPU 版 torch も入る（policy fuzz 用）。
止まり方: --max-hours（--max-usd を料金で割った時間と短い方）を過ぎるか、job が無いまま --idle-min 分で自分を消す。起動台本の見張りも期限＋10 分で消す。
job の環境変数からは HF・Vast の鍵を除く（job は root なので /proc から読めはする。HF_TOKEN はこのデータセットに書けるだけの
fine-grained token にする）。Vast の機械を借りるのはユーザーの承認の範囲で（2026-12-13「vast.aiに入金したのでできるだけ待ち時間を無くして」）。
TODO(PR #2 review 軽微): 同名の箱 2 台での job の取り合い（claim）、rc が 0/1 以外の record の結果を別の場所へ、最後の upload の
失敗時に out を残して再送、kill された局の Games/ の掃除、up の前の見積もり表示（--yes）、REPO が非公開かの確認。
"""
from __future__ import annotations

import argparse
import base64
import gzip
import io
import json
import os
import re
import shlex
import subprocess
import sys
import tarfile
import threading
import time
import urllib.error
import urllib.request

REPO = os.environ.get("TBOX_REPO", "sakazaki-r/iar-out")
PREFIX = "gravy-tbox"
LABEL = "tbox-"
IMAGE = "ubuntu:24.04"        # 手元と同じ PHP 8.3・Python 3.12
VAST = "https://console.vast.ai/api/v0"
TALISHAR_URL = "https://github.com/Talishar/Talishar"
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
HF_LOCK = threading.Lock()


# ---------------- HF ----------------
def _tok() -> str:
    t = os.environ.get("HF_TOKEN")
    if not t:
        sys.exit("HF_TOKEN が無い")
    return t


def _api():
    from huggingface_hub import HfApi
    return HfApi(token=_tok())


def base(box: str) -> str:
    return f"{PREFIX}/{box}"


def hf_put(files: dict, msg: str, tries: int = 5):
    """files: {repo 内のパス: bytes か手元のファイルのパス}。1 コミットで上げる（429・通信の失敗は待って繰り返す）。"""
    from huggingface_hub import CommitOperationAdd
    ops = [CommitOperationAdd(path_in_repo=k, path_or_fileobj=v) for k, v in files.items()]
    for i in range(tries):
        try:
            with HF_LOCK:
                return _api().create_commit(repo_id=REPO, repo_type="dataset", operations=ops, commit_message=msg)
        except Exception as e:  # noqa: BLE001
            if i == tries - 1:
                raise
            print(f"[hf] retry {i + 1}: {str(e)[:150]}", file=sys.stderr, flush=True)
            time.sleep(10 * (i + 1))


def hf_get(path: str) -> bytes | None:
    url = f"https://huggingface.co/datasets/{REPO}/resolve/main/{urllib.request.quote(path)}"
    req = urllib.request.Request(url, headers={"authorization": f"Bearer {_tok()}"})
    for i in range(4):
        try:
            with urllib.request.urlopen(req, timeout=120) as r:
                return r.read()
        except urllib.error.HTTPError as e:
            if e.code == 404:
                return None
            if i == 3:
                raise
        except (urllib.error.URLError, OSError):
            if i == 3:
                raise
        time.sleep(5 * (i + 1))


def hf_ls(path: str) -> list:
    try:
        return [x.path for x in _api().list_repo_tree(REPO, path_in_repo=path, repo_type="dataset")]
    except Exception as e:  # noqa: BLE001
        if "404" in str(e) or "not found" in str(e).lower():
            return []
        raise


# ---------------- Vast ----------------
def vast(method: str, path: str, body=None, api_base: str = VAST, key: str | None = None):
    key = key or os.environ.get("VAST_API_KEY")
    if not key:
        sys.exit("VAST_API_KEY が無い")
    req = urllib.request.Request(api_base + path, data=None if body is None else json.dumps(body).encode(), method=method,
                                 headers={"content-type": "application/json", "authorization": f"Bearer {key}",
                                          "user-agent": "gravy-tbox/1.0"})
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            raw = r.read()
            return json.loads(raw) if raw else None
    except urllib.error.HTTPError as e:
        raise RuntimeError(f"{method} {path} -> HTTP {e.code}: {e.read().decode(errors='replace')[:300]}") from None


def my_instances() -> list:
    r = vast("GET", "/instances/", api_base="https://console.vast.ai/api/v1") or {}
    return [x for x in r.get("instances") or [] if isinstance(x, dict)]


def offers(cores: int, max_price: float, disk: int) -> list:
    q = {"rentable": {"eq": True}, "rented": {"eq": False}, "verified": {"eq": True}, "reliability2": {"gte": 0.98},
         "cpu_cores_effective": {"gte": cores}, "cpu_ram": {"gte": 500 * cores}, "disk_space": {"gte": disk},
         "inet_down": {"gte": 200}, "inet_down_cost": {"lte": 0.01}, "inet_up_cost": {"lte": 0.01},
         "allocated_storage": disk, "dph_total": {"lte": max_price}, "order": [["dph_total", "asc"]],
         "type": "on-demand", "limit": 200}
    got = [o for o in (vast("POST", "/bundles/", q) or {}).get("offers") or [] if o.get("dph_total")]
    return sorted(got, key=lambda o: (float(o["dph_total"]) / float(o["cpu_cores_effective"]), float(o["dph_total"])))


BOOT = r"""
set -u
W=/root/box; mkdir -p $W; exec > >(tee -a $W/boot.log) 2>&1
echo "[boot] $(date -u +%FT%TZ)"
[ -z "${CONTAINER_ID:-}" ] && [ -n "${VAST_CONTAINERLABEL:-}" ] && export CONTAINER_ID="${VAST_CONTAINERLABEL#C.}"
selfdel() {
  echo "[boot] self-delete: $1"
  for i in 1 2 3 4 5 6 7 8 9 10; do
    B=$(curl -sS -m 60 -X DELETE -H "Authorization: Bearer ${CONTAINER_API_KEY:-}" "https://console.vast.ai/api/v0/instances/${CONTAINER_ID:-none}/" 2>/dev/null)
    echo "$B" | grep -q '"success": *true' && exit 0
    curl -sS -m 60 -X PUT -H "Authorization: Bearer ${CONTAINER_API_KEY:-}" -H "content-type: application/json" -d '{"state":"stopped"}' "https://console.vast.ai/api/v0/instances/${CONTAINER_ID:-none}/" >/dev/null 2>&1
    sleep 30
  done
}
rm -f /root/boot.sh   # 鍵の入った台本を job から読めないように（bash は開いたまま読み続ける）
trap 'selfdel "boot failed or worker exited"' EXIT
echo "$BOX_DEADLINE" > $W/deadline
( while :; do D=$(cat $W/deadline 2>/dev/null); [ -n "$D" ] || D=$BOX_DEADLINE; [ "$(date +%s)" -lt $((D + 600)) ] || break; sleep 60; done; selfdel deadline-watchdog ) &
WATCH=$!
export DEBIAN_FRONTEND=noninteractive
# IPv6 が通じないホストで pip（PyPI）・HF が止まるので IPv4 を優先する（apt・GitHub は通っても pip だけ止まった、12-13）
echo "precedence ::ffff:0:0/96 100" >> /etc/gai.conf
T0=$(date +%s)
for i in 1 2 3; do apt-get update -qq && apt-get install -y -qq --no-install-recommends ca-certificates curl git python3 python3-pip \
  php-cli php-mbstring php-xml php-curl php-zip php-gd php-intl php-sqlite3 build-essential >/dev/null && break; sleep 10; done
command -v php >/dev/null || exit 1
echo "[boot] apt $(( $(date +%s) - T0 ))s"
(git clone -q "$TALISHAR_URL" /root/Talishar && git -C /root/Talishar checkout -q "$TALISHAR_COMMIT" && echo "[boot] talishar $TALISHAR_COMMIT") &
TAL=$!
PIP="python3 -m pip install --progress-bar off --break-system-packages --root-user-action=ignore --disable-pip-version-check --timeout 20 --retries 2"
timeout 300 $PIP huggingface_hub numpy || exit 1
echo "[boot] pip $(( $(date +%s) - T0 ))s"
if [ "${BOX_FULL:-0}" = 1 ]; then
  ( $PIP torch --index-url https://download.pytorch.org/whl/cpu && echo "[boot] torch ok" ) &
  ( curl -sSf https://sh.rustup.rs | sh -s -- -y -q --profile minimal && echo "[boot] rust ok" ) &
fi
FULLPIDS=$(jobs -p | grep -v "^$WATCH$" | grep -v "^$TAL$" | tr '\n' ' ')
wait $TAL || exit 1
echo "$TBOX_PY" | base64 -d | gunzip > /root/tbox.py
python3 -c "
import sys, urllib.request as u, urllib.error as e
try:
    u.urlopen('https://huggingface.co/api/whoami-v2', timeout=30)
except e.HTTPError:
    pass
except Exception as x:
    sys.exit('[boot] HF unreachable: ' + type(x).__name__)
" || exit 1
for p in $FULLPIDS; do wait $p; done   # 見張り（WATCH）は待たない
echo "[boot] ready $(( $(date +%s) - T0 ))s"
unset TBOX_PY
export PATH=/root/.cargo/bin:$PATH
cd /root && python3 /root/tbox.py worker
"""


def boot_args(env: dict) -> list:
    lines = ["#!/bin/bash"] + [f"export {k}={shlex.quote(str(v))}" for k, v in env.items()] + [BOOT]
    b64 = base64.b64encode(gzip.compress("\n".join(lines).encode())).decode()
    return ["bash", "-c", f"echo {b64} | base64 -d | gunzip > /root/boot.sh && exec bash /root/boot.sh"]


def talishar_commit(tree: str = ROOT) -> str:
    return open(os.path.join(tree, "tools/talishar/TALISHAR_COMMIT")).read().strip()


def cmd_up(a):
    if any(x.get("label") == LABEL + a.box for x in my_instances()):
        sys.exit(f"箱 {a.box} はもうある（ls で確かめ、使うか down してから）")
    hf_put({f"{base(a.box)}/status.json": b'{"state": "booting", "t": 0}', f"{base(a.box)}/control.json": b"{}"}, "reset")
    offs = [o for o in offers(a.cores, a.max_price, a.disk) if str(o.get("machine_id")) not in set(a.avoid or [])
            and re.search(a.cpu, str(o.get("cpu_name") or ""))]
    if not offs:
        sys.exit(f"出品なし（{a.cores} スレッド以上・${a.max_price}/h 以下）")
    me = gzip.compress(open(os.path.abspath(__file__), "rb").read())
    tc = a.talishar or talishar_commit()
    for o in offs[:3]:
        price = float(o["dph_total"])
        hours = min(a.max_hours, a.max_usd / price)
        env = {"HF_TOKEN": _tok(), "TBOX_REPO": REPO, "BOX": a.box, "BOX_DEADLINE": str(int(time.time() + hours * 3600)),
               "BOX_IDLE_MIN": str(a.idle_min), "BOX_SINCE": str(int(time.time())), "PRICE_PER_HR": str(price),
               "VCPUS": str(int(o["cpu_cores_effective"])), "TALISHAR_URL": TALISHAR_URL, "TALISHAR_COMMIT": tc,
               "BOX_FULL": "1" if a.full else "0", "BOX_MAX_JOBS": str(a.max_jobs), "TBOX_PY": base64.b64encode(me).decode()}
        body = dict(client_id="me", image=IMAGE, disk=a.disk, label=(LABEL + a.box)[:60], runtype="args", args=boot_args(env))
        try:
            r = vast("PUT", f"/asks/{int(o['id'])}/", body) or {}
        except RuntimeError as e:
            if not re.search(r"HTTP 4\d\d\b", str(e)):
                sys.exit(f"借りられたか分からない（{str(e)[:200]}）。ls で確かめ、あれば down")
            print(f"借りられない（次へ）: {e}"[:300])
            continue
        if r.get("success") and r.get("new_contract"):
            cid = r["new_contract"]
            print(f"起動: vast-{cid} box={a.box} ${price:.3f}/h {int(o['cpu_cores_effective'])} スレッド {o.get('cpu_name')} "
                  f"RAM {int(o.get('cpu_ram', 0) / 1000)}GB 最長 {hours:.2f}h（上限 ${price * hours:.2f}） machine={o.get('machine_id')}",
                  flush=True)
            if a.wait_ready and not wait_ready(a.box, a.wait_ready, cid):
                if not delete_until_gone(cid):
                    sys.exit(f"vast-{cid} を消せない（課金が続く）。down --box {a.box} と ls で確かめる")
                print(f"{a.wait_ready:.0f} 分で ready にならない → 削除し、machine {o.get('machine_id')} を避けて借り直す", flush=True)
                a.avoid = list(a.avoid or []) + [str(o.get("machine_id"))]
                a.tries -= 1
                if a.tries <= 0:
                    sys.exit("借り直しの回数を使い切った（ls で残りが無いか確かめる）")
                return cmd_up(a)
            return
        print(f"失敗: {json.dumps(r)[:200]}")
    sys.exit("起動できなかった")


def wait_ready(box: str, minutes: float, cid) -> bool:
    end = time.time() + minutes * 60
    while time.time() < end:
        time.sleep(20)
        try:
            b = hf_get(f"{base(box)}/status.json")
        except Exception:  # noqa: BLE001
            continue
        if b and json.loads(b).get("t", 0) > 0 and str(json.loads(b).get("id")) == str(cid):
            s = json.loads(b)
            print(f"ready（vcpus {s.get('vcpus')}、準備 {s.get('boot_s')} 秒）", flush=True)
            return True
    return False


def delete_until_gone(cid) -> bool:
    for _ in range(6):
        try:
            vast("DELETE", f"/instances/{cid}/")
        except Exception as e:  # noqa: BLE001
            if "404" not in str(e):
                print(f"[down] retry: {str(e)[:150]}", flush=True)
        time.sleep(10)
        try:
            if not any(str(x.get("id")) == str(cid) for x in my_instances()):
                return True
        except Exception:  # noqa: BLE001
            pass
    return False


def cmd_ls(a):
    xs = my_instances()
    if not xs:
        print("インスタンスなし")
    for x in xs:
        up_h = (time.time() - float(x.get("start_date") or time.time())) / 3600
        print(f"vast-{x.get('id')} {x.get('label')} {x.get('actual_status')} ${float(x.get('dph_total') or 0):.3f}/h "
              f"{x.get('cpu_cores_effective')} スレッド 起動 {time.strftime('%m-%d %H:%M', time.gmtime((x.get('start_date') or 0) + 9 * 3600))} JST "
              f"（{up_h:.2f}h、約 ${up_h * float(x.get('dph_total') or 0):.2f}）")


def cmd_down(a):
    if not a.box and not a.all:
        sys.exit("--box か --all を指定")
    hit = [x for x in my_instances() if (a.all and str(x.get("label", "")).startswith(LABEL)) or x.get("label") == LABEL + str(a.box)]
    if not hit:
        print("消すものなし")
    for x in hit:
        ok = delete_until_gone(x["id"])
        print(f"{'削除' if ok else '削除できない（ls で確かめる）'}: vast-{x['id']} {x.get('label')}")


def cmd_extend(a):
    """箱の寿命を「今から --hours 時間」に、無仕事で消えるまでを --idle-min 分にする（約 3 分で箱が読む）。"""
    b = hf_get(f"{base(a.box)}/status.json")
    if b is None:
        sys.exit("status.json が無い")
    s = json.loads(b)
    total = float(s.get("usd_so_far") or 0) + float(s.get("price") or 0) * a.hours
    if total > a.max_usd:
        sys.exit(f"延ばすと合計 ${total:.2f} で --max-usd ${a.max_usd} を超える")
    c = {"deadline": time.time() + a.hours * 3600}
    if a.idle_min:
        c["idle_min"] = a.idle_min
    if c["deadline"] < time.time() + float(s.get("deadline_in_min") or 0) * 60:
        print("注意: 今の期限より短いので期限は変わらない（延ばすだけ）")
    hf_put({f"{base(a.box)}/control.json": json.dumps(c).encode()}, "extend")
    print(f"延長: {time.strftime('%m-%d %H:%M', time.gmtime(c['deadline'] + 9 * 3600))} JST まで、無仕事 {a.idle_min or '（変えない）'} 分で削除、"
          f"この箱の合計見込み ${total:.2f}")


def cmd_status(a):
    b = hf_get(f"{base(a.box)}/status.json")
    if b is None:
        sys.exit("status.json が無い")
    s = json.loads(b)
    s["age_s"] = int(time.time() - s.get("t", 0))
    print(json.dumps(s, ensure_ascii=False))


def cmd_logs(a):
    """箱の標準出力（準備の様子）を Vast から取る。"""
    hit = [x for x in my_instances() if x.get("label") == LABEL + str(a.box)]
    if not hit:
        sys.exit("インスタンスなし")
    r = vast("PUT", f"/instances/request_logs/{hit[0]['id']}/", {"tail": str(a.tail)}) or {}
    for _ in range(10):
        time.sleep(3)
        try:
            print(urllib.request.urlopen(r["result_url"], timeout=30).read().decode(errors="replace"))
            return
        except (urllib.error.URLError, KeyError):
            continue
    sys.exit("ログを取れなかった")


def pack_src(repo: str, ref: str, dirty: bool) -> tuple[str, bytes]:
    """手元の git の ref を tar.gz に（--dirty なら作業中の変更も。追跡していないファイルは入らない）。"""
    git = ["git", "-C", repo]
    if dirty:
        head = subprocess.run(git + ["rev-parse", "HEAD"], capture_output=True, text=True, check=True).stdout.strip()
        if subprocess.run(git + ["rev-parse", ref], capture_output=True, text=True, check=True).stdout.strip() != head:
            sys.exit("--dirty は HEAD の作業中の変更だけ送れる（--ref に HEAD 以外を指定しない）")
        r = subprocess.run(git + ["stash", "create"], capture_output=True, text=True)
        if r.returncode:
            sys.exit(f"git stash create が失敗: {r.stderr[:200]}")
        ref = r.stdout.strip() or ref   # 変更が無ければ空 → HEAD のまま
    sha = subprocess.run(git + ["rev-parse", ref + "^{tree}"], capture_output=True, text=True, check=True).stdout.strip()
    tar = subprocess.run(git + ["archive", "--format=tar.gz", ref], capture_output=True, check=True).stdout
    return sha, tar


def submit(a, cmd: str) -> str:
    jid = a.id or time.strftime("%m%d-%H%M%S", time.gmtime()) + f"-{os.urandom(3).hex()}"
    if hf_get(f"{base(a.box)}/jobs/{jid}.json") is not None:
        sys.exit(f"id {jid} は使用済み")
    sha, tar = pack_src(a.repo, a.ref, a.dirty)
    files = {}
    if hf_get(f"{PREFIX}/src/{sha}.tar.gz.ok") is None:
        files[f"{PREFIX}/src/{sha}.tar.gz"] = tar
        files[f"{PREFIX}/src/{sha}.tar.gz.ok"] = b"1"
    puts = []
    for p in a.put or []:
        local, _, dest = p.partition(":")
        dest = dest or os.path.basename(local)
        files[f"{base(a.box)}/put/{jid}/{dest}"] = local
        puts.append(dest)
    job = {"id": jid, "src": sha, "cmd": cmd, "timeout": a.timeout, "puts": puts, "t": time.time()}
    files[f"{base(a.box)}/jobs/{jid}.json"] = json.dumps(job).encode()
    hf_put(files, f"job {jid}")
    print(f"job {jid}（src {sha[:10]}、{len(tar) // 1024} KB）", flush=True)
    return jid


def cmd_run(a):
    print(submit(a, a.cmd))


def wait_job(box: str, jid: str, timeout: float, poll: float, tail: int) -> str | None:
    end = time.time() + timeout
    rb = f"{base(box)}/results/{jid}"
    rc = None
    while time.time() < end:
        rc = hf_get(f"{rb}/rc")
        if rc is not None:
            break
        time.sleep(poll)
    log = (hf_get(f"{rb}/log.txt") or b"").decode(errors="replace")
    print(log[-tail:])
    rc = rc.decode().strip() if rc is not None else None
    print(f"rc={rc if rc is not None else '（まだ終わっていない）'}", flush=True)
    return rc


def cmd_wait(a):
    rc = wait_job(a.box, a.id, a.timeout, a.poll, a.tail)
    sys.exit(0 if rc == "0" else 1)


def get_out(box: str, jid: str, out: str) -> int:
    b = hf_get(f"{base(box)}/results/{jid}/out.tar.gz")
    if b is None:
        sys.exit("out.tar.gz が無い（job が out/ に何も書かなかったか、まだ終わっていない）")
    os.makedirs(out, exist_ok=True)
    with tarfile.open(fileobj=io.BytesIO(b), mode="r:gz") as t:
        t.extractall(out, filter="data")
        n = len([m for m in t.getmembers() if m.isfile()])
    print(f"{out} に {n} ファイル（{len(b) // 1024} KB）", flush=True)
    return n


def cmd_get(a):
    get_out(a.box, a.id, a.out)


def cmd_record(a):
    """record.py を箱の全スレッドで回し、終わったら --out に g*.jsonl を取ってくる。"""
    extra = " ".join(shlex.quote(x) for x in a.rest)
    cmd = (f'python3 tools/talishar/record.py --games {a.games} --seed0 {a.seed0} --jobs {a.jobs or '"$VCPUS"'} '
           f'--out out/traces --talishar "$TALISHAR_DIR" {extra}')
    t0 = time.time()
    jid = submit(a, cmd)
    rc = wait_job(a.box, jid, a.timeout + 600, 15, 1500)
    if rc is None:
        sys.exit(f"終わらない（job {jid}）。wait / get で後から取れる")
    get_out(a.box, jid, a.out)
    print(f"{a.games} 局: 投入から受け取りまで {(time.time() - t0) / 60:.1f} 分（rc={rc}）")
    sys.exit(0 if rc == "0" else 1)


FUZZ_SETUP = ("(command -v cargo >/dev/null || [ -x $HOME/.cargo/bin/cargo ] || (curl -sSf https://sh.rustup.rs | sh -s -- -y -q --profile minimal)) && "
              "export PATH=$HOME/.cargo/bin:$PATH CARGO_TARGET_DIR=/root/cargo-target/$SRC_SHA && "
              "(python3 -c 'import torch, numpy' 2>/dev/null || python3 -m pip install -q --break-system-packages --root-user-action=ignore numpy "
              "torch --index-url https://download.pytorch.org/whl/cpu) && "
              "(cd engine && cargo build --release -q -j \"$VCPUS\" --bin policy_serve) && ")


def cmd_fuzz(a):
    """policy_fuzz.py（方策の手で Talishar とエンジンを照合）を箱の全スレッドで回し、結果を --out に取ってくる。
    rust・CPU 版 torch が無ければ job の中で入れる（初回だけ約 1〜2 分。ビルドは /root/cargo-target を job 間で使い回す）。"""
    a.put = list(a.put or []) + [f"{a.ckpt}:ckpt.pt"]
    extra = " ".join(shlex.quote(x) for x in a.rest)
    cmd = (FUZZ_SETUP + f'python3 tools/talishar/policy_fuzz.py --ckpt ckpt.pt --engine "$CARGO_TARGET_DIR/release/policy_serve" '
           f'--games {a.games} --seed0 {a.seed0} --jobs "${{JOBS:-$VCPUS}}" --out out/fuzz --talishar "$TALISHAR_DIR" {extra}')
    if a.jobs:
        cmd = f"JOBS={a.jobs}; " + cmd
    t0 = time.time()
    jid = submit(a, cmd)
    rc = wait_job(a.box, jid, a.timeout + 600, 15, 3000)
    if rc is None:
        sys.exit(f"終わらない（job {jid}）。wait / get で後から取れる")
    get_out(a.box, jid, a.out)
    print(f"fuzz {a.games} 局: 投入から受け取りまで {(time.time() - t0) / 60:.1f} 分（rc={rc}）")
    sys.exit(0 if rc == "0" else 1)


# ---------------- 箱の中 ----------------
class Worker:
    def __init__(self):
        self.box = os.environ["BOX"]
        self.b = base(self.box)
        self.deadline = float(os.environ["BOX_DEADLINE"])
        self.idle = float(os.environ.get("BOX_IDLE_MIN", "30")) * 60
        self.price = float(os.environ.get("PRICE_PER_HR", "0"))
        self.since = float(os.environ.get("BOX_SINCE", "0"))
        self.t0 = time.time()
        self.last_busy = time.time()
        self.seen: set = set()
        self.running: dict = {}
        self.done: dict = {}
        self.lock = threading.Lock()
        self.tal_lock = threading.Lock()
        self.dying = False
        self.max_jobs = int(os.environ.get("BOX_MAX_JOBS", "1"))
        self.procs: dict = {}

    def status(self, state: str):
        s = {"t": time.time(), "state": state, "box": self.box, "id": os.environ.get("CONTAINER_ID"),
             "vcpus": int(os.environ.get("VCPUS", "0")), "nproc": os.cpu_count(), "load": round(os.getloadavg()[0], 1),
             "running": sorted(self.running), "done": self.done, "price": self.price,
             "usd_so_far": round(self.price * (time.time() - self.since) / 3600, 3),
             "boot_s": int(self.t0 - self.since), "deadline_in_min": int((self.deadline - time.time()) / 60)}
        try:
            hf_put({f"{self.b}/status.json": json.dumps(s).encode()}, f"status {state}", tries=2)
        except Exception as e:  # noqa: BLE001
            print(f"[status] {e}", flush=True)

    def talishar_for(self, wt: str) -> str:
        """job の Talishar。メモリ上（/dev/shm）の写しを返す: Talishar は 1 手ごとに Games/ へ書くので、ディスクだと
        並列で取り合って遅い（192 スレッドの箱で 96 局 134 秒 → /dev/shm で 23 秒、12-13）。"""
        p = os.path.join(wt, "tools/talishar/TALISHAR_COMMIT")
        want = open(p).read().strip() if os.path.exists(p) else os.environ["TALISHAR_COMMIT"]
        with self.tal_lock:
            src = "/root/Talishar"
            if want != os.environ["TALISHAR_COMMIT"]:
                subprocess.run(["git", "fetch", "-q", "origin", want], cwd="/root/Talishar")
            shm = f"/dev/shm/tal/{want}"
            if os.path.isdir(shm):
                return shm
            try:
                st = os.statvfs("/dev/shm")
                if st.f_bavail * st.f_frsize < 1 << 30:
                    raise OSError("/dev/shm が 1GB 未満")
                # git worktree で作る（.git が残り、record.py の talishar_commit が版を記録できる）
                subprocess.run(["git", "worktree", "add", "-f", "--detach", shm, want], cwd="/root/Talishar", check=True,
                               capture_output=True)
                return shm
            except (OSError, subprocess.CalledProcessError) as e:
                print(f"[talishar] /dev/shm に置けない（ディスクのまま）: {e}", flush=True)
                if want == os.environ["TALISHAR_COMMIT"]:
                    return src
                d = f"/root/talishar/{want}"
                if not os.path.isdir(d):
                    subprocess.run(["git", "worktree", "add", "-f", "--detach", d + ".tmp", want], cwd="/root/Talishar", check=True)
                    os.rename(d + ".tmp", d)
                return d

    def job_env(self, tal: str, src: str) -> dict:
        env = {k: v for k, v in os.environ.items() if k not in ("HF_TOKEN", "CONTAINER_API_KEY", "TBOX_PY")}
        env.update(TALISHAR_DIR=tal, PYTHONUNBUFFERED="1", SRC_SHA=src)
        return env

    def upload(self, jid: str, log: str, rc=None, wt: str | None = None):
        files = {f"{self.b}/results/{jid}/log.txt": open(log, "rb").read()[-4_000_000:]}
        if rc is not None:
            out = os.path.join(wt or "", "out")
            if wt and os.path.isdir(out) and os.listdir(out):
                tgz = f"/root/w/{jid}.out.tar.gz"
                with tarfile.open(tgz, "w:gz") as t:
                    t.add(out, arcname=".")
                files[f"{self.b}/results/{jid}/out.tar.gz"] = tgz
            files[f"{self.b}/results/{jid}/rc"] = f"{rc}\n".encode()
        hf_put(files, f"result {jid} rc={rc}", tries=2 if rc is None else 6)

    def run_job(self, job: dict):
        jid = job["id"]
        wt, log = f"/root/w/{jid}", f"/root/w/{jid}.log"
        rc = None
        os.makedirs(wt, exist_ok=True)
        try:
            with open(log, "ab") as lf:
                try:
                    t0 = time.time()
                    src = hf_get(f"{PREFIX}/src/{job['src']}.tar.gz")
                    if src is None:
                        raise RuntimeError(f"src {job['src']} が HF に無い")
                    with tarfile.open(fileobj=io.BytesIO(src), mode="r:gz") as t:
                        t.extractall(wt, filter="data")
                    for name in job.get("puts") or []:
                        b = hf_get(f"{self.b}/put/{jid}/{name}")
                        if b is None:
                            raise RuntimeError(f"put {name} が無い")
                        os.makedirs(os.path.dirname(os.path.join(wt, name)) or wt, exist_ok=True)
                        open(os.path.join(wt, name), "wb").write(b)
                    tal = self.talishar_for(wt)
                    os.makedirs(os.path.join(wt, "out"), exist_ok=True)
                    lf.write(f"[tbox] {jid} src={job['src'][:10]} 準備 {time.time() - t0:.0f}s "
                             f"start {time.strftime('%FT%TZ', time.gmtime())} vcpus={os.environ.get('VCPUS')}\n$ {job['cmd']}\n".encode())
                    lf.flush()
                    t1 = time.time()
                    p = subprocess.Popen(["bash", "-c", job["cmd"]], cwd=wt, stdout=lf, stderr=subprocess.STDOUT,
                                         start_new_session=True, env=self.job_env(tal, job["src"]))
                    self.procs[jid] = p
                    end = time.time() + float(job.get("timeout") or 3600)
                    last = time.time()
                    while p.poll() is None:
                        time.sleep(3)
                        if time.time() > end:
                            os.killpg(p.pid, 9)
                            lf.write(b"\n[tbox] timeout\n")
                        if time.time() - last > 300:
                            last = time.time()
                            try:
                                lf.flush()
                                self.upload(jid, log)
                            except Exception as e:  # noqa: BLE001
                                print(f"[upload] {e}", flush=True)
                    rc = "deadline" if self.dying else p.returncode
                    lf.write(f"\n[tbox] end rc={rc} 実行 {time.time() - t1:.0f}s {time.strftime('%FT%TZ', time.gmtime())}\n".encode())
                except Exception as e:  # noqa: BLE001
                    lf.write(f"\n[tbox] error: {e}\n".encode())
                    rc = 255
            for i in range(4):
                try:
                    self.upload(jid, log, rc, wt)
                    break
                except Exception as e:  # noqa: BLE001
                    print(f"[upload final] {e}", flush=True)
                    time.sleep(20 * (i + 1))
            subprocess.run(["rm", "-rf", wt, f"/root/w/{jid}.out.tar.gz"])
        finally:
            with self.lock:
                self.procs.pop(jid, None)
                self.running.pop(jid, None)
                self.done[jid] = rc
                self.last_busy = time.time()

    def poll(self):
        for path in hf_ls(f"{self.b}/jobs"):
            name = path.rsplit("/", 1)[-1]
            if not name.endswith(".json") or name in self.seen:
                continue
            if len(self.running) >= self.max_jobs:   # record・fuzz は全スレッドを使うので、既定は 1 本ずつ（残りは待つ）
                return
            raw = hf_get(path)
            if raw is None:
                continue
            self.seen.add(name)
            job = json.loads(raw)
            if float(job.get("t") or 0) < self.since or hf_get(f"{self.b}/results/{job['id']}/rc") is not None:
                continue   # 前の同名の箱のもの
            with self.lock:
                self.running[job["id"]] = job["cmd"][:200]
            threading.Thread(target=self.run_job, args=(job,), daemon=True).start()
            print(f"[job] {job['id']} {job['cmd'][:120]}", flush=True)

    def self_delete(self, why: str):
        self.dying = True
        for p in list(self.procs.values()):   # 走っている job を止め、run_job が rc=deadline とログを上げるのを待つ
            try:
                os.killpg(p.pid, 9)
            except OSError:
                pass
        t = time.time() + 120
        while self.running and time.time() < t:
            time.sleep(5)
        self.status(f"deleting: {why}")
        cid = os.environ.get("CONTAINER_ID") or os.environ.get("VAST_CONTAINERLABEL", "").removeprefix("C.")
        try:
            vast("DELETE", f"/instances/{cid}/", key=os.environ.get("CONTAINER_API_KEY", "none"))
        except Exception as e:  # noqa: BLE001  起動台本の trap が繰り返す
            print(f"[self-delete] {e}", flush=True)

    def control(self):
        """extend が置く control.json で寿命・無仕事の時間を変える（期限は延ばすだけ）。"""
        b = hf_get(f"{self.b}/control.json")
        if not b:
            return
        c = json.loads(b)
        if float(c.get("deadline") or 0) > self.deadline:
            self.deadline = float(c["deadline"])
            try:
                open("/root/box/deadline", "w").write(str(int(self.deadline)))
            except OSError:
                pass
        if c.get("idle_min"):
            self.idle = float(c["idle_min"]) * 60

    def main(self):
        self.status("ready")
        last_status = time.time()
        while True:
            try:
                self.poll()
            except Exception as e:  # noqa: BLE001
                print(f"[poll] {e}", flush=True)
            now = time.time()
            if self.running:
                self.last_busy = now
            if now > self.deadline:
                return self.self_delete("deadline")
            if not self.running and now - self.last_busy > self.idle:
                return self.self_delete("idle")
            if now - last_status > 180:
                last_status = now
                try:
                    self.control()
                except Exception as e:  # noqa: BLE001
                    print(f"[control] {e}", flush=True)
                self.status("busy" if self.running else "ready")
            time.sleep(10)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sp = ap.add_subparsers(dest="action", required=True)
    u = sp.add_parser("up")
    u.add_argument("--box", required=True)
    u.add_argument("--max-hours", type=float, required=True)
    u.add_argument("--max-usd", type=float, required=True)
    u.add_argument("--cores", type=int, default=64, help="cpu_cores_effective（スレッド数）の下限")
    u.add_argument("--max-price", type=float, default=0.8, help="$/h の上限")
    u.add_argument("--cpu", default="", help="CPU 名の正規表現（例: '9950X|7950X'。1 局の速さはクロックで決まる）")
    u.add_argument("--disk", type=int, default=30)
    u.add_argument("--idle-min", type=float, default=30)
    u.add_argument("--max-jobs", type=int, default=1, help="同時に走らせる job の数（record・fuzz は全スレッドを使うので既定 1）")
    u.add_argument("--full", action="store_true", help="rust と CPU 版 torch も入れる（policy fuzz 用。準備が数分延びる）")
    u.add_argument("--talishar", default="", help="既定は手元の tools/talishar/TALISHAR_COMMIT")
    u.add_argument("--wait-ready", type=float, default=12, help="この分数で ready にならなければ消して借り直す（0 で待たない）")
    u.add_argument("--tries", type=int, default=2)
    u.add_argument("--avoid", action="append")
    sp.add_parser("ls")
    d = sp.add_parser("down")
    d.add_argument("--box")
    d.add_argument("--all", action="store_true")
    e = sp.add_parser("extend")
    e.add_argument("--box", required=True)
    e.add_argument("--hours", type=float, required=True, help="今からの寿命")
    e.add_argument("--max-usd", type=float, required=True, help="この箱の合計の上限（超えるなら延ばさない）")
    e.add_argument("--idle-min", type=float, default=None, help="無仕事で消えるまでの分（指定したときだけ変える）")
    s = sp.add_parser("status")
    s.add_argument("--box", required=True)
    lg = sp.add_parser("logs")
    lg.add_argument("--box", required=True)
    lg.add_argument("--tail", type=int, default=80)
    for name in ("run", "record", "fuzz"):
        r = sp.add_parser(name)
        r.add_argument("--box", required=True)
        r.add_argument("--repo", default=os.getcwd(), help="コードを取る手元の git（既定: 今のディレクトリ）")
        r.add_argument("--ref", default="HEAD", help="手元の ref（push していなくてよい）")
        r.add_argument("--dirty", action="store_true", help="作業中の（コミットしていない）変更も送る")
        r.add_argument("--put", action="append", help="手元のファイルを job に渡す（手元:job 内の相対パス）")
        r.add_argument("--timeout", type=float, default=3600)
        r.add_argument("--id", default="")
        if name == "run":
            r.add_argument("--cmd", required=True)
        else:
            if name == "fuzz":
                r.add_argument("--ckpt", required=True, help="手元のチェックポイント（job には ckpt.pt で渡る）")
            r.add_argument("--games", type=int, required=True)
            r.add_argument("--seed0", type=int, required=True)
            r.add_argument("--jobs", type=int, default=0, help="並列数（既定: 箱のスレッド数）")
            r.add_argument("--out", required=True, help="結果（record は g*.jsonl、fuzz は g*.json・mismatch_*.json）を置く手元のディレクトリ")
            r.add_argument("rest", nargs=argparse.REMAINDER, help="-- の後は record.py / policy_fuzz.py にそのまま渡す")
    w = sp.add_parser("wait")
    w.add_argument("--box", required=True)
    w.add_argument("id")
    w.add_argument("--timeout", type=float, default=3600)
    w.add_argument("--poll", type=float, default=15)
    w.add_argument("--tail", type=int, default=3000)
    g = sp.add_parser("get")
    g.add_argument("--box", required=True)
    g.add_argument("id")
    g.add_argument("--out", required=True)
    sp.add_parser("worker")
    a = ap.parse_args(argv)
    if a.action in ("record", "fuzz") and a.rest[:1] == ["--"]:
        a.rest = a.rest[1:]
    if a.action == "worker":
        return Worker().main()
    globals()["cmd_" + a.action](a)


if __name__ == "__main__":
    main()
