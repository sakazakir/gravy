# rules_cards.md — v1 プール 30 枚の Talishar での処理（カードごと）

対象: `data/pool.txt` の 30 枚。正は Talishar（`/tmp/Talishar`、commit b34ad12b）のコードと実際の挙動。
カードの文面（`docs/card_texts_raw.txt`）と違う所は「文面との違い」に書いた。エンジンは Talishar に合わせる。

- 根拠は `ファイル:行`（Talishar の版 b34ad12b、リポジトリのルートからの相対パス）。
- 「実機」は `tools/talishar/runner.php --serve` で実際に入力して確かめたこと。入力列は `p2:27 名前`（プレイヤー2が mode 27 で手札の名前をプレイ）のように略記する。
  「パス」は優先権のパス（mode 99）、`until M` は runner の `{"until":"M"}`（層が空でフェイズ M になるまでパス）、`until PROMPT` は選択が出るまでパス。
  局面はすべて `make_scenario.py ... --seed 3` を元に hand / deck / grave / allies / arsenal を書き換えて作った（先手は p2 にして p2 の手番で試すことが多い。p1 は防御側）。
- 「推測」と書いたものはコードを読んだだけで実機で確かめていない、または読みも不確かなもの。末尾の一覧にまとめた。
- 対局の骨組み（フェイズ、優先権、チェイン、Ally の一般、ピッチの自動化、優先権の自動パス）は `docs/rules_core.md`（B1）。ここではカード固有の処理だけを書く。ただしカードの判断点の数に直接効く「プロンプトの省略規則」だけは 0.2 に要点を書いた。

---

## 0. 共通の前提

### 0.1 入力の番号（このファイルで使うもの、`Libraries/NetworkingLibraries.php:30-560`）

| mode | 意味 | このプールでの使い道 |
|---|---|---|
| 27 | 手札からプレイ／フェイズ P では手札のカードをピッチ | 全カード、ピッチ |
| 3 | 装備・ヒーローの能力（キャラクターの index） | Gravy、5 装備 |
| 10 | アイテムの能力 | Gold、Goldkiss Rum |
| 24 | Ally の能力 | Anka、Chum、Riggermortis、Sawbones、Scooba |
| 36 | 墓地からプレイ | watery grave の Ally |
| 16 | 選択（CHOOSEMULTIZONE / MAYCHOOSEMULTIZONE は `MYHAND-0` などの文字列、CHOOSEHAND は手札の index） | ほぼ全部の選択 |
| 11 | デッキから選ぶ（MAYCHOOSEDECK、デッキの index） | Call to the Grave |
| 17 | ボタン（BUTTONINPUT。`Instant` / `Attack`） | Ally 2 能力の選択 |
| 20 | YESNO（`YES` / `NO`） | Chart、Tip the Barkeep |
| 99 | パス。MAY の選択では「選ばない」、OK では確認、ORDERTRIGGERS では既定の順で確定 | — |

### 0.2 プロンプトの省略規則（判断点の数に効く。詳しくは B1）

- **選択肢が 1 つの必須選択は聞かない**: CHOOSEMULTIZONE / CHOOSEHAND / BUTTONINPUT などは自動で進む（`AI/PlayerMacros.php:496-512` `AutopassPhaseWithOneOption`）。
  MAY 系（MAYCHOOSEMULTIZONE / MAYCHOOSEDECK）は選択肢が 1 つでも聞く（「選ばない」があるため）。実機: Chart の YES 後に青が 1 枚なら選択なし（t2）、Blood in the Water は選択肢 1 つでも聞く（t24）。
- **同じ状態のコピーだけの必須選択は聞かない**: MYHAND / MYDISCARD / MYITEMS / MYALLY などで、選択肢がすべて同じカード ID・同じ状態（UID は他から参照されていない限り無視）なら先頭を自動で選ぶ
  （`AI/PlayerMacros.php:264-293` `InterchangeableChoices`、`:368-372`、CHOOSEHAND は `:374-379`）。Gravy のヒーロー能力のコストは文脈つきでも同じ扱い（`:338-359`、`gravy_bones_shipwrecked_looter` を含む）。
  実機: Gold 2 枚で Gravy 起動 → Gold の選択なし（t11）、Tip the Barkeep で Gold 2 枚 → 選択なし（t9）。
- **誘発の順番**: 同時に 2 種類以上の誘発（PRETRIGGER）が同じプレイヤーに出ると ORDERTRIGGERS で順番を聞く（`GameLogic.php:3586-3606`）。
  同じカード ID だけなら聞かない。このプールの誘発どうしは「順番が無関係」の表（`CoreLogic.php:3142-3172`）に 1 つも無いので、別 ID が 2 つ以上なら必ず聞く。
  実機: Avast Ye! と Gold-Baited Hook の命中誘発 → ORDERTRIGGERS（選択肢 `avast_ye_blue|2;TRIGGER;11|EFFECTHITEFFECT,gold_baited_hook|...`）。パス（99）で既定の順（Hook が先に解決、次に Avast）（t7）。
- 「when this attacks」型のこのプールのカード（Jittery Bones、Golden Tipple、Murderous Rabble、Saltwater Swell、Scooba）は**誘発の層を作らない**。攻撃カードが層から解決してチェインに載るときのプレイ時能力（`SEAPlayAbility` / Ally の `PlayAbility`）として、その場で処理する（チェインに載った後、`ATTACKSTEP` の層が残った状態で選択が出る）。実機 t4・t5・t17。

### 0.3 このプール固有の共通の仕組み

#### (a) watery grave と Gravy の「墓地からプレイ」

- Watery Grave を持つのは Anka、Chum、Riggermortis、Sawbones、Scooba の 5 枚（すべて黄の Ally）。判定は `HasWateryGrave`（`CardDictionaries/HighSeas/SEAShared.php:1279-1286`、生成コード `GeneratedHasWateryGrave`）。`data/cards.json` の `watery_grave` と一致。
- **Gravy の有効化フラグ**: `AddGraveyard` の中で、墓地の持ち主のヒーローが Gravy（`gravy_bones_shipwrecked_looter` / `gravy_bones`）で、置かれたカードが青（`ColorContains(...,3)`）なら、
  currentTurnEffects に `gravy_bones_shipwrecked_looter`（持ち主のもの）を 1 つ足す（`CardSetters.php:810-814`）。ターン終了で消える。
  - 「青いカードが墓地に置かれた」はどの経路でも `AddGraveyard` を通れば成立: 捨てる（DISCARDCARD、`GameLogic.php:1160-1164`）、MZADDZONE MYDISCARD（Jittery Bones / Blood in the Water の破壊・捨て、`MZLogic.php:286-287`）、
    デッキから墓地（Chart、Call to the Grave）、**解決した青いカード自身が墓地へ行く**（Tip the Barkeep・Portside・Avast Ye! などの解決後、攻撃カードはチェインが閉じたとき）、アーセナルの破壊（Conqueror の命中で相手の青が墓地へ → 相手側のフラグ）、
    Fearless Confrontation の「捨てる」。チェック位置はトークン除外（`CardSetters.php:825`）より前だが、プールに青いトークンは無い。
  - 実機: 青が墓地に無い状態で `p2:36 riggermortis_yellow`（墓地）→ 効果なし。Call to the Grave で青を墓地へ → 同じ入力でプレイできた（t3）。Tip the Barkeep（金なし、解決後に墓地へ）の後に墓地の Riggermortis をプレイできた（t22）。
- **墓地からプレイできる条件**（`CardDictionary.php:4238-4246` `PlayableFromGraveyard`、呼び出しは `IsPlayable` の GY 分岐 `CardDictionary.php:1757-1763`）:
  そのカードが watery grave、プレイするのが手番の判断者（`$player == $currentPlayer`）、上のフラグがある、ヒーローの状態が 2（`SearchCharacterActive` → `CoreLogic.php:1934-1941`。**タップ（piece 14）は見ない**ので、Gravy が能力でタップ済みでもよい）、
  墓地のカードが表向き（`isFaceDownMod` なら不可）。速さ・コスト・AP は通常どおり（Ally は Action なので自分のメインの優先権・AP 1 が要る）。
- **Watery Grave のキーワード自体**: watery grave のカードが**場（PLAY）から**墓地に置かれると、層に `TRIGGER WATERYGRAVE`（対象はそのカードの UID）を積み、解決で墓地のそのカードを裏向き（`DOWN`）にする
  （`CardSetters.php:876-878`、解決 `CardLogic.php:3952-3958`）。裏向きは墓地からプレイできない。手札から捨てられた・デッキから置かれた watery grave カードは表向きのまま。
  実機: p1 の攻撃で p2 の Riggermortis（体力 1）を倒す → 次の p2 の手番に青を墓地に置いてフラグを立てても、その Riggermortis は墓地からプレイできない（t26）。墓地に表向きで置いた Riggermortis はプレイできた（t3）。
  注意: runner の Snapshot の `grave` は ID だけで裏向きかどうかを出さない（3 章・報告を参照）。

#### (b) Compass of Sunken Depths の go again

- `ResolveGoAgain`（`CoreLogic.php:3259-3335`）で、Compass が状態 2（壊れていない。**タップは関係ない**）のとき、
  `$CS_NumWateryGrave == 1` かつ解決するカードが watery grave かつ `$from == "GY"` なら go again（`CoreLogic.php:3289-3293`）。
- `$CS_NumWateryGrave` は「watery grave のカードを墓地からプレイした回数」。プレイ時（コストを払った後）に増える（`Libraries/NetworkingLibraries.php:2941`）。
  したがって「そのターンに墓地から 1 枚目にプレイした watery grave カード」が解決するときだけ go again。2 枚目以降は無し。
- go again は `$player == $mainPlayer` のときだけ AP を足す（`CoreLogic.php:3320-3333`）。
- 実機: フラグを立てて墓地から Riggermortis（コスト 1）→ 解決後 AP 1→2（go again）。続けて墓地から Scooba → 解決後 AP は増えない（t3）。

#### (c) Gold（トークン・アイテム）の全経路

- **数える**: Gravy のヒーロー能力の可否は `CountItemByName("Gold")`（`Search.php:1461-1480`。名前の語単位の一致なので Goldkiss Rum は数えない、`CoreLogic.php:2352-2358`）。
  Tip the Barkeep・Mutiny 系などは `CountItem("gold", ...)`（カード ID 一致）。プール内では両者は同じ数になる（Gold 扱いの装備は無い）。
- **作る**（すべて `PutItemIntoPlayForPlayer("gold", ...)`、`ItemAbilities.php:4-`。`$mainPhase != "False"` のとき `$CS_NumGoldCreated` を数だけ増やし、`UndestroyHook` を呼ぶ `ItemAbilities.php:65-74`）:
  Chart（黄が墓地へ行くたび）、Portside（黄を捨てた）、Golden Tipple（黄を捨てた）、Scooba（黄を墓地からデッキの底へ）、Sunken Treasure（黄を裏向き）、Conqueror（命中、壊したアーセナルの枚数）、
  Avast Ye!（命中）、Gold-Baited Hook（命中で奪えないとき）、Loan Shark（場に出たとき 2 枚）、Riches of Trōpal-Dhani（ピッチ時の誘発）。
- **奪う／渡す**: `MZGainControl` → `StealItem`（`MZLogic.php:394-403`、`ItemAbilities.php:292-300`）。Gold が移ると**移った先のプレイヤー**の `$CS_NumGoldCreated` を 1 増やし、その人の Hook を `UndestroyHook` する。
  - Gold-Baited Hook の命中: 相手の Gold を奪う（自分の作成カウントが増える）。
  - Tip the Barkeep: 自分の Gold を相手に渡す。`MZOP GAINCONTROL` を相手（`$otherPlayer`）の名義で実行するので（`SEAShared.php:836-848`）、**相手**の `$CS_NumGoldCreated` が増える（推測ではなくコードの読み。ただし相手の Loan Shark / Hook の判定は相手の手番の終わりなので、自分の手番に渡しても実戦では効かない）。
- **壊す**: Gold 自身の起動（コストで破壊、`ItemAbilities.php:139-160`）、Gravy の起動コスト（`QueueDestroyGold`、`Search.php:2225-2246`）。
- **「今ターン Gold を作った・奪った」**: `$CS_NumGoldCreated`（プレイヤーごとのクラス状態）。Loan Shark（`AuraAbilities.php:1052-1056`）と Gold-Baited Hook（`SEAShared.php:1223`）が見る。
  相手の手番に作った Gold（Sunken Treasure の防御、Riches を相手の手番にピッチ）は、自分の手番の判定には数えない（クラス状態はターンごとに戻る。推測: リセットの位置は B1 の範囲）。

#### (d) Back Alley Breakline の「デッキから表向きでゾーンに置かれた」経路

`back_alley::BackAlleyTrigger` は層に `TRIGGER back_alley_breakline_blue` を積み（`Classes/CardObjects/OBKCards.php:865-867`）、解決で AP +1（`:869-874`。`GainActionPoints`、手番でなくても足すかは推測）。呼ばれる場所は 4 つ:

| 場所 | 条件 | プールで起こる経路 |
|---|---|---|
| 墓地へ（`CardSetters.php:801-805`） | `$from` に `DECK` を含み、`$EffectContext` のタイプが A / AA / E | Chart の残り（A）、Call to the Grave で選ぶ（A）、Jittery Bones でデッキの上を破壊（AA。`$from` は `MYDECK-0`） |
| ピッチ（`CoreLogic.php:4042-4045`） | `$from == "DECK"`（効果の種類を見ない） | Chart で青を「ピッチ」、Saltwater Swell で上の青を「ピッチ」 |
| 追放（`CardSetters.php:120-124`） | BOOST / DECK から、効果が A / AA / 能力 | プールに無し |
| アーセナル（`CardSetters.php:436-440`） | 表向き、DECK から | プールに無し |

- **起こらない経路**: Blood in the Water（防御リアクション、DR は A/AA/E に当たらない）でデッキの上を破壊、ドロー（Gold、Gravy、Portside、Golden Tipple、Carrion Crown）、Murderous Rabble / Saltwater Swell の公開だけ（ゾーン移動なし）、Compass で見るだけ。
- 実機: Saltwater Swell で上の Back Alley をピッチ → 誘発 → AP +1（t1）。Chart で Back Alley をピッチ（t2）／墓地へ（t2b・t2c）→ どちらも誘発。Call to the Grave で選ぶ → 誘発（t3）。
  Jittery Bones でデッキの上の Back Alley を破壊 → 誘発（t4）。Blood in the Water で同じ → 誘発しない（t24）。
- 誘発は層に積まれ、両者がパスして解決（ピッチ・攻撃中なら攻撃の層の上）。AP は解決時に増える。

#### (e) 「Ally が墓地に置かれた」（Dead Threads、`$CS_NumAllyPutInGraveyard`）

- `AddGraveyard` で、トークン除外（`CardSetters.php:825`）の後、`SubtypeContains(...,"Ally")` なら持ち主の `$CS_NumAllyPutInGraveyard` を増やす（`CardSetters.php:826-828`）。経路を問わない:
  場の Ally が破壊された（`DestroyAlly` → `AllyAddGraveyard` → `AddGraveyard`、`AllyAbilities.php:87-104`、`:132-175`）、手札の Ally カードを捨てた（Carrion Crown のコスト、Gravy の捨て、Portside、Loan Shark、Golden Tipple の黄、Anka の誘発、Chum / Anka のコストで watery grave の Ally を捨てる）、
  Jittery Bones / Blood in the Water で Ally を捨てる・デッキの上の Ally を破壊、Chart / Call to the Grave でデッキの Ally を墓地へ。
- 実機: Ally が墓地に無い状態では Dead Threads を起動できない → Carrion Crown で Anka を捨てた後は起動でき、資源 +1（t16）。

#### (f) 「次の〜攻撃」型の継続効果（Avast Ye!、Gold-Baited Hook、Prismatic Leyline、Goldkiss Rum）

- 通常の `AddCurrentTurnEffect` で足し、各カードの `CombatEffectActive` が真になる最初の攻撃に付いて使われる（一般の仕組みは B1）。条件に合わない攻撃が先に来ても残る。
- 実機: Avast Ye! → Golden Tipple（Ally でない）で攻撃 → Avast は使われない → 次の Sawbones の攻撃で命中時 Gold と go again（t23）。
  Prismatic → Golden Tipple（青、+3 だけ使う）→ Sawbones（黄、+2）（t23: 1+3=4 点、6+2=8 点）。

#### (g) Ally の 2 つの能力（攻撃とインスタント）の選び方

- 対象: Anka、Chum、Sawbones（`CardDictionary.php:1257-1261` で能力タイプ `I,AA`）。Riggermortis と Scooba は攻撃だけ（`SEAShared.php:23,25`、`CardDictionary.php:1220`）。
- 名前の一覧（`GetAbilityNames`、`CardDictionary.php:1486-1510`）: インスタントが使える（Anka / Chum は手札に watery grave があるとき、Sawbones は常に）なら `Instant`、攻撃できる（`CanAttack`）なら `Attack`。
- 起動（mode 24）の可否（`IsPlayable`、`CardDictionary.php:1911-1922`）: タップ済みなら不可。手番の人で AP > 0 かつ攻撃できる、またはインスタントを使える速さ（Anka / Chum は手札に watery grave が必要）。
- 両方使えるとき: **BUTTONINPUT「Choose which ability to activate」、選択肢 `Instant,Attack`**（mode 17）。片方だけなら聞かずに決まる（ログ `Instant was chosen.`）。実機: 自分の手番で Anka → `Instant,Attack`（t14）、相手の手番で Chum / Anka / Sawbones → 聞かずに Instant（t12・t13・t15）。
- 起動コスト: 能力の種類にかかわらずタップ（`AllyAbilities.php:579-603`）。攻撃のコスト: Anka {r}（`CardDictionaries/ArmoryDecks/AGBShared.php:40`）、Sawbones {r}（`:41`）、Chum 0、Riggermortis {r}（`SEAShared.php:67`）、Scooba {r}{r}{r}（`:74`）。
- **タップは自分の手番の終わりにしか戻らない**（`EndTurnUntap` は手番の人の物だけ、`Libraries/NetworkingLibraries.php:2466-2486`）。相手の手番にインスタント能力でタップした Ally は、自分の次の手番に攻撃できない。
  実機: 相手の手番に Sawbones のインスタント → 自分の手番に mode 24 が効かない（t15b）。Gravy のヒーロー能力も同じ（ヒーローのタップ）。

---

## 1. 一覧表

| # | カード | タイプ | コスト | 要約（Talishar の処理） | 判断点（プロンプト） |
|---|---|---|---|---|---|
| 1 | Gravy Bones, Shipwrecked Looter | ヒーロー（Pirate Necromancer、体力 40、知性 4） | 起動 0 | I: タップ＋Gold 破壊 → 1 枚引いて 1 枚捨てる。青が墓地に置かれたターンは watery grave を墓地からプレイ可 | 捨てる札（CHOOSEHAND、1 枚なら自動）。Gold の選択は通常自動 |
| 2 | Carrion Crown | 装備・頭（防 2、Blade Break） | 0 | A: 自分を破壊＋手札の Ally を捨てる → 1 枚引く、go again | 捨てる Ally（CHOOSEHAND） |
| 3 | Compass of Sunken Depths | 装備・オフハンド（防なし） | 0 | I: タップ → デッキの上を見る（選択なし）。墓地から 1 枚目の watery grave に go again | なし |
| 4 | Dead Threads | 装備・胴（防 1、Blade Break） | 0 | I: タップ → 資源 +1。今ターン Ally が墓地に置かれていないと起動不可 | なし |
| 5 | Gold-Baited Hook | 装備・腕（防 1、Battleworn） | 0 | A: タップ → 次の Pirate 攻撃が命中で Gold を奪う／無ければ作る。go again。使ったターンに Gold を作らなければ手番の終わりのアンタップ時に破壊 | 奪う Gold（相手に複数で状態が違うとき） |
| 6 | Mage Master Boots | 装備・脚（防 0） | 1 | A: 自分を破壊 → 次に解決する A（非攻撃アクション、Ally を含む）に go again。go again | なし |
| 7 | Gold | トークン・アイテム | 2 | A: 自分を破壊 → 1 枚引く。go again | なし |
| 8 | Goldkiss Rum | トークン・アイテム | 0 | I: ヒーローをタップ＋自分を破壊 → 次のアクション（攻撃・非攻撃）に go again | なし |
| 9 | Anka, Drag Under（黄） | A - Ally（体力 3、力 5） | 2 | 攻撃 {r}。I: タップ＋watery grave を捨てる → 相手が今ターンのアクションフェイズに次に引いたとき 1 枚捨てる | Instant/Attack、捨てる札、相手の捨て札 |
| 10 | Avast Ye!（青） | A | 0 | 次の Pirate Ally の攻撃に go again と「ヒーローに命中で Gold」。go again | なし（命中時に順番の選択がありうる） |
| 11 | Blood in the Water（赤） | DR（防 4） | 0 | 解決時に誘発: 手札を捨てるかデッキの上を破壊（任意）。watery grave なら +2 防御 | MAYCHOOSEMULTIZONE |
| 12 | Call to the Grave（青） | A（Generic） | 0 | デッキから 1 枚選んで墓地へ（任意）、選んだらシャッフル。go again | MAYCHOOSEDECK |
| 13 | Chart the High Seas（青） | A | 0 | 上 2 枚を見せる → 青をピッチするか（YESNO）→ どれか → 残りを墓地、黄 1 枚ごとに Gold。go again | OK、YESNO、CHOOSEMULTIZONE |
| 14 | Chum, Friendly First Mate（黄） | A - Ally（体力 6、力 4） | 4 | 攻撃 0。I: タップ＋watery grave を捨てる → 今ターン相手の攻撃は Chum を対象にしなければならない | Instant/Attack、捨てる札 |
| 15 | Conqueror of the High Seas（赤） | AA（力 7、防 3） | 4 | High Tide（ピッチに青 2 枚以上）で +1 と go again。ヒーローに命中でアーセナル全破壊、枚数ぶん Gold | なし |
| 16 | Golden Tipple（青） | AA（力 1、防 2） | 1 | 攻撃時: 黄（ピッチ 2）を捨ててよい → 引く＋Gold。go again | MAYCHOOSEMULTIZONE（黄が無ければ無し） |
| 17 | Jittery Bones（青） | AA（力 2、防 3） | 0 | 攻撃時: 手札を捨てるかデッキの上を破壊（任意）。watery grave なら go again | MAYCHOOSEMULTIZONE |
| 18 | Murderous Rabble（青） | AA（力 0、防 3） | 0 | 攻撃時: 上を公開、そのピッチ値だけ +力。go again | なし |
| 19 | Portside Exchange（青） | A | 0 | 1 枚捨てる（必須）→ 1 枚引く。黄を捨てたら Gold。go again | CHOOSEHAND（1 枚なら自動） |
| 20 | Prismatic Leyline（黄） | A（Generic） | 0 | 次の赤 +1・次の黄 +2・次の青 +3（色ごとに別々）。go again | なし |
| 21 | Riggermortis（黄） | A - Ally（体力 1、力 6） | 1 | 攻撃 {r} だけ | なし |
| 22 | Saltwater Swell（青） | AA（力 1、防 3） | 1 | 攻撃時: 上を公開、青ならピッチ（資源 +3）。go again | なし |
| 23 | Sawbones, Dock Hand（黄） | A - Ally（体力 2、力 6） | 2 | 攻撃 {r}。I: タップ → 今ターン次に自分（Pirate ヒーロー）か Pirate の Ally が受けるダメージを 1 軽減 | Instant/Attack |
| 24 | Scooba, Salty Sea Dog（黄） | A - Ally（体力 4、力 4） | 0 | 攻撃 {r}{r}{r}。攻撃時: どちらかの墓地の黄を持ち主のデッキの底へ（任意）→ Gold | MAYCHOOSEMULTIZONE |
| 25 | Sunken Treasure（青） | Block（防 3、プレイ不可） | — | 防御したとき誘発: どちらかの墓地のカードを裏向きにしてよい。黄なら Gold | MAYCHOOSEMULTIZONE |
| 26 | Tip the Barkeep（青） | A | 0 | Goldkiss Rum を作る。Gold があれば渡すか（YESNO）→ 渡したらこのカードはデッキの底。go again | YESNO（Gold があるとき）、渡す Gold |
| 27 | Fearless Confrontation（青） | AA（Generic、力 5、防 3）／I | 3 / 0 | 攻撃として、またはインスタント: 捨てる → 攻撃に -1 力と dominate を失う | 両方使えるときボタン |
| 28 | Loan Shark（黄） | A - Aura | 0 | 場に出たとき Gold 2 枚。自分の終了フェイズに今ターン Gold を作って／奪っていなければ破壊、捨てるか 2 ライフ失う | MAYCHOOSEMULTIZONE |
| 29 | Back Alley Breakline（青） | AA（Generic、力 3、防 2） | 1 | 能力・アクションカードの効果でデッキから表向きでゾーンへ → AP +1 | なし |
| 30 | Riches of Trōpal-Dhani（黄） | 資源・Gem（Legendary、ピッチ 2） | — | ピッチしたとき誘発: Gold | なし |

スタッツは `data/cards.json` と食い違いなし（コスト・ピッチ・力・防・体力・go again・watery grave・High Tide・Blade Break・Battleworn・Legendary を照合）。
注意: `cards.json` の `ally_health` は Ally 以外も 20 が入っている（意味なし。Ally だけ使うこと）。Compass は `block: -1`（防御に使えない）。Sunken Treasure は `cost: -1`（プレイできない Block カード）。

---

## 2. カードごと

### 1. Gravy Bones, Shipwrecked Looter（ヒーロー）

- **クラス**: PIRATE, NECROMANCER（`cards.json`）。体力 40、知性 4。Sawbones の軽減（ヒーローが Pirate か）・Goldkiss Rum の「Pirate でなければアンタップできない」に効く（Gravy は Pirate なのでアンタップ制限は無関係）。
- **能力タイプ** I（`SEAShared.php:15`）、使用回数は無制限扱い（`CardDictionary.php:3785`。実際はタップで 1 回）。
- **起動できない条件**（`CardDictionary.php:3152-3160`）: ヒーローがタップ済み、または `CountItemByName("Gold") == 0`。インスタントなので優先権があればいつでも（相手の手番、チェイン中も）。
- **コスト**（`CharacterAbilities.php:1379-1387`）: `QueueDestroyGold(必須, 文脈あり, itemFallback:false)` → CHOOSEMULTIZONE「Choose a gold to destroy」→ MZDESTROY、続けてヒーローをタップ。
  Gold が全部同じ状態なら選択は自動（0.2）。
- **解決**（`SEAShared.php:359-363`）: `Draw`（`effectSource` は Gravy）→ `PummelHit`（`CardLogic.php:6-28`）: FINDINDICES HAND → CHOOSEHAND「Choose a card to discard」（**必須**、パス不可）→ 捨てる（DISCARDCARD）。
  手札が 0 枚になるような場合（デッキ切れで引けない）は FINDINDICES が空 → 以降は飛ぶ（推測: 手札が無ければ捨てない）。
- **墓地からプレイ**: 0.3 (a)。
- **層**: 起動は層に積まれ、両者のパスで解決（通常の起動能力）。
- **実機（t11）**: Loan Shark で Gold 2 枚 → `p2:3 gravy_bones_shipwrecked_looter` → Gold が 1 枚破壊（選択なし）、ヒーロー tapped → パス → CHOOSEHAND（選択肢 = 手札 3 枚、引いた Back Alley を含む）→ `p2:16 0` で Sunken Treasure を捨てる。2 回目の起動は効果なし（タップ済み）。
  t9: Goldkiss Rum でヒーローをタップした後は Gravy の起動ができない。

### 2. Carrion Crown（装備・頭）

- Necromancer、防 2、Blade Break。クラスのファイル `Classes/CardObjects/PENCards.php:4988-5021`。
- **能力タイプ** A（`:994-996`）。起動できない条件: 手札に Ally サブタイプのカードが無い（`:998-1000`）。AP を使う（A）。資源コスト 0。
- **コスト**（`:1002-1009`）: 先に自分を破壊（`CharacterCard->Destroy()`）、続けて FINDINDICES HANDSUBTYPE,Ally → CHOOSEHAND → 手札から除いて捨てる（DISCARDCARD）。
  Ally が 1 枚（または同じ状態のコピーだけ）なら選択は自動。
- **解決**: 1 枚引く（`:1011-1013`）。go again（`:1015-1017`）。
- **相互作用**: 捨てた Ally で `$CS_NumAllyPutInGraveyard` が増え、Dead Threads が使えるようになる（0.3 (e)）。プールの Ally はすべて黄なので Gravy のフラグは立たない。
- **実機（t16）**: 手札 Anka / Riggermortis / Riches / Rabble → `p2:3 carrion_crown` → 即座に Crown が墓地へ、キャラクターの列から消える → CHOOSEHAND（`0,1` = Anka, Riggermortis）→ `p2:16 0` → パス → 1 枚引く、AP 1（go again）。
  注意: 破壊された装備は Snapshot の `char` 配列から消える（以降の index がずれる）。

### 3. Compass of Sunken Depths（装備・オフハンド）

- Pirate Necromancer。防御に使えない（`cards.json` block -1）。
- **能力タイプ** I（`SEAShared.php:29`）、使用回数無制限扱い（`CardDictionary.php:3785`）、既定でアクティブ（`:3824`）。起動できない条件はタップ済み（`CardDictionary.php:3161`〜の分岐、`CheckTapped`）。
- **コスト**: タップ（`CharacterAbilities.php:1389-1395`）。**解決**: `LookAtTopCard`（`SEAShared.php:524-526`）。選択も状態変化も無い（ログ「Compass of Sunken Depths shows your top deck」）。
- **静的能力**: 0.3 (b)。
- **実機（t17）**: `p2:3 compass_of_sunken_depths` → タップ → 1 回のパスで解決、選択なし。t3 で go again を確認。
  補足: このとき p2 は他にインスタントで使える物が無く、起動直後に優先権が p1 に移っていた（Talishar の自動パス。B1 の範囲）。

### 4. Dead Threads（装備・胴）

- Necromancer、防 1、Blade Break。能力タイプ I（`SEAShared.php:30`）、使用回数無制限扱い、既定アクティブ。
- **起動できない条件**（`CardDictionary.php:3185-3186`）: タップ済み、または `$CS_NumAllyPutInGraveyard == 0`（0.3 (e)）。
- **コスト**: タップ（`CharacterAbilities.php:1389-1395`）。**解決**: 資源 +1（`SEAShared.php:364-366`）。
- **実機（t16）**: Ally が墓地に無いとき `p2:3 dead_threads` は効果なし。Carrion Crown で Anka を捨てた後は起動でき、解決で resources 0→1。その資源で Mage Master Boots のコスト 1 を払えた。

### 5. Gold-Baited Hook（装備・腕）

- Pirate、防 1、Battleworn。クラス `Classes/CardObjects/SEACards.php:1220-1276`。
- **能力タイプ** A（`:1254-1256`）、go again（`:1258-1260`）。起動できない条件: タップ済み（`:1232-1235`）。コスト: タップ（`:1237-1240`）。AP を使う。
- **解決**: `AddCurrentTurnEffect("gold_baited_hook")`（`:1227-1230`）。
- **当たる攻撃**: `CombatEffectActive` = 攻撃カードのクラスかタレントが PIRATE（`:1262-1266`）。Ally の攻撃（すべて Pirate）、Golden Tipple、Conqueror、Jittery など。Generic の Fearless Confrontation / Back Alley には付かない。最初に条件を満たした攻撃が使う（0.3 (f)）。
- **命中**: `HeroHitTrigger`（ヒーローが攻撃対象のときだけ、`:1242-1244`、`CardLogic.php:861-865`）で層に誘発。解決（`:1246-1252`）: 相手のアイテムからトークンの Gold を探し CHOOSEMULTIZONE → 自分が支配を得る（StealItem、作成カウント +1）。
  相手に Gold が無ければ（`ELSE`）自分で Gold を作る。相手の Gold が複数でも同じ状態なら自動選択。
- **破壊**: `EndTurnUntap`（手番の人の手番の終わり、アーセナルの後）で Hook をアンタップするとき、Hook が**タップされていて**、`$CS_NumGoldCreated <= 0`、生きていれば破壊（`SEAShared.php:1223`、`Libraries/NetworkingLibraries.php:2466-2473`）。
  文面の「終了フェイズの開始時」ではなく、手番の終わりのアンタップの時点。起動していないターン（タップしていない）は判定しない。
- `UndestroyHook`（`SEAShared.php:1307-1316`）: Gold を作る・奪うたびに呼ばれ、`gold_baited_hook` の効果があるとき Hook の状態（piece 1）が 0 でなければ 2 に戻す。状態 2 のままなら何も変わらない（実質ほぼ無効。推測: 状態 1 になる経路はプールに無い）。
- **実機**: t7（Hook → Avast Ye! → Riggermortis で攻撃、命中 → ORDERTRIGGERS → パスで Hook が先 → Gold、次に Avast → Gold、AP 1）。
  t21（Tip the Barkeep で相手に Gold を渡しておき、Hook → Golden Tipple が命中 → 相手の Gold が自分に移った）。
  t8（Hook を起動して Gold を作らずに手番を終える → アーセナルの後、Hook が墓地へ。キャラクターの列から消えた）。

### 6. Mage Master Boots（装備・脚）

- Generic、防 0。能力タイプ A（`CardDictionaries/ArcaneRising/ARCShared.php:48`）、コスト 1（`:22`）、go again（`:68`）。コストで自分を破壊（`CharacterAbilities.php:1178` の一覧 → `DestroyCharacter`）。
- **解決**（`CardDictionaries/ArcaneRising/ARCGeneric.php:19-22`）: `$CS_NextNAACardGoAgain = 1` と効果 `mage_master_boots`。
- **使われ方**（`CoreLogic.php:3275-3279`）: 次に `ResolveGoAgain` を通る、カードタイプに `A` を含むカード（非攻撃アクション。**Ally（Action - Ally）も含む**、Aura の Loan Shark も含む）の解決時に go again を与えて消える。
  攻撃アクション（AA）は `DelimStringContains($cardType,"A")` が偽なので対象外。「プレイした」時点でなく「解決した」時点で使われる。
- **実機（t16）**: Dead Threads の資源で Boots（コスト 1）→ 破壊、墓地へ → Riggermortis を手札からプレイ → 解決後 AP 1（Ally に go again が付いた）。

### 7. Gold（トークン・アイテム）

- 能力タイプ A（`CardDictionaries/Dynasty/DYNShared.php:45`）、コスト 2（`:18`）、go again（`:55`、`CardDictionaries/ActivatedAbilities.php:49`）。
- **コスト**: 資源 2 を払った後に自分を破壊（`ItemAbilities.php:139-160` の `PayItemAbilityAdditionalCosts`）。**解決**: `Draw($currentPlayer, effectSource:"gold")`（`DYNShared.php:412-416`）。
- トークンなので墓地に行かない（`CardSetters.php:825`）。
- **実機（t17）**: Loan Shark の Gold → `p2:10 gold`（item）→ フェイズ P → `p2:27 sunken_treasure_blue` でピッチ → その後 Gold 破壊 → 解決で 1 枚引く、AP は 1 のまま（0→go again で 1）。

### 8. Goldkiss Rum（トークン・アイテム）

- 能力タイプ I（`SEAShared.php:53`）。起動できない条件: 自分のヒーローがタップ済み（`CardDictionary.php:3230-3232`）。
- **コスト**（`ItemAbilities.php:213-216`）: ヒーロー（MYCHAR-0）をタップし、自分を破壊。
- **解決**（`SEAShared.php:954-958`）: `AddCurrentTurnEffectNextAttack("goldkiss_rum")` と `goldkiss_rum-PREVENTION`。
  - 攻撃: `DoesAttackHaveGoAgain` で効果があれば go again（`CoreLogic.php:2533`）。
  - 非攻撃アクション: `CurrentEffectGrantsNonAttackActionGoAgain` で go again を与えて消える（`CurrentEffectAbilities.php:1680-1683`）。
  - `-PREVENTION`: ヒーローが Pirate でなければアンタップできない（`SEAShared.php:1258-1261` `isUntappedPrevented`）。Gravy は Pirate なので無関係。管理用の効果（`CurrentEffectAbilities.php:2647`）。
- **相互作用**: ヒーローをタップするので、同じターン（と、相手の手番に使えば自分の次の手番も）Gravy の能力が使えない。逆に Gravy の能力を使った後は Goldkiss Rum を起動できない。
- **実機**: t20（Tip the Barkeep → Goldkiss Rum 起動 → ヒーロー tapped、Rum 破壊 → Riggermortis を手札から → 解決後 AP 0→1、go again が付いた）。t9（Rum の後に Gravy の起動ができない）。

### 9. Anka, Drag Under（黄、Action - Ally）

- Pirate Necromancer、コスト 2、ピッチ 2、力 5、体力 3、watery grave。
- **手札・墓地から**: 通常の Action（Ally）としてプレイ。場に出る。墓地からは 0.3 (a)。
- **能力**: 能力タイプ `I,AA`（`CardDictionary.php:1258`）、名前と選び方は 0.3 (g)。攻撃コスト {r}（`AGBShared.php:40`）。攻撃は普通の Ally の攻撃（攻撃対象の選択は B1）。
- **インスタントのコスト**（`Libraries/NetworkingLibraries.php:3950-3960`）: FINDINDICES HANDWATERYGRAVE → CHOOSEHAND（watery grave のカードだけ）→ 捨てる → 層の対象に自分の UID。タップは `AllyPayAdditionalCosts`。
- **解決**（`AGBShared.php:59-62`）: 相手（`$otherPlayer`）に `anka_drag_under_yellow` の効果（UID つき）。
- **誘発**（`CoreLogic.php:4188-4199`）: `Draw` の中、そのプレイヤーにこの効果があり `$mainPhase`（= `IsActionPhase()`、層に STARTTURN / ENDPHASE が無い、`CoreLogic.php:4114-4116`）なら、層に `TRIGGER anka_drag_under_yellow` を積み、効果を消す。
  解決（`CardLogic.php:3949-3951`）: 引いた人に `PummelHit`（必須の CHOOSEHAND「Discard a card to Anka, Drag Under effect.」）。
  - 1 回の `Draw` 呼び出しで 1 回だけ（効果は 1 つ消える）。デッキが空で引けなかった `Draw` は誘発しない（`CoreLogic.php:4157` で先に返る）。
  - 手番の終わりのドロー（知性ぶん、`GameLogic.php:2114`、`mainPhase:false`）では誘発しない。効果はそのターンの終わりに消える。
  - 自分の手番に使うと「相手が自分の手番に引いたとき」には効かない（効果はそのターン限り）。実戦では相手の手番に使う。
- **文面との違い**: 文面の「次に 1 枚以上引いたとき」は Talishar では「次の `Draw` 呼び出し」。
- **実機（t13）**: p1 の手番に p1 が Portside をプレイ → p2 が `p2:24 anka`（相手の手番なので自動で Instant、watery grave が 1 枚なので捨て札も自動）→ 先に解決 → Portside の解決で p1 が捨てて引く → 層に Anka の誘発 → p1 に CHOOSEHAND → 捨てた。
  t14: 自分の手番に `p2:24 anka` → BUTTONINPUT `Instant,Attack` → `Attack` → フェイズ P（{r}）。

### 10. Avast Ye!（青、Action）

- Pirate Necromancer、コスト 0、ピッチ 3、防 3、go again。
- **解決**（`SEAShared.php:326-330`）: `AddCurrentTurnEffect("avast_ye_blue")`。
- **当たる攻撃**（`SEAShared.php:184`）: 攻撃カードのクラスかタレントが PIRATE **かつ** サブタイプ Ally。プールの Ally 5 種すべて。
- **付くもの**: go again（`CurrentEffectAbilities.php:1822`）と、ヒーローに命中で誘発（`CardLogic.php:1549-1556`、`IsHeroAttackTarget`）→ 解決で `PutItemIntoPlayForPlayer("gold", $mainPlayer)`（`CurrentEffectAbilities.php:456-459`）。
- Hook と同時に命中すると ORDERTRIGGERS（0.2）。Avast を 2 枚使って同じ攻撃に付けると同じ ID の誘発 2 つ → 順番は聞かない（推測: 2 つとも付くかは一般の仕組み次第、未確認）。
- **実機**: t7（Riggermortis の攻撃に付いて命中で Gold、AP 1）。t20（Golden Tipple には付かない）、t23（Golden Tipple の後の Sawbones に付いた）。

### 11. Blood in the Water（赤、Defense Reaction）

- Pirate Necromancer、コスト 0、ピッチ 1、防 4。
- **プレイ**: 防御リアクションとして（フェイズ D）。**解決**: 層に `TRIGGER blood_in_the_water_red`（対象はチェイン上の自分の index）を積む（`SEAShared.php:367-369`）。文面は「防御したとき」だが、Talishar では DR の解決時に誘発を積む。
- **誘発の解決**（`CardLogic.php:3884-3905`、Washed Up Wave と共通）:
  - 手札 0 枚: 選択肢は `MYDECK-0` だけ、文脈「Choose a card to destroy from the top of your deck (or pass)」。
  - 手札あり: 手札全部＋`MYDECK-0`、文脈「Choose a card to discard from your hand or destroy from the top of your deck (or pass)」。
  - MAYCHOOSEMULTIZONE（パス可。選択肢 1 つでも聞く）→ 選んだカードを MZADDZONE MYDISCARD（`$from` は選んだ MZ 文字列、例 `MYDECK-0`）→ 元のゾーンから除く → watery grave なら `COMBATCHAINDEFENSEMODIFIER +2`。
  - デッキが空のとき: `MYDECK-0` を足すのは手札の有無だけで決まるので、空のデッキでも `MYDECK-0` が出る（推測: 選んだときの動作は未確認）。
  - 「捨てる」だが DISCARDCARD ではなく MZADDZONE なので「捨てた」系の処理（`CardDiscarded`）は呼ばれない（プールに影響するカードは無い）。墓地には `AddGraveyard` で入るので Gravy のフラグ・Ally カウントは成立する。
  - デッキの上を破壊しても Back Alley は誘発しない（0.3 (d)）。
- **実機**: t18（`until D` → `p2:27 blood_in_the_water_red` → `until PROMPT` → 選択肢 `MYHAND-0,MYHAND-1,MYDECK-0` → `MYHAND-0`（Riggermortis）→ ログ「Blood in the Water gets +2 defense」、攻撃は 0 点）。t24（手札 0 で `MYDECK-0` だけの選択が出る、Back Alley を破壊しても誘発なし）。

### 12. Call to the Grave（青、Generic Action）

- コスト 0、ピッチ 3、防 2、go again（`CardDictionary.php:1091`）。
- **解決**（`CardDictionaries/Rosetta/ROSShared.php:378-385`）: FINDINDICES DECK → **MAYCHOOSEDECK**（選択肢はデッキの index `0,1,...`。mode 11）→ ADDDISCARD DECK（`AddGraveyard(..., "DECK")`）→ SHUFFLEDECK。
  パスしたら何も墓地に行かず、**シャッフルもしない**（SHUFFLEDECK は前の結果に依存）。シャッフルは乱数を使う。
- 文面「Search your deck for a card」は Talishar では任意。
- **相互作用**: 選んだのが Back Alley なら誘発（EffectContext は A）。青なら Gravy のフラグ。Ally なら Dead Threads。カード自身も解決後に墓地へ（青なのでフラグ）。
- **実機**: t3（選択肢 `0,1,2,3` → `p2:11 0` で Back Alley → 誘発・AP +1、シャッフルのログ）。t25（パス → 墓地は Call to the Grave だけ、シャッフルのログなし）。

### 13. Chart the High Seas（青、Action）

- Pirate Necromancer、コスト 0、ピッチ 3、防 3、go again。
- **解決**（`SEAShared.php:545-571`、`DecisionQueue/DecisionQueueEffects.php:1039-1056`）:
  1. 上 2 枚（デッキが 1 枚なら 1 枚）の名前を文脈に入れて **OK**（「Chart the High Seas shows the top two cards of your deck are A and B」）。パス（99）で進む。
  2. 上 2 枚に青があれば YESNO「would you like to pitch a blue card from among …?」。
     - YES → FINDINDICES（上 2 枚のうち青の `MYDECK-i`）→ CHOOSEMULTIZONE（青が 1 枚なら自動）→ そのカードを `Pitch`（ピッチゾーンへ、資源 +ピッチ値、ピッチ時の誘発、`CoreLogic.php:4768-4777`）→ 残り 1 枚を墓地へ。
     - NO → 2 枚とも墓地へ。
  3. 青が無ければ質問なしで 2 枚とも墓地へ。
  墓地へは上から 1 枚ずつ `AddGraveyard(..., "DECK")`。**黄（`ColorContains(...,2)`）1 枚ごとに Gold**。
- **相互作用**: Back Alley をピッチ（ピッチ経路）でも墓地（墓地経路）でも誘発。ピッチした資源はそのまま浮く。墓地へ行った青で Gravy のフラグ、Ally で Dead Threads。
- **実機**: t2（上 Back Alley・Riggermortis → OK → YES → 選択なし（青 1 枚）→ Back Alley をピッチ（resources 3）、Riggermortis が墓地、Gold 1、Back Alley の誘発で AP 1→2）。
  t2b（青 2 枚 → CHOOSEMULTIZONE `MYDECK-0,MYDECK-1` → `MYDECK-1` をピッチ、Back Alley は墓地で誘発）。t2c（NO → 2 枚とも墓地、誘発）。

### 14. Chum, Friendly First Mate（黄、Action - Ally）

- Pirate Necromancer、コスト 4、ピッチ 2、力 4、体力 6、watery grave。攻撃コスト 0（`SEAAbilityCost` に無い）。
- **能力**: `I,AA`（`CardDictionary.php:1257`）、選び方は 0.3 (g)。インスタントのコストは Anka と同じ（watery grave を捨てる、`Libraries/NetworkingLibraries.php:3950-3960`）。
- **解決**（`SEAShared.php:443-446`）: 相手（`$otherPlayer`）に効果 `chum_friendly_first_mate_yellow`、UID は Chum 自身。
- **攻撃対象の強制**（`Libraries/NetworkingLibraries.php:3880-3905`）: 攻撃の対象を選ぶとき、攻撃側（`$mainPlayer`）にこの効果があり、防御側の Ally の UID が効果の UID と一致すれば必須対象。
  必須対象があれば選択肢はそれだけ（1 つなら自動）。攻撃をプレイする**前**に効果がある必要がある（対象はプレイ時に決まる）。
  Chum が場を離れると効果は消える（`AllyAbilities.php:118`）。
- **使い方**: 効果は相手の物で今ターン限りなので、相手の手番（相手が攻撃をプレイする前の優先権）に使う。自分の手番に使っても意味が無い。
- **実機（t12）**: p1 の手番に p1 が Prismatic をプレイ → p2 が `p2:24 chum`（自動で Instant）→ CHOOSEHAND `0,2`（Riggermortis・Scooba、watery grave だけ）→ `p2:16 0` → 解決 → p1 が Saltwater Swell をプレイ → 対象の選択なしで「Chum, Friendly First Mate was chosen as the target」。

### 15. Conqueror of the High Seas（赤、Attack Action）

- Pirate、コスト 4、ピッチ 1、力 7、防 3、High Tide。
- **High Tide**: `HighTideConditionMet` = 自分のピッチゾーンのピッチ 3 のカードが 2 枚以上（`SEAShared.php:1297-1300`）。
  満たすと +1 力（`CombatChain.php:86-91`）と go again（`CardLogic.php` ではなく `CombatChain.php`/`CoreLogic.php:2553-2561` の `DoesAttackHaveGoAgain`）。判定は計算のたびなので、攻撃後にピッチ（例: リアクションの支払い）で 2 枚になっても効く（推測: 未確認）。
  「青」ではなく「ピッチ 3」で数える（プールでは同じ）。
- **命中**（`CardLogic.php:1002` のヒーロー命中の一覧 → 層に誘発、解決 `SEAShared.php:1027-1032`）: 相手のアーセナルの枚数を数え、全部破壊（`DestroyArsenal`、`CardSetters.php:542`）、その枚数だけ自分に Gold（0 なら作らない）。
- **相互作用**: 破壊したアーセナルが青なら相手の Gravy のフラグが立つ。Hook が付いていれば命中誘発が 2 つ → ORDERTRIGGERS。
- **実機（t6）**: p1 のアーセナルに Sunken Treasure、p2 は青 2 枚をピッチして Conqueror → 8 点、命中誘発 → p1 のアーセナルが墓地へ、p2 に Gold 1、チェインリンク解決後 AP 1。

### 16. Golden Tipple（青、Attack Action）

- Pirate、コスト 1、ピッチ 3、力 1、防 2、go again。
- **攻撃時（プレイ時能力）**（`SEAShared.php:387-401`）: MULTIZONEINDICES `MYHAND:pitch=2` → MAYCHOOSEMULTIZONE「Discard a card to Golden Tipple (or pass)」→ 手札から除く → 捨てる（DISCARDCARD）→ 黄なら（`ColorContains(...,2)`）引く → Gold。
  - 手札に**ピッチ 2** のカードが無ければ質問なし（MULTIZONEINDICES が空 → 全部飛ぶ）。文面の「yellow」は Talishar の候補ではピッチ値 2（プールでは黄 = ピッチ 2 で同じ）。
- **実機**: t5（Prismatic → Golden Tipple、手札の Riggermortis だけが候補 → 捨てる → 引く（Back Alley、誘発なし）、Gold、4 点、AP 1）。t20（候補なし → 質問なし）。

### 17. Jittery Bones（青、Attack Action）

- Pirate Necromancer、コスト 0、ピッチ 3、力 2、防 3。go again は持たない。
- **攻撃時（プレイ時能力）**（`SEAShared.php:412-442`）:
  - 手札もデッキも 0: 何もしない。手札 0: `MYDECK-0` だけ。デッキ 0: 手札だけ（文脈も変わる）。
  - MAYCHOOSEMULTIZONE「Choose a card to discard from your hand or destroy from the top of your deck (or pass)」→ MZADDZONE MYDISCARD → 除く → watery grave なら効果 `jittery_bones_blue` → go again（`CurrentEffectAbilities.php:1823`、`SEACombatEffectActive` `SEAShared.php:168`）。
  - Blood in the Water と同じく MZADDZONE（`CardDiscarded` なし）。デッキの上の破壊は Back Alley を誘発する（EffectContext が AA）。
- **実機（t4）**: 選択肢 `MYHAND-0,MYHAND-1,MYHAND-2,MYDECK-0` → `MYDECK-0`（Back Alley）→ Back Alley の誘発で AP +1、go again は付かず（チェインリンク解決後も AP 1 のまま）。

### 18. Murderous Rabble（青、Attack Action）

- Pirate、コスト 0、ピッチ 3、力 0、防 3、go again。
- **攻撃時（プレイ時能力）**（`SEAShared.php:849-859`）: デッキが空なら何もしない。上 1 枚を公開（`Deck->Reveal`）、成功すればそのピッチ値（-1 なら 0）だけ攻撃の力を直接 +（`ModifyPower`）。選択なし。
- **実機（t17）**: 上が Anka（ピッチ 2）→ ログ「Reveals Anka, Drag Under and gets +2 power」→ 2 点。

### 19. Portside Exchange（青、Action）

- Pirate、コスト 0、ピッチ 3、防 3、go again。
- **解決**（`SEAShared.php:334-341`）: FINDINDICES HAND → **CHOOSEHAND（必須）** → 除く → 捨てる → 黄（`ColorContains(...,2)`）なら Gold → **引く**（DRAW は前の結果に依存しない）。
  手札 0 なら捨てずに引くだけ（推測: FINDINDICES が空で依存ステップが飛ぶ）。手札 1 枚なら選択は自動。
- **実機**: t9（手札 1 枚 → 選択なしで Sunken Treasure を捨て、Back Alley を引いた、Gold なし）。t13（p1 が使用、CHOOSEHAND `0,1`）。

### 20. Prismatic Leyline（黄、Generic Action）

- コスト 0、ピッチ 2、防 3、go again。クラス `Classes/CardObjects/MSTCards.php:1791-1829`。
- **解決**: 効果 `prismatic_leyline_yellow-RED` / `-YELLOW` / `-BLUE` の 3 つを足す（`:1798-1803`）。それぞれ +1 / +2 / +3（`:1805-1812`）、
  当たる攻撃は攻撃カードがその色を含む（`ColorContains`、`:1814-1823`）。3 つは独立に、その色の次の攻撃が使う。Ally の攻撃も Ally の色（プールの Ally はすべて黄 → +2）。
  `IsLayerContinuousBuff` が真（`:1825-1827`。推測: 攻撃が層にある間から力に乗る扱い）。
- **実機**: t5（Golden Tipple 青 1+3=4 点）、t22（Sawbones 6+2=8 点）、t23（青と黄が別々に使われた）。

### 21. Riggermortis（黄、Action - Ally）

- Pirate Necromancer、コスト 1、ピッチ 2、力 6、体力 1、watery grave。
- 能力は攻撃だけ: 能力タイプ（場では AA、`SEAShared.php:25`、`CardDictionary.php:1220`）、コスト {r}（`SEAShared.php:67`、`CardDictionary.php:749`）。起動できない条件はタップ済み（`CardDictionary.php:3187-3198`）。
- 選択なし（攻撃対象の選択は一般）。
- **実機**: t7（`p2:24 riggermortis` → フェイズ P → ピッチ → 6 点）、t3（墓地からプレイ、Compass の go again）、t26（死んで裏向き）。

### 22. Saltwater Swell（青、Attack Action）

- Pirate、コスト 1、ピッチ 3、力 1、防 3、go again。
- **攻撃時（プレイ時能力）**（`SEAShared.php:860-869`、`PitchTopCard` `:1325-1345`）: デッキが空なら何もしない。上 1 枚を公開。青（`ColorContains(...,3)`）なら `PitchTopCard`: ピッチできれば `Pitch`（ピッチゾーン、資源 +3、ピッチ時の誘発）、できなければ公開して上に戻す。選択なし。
- **相互作用**: 上が Back Alley ならピッチ経路で誘発（AP +1）。ピッチした資源は浮く。ピッチゾーンの青が増えるので Conqueror の High Tide に効く。
- **実機（t1）**: 上が Back Alley → 公開・ピッチ（resources 2→5、pitch に追加）→ 層に Back Alley の誘発 → 両者パスで AP +1。t15・t18（p1 側で Avast Ye! をピッチ）。

### 23. Sawbones, Dock Hand（黄、Action - Ally）

- Pirate Necromancer、コスト 2、ピッチ 2、力 6、体力 2、watery grave。
- **能力**: `I,AA`（`CardDictionary.php:1261`）。インスタントは**追加コストなし**（タップだけ）で、手札に watery grave が無くても使える（`CardDictionary.php:1917-1922`、`:1500-1510`）。攻撃コスト {r}（`AGBShared.php:41`）。
- **解決**（`AGBShared.php:63-66`）: 自分に効果 `sawbones_dock_hand_yellow`。
- **軽減**:
  - ヒーロー: 自分のヒーローが PIRATE のときだけ 1 軽減（`CurrentEffectAbilities.php:1042-1044`、適用と除去 `:1162-1166`）。Gravy は Pirate。
  - Ally: 防御中の Ally（攻撃対象の UID）が PIRATE なら 1（`CurrentEffectAbilities.php:1250-1252`）、`AllyDamagePrevention` でも PIRATE の Ally なら 1 軽減して消す（`AllyAbilities.php:288-296`）。
  - 次の 1 回で消える。軽減できないダメージでも効果は消える（`$preventable` / `$canBePrevented` が偽なら軽減量 0 で除去）。
  - ライフを「失う」（Loan Shark の 2 点）はダメージではないので軽減しない（推測: PLAYERLOSEHEALTH はダメージの経路を通らない）。
  - 複数使えば重なる（効果が複数、1 つずつ消える。推測）。
- **実機（t15）**: p1 の Saltwater Swell（3 点）→ p2 が `p2:24 sawbones`（自動で Instant）→ 解決 → 受けたのは 2 点（ログ「about to take 3 damage … took 2 damage」）。t22・t23: 自分の手番の Sawbones は `Instant,Attack` のボタン。

### 24. Scooba, Salty Sea Dog（黄、Action - Ally）

- Pirate Necromancer、コスト 0、ピッチ 2、力 4、体力 4、watery grave。攻撃だけ、コスト {r}{r}{r}（`SEAShared.php:74`）。起動できない条件はタップ済み。
- **攻撃時（プレイ時能力、`$from == "PLAY"` のとき）**（`SEAShared.php:455-468`）: MULTIZONEINDICES `THEIRDISCARD:pitch=2&MYDISCARD:pitch=2` → MAYCHOOSEMULTIZONE「Choose target yellow card」→ MZBOTTOM（持ち主のデッキの底）→ Gold → ログ「found some sunken treasure!」。
  候補が無ければ質問なし。候補はピッチ値 2（文面は「yellow」）。裏向きの墓地カードが候補に入るかは未確認（推測: `SearchInner` が裏向きを除くかを読んでいない）。
- 手札・墓地からのプレイ（Ally として場に出す）では何もしない（`$from == "PLAY"` は場からの起動のとき）。
- **実機（t17）**: p1 の墓地に Chum、p2 の墓地に Riggermortis → `p2:24 scooba` → 資源 3（2 枚ピッチ）→ 選択肢 `THEIRDISCARD-0,MYDISCARD-0` → `THEIRDISCARD-0` → p1 の墓地から Chum が消え、p2 に Gold、4 点。

### 25. Sunken Treasure（青、Block）

- Pirate、ピッチ 3、防 3。プレイできない（コストなし）。防御・ピッチ専用。
- **防御したとき**: 防御のときの誘発の一覧（`CombatChain.php:1036`）→ 層に `TRIGGER sunken_treasure_blue`。解決（`CardLogic.php:3764-3770`）:
  MULTIZONEINDICES `THEIRDISCARD&MYDISCARD`（両方の墓地全部）→ SETDQCONTEXT「Choose a card to turn face-down」→ MAYCHOOSEMULTIZONE → TURNDISCARDFACEDOWN → SUNKENTREASURE（`DecisionQueue/DecisionQueueEffects.php:1117-1124`: 黄なら Gold）。
  墓地が両方空なら質問なし（推測）。
- **相互作用**: 自分の墓地の watery grave カードを裏向きにすると Gravy で墓地からプレイできなくなる。相手の墓地の watery grave を裏向きにすれば相手の再利用を止められる（黄なので Gold も出る）。
  相手の手番に作る Gold なので、自分の Loan Shark / Hook の判定には数えない。
- **実機（t18）**: p1 の攻撃を Sunken Treasure で防御 → `until PROMPT` → 選択肢 `THEIRDISCARD-0,MYDISCARD-0`（Rabble, Chum）→ `MYDISCARD-0` → ログ「turned Chum … face-down」「found some sunken treasure!」、p2 に Gold。

### 26. Tip the Barkeep（青、Action）

- Pirate、コスト 0、ピッチ 3、防 3、go again。
- **解決**（`SEAShared.php:836-848`）: Goldkiss Rum（トークン）を作る。自分の Gold（`CountItem("gold", $currentPlayer, false)`）があれば YESNO「Would you like to give a Gold token to your opponent?」→
  YES: MULTIZONEINDICES `MYITEMS:type=T;cardID=gold` → CHOOSEMULTIZONE（同じ状態なら自動）→ 相手が支配を得る（0.3 (c)）→ GOESWHERE MYBOTDECK（このカードを自分のデッキの底へ）。
  NO / Gold なし: GOESWHERE DISCARD（墓地へ）。
- **相互作用**: Goldkiss Rum（8）。墓地へ行けば青なので Gravy のフラグ。底へ行けばフラグは立たない。渡した Gold は相手の作成カウント。
- **実機**: t9（Gold 2 枚 → YESNO → YES → 選択なしで p1 に Gold 1、Tip が p2 のデッキの底、Goldkiss Rum が場に）。t20（Gold なし → 質問なし、墓地へ）。

### 27. Fearless Confrontation（青、Generic Attack Action ／ インスタント）

- コスト 3、ピッチ 3、力 5、防 3。能力タイプ `I,AA`（`CardDictionary.php:1246`）。windup 型（`Constants.php:920-929`）。
- **インスタントとして使える条件**（`CoreLogic.php:2157-2169`、名前 `CardDictionary.php:1539-1553`）: 手札から、かつ（チェインに攻撃がある、または層のステップ、または解決ステップ）。層の一番下が自分自身でないこと。コストは 0（`CardDictionary.php:646-650`）。
- **攻撃として**: 手番の人で、チェインが空、層が 1 つ以下、AP > 0、攻撃できる。コスト 3。
- **選び方**（`Libraries/NetworkingLibraries.php:3575-3590`）: 名前が `Ability,Attack` の両方なら BUTTONINPUT「Choose to play the ability or attack」。片方だけなら自動。
  Ability を選ぶと**このカードを捨て**（DISCARDCARD、`AddGraveyard` → 青なので Gravy のフラグ）、層を能力に変える（`CONVERTLAYERTOABILITY`）。
- **解決**（`CardLogic.php:1904-1907`）: 解決ステップでなければ攻撃側（`$mainPlayer`）に効果 `fearless_confrontation_blue`: 力 -1（`MPGShared.php:26`、当たり判定 `:44` は常に真）、dominate を失う（`CombatChain.php:1475`）。
  解決ステップで使った場合は何もしない（推測: コメントは「前の攻撃を対象」だが処理なし）。
- **実機（t19）**: p1 の Saltwater Swell（3 点）のフェイズ D で `p2:27 fearless_confrontation_blue` → 自動で「Ability was chosen」、墓地へ、層 `ABILITY` → 受けたのは 2 点。攻撃としての使用は未確認（通常の攻撃カードと同じと推測）。

### 28. Loan Shark（黄、Action - Aura）

- Pirate、コスト 0、ピッチ 2、防 3、go again。
- **解決**（`SEAShared.php:355-357`）: Aura として場に出し、Gold 2 枚（作成カウント +2 → **出したターンは自分の終了フェイズの判定に当たらない**）。
- **終了フェイズ**（`AuraAbilities.php:1052-1056`）: 手番の人の Aura の終了時の処理で、`$CS_NumGoldCreated <= 0` なら層に誘発。解決（`CardLogic.php:3847-3857`）:
  先に Aura を破壊（墓地へ）→ MULTIZONEINDICES MYHAND → MAYCHOOSEMULTIZONE「Loan Shark: choose a card to discard (or pass and lose 2 health)」→ 選べば墓地へ（ADDDISCARD）→ 選ばなければ 2 ライフ失う（`OP PLAYERLOSEHEALTH`、ダメージではない）。
  手札 0 なら質問なしで 2 失う（推測: MULTIZONEINDICES が PASS → NOTEQUALPASS で続く）。
- **相互作用**: Gold の作成・奪取は 0.3 (c) の全経路が数える（Hook の命中で奪う、Chart の黄、Riches のピッチなど）。Sawbones では軽減できない。捨てた札が青なら Gravy のフラグ（終了フェイズなので実戦では無意味）。
- **実機**: t10b（Loan Shark → 自分の次の手番に何もせず終了 → 両者が ENDTURN をパス → Aura が墓地へ → 選択肢 = 手札 4 枚 → パス → life 40→38）。t10（Sunken Treasure を捨てる → ライフは減らない）。

### 29. Back Alley Breakline（青、Generic Attack Action）

- コスト 1、ピッチ 3、力 3、防 2。go again なし。クラス `Classes/CardObjects/OBKCards.php:915-921`（基底 `back_alley` `:854-895`）。
- 手札から攻撃するときは普通の攻撃。誘発の経路は 0.3 (d)。
- 誘発は「AP +1」だけで go again ではない。誘発の解決が攻撃のチェインリンクより先（層の上）なので、攻撃中に増えた AP もそのまま残る（t1・t4 でチェインリンク解決前に AP 1）。

### 30. Riches of Trōpal-Dhani（黄、Resource - Gem）

- Legendary、ピッチ 2。プレイできない。
- **ピッチしたとき**（`CoreLogic.php:4046-4056`）: 層に `TRIGGER riches_of_tropal_dhani_yellow`。解決（`CardLogic.php:3741-3743`）: `PutItemIntoPlayForPlayer("gold", $player)`（作成カウント +1）。
- 支払いのピッチ中に積まれ、プレイしたカードの層の上で先に解決する。
- **実機（t16）**: Riggermortis（コスト 1）を Riches でピッチ → 層 `TRIGGER(Riches), riggermortis` → 両者パスで Gold → さらに両者パスで Riggermortis が解決。

---

## 3. 相互作用の表

| 組み合わせ | Talishar の処理 | 根拠・確認 |
|---|---|---|
| 青が墓地に置かれる全経路 → Gravy の墓地プレイ | `AddGraveyard` を通るすべて（捨てる、MZADDZONE、デッキから墓地、解決後のカード自身、アーセナル破壊、Fearless の捨て） | `CardSetters.php:810-814`、t3・t22 |
| Watery grave の Ally が場で死ぬ | 層の WATERYGRAVE 誘発で墓地のカードを裏向き → 墓地からプレイ不可 | `CardSetters.php:876-878`、`CardLogic.php:3952-3958`、t26 |
| Compass の go again | そのターン墓地から 1 枚目の watery grave だけ。Compass のタップは無関係、壊れていたら無し | `CoreLogic.php:3289-3293`、t3 |
| Mage Master Boots / Goldkiss Rum と Ally | Ally（Action）にも go again が付く | t16・t20 |
| Boots と Compass が同時 | どちらか 1 つで go again（重ならない）。Boots の権利は消費される（推測） | `CoreLogic.php:3275-3293` |
| Goldkiss Rum と Gravy の能力 | どちらもヒーローのタップが必要 → 1 ターンにどちらか一方 | `CardDictionary.php:3152-3160`・`:3230-3232`、t9 |
| 相手の手番にヒーロー・Ally をタップ | 自分の手番の終わりまで戻らない → 自分の手番に使えない | `Libraries/NetworkingLibraries.php:2466-2486`、t15b |
| Back Alley の誘発 | Chart（ピッチ・墓地）、Saltwater Swell（ピッチ）、Call to the Grave、Jittery Bones（破壊）。Blood in the Water では無し | 0.3 (d)、t1・t2・t3・t4・t24 |
| Dead Threads | Ally サブタイプのカードが持ち主の墓地に置かれたら（捨て・破壊・デッキから） | `CardSetters.php:826-828`、t16 |
| Carrion Crown → Dead Threads | Crown のコストで捨てた Ally で Dead Threads が有効 | t16 |
| Avast Ye! / Hook の当たり方 | Avast: Pirate かつ Ally の攻撃。Hook: Pirate の攻撃（Ally 含む）。条件外の攻撃では消えずに残る | `SEAShared.php:184`、`SEACards.php:1262-1266`、t7・t20・t23 |
| Avast＋Hook が同じ攻撃で命中 | ORDERTRIGGERS（順番の選択）。既定は Hook が先 | t7 |
| Conqueror＋Hook | 命中誘発 2 つ → ORDERTRIGGERS（推測: 未確認だが 0.2 の規則どおり） | `GameLogic.php:3586-3606` |
| Prismatic と Ally | Ally は黄 → +2。色ごとに別々に消費 | t22・t23 |
| Sawbones の軽減 | ヒーローは Pirate のときだけ、Ally は Pirate の Ally。次の 1 回。ライフ喪失は対象外 | `CurrentEffectAbilities.php:1042-1044, 1250-1252`、t15 |
| Chum の強制 | 攻撃のプレイ前に効果が必要。必須対象 1 つなら選択なし | `NetworkingLibraries.php:3880-3905`、t12 |
| Anka の捨て | 相手の次の `Draw`（アクションフェイズ中）で 1 回。引けなかったら無し。終了時のドローでは無し | `CoreLogic.php:4188-4199`、t13 |
| Loan Shark と Gold | 今ターンの作成・奪取が 0 のときだけ誘発。出したターンは自分の 2 枚で回避。相手から渡された Gold も「奪った」扱い | `AuraAbilities.php:1052-1056`、`ItemAbilities.php:292-300` |
| Tip the Barkeep で Gold を渡す | 相手の作成カウントが増える。Tip はデッキの底（Gravy のフラグは立たない） | `SEAShared.php:836-848`、t9 |
| High Tide | ピッチゾーンのピッチ 3 が 2 枚以上。Chart・Saltwater Swell のピッチも数える | `SEAShared.php:1297-1300`、t6 |
| Sunken Treasure と watery grave | 墓地の watery grave を裏向きにできる（自分のも相手のも） | `CardLogic.php:3764-3770`、t18 |
| Fearless Confrontation の捨て | 青なので Gravy のフラグ（相手の手番では Ally をプレイできないので実戦では無意味） | t19 |

---

## 4. 未確認・推測の一覧

1. Gravy の解決で引けず手札 0 のとき捨てない（FINDINDICES が空）— 推測。
2. Back Alley の AP +1 が自分の手番でないときも足されるか（相手の手番に Chart は撃てないので、プールでは Blood in the Water 以外に経路なし → 実質起きない）— 推測。
3. `$CS_NumGoldCreated` などのクラス状態がターンの切り替わりで両者とも 0 に戻る位置 — 推測（B1 の範囲）。
4. Hook の `UndestroyHook` が実質何もしないこと（状態 1 になる経路がプールに無い）— 推測。
5. Avast Ye! を 2 枚使ったとき同じ攻撃に 2 つ付くか、誘発 2 つの順番を聞かないか — 未確認。
6. Blood in the Water で手札 0・デッキ 0 のとき `MYDECK-0` を選んだ場合 — 未確認。
7. Conqueror の High Tide を攻撃後のピッチで満たした場合 — 未確認（計算のたびに判定するので効くと推測）。
8. Golden Tipple / Scooba の候補が「ピッチ 2」であること（色ではない）。プールでは同じだが、Riches（黄・ピッチ 2）は手札にあれば Golden Tipple の候補に入る — コードの読み。
9. Scooba / Sunken Treasure の候補に裏向きの墓地カードが入るか — 未確認。
10. Sawbones の効果を 2 回使ったときに 2 点軽減するか、ライフ喪失を軽減しないこと — 推測。
11. Loan Shark で手札 0 のとき質問なしで 2 失う — 推測（コードの読み）。
12. Sunken Treasure で両方の墓地が空なら質問なし — 推測。
13. Fearless Confrontation を攻撃として使う場合、解決ステップでインスタントとして使った場合 — 未確認。
14. Portside で手札 0 のとき捨てずに引く — 推測。
15. Prismatic の `IsLayerContinuousBuff` の意味（攻撃が層にある間から力に乗るか）— 推測。
16. Mage Master Boots の権利が Compass の go again と重なったときも消費されるか — 推測（`ResolveGoAgain` の順で Boots が先に消費される）。

---

## 5. 次の候補（v1.1、一覧だけ）

| カード | 実装の難しさ（推測を含む） |
|---|---|
| Loot the Hold | 低: Avast Ye! と同じ「Pirate の Ally の攻撃」への継続効果＋命中誘発（`AGBShared.php:31`、`CardLogic.php:1549-1556`）。新しい仕組みは不要 |
| Eye of Ophidia | 中: ピッチ時の誘発（Riches と同じ入口）だが、デッキの上を見て並べる Opt（mode 8/9 / OPT の入力）が新しい判断点 |
| Wailer Humperdinck | 中: 攻撃コスト 6 の Ally（`SEAShared.php:24,66`）。固有の能力（`AllyAbilities.php:593`）を読む必要あり |
| Swiftwater Sloop | 低: High Tide の go again（`CoreLogic.php:2555-2558`）。他の効果はクラス `SEACards.php` を要確認 |
| Oysten, Heart of Gold | 中: Gold に関わる Ally（`AGBShared.php:8`、`CardLogic.php`）。Gold の経路が増える |
| Swabbie | 低: 攻撃コスト 2 の Ally（`SEAShared.php:26,68`）。固有部分は `AllyAbilities.php:589` を要確認 |
| Fiddler's Green | 低〜中: 墓地に置かれたとき等の誘発でライフ回復（`CardLogic.php` の 3/2/1 回復、`CardSetters.php` に入口）。新しい「墓地に入ったとき」の誘発の入口が要る |
| Last Ditch Effort | 低〜中: Generic（`WTRShared.php`）。プレイ条件の確認が要る（未読） |
| Sink Below | 中: 防御リアクション。手札をデッキの底に置いて引く（HANDBOTTOM 系の判断点が新規、未読） |
| Crown of Providence | 中: 頭装備（`CombatChain.php:969`、`CardLogic.php:2603`）。防御時の誘発（未読） |
| Quickdodge Flexors | 低: 腕装備のインスタント。ヒーローが攻撃対象のときだけ（`CardDictionary.php:3149-3151`） |
| Circlet of Eternal End | 不明: クラス `IARCards.php` を要確認（未読） |
| Scuttle Toes | 不明: クラス `PENCards.php` を要確認（未読） |

---

## 6. 実機確認の再現方法（メモ）

- 確認は B2 のスクラッチ（`/tmp/agentB2/`、リポジトリ外・揮発）の小さなドライバで行った: `make_scenario.py` の `scenario()` で seed 3 の局面を作り、hand / deck / grave / allies / arsenal を上書きして `runner.php --serve` を起動し、
  1 入力ずつ送って Snapshot の差分（フェイズ、current、AP、選択肢と `option_cards`、層、チェイン、各ゾーン、`char`、`ally_state`）とログを並べる。`{"pass":n}` は「その時点の current でパス」を n 回。
- 上の t1〜t26 は、各節の「実機」に書いた入力列そのもの（例 t3: p2 の手札 Call to the Grave / Sunken Treasure / Saltwater Swell、墓地 Riggermortis / Scooba、デッキ Back Alley ほか → `p2:27 call_to_the_grave_blue`、パス 2 回、`p2:11 0`、`p2:36 riggermortis_yellow`、`p2:27 sunken_treasure_blue`（ピッチ）…）。
- 注意: Talishar は優先権を自動でパスすることがある（ログ「auto-passed」、インスタントで使える物が無いとき）。固定の入力列は手番の人がずれるので、`current` を見てパスすること（B1）。
