#!/bin/bash
# 予行（約 5〜10 分）: GPU で動く・保存できる・結果を取れるを確かめ、本番の見積もりの根拠になる数値を取る。
#   python3 -m scripts.vast.launch --max-hours 0.75 --budget 0.5 --watch --cmd-file scripts/vast/dryrun_job.sh
# 台の中（pod.sh の準備のあと）でリポジトリの根から走る（--cmd-file で送るので、起動するコミットに無くてよい）。$OUT（HF に写る）と $VCPUS を使う。結果は $OUT/dry/ に:
#   gpu.txt          nvidia-smi と torch の CUDA
#   tests.txt        テストの一部（pyenv・GAE・gravy の配管）
#   bench_env.json   VecEnv（本物のエンジン）の 判断/秒。スレッド数 1,2,4,…,VCPUS ごと（ここが本番の律速の見込み）
#   bench_gpu.json   GPU での 推論・価値・更新の サンプル/秒（幅×深さ×頭 linear/shared、AMP なし/あり。train.bench mlp --device cuda）
#   bench_train.json 学習全体の 判断/秒 と内訳（t_env・t_infer・t_update…の割合）。スレッド VCPUS と VCPUS/2
#   train2/          短い学習 2 反復（log.jsonl・ckpt_*.pt。ckpt は sync.py が HF の gravy/<run>/ に上げる）
#   summary.json     上の要点 1 枚（ctl fetch の後にこれを読む）
# 各段は timeout で切り、落ちても次の段へ進む（どこまで動いたかを残す）。
set -u
D="$OUT/dry"; mkdir -p "$D"
V=${VCPUS:-$(nproc)}; [ -z "$V" ] && V=$(nproc)
T0=$(date +%s)
log() { echo "[dry $(( $(date +%s) - T0 ))s] $*"; }
stage() { local name=$1 sec=$2; shift 2; local t=$(date +%s); timeout -k 10 "$sec" "$@"; local rc=$?; echo "$name rc=$rc $(( $(date +%s) - t ))s" >> "$D/stages.txt"; log "$name rc=$rc"; return 0; }

THREADS="1 2 4"; t=8; while [ "$t" -lt "$V" ]; do THREADS="$THREADS $t"; t=$(( t * 2 )); done; [ "$V" -gt 4 ] && THREADS="$THREADS $V"

stage gpu 60 bash -c "nvidia-smi > '$D/gpu.txt' 2>&1; python3 -c 'import torch; print(torch.__version__, torch.version.cuda, torch.cuda.get_device_name(0), torch.cuda.get_device_properties(0).total_memory // 2**20, \"MiB\")' >> '$D/gpu.txt' 2>&1; echo nproc=\$(nproc) vcpus=$V >> '$D/gpu.txt'"
stage tests 150 bash -c "python3 -m pytest -q -x -m 'not slow' pyenv/tests train/tests/test_gae.py train/tests/test_gravy.py > '$D/tests.txt' 2>&1"
stage bench_env 150 python3 -m train.bench env --env gravy --ns 4096 16384 --threads $THREADS --json "$D/bench_env.json"
# GPU での 推論（方策＋マスク＋サンプリング）・価値・更新（方策＋価値の前後向き＋Adam、1 エポック）の サンプル/秒。train.bench mlp --device cuda
stage bench_gpu 180 python3 -m train.bench mlp --device cuda --table gravy --heads linear shared --widths 256 512 1024 --depths 2 3 \
  --batch 16384 --update-samples 65536 --minibatch 16384 --reps 20 --amp-both --json "$D/bench_gpu.json"
H=$(( V / 2 )); [ "$H" -lt 1 ] && H=1
stage bench_train 240 bash -c "python3 -m train.bench train --env gravy --envs 8192 --threads $V --steps 32 --iters 3 --width 256 --depth 2 --minibatch 16384 --amp --json '$D/bench_train.json' && python3 -m train.bench train --env gravy --envs 8192 --threads $H --steps 32 --iters 3 --width 256 --depth 2 --minibatch 16384 --amp --json '$D/bench_train_half.json'"
stage train2 240 python3 -m train.run --env gravy --out "$D/train2" --iters 2 --envs 4096 --steps 32 --threads "$V" --width 256 --depth 2 --amp --minibatch 16384 --eval-every 0 --ckpt-every 1 --keep 0
# チェックポイントが HF に上がるのを待つ（sync.py は 60 秒ごと）。ckpt_synced.json に載れば「保存→外へ」まで確認できた
for _ in $(seq 18); do grep -q "train2/ckpt_000002.pt" "$OUT/ckpt_synced.json" 2>/dev/null && break; sleep 10; done
python3 - "$D" "$OUT" "$V" <<'PY'
import json, os, sys
d, out, v = sys.argv[1], sys.argv[2], int(sys.argv[3])
def load(p):
    try: return json.load(open(os.path.join(d, p)))
    except (OSError, ValueError): return None
s = dict(vcpus=v, stages=open(os.path.join(d, "stages.txt")).read().splitlines() if os.path.exists(os.path.join(d, "stages.txt")) else [])
s["bench_env"] = load("bench_env.json"); s["bench_gpu"] = load("bench_gpu.json")
s["bench_train"] = load("bench_train.json"); s["bench_train_half"] = load("bench_train_half.json")
try: s["train2_log"] = [json.loads(x) for x in open(os.path.join(d, "train2", "log.jsonl"))]
except (OSError, ValueError): s["train2_log"] = None
s["ckpt_local"] = sorted(f for f in os.listdir(os.path.join(d, "train2")) if f.endswith(".pt")) if os.path.isdir(os.path.join(d, "train2")) else []
try: s["ckpt_synced"] = json.load(open(os.path.join(out, "ckpt_synced.json")))["files"]
except (OSError, ValueError, KeyError): s["ckpt_synced"] = []
s["ok"] = bool(s["train2_log"]) and any(f.endswith("train2/ckpt_000002.pt") for f in s["ckpt_synced"])
json.dump(s, open(os.path.join(d, "summary.json"), "w"), indent=1)
print("summary ok =", s["ok"])
PY
log "done"
