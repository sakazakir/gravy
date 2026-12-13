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
