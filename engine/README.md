# engine — Gravy Bones ミラー専用のルールエンジン（Rust）

Talishar（コミット b34ad12b）と判断点まで 1:1 で同じに動くことを目標にした、Gravy Bones（CC）ミラー専用のエンジン。
ルールの正は Talishar で、違いはすべてこちらのバグとして扱う。設計の考え方はリポジトリの `DESIGN.md`、Talishar とのやり取りの
語彙は `docs/TALISHAR_PROTOCOL.md`。

## 構成

| ファイル | 役割 |
|---|---|
| `src/game.rs` | 状態（`Game`・`Player`・`Layer`・`Effect` など）。全部固定長の POD（`Copy`）で、ヒープを持たない。ゾーン操作（墓地・アイテム・効果の出し入れ） |
| `src/types.rs` | カード表の行（`CardInfo`）・行動（`Action(u32)` = 種類<<16 \| 引数、全カードのビューの `N_ACTIONS` = 4940、`action_table()`）・`ActionList`・固定長の `Zone<N>` |
| `src/know.rs` | 既知情報の追跡（デッキの上・下の既知、手札・デッキにあると知られているカード）。規則では読まない（観測と determinize 用） |
| `src/config.rs` | 開始局面（シナリオ JSON・デッキ JSON から。未実装のカードは拒否）と `Game::new`、`determinize` |
| `src/flow.rs` | 進行の本体。Talishar の決定キュー（`dq`、`OP_*` の継続フレーム）、層（`LK_*`）、優先権、プレイと支払い、チェイン・ダメージ・リンクの終わり・ターンの終わり |
| `src/legal.rs` | 合法手の列挙（`legal`）、行動の適用（`apply`）、自動処理（`macros` = Talishar の ProcessMacros）。`step` = `apply` + `macros` |
| `src/cards/mod.rs` | カード固有の部分（直書き）。プレイできるか、能力の種類、プレイ・解決・誘発・ヒット時の効果、カード固有の DQ 操作（`OP_C_*`、100 以上） |
| `src/cards/viserai.rs` | v3（Viserai）の土台: Runechant（オーラ・誘発・arcane ダメージ）、arcane の経路（DEALARCANE → CHOOSEARCANE（Arcane Barrier）→ PAYRESOURCES → CHOOSEHANDCANCEL → TAKEARCANE。`OP_V_*` = 150..=169、`PH_CHOOSEARCANE` 22・`PH_CHOOSEHANDCANCEL` 23）、Viserai の誘発と Usurper への変身、Usurper の終了フェイズの Forsake、Reaping Blade・Grasp of the Arknight。`FT_VISERAI` のときだけ呼ぶ |
| `src/effects.rs` | 今ターンの効果の ID（`E_*`）の宣言表。定数・`effect_name`・`effect_card`・観測の区間の並び・ダメージを防ぐ効果の印をここから作る（下の「効果の足し方」） |
| `src/cards_gen.rs` | カードの静的データ（生成物。`tools/gen_cards.py` が `data/pool.txt`＋`data/pool_v11.txt` と `data/cards.json` から作る） |
| `src/obs.rs` | 観測の符号化（版 3。方策用と critic 用） |
| `src/snapshot.rs` | 照合用: runner.php と同じ形の Snapshot、`snapshot_x`（state.x の一部）、行動の正規化入力。対局の経路では使わない |
| `src/bin/replay.rs` | Talishar の記録（`traces/*.jsonl`）を再生して照合 |
| `src/bin/selfplay.rs` | 無作為の方策で多数局を流し、不変量（カードの保存、既知情報、determinize、合法手の行動番号が重ならない、ゾーン・Ally の溢れが無い など）を確かめる |
| `src/bin/bench.rs` | 速さ（1 コア） |
| `src/bin/serve.rs`・`tools/lockstep.py` | エンジンと Talishar を 1 手ずつ並べて動かす自己照合（replay と同じ厳しい照合。偏った方策 `--policy aggro` と局面の差し替え `--mod`） |
| `tools/lockstep_mods/*.py` | lockstep の開始局面（と方策）の差し替え: deckout・lowlife・many・wg・defend（PR #1 の第三者レビューの道具） |
| `src/bin/stepper.rs` | デバッグ用: 手順を流して各手の状態を出す |
| `tests/rules.rs` | 規則ごとの単体テスト |
| `src/view.rs` | カードのビュー `CardView`（案 2: 観測のカードの区間と行動番号をその学習のカードの集合だけで作る。ローカル番号の表、`index`・`from_index`・`n_actions`・`action_table`） |
| `tests/actions.rs` | 行動番号・行動の表・カード表（implemented）のテスト |
| `tests/know.rs` | 既知情報の追跡と観測 v2 の既知情報・determinize のテスト |
| `tests/obs.rs` | 観測（区間の表、隠れ情報と相手のリストの漏れ、席の対称性） |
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

カードごとの振り分けは `game::family(c)`（`cards_gen::FAMILY`、`data/card_family.txt` から生成。`FAM_*`）で 1 回 match する
（`play_ability`・`process_trigger`・`pay_zone_costs`・`equip_playable` の v2 の分・`hand_playable` の v2 の分）。
各モジュールの `is_mine(c)` は `family(c) == FAM_<モジュール>` を引くだけ。1 枚のカードは 1 つのモジュールにだけ入る
（`tests/actions.rs` の `card_family_matches_old_is_mine`）。

手順:

1. Talishar の該当箇所を読み、どの入口に当たるかを決める（Talishar のコードは写さず、自分の言葉で書く）。
2. 選択肢を出す処理は `OP_C_*` を足し、`exec_op` で `prompt(g, PH_..., カード)` を返す。結果は次のフレームの `last`（`Lr`）で受ける。
3. 状態を足すときは固定長にする（`Vec` は使わない）。`config.rs` の初期化にも足す。
4. 根拠の `ファイル:行` をコメントに書き、`tests/fixes.rs`（記録のずれ）か `tests/rules.rs`（規則）にテストを 1 つ足す。
5. `cargo test --release -q`、`selfplay`、`replay` を通す。

新しいモジュール（新しいヒーローのカードの束）を足すとき:

1. `src/cards/<名前>.rs` を作り、`src/cards/mod.rs` に `pub mod <名前>;`。
2. `data/card_family.txt` の末尾に `[<名前>]` の節とカード ID を足し、`python3 tools/gen_cards.py`（`FAM_<名前>` が次の番号で生成される。
   既存の節の順は変えない）。`is_mine` を書くなら `family(c) == FAM_<名前>`。
3. `src/cards/mod.rs` の入口のうち、そのモジュールが持つものだけ `match family(c)` に `FAM_<名前> => <名前>::関数(..)` を 1 行足す
   （持たない入口は既定の `_ => {}`・`false`・`None` に落ちる）。
4. カードに依らない処理（攻撃の始まり・ヒット時・終了フェイズなどで効果を見て回るもの）を足すなら、`game.rs` に `FT_<名前>` の
   ビットを足して、呼ぶ所を `if g.feat & FT_<名前> != 0` で囲み、`cards::FAM_FEAT[FAM_<名前>]` にそのビット（とトークン・効果を
   作る先のモジュールのビット）を書く。ミラーの道に新しい処理を混ぜない（`g.feat == 0` の局は今までどおり）。
5. `tests/actions.rs` の `card_family_matches_old_is_mine` は前の `is_mine` の写しなので、新しいモジュールの行を足す。

## 今ターンの効果の足し方（effects.rs）

効果（`g.add_effect(E_*, …)` で置くもの）を足すときは `src/effects.rs` の `effects!` の、そのカードのモジュールの `mod` に 1 行足すだけでよい:

```rust
/// 説明（Talishar の根拠の ファイル:行）
E_FOO = 46, "foo_card_red-BUFF", FOO_CARD_RED, K3("eff.foo");
```

- 左から 定数名・ID・Talishar の効果の名前（`effect_name`）・元のカード（`effect_card`、cards_gen の定数）・観測の区間（と観測の名前）。
  ダメージを防ぐ効果（PROCESSDAMAGEPREVENTION で A_EFFECT から選ぶ）は末尾に `, prevent`。
- 定数は `effects::<mod>` に出来て、`game.rs`（`base`）・`cards/<mod>.rs` が `pub use` するので、今までの `levia_k3::E_FOO` のままで使える。
  効果の処理（攻撃 +n など）は今までどおりそのカードのモジュールに書く（`combat_effect_active` などの入口が要るならそこも）。
- ID は 1..=250 で空いているもの（モジュールごとの範囲はモジュールの冒頭）。**既存の ID・行の順は変えない**（観測と行動番号が変わる）。
  ID の重複、`prevent` どうしで A_EFFECT の引数（ID の下 6 ビット、区間 64）が重なる、名前の付け忘れはコンパイル時に止まる。
- 観測: `G`・`V2`・`K1`・`K3` の区間に足すと、その区間の末尾（表の順）に 1 つ増え OBS_DIM が変わる（学習のチェックポイントと合わなくなる。
  `tests/effects.rs` の固定値を測り直す）。`K2` は obs.rs の v2 K2 の区間が個別に数えるので、そこにも足す。
- `tests/effects.rs` が観測の区間（名前・長さ・並び）・OBS_DIM・全 ID の `effect_name`・`effect_card` を表にする前の値と比べる。
  観測を変える PR ではここの固定値を更新し、PR 本文に書く。

## カード表（cards_gen.rs）

- `python3 tools/gen_cards.py` が `data/cards.json` から作る（`--dump` で先に Talishar からスタッツを取り直す。`implemented` は残る）。
- カード ID は `data/pool.txt`（v1、ID 1..=30）→ `data/pool_v11.txt`（v1.1 の 29 枚、31..=59）の順。**既存の ID は変えない**（新しいカードは後ろに足す）。
  ID の型は `types::CardId`（u16）、上限は 0xFFB = 4091（`types::MAX_CARD_ID`。裏向きの印は DZone の bitset、行動の引数・選択肢（`Opt`）の添字・
  決定キューの引数のカードは 12 ビット = `CARD_BITS`。0xFFC..=0xFFE は誘発の順番の鍵。効果の元 `Game::ctx` の印は 0x1000 以上）。
  カード ID で引く表（FAMILY・ビューの表など）は大きさ `ID_TBL` = N_CARDS + 1 で、`types::tix` で引く（表に無い ID は最後の行）。
  `python3 tools/gen_cards.py --pad 3800` で ID を大きい値にずらした表を作れる（符号化の確かめ用。コミットしない）。
- `CardInfo` の静的な情報: 種類（`ty`）・サブタイプ（`sub`: 装備の部位 Head/Off-Hand/Chest/Arms/Legs、Item、Ally、Aura、Gem）・クラス（`class` の
  `CL_PIRATE`・`CL_NECRO`・`CL_GENERIC`、`pirate`・`necro`）・色（`color`、ピッチ値から）・コスト・ピッチ・力・防御・go again・watery grave・
  high tide・blade break・battleworn・temper・legendary・Ally の体力・`implemented`。
- プールの 59 枚はすべて実装済み（v1.1 の 29 枚は `src/cards/v11_k1.rs`〜`v11_k4.rs`）。表に足しただけで効果が未実装のカードは
  `implemented` を false にしておくと、それを含むデッキ・シナリオを `Config` がエラーで拒否する（`config::implemented_card`）。
  カードを実装したら `data/cards.json` の `implemented` を true にして生成し直す。
- カードが作るトークンもプールに入れる（今のプールで作られるのは Gold と Goldkiss Rum。どちらも表にある）。

## 行動番号（CardView::index。全カードのビューで N_ACTIONS = 4940）

`Action(u32)` = 種類（16 ビット）<<16 | 引数（16 ビット）。A_CHOOSE の引数は ゾーン(4 ビット)<<12 | カード(12 ビット)、A_ALT は (組の番号 − 1)<<12 | カード（`types::CARD_BITS`）。
規則の経路（legal・apply）は `Action`（グローバルのカード ID）だけを使い、行動番号（方策の logits の添字）はビュー（`src/view.rs` の `CardView`、
その学習で使うカードの集合）の関数 `view.index(a)`・`view.from_index(i)`・`view.n_actions()`・`view.action_table()`。番号は種類ごとの区間で、
カードを引数に持つ種類（下の表で「カード」）の区間の大きさは ビューのカードの区間 `card_block()` = 幅 + 1（ローカル番号 0 = カード ID 0、
1..=n = ビューのカードを ID 順、ビューが全カードでなければ n+1 = 「その他」）× ゾーンの数・組の数。他の種類の区間は固定（`types::FIXED_BLOCKS`）。
`Action::index()`・`from_index()`・`types::N_ACTIONS`・`ACTION_START`・`ACTION_BLOCKS` は全カードのビュー（`view::ALL_VIEW`、ローカル番号 = カード ID）のもの。
**カードを表に足すと全カードのビューの番号は変わる**（学習はビューの番号で、チェックポイントの net_config にビューのカードの名前を残し、train/remap.py が写す）。
下の表は全カードのビュー（カード ID 0..=197、区間 198。v3 の Viserai のプールまで）の値。

| 種類 | 番号 | 区間の大きさ | 引数 |
|---|---|---|---|
| `A_PASS` | 0 | 1 | なし |
| `A_HAND` | 1..=198 | 198 | カード（番号 = 1 + ローカル番号） |
| `A_EQUIP` | 199..=206 | 8 | 装備スロット（0 ヒーロー、1..5） |
| `A_ITEM` | 207..=404 | 198 | カード |
| `A_ALLY` | 405..=436 | 32 | Ally のスロット（`MAX_ALLY` = 24。番号は 32 ぶん空ける） |
| `A_GRAVE` | 437..=634 | 198 | カード |
| `A_ARS_PLAY` | 635 | 1 | なし |
| `A_TO_ARS` | 636..=833 | 198 | カード |
| `A_PDECK` | 834..=1031 | 198 | カード |
| `A_YES` / `A_NO` | 1032 / 1033 | 1 / 1 | なし |
| `A_CHOOSE` | 1034..=4201 | 16×198 | ゾーン（`Z_*`、4 ビット）×198 + カード。裏向きで出る「デッキの上を破壊」（Jittery 系・Blood in the Water の MYDECK-0）だけはカード 0（`Game::opt_action_card`。カードを番号に入れるとマスクから自分のデッキの上が分かる）。v2: ゾーン 11 = 自分の追放（優先権のある判断点では追放からのプレイ mode 14、選択では MYBANISH）、13 = 追放からプレイする許可のボタン（カードの欄が `levia_k2::MODE_*`）、15 = K3 の選択（THEIRBANISH・THEIRAURAS など）。16 個のゾーンは全部埋まった |
| `A_TARGET` | 4202..=4233 | 32 | 0 ヒーロー、1+相手の Ally スロット |
| `A_BUTTON` | 4234..=4241 | 8 | ボタン（`BTN_*`）。v3: 4..=6 は CHOOSEARCANE の選択肢の添字（`viserai::BTN_ARC0`、正規化入力は防ぐ量） |
| `A_ORDER` | 4242..=4273 | 32 | 誘発の並びの番号 |
| `A_EFFECT` | 4274..=4337 | 64 | 今ターンの効果 ID（`E_*`） |
| `A_OPT` | 4338..=4345 | 8 | OPT（Eye of Ophidia）の並べ方: 並びの番号×3 + 上に置く枚数 |
| `A_ALT` | 4346..=4939 | 3×198 | v2: 同じ名前で状態の違う選択肢の 2〜4 組目。(組の番号 − 1)×198 + カード（効果の選択では効果のカード）。対象は追放からのプレイ・追放のカードの選択（MYBANISH・Circlet の THEIRBANISH）・今ターンの効果の選択。1 組目は今までの `A_CHOOSE`・`A_EFFECT`。正規化入力は 1 組目の形に `"i"`（その組の最初の追放の位置・効果の添字）を足したもの（legal.php `LegalSplitClasses`） |

`view.action_table()` は全番号の（種類、ゾーン or -1、カードのローカル番号 or -1、その他の引数 or -1）を返す（方策の頭をカードの埋め込みで共有するため。
全カードのビューではローカル番号 = カード ID）。`Action::new(kind, arg)`（引数 8 ビット）・`Action::with_card(kind, card)`・`Action::choose(zone, card)`・`Action::alt(v, card)`・`a.kind()`・`a.arg()`（u16）・`a.zone()`・`a.card()`。
合法手のバッファ `ActionList` は 128 手まで（選択肢は (ゾーン, カード) で重ならないので、70 種類のプールの両方の墓地でも足りる見込み。溢れたら debug で止まる）。

ゾーンの上限: 手札 24、デッキ 80（CC のデッキ 60〜80 枚）、墓地 96、選択肢 192、ピッチ 16、追放 96（v2 で 16 から。Levia はデッキの大半を
追放するので自分のデッキ全部＋装備＋余裕。位置ごとの印 `ban_tt`・`ban_int` は u128 の bitset なので 128 まで）、アイテム 40、オーラ 24（v3 で 6 から。Runechant を積むため）、Ally 24
（1 人の Ally のカードが 24 枚を超えるデッキ・シナリオは `Config` が拒否する。溢れは `Game::overflowed` に残る）。

## 既知情報（know.rs）と determinize

人が完全に記憶していれば分かる情報を `Player.kn` に持つ（規則の経路は読まないので、Talishar との一致は変わらない）。

| 項目 | 意味 | 増える経路 | 減る・崩れる経路 |
|---|---|---|---|
| `top_pub` | 上から何枚を全員が知っているか | Murderous Rabble・Saltwater Swell の公開（`Deck::Reveal`、SEAShared.php:849-869） | 上から取り除く、切り混ぜ |
| `top_own`・`ktop` | 上から何枚を持ち主が知っているか（4 枚まで）とそのカード | Compass（`LookAtTopCard`→PEEKTOPCARD、本人だけ）、Chart the High Seas（本人の SETDQCONTEXT だけ）、公開 | 同上 |
| `bot_pub` | 下から何枚を全員が知っているか | ピッチの戻し（PDECK）、Scooba、Tip the Barkeep で下へ | 下の区間を引き切る、切り混ぜ |
| `kdeck` | 位置は分からないがデッキにあると全員が知っている | 切り混ぜ（Call to the Grave）で上・下の既知の区間が崩れたもの | 同名のカードが位置の分からない所から公開ゾーンへ、位置の分からないカードを引く（→ `khid`） |
| `khand` | 手札（と裏向きのアーセナル）にあると全員が知っている | 全員が知っているデッキのカード（上の公開、下の区間）を引く | 同名のカードが手札・裏向きアーセナルから公開ゾーンへ |
| `khid` | 手札・アーセナル・デッキのどこかにあると全員が知っている | `kdeck` があるときに位置の分からないカードを引く | 同名のカードが隠れたゾーンから公開ゾーンへ |

単純化: 既知のカードと同じ名前のカードが公開ゾーンへ出たら、既知の 1 枚を使ったものとして既知を 1 減らす（既知は「少なくともこれだけ」の
下限として正しいまま、情報を少し失う）。手札から裏向きのアーセナルへ置いたカードは相手に分からないので、手札と裏向きアーセナルを 1 つの区域として扱う。
下へ戻す順は公開とみなす（推測）。`kdeck`・`khid` は 16 枚、`khand` は 8 枚まで（溢れたら捨てる。下限としては正しい）。
不変量（既知の枚数 ≤ 実際の枚数、`ktop` = 実際の上のカード）は `Game::kn_check`（selfplay が毎手確かめる）。

`determinize(viewer, seed)`: 相手の手札・裏向きアーセナル・デッキの「全員が知っている上と下」以外の位置を配り直す（`khand` は手札側、
`kdeck` はデッキ側に残す。相手だけが知っている上は viewer には分からないので並べ直し、相手の `ktop` を付け直す）。自分のデッキは
「自分が知っている上と全員が知っている下」以外を混ぜる。保つもの: カードの総数、viewer の方策の観測（1 バイトも変わらない。tests/obs.rs・
tests/know.rs・selfplay）、既知情報の不変量。相手が自分のデッキから選んでいる途中の判断点で呼ぶと選択肢と食い違いうる（相手の判断点では呼ばない想定）。

## v2（Levia）の土台（cards/levia.rs）

- **武器**: キャラクターの配列は `[hero, 武器…, 装備…]`（runner.php:48 と同じ。`SideConfig.weapons`、デッキ・シナリオ JSON の `weapons`）。
  武器の起動は `F_EQUIP` のプレイで、`levia::is_weapon` のカードは攻撃としてチェインに乗る（`is_attack_play`・`goes_on_chain`・能力の種類 AA）。
  1 ターンに 1 回は Talishar の既定（EquipPayAdditionalCosts: 回数を 1 減らし 0 なら status 1）。デッキの規則は武器 1 つまで（`MAX_WEAPONS`、
  プールの武器は 2H の Hexagore だけ）、カードのクラス・タレントがヒーローに合うこと（`gravy_adapter::class_allowed`）。
- **追放**: `Game::banish_card(card, 持ち主, from, mode, banisher, pow)`（CardSetters.php BanishCard）。`BM_DOWN`（裏向き = FACE_DOWN ビット）・
  `BM_TT`（このターンにプレイしてよい = `ban_tt`）・`BM_INT`（威圧 = `ban_int`）。取り除くのは `banish_remove`（印も詰める）。
  6 以上のパワーの追放は CS_Num6PowBan（banisher）・CS_Num6PowPutIntoBanish（持ち主）を数え、`levia::on_banish6` を呼ぶ。
  Snapshot の banish は Talishar と同じく `:down`・`:int` つきの文字列。
- **Blood Debt**: 終了フェイズの始まりに手番の追放領域の表向きの Blood Debt の枚数で誘発（層のカード 0・`ability` = `TRIG_BLOOD_DEBT`・
  `idx` = 枚数。Snapshot は "BLOODDEBT"）。Levia は「このターンに 6 以上のパワーが自分の追放領域に置かれた」なら失わない。
- **無作為**: `Game::discard_random`（DiscardRandom）・`random_grave_index`（RandomBanish3GY の 1 枚）・`roll_die`（RollDie）。
  乱数は状態の中の `rng`。`Game.rig` に値があればそれを使う（replay が次の行から読んで入れる。シャッフルの `set_deck_order` と同じ考え方。
  使わなかった値は `step` の終わりに捨てる）。
- **大きさ**: `Game` は 2696 → 2960 バイト（v2: 追放 16 → 96 枚、印の bitset 2 つ、class state 7 つ、`Rig`）、PR #30 で 3024、PR #31（カード ID を u16）で 4192 バイト（clone 約 28 ns）。
- **`Game.feat`**（前の `Game.v2`）: 局で働きうる処理のビット（`game::FT_*`: `FT_LEVIA`・`FT_GRAVE_BANISH`・`FT_BLOOD_DEBT`・
  `FT_LEVIA_K1`〜`K3`・v3 の `FT_VISERAI`）。開始局面（Config）の全カードの family から `cards::FAM_FEAT` で立てる（`Config` の `SideConfig::feat`、
  pyenv の席の入れ替えは `DeckPool.feat` の和）。ビットの無い処理は呼ばない（ミラーは 0。Gravy 側が K3 のカードだけの局は
  `FT_LEVIA_K3` だけ）。カードやトークンは局の途中で増えるが、作るカードのモジュールに作られる側のビットも立てる（K1 → K2 の Gate・Hunger）。

## 観測の版（obs.rs、OBS_VERSION = 7）

- 版 2: カードの種類の次元を表の枚数 `NC`（= 69）に、Ally・装備の one-hot を表の Ally（11 種）・ヒーローと装備（15 種）に。
  **相手のデッキリストは知らない前提**: 版 1 の `op.cards.unseen`（相手の手札＋デッキ＋裏向きアーセナルの合計の内訳）を外し、
  既知情報（`me.known_deck_top0..3`、`op.known_deck_top0..3`、`{me,op}.known.{deck,hand,hidden}`、`{me,op}.kn.top_pub`・`bot_pub`、`op.kn.top_own`）を足した。
  critic 用（`write_critic_extra`）は相手の手札・裏向きアーセナル・デッキの内訳と両者のデッキの上 4 枚（隠れ情報）。
- 版 3（v1.1）: フェイズの one-hot を 25 に（CHOOSETRIGGERS 21、OPT 24）、今ターンの効果を表 `EFF_IDS`（27 種。v1.1 のカードの効果を含む。今は effects.rs の区間 G）で引き、
  Give No Quarter の残り回数（`eff.gnq_left`）を足した。Ally のスロットを 24 に、Ally の +1 力カウンター（`ally.power`）、攻撃対象の区間を
  ヒーロー＋24 スロットに、今ターンに引いた枚数（`drawn`）、OPT で自分が見ているカード（`me.opt_seen0/1`）。
  プール 59 枚で OBS_DIM 3611、COBS_DIM 657。表に入らないフェイズ・効果は `obs::uncovered` が見つける（selfplay の不変量）。
- 版 4（v2: Levia）: カードの表が 107 種（`NC`）。末尾に v2 の区間（席ごとに追放の裏向き・TT の数、追放領域の Blood Debt の数、
  6 以上のパワーの追放・捨てた数、Blood Debt を追放した数、ダイスの目、Levia のカードの効果 7 種。全体に Blood Debt の誘発の層）。
  既存の区間の名前・並びは変えていない（カードの区間の長さだけ `NC` で伸びる）。武器は装備のスロット（`EQUIP_CARDS` に入る）。
- 版 5（v2 の 47 枚の統合）: カードの表が 110 種（Hunger・Gate・Vigor のトークン）、Ally の one-hot に Blasmophet, the Insatiable Hunger
  （14 = 13 種＋その他）。末尾に K1（`k1.{me,op}.`: Consuming Lash・Fallen Herald の効果と軽減の残り、6）、K2（`k2.`: Horror・Soul Harvest・
  Gate・Hunger の効果、追放からプレイできる数、Gate の数、複数選択、追放からのプレイ・攻撃、20）、K3（`v2k3.`: Bellow・Exorcism・Flexors の
  効果、Flexors の破壊予定、Base of the Mountain の追放の数、Vigor の数、Exorcism、13）の区間。OBS_DIM 5808、COBS_DIM 1218。
- 版 6（案 2・6）: カードの区間（`cards`・カードの one-hot）の幅と Ally・装備の one-hot を、ビュー（`CardView`。その学習のデッキ＋入れ替え候補＋
  トークン）のカードだけにした（`obs_dim(&view)`・`cobs_dim(&view)`・`obs_layout_view(&view)`・`critic_layout_view(&view)`・`seg_kinds`）。
  ビューに無いカードは（ありえない設定）debug では止まり、release では「その他」（カードの区間の末尾、全カードのビューには無い）に数える。
  全カードのビューの観測は版 5 と同じ（OBS_DIM 5808、COBS_DIM 1218。selfplay のハッシュが同じ）。ミラーのプール
  （data/decks/mirror_1207、トークン込み 53 枚）のビューは OBS_DIM 3568、COBS_DIM 602、行動 1508
  （`cargo test --release --test obs -- --ignored --nocapture bench_encode_view`）。
- 版 7（v3: Viserai）: カードの表が 197 種（`data/pool_viserai.txt` の 84 枚と Runechant・Viserai, Usurper・Quicken）。末尾に v3 の区間
  （席ごとに `v3.{me,op}.`: Runechant の数、今ターンに作った Runechant の数（CS_NumRunechantsCreated）、Gate を作った/使った数
  （CS_IARGatesMadeorUsed）、今ターンに失ったライフ（CS_HealthLost）、Blood Debt の攻撃の数（CS_NumBloodDebtAttacksPlayed）、Usurper か、
  Runechant の誘発の層の数。全体に `v3.arcane_damage`（解決中の arcane ダメージ）。15）。全カードのビューで OBS_DIM 9198。
  ミラーのビューでもこの区間が足される（次元が 15 増える）ので版を上げた。版 6 の並びは `data/obs_layouts/v6.json`（main 22a1dd5 から書き出し）。
  ビューに Viserai, the Forsaken があれば Usurper も足す（`from_ids_other`。対局中に変わる先のヒーロー）。
- カードを表に足すと `NC` が増えて全カードのビューの後ろの区間の位置がずれ、`OBS_DIM` が変わる（ID 順なので、新しいカードは各カードの区間の末尾に入る）。
  学習済みのネットを引き継ぐときは `obs_layout()` の区間の名前と ID 順で重みを写す。区間の種類・意味を変えたときは版を上げる。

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
./target/release/bench 2000 ../data/decks/gravy_best_1207.json ../data/decks_levia/levia_all_a.json  # 席ごとのデッキ（Gravy 対 Levia）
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
   v2: 無作為の結果（捨てるカード・墓地から追放するカード・ダイスの目）は毎手、次の行の state（墓地・追放の増減）とこの行のログ
   （「🎲N was rolled.」）から読んで `Game.rig` に入れる（replay.rs `rig_from`）。カードは、その手のログにそのカードを捨てた・追放した行
   （「X was discarded」「X was banished.」「…were banished.」「banishes a card face down」）があるときだけ入れる（無作為でない手に
   記録の結果を押し付けない）。読んだ値が使えなければエンジンの乱数で選ぶので、違えば不一致になる。
3. 厳しい照合（`state.x` と `Game::snapshot_x` / `snapshot::talishar_x`。`--loose` で外せる）:

| 項目 | 比べ方 |
|---|---|
| 今ターンの効果 | `効果の名前/プレイヤー` の多重集合（並びは比べない） |
| class state | NumGoldCreated・NumAllyPutInGraveyard・NumWateryGrave・NextNAACardGoAgain・NumActionsPlayed・NumCardsPlayed・NumCardsDrawn、v2: Num6PowBan・Num6PowPutIntoBanish・CardsBanished・Num6PowDisc・NumBloodDebtBanished・DieRoll・HighestRoll |
| 追放の印（v2） | 各位置が "TT" か |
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

- `traces/` 66 局・`traces2/` 96 局: 162/162 局が最後まで一致（厳しい照合込み、116,858 手）。v1.1 の土台（行動番号・既知情報・観測 v2）を入れた後も同じ。
- `selfplay 1000`: 不変量（カードの保存・既知情報・determinize）の違反なし。
- 未実装・推測・簡略化は `TODO.md`。
