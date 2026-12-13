# engine — Gravy Bones ミラー専用のルールエンジン（Rust）

Talishar（コミット b34ad12b）と判断点まで 1:1 で同じに動くことを目標にした、Gravy Bones（CC）ミラー専用のエンジン。
ルールの正は Talishar で、違いはすべてこちらのバグとして扱う。設計の考え方はリポジトリの `DESIGN.md`、Talishar とのやり取りの
語彙は `docs/TALISHAR_PROTOCOL.md`。

## 構成

| ファイル | 役割 |
|---|---|
| `src/game.rs` | 状態（`Game`・`Player`・`Layer`・`Effect` など）。全部固定長の POD（`Copy`）で、ヒープを持たない。ゾーン操作（墓地・アイテム・効果の出し入れ） |
| `src/types.rs` | フェイズ・行動（`Action` = 種類<<8 \| 引数、`N_ACTIONS` = 528 の固定添字）・`ActionList`・固定長の `Zone<N>` |
| `src/config.rs` | 開始局面（シナリオ JSON・デッキ JSON から）と `Game::new` |
| `src/flow.rs` | 進行の本体。Talishar の決定キュー（`dq`、`OP_*` の継続フレーム）、層（`LK_*`）、優先権、プレイと支払い、チェイン・ダメージ・リンクの終わり・ターンの終わり |
| `src/legal.rs` | 合法手の列挙（`legal`）、行動の適用（`apply`）、自動処理（`macros` = Talishar の ProcessMacros）。`step` = `apply` + `macros` |
| `src/cards/mod.rs` | カード固有の部分（直書き）。プレイできるか、能力の種類、プレイ・解決・誘発・ヒット時の効果、カード固有の DQ 操作（`OP_C_*`、100 以上） |
| `src/cards_gen.rs` | カードの静的データ（生成物） |
| `src/snapshot.rs` | 照合用: runner.php と同じ形の Snapshot、`snapshot_x`（state.x の一部）、行動の正規化入力。対局の経路では使わない |
| `src/bin/replay.rs` | Talishar の記録（`traces/*.jsonl`）を再生して照合 |
| `src/bin/selfplay.rs` | 無作為の方策で多数局を流し、不変量（カードの保存、合法手の行動番号が重ならない、ゾーン・Ally の溢れが無い など）を確かめる |
| `src/bin/bench.rs` | 速さ（1 コア） |
| `src/bin/serve.rs`・`tools/lockstep.py` | エンジンと Talishar を 1 手ずつ並べて動かす自己照合（replay と同じ厳しい照合。偏った方策 `--policy aggro` と局面の差し替え `--mod`） |
| `tools/lockstep_mods/*.py` | lockstep の開始局面（と方策）の差し替え: deckout・lowlife・many・wg・defend（PR #1 の第三者レビューの道具） |
| `src/bin/stepper.rs` | デバッグ用: 手順を流して各手の状態を出す |
| `tests/rules.rs` | 規則ごとの単体テスト |
| `tests/fixes.rs` | Talishar の記録との照合で見つかったずれの回帰テスト（1 つのずれに 1 つ、根拠の `ファイル:行` と trace の判断点つき） |

### 動き方の要点

- `Game::step(a)` は `apply`（ProcessInput に当たる）→ `macros`（ProcessMacros: 自動パス・選択肢 1 つの自動選択、10 回で打ち切り）。
  `macros` が止まった所が判断点で、Talishar の判断点と 1 対 1 に対応する。
- 決定キューは Talishar の DecisionQueue をそのまま写した継続フレームの列（`Frame { op, player, p, sub }`）。
  `add_dq`（後ろへ）・`prepend_dq`（前へ）、`sub` は Talishar の「前の結果が PASS なら飛ばす」。プロンプトを出す操作は `Ret::Prompt` を返して止まる。
- 層（`layers`）は Talishar の `$layers`。一番下（添字の最後）から解決する。優先権は `layer_prio`（`$layerPriority`）と
  `should_hold_now`（ShouldHoldPriorityNow）で決まる。
- 今ターンの効果は `eff`（`currentTurnEffects`）。`active` は「今の攻撃に当たっている」印で、リンクの終わり（`finalize_chain_link` の
  CleanUpCombatEffects）で消える。チェイン中に足した「次の攻撃」の効果は `eff_cc`（`currentTurnEffectsFromCombat`）に置き、リンクの終わりで `eff` へ写す。
- `ctx` は `$EffectContext`。「Gravy Bones が元で選択肢が全部同じカードなら自動で先頭」の自動選択（AI/PlayerMacros.php:351-380）に使う。
- `ab_idx` は `CS_AbilityIndex`。PlayCard の 1 回目にプレイ元の添字、能力を選ぶカードは選んだ能力、層の解決で層の値になる。
  `is_layer_step` が一番下の層を「攻撃」と読むかどうかに効く（Talishar は今の手番側の値を読む）。

## フックの足し方（カードの挙動を足す・直す）

カードの処理は `src/cards/mod.rs` に集め、`flow.rs` からは決まった入口だけを呼ぶ。入口と Talishar の対応:

| 入口 | Talishar | 使いどころ |
|---|---|---|
| `hand_playable`・`equip_playable`・`item_playable`・`ally_playable` | IsPlayable | 合法手に出すか |
| `resolved_ability_type`・`is_modal`・`default_ability`・`add_prepitch_dq` | GetResolvedAbilityType・GetAbilityTypes・AddPrePitchDecisionQueue | 能力の種類とボタン |
| `play_cost`・`pay_zone_costs`・`pay_ability_costs` | 支払い | コストと追加コスト |
| `play_ability`（`F_PLAY` など from ごと） | PlayAbility | 解決したときの効果 |
| `process_ability`・`process_trigger` | ProcessAbility・ProcessTrigger | 能力の層・誘発の層 |
| `on_attack` | 攻撃開始時の効果の適用 | 「次の攻撃」系の効果 |
| `combat_effect_active` | IsCombatEffectActive | リンクの終わりに消える効果 |
| `hit_effects` | ヒット時の誘発 | |
| `begin_end_phase_triggers` | 終了フェイズの誘発 | |
| `exec_op` | カード固有の DQ 操作 | `OP_C_*` を足して `add_dq` で積む |

手順:

1. Talishar の該当箇所を読み、どの入口に当たるかを決める（Talishar のコードは写さず、自分の言葉で書く）。
2. 選択肢を出す処理は `OP_C_*` を足し、`exec_op` で `prompt(g, PH_..., カード)` を返す。結果は次のフレームの `last`（`Lr`）で受ける。
3. 状態を足すときは固定長にする（`Vec` は使わない）。`config.rs` の初期化にも足す。
4. 根拠の `ファイル:行` をコメントに書き、`tests/fixes.rs`（記録のずれ）か `tests/rules.rs`（規則）にテストを 1 つ足す。
5. `cargo test --release -q`、`selfplay`、`replay` を通す。

## 使い方

```bash
cd engine
cargo build --release -j 2
cargo test --release -j 2 -q                               # 単体テスト
./target/release/replay ../traces/*.jsonl                  # Talishar の記録と照合（既定で厳しい照合込み）
./target/release/replay -v ../traces/g1001.jsonl           # 1 手ずつ表示
./target/release/replay --loose ../traces/*.jsonl          # state.x を比べない（診断用）
DUMP_DIFF=1 ./target/release/replay ../traces/g1001.jsonl  # 食い違った時点のエンジンの状態と合法手を出す
CTX_DIAG=1 ./target/release/replay ../traces/*.jsonl       # $EffectContext の最初の食い違いを出す（診断用、照合には入れない）
./target/release/selfplay 1000                             # 1000 局の不変量の確認
./target/release/bench 2000                                # 速さ（1 判断の ns）
python3 tools/lockstep.py --games 5 --seed0 1              # Talishar と並べて自己照合（要 /tmp/Talishar と php）
python3 tools/lockstep.py --games 12 --seed0 801 --mod defend               # 全部ブロック・Instant 優先（多数ブロックの筋）
python3 tools/lockstep.py --games 12 --seed0 721 --policy aggro --mod many  # 多数の Ally の筋
```

`replay` の出力は局ごとに「一致した手数、止まった理由」（`終局`・`打ち切り（記録側）` は最後まで一致）と、最後に合計。

## 照合で比べるもの（replay）

毎行、次を比べ、最初の食い違いでその局を止める。

1. Snapshot の主な項目: phase・current・main・winner・ap・layers・chain・chain_owner・links・turn・past_links、各プレイヤーの
   life・hand・deck・grave・banish・pitch・arsenal・auras・items・allies・resources・ally_state・char。プロンプトのときは options。
2. 合法手の集合（正規化入力）。
   デッキ順は、記録の前の行に `shuffled` があるプレイヤーだけ記録の並びで上書きする（それ以外で並びが違えば不一致）。
3. 厳しい照合（`state.x` と `Game::snapshot_x` / `snapshot::talishar_x`。`--loose` で外せる）:

| 項目 | 比べ方 |
|---|---|
| 今ターンの効果 | `効果の名前/プレイヤー` の多重集合（並びは比べない） |
| class state | NumGoldCreated・NumAllyPutInGraveyard・NumWateryGrave・NextNAACardGoAgain・NumActionsPlayed・NumCardsPlayed |
| 墓地の裏向き | 各カードが "DOWN" か |
| アーセナルの向き | UP/DOWN |
| Ally | カード・status・life・tapped |
| 装備（キャラクター） | カード・status・防御カウンター・on chain・tapped |
| 資源 | 浮いている資源と支払い中に必要な資源の 2 つ |
| combat chain state | AttackTarget（`THEIRCHAR-0`・`THEIRALLY-<添字×15>`・`NA`）・DamageDealt・AttackPlayedFrom |

### 比べない（一致させられない・させない）項目と理由

- unique ID・`x.context`（`$EffectContext`）・`x.layers` のパラメータ: Talishar の内部の識別子・古い値が残る文字列で、エンジンは同じ値を持たない
  （docs/TALISHAR_PROTOCOL.md §7）。`ctx` は自動選択に効く範囲だけ持ち、`CTX_DIAG` で食い違いを見られる。
- 効果の残り回数（effects の 4 つ目）: このプールの効果はすべて 1 回で、回数を持たない。
- 装備の使用回数（char の 5 番）: Talishar の値はカードごとの定数（999 か 1）で、traces では変わらない（Hook は起動しても 1、
  Crown・Boots は起動で壊れる。runner で配列を出力して確認）。連鎖上の装備の自動パスの判定はこの定数を読む（`legal.rs` char_flat_is_one）。
- 装備の counters・power counters・flagged・frozen・active・face・marked（char の 2・3・7・8・9・12・13）: traces で一定。
- Ally の frozen・subcards・endurance/life/power/steam counters・uses・modifier（3・4・6・7・8・9・12・14）: traces で一定。
  Ally の「相手ヒーローに与えたダメージ」（10）と「どこから出たか」（13）はエンジンが持たない（このプールの規則で読まれない）。
- アイテムの piece（uses・hold priority など）: エンジンのアイテムはカード ID だけ。hold priority は設定の値。
- class state のうち上の 6 つ以外（CardsEnteredGY・NumBluePlayed・DamageDealt など）: エンジンが持たない（規則で読まないカウンター）。
  AbilityIndex はエンジンは「1 か否か」だけ正確に持つ（`play_index_ab`）ので比べない。
- ccs.CurrentAttackGainedGoAgain: Talishar は CacheCombatResult（PlayerMacros や評価のたびに呼ばれる）の中で DoesAttackHaveGoAgain を
  呼んだときに 1 にする（CoreLogic.php:2518-2521）ので、立つ時刻がマクロの呼ばれ方に依存する。このプールでは go again を与える効果
  （Goldkiss・Avast・Jittery）がリンクの終わりまで残るので、この値の有無は規則に効かない。
- ccs のその他（CachedTotalPower など）: 表示・AI 用のキャッシュ。

## 現在の結果（2026-12-13、Talishar b34ad12b）

- `traces/` 66 局・`traces2/` 96 局: 162/162 局が最後まで一致（厳しい照合込み、116,858 手）。
- `selfplay 1000`: 不変量の違反なし。
- 未実装・推測・簡略化は `TODO.md`。
