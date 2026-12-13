# scripts — 借りた GPU（Vast.ai）で学習を回す

`scripts/vast/` は Vast.ai の GPU を 1 台借りて、指定のコミットで任意のコマンド（学習・予行）を回し、
ログとチェックポイントを Hugging Face（HF）の非公開データセットへ逃がしながら、終わったら台が **自分で消える** までを行う。
iar-simu の `scripts/runpod/`（Vast 対応）の知見を、このリポジトリ（Rust のエンジン＋PyO3＋PyTorch）向けに小さく書き直したもの。

> **費用の決まり**: 有料のマシンは、見積もり（`--dry-run` の出力）を出してユーザーが「進めて」と言うまで起動しない（CLAUDE.md）。
> `--dry-run` を外した `launch` だけが課金の始まる API（`PUT /asks/{出品}/`）を呼ぶ。他はすべて無料の読み取りか削除。

## 使い方

```bash
# 見積もり（何も借りない。出品の検索は無料。選ばれる出品・料金・上限・最悪の総額・台の環境変数を表示）
python3 -m scripts.vast.launch --max-hours 0.75 --budget 0.5 --cmd-file scripts/vast/dryrun_job.sh --dry-run [--show-script]

# 予行（約 15〜20 分・約 $0.1〜0.3。ユーザーの「進めて」の後）
python3 -m scripts.vast.launch --max-hours 0.75 --budget 0.5 --sort vcpu --watch --cmd-file scripts/vast/dryrun_job.sh

# 本番（例。学習の引数は train.run -h に合わせて自由に。$OUT と $VCPUS は台の中で埋まる）
python3 -m scripts.vast.launch --max-hours 8 --budget 4 --sort vcpu --min-vcpu 32 --watch --name main1 \
  --cmd 'python3 -m train.run --env gravy --out "$OUT/run" --threads "$VCPUS" --amp --envs 16384 --steps 32 \
         --width 256 --depth 2 --minibatch 32768 --iters 100000 --ckpt-every 50 --keep 0 --eval-every 25'

python3 -m scripts.vast.ctl ls                 # Vast に残っている台（全部）・閉じていない記録・今月の費用
python3 -m scripts.vast.ctl status vast-123    # 台の状態、台の中の段（status.json）、setup.txt、ckpt の退避、費用の見込み
python3 -m scripts.vast.ctl logs   vast-123 -n 30 [--file dry/summary.json]
python3 -m scripts.vast.ctl fetch  vast-123 [--ckpt latest|all|none]   # runs/vast/vast-123/ に
python3 -m scripts.vast.ctl down   vast-123    # 結果を取ってから削除、費用の実績を記録
python3 -m scripts.vast.ctl check              # 安全網（下）。目を覚ますたびに 1 回
python3 -m pytest -q scripts/vast/test_vast.py # API を呼ばない単体テスト（約 1 秒）
```

- `--commit` の既定は手元の HEAD。台は GitHub から取るので **push 済みのコミット** を渡す（`launch` が GitHub API で確かめ、無ければ起動しない）。
  `sakazakir/gravy` は 2026-12-13 時点で **公開** リポジトリ（GitHub API の visibility=public）なので鍵は要らない。
  private にしたら `--github-token-env 環境変数名`（そのリポジトリの Contents: Read だけの fine-grained PAT）。git の設定（extraheader）で渡し、URL・ログには出ない。
- `--cmd-file` は手元の bash の台本を台本ごと台へ送る（起動するコミットに無くてよい。予行の `dryrun_job.sh` はこれで送る）。
- `--sort vcpu` は「1 ドルあたりの vCPU」が最大の出品を選ぶ。エンジン（VecEnv）は CPU で回るので学習ではこちらを勧める（既定は最安）。
  vCPU は Vast の `cpu_cores_effective`（GPU の割り当てに比例してコンテナが使えるコア数）。台の中の `nproc` はホスト全体を返すことがある（推測）ので、
  コマンドには `$VCPUS`（出品の値）を渡す。予行の `gpu.txt` に両方を残す。
- 出品の条件の既定: verified、信頼度（reliability2）≥0.98、CUDA≥12.8、vCPU≥16、RAM≥32GB、ディスク 40GB、下り≥200Mbps、転送料≤$0.01/GB、
  過去 14 日に「動き出さない・準備が遅い」と記録されたマシンは除く（`runs/runpod_budget/vast_bad_machines.json`、iar-simu と共有）。

## 台の中で起きること（`scripts/vast/pod.sh`）

イメージは `pytorch/pytorch:2.9.1-cuda12.8-cudnn9-runtime`（約 4.5GB。CUDA 12.8 なので RTX 5090 でも動く）。台本（環境変数の export ＋ `sync.py` ＋ `pod.sh`）は
gzip+base64 にして Vast の runtype `args` で渡す。

1. 準備（段ごとの秒数を `out/setup.txt`）: `pip install huggingface_hub` → 同期を裏で開始 → gcc・git が無ければ apt → rustup（minimal・stable）→
   clone（`--filter=blob:none`）と checkout → `pip install numpy pytest` → `python3 pyenv/build.py`（`CARGO_BUILD_JOBS=$VCPUS`）→ `torch.cuda.is_available()` の確認。
   全体が `--setup-deadline-sec`（既定 900 秒）を超えたら `out/slow_host.txt` を残して失敗→自分を削除（外の `check` がそのマシンを 14 日借りない）。
2. `--cmd` を `timeout` 付きで実行（`out/stdout.txt`、終了は `out/results.json` の done / timeout / error）。
3. 終わり: `status.json` を finished、`DONE` に自分の id → 最後の同期 → `--keep-alive-sec`（既定 120 秒）待つ → `CONTAINER_API_KEY` で自分を DELETE
   （駄目なら stop。結果の HTTP コードを `out/self_delete.txt`）。失敗でも同じ経路を通る。

### 結果とチェックポイントの逃がし方（`scripts/vast/sync.py`）

クラウドのセッションは 443 番しか出られず台の `http://IP:ポート` を読めないので、台が自分で HF へ上げ、手元は HF から読む（iar-simu と同じ仕組み・同じ置き場所）。

| もの | 置き場所 | 間隔 |
|---|---|---|
| 文字の結果（status.json・log.jsonl・stdout.txt・setup.txt・予行の JSON） | `sakazaki-r/iar-out/<vast-番号>/…` | 120 秒ごと（256KB 超は 10 分ごと、2MB 超は末尾だけ） |
| チェックポイント `ckpt_*.pt`（書きかけの `.tmp` は除く） | `sakazaki-r/iar-ckpt/gravy/<--ckpt-run または --name>/…` | 出たら 60 秒以内。**消さずに全部残す** |

- 学習側の `--keep` で手元から消えても HF には残るが、60 秒より短い間隔で保存と削除が回ると取りこぼす。本番は `--keep 0` か、保存の間隔を 1 分以上にする。
- 上げたチェックポイントの一覧は `out/ckpt_synced.json`（`ctl status` で見える）。続きから学習するときは `ctl fetch --ckpt latest` で取り、
  次の台へ渡す仕組みは未実装（TODO: `--resume-from` で HF の最新の組を台の `$OUT/run/` に置いてから `train.run --resume` する）。
- `HF_TOKEN`（書き込み権限。2026-12-13 に role=write と両データセットの存在・private を確認）が無いと何も逃がせない（`launch` が警告する）。

### 止め忘れを防ぐ層

| 層 | 仕組み |
|---|---|
| 台の中 | 上限 `MAX_SEC = min(--max-hours, --budget ÷ 料金) − 取得の見込み 600 秒 − 120 秒`。コマンドは `MAX_SEC − 準備 − 420 秒` で切る。`MAX_SEC＋120 秒` で何があっても自分を消す見張りが別に動く |
| 起動側 | `--max-hours` と `--budget` は必須。月間上限（`--monthly-cap-usd`、既定 $600、pods.json 全体 = iar-simu と合算）を超えるなら起動しない。作成の応答が時間切れ・5xx なら同じ名前の台を探し、見つからなければ次の出品を借りない（二重に借りない）。`--watch` は状態が HF に出るまで見張り、出なければ消して（動き出さないならマシンを記録して）別のマシンで `--retries` 回まで借り直す |
| 安全網 | `ctl check`: 上限超過・止まった台・終わって公開待ちを過ぎた台・作成から 15 分動き出さない台・動き出して 20 分状態が届かない台を消し、消えた台は結果を取り込んで費用の実績を書く。status.json と DONE の形が iar-simu と同じなので、iar-simu の `python3 -m scripts.runpod.run check` も同じ記録を見て消せる（推測: コードを読んだだけで未確認） |

費用の記録は `/mnt/project-files/runs/runpod_budget/pods.json`（iar-simu と共有の約束。`project: "gravy"`）。動いている台は上限（`max_usd`）で、
終わった台は実績（作成から消えるまで × 料金。自分で消えた台は status.json の finished の時刻＋公開待ち＋300 秒まで、分からなければ上限）で数える。
**終わったら必ず `ctl ls` で残っている台が 0 か確かめる。**

## 予行（`scripts/vast/dryrun_job.sh`）で取れる数値

`ctl fetch vast-… --ckpt none` の後、`runs/vast/vast-…/dry/summary.json` に 1 枚でまとまる:

| ファイル | 中身 | 何に使うか |
|---|---|---|
| `gpu.txt` | nvidia-smi、torch・CUDA の版、`nproc` と `$VCPUS` | GPU で動くこと |
| `tests.txt` | `pyenv/tests`・`train/tests/test_gae.py`・`test_gravy.py`（not slow） | 台でビルドしたものが正しいこと |
| `bench_env.json` | 本物のエンジンの VecEnv の 判断/秒（n=4096・16384 × スレッド 1,2,4,8,…,VCPUS） | 本番の律速の見込み（vCPU の価値） |
| `bench_gpu.json` | GPU の 推論・価値・更新の サンプル/秒（幅 256〜1024 × 深さ、fp32/bf16、バッチ 16384） | ネットの大きさの選択 |
| `bench_train.json`・`_half` | 学習全体の 判断/秒と内訳（t_env・t_infer・t_update…）、スレッド VCPUS と半分 | 本番の 判断/時間 → 費用 |
| `train2/` | 短い学習 2 反復の log.jsonl と ckpt（HF の `gravy/<run>/dry/train2/` に上がったかを summary の `ok` で確認） | 保存→外へ→取得の確認 |

`train.bench mlp` は CPU 固定なので、GPU の分は台本の中の小さな Python で同じ測り方をしている（`train/bench.py` に `--device` が付けば置き換える）。

## 見積もりの出し方

1. `launch … --dry-run` で今の料金（`$/h`、ディスク込み）と最悪の総額を見る。
2. 予行の `bench_train.json` の 判断/秒（`steps_per_s`）から、本番で欲しい判断の数 ÷ 判断/秒 ＝ 時間、× 料金 ＋ 準備（約 10〜15 分）＝ 費用。
3. vCPU を変えたときは `bench_env.json` のスレッドごとの伸びで按分する（エンジンが律速なら 判断/秒 は vCPU にほぼ比例、推測）。

### 料金の目安（Vast の無料の検索、2026-12-13、1 台、verified・信頼度≥0.98・CUDA≥12.8・ディスク 40GB 込み）

| GPU | vCPU の条件 | 件数 | 最安 $/h | 中央値 $/h | 例 |
|---|---|---|---|---|---|
| RTX 4090 | ≥16 | 52 | 0.348 | 0.535 | 64 vCPU（EPYC 7C13）$0.410、24 vCPU $0.384 |
| RTX 4090 | ≥32 | 47 | 0.389 | 0.573 | |
| RTX 4090 | ≥64 | 13 | 0.389 | 0.678 | EPYC 7742 64 vCPU・RAM 63〜126GB |
| RTX 5090 | ≥16 | 52 | 0.501 | 0.815 | |
| RTX 5090 | ≥64 | 24 | 0.535 | 0.944 | |
| RTX 3090 | ≥16 | 24 | 0.183 | 0.285 | |

出品は数分で入れ替わるので、起動の直前に `--dry-run` で取り直す。転送料（イメージ約 4.5GB と HF への上げ）は $0.01/GB 以下の台に絞っているので最大約 $0.1（推測）。

予行の費用（推測）: 4090・$0.40/h で、取得 3〜6 分＋準備 5〜8 分＋予行 8〜12 分＋終わり 3 分 ≈ 20〜30 分 → **約 $0.13〜0.20**（上限 0.75h なら最悪 $0.30）。
本番: 4090・64 vCPU・$0.41/h で 8 時間 ≈ $3.3（＋準備 約 $0.1）。

## 失敗したときの後始末

- まず `python3 -m scripts.vast.ctl check`（消すべき台を消し、結果を取り込み、費用を記録）→ `ctl ls` で 0 台を確かめる。
- 消えない台: `ctl down vast-…`。それでも残るなら Vast のコンソール（Instances）で Destroy（Stop だけではディスク代が続く）。
- `status` に `slow_host.txt` が出た台・動き出さなかった台は、次から 14 日借りない（自動）。
- HF に結果が出ない: `HF_TOKEN` の有無と権限（write）を確かめる。台の中の同期のログは台の `/root/gv/sync.txt`（HF には上げない）。

## ファイル

| ファイル | 役割 |
|---|---|
| `vast/launch.py` | 出品の検索・選択、見積もり、台本の生成、起動（課金）、`--watch` |
| `vast/ctl.py` | ls / status / logs / fetch / down / check |
| `vast/api.py` | Vast の API（標準ライブラリだけ。誤りの本文から秘密を伏せる） |
| `vast/state.py` | pods.json と悪いマシンの記録（iar-simu と同じファイル・形） |
| `vast/pod.sh` | 台の中の本体（準備・実行・同期・自己削除） |
| `vast/sync.py` | 台の中で out/ と ckpt を HF へ（huggingface_hub） |
| `vast/hfread.py` | 手元から HF を読む（標準ライブラリだけ） |
| `vast/dryrun_job.sh` | 予行の台本 |
| `vast/test_vast.py` | 単体テスト（API は差し替え。`pod.sh` の終わり方は curl を差し替えて手元で走らせる） |

注意: `HF_TOKEN`（と `--github-token-env` のトークン）は起動台本（base64）に入るので、Vast のコンソールのインスタンス情報とホストから読める
（iar-simu と同じ程度）。トークンは対象のデータセットだけに絞った fine-grained のものが望ましい（今の `HF_TOKEN` は role=write の全体のトークン）。
