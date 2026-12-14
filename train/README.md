# train — PyTorch の学習（2 席の自己対戦 PPO）

方策は MLP（観測だけを見る）、価値は full-information の MLP（観測＋相手の手札などの隠れ情報）。
環境は `pyenv/` の VecEnv（`--env gravy` が本物のエンジン、`toy`・`toy_big` はおもちゃ）。

## 使い方

```bash
pip install -r requirements.txt                         # torch は CPU 版の索引を使うと軽い（requirements.txt の冒頭）
python3 -m pytest -q                                    # pyenv と train のテスト（約 20 秒。.so は自動でビルド）
python3 -m train.run --env toy --out runs/toy1 --iters 30 --envs 4096 --steps 32 --width 128
python3 -m train.run --out runs/toy1 --iters 60 --resume                 # 最新のチェックポイントから続ける
python3 -m train.evaluate runs/toy1/ckpt_000030.pt random                # 無作為との対戦（席を入れ替えて同数、95% 区間）
python3 -m train.evaluate runs/toy1/ckpt_000030.pt runs/toy1/ckpt_000010.pt
python3 -m train.bench env | mlp | train                                 # 速さ（下の表）
# 本物のエンジン
python3 -m train.run --env gravy --out runs/g1 --iters 30 --envs 4096 --steps 32 --width 256 --depth 2 --amp --minibatch 16384 --eval-every 5 --eval-envs 512 --ckpt-every 5
python3 -m train.run --out runs/g1 --iters 80 --resume                   # 続き（デッキ・上限はチェックポイントの設定）
python3 -m train.evaluate runs/g1/ckpt_000080.pt random --envs 1024 --games-per-env 1
python3 -m train.show_game runs/g1/ckpt_000080.pt --seed 3 --out /tmp/game.txt   # 1 局を人が読める形で（下）
python3 -m train.bench env --env gravy --ns 4096 16384 --threads 1 2
python3 -m train.bench train --env gravy --envs 4096 --steps 32 --width 256 --depth 2 --amp --minibatch 16384
```

```bash
# デッキ探索とプレイの分析（下の「デッキ」「対局を読む」の節）
python3 -m train.decks check data/decks/*.json                                       # 合法性
python3 -m train.decks text data/decks/gravy_best_1207.json                          # Fabrary に貼れるテキスト
python3 -m train.deck_eval runs/g1/ckpt_000080.pt --cands a.json b.json --opps data/decks/gravy_best_1207.json --games 128 --pairs --out /tmp/ev
python3 -m train.deck_eval runs/g1/ckpt_000080.pt --cands a.json --opps-meta data/decks_meta/mirror_1207.json --opps-split holdout --games 64 --out /tmp/ev_ho  # 報告の数字（holdout だけ）
python3 -m train.deck_search runs/g1/ckpt_000080.pt --n-cands 96 --games1 16 --top 8 --games2 64 --games3 256 --onecard 6 --out runs/search1  # 相手は既定でミラー用（第 1・2 段 train、第 3 段 holdout）
python3 -m train.play_stats runs/g1/ckpt_000080.pt --envs 256 --games-per-env 2 --out /tmp/stats
python3 -m train.run --env gravy --out runs/g2 --opps-meta data/decks_meta/mirror_1207.json --swap-max 3 --gear-swap 0.1 --head shared ...  # 相手は train の側だけ
```

主な引数（`python3 -m train.run -h`）: `--env`（toy / toy_big / gravy）、`--decks`（gravy: デッキ JSON のパス。1 つなら両席、2 つなら席 0・席 1）、
`--max-decisions`（gravy: 1 局の判断の数の上限。超えたら引き分けで打ち切り。既定 2000）、`--envs`（N）、`--steps`（T）、`--threads`（VecEnv のスレッド）、`--torch-threads`、
`--width/--depth`（方策）、`--v-width/--v-depth`（価値。既定は方策と同じ）、`--amp`（bf16 の autocast）、`--compile`、
`--epochs --minibatch --clip --ent-coef --vf-coef --lr --gamma --lam`、`--lr-end --lr-decay-iters`（学習率を下げていく。下）、`--league-frac --league-size --snapshot-every`、
`--eval-every --ckpt-every --keep --keep-age`（書いてから keep-age 秒（既定 300）たっていないチェックポイントは消さない。Vast の退避 sync.py は 60 秒ごと）、`--device`（既定は cuda があれば cuda）、
`--head linear|shared`・`--card-dim`（方策の頭。下）、学習用デッキの分布 `--deck-pool --opp-pool --opps-meta --opps-split --swap-max --gear-swap --deck-variants --opp-frac --swap-pool --deck-every`（下）。

ログは `<out>/log.jsonl` に 1 反復 1 行: `wall`（実時間）、`t_env`（VecEnv の step）、`t_infer`（方策の推論）、`t_value`（ロールアウト後の価値）、
`t_gae`、`t_update`、`t_eval`、`t_ckpt`、`t_league`、`t_unaccounted`（実時間 − 内訳の合計。実時間の 10% を超えると警告）、
`steps_per_s`、`update_samples_per_s`、`avg_ep_len`（その反復に終わった局の判断の数の平均）、`avg_turns`（同、ラウンド数）、
`draws`、`truncated`（打ち切りの数）、`loss_pg/loss_v/entropy/kl/clipfrac`、`league_score`（過去の自分に対する得点率）、
`eval_random_score` と `eval_random_ci95`。反復ごとの実時間の合計と全体の実時間も最後に突き合わせる。
チェックポイント `<out>/ckpt_XXXXXX.pt` は `--ckpt-every` ごと（と最後）に残し、新しい `--keep` 個だけ保持。
中身はネット・Adam・VecEnv の全局の状態・リーグ・乱数の状態で、再開すると通しで回したのと同じ結果になる（テストあり）。

## ファイル

| ファイル | 役割 |
|---|---|
| `envs.py` | 環境の種類 → gravy_py のクラス。次元はクラスの定数から取る |
| `model.py` | `PolicyValue`（方策 MLP＋価値 MLP）、マスク付きのサンプリング、`Agent`（デバイス・AMP・compile） |
| `gae.py` | 2 席の GAE（下の「設計」） |
| `ppo.py` | ロールアウトの確保済みテンソル、収集（`Collector`）、更新（`ppo_update`） |
| `league.py` | 過去の自分のプール |
| `evaluate.py` | 2 つの方策の対戦、無作為との対戦、Wilson の 95% 区間 |
| `run.py` | 学習の本体（ログ、時間の内訳、保存と再開） |
| `show_game.py` | 学習した方策の対局を 1 局、判断ごとに 1 行で書き出す（上位 3 手・価値、最後にターンごとの要約） |
| `bench.py` | 速さの計測（`mlp --heads linear shared --table gravy|synth` で方策の頭の比較） |
| `decks.py` | デッキの表現・読み書き・合法性（Legendary を含む）・入れ替え・近傍・距離・Fabrary のテキスト |
| `deck_dist.py` | 学習用デッキの分布（自分側の入れ替え＋相手のリスト） |
| `deck_eval.py` | デッキ評価（候補 × 相手、Wilson 区間、縮小推定、先攻後攻、対比較） |
| `deck_search.py` | デッキ探索（近傍 → リッジ → 決勝 → 最終確認、onecard での符号の確認） |
| `play_stats.py` | 多数局のプレイの統計（Markdown/JSON） |
| `tests/` | GAE（参照実装との一致、MC、繋ぎ、零和の打ち切り）、マスク、保存→再開、リーグ、評価、学習して無作為に勝つ、gravy の配管（test_gravy.py） |

## 設計

### ロールアウトと推論
- `[T, N, …]` の確保済みテンソル（観測・critic 追加・マスクは u8 のまま）。VecEnv の numpy バッファを `torch.from_numpy` で見て、
  各時刻にロールアウトへ写す（CPU では 1 回の memcpy。GPU では H2D のコピー）。
- 収集中は方策だけを動かし、価値はロールアウトの後に `[T·N]` をまとめて計算する（方策・価値は収集中に変わらないので同じ値）。
- サンプリングは逆累積分布（1 行に乱数 1 個）。Gumbel-max は行動 400 で約 3 倍遅かった。
  `log_softmax(...).exp()` は塞いだ所（-1e9）で CPU の遅い経路に入る（1 回 27 ms vs softmax 1.5 ms、8192×400）ので、確率は `softmax` で別に取る。

### 2 席の GAE（`gae.py`）
- 1 つの環境の中で手番の席が入れ替わる（同じ席が続くこともある）。各席の「自分の判断の列」に沿って GAE を計算し、相手の判断は環境の遷移とみなす。
  時刻 t の判断（席 s）について、同じ局で s が次に判断する時刻 t' の価値を使って `δ = R + γ·V(t') − V(t)`、`A = δ + γλ·A(t')`。
  報酬 R は終局の勝敗だけ（その局の s の最後の判断が受け取る。相手の手で終局しても同じ）。
- 実装は時間方向に T 回だけ回し、`carry[席, 局]`（次の判断の R・V・A）を gather/scatter で更新する（局ごとのループなし）。
- **打ち切り**: 切れ目の時刻 T に手番の席 s_T には `V(状態_T)`、相手の席には `−V(状態_T)` を次の価値として与え、A の続きは 0。
  critic が隠れ情報込み（full-information）で零和なので、−V は相手から見た期待値そのもの（同じ状態・同じ方策の下の期待値の符号違い）。
  γ=1 なら偏りはない。γ<1 では相手の次の判断までの割引がずれる（小さい）。報酬が終局だけなので **γ=1 を既定**にした。
  λ<1 の打ち切りの偏り（続きの A を 0 とする）は普通の PPO と同じ。
- テスト（`tests/test_gae.py`）: 局ごと・席ごとに素直にループする参照実装と一致（γ・λ の 4 通り）／λ=1・γ=1 で
  A+V がモンテカルロの収益と一致／長いロールアウトと短く切って繋いだものが、切れ目の前に終わった局で完全に一致し、
  λ=0 では「切れ目で手番でない席の最後の判断」以外すべて一致／価値が本当の結果（神託）なら打ち切りの有無に依らず A=0
  （相手の席の −V の符号の確認。符号を + にすると 5 件落ちることを確かめた）。

### 更新
- 学習に使うサンプル（learn=True）だけを集め、優位は全体で正規化。`--minibatch`（既定 32768）× `--epochs`。
  損失は クリップした方策勾配 ＋ 0.5·価値の二乗誤差 × vf_coef − エントロピー（マスク込み）× ent_coef。勾配のノルムを切る。
- `--amp` は bf16 の autocast（GradScaler 不要）。この CPU は AMX があり、幅 512 で推論 2.4 倍・更新 4 倍になった。
- `--compile` は `torch.compile`（CPU で初回 約 25 秒）。おもちゃでは更新が約 25% 速く、損失は eager と一致した。

### 学習率（`--lr`、`--lr-end`・`--lr-decay-iters`）

既定は 3e-4 の固定。`--lr-end X --lr-decay-iters N` を付けると、下げ始めの反復 F から毎反復同じ割合で下げ、反復 F+N でちょうど X、その後は X のまま
（反復 F+k は `lr·(X/lr)^(k/N)`。最初の反復 F+1 はすでに 1 段下がった値）。F は新しい学習なら 0、再開で指定を変えたときはチェックポイントの反復で、
チェックポイントに残す。値は反復の番号だけで決まるので、途中で止めて続けても同じ列・同じ重みになる。使った値は `log.jsonl` の `lr`。

再開のときの決まり:
- 何も付けないか、付けた値がチェックポイントに残っている値と全部同じ（台本を同じコマンドで起動し直した）なら、チェックポイントの設定をそのまま続ける
  （下げている途中ならその続き。下げ方は最初からにならない）。
- 1 つでも違う値を付けたら、その時点から新しく始める。付けていない項目はチェックポイントの値を使う（学習率は、その時点で使っていた値）。
  例: 固定で回していた続きを `--lr 1e-4` で下げる。`--lr-end 3e-5 --lr-decay-iters 10000` で今の値から下げ始める。
  下げている途中や下げ終わった後に `--lr` だけ変えると、下げ方（X と N）は引き継がれ、その値からもう一度 N 反復かけて X まで下げる。
- 下げるのをやめて固定にするのは `--lr-decay-iters 0`（今の値で固定。値も変えるなら `--lr Y --lr-decay-iters 0`）。
  X が開始の値より大きい指定と、片方だけの指定はエラー。
- チェックポイントに残る `lr` は、今の値ではなく下げ始めの基準の値。なので、下げている途中に元と同じ `--lr`（例: 1e-3 から下げている途中に
  `--lr 1e-3`）を付けても「同じ値」とみなされて続きになり、1e-3 からの下げ直しにはならない（下げ直すなら値を少し変えるか、新しい `--lr-end`・
  `--lr-decay-iters` を付ける）。

経緯: 2026-12-14 に、3e-4 の固定では強さが頭打ちで、直近 3 個のチェックポイントの重みの平均が最新より強いことが分かった
（それまでの `--resume` は `--lr` を黙ってチェックポイントの値に戻していた）。

### リーグ（過去の自分）
- 先頭 `league_frac × N` 局（偶数に丸め）で、局の番号の偶奇で席 0/1 を交互に過去の自分にする。反復ごとにプールから 1 つ選び、
  その反復の間は固定。推論は該当する局（先頭の連続した範囲なのでコピーなし）だけまとめて別のネットで 1 回。
- 相手の席のサンプルは learn=False（学習に使わない）。学習側の GAE は相手の手を環境の遷移として扱う（2 席の GAE がそのまま効く）。
- プールは `--snapshot-every` ごとに今の方策を足し、`--league-size` を超えたら古いものから捨てる。プールは チェックポイントに入る。
- 局の途中で相手が入れ替わることがある（反復の切れ目）。報酬が終局だけなので害は小さいと見ている（推測。本物で気になれば局の開始時に選ぶ形にする）。

## 計測結果（CPU、参考値）

条件: Xeon 2.1 GHz（AVX-512・AMX）4 コアを他の 4 つの作業と共有（計測時の load average 1〜2）。torch 2.15 CPU 版、torch のスレッド 2。

### 配管（`python3 -m train.bench env`、エンジン抜き）
「Python から step」は行動を先に作り、`step`（Rust のスレッドで 1 手＋観測・マスクの書き込み）だけを計った。M 手/秒。

| ゲーム（観測/行動） | n | 1 スレッド | 2 | 3 | 4 |
|---|---|---|---|---|---|
| toy（14/13） | 4,096 | 9.9 | 21.7 | 24.1 | 26.2 |
| toy | 16,384 | 11.3 | 27.7 | 28.8 | 38.8 |
| toy | 65,536 | 17.7 | 41.6 | 39.8 | 46.6 |
| toy_big（600/400） | 4,096 | 12.4 | 14.4 | 12.0 | 11.0 |
| toy_big | 16,384 | 8.4 | 15.6 | 19.9 | 26.8 |
| toy_big | 65,536 | 7.4 | 13.5 | 21.1 | 32.7 |

1 手あたり 1 KB を書く toy_big で 1 スレッド 7〜12 M 手/秒（メモリの帯域で 7〜12 GB/s）。配管は本物のエンジン（目標 1 µs/手 = 1 M 手/秒/コア）より 1 桁速く、
律速にならない見込み。Rust の中だけで回す `run_random` は toy で 4 スレッド 39〜54 M 手/秒（toy_big は無作為の手の選択で 400 のマスクを 2 回なめるので遅い）。

### MLP（`python3 -m train.bench mlp`、観測 600・critic 追加 100・行動 400）
推論 = 方策の前向き＋マスク＋サンプリング（バッチ 8192）。更新 = 方策＋価値の前向き・後ろ向き・Adam、1 エポック（ミニバッチ 8192）。k サンプル/秒。
GPU の見込みは **推測**: RTX 4090 の bf16 公称 165 TFLOP/s の 30% が出るとして、FLOPs（行列積だけ）から出した上限。

| 幅×深さ | params | 推論 fp32 | 推論 bf16 | 更新 fp32 | 更新 bf16 | GPU 推論（推測） | GPU 更新（推測） |
|---|---|---|---|---|---|---|---|
| 256×2 | 0.57M | 156 | 205 | 37 | 59 | 77 M/s | 14.6 M/s |
| 256×3 | 0.70M | 151 | 301 | 33 | 58 | 64 M/s | 11.8 M/s |
| 256×4 | 0.83M | 147 | 273 | 22 | 48 | 55 M/s | 10.0 M/s |
| 512×2 | 1.40M | 78 | 224 | 16 | 53 | 32 M/s | 5.9 M/s |
| 512×3 | 1.92M | 69 | 334 | 12 | 52 | 24 M/s | 4.3 M/s |
| 512×4 | 2.45M | 54 | 232 | 8.7 | 45 | 19 M/s | 3.4 M/s |
| 1024×2 | 3.84M | 42 | 171 | 8.3 | 33 | 12 M/s | 2.2 M/s |
| 1024×3 | 5.94M | 23 | 131 | 5.4 | 19 | 7.9 M/s | 1.4 M/s |
| 1024×4 | 8.04M | 19 | 129 | 4.0 | 18 | 5.9 M/s | 1.0 M/s |

（数値は他の作業の負荷で ±30% 程度ぶれた。bf16 の推論は小さい幅ではサンプリングなどの固定費で頭打ち。）

### 学習全体（`python3 -m train.bench train`、1 反復目を除く平均）

| 条件 | 手/秒 | 内訳 |
|---|---|---|
| toy、N=4096、T=32、128×2、fp32、2 エポック | 93,900 | 更新 83%、推論 8%、価値 8%、env 1% |
| 同、`--amp` | 183,600 | 更新 80%、推論 11%、価値 6%、env 2% |
| toy、N=8192、64×2、fp32、1 エポック | 311,400 | 更新 74%、推論 16%、価値 6% |
| toy_big（観測 600・行動 400）、N=4096、T=16、256×2、`--amp`、2 エポック | 26,900 | 更新 84%、推論 8%、価値 8% |

本物の大きさの観測・ネット（256×2）でも CPU 2 スレッドで約 2.7 万手/秒（今の JAX の学習は 4090 で約 4,000 手/秒）。CPU では更新が 8 割。
GPU では更新が上の表のとおり桁で速くなる見込みなので（推測）、律速はエンジン（目標 1 µs/手）と Python の固定費に移る。そのときは
(1) VecEnv がロールアウトのバッファへ直接書く（今は各時刻に 1 回の memcpy）、(2) 対局（CPU）と更新（GPU）を重ねる、を入れる。

### おもちゃのゲームの学習結果
`python3 -m train.run --out /tmp/x --iters 30 --envs 4096 --steps 32 --width 128 --depth 2 --eval-every 5 --threads 2 --torch-threads 2`
（約 50 秒）: 無作為との得点率 反復 5 で 0.788、反復 10 で 0.995、反復 30 で 0.998。
評価（2048 局 × 2）: 反復 30 vs 無作為 0.9993 [0.9978, 0.9998]、反復 30 vs 反復 10 0.740 [0.726, 0.753]、無作為 vs 無作為 0.5015 [0.486, 0.517]。

## 本物のエンジン（--env gravy）

### 観測の正規化
観測は engine/src/obs.rs（版 `OBS_VERSION` = 3。次元はエンジンから: 2026-12-13、プール 59 枚で方策 3611・critic 追加 657。中身は engine/README.md）。各区間の最大値の目安を
`gravy_py.gravy_obs_layout()` から読み、次元ごとに 1/最大値を掛ける（`net_config["scale"]`。全次元 1/8 の固定はおもちゃだけ）。
チェックポイントに観測の版・観測と critic の次元・行動数（`net_config` の `obs_version`・`obs_dim`・`cobs_dim`・`n_actions`）を入れ、
どれかが今のエンジンと違えばはっきりしたエラーで再開しない（`run.check_compat`。カードの実装で行動の種類が増えると行動数が変わる）。各次元の名前は `train.envs.obs_names("gravy")`。

### 速さ（CPU、参考値。4 コアを他の作業と共有、load average 2 前後、torch 2 スレッド）
VecEnv（`python3 -m train.bench env --env gravy`。無作為の手、1 手 = 合法手 2 つ以上の判断 1 つ＋観測・critic・マスクの書き込み）。M 判断/秒:

| n | 1 スレッド（Python から step） | 2 スレッド | 1 スレッド（Rust 内ループ） | 2 スレッド |
|---|---|---|---|---|
| 4,096 | 0.70 | 1.22 | 0.56 | 1.05 |
| 16,384 | 0.74 | 1.15 | 0.85 | 1.36 |

1 スレッドで約 1.4 µs/判断（エンジンの step_auto と観測の符号化 約 0.55 µs・critic 約 0.13 µs を含む）。

学習全体（`bench train --env gravy`、N=4096、T=32、256×2、`--amp`、ミニバッチ 16384、2 エポック）: **16,018 判断/秒**。
内訳: 更新 78.7%、価値 12.1%、推論 7.0%、env 2.1%。CPU では更新が律速で、エンジンは 2% しか使っていない。

### CPU だけの短い学習（動作確認）
`python3 -m train.run --env gravy --out /tmp/agentD2/runs/g1 --iters 30 --envs 4096 --steps 32 --width 256 --depth 2 --amp --threads 2 --torch-threads 2 --eval-every 5 --eval-envs 512 --ckpt-every 5 --keep 0 --minibatch 16384`
を 5 分で切り、`--resume` で反復 55・80 まで繋いだ（反復の実時間の合計 12.5 分、1,049 万判断、反復あたり 13.1 万判断、評価込みの平均 約 1.4 万判断/秒）。

| 反復 | 5 | 10 | 15 | 20 | 25 | 30 | 35 | 40 | 45 | 50 | 55 | 60〜80 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 無作為への得点率（512 局） | 0.537 | 0.640 | 0.819 | 0.885 | 0.854 | 0.978 | 0.976 | 0.992 | 0.990 | 0.996 | 1.000 | 1.000 |

- 評価（1024 局、席を半々）: 反復 80 vs 無作為 **1.000 [0.996, 1.000]**、反復 80 vs 反復 25 0.988 [0.980, 0.993]、反復 80 vs 反復 55 0.818 [0.794, 0.841]、
  無作為 vs 無作為 0.503 [0.472, 0.534]。エントロピーは 1.21 → 0.39。
- 1 局の長さ（1024 局、平均 / 中央値。ラウンド = 両者のターン 1 回ずつ）:

| 対局 | 判断 | ラウンド | 引き分け（打ち切り） |
|---|---|---|---|
| 無作為 vs 無作為 | 691 / 604 | 58.6 / 39 | 6.1% |
| 反復 30 同士 | 424 / 425 | 22.6 / 23 | 0% |
| 反復 55 同士 | 571 / 572 | 29.3 / 29 | 0% |
| 反復 80 同士 | 671〜706 / 592 | 46〜52 / 28 | 6〜8% |
| 反復 80 vs 無作為 | 398 | 23.8 | 0% |

  人間の対局（10〜12 ラウンド）よりずっと長い。学習が進むと守り（ブロック）を覚えて長くなり、反復 80 同士では両者のデッキが尽きて
  ブロック専用のカード（Sunken Treasure）だけが手札に残る膠着が 6〜8% 出た（Talishar は山札切れで終局しないので、上限 2000 判断で打ち切り）。
- ログの `avg_ep_len`・`avg_turns` は「その反復に終わった局」の平均なので、局の長さが伸びている間は短い局に偏る（反復 80 で 564 判断・27.4 ラウンド、
  打ち切り 0 と出ていたが、新しく始めた 1024 局では上の表のとおり）。反復 63 の打ち切り 53 は、反復 1 に始めた無作為の局が 2000 判断に達したもの。
- 対局の書き出し（`show_game`）で見つけた、おかしく見える手（学習の初期、反復 25）: 2 パワーの攻撃に手札 4 枚と装備 2 つで全部ブロックする。
  反復 80 でも、山札切れの後は Compass の能力とパスを繰り返すだけになる（他に出せる手がない）。

### 未対応
- 学習の前の fuzz（DESIGN.md 4 章、96 局）はまだ。
- 対局（CPU）と更新（GPU）を重ねる構成、VecEnv からロールアウトのバッファへの直接の書き込みはまだ。

## デッキ（局ごとのデッキ・評価・探索・学習用の分布）

VecEnv は局ごとに席ごとのデッキを集合から選べる（`pyenv/README.md` の「局ごとのデッキ」）。デッキは `data/decks/*.json` の形
（`hero`・`equip`・`deck`（カード ID → 枚数））で、`train/decks.py` が読み書き・検査・入れ替えをする。カードの属性と実装済みかは
エンジンのカード表（`gravy_card_table()`）、規則の数はエンジン（`gravy_deck_rules()`）から取る（Python に表・数を書かない）。
合法性の規則の正は Rust の `parse_side`（pyenv）で、`train/decks.py` はその写し（一致はテストで確認）。

### 相手のリスト（ミラー用、ユーザーの決定 2026-12-13）
- 相手に使う人間のリストは `data/decks/mirror_1207/`（m = ミラーの対局のリスト、s = 補うリスト）。重み（ミラー 50%・補う 50%）と
  `train`／`holdout` の分け方は `data/decks_meta/mirror_1207.json`。`deck_dist.load_opps_meta(meta, split)` が読み、重みは選んだ側の中で正規化。
- **学習（`run.py --opps-meta`）と探索の途中（`deck_search` の第 1・2 段）は train の側だけ**。holdout は `run.py` では選べない。
  **最終確認（`deck_search` の第 3 段、`deck_eval --opps-split holdout`（`--opps-meta` のときの既定））は holdout の側だけ**で測る。
- 重みつきの評価: 組ごとの局数は同じにし、成績は相手ごとの得点率の重みつき平均（層別。区間は正規近似）、対比較も相手ごとの差の重みつき平均。
- 人間のリストは相手のデッキと探索の出発点としてだけ使う（学習の教師にしない）。
- 今（v1.1 の 29 枚が未実装）はリストの多くが未実装のカードを含み VecEnv に入らない。入らないリストがあれば理由を要約して止める
  （黙って除くと重みが変わるため）。また人間のリストの Ally は 12〜21 枚で、エンジンの MAX_ALLY（16）を超えるリストが 20/80 ある
  （K3 が 24 に広げる予定）。テストは v1 だけの小さな組（`train/tests/mini_meta.py`）で書いてある。

### 評価（`deck_eval.py`）
- 候補 C 個 × 相手 O 個 × 組ごとに `--games` 局。VecEnv 1 つに全部流す: 局 i は組と複製番号を持ち、席 0 = 候補・席 1 = 相手に固定、
  各局でちょうど `--games-per-env`（偶数）局を数え、先攻は交互（どの組も先攻・後攻が同数）。両席とも同じ方策。
- 種の番号を (相手, 複製) にしてあるので、どの 2 つの候補も同じ相手・同じ切り混ぜ・同じ先攻で比べる（共通の乱数）。
  `--pairs` で基準（`--ref`）との対の差と 95% 区間、「良い / 悪い / 差なし」を出す。方策のサンプリングの乱数は共通にしていない。
- 出力: 得点率（勝 1・分 0.5）と Wilson の 95% 区間、縮小推定（経験ベイズ: τ² = 観測の分散 − 平均の誤差²）の順位、先攻・後攻別、
  相手ごとの内訳、平均ラウンド、打ち切りの割合（JSON と Markdown）。同じ seed・局数・スレッド数で同じ結果（確認済み）。
- 速さ（参考、共有 CPU・torch 2 スレッド・幅 256×2）: 384 局（約 1,400 判断/局）で 14 秒。

### 探索（`deck_search.py`）
1. 第 1 段: 基本のリスト＋1..kmax 枚入れ替えの近傍 `--n-cands` 個を `--games1` 局ずつ。カードの枚数の差でリッジ回帰（重み = 局数、
   標準誤差はサンドイッチ）。メインの枚数が一定なので係数は「平均的な 1 枚に対する価値」で、入れ替え −Y +X の予測は b_X − b_Y。
2. 第 2 段: 回帰の予測（`--rank-by reg`）の上位 `--top` 個＋基本を新しい seed で `--games2` 局。縮小推定で 1 位を選ぶ。
3. 第 3 段: 1 位と基本を別の seed・**holdout の相手**（`--opps` を渡したときは `--confirm-opps`、無ければ同じ相手）で `--games3` 局の対比較。区間が 0 をまたげば基本のまま。
- 相手: `--opps`／`--opp-dir` が無ければ `--opps-meta`（既定 data/decks_meta/mirror_1207.json）。第 1・2 段は `--opps-split`（train）、第 3 段は `--confirm-split`（holdout）。
- `--onecard K`: 回帰の係数の差の符号を、1 枚入れ替えの直接の対比較で確かめる（`onecard.md`）。
- 出力: `stage{1,2,3}.{json,md}`、`card_values.csv`、`best.json`、`best_fabrary.txt`（Fabrary の取り込みの形は推測。要確認）、`summary.md`。
- v1 のプール（メイン 22 種がすべて基本のリストに入っていて、3 枚未満の札は 3 種だけ）では探索の幅がほとんど無い。
  道具の確認として v1 で回した結果（ckpt 120 反復の方策、近傍 48・16 局 → 上位 6・64 局 → 256 局、onecard 6 個 × 256 局、約 3 分）:
  回帰の符号と直接比較の符号は、直接比較で区間が 0 をまたがなかった 3 個すべてで一致（またいだ 3 個では 1 個一致）。
  例: −Chum +Fearless は回帰 −9.8%pt・直接 −13.9 [−22.2, −5.6]%pt。最終確認は「差なし」（+3.5 [−4.6, +11.7]）。

### 学習用デッキの分布（`deck_dist.py`、`run.py --deck-pool`）
- 自分側: `--deck-pool`（基本のリストのディレクトリか 1 ファイル）から 1 つ選び、0..`--swap-max` 枚を入れ替え（一様）、確率
  `--gear-swap` で装備を 1 部位入れ替える。`--deck-variants` 個を等確率。入れ替え候補は `--swap-pool`（無ければ実装済みのメイン全部）。
- 相手側: `--opps-meta`（train の側を重みつき）か `--opp-pool`（等確率）のリストをそのまま（人間のリストを相手として使う。教師にはしない）。
  相手のリストの重みの合計 `--opp-frac`（既定 0.5）、その中はメタの重み。
- 自己対戦では両席が同じ混合分布から独立に引く。`--deck-every` 反復ごとに (seed, 反復) の乱数で作り直す（再開しても同じ列）。
- チェックポイントの `deck_dist` に設定とデッキの中身を保存し、再開ではそれを使う（ファイルが消えても同じ。テストあり）。
- ログ: `deck_games`、`deck_distinct`、`variant_vs_opp_score`（自分側の変種から見た相手のリストへの得点率）、`t_decks`。
- deck_id はデッキの中身の hash（28 ビット）なので、反復をまたいで同じデッキは同じ番号。

### 方策の頭（`--head shared`）
- `logit(種類, カード) = q_種類(h) · e_カード + b_行動`。種類は行動表の (kind, zone)（A_CHOOSE はゾーンごと）、e は種類の間で共有。
  カードに結び付かない行動（パス、はい/いいえ、ボタン、スロット、並び、効果）は普通の線形。行動表は `envs.action_table`
  （gravy はエンジンの `types::action_table()` = `gravy_py.action_table()`。頭は最初の 3 列（種類・ゾーン・カード）を見る）。
- 速さ（CPU 2 スレッド、幅 256×2、バッチ 4,096、他の負荷が大きく ±30% はぶれる）: 今の 528 行動で 推論 linear 74〜99k/s・
  shared 58〜77k/s、更新 16〜19k/s・17〜18k/s（ほぼ同じ）。カード上限 128 の仮の表（1,776 行動、観測 1,500）で 推論 29〜31k/s・
  15〜32k/s、更新 6〜11k/s・7〜9k/s（params は shared が 1.14M・linear 1.46M）。
- 学習が壊れないこと: おもちゃで 12 反復で無作為に 0.9 超（テスト）。v1 の Gravy で shared＋学習用デッキの分布（基本 1・相手 1、
  入れ替え 0..3）が 20 反復で無作為に 0.86、40 反復で 0.98（linear・分布なしは 0.82 / 0.996。CPU、N=1024、T=32）。

## 対局を読む（ゴール 2）
- `show_game.py`: 各判断で選んだ手と確率、価値（critic、手番の席から見た −1..1。隠れ情報込み）、方策の上位 3 手と確率。
  終局の後にターンごとの要約（ライフと差、出した Ally、作った Gold（下限）、ブロックの数、ターンの持ち主がプレイした札）。
- `play_stats.py`: 多数局（VecEnv）で、カードごとのプレイ（手札・墓地から・アーセナルから）/ピッチ/ブロック/アーセナルの割合、
  1 ターンの判断の数、攻撃対象で Ally を選んだ割合（ヒーローも選べた選択の中でも）、装備・ヒーローの能力・Ally の起動・アイテムの回数、
  Gold を作った数（下限）、先攻の勝率、ラウンド数の分布。行動の意味は行動表・フェイズの名前・`action_cards` から（Python に番号を書かない）。
- 例（120 反復の方策の自己対戦 128 局）: 攻撃対象を選べる場面の 98.8% で Ally を狙う、Compass の能力は 1 局 72 回（≒ 毎ターン）、
  Gravy Bones の能力は 1 局 0.1 回、Avast Ye! は 96% がアーセナル、Blood in the Water は 87% がピッチ。
