# NOTES_K2 — 担当 K2（v1.1 のカード 10 枚）

作業ツリー `/home/user/wt/k2`（ブランチ `wt-k2`、出発点 b4170d4）。Talishar b34ad12b。スクラッチ `/tmp/agentK2/`。

## カードごとの状態（2026-12-13）

| カード | 状態 | 根拠にした確認 |
|---|---|---|
| saltwater_swell_red / _yellow | 済 | 記録（青と同じコード。上が青のときだけピッチ）、単体テスト `saltwater_variants_reveal_only_non_blue` |
| jittery_bones_red / _yellow | 済 | 記録、mod `grave.py`、効果の名前はカード ID（`jittery_bones_red` など）。テスト `jittery_variants_effect_names` |
| back_alley_breakline_red / _yellow | 済 | 記録（墓地経路のみ。ピッチ経路は青だけ）、テスト `back_alley_red_from_deck_by_jittery` |
| restless_bones_blue | 済 | Jittery と同じ処理、効果 `restless_bones_blue`。記録・テスト `restless_discards_fiddler` |
| fiddlers_green_red | 済 | 「墓地に置かれたとき」の誘発（どこからでも）→ 3 ライフ。記録・mod `grave.py`（回復 47 回）、テスト 2 件 |
| sea_legs_yellow | 済 | 手札から墓地（`F_HAND`）のときだけ誘発 → Goldkiss Rum。記録・mod `grave.py`、テスト 2 件 |
| eye_of_ophidia_blue | 済 | ピッチの誘発 → OPT（`A_OPT`）。記録（OPT 21 回＋）、mod `eye.py`（OPT 53 回、デッキ 1 枚 9 回）、`eye0.py`（デッキ 0 → 飛ぶ）、`eyedeck.py`（デッキからピッチ）、テスト 7 件 |

## 決めた共通の仕組み

- **墓地に置かれたときの誘発**: `Game::add_graveyard_from` の中、墓地に積む直前（Gravy のフラグ・Ally の数の後）で `cards::v11_k2::grave_trigger` を呼ぶ（CardSetters.php:851-859 と同じ位置）。
  手札から墓地の経路は `cards/mod.rs` の `discard_from_hand` に集まっている（OP_C_DISCARD_HAND・OP_C_MZ_DISCARD・OP_C_LOAN_DISCARD・Jittery 系の手札の捨て）ので、そこを `F_HAND` にした。
  他の `add_graveyard` の呼び出し（チェインが閉じる・防御・Ally/装備の破壊・デッキから・アーセナルの破壊・解決したカード）は手札からではないので `F_NONE` のまま（Sea Legs は誘発しない、Fiddler's Green は誘発する）。
  シナリオの初期の墓地（config.rs）は `add_graveyard` を通るが、直後に `n_layers = 0` で層を消すので誘発は残らない（runner も同じ）。
- **`Game::gain_life`**: `life += n`。上限なし。回復を止める効果はプールに無い。class state `HealthGained` は規則で読まず照合もしないので持たない。
- **OPT**: 行動の種類 `A_OPT = 16`（区間 8、`N_ACTIONS` 2868 → 2876）。引数 = 並びの番号 × 3 + 上に置く枚数（見るのは最大 2 枚なので 0..5）。同名 2 枚なら並べ替えは 1 通り。
  フェイズ `PH_OPT = 24`（名前 "OPT"）。決定キュー: `OP_C_OPT_FIND`（170: 上 2 枚をデッキから取り除き `opts` に `Z_OPT`（12）＋カード ID で置く、0 枚なら PASS）→
  `OP_C_OPT_PROMPT`（171、subsequent）→ `OP_C_OPT_DO`（172、subsequent にしない: パスは「見た順のまま全部上」）。
  聞いている間の 2 枚は `g.opts` にあり、どのゾーンにも無い（`cards::in_transit` に足した）。`Game` の大きさは変わらない（2456 バイト）。
  既知情報: 取り除くときは `kn_deck_removed(.., to_hand=false)`、上に戻すときは `kn_put_top(public=false, own=true)`（持ち主だけ）、
  下に置くときは非公開なので `bot_pub` を 0 にし、それまでの下の既知のカードは `kdeck`（位置の分からない既知）へ。
- **色違い**: `v11_k2::is_jittery`・`is_back_alley`・`is_saltwater`。v1 の青の分岐はそのまま、赤・黄・Restless は `v11_k2::play_ability` から同じ DQ 操作（`OP_C_JITTERY_OPTS`・`OP_C_JITTERY_DO`、`f.p` = カード）を積む。
  `OP_C_JITTERY_DO` は Back Alley の誘発の条件と go again の効果を `is_jittery`・`jittery_effect` で見る。

## 使った定数

- 効果 `E_JITTERY_RED` 40、`E_JITTERY_YELLOW` 41、`E_RESTLESS` 42
- 決定キュー `OP_C_OPT_FIND` 170、`OP_C_OPT_PROMPT` 171、`OP_C_OPT_DO` 172
- フェイズ `PH_OPT` 24、ゾーン `Z_OPT` 12、行動 `A_OPT` 16

## 共有のファイルに足した行

- `game.rs`: `PH_OPT` の定数と `phase_name` の 1 行、`add_graveyard_from`（引数名 `_from` → `from`、Back Alley の判定を `is_back_alley` に、`grave_trigger` の呼び出し）、`gain_life` のコメント
- `types.rs`: `A_OPT`、`N_KINDS` 17、`ACTION_BLOCKS` の 1 行、`N_ACTIONS` の検査 2876、`kind_name`・`action_table` に `A_OPT`
- `cards/mod.rs`: `play_ability`・`process_trigger`・`exec_op`・`combat_effect_active`・`effect_name`・`effect_card` に 1 行ずつ、`discard_from_hand` を `F_HAND`、
  `OP_C_JITTERY_DO` の Jittery 判定と効果 ID（3 行）、`in_transit` に OPT の 1 行
- `flow.rs`: `pitch_from_deck`・`pitch_card` に `on_pitch` の 1 行ずつ、`pass_input` の対象に `PH_OPT`
- `legal.rs`: `legal` に `PH_OPT`、`apply` に `A_OPT`、`opt_card` に `Z_OPT`
- `snapshot.rs`: `normalize` に `A_OPT`、`option_cards` で ORDERTRIGGERS の選択肢をカード ID のまま出す（範囲外の修正）
- `bin/selfplay.rs`: ライフの上限の目安 40 → 99（回復があるので）
- `tests/actions.rs`: `N_ACTIONS` 2876 と `A_OPT` の番号

## 計測（4 コア共有、負荷 12〜17 で大きくぶれる）

- `bench` legal+step: 出発点 932〜1150 ns/手、K2 931〜1123 ns/手（交互に 3 回。差は負荷のぶれの範囲）。負荷の低いとき出発点 410 ns/手。手数は同じ（2,011,076 手）。`Game` 2456 バイト（変わらず）。
- `cargo test --release`: 79 件通過・失敗 0（v11_k2 17 件を含む）。
- `replay traces/` 66/66、`traces2/` 96/96。
- `selfplay 2000 7 /tmp/agentK2/deck_k2.json`（K2 のカード 12 枚入り）: 不変量の違反なし。`selfplay 1000`（v1）: 違反なし。

## 記録の一致

- 自分の記録（`--swap 12 --swap-from <K2 の 10 枚>`、`gravy_best_1207.json` が基本）: seed 42000〜42015（16 局）、42100〜42131（32 局）、42200〜42255（56 局）の **104 局すべて最後まで一致（69,083 手）**。
  この中で OPT 109 回、Fiddler's Green の回復 83 回、Back Alley の AP 53 回。記録は `/mnt/project-files/gravy/traces_k/K2.tar.gz`（tr1〜tr3 と mod）。
- エンジン主導の照合 `engine/tools/lockstep.py --deck /tmp/agentK2/deck_k2.json`（K2 のカード 12 枚入り）seed 42300〜42305 の 6 局: すべて終局か上限まで一致（3,862 手）。
- 並走（lock2.py、エンジン主導）: mod `eye.py` 24 局、`grave.py` 20 局、`eye0.py` 1 局、`eyedeck.py` 2 局、すべて食い違いなし（最大手数か終局まで）。
- `traces_v11b`（200 局）: 最後まで一致 0 局（他の担当のカードが未実装）。一致した手の合計 3,325（出発点 2,709）。
  止まった所: 84 局が #0（Crown of Dominion の開始時の Gold、K4）、115 局が他の担当のカード（trace の前後の入力・ログ・層に名前が出る）が関わる所、1 局（g5060）が Swiftwater Sloop の High Tide（K4）。**K2 のカードが原因のずれは 0**。
