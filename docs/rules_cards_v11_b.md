# rules_cards_v11_b.md — v1.1 の Ally 6 種・装備 9 種・色違い 8 種の Talishar での処理

担当 S2。対象は `data/pool_v11.txt` のうち Ally（Oysten、Wailer Humperdinck、Swabbie、Chowder、Moray le Fay、Limpit）、
装備（Crown of Providence、Quickdodge Flexors、Circlet of Eternal End、Scuttle Toes、Base of the Mountain、Nullrune Hood、Balance of Justice、
Tricorn of Saltwater Death、Crown of Dominion）、v1 のカードの色違い（Saltwater Swell・Jittery Bones・Golden Tipple・Back Alley Breakline の赤・黄）。
残りの v1.1 のカードは S1 の `docs/rules_cards_v11_a.md`。

- 正は Talishar（`/tmp/Talishar`、commit b34ad12b）のコードと実機の挙動。根拠は `ファイル:行`（その版、リポジトリのルートからの相対パス）。
- 書き方は v1 の `docs/rules_cards.md` に合わせる（入力の番号・省略規則・watery grave・Gold・Back Alley の経路などの共通の前提はその 0 章。ここでは繰り返さない）。
  対局の骨組みは `docs/rules_core.md`、判断点と入力の語彙は `docs/TALISHAR_PROTOCOL.md`。
- 「実機」は `tools/talishar/record.py` の `Talishar` クラス（`runner.php --serve`）で確かめたこと。局面は `make_scenario.py` の seed 3 のシナリオ
  （デッキ `data/decks/gravy_best_1207.json`）の hand / deck / allies / arsenal / equip / life を書き換えて作った。入力は正規化入力（`{"t":"ally",...}` など）で書く。
  「パス」は優先権のパス（mode 99）。「両者パス」は層 1 つにつき 2 回のパス。入力列の全体は末尾の 7 章。
- 「推測」と書いたものは実機で確かめていない、または読みが不確かなもの。6 章にまとめた。

---

## 0. このファイルで新しく出てくる共通の仕組み

### 0.1 Ally の +1 力カウンター（Moray le Fay）

- Ally の配列の piece 9 が力カウンター（`Classes/Allies.php:100-107`、`AllyCard::PowerCounters` / `AddPowerCounters`）。Moray の Instant で +1 される。
- 攻撃力の計算で、攻撃しているのが Ally なら、その Ally の力カウンターを足す（`CoreLogic.php:106-114`。`AttackUniqueID` でその Ally を探す）。
  ターンをまたいで残る（Ally が場を離れるまで）。相手の Ally にも置ける。
- **runner の Snapshot の `ally_state`（`[id, status, life, tapped]`）には出ない**。`x.p1/p2.allies` の各行の添字 9 にある（記録ツール・照合への注意、5 章）。
- 実機（t16）: Moray の Instant で Limpit（力 2）にカウンター → Limpit の攻撃で相手に 3 点（`x.allies` の Limpit の piece 9 = 1、piece 10（相手に与えたダメージ）= 3）。

### 0.2 ライフ回復（Chowder）

- `GainHealth(1, $player)`（`CardDictionaries/HighSeas/SEAShared.php:447-450`）。上限なし。ログ「💚 Player N gained 1 life」。クラス状態 `HealthGained` が増える（実機 t2・t3）。
- v1 のエンジンにはライフ回復が無い（Loan Shark の「失う」だけ）。

### 0.3 Ally の「死亡時」誘発と WATERYGRAVE の順番（Oysten）

- `DestroyAlly`（`AllyAbilities.php:87-107`）は、`skipDestroy` が偽なら**先に** `AllyDestroyedAbility`（`:195-217`）を呼び、そのあと `AllyAddGraveyard` → `AddGraveyard` で
  WATERYGRAVE の誘発（`CardSetters.php:876-878`）を積む。どちらも同じプレイヤー（Ally の持ち主）の誘発で ID が違うので、**ORDERTRIGGERS で順番を聞く**（v1 の 0.2 の規則どおり）。
  - 選択肢の文字列: `oysten_heart_of_gold_yellow|2;TRIGGER;<uid>|-,WATERYGRAVE|2;TRIGGER;<uid>|-`。正規化入力は `{"t":"order","cards":["oysten_heart_of_gold_yellow","WATERYGRAVE"]}` とその逆の 2 つ。
  - パス（既定の順）では **WATERYGRAVE が先に解決**（墓地の Oysten が裏向き）し、次に Oysten の誘発で Gold（実機 t3: 1 つ目の誘発の解決では変化なし、2 つ目で `items: ["gold"]`、最後に墓地の Oysten が `DOWN`）。
  - 順番はどちらでも最終状態は同じ（Gold 1 枚、Oysten は裏向き）。ただし間の優先権で状態が違う（Gold が先にあれば Gravy の能力を起動できる）ので、エンジンは順番の入力を Talishar と同じに作る。
- **どの経路で死んでも**誘発する: 戦闘ダメージ（Ally が攻撃対象）、Scuttle Toes の手番の終わりの破壊、Ally へのダメージ全般。
  `DestroyAlly(..., skipDestroy:true)` の経路（Polly Cranka の自壊など）では誘発しないが、プールにその経路は無い（推測: プールの Ally 破壊はすべて `skipDestroy:false`）。

### 0.4 キャラクターの「破壊の印」（Quickdodge Flexors）

- キャラクターの配列の piece 7（`Constants.php:50`「Flagged for destruction」）。`FinalizeTurn`（手番の終わり。ARS と PDECK の後、次のターンの開始の前）で
  **両者の**キャラクターを見て、piece 7 が 1 のものを破壊する（`Libraries/NetworkingLibraries.php:2508-2526`。ループの添字 `$i` は index+1 なので `$i + 6` が piece 7）。
- Flexors がブロックに加わったとき（B で普通にブロック、または DR として起動）に印が付く（0.5 と 2 章）。実機 t7・t17。

### 0.5 「追放」ゾーンと「追放から防御に加える」（Base of the Mountain）

- 手札のアクションカード（`type=AA` と `type=A`。**Ally カードも type A なので含む**）を追放（`MZBANISH`、mod `MOUNTAIN`）し、そのあと `MOUNTAINBASE` で
  mod が `MOUNTAIN` の追放カードを全部、チェインに防御カードとして加える（`DecisionQueue/DecisionQueueEffects.php:1252-1272`。`AddCombatChain(..., "BANISH", defending:true)` と `OnBlockResolveEffects`）。
  加えられたものは追放から除かれる。`CanBlock` が偽なら追放に残る（mod は `-` に戻る）。Gravy ミラーでは `CanBlock` が偽になる条件（dominate、overpower など）が無いので、全部加わる（推測: プールに dominate / overpower を与えるカードが無いことはコードの範囲で確認、実機では偽の場合を作れなかった）。
- **Ally カードも防御に加わる**（防御値 -1 → 0 として数える。実機 t6: Riggermortis を加えて防御 0）。v1 の「Ally のカードはブロックできない」（`rules_core.md` 6.2）の例外。
- チェインが閉じると、加えたカードは墓地へ（青なら Gravy のフラグが立つ。実機 t6: Saltwater Swell が墓地に入り `gravy_bones_shipwrecked_looter` の効果が付いた。Ally のカードが墓地へ入るので `NumAllyPutInGraveyard` も増える（推測: t6 では class_state を見ていない））。
- クラス状態: `CardsBanished`、`Num6PowBan`（力 6 以上を追放）、`Num6PowPutIntoBanish`、`NumBlueDefended`（実機 t5）。

### 0.6 手番の終わり（FinalizeTurn）に出た誘発は次のターンの開始で解決する（Scuttle Toes → Oysten）

- Scuttle Toes の Ally の破壊は `CurrentEffectEndTurnAbilities`（`FinalizeTurn` の先頭、`Libraries/NetworkingLibraries.php:2499`）で行われる。
  そこで死んだ Ally の誘発（Oysten・WATERYGRAVE）は層に積まれたまま次のターンに入り、**次のターンの手番（相手）の STARTTURN の層の下**に残る。
- 実機 t8（p2 の手番に Scuttle Toes で Oysten を選ぶ → 手番の終わり）: p1 のターン 1 の頭で ORDERTRIGGERS（p2 に。層 `STARTTURN, PRETRIGGER, PRETRIGGER`）→ パス →
  層 `STARTTURN, TRIGGER, TRIGGER` → 両者パスで STARTTURN → 両者パス×2 で 2 つの誘発 → p1 の `M`。p2 に Gold、Oysten は裏向き。
  このとき作った Gold は **p1 の手番中の p2 の `NumGoldCreated`**（p2 の次の手番の Loan Shark / Hook の判定には数えない）。

---

## 1. 一覧表

| # | カード | タイプ | コスト | 要約（Talishar の処理） | 判断点（プロンプト） | エンジンに新しい仕組みが要るか |
|---|---|---|---|---|---|---|
| 1 | Oysten, Heart of Gold（黄） | A - Ally（体力 1、力 3、WG） | 0 | 攻撃 0（{t} だけ）。死んだら誘発で Gold | 死んだとき ORDERTRIGGERS（WATERYGRAVE と） | **要**: Ally の死亡時誘発（0.3） |
| 2 | Wailer Humperdinck（黄） | A - Ally（体力 7、力 11、WG） | 6 | 攻撃 {r}×6 | なし | 不要（攻撃コスト 6 の Ally） |
| 3 | Swabbie（黄） | A - Ally（体力 3、力 7、WG） | 3 | 攻撃 {r}{r} | なし | 不要 |
| 4 | Chowder, Hearty Cook（黄） | A - Ally（体力 3、力 3、WG） | 3 | 攻撃 0。Instant {t}: 1 ライフ回復 | 自分の手番は BUTTONINPUT `Instant,Attack` | **要**: ライフ回復（0.2） |
| 5 | Moray le Fay（黄） | A - Ally（体力 3、力 0、WG） | 0 | 攻撃 0。Instant {r}{t}: 対象の Ally（自分・相手）に +1 力カウンター | BUTTONINPUT（自分の手番）→ P → CHOOSEMULTIZONE（Ally が 1 体なら自動） | **要**: Ally の力カウンター（0.1）、相手の Ally を選ぶ |
| 6 | Limpit, Hop-a-long（黄） | A - Ally（体力 1、力 2、WG） | 0 | 攻撃 {r}、攻撃に go again | なし | 不要（Ally の攻撃に go again） |
| 7 | Crown of Providence | 装備・頭（防 2、Blade Break） | — | 防御したら誘発: 手札かアーセナルを 1 枚デッキの底へ（任意）→ 1 枚引く | MAYCHOOSEMULTIZONE（`MYHAND-i`・`MYARS-i`） | **要**: アーセナルを触る、デッキの底へ置く（非公開） |
| 8 | Quickdodge Flexors | 装備・脚（防 0） | DR {r} | DR 起動: 今のリンクに防御として加わる、防 2。防御したターンの終わりに破壊 | なし（P だけ） | **要**: 起動して防御に加わる装備、破壊の印（0.4） |
| 9 | Circlet of Eternal End | 装備・頭（防 2、Blade Break） | — | 防御したら誘発: 攻撃側の追放のカードを裏向きに（任意） | 追放が空なら無し（ミラーではほぼ常に無し） | 不要（層だけ。追放を見る） |
| 10 | Scuttle Toes | 装備・脚（防 0、Necromancer、Arcane Barrier 1） | I {r}{r} | 自分を破壊: 自分の Ally 1 体をアンタップ、その Ally は手番の終わりに破壊 | CHOOSEMULTIZONE（自分の Ally。1 体なら自動） | **要**: Ally のアンタップ、手番の終わりの Ally 破壊（0.6） |
| 11 | Base of the Mountain | 装備・脚（防 \*、Blade Break） | — | 防御したら誘発: 手札のアクションを好きな数だけ追放 → 防御に加える。防御値 = このリンクで防御しているアクションの数 | MAYCHOOSEMULTIZONE を繰り返す | **要**: 追放、追放から防御に加える、可変の防御値（0.5） |
| 12 | Nullrune Hood | 装備・頭（防 0、Arcane Barrier 1） | — | Arcane Barrier だけ（ミラーでは意味なし） | なし | 不要（防 0 のブロック） |
| 13 | Balance of Justice | 装備・頭（防 2、Guardwell） | I 0 | 自分を破壊: 1 枚引く。相手が今ターン 2 枚以上引いたときだけ | なし | **要**: 相手の今ターンのドロー数、Guardwell |
| 14 | Tricorn of Saltwater Death | 装備・頭（防 1、Blade Break） | — | 防御したら誘発: 手札の watery grave を捨ててよい → 1 枚引く | MAYCHOOSEMULTIZONE（WG が無ければ無し） | 不要（既存の部品） |
| 15 | Crown of Dominion | 装備・頭（防御不可） | — | ゲーム開始時に Gold 1 枚。ヒーローは Royal | なし | 開始時の Gold だけ（作成カウントは増えない） |
| 16-17 | Saltwater Swell（赤・黄） | AA（力 3/2、防 3、go again） | 1 | 青と同じ処理。上が青ならピッチ | なし | 不要（スタッツだけ） |
| 18-19 | Jittery Bones（赤・黄） | AA（力 4/3、防 3） | 0 | 青と同じ | MAYCHOOSEMULTIZONE | 不要 |
| 20-21 | Golden Tipple（赤・黄） | AA（力 3/2、防 2、go again） | 1 | 青と同じ。**CC では Talishar の使用禁止カード**（3 章） | MAYCHOOSEMULTIZONE | 不要 |
| 22-23 | Back Alley Breakline（赤・黄） | AA（Generic、力 5/4、防 2） | 1 | 青と同じ誘発。ただし色のせいで Chart / Saltwater Swell のピッチ経路は起こらない | なし | 不要 |

スタッツは `php tools/talishar/dump_cards.php /tmp/Talishar` の値（`Generated*`）。Ally の 6 種はすべて Pirate Necromancer、黄（ピッチ 2）、watery grave、防御値 -1（ブロックできない）。
装備の `cost` は -1（コストの概念なし。能力のコストは各節）。Crown of Dominion は防御値 -1（ブロックの候補に出ない。実機 t10）。

---

## 2. カードごと

### 2.1 Ally の共通（v1 の Ally との違いだけ）

- 手札・墓地からのプレイ（Action として場に出す）、場からの起動（mode 24）、攻撃の流れ、タップ、Ally 一般は v1 と同じ（`rules_cards.md` 0.3 (g)、`rules_core.md` 7 章）。
- 起動コストのタップ: 6 種とも `AllyPayAdditionalCosts` の一覧にある（`AllyAbilities.php:579-603`。タップして状態を 2 に戻す）。
- 攻撃だけの Ally（Oysten・Wailer・Swabbie・Limpit）の起動できない条件はタップ済みだけ（`CardDictionary.php:3186-3197`、`IsPlayRestricted`）。AP が要る（攻撃は AA なので手番・M・AP≥1）。
  攻撃の能力タイプは場では `AA`（`SEAShared.php:24,26,27`、Oysten は `CardDictionaries/ArmoryDecks/AGBShared.php:8`）。
- 2 能力の Ally（Chowder・Moray）は Sawbones と同じ組（`CardDictionary.php:1259,1262` の `I,AA`、名前 `:1501-1514`、可否 `:1917-1922`）:
  タップしていなければ、手番・AP>0・攻撃できるなら起動でき、そうでなくても `CanPlayInstant`（優先権があってインスタントを出せる場面）なら起動できる。
  名前は `Instant`（常に。`$instantRestricted` が偽なら）と `Attack`（`CanAttack` なら）。両方なら BUTTONINPUT「Choose which ability to activate」`Instant,Attack`、片方なら自動（ログ「Instant was chosen.」）。
- `GoesOnCombatChain`（`CardDictionary.php:3361-3366`）: Chowder は解決した能力が AA のときだけチェインに載る。Moray はこの一覧に無いが、AA の能力は一般の規則（`:3396`）でチェインに載る（実機で Moray の攻撃は未確認。推測）。
- 相手の Ally を対象にとる効果（Moray）以外は、v1 の Ally と同じく Avast Ye!・Loot the Hold（Pirate の Ally の攻撃）、Sawbones（Pirate の Ally の軽減）、Prismatic（黄なので +2）、
  Mage Master Boots・Goldkiss Rum（Ally の解決に go again）、Compass（墓地からの 1 枚目に go again）、Carrion Crown（Ally を捨てる）、Anka / Chum / Tricorn のコスト（watery grave を捨てる）、
  Golden Tipple（ピッチ 2 を捨てる → 引く＋Gold）、Chart / Portside / Sunken Treasure / Scooba（黄 → Gold）の対象になる。

### 2.2 Oysten, Heart of Gold（黄、Action - Ally）

- コスト 0、ピッチ 2、力 3、体力 1、watery grave。Pirate Necromancer。
- **攻撃**: 能力タイプ（場）`AA`（`AGBShared.php:8`）、攻撃コスト 0（`AGBAbilityCost` に無い、`AGBShared.php:38-45`）、go again なし。起動は {t} だけ。
- **死んだとき**（`AllyAbilities.php:211-213`）: 層に `TRIGGER`（プレイヤー = Ally の持ち主、パラメータ = `oysten_heart_of_gold_yellow`、元の uid = Ally の uid）を積む。
  解決（`CardLogic.php:3975-3977`）: `PutItemIntoPlayForPlayer("gold", $player, ...)`。`mainPhase` は既定値なので `$CS_NumGoldCreated` が増える（実機 t3: 相手の手番に死んでも、持ち主の `NumGoldCreated` = 1）。
  ORDERTRIGGERS と順番は 0.3。手番の終わりに死ぬ場合は 0.6。
- **相互作用**:
  - Gold は持ち主に。相手の手番に死ぬことが多い（相手の攻撃の対象）ので、その Gold は自分の手番の Loan Shark / Hook の判定には数えない（クラス状態はターンの頭で戻る。t15 で確認）。
  - Watery Grave で裏向きになるので、戦闘で死んだ Oysten は墓地から出し直せない。手札から捨てた Oysten（表向き）は Gravy で墓地から出せる（v1 の 0.3 (a)）。
  - Scuttle Toes でアンタップした Oysten は手番の終わりに死ぬ → 次のターンの頭に Gold（0.6）。
- **実機**: t14（`{"t":"ally","slot":1,"card":"oysten_heart_of_gold_yellow"}` → 相手に Ally がいないので対象は自動 → コスト 0 で即座に層、AP 1→0 → 3 点）。
  t3（p1 の Wailer の攻撃を Oysten に → 11 点で死亡 → p2 に ORDERTRIGGERS → パス → WATERYGRAVE、次に Gold）。t8（Scuttle Toes → 次のターンの頭で同じ ORDERTRIGGERS）。

### 2.3 Wailer Humperdinck（黄、Action - Ally）

- コスト 6、ピッチ 2、力 11、体力 7、watery grave。攻撃コスト 6（`SEAShared.php:66`）、能力タイプ `AA`（`:24`）。go again なし。固有の処理なし（`AllyAbilities.php:593` はタップの一覧）。
- 払えないとき（手札のピッチの合計＋浮いている資源 < 6）は Talishar は起動を受け付けて `P` で詰む → 合法手の一覧から除く（`TALISHAR_PROTOCOL.md` §5.2）。
- 体力 7 なので、相手の Ally の攻撃（最大 11）以外ではほぼ死なない。Give No Quarter（S1）でプレイのコストが下がる。
- **実機**: t3（`{"t":"ally",...wailer}` → 対象の選択 `THEIRCHAR-0,THEIRALLY-0,THEIRALLY-15` → Oysten → P で青 2 枚（資源 6）→ 層 → A → D → 11 点で Oysten が死亡）。

### 2.4 Swabbie（黄、Action - Ally）

- コスト 3、ピッチ 2、力 7、体力 3、watery grave。攻撃コスト 2（`SEAShared.php:68`）、能力タイプ `AA`（`:26`）。固有の処理なし。
- **実機**: t19（`{"t":"ally","slot":0,"card":"swabbie_yellow"}` → 相手に Ally がいないので対象は自動 → P（必要 2、`x.resources` = `[0,2]`）→ 黄 1 枚をピッチ → 両者パス → 7 点、AP 1→0）。t1 で legal に出ることも確認。

### 2.5 Chowder, Hearty Cook（黄、Action - Ally）

- コスト 3、ピッチ 2、力 3、体力 3、watery grave。攻撃コスト 0（`SEAAbilityCost` に無い）。
- **Instant**: 能力タイプ `I`（`SEAShared.php:21`）、コスト 0、追加コストなし（タップだけ）。手札に何も要らない（Sawbones と同じ）。
- **解決**（`SEAShared.php:447-450`）: 解決した能力が `I` なら、起動したプレイヤー（`$currentPlayer`）が 1 ライフ回復。
- **使い方**: 相手の手番に Instant として使える（v1 の Sawbones と同じ）。タップは自分の手番の終わりにしか戻らないので、相手の手番に使うと自分の次の手番に攻撃できない（v1 の 0.3 (g)）。
- **実機**: t2（自分の手番に `{"t":"ally","slot":1,...chowder}` → BUTTONINPUT `Instant,Attack` → `Instant` → 層 → 両者パス → life 30→31、`HealthGained`）。
  t3（相手の手番、Wailer の攻撃の層の上で `{"t":"ally",...chowder}` → 自動で Instant → 両者パス → 31）。

### 2.6 Moray le Fay（黄、Action - Ally）

- コスト 0、ピッチ 2、力 0、体力 3、watery grave。攻撃コスト 0。
- **Instant**: 能力タイプ `I`（`SEAShared.php:18`）、**コスト {r}**（`SEAShared.php:77`。解決する能力が `I` のとき 1、`AA` のとき 0）。
- **手順**（実機 t2・t13 で確認した順。コードは `Libraries/NetworkingLibraries.php:3963-3971` の追加コスト）:
  1. `{"t":"ally",...moray}` → 自分の手番で攻撃もできるなら BUTTONINPUT `Instant,Attack`。それ以外は自動で Instant。
  2. **P（{r} のピッチ）**。
  3. 支払いの後に CHOOSEMULTIZONE「Choose an ally to receive Moray le Fay's blessing」。選択肢は `MYALLY&THEIRALLY`（**自分と相手の全部の Ally。タップ済み・Moray 自身を含む**。添字は Ally の配列の位置 `MYALLY-0,MYALLY-15,...`）。
     必須の選択なので、Ally が Moray だけなら自動で Moray（実機 t13）。ログ「Player N's X was targeted」。層の対象（`SETLAYERTARGET`）に `MYALLY-uid` / `THEIRALLY-uid` を入れる。
  4. 層が両者パスで解決（`SEAShared.php:468-478`）: 対象のプレイヤー（`MYALLY` なら起動者、`THEIRALLY` なら相手）の Ally を uid で探して力カウンター +1（0.1）。
     対象が場を離れていたら何もしない（`FindCardUID` が -1 → 空の AllyCard → `AddPowerCounters` は何もしない。`Classes/Allies.php:104-107`、`Classes/ZoneObjects.php:19-21`）。
- **相互作用**: カウンターは Ally の攻撃力に足される（0.1）。相手の Ally を強くするだけなので実戦では自分の Ally に置く。Wailer（力 11）にも置ける。
  Moray 自身の攻撃は力 0（カウンターがあればその分）。
- **実機**: t2（自分の手番、BUTTONINPUT → Instant → P → Sunken Treasure をピッチ → 選択肢 4 つ（自分 3、相手の Wailer）→ 相手の Wailer → 解決で p1 の Wailer の piece 9 = 1）。
  t13（相手の手番、自動で Instant → P → 自動で自分 → piece 9 = 1）。t16（自分の Limpit に置いて Limpit の攻撃が 3 点）。

### 2.7 Limpit, Hop-a-long（黄、Action - Ally）

- コスト 0、ピッチ 2、力 2、体力 1、watery grave。攻撃コスト 1（`SEAShared.php:69`）、能力タイプ `AA`（`:27`）。
- **go again**: 攻撃の能力に go again（`SEAShared.php:89` `SEAAbilityHasGoAgain`、`CardDictionary.php:1137` `HasGoAgain` で `$from == "ATTACK"` のときだけ真）。
  **手札・墓地から Ally として場に出すときは go again なし**（実機 t18: 手札から出して AP 0 のまま）。
- **実機**: t1（`{"t":"ally",...limpit}` → 対象の選択 → P で青 1 枚 → 両者パス → 2 点 → チェインが閉じた後 AP 0→1）。t8・t16 も同じ。

### 2.8 Crown of Providence（装備・頭）

- Generic、防 2、Blade Break。起動能力なし。
- **防御したとき**: `OnBlockResolveEffects` の一覧（`CombatChain.php:969`）→ `AddLayer("TRIGGER", 防御側, crown_of_providence, チェインの添字)`（一覧の末尾 `:1060`）。B でパスして確定したとき、DEFENDSTEP の上に積まれる。
- **解決**（`CardLogic.php:2603-2606` → `BottomDeckMultizone`、`CardLogic.php:66-74`）: MULTIZONEINDICES `MYHAND&MYARS` → SETDQCONTEXT「Choose a card to sink (or Pass)」→
  **MAYCHOOSEMULTIZONE**（手札全部とアーセナル。選択肢 1 つでも聞く）→ 選んだら MZREMOVE → ADDBOTDECK（デッキの底へ）→ DRAW（1 枚引く）。パスなら何もしない（DRAW も前の結果に依存して飛ぶ）。
  手札もアーセナルも空なら質問なし（推測: MULTIZONEINDICES が空 → 依存するステップが全部飛ぶ）。
- **公開か**: ログは「⤵️ A card was put on the bottom of the deck.」だけで**カード名は出ない**（非公開）。引いたカードも非公開。
- **相互作用**: アーセナルのカード（裏向きが普通）をデッキの底へ動かせる唯一のカード（v1.1 のこの担当分で）。Conqueror の命中（アーセナル破壊）への備えにもなる。
  アーセナルの向きは見ない（`MYARS` の全部）。デッキの底へ行ったカードは墓地を通らないので Gravy のフラグ・Ally カウントは立たない。
- **実機**: t4（p1 の Saltwater Swell の攻撃に `{"t":"block","from":"char","card":"crown_of_providence"}` → パス → 層 `TRIGGER, DEFENDSTEP`、手番 p1 から優先権 →
  両者パス → MAYCHOOSEMULTIZONE `MYHAND-0..3,MYARS-0` → `{"t":"choose","zone":"myarsenal","card":"chum_friendly_first_mate_yellow"}` → Chum がデッキの底、1 枚引く、フェイズ A）。

### 2.9 Quickdodge Flexors（装備・脚）

- Generic、防 0（生の値）。使用回数は無制限扱い（`CardDictionary.php:3782`）、宝石は既定 2（常にオン）。
- **能力**: タイプ `DR`（`CardDictionaries/Hunted/HNTShared.php:28`）、コスト 1（`:53`）。起動できない条件: 攻撃の対象がヒーローでない（`CardDictionary.php:3149-3151`、`IsPlayRestricted`）。
  DR なので D の優先権（とその上の層）で起動できる（実機 t7: D の legal に出る）。
- **解決**: `GoesOnCombatChain` が真（`CardDictionary.php:3369-3377`: 装備のブロックが許され、`CanBlock`、まだチェインに Flexors が無い）なら、チェインに防御カードとして加わり
  （`Libraries/NetworkingLibraries.php:4805-4812`）、`OnBlockEffects` と `OnBlockResolveEffects` が呼ばれる（`:4991-4996`）。加われなかったらログ「could not be added as a defending chain link!」（`:5013-5016`）。
  解決時の能力（`HNTShared.php:653-688`）: チェインに Flexors があれば、過去のリンクの Flexors の防御を 0 にし、効果 `quickdodge_flexors` が無ければ足して `CHARFLAGDESTROY`（piece 7 = 1）、piece 6（チェイン上）= 1。
  **防御値**: 効果 `quickdodge_flexors` がある間、チェイン上の Flexors の防御は 2（`CardLogic.php:4614`）。効果はチェインから外れるとき消える（`CurrentEffectAbilities.php:661`）。
- **B で普通にブロックした場合**: 防 0 でブロックでき、DEFENDSTEP の `OnBlockResolveEffects` で piece 7 = 1（`CombatChain.php:1124-1129`）。その後 D で**さらに起動できる**（すでにチェインにあるので加わり直さず、効果だけ付いて防 2）。
- **破壊**: 印（piece 7）が付いたら、その手番の `FinalizeTurn` で破壊（0.4。防御側でも破壊される）。実機 t7（DR として起動 → 次のターンの頭で墓地）、t17（B でブロックしただけ → 同じく破壊）。
  文面の「防御したターンの終了フェイズの開始時」ではなく、手番の終わり（ARS・PDECK の後）。
- **注意**: 起動の層が積まれている間も、legal に Flexors がもう一度出る（実機 t7: ピッチの後の INSTANT で `{"t":"ability",...quickdodge_flexors}` が出た）。
  2 回目に何が起こるかは未確認（推測: 2 回目の解決ではすでにチェインにあるので加わらず、効果も重複しない → {r} を払うだけ）。
- **実機**: t7（Wailer 11 点の攻撃 → D で `{"t":"ability","zone":"char","card":"quickdodge_flexors"}` → P → ピッチ → 両者パス → チェインに Flexors、効果 `quickdodge_flexors` → 9 点（防 2））。
  B でブロックしてから D で起動しても 9 点（t7 block）。

### 2.10 Circlet of Eternal End（装備・頭）

- Generic、防 2、Blade Break。文面は `card_texts_v11_raw.txt` に無い。クラス `Classes/CardObjects/IARCards.php:1508-1537`。
- **防御したとき**（`OnBlockResolveEffects`、`:1518-1520`）: 層に `TRIGGER circlet_of_eternal_end`。
- **解決**（`:1522-1536`）: `THEIRBANISH`（攻撃側の追放）を探し、MAYCHOOSEMULTIZONE「Turn a card in the attacker's banish face down」→ 選んだカードを裏向き（mod `DOWN`）。
  追放が空なら質問なし（`subsequent:0` の `MultiZoneIndices` が空 → `ChooseMultiZone` が飛ぶ）。
- Gravy ミラーでは攻撃側の追放はほぼ常に空（v1.1 で追放に置くのは Base of the Mountain の一時的な追放だけで、それは防御側）。**層と優先権だけが出て、選択は出ない**。
- **実機**: t5（Saltwater Swell の攻撃を Circlet でブロック → 層 `TRIGGER, DEFENDSTEP` → 両者パス（p2 は Compass を使えるので聞かれた）→ 選択なしで A へ）。

### 2.11 Scuttle Toes（装備・脚）

- Necromancer、防 0、Arcane Barrier 1。クラス `Classes/CardObjects/PENCards.php:5062-5106`。宝石の既定 1（`DefaultActiveState`、`:5068-5070`）。使用回数 1。
- **能力**: タイプ `I`（`:5081-5083`）、コスト 2（`:5077-5079`）。起動できない条件: 自分の Ally が 0 体（`:5072-5075`。タップ済みかは見ない）。
- **追加コスト**（`:5085-5092`）: まず自分を破壊（墓地へ。キャラクターの列から消える）→ MULTIZONEINDICES `MYALLY` → CHOOSEMULTIZONE「Choose an ally to untap an ally」（必須。1 体なら自動）→ 層の対象。
  **実機での順**: 起動 → **P（{r}{r}）が先** → 支払いの後に自分の破壊と Ally の選択（実機 t20: 浮いた資源 0 のとき P が出て、ピッチの後に Ally の選択（1 体なので自動）。t8 は浮いた資源 2 で P なし）。
- **解決**（`:5094-5099`）: 対象の Ally をアンタップ（`Tap(..., 0)`）し、効果 `scuttle_toes`（uid = その Ally）を足す。**アンタップされていない Ally も選べる**（何も起きないが効果は付く）。
- **手番の終わり**（`CurrentEffectEndTurnAbilities`、`:5101-5106`）: 効果の Ally を破壊（`FinalizeTurn` の先頭）。その時点で Ally がいなければ何もしない（空の AllyCard）。死亡の誘発は次のターンの頭（0.6）。
- **使い方**: 自分の手番に Ally で攻撃 → Scuttle でアンタップ → もう一度攻撃（AP が要る。Limpit の go again など）。
  **相手の手番に使うと、その手番の終わりに破壊される**ので自分の手番には使えない（実機 t20: p1 の手番に p2 が Chowder の Instant → Scuttle で Chowder をアンタップ → p1 の手番の終わりに Chowder が墓地）。
- Arcane Barrier はミラーでは無関係（Arcane ダメージの経路 `GameLogic.php:1832` だけで聞く）。
- **実機**: t8（Limpit で攻撃 → `{"t":"ability","zone":"char","card":"scuttle_toes"}` → Scuttle Toes が墓地、選択肢 `MYALLY-0,MYALLY-15` → Oysten → 両者パス → 効果 `scuttle_toes`（uid Oysten）→ 手番の終わりに Oysten 破壊 → 0.6）。

### 2.12 Base of the Mountain（装備・脚）

- Generic、防 \*（生の値は 0）、Blade Break。
- **防御値**（`CardDictionary.php:897-904`）: チェインの、防御側のカードのうちタイプが A か AA のものの数（Base 自身は E なので数えない）。
- **防御したとき**: Crown of Providence と同じ一覧（`CombatChain.php:1053`、`:1060`）→ 層に誘発。
- **解決**（`CardLogic.php:4010-4027`）: 手札の `type=AA` と `type=A` を数え（`SearchMultizone`）、0 なら何もしない（質問なし。推測）。n 枚あれば n 回まで:
  MULTIZONEINDICES → SETDQCONTEXT「Banish an action from hand. (Cards will be added as blocking in the order you banish them)」→ **MAYCHOOSEMULTIZONE** → MZBANISH（mod `MOUNTAIN`）→ MZREMOVE。
  パスした時点で残りの繰り返しは飛ぶ。最後に（選び切っても、途中でパスしても）`MOUNTAINBASE` が 1 回（0.5）。
  - 選択肢の並びは `AA` が先、`A` が後（例 `MYHAND-2,MYHAND-3,MYHAND-1`）。正規化入力ではカード名なので並びは効かない。
  - 追放したカードはその場では追放ゾーンにあり（ログ「X was banished.」= **公開**）、MOUNTAINBASE でチェインに移る（ログ「Player N blocked with X」）。
- **相互作用**: Ally のカード（type A）も追放して防御に加えられる（0.5、防御 0 だが Base の \* に 1 加わる）。Sunken Treasure（Block）は A/AA でないので候補に入らない。
  加えたカードの「防御したとき」の処理（`OnBlockResolveEffects`）も呼ばれる（プールのアクションには該当なし）。チェインが閉じると墓地へ（青 → Gravy のフラグ、Ally → Dead Threads）。
- **実機**: t5・t6（Wailer 11 点の攻撃を Base でブロック → 層 → 両者パス → MAYCHOOSEMULTIZONE（Saltwater Swell・Jittery Bones・Riggermortis）→ Riggermortis → Saltwater Swell → パス →
  チェイン `wailer, base, riggermortis, saltwater_swell` → 6 点を受けた（防御 = Base 2 + Riggermortis 0 + Saltwater Swell 3 = 5）→ チェインが閉じて Base（Blade Break）・Riggermortis・Saltwater Swell が墓地）。

### 2.13 Nullrune Hood（装備・頭）

- Generic、防 0、Arcane Barrier 1。起動能力・誘発なし。防 0 のブロックができる（B の候補に出る。実機 t5）。宝石は既定 2。
- Arcane Barrier はミラーでは判断点を作らない（`GameLogic.php:1832`、Arcane ダメージのときだけ）。`HasPlayableCard` にも効かない（起動能力が無い）。

### 2.14 Balance of Justice（装備・頭）

- Generic、防 2、Guardwell。能力タイプ `I`（`CardDictionaries/ActivatedAbilities.php:40`）、コスト 0、使用回数 1。
- **起動できない条件**（`CardDictionary.php:2917-2918`）: 相手の `$CS_NumCardsDrawn < 2`（相手が今ターン引いた枚数が 2 未満）。
- **コスト**: 自分を破壊（`EquipPayAdditionalCosts` の一覧 `CharacterAbilities.php:1246` → `:1303`）。**解決**（`CardDictionaries/PlayAbilities.php:274-276`）: 1 枚引く。
- `$CS_NumCardsDrawn` はターンの頭で両者とも 0 に戻る（実機 t15: 相手が自分の手番の終わりに 3 枚引いても、次のターンには使えない）。
  したがって**相手の手番に、相手が 2 枚以上引いた後**（Gold、Gravy の能力、Portside など）にだけ使える。
- **Guardwell**（`CoreLogic.php:1734-1744`）: チェインが閉じるとき、ブロックしていたら、その時の防御値ぶんの -1 防御カウンターを置く（以後防 0 で残る。破壊はされない）。
- **実機**: t9（p1 が Portside を 2 回 → p1 の `NumCardsDrawn` = 2 → p1 の Golden Tipple の層の上で p2 の legal に `{"t":"ability","zone":"char","card":"balance_of_justice"}` が出る →
  起動で即座に墓地へ → 両者パスで 1 枚引く）。1 枚目の後（`NumCardsDrawn` = 1）は legal に出ない。

### 2.15 Tricorn of Saltwater Death（装備・頭）

- Pirate Necromancer、防 1、Blade Break。クラス `Classes/CardObjects/AGBCards.php:90-128`。
- **防御したとき**（`:100-102`）: 層に `TRIGGER tricorn_of_saltwater_death`。
- **解決**（`:104-115`、`:117-127`）: 手札の watery grave を探し、あれば MAYCHOOSEMULTIZONE「Discard a card with watery grave (or pass)」（`MYHAND-i`）→ 選んだら `DiscardCard`（捨てる。`AddGraveyard`）→ `Draw`。
  無ければ質問なし（層と優先権だけ）。
- **相互作用**: 捨てた watery grave の Ally は表向きで墓地 → Gravy で墓地から出せる（ただし青が墓地に置かれたターンだけ）。Ally カウント（Dead Threads）。捨てたのが力 6 なら `Num6PowDisc`。
- **実機**: t5（Tricorn と Scuttle Toes でブロック → 両者パス → MAYCHOOSEMULTIZONE `MYHAND-1`（Riggermortis だけ）→ 選ぶ → 捨てて 1 枚引く）。
  watery grave が手札に無いとき: 層と両者の優先権のあと、選択なしで A へ（t5 の 2 回目）。

### 2.16 Crown of Dominion（装備・頭）

- Generic、防御値 -1（**ブロックできない**。実機 t10 で B の候補に出ない）。起動能力なし。
- **ゲーム開始時**（`StartEffects.php:153-161`）: キャラクターに Crown があれば `PUTPLAY gold`、パラメータ `False`（`mainPhase` = False）→ **`$CS_NumGoldCreated` は増えない**。
  runner でも開始局面に Gold が 1 枚ある（実機 t10・t12、`x.items` に gold）。
- 対局中に装備したとき（`AddEquipTrigger`、`CharacterAbilities.php:964-969` → `CardLogic.php:2789-2792`）にも Gold を作るが、ミラーでは装備し直す経路が無い。
- **Royal**: `IsRoyal`（`CardDictionaries/Dynasty/DYNShared.php:504-509`）が真になる。v1 / v1.1 のプールに Royal を見るカードは無い（`IsRoyal(` の呼び出し 7 か所はどれもプール外）。
- つまり**最初から Gold 1 枚、ブロック不可**の頭。他の頭（Carrion Crown 防 2）との入れ替え。

---

## 3. 色違い（Saltwater Swell・Jittery Bones・Golden Tipple・Back Alley Breakline の赤・黄）

### 3.1 カード自身の処理

4 種とも**処理の分岐は 3 色で共通**（同じ `case` に 3 色が並ぶ）。カード自身の色で分岐する所は無い:

| カード | 処理 | 根拠 | 赤 | 黄 |
|---|---|---|---|---|
| Saltwater Swell | 上を公開、**上のカード**が青ならピッチ | `SEAShared.php:860-869` | 力 3、ピッチ 1 | 力 2、ピッチ 2 |
| Jittery Bones | 捨てる / 上を破壊、WG なら go again | `SEAShared.php:412`、`:168`、`CurrentEffectAbilities.php:1823` | 力 4、ピッチ 1 | 力 3、ピッチ 2 |
| Golden Tipple | ピッチ 2 を捨てる → 引く＋Gold | `SEAShared.php:387-401` | 力 3、ピッチ 1 | 力 2、ピッチ 2 |
| Back Alley Breakline | デッキから表向きでゾーンへ → AP +1（誘発の ID は**そのカードの ID**: 層 `TRIGGER back_alley_breakline_red` など） | `Classes/CardObjects/OBKCards.php:865-875,899-921` | 力 5、ピッチ 1 | 力 4、ピッチ 2 |

防御・コスト・go again は青と同じ（Saltwater Swell・Golden Tipple は go again あり、Jittery・Back Alley はなし）。

**Golden Tipple の赤・黄は Talishar の CC で使用禁止**（`APIs/JoinGame.php:1056-1064` の `"cc"` の禁止リストに `golden_tipple_red`、`golden_tipple_yellow`）。
ゲームのロジック（runner）は禁止リストを見ないので動くが、実際の CC の対局ではデッキに入れられない。**デッキ探索の候補から外すべき**（5 章）。

### 3.2 色を見る v1 / v1.1 の効果との関係（色違いで結果が変わる所）

| 効果 | 見るもの | 赤の色違い | 黄の色違い | 根拠 |
|---|---|---|---|---|
| Gravy の「青が墓地に置かれた」フラグ | 青（`ColorContains(...,3)`） | 立たない（攻撃後に墓地へ行っても、捨てても） | 立たない | `CardSetters.php:810-814` |
| Saltwater Swell の「上が青ならピッチ」 | 上のカードが青 | 赤の Back Alley / Swell が上 → 公開だけ、デッキに残る | 同じ（実機 t11: 上の黄 Back Alley は公開だけ、AP・資源変化なし） | `SEAShared.php:866-868` |
| Chart the High Seas のピッチ | 上 2 枚の青 | ピッチできない（YESNO が出ない／選択肢に入らない）→ 墓地へ | 同じ。**黄は 1 枚ごとに Gold** | `SEAShared.php:545-571` |
| Chart の Gold | 黄（`ColorContains(...,2)`） | Gold なし | **Gold**（実機 t11: 黄 Jittery で Gold） | 同上 |
| Golden Tipple の捨て札 | ピッチ値 2 | 候補外 | **候補**（実機 t11: 赤 Tipple で黄 Tipple を捨てて引く＋Gold） | `SEAShared.php:390` |
| Portside Exchange の Gold | 黄 | なし | **Gold** | `SEAShared.php:334-341` |
| Sunken Treasure / Sea Floor Salvage（S1）の Gold | 裏向きにしたカードが黄 | なし | **Gold** | `DecisionQueue/DecisionQueueEffects.php:1117-1124` |
| Scooba の対象 | 墓地のピッチ 2 | 候補外 | **候補**（デッキの底へ → Gold） | `SEAShared.php:455-468` |
| Scrub the Deck / Loot 系（S1）の Gold | 黄 | なし | Gold（S1 の文書を参照） | — |
| Prismatic Leyline | 攻撃カードの色 | +1（`-RED`） | +2（`-YELLOW`） | `Classes/CardObjects/MSTCards.php:1805-1823` |
| High Tide（Conqueror、Swiftwater Sloop） | ピッチゾーンのピッチ 3 の数 | 数えない | 数えない | `SEAShared.php:1297-1300` |
| Murderous Rabble | 公開したカードのピッチ値 | +1 | +2 | `SEAShared.php:849-859` |
| Blood in the Water / Jittery の WG | watery grave | 色違いは WG なし → +2 / go again なし | 同じ | — |
| Riches of Trōpal-Dhani・Tip the Barkeep・Loan Shark・Gold-Baited Hook・Avast Ye! | 色を見ない（Loan Shark の捨て札は任意のカード） | 変わらない | 変わらない | v1 の各節 |

### 3.3 Back Alley Breakline の赤・黄の誘発経路

v1 の 0.3 (d) の 4 経路のうち、**ピッチ経路（Chart の「青をピッチ」、Saltwater Swell の「青ならピッチ」）は青だけ**なので、赤・黄では起こらない。
起こるのは墓地経路（Chart の残り、Call to the Grave、Jittery / Restless Bones（S1）の上の破壊、Scrub the Deck（S1。デッキの持ち主の誘発になる。推測: S1 の文書を参照））。
実機 t11: Chart の上 2 枚が黄 Jittery・赤 Back Alley → 青が無いので YESNO なし → 2 枚とも墓地、Gold 1、層に Back Alley の誘発 → 両者パスで AP +1（ログ「gained 1 action point from Back Alley Breakline」）。

---

## 4. 相互作用の表

| 組み合わせ | Talishar の処理 | 根拠・確認 |
|---|---|---|
| Oysten が死ぬ（どの経路でも） | Oysten の誘発と WATERYGRAVE → ORDERTRIGGERS。既定は WATERYGRAVE が先 | 0.3、t3・t8 |
| Oysten の Gold と Loan Shark / Hook | 持ち主の `NumGoldCreated` が増えるが、相手の手番に死んだら自分の手番の判定には数えない | `ItemAbilities.php:65-74`、t3 |
| Scuttle Toes → Ally | 手番の終わり（FinalizeTurn の先頭）に破壊。誘発は次のターンの STARTTURN の下 | 0.6、t8 |
| Scuttle Toes と Limpit | Limpit で攻撃（go again）→ アンタップ → もう一度攻撃 | t8 の前半 |
| Moray と相手の Ally | 相手の Ally も対象になる（必須の選択に含まれる） | `NetworkingLibraries.php:3966`、t2 |
| Moray のカウンターと攻撃力 | Ally の攻撃に足される。Snapshot の `ally_state` に出ない | `CoreLogic.php:106-114`、t16 |
| Chowder / Moray と自分の手番 | BUTTONINPUT `Instant,Attack`。相手の手番は自動で Instant | `CardDictionary.php:1501-1514`、t2・t3・t13 |
| Base of the Mountain と Ally のカード | 手札の Ally を追放して防御に加えられる（防 0、\* に +1） | 0.5、t6 |
| Base of the Mountain と青 | 加えた青がチェインの後に墓地 → Gravy のフラグ | t6 |
| Crown of Providence とアーセナル | アーセナルのカードをデッキの底へ（非公開）→ 1 枚引く | t4 |
| Tricorn と watery grave の Ally | 捨てる（表向きで墓地）→ 引く。Gravy で後から出せる | t5 |
| Flexors と Ally が対象の攻撃 | 起動できない（ヒーローが対象のときだけ） | `CardDictionary.php:3149-3151` |
| Flexors の破壊 | B でブロック・DR 起動のどちらでも、その手番の終わりに破壊（防御側でも） | 0.4、t7・t17 |
| Balance of Justice と相手のドロー | 相手の手番に相手が 2 枚以上引いた後だけ。ターンの頭で 0 に戻る | t9・t15 |
| Crown of Dominion の Gold | 開始時に 1 枚。作成カウントは増えない（開始局面なので無関係） | `StartEffects.php:153-161`、t10 |
| 赤・黄の Back Alley | ピッチ経路では誘発しない（Chart / Saltwater Swell は青しかピッチしない）。墓地経路では誘発 | 3.3、t11 |
| 黄の色違いと Gold | Chart・Portside・Sunken Treasure・Scooba・Golden Tipple で Gold の元になる | 3.2、t11 |
| 赤・黄の色違いと Gravy | 墓地に置かれても Gravy のフラグは立たない | `CardSetters.php:810-814` |
| 新しい Ally と Compass | 6 種とも watery grave なので、墓地から 1 枚目に go again（Wailer はコスト 6 なので実質 Oysten / Moray / Limpit） | v1 の 0.3 (b) |

---

## 5. エンジンに足す必要がある共通の仕組み（優先度つき）と、記録ツールへの注意

### 5.1 エンジン（優先度順）

1. **（高）Ally の死亡時誘発と ORDERTRIGGERS**（Oysten）: `DestroyAlly` の順（死亡時の能力 → 墓地 → WATERYGRAVE）と、同じプレイヤーの別 ID の誘発 2 つで順番を聞くこと。手番の終わりに出た誘発が次のターンに残ること（0.6）。
2. **（高）Ally の力カウンター**（Moray）: Ally ごとに 1 つの整数。攻撃力に足す。相手の Ally を選ぶ選択肢（`theirally`）。
3. **（高）ライフ回復**（Chowder）。`HealthGained` のクラス状態。
4. **（中）防御に加わる装備の起動**（Flexors）: DR の装備能力、チェインへ防御として加える、効果による防御値の上書き（2）、キャラクターの破壊の印と `FinalizeTurn` での破壊（両者）。
5. **（中）Ally のアンタップと「手番の終わりに破壊」の継続効果**（Scuttle Toes）。
6. **（中）追放ゾーンと「追放から防御に加える」、可変の防御値**（Base of the Mountain）。Ally のカードを防御 0 で加えられる例外。
7. **（中）デッキの底へ置く（手札・アーセナルから、非公開）**（Crown of Providence）。アーセナルを選択肢に入れる。
8. **（低）相手の今ターンのドロー数**（Balance of Justice）と Guardwell（-防御カウンター）。
9. **（低）防御したときの誘発の層だけ**（Circlet、Tricorn の WG なし）: 選択が無くても層と優先権は出る（判断点の数に効く）。
10. **（低）開始時の Gold**（Crown of Dominion）、防御値 -1 の頭装備。
- 色違い 8 種は既存の処理のまま（スタッツと色の表だけ）。

### 5.2 記録ツール（record.py / runner / legal.php）への注意

- 新しい種類の判断点・入力は**出なかった**。今回出たのは既存の `CHOOSEMULTIZONE`（`myally`/`theirally`）、`MAYCHOOSEMULTIZONE`（`myhand`/`myarsenal`）、`BUTTONINPUT`、`ORDERTRIGGERS`、`P`、`block`（`char`）、`ability`（D の Flexors）。
  どれも `{"legal":true}` の一覧に出て、正規化入力で進められた（t2・t3・t4・t5・t6・t7・t8・t9・t13）。
- **Ally の力カウンターが Snapshot の `ally_state` に無い**（`x.allies` の piece 9 にはある）。エンジンとの照合で比べるなら `ally_state` に足すか、`x` の該当項目を比べる必要がある。
- **キャラクターの piece 7（破壊の印）**も `char` に無い（`x.char` にはある）。
- ORDERTRIGGERS の選択肢に `WATERYGRAVE` が出る（カード ID ではない）。正規化入力は `{"t":"order","cards":[...,"WATERYGRAVE"]}`（今の legal.php でそのまま出た）。
- 追放ゾーン（`banish`）が使われる（Base of the Mountain。一時的にだけ）。Snapshot の `banish` で見える。
- Golden Tipple の赤・黄は CC の禁止カード。探索の候補プール（`data/pool_v11.txt`）から外すか、外さないなら「実戦では使えない」と明記するのがよい（S2 の判断ではなく報告）。

---

## 6. 未確認・推測の一覧

1. `DestroyAlly(..., skipDestroy:true)` の経路がプールに無いこと（Oysten の誘発が必ず出る）— 推測（コードの範囲）。
2. Base of the Mountain で `CanBlock` が偽になって追放に残る場合 — ミラーでは起きないと推測（dominate / overpower を与えるカードがプールに無い）。未確認。
3. Base of the Mountain の誘発で手札にアクションが 0 枚のとき質問なし — 推測（コードの読み）。
4. Base で防御に加えた Ally のカードが墓地へ入ったときの `NumAllyPutInGraveyard` — 推測（墓地へは `AddGraveyard` を通るはず）。
5. Crown of Providence で手札・アーセナルが空のとき質問なし — 推測。
6. Quickdodge Flexors を、起動の層が積まれている間にもう一度起動した場合 — 未確認（{r} を払うだけと推測）。
7. Moray の攻撃（力 0、カウンターあり）がチェインに載る流れ — 未確認（一般の AA の規則と推測）。
8. Oysten の誘発と WATERYGRAVE の既定の順（WATERYGRAVE が先）— 実機で 1 回だけ（t3、t8 も同じ並び）。
9. Golden Tipple の赤・黄の禁止が Talishar の CC の対局作成でだけ効く（ゲームロジックは見ない）— コードの読み（`APIs/JoinGame.php`）。
10. Circlet で攻撃側の追放にカードがある場合 — ミラーで作れないので未確認。

---

## 7. 実機確認の入力列（再現方法）

ドライバ: `/tmp/agentS2/drv.py`（揮発。`record.py` の `Talishar` と `make_scenario.scenario` を使い、seed 3 のシナリオの p1 / p2 の項目を上書きする）。各スクリプトは `/tmp/agentS2/t*.py`。

| t | 局面（上書き） | 入力列（要点） | 結果 |
|---|---|---|---|
| t1 | p2 先手、p2 allies Oysten・Swabbie・Limpit・Chowder・Moray、p1 allies Wailer | `ally limpit` → `choose theirchar` → `pitch sunken_treasure` → until M | 2 点、AP 0→1（go again） |
| t2 | p2 先手、p2 allies Oysten・Chowder・Moray、p1 allies Wailer、life 30 | `ally chowder` → `button Instant` → 両者パス → `ally moray` → `button Instant` → `pitch` → `choose theirally wailer` → 両者パス | p2 life 31。p1 Wailer の piece 9 = 1 |
| t3 | p1 先手、p1 allies Wailer、p2 allies Oysten・Chowder | `ally wailer` → `choose theirally oysten` → pitch×2 → パス → p2 `ally chowder`（自動 Instant）→ … → ORDERTRIGGERS → パス | p2 life 31、Oysten が裏向きで墓地、p2 に Gold、`NumGoldCreated` 1 |
| t4 | p1 先手、p2 equip Crown of Providence…、arsenal Chum | p1 Saltwater Swell → B で `block char crown_of_providence` → パス×3 → `choose myarsenal chum` | Chum がデッキの底、1 枚引く、ログは名前なし |
| t5 | 同上、頭・脚を差し替え | Tricorn＋Scuttle Toes でブロック → `choose myhand riggermortis`／Tricorn（WG なし）／Circlet／Nullrune＋Flexors | 2.15・2.10・2.13 のとおり |
| t6 | p1 allies Wailer、p2 equip Base of the Mountain | Wailer で攻撃 → `block char base_of_the_mountain` → `choose myhand riggermortis` → `choose myhand saltwater_swell` → パス | 6 点（防 5）、3 枚が墓地 |
| t7 | p1 allies Wailer、p2 equip Flexors | D で `ability char quickdodge_flexors` → `pitch riggermortis` → 両者パス（block 版は B でブロックしてから同じ） | 9 点、次のターンの頭で Flexors が墓地 |
| t8 | p2 先手、p2 allies Limpit・Oysten、equip Scuttle Toes | `ally limpit` → pitch → 攻撃 → `ability char scuttle_toes` → `choose myally oysten` → 両者パス → until ARS → パス… | 0.6 の流れ |
| t9 | p1 先手、p1 hand Portside×2、p2 equip Balance of Justice | Portside×2 → Golden Tipple の層で p2 `ability char balance_of_justice` → 両者パス | 1 枚目の後は legal に無し、2 枚目の後に出て、引いた |
| t10・t12 | p2 equip Crown of Dominion | 開始局面 | p2 items に gold、`NumGoldCreated` なし。B の候補に出ない |
| t11 | p2 先手、hand Chart・Golden Tipple 赤・黄・Saltwater Swell 黄…、deck 黄 Jittery・赤 Back Alley・Riggermortis・黄 Back Alley… | Chart → OK → 両者パス → Golden Tipple 赤 → `choose myhand golden_tipple_yellow` → Saltwater Swell 黄 | 3.2・3.3 のとおり |
| t13 | p1 先手、p2 allies Moray だけ | p1 の攻撃の層で p2 `ally moray` → P → 自動で Moray | Moray の piece 9 = 1 |
| t14 | p2 allies Swabbie・Oysten | `ally oysten` | 対象は自動、AP 1→0、3 点 |
| t15 | p1 hand 1 枚、p2 equip Balance | p1 が手番の終わりに 3 枚引く → p2 の M | Balance は legal に無し、`NumCardsDrawn` は両者なし |
| t16 | p2 allies Moray・Limpit | Moray Instant で Limpit に → Limpit で攻撃 | 3 点 |
| t17 | p2 equip Flexors | B で Flexors だけブロック → 手番の終わりまで | 次のターンに Flexors が墓地 |
| t19 | p2 allies Swabbie・Moray | `ally swabbie` → `pitch riggermortis` → 両者パス | P の必要 2、7 点 |
| t20 | p1 先手、p2 allies Chowder、equip Scuttle Toes | p1 の攻撃の層で p2 `ally chowder`（Instant）→ `ability char scuttle_toes` → P → 自動で Chowder → … 手番の終わり | p1 の手番の終わりに Chowder が墓地 |
| t18 | p2 hand Limpit | `play hand limpit` → 両者パス | AP 0 のまま（手札からは go again なし） |
