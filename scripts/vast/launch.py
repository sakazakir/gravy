"""Vast.ai の GPU を借りて、指定のコミットで任意のコマンド（学習・予行）を回し、終わったら台が自分で消える。

    python3 -m scripts.vast.launch --max-hours 0.75 --budget 0.5 --cmd-file scripts/vast/dryrun_job.sh --dry-run
    python3 -m scripts.vast.launch --max-hours 6 --budget 4 --name g-main1 \\
        --cmd 'python3 -m train.run --env gravy --out "$OUT/run" --threads "$VCPUS" --amp --iters 100000 --ckpt-every 50 --keep 0'

**--dry-run を外すと課金が始まる**（プロジェクトの決まり: 見積もりを出してユーザーが「進めて」と言うまで外さない）。
--cmd は台の中でリポジトリの根から bash -c で走る。$OUT（結果の置き場所。HF に写る）と $VCPUS（借りた台の vCPU）が使える。
チェックポイント（$OUT の下の ckpt_*.pt）は出たらすぐ HF に逃がす（sync.py）。使い方の全体は scripts/README.md。
"""
from __future__ import annotations

import argparse
import base64
import gzip
import json
import os
import re
import shlex
import subprocess
import sys
import time
import urllib.error
import urllib.request

from . import api, hfread, state

HERE = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.dirname(os.path.dirname(HERE))
DEFAULT_REPO = "sakazakir/gravy"
# 公式の PyTorch イメージ（runtime 版、約 4.5GB）。CUDA 12.8 なので RTX 5090（sm_120）でも動く。cargo のリンク用の gcc は台で入れる
DEFAULT_IMAGE = "pytorch/pytorch:2.9.1-cuda12.8-cudnn9-runtime"
OUT_REPO = "sakazaki-r/iar-out"       # iar-simu と同じ結果の複製先（iar-simu の check も同じ場所を読む）
CKPT_REPO = "sakazaki-r/iar-ckpt"     # iar-simu と同じチェックポイントの退避先。このリポジトリの分は gravy/<run>/ の下
LOAD_MARGIN_SEC = 600                 # 作成から台の中の台本が始まるまで（イメージの取得。課金はされるが台の中では数えられない）
HARD_EXTRA_SEC = 120                  # 台の中の最後の見張り: MAX_SEC＋これで何があっても自分を消す（pod.sh と同じ値）
END_MARGIN_SEC = 300 + 120            # コマンドの後の最後の同期（最大 300 秒）＋公開待ち（既定 120 秒）。pod.sh と同じ
SETUP_EST_SEC = 420                   # 準備の見込み（apt・rustup・clone・pip・cargo build）。推測（予行で setup.txt から確かめる）


def git_head() -> str:
    return subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=REPO_ROOT, text=True).strip()


SRC_PREFIX = "gravy-src"               # --src-ref のコードの置き場所（OUT_REPO の中。<sha>.tar.gz）


def src_sha(ref: str) -> str:
    return subprocess.check_output(["git", "rev-parse", f"{ref}^{{commit}}"], cwd=REPO_ROOT, text=True).strip()


def upload_src(sha: str) -> str:
    """手元の git のコミットを tar.gz にして HF（OUT_REPO の gravy-src/<sha>.tar.gz）に置き、repo の中のパスを返す。
    private のリポジトリでも台に GitHub の鍵を渡さずに済み、push していないコミットでも起動できる（scripts/tbox.py と同じ考え方）。
    同じコミットが既にあれば上げ直さない。"""
    path = f"{SRC_PREFIX}/{sha}.tar.gz"
    if any(f == path for f in hfread.list_files(OUT_REPO, SRC_PREFIX)):
        return path
    data = subprocess.check_output(["git", "archive", "--format=tar.gz", sha], cwd=REPO_ROOT)
    from huggingface_hub import CommitOperationAdd, HfApi
    HfApi(token=os.environ[hfread.TOKEN_ENV]).create_commit(
        repo_id=OUT_REPO, repo_type="dataset", commit_message=f"gravy src {sha[:10]}",
        operations=[CommitOperationAdd(path_in_repo=path, path_or_fileobj=data)])
    return path


def commit_on_github(repo: str, sha: str) -> bool | None:
    """そのコミットを GitHub から取れるか（無料の読み取り）。分からなければ None。"""
    try:
        r = urllib.request.Request(f"https://api.github.com/repos/{repo}/commits/{sha}",
                                   headers={"user-agent": api.UA, "accept": "application/vnd.github+json"})
        with urllib.request.urlopen(r, timeout=30):
            return True
    except urllib.error.HTTPError as e:
        return False if e.code in (404, 422) else None
    except OSError:
        return None


# ---------------- 計画（純粋な計算。テストあり） ----------------
def plan_budget(price: float, max_hours: float, budget: float) -> dict:
    """台の中の上限秒（MAX_SEC）と見積もり。台の課金は作成から始まるので、取得の分（LOAD_MARGIN_SEC）を引いておく。
    最悪の総額 = 料金 × (取得 + MAX_SEC + 最後の見張りの HARD_EXTRA_SEC)。budget を超えないように MAX_SEC を決める。"""
    if price <= 0:
        raise ValueError("料金が 0 以下")
    cap_sec = min(max_hours * 3600, budget / price * 3600)
    max_sec = int(cap_sec - LOAD_MARGIN_SEC - HARD_EXTRA_SEC)
    if max_sec < 600:
        raise ValueError(f"上限が短すぎる（--max-hours {max_hours} / --budget ${budget} / ${price:.3f}/h では台の中で "
                         f"{max_sec} 秒しか回せない。最低 600 秒）")
    worst = price * (max_sec + LOAD_MARGIN_SEC + HARD_EXTRA_SEC) / 3600
    return dict(price=round(price, 4), max_sec=max_sec, job_sec_est=max(0, max_sec - SETUP_EST_SEC - END_MARGIN_SEC),
                worst_usd=round(worst, 3), cap_hours=round(cap_sec / 3600, 3))


def geo_ok(offer: dict, exclude_geo=()) -> bool:
    """出品の場所（Vast の geolocation。例 "Thailand, TH"）の国コードが除外に入っていないか。"""
    g = str(offer.get("geolocation") or "")
    code = g.rsplit(",", 1)[-1].strip().upper() if g else ""
    return code not in {x.upper() for x in exclude_geo}


def pick_offer(offers: list, max_price: float | None, sort: str = "price", prefer_machine: int | None = None) -> dict | None:
    """price: いちばん安いもの。vcpu: 1 ドルあたりの vCPU がいちばん多いもの（エンジンが CPU で回るので、学習の本番向け。
    同じなら安い方）。prefer_machine のマシンが出品にあれば（料金の上限の中で）それを先に選ぶ（前に動いた台を借り直すとき）。"""
    ok = [o for o in offers if max_price is None or float(o["dph_total"]) <= max_price]
    if not ok:
        return None
    if prefer_machine:
        pref = [o for o in ok if int(o.get("machine_id") or 0) == int(prefer_machine)]
        if pref:
            return min(pref, key=lambda o: float(o["dph_total"]))
    if sort == "vcpu":
        return max(ok, key=lambda o: (float(o.get("cpu_cores_effective") or 0) / float(o["dph_total"]), -float(o["dph_total"])))
    return min(ok, key=lambda o: float(o["dph_total"]))


def pod_env(a, offer: dict, plan: dict, commit: str, name: str) -> dict:
    """台の中の環境変数。秘密は HF_TOKEN・GH_TOKEN だけ（表示するときは mask_env で伏せる）。"""
    env = dict(REPO=a.repo, COMMIT=commit, JOB_CMD=a.cmd, MAX_SEC=str(plan["max_sec"]),
               SETUP_DEADLINE_SEC=str(a.setup_deadline_sec), KEEP_ALIVE_SEC=str(a.keep_alive_sec),
               VCPUS=str(int(float(offer.get("cpu_cores_effective") or 0)) or ""), PRICE_PER_HR=str(plan["price"]),
               RUN_NAME=name)
    if a.pip_extra:
        env["PIP_EXTRA"] = a.pip_extra
    tok = os.environ.get(hfread.TOKEN_ENV)
    if tok:
        env.update(OUT_REPO=OUT_REPO, CKPT_REPO=CKPT_REPO, CKPT_PREFIX=f"gravy/{a.ckpt_run or name}", HF_TOKEN=tok)
    if a.github_token_env and os.environ.get(a.github_token_env):
        env["GH_TOKEN"] = os.environ[a.github_token_env]
    if getattr(a, "src_ref", None):
        env.update(SRC_HF_REPO=OUT_REPO, SRC_HF_PATH=f"{SRC_PREFIX}/{commit}.tar.gz")
    return env


SECRET_KEYS = ("HF_TOKEN", "GH_TOKEN")


def mask_env(env: dict) -> dict:
    return {k: ("***" if k in SECRET_KEYS else v) for k, v in env.items()}


def boot_script(env: dict, job_file: str | None = None) -> str:
    """export ＋ sync.py ＋（--cmd-file の中身）＋ pod.sh を 1 本にした台本。"""
    with open(os.path.join(HERE, "sync.py")) as f:
        sync_src = f.read()
    with open(os.path.join(HERE, "pod.sh")) as f:
        pod_src = f.read()
    assert "GV_SYNC_EOF" not in sync_src
    lines = ["#!/bin/bash"]
    lines += [f"export {k}={shlex.quote(str(v))}" for k, v in env.items() if re.match(r"^[A-Za-z_][A-Za-z0-9_]*$", k)]
    lines += ['GV="${GV_DIR:-/root/gv}"; mkdir -p "$GV"', "cat > \"$GV/sync.py\" <<'GV_SYNC_EOF'", sync_src.rstrip("\n"), "GV_SYNC_EOF"]
    if job_file:   # 手元のファイルを台へ送る（そのコミットに無い台本、例えば予行の dryrun_job.sh も走らせられる）
        with open(job_file) as f:
            job_src = f.read()
        assert "GV_JOB_EOF" not in job_src
        lines += ["cat > \"$GV/job.sh\" <<'GV_JOB_EOF'", job_src.rstrip("\n"), "GV_JOB_EOF"]
    lines += [pod_src]
    return "\n".join(lines) + "\n"


def boot_args(script: str) -> list:
    b64 = base64.b64encode(gzip.compress(script.encode())).decode()
    return ["bash", "-c", f"echo {b64} | base64 -d | gunzip > /root/gv_boot.sh && exec bash /root/gv_boot.sh > /root/gv_boot.log 2>&1"]


def create_body(image: str, disk_gb: int, label: str, script: str) -> dict:
    return dict(client_id="me", image=image, disk=int(disk_gb), label=label[:60], runtype="args", env={}, args=boot_args(script))


# ---------------- 起動（課金） ----------------
def create(offers: list, body_for, label: str) -> tuple[int, dict]:
    """安い順に最大 TRIES 件を借りに行く。時間切れ・5xx は同じ label を探し、見つからなければ止まる（二重に借りない）。"""
    err = None
    for o in offers[:api.TRIES]:
        try:
            return api.create_instance(int(o["id"]), body_for(o)), o
        except (api.ApiError, OSError, ValueError) as e:
            err = e
            if re.search(r"HTTP 40[123]\b", str(e)):   # 鍵の誤り・残高不足は次の出品でも同じ
                raise
            if not re.search(r"HTTP 4\d\d\b", str(e)):
                found = api.find_by_label(label)
                if found:
                    return int(found["id"]), o
                raise api.ApiError(f"作成の応答が不明で、同じ名前の台も見つからない（二重に借りないため止める）: {api.redact(e)}")
    raise api.ApiError(f"借りられなかった: {api.redact(err) if err else 'no offers'}")


def watch(pid: str, rec: dict, startup_min: float, poll: float = 30.0, sleep=time.sleep, now=time.time) -> str:
    """起動を見張る。返り値: seen（台の status.json が HF に出た）/ gone / stuck（動き出さない）/ mute（動いたが状態が届かない）/ exited。
    seen 以外は呼び手が台を消す。"""
    deadline = now() + startup_min * 60
    running = False
    while True:
        try:
            inst = api.get_instance(pid)
        except api.ApiError as e:
            if "404" in str(e):
                return "gone"
            inst = None
        stt = api.status_of(inst) if inst else "?"
        running = running or stt == "running"
        if stt in ("exited", "stopped"):
            return "exited"
        if rec.get("out_repo") and hfread.have_token():
            try:
                st = hfread.get_json(rec["out_repo"], f"{pid}/status.json")
            except (urllib.error.URLError, OSError):
                st = None
            if isinstance(st, dict) and st.get("pod") == pid:
                print(f"  {pid}: {st.get('state')} {st.get('detail', '')}")
                return "seen"
        print(f"  {pid}: {stt}（{(deadline - now()) / 60:.0f} 分まで待つ）", flush=True)
        if now() >= deadline:
            return "mute" if running else "stuck"
        sleep(poll)


def main(argv=None) -> int:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--cmd", default=None, help="台の中で走らせるコマンド（リポジトリの根で bash -c。$OUT と $VCPUS が使える）")
    p.add_argument("--cmd-file", default=None, help="手元の bash の台本を台へ送って走らせる（--cmd の代わり。そのコミットに無くてよい）")
    p.add_argument("--max-hours", type=float, required=True, help="台の寿命の上限（作成から。超える前に台が自分で消える）")
    p.add_argument("--budget", type=float, required=True, help="この台の総額の上限（USD）。料金から台の中の上限秒を決める")
    p.add_argument("--gpu", default="RTX 4090", help="GPU の名前（Vast の表記。4090 / 5090 などの略も可）")
    p.add_argument("--min-vcpu", type=int, default=16, help="vCPU（cpu_cores_effective）の下限。エンジンは CPU で回る")
    p.add_argument("--min-ram-gb", type=int, default=32)
    p.add_argument("--disk-gb", type=int, default=40)
    p.add_argument("--max-price", type=float, default=None, help="1 時間あたりの上限（USD、ディスク込み）")
    p.add_argument("--sort", choices=("price", "vcpu"), default="price", help="price: 最安 / vcpu: 1 ドルあたりの vCPU 最大")
    p.add_argument("--prefer-machine", type=int, default=None, help="このマシン（machine_id）が出品にあれば先に選ぶ（前に動いた台の借り直し）")
    p.add_argument("--exclude-geo", nargs="*", default=["CN"],
                   help="借りない国コード（既定 CN: コードと結果を HF 経由で渡すので、HF に届かない場所は使えない）")
    p.add_argument("--min-reliability", type=float, default=api.MIN_RELIABILITY)
    p.add_argument("--monthly-cap-usd", type=float, default=600.0,
                   help="pods.json（iar-simu と共有）の今月の合計（実績＋動いている台の上限）＋今回の上限がこれを超えたら起動しない")
    p.add_argument("--commit", default=None, help="既定は手元の HEAD（GitHub に push 済みであること）")
    p.add_argument("--src-ref", default=None,
                   help="手元の git の ref（HEAD・ブランチ・sha）を tar.gz にして HF 経由で台へ渡す（GitHub から取らない。"
                        "private のリポジトリ・push していないコミット向け。HF_TOKEN が要る）")
    p.add_argument("--repo", default=DEFAULT_REPO)
    p.add_argument("--image", default=DEFAULT_IMAGE)
    p.add_argument("--name", default=None, help="台の名前（label）。既定 gravy-<月日-時分>")
    p.add_argument("--ckpt-run", default=None, help="チェックポイントの退避先 gravy/<これ>/（既定は --name）")
    p.add_argument("--pip-extra", default="", help="台で追加に pip で入れるもの（空白区切り）")
    p.add_argument("--keep-alive-sec", type=int, default=120, help="終わってから消えるまでの待ち（結果は HF にあるので短くてよい）")
    p.add_argument("--setup-deadline-sec", type=int, default=900, help="準備がこの秒数で済まない台は見切って消える（遅いホスト）")
    p.add_argument("--github-token-env", default="", help="private のときだけ: clone に使うトークンの環境変数名（既定なし。gravy は公開）")
    p.add_argument("--watch", action="store_true", help="起動後、台の状態が HF に出るまで見張り、出なければ消す")
    p.add_argument("--startup-min", type=float, default=25.0, help="--watch の待ち（作成から状態が出るまで）")
    p.add_argument("--retries", type=int, default=1, help="--watch で見切ったとき、そのマシンを除いて借り直す回数")
    p.add_argument("--price-per-hr", type=float, default=None, help="--dry-run で検索できないときの仮の料金")
    p.add_argument("--dry-run", action="store_true", help="何も借りず、選ばれる出品・料金・見積もり・台本を表示する")
    p.add_argument("--show-script", action="store_true", help="--dry-run で台本の全文も出す（秘密は *** に伏せる）")
    a = p.parse_args(argv)
    if bool(a.cmd) == bool(a.cmd_file):
        p.error("--cmd か --cmd-file のどちらか 1 つを渡す")
    if a.cmd_file:
        if not os.path.isfile(a.cmd_file):
            p.error(f"--cmd-file が無い: {a.cmd_file}")
        a.cmd = f'bash "$GV_DIR/job.sh"  # {os.path.basename(a.cmd_file)}'

    name = a.name or time.strftime("gravy-%m%d-%H%M")
    if not name.startswith("gravy"):
        name = "gravy-" + name
    if a.src_ref and a.commit:
        p.error("--src-ref と --commit は同時に渡さない")
    commit = src_sha(a.src_ref) if a.src_ref else (a.commit or git_head())
    if not re.fullmatch(r"[0-9a-f]{7,40}", commit):
        print(f"--commit は sha で渡す: {commit!r}", file=sys.stderr)
        return 2
    exclude = state.bad_machines()
    q = api.offer_query(a.gpu, a.min_vcpu, a.min_ram_gb, a.disk_gb, a.max_price, a.min_reliability, exclude_machines=exclude)
    try:
        offers = api.search_offers(q)
    except (api.ApiError, OSError) as e:
        if not (a.dry_run and a.price_per_hr):
            print(f"出品を検索できない: {api.redact(e)}", file=sys.stderr)
            return 3
        print(f"出品を検索できないので仮の料金 ${a.price_per_hr}/h で見積もる: {api.redact(e)}")
        offers = [dict(id=0, machine_id=0, dph_total=a.price_per_hr, cpu_cores_effective=a.min_vcpu, gpu_name=api.gpu_name(a.gpu))]
    n_all = len(offers)
    offers = [o for o in offers if geo_ok(o, a.exclude_geo)]
    if len(offers) < n_all:
        print(f"場所で除いた出品 {n_all - len(offers)} 件（{','.join(a.exclude_geo)}）")
    offer = pick_offer(offers, a.max_price, a.sort, a.prefer_machine)
    if offer is not None:   # 借りに行く順: 選んだものを先頭に、残りは安い順
        offers = [offer] + [o for o in offers if o is not offer]
    if not offer:
        print(f"条件に合う出品が無い（{api.gpu_name(a.gpu)}、vCPU≥{a.min_vcpu}、RAM≥{a.min_ram_gb}GB、"
              f"${a.max_price or '-'}/h 以下、除外したマシン {len(exclude)}）", file=sys.stderr)
        return 4
    plan = plan_budget(float(offer["dph_total"]), a.max_hours, a.budget)
    env = pod_env(a, offer, plan, commit, name)
    script = boot_script(env, a.cmd_file)
    s = state.load()
    spent = state.month_spend(s)
    print(f"出品 {len(offers)} 件（除外マシン {len(exclude)}）。選んだもの: " + json.dumps(api.offer_summary(offer), ensure_ascii=False))
    for o in offers[1:api.TRIES]:
        print("  次の候補: " + json.dumps(api.offer_summary(o), ensure_ascii=False))
    print(f"料金 ${plan['price']}/h、台の中の上限 {plan['max_sec']} 秒（寿命 {plan['cap_hours']}h）、"
          f"コマンドに使える時間の見込み 約{plan['job_sec_est'] // 60} 分（準備 {SETUP_EST_SEC // 60} 分は推測）")
    print(f"見積もり: 最悪 ${plan['worst_usd']}（上限まで動いたとき）。今月の記録 ${spent:.2f} ＋ 今回の上限 ${a.budget:.2f} "
          f"/ 月間上限 ${a.monthly_cap_usd:.2f}")
    print(f"commit {commit} repo {a.repo} image {a.image} name {name}")
    print(f"cmd: {a.cmd}")
    if "HF_TOKEN" not in env:
        print("注意: HF_TOKEN が無いので、結果もチェックポイントも外へ逃がせない（台が消えると全部消える）。本番では必ず設定する", file=sys.stderr)
    if a.src_ref and "HF_TOKEN" not in env:
        print("--src-ref は HF_TOKEN が要る（コードを HF 経由で渡すため）", file=sys.stderr)
        return 3
    on_gh = True if a.src_ref else commit_on_github(a.repo, commit)
    if a.src_ref:
        print(f"コードは HF 経由（{OUT_REPO}/{SRC_PREFIX}/{commit[:10]}….tar.gz。起動のときに上げる）")
    if on_gh is False:
        print(f"注意: {commit[:10]} は GitHub の {a.repo} に無い（push してから起動する）", file=sys.stderr)
    if a.dry_run:
        print("台の環境変数: " + json.dumps(mask_env(env), ensure_ascii=False))
        print(f"台本 {len(script)} 文字（gzip+base64 で {len(boot_args(script)[2])} 文字）")
        if a.show_script:
            print(boot_script(mask_env(env), a.cmd_file))
        print("dry-run: 借りていない（作成の API は呼んでいない）")
        return 0

    # ---- ここから課金が始まる経路 ----
    if not api.have_key():
        print(f"環境変数 {api.KEY_ENV} が無いので起動できない（--dry-run は使える）", file=sys.stderr)
        return 3
    if on_gh is False:
        return 2
    if spent + a.budget > a.monthly_cap_usd:
        print(f"月間上限を超えるので起動しない（--budget を {max(0.0, a.monthly_cap_usd - spent):.2f} 以下に）", file=sys.stderr)
        return 5
    if a.src_ref:
        upload_src(commit)
    attempt = 0
    while True:
        def body_for(o):
            e = dict(env, VCPUS=str(int(float(o.get("cpu_cores_effective") or 0)) or ""), PRICE_PER_HR=str(round(float(o["dph_total"]), 4)))
            pl = plan_budget(float(o["dph_total"]), a.max_hours, a.budget)
            e["MAX_SEC"] = str(pl["max_sec"])
            return create_body(a.image, a.disk_gb, name, boot_script(e, a.cmd_file))
        num, o = create(offers, body_for, name)
        pid = f"{api.PREFIX}{num}"
        rec = state.update(pid, project="gravy", kind="gravy", name=name, created=time.time(), max_hours=a.max_hours,
                           max_usd=a.budget, commit=commit, variants=[], cost_per_hr=round(float(o["dph_total"]), 4),
                           cloud="VAST", machine_id=o.get("machine_id"), vcpu=o.get("cpu_cores_effective"),
                           gpu=o.get("gpu_name"), keep_alive_min=round(a.keep_alive_sec / 60, 2),
                           **({"out_repo": OUT_REPO, "ckpt": f"{CKPT_REPO}/gravy/{a.ckpt_run or name}"} if "HF_TOKEN" in env else {}))
        print(f"起動: {pid}（${rec['cost_per_hr']}/h、machine {o.get('machine_id')}）。状態は python3 -m scripts.vast.ctl status {pid}")
        if not a.watch:
            return 0
        res = watch(pid, rec, a.startup_min)
        if res == "seen":
            return 0
        print(f"{pid}: 見切る（{res}）。削除する", file=sys.stderr)
        try:
            api.delete_instance(pid)
        except api.ApiError as e:
            if "404" not in str(e):
                print(f"削除に失敗: {api.redact(e)}。python3 -m scripts.vast.ctl down {pid} でやり直す", file=sys.stderr)
                return 6
        from .ctl import finalize
        finalize(pid, ended=time.time())
        if res in ("stuck", "exited"):
            state.add_bad_machine(o.get("machine_id"), f"起動の見張りで見切り（{res}）", pid)
        attempt += 1
        if attempt > a.retries:
            return 6
        a.budget -= float(state.load().get(pid, {}).get("final_cost") or a.budget)   # 見切った台の分を今回の上限から引く
        try:
            plan_budget(float(offers[0]["dph_total"]), a.max_hours, a.budget)
        except (ValueError, IndexError) as e:
            print(f"借り直さない: {e}", file=sys.stderr)
            return 6
        offers = [x for x in offers if x.get("machine_id") != o.get("machine_id")]
        if not offers:
            return 4
        print(f"別のマシンで借り直す（{attempt}/{a.retries}）")


if __name__ == "__main__":
    sys.exit(main())
