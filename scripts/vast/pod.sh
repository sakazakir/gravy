# 台の中で動く本体（launch.py が環境変数の export と sync.py を前に付け、gzip+base64 の起動台本にして渡す）。
# 流れ: 準備（git・Rust・pip・pyenv のビルド・GPU の確認）→ JOB_CMD → 結果を HF へ → 公開待ち → 自分を削除。
# 止め忘れの層: (1) 準備は SETUP_DEADLINE_SEC まで（超えたら slow_host.txt を残して失敗→削除）
#              (2) JOB_CMD は timeout で切る（MAX_SEC − 準備にかかった時間 − 終わりの余裕）
#              (3) MAX_SEC＋120 秒で、何が起きていても自分を削除する見張り（finish が止まった場合の保険）
#              (4) 外の `ctl check`（上限超過・止まった台・動き出さない台・状態が届かない台を消す）
# 秘密（HF_TOKEN・GH_TOKEN）は表示しない。status.json・out/ には書かない（out/ は HF に写る）。
set -u
W=${GV_DIR:-/root/gv}; OUT=$W/out; SRC=$W/src
mkdir -p "$OUT"
[ -z "${CONTAINER_ID:-}" ] && [ -n "${VAST_CONTAINERLABEL:-}" ] && CONTAINER_ID="${VAST_CONTAINERLABEL#C.}"
POD="vast-${CONTAINER_ID:-unknown}"
[ -f "$W/t0" ] || date +%s > "$W/t0"; T0=$(cat "$W/t0")
FAILED=0
export OUT VCPUS POD GV_DIR="$W"
clean() { printf '%s' "$1" | tr -d '"\\' | tr '\n' ' ' | head -c 300; }
el() { echo $(( $(date +%s) - T0 )); }
st() {   # 状態（iar-simu の status.json と同じ形: state・pod・at・elapsed_sec・detail）
  printf '{"state":"%s","pod":"%s","at":%s,"elapsed_sec":%s,"detail":"%s"}\n' "$1" "$POD" "$(date +%s)" "$(el)" "$(clean "${2:-}")" > "$OUT/status.json"
  echo "[gv $(el)s] $1 ${2:-}"
}
self_delete() {
  # Vast がインスタンスに渡す CONTAINER_API_KEY で自分を DELETE。駄目なら止める（GPU の課金は止まり、ディスク代は外の check が消して止める）
  local U="https://console.vast.ai/api/v0/instances/${CONTAINER_ID:-none}/" H="Authorization: Bearer ${CONTAINER_API_KEY:-}" c1 c2=""
  if ! command -v curl >/dev/null; then   # イメージに curl が無く apt も落ちたとき（runtime 版のイメージには curl が無い見込み）
    python3 - "$U" > "$OUT/self_delete.txt" 2>&1 <<'PY'
import os, sys, urllib.request
def go(m, body=None):
    r = urllib.request.Request(sys.argv[1], data=body, method=m, headers={"Authorization": "Bearer " + os.environ.get("CONTAINER_API_KEY", ""), "content-type": "application/json"})
    try:
        return urllib.request.urlopen(r, timeout=60).status
    except Exception as e:
        return getattr(e, "code", type(e).__name__)
c = go("DELETE"); print(f"delete={c} stop=" + ("" if str(c).startswith("2") else str(go("PUT", b'{"state":"stopped"}'))) + " (python)")
PY
    return
  fi
  c1=$(curl -sS -m 60 -o /dev/null -w '%{http_code}' -X DELETE -H "$H" "$U" 2>/dev/null)
  case "$c1" in 2*) ;; *) c2=$(curl -sS -m 60 -o /dev/null -w '%{http_code}' -X PUT -H "$H" -H "content-type: application/json" -d '{"state":"stopped"}' "$U" 2>/dev/null);; esac
  echo "delete=$c1 stop=$c2" > "$OUT/self_delete.txt"
}
sync_final() {
  [ -f "$W/sync.pid" ] && { kill "$(cat "$W/sync.pid")" 2>/dev/null; rm -f "$W/sync.pid"; sleep 2; }
  [ -n "${HF_TOKEN:-}" ] && python3 -c 'import huggingface_hub' 2>/dev/null && \
    timeout -k 10 300 python3 "$W/sync.py" final "$OUT" "$POD" >> "$W/sync.txt" 2>&1
}
finish() {
  local rc=$?
  trap - EXIT
  GRACE=${KEEP_ALIVE_SEC:-120}; [ "$FAILED" = 1 ] && [ "$GRACE" -gt 60 ] && GRACE=60
  st "finished" "failed=$FAILED rc=$rc grace=${GRACE}s"
  printf '%s' "$POD" > "$OUT/DONE"   # 中身は自分の id（iar-simu の check もこれで完了と見る）
  sync_final || echo "[final sync failed]" >> "$W/sync.txt"
  sleep "$GRACE"
  st "deleting" ""
  sync_final
  self_delete
  sync_final   # ここまで来た = 消せていない。self_delete.txt を外に見せる
  if [ -f "$W/hard.pid" ]; then kill "$(cat "$W/hard.pid")" 2>/dev/null; fi
}
trap finish EXIT
# (3) 何があっても MAX_SEC＋120 秒で自分を消す（launch.py の HARD_EXTRA_SEC）
( trap 'kill $SP 2>/dev/null; exit 0' TERM; sleep $(( ${MAX_SEC:-3600} + 120 )) & SP=$!; wait $SP; echo "hard deadline $(el)s" > "$OUT/hard_deadline.txt"; self_delete ) </dev/null >/dev/null 2>&1 &
echo $! > "$W/hard.pid"
echo "{\"vcpus_offer\":\"${VCPUS:-}\",\"nproc\":\"$(nproc)\",\"max_sec\":\"${MAX_SEC:-}\",\"commit\":\"${COMMIT:-}\"}" > "$OUT/pod.json"

if [ "${GV_TEST_SKIP_SETUP:-}" = 1 ]; then SRC=$W; fi   # テスト専用（test_vast.py）: 準備を飛ばして終わり方の経路だけを通す
# ---------- (1) 準備（段ごとの秒数を setup.txt に。締め切りは T0 から数える） ----------
SETUP_DEADLINE_SEC=${SETUP_DEADLINE_SEC:-900}
step() {   # step 名前 コマンド…: 残り時間で timeout をかけ、秒数を記録する
  local name=$1; shift
  local rem=$(( SETUP_DEADLINE_SEC - $(el) )) t=$(date +%s) rc
  if [ "$rem" -le 5 ]; then rc=124; else timeout -k 10 "$rem" "$@" >> "$OUT/setup_log.txt" 2>&1; rc=$?; fi
  echo "$name $(( $(date +%s) - t ))s rc=$rc" >> "$OUT/setup.txt"
  if [ "$rc" != 0 ]; then
    FAILED=1
    if [ "$rc" = 124 ] || [ "$(el)" -ge $(( SETUP_DEADLINE_SEC - 5 )) ]; then echo "setup over ${SETUP_DEADLINE_SEC}s at $name" > "$OUT/slow_host.txt"; fi
    st "failed" "setup $name rc=$rc"; exit 1
  fi
}
# 3 回まで繰り返す。step は timeout で包むので、シェルの関数ではなく台本のファイルにする（関数だと timeout が実行できず rc=127 になる）
RETRY="$W/retry.sh"
printf '%s\n' '#!/bin/bash' 'for i in 1 2 3; do "$@" && exit 0; sleep 5; done; exit 1' > "$RETRY"; chmod +x "$RETRY"
if [ "${GV_TEST_SKIP_SETUP:-}" != 1 ]; then
# IPv6 が通じないホストでは pip（PyPI）・HF・rustup の接続が止まるので、名前解決で IPv4 を優先する（scripts/tbox.py と同じ。
# 12-14 の予行では pip に 59 秒かかり、rustup が 10 分以上止まって準備の締め切りで消えた）
echo "precedence ::ffff:0:0/96 100" >> /etc/gai.conf 2>/dev/null || true
st "setup" "pip"
step pip_hf "$RETRY" pip install -q --no-cache-dir huggingface_hub
if [ -n "${HF_TOKEN:-}" ] && { [ -n "${OUT_REPO:-}" ] || [ -n "${CKPT_REPO:-}" ]; }; then
  ( exec python3 "$W/sync.py" loop "$OUT" "$POD" ) </dev/null >> "$W/sync.txt" 2>&1 &
  echo $! > "$W/sync.pid"
fi
st "setup" "apt"
if ! command -v gcc >/dev/null || ! command -v git >/dev/null || ! command -v curl >/dev/null; then
  export DEBIAN_FRONTEND=noninteractive
  step apt bash -c 'apt-get update -qq && apt-get install -y -qq --no-install-recommends gcc libc6-dev git curl ca-certificates'
fi
st "setup" "rustup"
if ! command -v cargo >/dev/null; then
  step rustup bash -c 'curl -sSf https://sh.rustup.rs | sh -s -- -y -q --profile minimal --default-toolchain stable'
fi
export PATH="$HOME/.cargo/bin:$PATH"
st "setup" "clone"
if [ -n "${SRC_HF_PATH:-}" ]; then
  # コードは HF の tar.gz から（launch.py --src-ref）。private のリポジトリでも GitHub の鍵を台に渡さず、push していないコミットでも動く
  export SRC_DIR="$SRC"
  step src "$RETRY" python3 -c 'import os, tarfile
from huggingface_hub import hf_hub_download
p = hf_hub_download(os.environ["SRC_HF_REPO"], os.environ["SRC_HF_PATH"], repo_type="dataset", token=os.environ["HF_TOKEN"])
d = os.environ["SRC_DIR"]
os.makedirs(d, exist_ok=True)
with tarfile.open(p) as t:
    t.extractall(d)
print("src", os.environ["SRC_HF_PATH"], len(os.listdir(d)), "entries")'
  cd "$SRC"
else
  # 公開リポジトリなら鍵は要らない。GH_TOKEN があれば git の設定（台の中だけ）で渡し、URL・ログには出さない
  if [ -n "${GH_TOKEN:-}" ]; then git config --global "http.https://github.com/.extraheader" "AUTHORIZATION: basic $(printf 'x-access-token:%s' "$GH_TOKEN" | base64 -w0)"; fi
  if [ ! -d "$SRC/.git" ]; then step clone "$RETRY" git clone -q --filter=blob:none --no-checkout "https://github.com/$REPO.git" "$SRC"; fi
  cd "$SRC"
  step checkout bash -c "git checkout -q '$COMMIT' 2>/dev/null || { git fetch -q origin '$COMMIT' && git checkout -q '$COMMIT'; }"
  # 鍵は取り終えたら台の設定から消す（~/.gitconfig に残さない）
  git config --global --unset-all "http.https://github.com/.extraheader" 2>/dev/null || true
fi
st "setup" "pip_deps"
step pip_deps "$RETRY" pip install -q --no-cache-dir "numpy>=2.0" "pytest>=8.0" ${PIP_EXTRA:-}
st "setup" "build"
export CARGO_BUILD_JOBS=${VCPUS:-$(nproc)}
step build python3 pyenv/build.py
step gpu python3 -c 'import torch,sys; ok=torch.cuda.is_available(); print(torch.__version__, torch.version.cuda, ok, torch.cuda.get_device_name(0) if ok else "-"); sys.exit(0 if ok else 3)'
cp "$OUT/setup_log.txt" "$OUT/setup_log_done.txt" 2>/dev/null
echo "total $(el)s" >> "$OUT/setup.txt"
fi
cd "$SRC"

# ---------- (2) 本体 ----------
END_MARGIN=$(( 300 + ${KEEP_ALIVE_SEC:-120} ))   # 終わりの同期（最大 300 秒）と公開待ちの分を残す（launch.py の END_MARGIN_SEC）
JOB_SEC=$(( ${MAX_SEC:-3600} - $(el) - END_MARGIN ))
[ "$JOB_SEC" -lt 60 ] && { FAILED=1; st "failed" "no time left for job (${JOB_SEC}s)"; exit 1; }
st "running" "job ${JOB_SEC}s"
export GRAVY_NO_BUILD=1 PYTHONUNBUFFERED=1
timeout -k 60 "$JOB_SEC" bash -c "$JOB_CMD" > "$OUT/stdout.txt" 2>&1
RC=$?
case "$RC" in 0) S=done;; 124|137) S=timeout;; *) S=error; FAILED=1;; esac
echo "{\"status\":\"$S\",\"exit_code\":$RC,\"pod\":\"$POD\",\"job_sec\":$JOB_SEC,\"elapsed_sec\":$(el)}" > "$OUT/results.json"
st "job_$S" "rc=$RC"
exit 0
