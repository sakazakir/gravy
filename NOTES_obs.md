# NOTES_obs.md — 担当 D2（観測の符号化と VecEnv・学習の接続）の進み具合

## 1. engine/src/obs.rs（済）
- OBS_VERSION 1、OBS_DIM 1454、COBS_DIM 338（NC = 30 種、TOP_K = 4）。
- 符号化は 1 本の関数を「書き込み」と「区間の名前の記録」の 2 つの受け手（Sink）で呼ぶので、`obs_layout()` と書き込みがずれない。
- 方策: 全体（フェイズ、turn2、手番、先攻、ターン、プロンプト/支払い中のカード、効果 ID×持ち主）、
  プレイヤー×2（スカラー、装備 6 スロット、Ally 16 スロット）、チェイン、層、カード種類ごとの枚数 13 本。
- critic 追加: 相手の手札・裏向きアーセナル・デッキの内訳、両者のデッキの上 4 枚の one-hot。
- 判断: 墓地の裏向きのカードは両者とも内訳を入れた（表で公開された後に裏になるので、記憶していれば分かる。
  相手のリストと「見えていないカードの内訳」からも導ける）。相手の pending_naa は入れない（手札の中身）。
- テスト（engine/tests/obs.rs）: 長さの合計、漏れ（相手の手札＋デッキ＋裏アーセナルの並べ直し、自分のデッキ順で方策の観測が不変、
  critic は 72% で変わる）、公開情報の変化で変わる、席の対称性（観測・critic・合法手）、255 に張り付かない（turn_no 以外）。
- 速さ: 方策 543〜568 ns/回、critic 109〜138 ns/回（test プロファイル opt 2、他の負荷あり、load 2.3）。範囲検査を外しても変わらなかった。

## 2. pyenv の GravyVecEnv（済）
- `EnvCore` に `type Cfg`（全局で共有する設定）を足し、`blank/reset/step_auto` が受け取る形にした（おもちゃは `()`）。
  統計用の既定メソッド `truncated()`・`turns()`・`describe()` も足した。VecCore は局ごとに打ち切りの数と最後の局のターン数を持つ（保存しない）。
- `GravyVecEnv(n, threads, seed, decks=パス or [席0, 席1], max_decisions=2000)`。追加の関数 `gravy_obs_layout()`・`gravy_critic_layout()`・
  `gravy_action_name(i)`、定数 `GRAVY_OBS_VERSION`。メソッド `truncated_counts()`・`last_turns()`・`describe(i)`（JSON: 席・フェイズ・ライフ・snapshot・合法手の正規化）。
- 開始: デッキ 60 枚をテンプレートにし、reset で切り混ぜて上 4 枚を手札、先攻は種から（確保なし）。
- 1 手は step → 合法手が 1 つの間は自動で進め、最後の列挙を GravyEnv.legal に残してマスクと次の手の照合に使う（legal() を余分に呼ばない）。
- build.py は ../engine/src の変更でも作り直すようにした。
- テスト: Rust 4 件（cargo test --no-default-features）、Python 9 件（pyenv/tests/test_gravy_env.py）。全 18 件 3.6 秒。
- 無作為 2 スレッド・n=1024・Python ループ込みで約 45 万 判断/秒、1 局の平均 約 756 判断、上限 2000 での打ち切り 約 2%。

## 3. train の接続（済）と計測
- `--env gravy`、`--decks`、`--max-decisions`。正規化は obs_layout の 1/最大値（net_config の `scale`、`obs_version` を保存。版が違うと再開しない）。
- ログに avg_ep_len・avg_turns（ラウンド）・draws・truncated、評価に eval_draws・avg_turns。`train/show_game.py`。
- VecEnv（python3 -m train.bench env --env gravy --ns 4096 16384 --threads 1 2）: Python から step 0.70/1.22 M 判断/秒（n=4096、1/2 スレッド）、
  0.74/1.15（n=16384）。Rust 内ループ 0.56/1.05、0.85/1.36。
- 学習全体（bench train --env gravy N=4096 T=32 256×2 --amp mb 16384）: 16,018 判断/秒。更新 78.7%、価値 12.1%、推論 7.0%、env 2.1%。

## 4. 短い学習（CPU だけ）
- `python3 -m train.run --env gravy --out /tmp/agentD2/runs/g1 --iters 30 --envs 4096 --steps 32 --width 256 --depth 2 --amp --threads 2 --torch-threads 2 --eval-every 5 --eval-envs 512 --ckpt-every 5 --keep 0 --minibatch 16384`
  を timeout 330 で回し、`--resume` で 55 → 80 まで繋いだ。
- 無作為への得点率（512 局）: 反復 5 0.537、10 0.640、15 0.819、20 0.885、25 0.854、30 0.978、35 0.976、40 0.992、45 0.990、50 0.996、55 1.000。
- 自己対戦の 1 局: 反復 30 で 363 判断・19 ラウンド → 反復 55 で 585 判断・28.8 ラウンド（長くなった）。打ち切り 0。
- 反復 80 まで（実時間 12.5 分、1,049 万判断）。60〜80 は無作為に 1.000。評価 1024 局: 80 vs 無作為 1.000、80 vs 25 0.988、80 vs 55 0.818。
- 1 局の長さ（平均/中央値）: 無作為同士 691/604 判断・58.6/39 ラウンド（打ち切り 6%）、反復 30 同士 23 ラウンド、55 同士 29、80 同士 中央値 28（打ち切り 6〜8%: 山札切れの膠着）。
- 学習ログの avg_ep_len は「その反復に終わった局」の平均で、長さが伸びている間は短い局に偏る（評価の数値を正とする）。
- show_game は torch の乱数を seed で固定（同じ seed なら同じ局）。evaluate に中央値。
