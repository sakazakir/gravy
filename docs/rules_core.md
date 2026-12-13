# Talishar の対局の骨組み（Gravy Bones ミラー用の仕様書）

担当 B1。対象は Talishar commit `b34ad12b`（`tools/talishar/TALISHAR_COMMIT`）、フォーマット `cc`、
両者 `data/decks/gravy_best_1207.json`（プールは `data/pool.txt`）。カード個別の効果は `docs/rules_cards.md`（B2）、
判断点と入力の一覧は `docs/TALISHAR_PROTOCOL.md`（A）。ここは「カード個別でない共通の流れ」を書く。

- 根拠は `ファイル:行`（`/tmp/Talishar` からの相対パス）。よく出るファイルは略称を使う。
- **[実機]** は `tools/talishar/runner.php --serve` で実際に動かして確かめたこと（入力列は §14）。
  **[コード]** はコードを読んだだけ。**推測** と書いたものは確かめていない。
- Talishar（GPL-3.0）のコードは写していない。挙動を自分の言葉と疑似コードで書いている。

| 略称 | ファイル |
|---|---|
| NL | `Libraries/NetworkingLibraries.php`（ProcessInput、PassInput、PlayCard、PlayCardEffect、ターン終了） |
| CL | `CardLogic.php`（AddLayer、決定キュー、ContinueDecisionQueue、優先権、ShouldHoldPriority） |
| CoL | `CoreLogic.php`（ダメージ、Draw、ResolveGoAgain、CloseCombatChain、EndTurnPitchHandling） |
| PM | `AI/PlayerMacros.php`（**自動パス**。毎入力の後に必ず走る） |
| CD | `CardDictionary.php`（IsPlayable、IsPlayRestricted、GoesOnCombatChain、PlayableFromGraveyard） |
| GL | `GameLogic.php`（決定キューの各命令の処理 DecisionQueueStaticEffect） |
| CS | `CardSetters.php`（AddGraveyard、RemovePitch など） |
| CC | `CombatChain.php` |
| SE | `StartEffects.php` |
| SEA | `CardDictionaries/HighSeas/SEAShared.php`（Tap、CheckTapped） |

---

## 0. 実装者が最初に知るべき 10 点（要約）

1. **聞かれる／聞かれないは `ProcessMacros`（PM:3）が決める。** Talishar 本体は「優先権を保持する」設定（既定 0 = 全部保持）で
   ほぼ毎回 INSTANT を出すが、各入力の直後に `ProcessMacros` が「出せるものが無い（`HasPlayableCard` が偽）」プレイヤーの
   INSTANT と（AP 0 の）M を自動でパスする（PM:90-104）。実サーバーも各入力の後に呼ぶ（`Libraries/GameFinalization.php:7`）。
   **エンジンの判断点 = ProcessMacros が止まった所**。§4.4 に正確な規則。
2. **Compass of Sunken Depths（毎ターン 1 回の Instant）と Gravy の英雄能力（Gold があれば）が「出せるもの」に数えられる**ので、
   未使用の間は相手のプレイ・層ごとに優先権を聞かれる。一方 **Goldkiss Rum は「出せるもの」に数えられない**（§12.3）。
3. A（攻撃側のリアクション窓）と D（防御側のリアクション窓）は**自動パスされない**（出せるものが無くても毎回聞かれる）。
   B（ブロック宣言）は**攻撃対象がヒーローのときだけ**聞かれ、Ally が対象なら自動でパスされる（PM:41-47）。
4. ATTACKSTEP と DEFENDSTEP の層は、その層が一番上なら両者とも**自動パス**（PM:222-227）。その上に誘発があれば普通に聞く。
5. 層が 1 つ解決したら、次の優先権は**必ず手番プレイヤー**から（CL:538-541）。カードを出した直後は**出した本人**から（CL:543）。
6. 攻撃の「攻撃時」効果（Jittery Bones、Saltwater Swell、Murderous Rabble 等）は誘発の層ではなく、攻撃の層が解決して
   チェインに載った直後の**プレイ能力**として即座に処理される（その下に ATTACKSTEP 層がある）[実機]。
7. チェイン上のカードはリンク解決時には墓地へ行かず、**チェインが閉じるとき**にまとめて墓地へ（NL:4720、CC:1599-1627）。
   Blade Break の装備の破壊はその**前**（同じ閉鎖処理の中）[実機]。
8. **コストを払えるかは確かめない。** 払えないカードもプレイでき、P（ピッチ）フェイズで手札が尽きると詰む（パス不可）[実機、§12.1]。
9. 終了フェイズのピッチの戻し（PDECK）で **パスすると山札に空文字のカードが混入する**（Talishar のバグ）[実機、§12.2]。
10. ライフ 0 の判定は決定キューが空になった／ゲームの段階に戻った時点（CL:519-528）。実機では戦闘ダメージで 0 になった瞬間に OVER。

---

## 1. Talishar の状態（Rust 側が持つべき項目と配列の意味）

Talishar の状態は平らな配列の束で、1 枚あたりの要素数（`*Pieces()`、`Constants.php`）が決まっている。
Snapshot（runner.php）とエンジンの `snapshot()` を一致させるのに必要な位置だけ書く。

| 状態 | 要素数 | 使う位置（0 起点） | 根拠 |
|---|---|---|---|
| `$turn` | — | `[0]` フェイズ、`[1]` そのプレイヤー、`[2]` 補助（A/D の交互パスの記録、プロンプトの選択肢）、P 中は `[2..7]` に元のフェイズとプレイ中のカード | NL:2890-2899 |
| `$currentPlayer` / `$mainPlayer` / `$defPlayer` | — | 判断するプレイヤー／手番／非手番 | |
| `$actionPoints` | — | 手番プレイヤーの AP（非手番は持たない。`GainActionPoints` は手番にだけ足す） | CoL:3017-3022 |
| `$currentTurn` | — | 先攻の 1 ターン目 = 0。先攻のターンが終わるたびに +1（後攻のターンでは増えない） | NL:2563-2566 |
| 層 `$layers` | 7 | `[0]` カード ID または段階名、`[1]` プレイヤー、`[2]` パラメータ（カードなら `from|支払額|能力番号|uid|zone`、誘発なら誘発元 ID）、`[3]` 対象、`[4]` 追加コスト、`[5]` uid、`[6]` 層 uid。**`[0]` 側が一番上（先に解決）** | CL:352-370 |
| 決定キュー `$decisionQueue` | 5 | 命令、プレイヤー、パラメータ、subsequent、checkpoint | CL:372-401 |
| コンバットチェイン `$combatChain` | 12 | 今のリンクだけ。`[0]` 攻撃カード、以降は防御カード。各 `[+0]` ID、`[+1]` 持ち主、`[+2]` from、`[+3]` 支払額、`[+5]` 攻撃修正、`[+6]` 防御修正、`[+7]` uid、`[+8]` 元の uid、`[+9]` 元の ID | CoL:262-281 |
| 解決済みリンク `$chainLinks` | 10/枚 | リンクごとの配列。`[+0]` ID、`[+1]` 持ち主、`[+2]` まだチェイン上か（1/0）、`[+3]` from … | NL:2197-2209 |
| キャラクター（英雄＋装備） | 16 | `[+0]` ID、`[+1]` 状態（2 未使用、1 使用済み、0 破壊）、`[+4]` 防御カウンター、`[+5]` ターンあたり残り回数、`[+6]` チェイン上（ブロック中）、`[+9]` ジェム（0 なら自動パス判定で無視）、`[+11]` uid、`[+14]` **タップ**（1） | MenuFiles/StartHelper.php:39、SEA:1238-1249 |
| Ally | 15 | `[+0]` ID、`[+1]` 状態（2 未使用 / 1 使用中）、`[+2]` 残りライフ、`[+5]` uid、`[+7]` ライフカウンター、`[+8]` 使用回数、`[+10]` 相手に与えたダメージ、`[+11]` **タップ**、`[+13]` どこから出たか | AllyAbilities.php:37-52 |
| アイテム | 14 | `[+0]` ID、`[+2]` 状態、`[+3]` 残り使用回数、`[+4]` uid、`[+5]`/`[+6]` 自分／相手から見たジェム（誘発の保持）、`[+10]` タップ | ItemAbilities.php:39-52 |
| オーラ | 15 | `[+0]` ID、`[+1]` 状態、`[+6]` uid、`[+12]` タップ | |
| 墓地 | 3 | `[+0]` ID、`[+1]` uid、`[+2]` 向き（`"-"` 表、`"DOWN"` 裏） | CS:967-972 |
| ピッチ | 2 | ID、uid | NL:2883-2886 |
| アーセナル | 7 | `[+0]` ID、`[+1]` 向き（UP/DOWN）、`[+5]` uid | |
| 資源 | 2 | `[0]` 浮いている資源、`[1]` 今払うべき額 | NL:2861-2866 |
| `currentTurnEffects` | 4 | `[+0]` 効果 ID、`[+1]` プレイヤー、`[+2]` 付く先の uid、`[+3]` 残り回数 | |
| クラス状態 `$CS_*` | 名前つき | ターン単位のカウンター（§11） | Constants.php:331-490 |

---

## 2. ゲーム開始

[コード] SE:1-90、SE:220-228、GL:2107-2116、GL:2882-2886。[実機] E0。

```
StartEffects:
  AddLayer("STARTTURN", firstPlayer)                 # SE:10（開始直後の層。下の GameSetup の後に解決）
  両者のライフ = 英雄のライフ（Gravy Bones, Shipwrecked Looter = 40）   # SE:16-17
  mainPlayer = currentPlayer = firstPlayer、defPlayer = 他方            # SE:28-31
  （装備は deck ファイルの 1 行目で既に配置済み。全装備 状態2・カウンター0・使用回数 = CharacterNumUsesPerTurn）
  GameSetup():                                        # SE:220-228
    SHUFFLEDECK p1, SHUFFLEDECK p2
    DRAWTOINTELLECT p1, DRAWTOINTELLECT p2            # 知性（Gravy = 4）まで引く。引いた枚数のカウンターは 0 に戻す（GL:2110-2116）
    STARTGAME（状態を「対局中」に）, STARTTURNABILITIES（= StartTurnAbilities、§3.2）
  ProcessDecisionQueue()
```

- 先攻・後攻ともに**開始時に 4 枚**引く（後攻だけ多く引くことはない）。マリガンは無い。
- **1 ターン目の制限は無い**（`currentTurn == 0` で制限しているのはドロー以外に無い。grep で確認）。先攻 1 ターン目から攻撃できる。
- 先攻の 1 ターン目（`currentTurn == 0`）の終了時だけ、**非手番（後攻）も知性まで引く**（NL:2545-2551、手番より先に引く）。
  開始時に 4 枚あるので、後攻がそのターンにブロック等で手札を使ったときだけ意味を持つ。
- runner.php は開始処理（シャッフル・初手）の**後**で手札・デッキを差し替える（runner.php の「Rig the zones」）。
  エンジンの `Game::new` は「シャッフル → 4 枚ずつ」を Talishar と同じ順（p1 → p2）で行えばよい。シャッフル結果は記録で上書きする。
- 開始直後の局面 [実機 E0]: `phase=M, current=main=先攻, ap=1, turn=0`、層は空（STARTTURN は既に解決済み）。

---

## 3. ターンの構造（`$turn[0]` の状態遷移）

### 3.1 フェイズの値

| `$turn[0]` | 意味 | 判断するのは |
|---|---|---|
| `M` | アクションフェイズで層が空（または層が RESOLUTIONSTEP だけ） | 手番 |
| `P` | コストのピッチ中（足りるまで手札を 1 枚ずつピッチ。パス不可） | 払う人 |
| `INSTANT` | 層があり、誰かが優先権を持つ | 優先権を持つ人 |
| `B` | ブロック宣言（防御側。手札・装備を 1 枚ずつ追加し、パスで確定） | 非手番 |
| `A` | 攻撃側のリアクション窓 | 手番 |
| `D` | 防御側のリアクション窓 | 非手番 |
| `ARS` | 終了時、手札 1 枚を裏でアーセナルに置くか | 手番 |
| `PDECK` | 終了時、ピッチゾーンのカードを山札の下へ戻す順を 1 枚ずつ選ぶ | 手番 → 非手番 |
| `OVER` | 終局 | — |
| その他（`CHOOSEMULTIZONE`、`YESNO`、`BUTTONINPUT`、`CHOOSEHAND`、`MAYCHOOSEMULTIZONE` など） | 決定キューのプロンプト。`$turn[2]` が選択肢 | プロンプトの相手 |

`ENDPHASE`・`STARTTURN` は `$turn[0]` に一瞬入るが、PM:70-74 が即パスするので判断点にならない。

### 3.2 1 ターンの流れ（疑似コード）

```
ターン開始（FinalizeTurn の最後、NL:2588-2613）
  mainPlayer ← 他方、actionPoints = 1、currentTurnEffects ← nextTurnEffects のうち今ターンの分
  AddLayer("STARTTURN", main)、StartTurnAbilities()          # CoL:344-428
     - 手番のアイテム: 状態=2、使用回数を戻す（CoL:368-373）。非手番のアイテムも状態=2（CoL:389-395）
     - 開始時の誘発（Gravy ミラーでは無い）
  STARTTURN 層が一番下にある間は優先権なし（CL:464-470）→ 解決 → StartActionPhaseAbilities → M へ

アクションフェイズ（M）
  手番は M で: カードのプレイ／起動、またはパス
  M でパス（層が空）:
     Pass() が 1 を返す → BeginTurnPass(): 層が空なら AddLayer("ENDTURN")（NL:2328-2338）
     → ENDTURN 層に対して両者に優先権（§4）。
       非手番が何か出すと ENDTURN は RESUMETURN に書き換わる（NL:2783-2786）。RESUMETURN が解決すると M に戻る（CL:637-639）。
     → 両者パスで ENDTURN 解決 = EndStep()

EndStep()（NL:2340-2364）: $turn[0]="ENDPHASE"、AddLayer("ENDPHASE")、
   終了フェイズ開始時の誘発を層へ: 英雄・オーラ（Loan Shark）・Ally・相手オーラ・currentTurnEffects の順に AddLayer
   ENDPHASE 層が一番下にある間は優先権なし（CL:464-470）→ 誘発は聞かれずに上から解決（中のプロンプトは聞かれる）[実機 E9]
   ENDPHASE 層の解決 = FinishTurnPass()

FinishTurnPass()（NL:2419-2439）:
   ResetCombatChainState()、ItemEndTurnAbilities、AuraBeginEndPhaseAbilities、ArsenalBeginEndPhaseAbilities、
   MainCharacterBeginEndPhaseAbilities、BeginEndPhaseEffects、… → 決定キューに PASSTURN

PassTurn()（NL:2441-2465）:
   if turn[0] ∉ {ARS, PDECK}:
     AllyBeginEndTurnEffects()      # 両者の Ally: 状態=2、ライフ=基本値+ライフカウンター、使用回数=1（AllyAbilities.php:520-550）
     手番の手札が 1 枚以上かつアーセナルが空 → turn[0]="ARS"、判断を返す
   EndTurnPitchHandling(main) && EndTurnPitchHandling(def)   # 手番が先。§3.4
     → 両方済んだら FinalizeTurn()

ARS（手番）: mode 4 で手札 1 枚を裏向きでアーセナルへ → PassTurn()（NL:77-87）／パス → PassTurn()（NL:1811-1813）
PDECK: §3.4

FinalizeTurn()（NL:2488-2613）、この順:
   1. CurrentEffectEndTurnAbilities、AuraEndTurnAbilities、AllyEndTurnAbilities、MainCharacterEndTurnAbilities、
      ItemBeginEndTurnAbilities、ArsenalEndTurn(main)、ArsenalEndTurn(def)
   2. 両者のキャラクター: 破壊予約（[+6]==1）なら破壊。生きていれば 状態=2（4 を除く）、使用回数=CharacterNumUsesPerTurn（NL:2510-2532）
   3. 手番のオーラ: 状態=2
   4. EndTurnUntap(): **手番だけ**、キャラクター・アイテム・Ally・オーラ（タップ可能なもの）をアンタップ（NL:2467-2486）
        - Gold-Baited Hook はここで「タップ中かつ今ターン Gold を作っていない」なら破壊（SEA:1223）
   5. 両者の資源を 0（浮き資源は消える）
   6. ドロー: currentTurn==0 かつ main==first なら先に非手番を知性まで、次に手番を知性まで（NL:2545-2556）
   7. ResetMainClassState()（手番のクラス状態を既定値へ）、キャラクター効果を消す、ターン追放を戻す
   8. main==first なら currentTurn += 1
   9. turn[0]="M"、AP=1、combatChain=[]、currentTurnEffects=[]（＋nextTurnEffects の今ターン分）
  10. 手番交代、**新しい手番のクラス状態も ResetMainClassState()**（NL:2588-2592）→ ターン開始へ
```

- クラス状態は**ターン交代のたびに両者とも**既定値に戻る（NL:2557 と NL:2592 の 2 回）。持ち越すのは
  `ArsenalFacing`・`OriginalHero` など 4 つだけ（Constants.php:487）。
- **非手番のタップは自分のターンの終わりまで残る** [実機 E17]: 後攻が先攻のターン中に Compass を使うと、
  後攻自身のターン中もタップされたまま（アンタップは EndTurnUntap の手番分だけ）。Ally も同じ（Chum／Anka の Instant 等）。
- Ally の「状態・ライフ・使用回数」の回復は PassTurn の先頭で**両者**に行う（ARS より前）。タップの解除は手番だけ。

### 3.3 状態遷移表（Gravy ミラーで通る遷移だけ）

| 今 | 入力／出来事 | 次 | 根拠 |
|---|---|---|---|
| M（層なし） | カード／能力（コスト 0 か浮き資源で足りる） | INSTANT（出した本人） | NL:2771-2786、CL:543 |
| M | コスト不足のカード／能力 | P | NL:2889-2900 |
| P | 手札 1 枚をピッチ（mode 27）、まだ不足 | P | NL:2880-2900 |
| P | ピッチで足りた | 元のフェイズに戻り、AP を払い、INSTANT | NL:2901-2913、NL:3080-3091 |
| M（層なし） | パス | INSTANT（ENDTURN 層） | NL:2328-2338 |
| INSTANT | 優先権を持つ人がパス、相手がまだ | INSTANT（相手） | CL:544-566 |
| INSTANT | 両者パス（または相手が自動パス） | 一番上の層を解決 | CL:567-700 |
| 攻撃の層が解決 | — | （ATTACKSTEP は自動パス）→ B（対象がヒーロー）／A（対象が Ally：B は自動パス） | NL:4950、CL:656-664、PM:41-47 |
| B | 手札・装備でブロック（mode 27 / mode 3） | B | NL:57-71、NL:418-429 |
| B | パス | DEFENDSTEP 層＋防御時の誘発 → INSTANT（手番から） | NL:1814-1819 |
| DEFENDSTEP 解決 | — | A（手番） | CL:665-670 |
| A | パス | D（非手番） | NL:1820-1828 |
| D | パス（直前に A がパス） | リンクの解決（ダメージ） | NL:1830-1834、NL:1843-1850 |
| A/D | リアクション・Instant を出す | INSTANT → 解決後は A（手番）からやり直し | CL:4356-4362 |
| ダメージ後 | — | INSTANT（FINALIZECHAINLINK 層、手番から） | NL:1983-1985 |
| FINALIZECHAINLINK 解決 | — | M（層 = RESOLUTIONSTEP。手番は M、相手は INSTANT） | NL:2266-2271、CL:791-793 |
| M（RESOLUTIONSTEP） | 攻撃をプレイ | 新しいリンク（RESOLUTIONSTEP は消える） | NL:2768-2770、NL:5241-5267 |
| M（RESOLUTIONSTEP） | パス | 相手 INSTANT → 相手もパスでチェインを閉じる → M | NL:1799-1806、CL:647-650 |
| M（AP 0） | — | 出せるものが無ければ自動パス（＝ ENDTURN へ） | PM:90-104 |
| ENDTURN 解決 | — | ENDPHASE（誘発は優先権なしで解決）→ ARS → PDECK → 次のターンの M | §3.2 |

### 3.4 ピッチゾーンの片付け（PDECK）

[コード] CoL:3234-3258、NL:108-118、NL:1777-1784。[実機] E5。

```
EndTurnPitchHandling(p):
  ピッチが 0 枚 → 済み
  1 枚 → そのまま山札の下へ → 済み
  2 枚以上で全部同じカード ID → 前から順に山札の下へ → 済み（聞かない）
  それ以外 → currentPlayer=p、turn[0]="PDECK"、判断を返す
PDECK で mode 6（ピッチゾーンのカード名）: そのカードを山札の一番下へ（AddBottom = 末尾に追加）→ PassTurn() で再判定
   → 残りが 1 枚・全部同じなら自動で戻して次へ
```

- **先に選んだカードほど上**（後に入れたものがより下）。手番が全部終えてから非手番。
- 「全部同じ ID」だけが聞かない条件。2 枚で別 ID なら必ず聞く（1 回選べば残り 1 枚は自動）。
- PDECK でのパスは使わないこと（§12.2）。

---

## 4. 優先権と層

### 4.1 何が層に積まれるか

[コード] CL:352-370、NL:2771-2786。

- カードのプレイと起動能力（装備・英雄・Ally・アイテム）は、宣言の時点で**カード ID の層**を一番上に積む（`AddLayer(cardID, player, from, …)`）。
  支払い（ピッチ）より前に積まれる [実機: P 中の layers に既にある]。
- ブロック（B で手札・装備を出す）は層を作らず、即座にチェインに載る（PlayCard の `playingCard` 偽、NL:2689）。
- 段階の層: `STARTTURN`、`ENDTURN`/`RESUMETURN`、`ENDPHASE`、`ATTACKSTEP`、`DEFENDSTEP`、`FINALIZECHAINLINK`、`RESOLUTIONSTEP`、`CLOSESTEP`。
- 誘発: `AddLayer("TRIGGER", …)` は**いったん `PRETRIGGER` として一番上に**置かれる（CL:361-363）。決定キューが空になった時点で
  `AddTriggersToStack`（CL:488-506）が順番を決めて `TRIGGER` に変える（§4.5）。
- ピッチ時の誘発（Riches of Trōpal-Dhani）は P の途中で積まれ、**プレイ中のカードの層の上**に来るので、カードより先に解決する [実機 E13]。

### 4.2 層の解決（ContinueDecisionQueue の「キューが空」分岐）

[コード] CL:511-720。

```
決定キューが空（または先頭がゲーム段階の命令）になったら:
  1. ライフ判定: p1≤0 かつ p2>0 → p2 勝ち、逆も、両方 ≤0 → 引き分け（CL:519-528）
  2. PRETRIGGER があれば AddTriggersToStack → 決定キューを回して戻る（CL:529-534）
  3. 層があれば:
       prioPlayer = 直前に層が解決していた（CS_LayerResolved>0）なら mainPlayer、
                    そうでなく「段階・誘発以外の層」（CountPlayedLayers）があれば currentPlayer、無ければ mainPlayer（CL:536-543）
       prioPlayer → 他方 の順に、ShouldHoldPriorityNow(p) が真なら決定キューに INSTANT(p) を積む（CL:544-566）
       1 つでも積んだら回す（＝優先権の判断点）。積まなければ一番上の層を取り出して解決（CL:567-700）
  4. 層も無ければ FinalizeAction()（CL:4332-4367）: M でチェインがあれば B へ、無ければ M（AP>0 か保持設定なら）
```

- `ShouldHoldPriorityNow(p)`（CL:464-476）: `layerPriority[p]=="1"` で、かつ**一番下の層が ENDPHASE・STARTTURN・CLOSESTEP でない**。
  `layerPriority` は層を 1 つ解決するたびに `ShouldHoldPriority`（CL:4378-4387）で作り直す。既定設定（保持設定 0）では両者とも 1。
  INSTANT を 1 回積むとその人の `layerPriority` は 0 になる（同じ層には二度聞かない）。
- 層を解決するとき currentPlayer はその層のプレイヤーになる（CL:604-608）。
- **RESOLUTIONSTEP 中に手番に回る INSTANT は `M` に読み替える**（CL:791-793）。だから解決ステップでは手番が M（攻撃が出せる）、相手が INSTANT。
- `PassInput` の INSTANT でのパスは `ContinueDecisionQueue("PASS")` で次の INSTANT（相手）または解決へ進む（NL:1719-1725）。
- 手番が RESOLUTIONSTEP 1 枚だけの状態でパスすると、内部で 2 回パスする（NL:1799-1806、ログに「passed」が 2 行）。

### 4.3 解決した層ごとの処理（CL:618-698）

| 層 | 解決時 |
|---|---|
| カード ID | `PlayCardEffect`（NL:4761）。§5.4、§6 |
| `ENDTURN` | `EndStep()` |
| `RESUMETURN` | `turn[0]="M"`（手番に戻る） |
| `ENDPHASE` | `FinishTurnPass()` |
| `FINALIZECHAINLINK` / `CLOSESTEP` | `FinalizeChainLink(param)`（param 0=続行、1=閉じる） |
| `RESOLUTIONSTEP` | `ResetCombatChainState()`（＝チェインを閉じる） |
| `ATTACKSTEP` | `turn[0]="B"`、currentPlayer=def |
| `DEFENDSTEP` | `turn[0]="A"`、currentPlayer=main、`BeginningReactionStepEffects` |
| `TRIGGER` | `ProcessTrigger(...)`。層もチェインも空になったら攻撃キューを確かめる |
| `STARTTURN` | `StartActionPhaseAbilities()` |

### 4.4 自動パス（ProcessMacros）— 「聞かれる／聞かれない」の正確な規則

[コード] PM:3-169、PM:211-239、PM:489-591。実サーバーでも各入力の後に 1 回呼ばれる（`Libraries/GameFinalization.php:7`）。
runner.php も同じ（`tools/talishar/puzzle_compat.php` の PuzzleFinishStep）。設定は全部既定値（`MenuFiles/StartHelper.php:68-108`:
保持設定 `AlwaysHoldPriority`=0、`AutoPitchForced`=1、`SkipARs`/`SkipDRs`/`AutoPassTurn`/`ShortcutAttackThreshold`=0）。

```
ProcessMacros():                                    # 最大 10 回の繰り返し。フェイズが変わるたびに回数を 0 に戻す（PM:14-16）
  繰り返し（何か変わった間）:
    switch turn[0]:
      A, D: 何もしない（既定設定では自動パスしない）
      B:    攻撃対象にヒーローが無い（Ally が対象）→ パス（PM:41-47）
      ENDPHASE, STARTTURN: パス
      P:    AutoPitchForced: ForcedPitchIndex>=0 なら手札のその位置（=0）を自動でピッチ（PM:78-89、§5.2）
      INSTANT, または M で（AP==0 か current≠main）:
            保持設定 0 かつ !HasPlayableCard(current, turn[0]) → パス（PM:98-101）
            それ以外で層があり（INSTANT か 先頭が RESOLUTIONSTEP）→ ProcessInstantMacros（PM:102-104）
      その他（プロンプト）:
            ProcessSpecificCardMacros が処理したら変わった扱い（§4.6）
            そうでなく AutopassPhaseWithOneOption(turn[0]) かつ 選択肢が 1 つ → それを選ぶ（PM:108-111）
    （B/D の ShortcutAttackThreshold は既定 0 なので何もしない）
    M・手番・AP>0・RESOLUTIONSTEP なし で「保留中の非攻撃アクション」（CS_PendingNAACard）があれば自動でプレイ（PM:142-165、§12.5）

ProcessInstantMacros(firstLayer):                   # PM:211-239。firstLayer = layers[0]（一番上）
  firstLayer ∈ {FINALIZECHAINLINK, RESOLUTIONSTEP, CLOSINGCHAIN}: !HasPlayableCard ならパス（上と同じ条件）
  firstLayer == DEFENDSTEP または ATTACKSTEP: **無条件でパス**
  それ以外: 一番上の層が「オーラ／アイテムが出した誘発」で、見る人から見たジェムが 0 ならパス（GetLayerGemStatus、PM:241-262）
```

`HasPlayableCard(p, phase)`（PM:510-591）は次のどれかで `IsPlayable` が真なら真:
手札、アーセナル、キャラクター（**状態==2 かつジェム≠0** のものだけ）、Ally、アイテム（`ItemActiveStateTracked` のものは**ジェム≠0** のときだけ）、
オーラ、解決済みリンクのカード、今のリンクのカード、追放、墓地（watery grave の再プレイ）、今の攻撃の起動能力。

**エンジンへの帰結（判断点の規則）**

| 状況 | 聞くか |
|---|---|
| INSTANT（一番上が ATTACKSTEP / DEFENDSTEP） | 聞かない（両者パス） |
| INSTANT（それ以外） | その人に「出せるもの」（§4.4 の HasPlayableCard）があれば聞く。無ければパス |
| M・手番・AP≥1・層なし | 必ず聞く（パス＝ターン終了の試み） |
| M・手番・AP=0 | 出せるものがあれば聞く。無ければパス（→ ENDTURN） |
| M・手番・層=RESOLUTIONSTEP | AP≥1 なら必ず聞く。AP=0 なら出せるものがあれば聞く |
| B | ヒーローが対象なら必ず聞く（出せる手札が無くても。Gravy は装備で常にブロックできる）。Ally が対象ならパス |
| A | 必ず聞く |
| D | 必ず聞く（Ally が対象のときも D の窓は来る [実機 E3]） |
| P | ForcedPitchIndex>=0 なら自動ピッチ（聞かない）。それ以外は聞く |
| ARS | 手番の手札が 1 枚以上でアーセナルが空なら必ず聞く |
| PDECK | §3.4 の条件で聞く |
| プロンプト | 選択肢 1 つで AutopassPhaseWithOneOption のものは自動。§4.6 の「全部同じ」も自動 |

「出せるもの」の判定は **Talishar の `IsPlayable` そのもの**で、実際に払えるか・対象があるかは見ない（§12.1）。
エンジン側の「合法手」と一致させる必要がある。とくに:
- Compass of Sunken Depths（Instant、{t}）: 未タップなら常に出せる（CD:3161-3171 の IsPlayRestricted はタップだけを見る）。
- Gravy の英雄能力: 未タップかつ Gold を 1 個以上持つとき（CD:3152-3160）。
- Dead Threads: 未タップかつ今ターン Ally が自分の墓地に置かれた（CD:3183-3184）。
- Sawbones（場）: 未タップなら Instant が常に出せる（CD:1917-1922）。Chum・Anka（場）: 未タップかつ（手番で AP≥1 かつ攻撃可）か（Instant が出せるフェイズで手札に watery grave がある）（CD:1911-1916）。
- Goldkiss Rum: ジェムが既定 0（CD:3889-3899、ItemAbilities.php:27-33）なので**数えない**。
- Fearless Confrontation（手札の Instant 起動「これを捨てる」）: 攻撃がある時に出せる（カード側の IsPlayRestricted。B2 参照）。

### 4.5 誘発の順番

[コード] CL:488-506、GL:3504-3609、NL:1739-1755。

```
AddTriggersToStack():
  PRETRIGGER を手番・非手番で数える
  両方にある → 手番に CHOOSETRIGGERS（"Mine,Theirs"）を聞く（パス = "Mine"、NL:1736-1738）
  片方だけ → "Theirs" を渡す（聞かない）
TRIGGERORDERING(答え):
  first = 答えが "Mine" なら defPlayer、"Theirs" なら mainPlayer、second = 他方
  first の PRETRIGGER を TRIGGER にして積み、次に second の分を積む → **second の誘発が上（先に解決）**
  ※ "Mine" = 手番の誘発が先に解決
  各プレイヤーの中の順:
    その人の誘発の「カード ID の種類」が 2 以上で、TriggerOrderIrrelevant でなければ ORDERTRIGGERS で並べ替えを聞く
    （パス = そのままの順。NL:1739-1755）
    それ以外は聞かずに、作られた順の**逆**（最後に作られた誘発が一番上）
```

- 同じカード ID の誘発が 2 つ（例: Sunken Treasure を 2 枚でブロック）なら並べ替えは聞かない（種類が 1）。
- Gravy ミラーで 2 種類以上が同時に出うるのは、例えば「Avast Ye! の命中時（効果）」と「Gold-Baited Hook の命中時（効果）」が同じ攻撃に付いたとき（推測。未実験）。
- 誘発が積まれた後の優先権は通常どおり（§4.2）。ただし一番下が ENDPHASE / STARTTURN / CLOSESTEP の間は聞かない。

### 4.6 プロンプトの自動選択（ProcessSpecificCardMacros、PM:296-487）

Gravy ミラーで効くもの:
- `CHOOSEMULTIZONE` で `MINCOUNT-n` の n が選択肢数と同じ → 全部を選ぶ（PM:303-330）。
- `EffectContext` が `gravy_bones_shipwrecked_looter`（英雄能力の「Gold を破壊」）で、選択肢が全部同じカード → 先頭を選ぶ（PM:351-388）[実機 E4: Gold 1 個なら聞かれない]。
- `InterchangeableChoices`（PM:264-294）: 同じゾーン（手札・墓地・アイテム・Ally など）で、uid 以外の状態が同じ選択肢だけなら先頭を選ぶ。
  ただしその uid を層・効果・チェイン・クラス状態のどこかが参照していたら聞く。`CHOOSEHAND` にも同じ規則（PM:396-401）。
- `MULTICHOOSE*`（MAY でない）で最小数＝選択肢数 → 全部（PM:402-409）。
- `AutopassPhaseWithOneOption`（PM:489-508）: `BUTTONINPUT`、`CHOOSEMULTIZONE`、`CHOOSEHAND`、`CHOOSENUMBER`、`CHOOSECHARACTER` など、選択肢 1 つなら自動。
  **`MAYCHOOSE*`（パスできる選択）と `YESNO` は 1 つでも聞く。**

---

## 5. コストの支払い

### 5.1 プレイの手順（PlayCard 1 回目 → 決定キュー → PlayCard 2 回目）

[コード] NL:2662-3171。

```
入力（mode 27 手札 / 3 装備・英雄 / 24 Ally / 10 アイテム / 36 墓地 / 5 アーセナル）
  IsPlayable で検査 → ゾーンから取り除く（手札・墓地は即座に。Ally は状態=1、アイテムは使用回数-1）
PlayCard 1 回目（dynCostResolved = -1）:
  解決ステップ中の近道（§12.5）
  AddLayer(カード)（NL:2771-2786）、ENDTURN 層があれば RESUMETURN に
  決定キューに: 追加コストの前段（AddPrePitchDecisionQueue）→ 可変コスト → 対象の宣言（GetLayerTarget）
              → **攻撃対象の宣言**（手番のときだけ GETTARGETOFATTACK、§6.1）→ RESUMEPAYING
RESUMEPAYING → PlayCard 2 回目:
  resources[1] += コスト（AbilityCost か CardCost＋修正）
  resources[0] < resources[1] なら turn[0]="P" で止まる（NL:2889-2900）
  P で手札を 1 枚ピッチするたび（mode 27）: resources[0] += ピッチ値、ピッチゾーンへ、PitchAbility（ピッチ時の誘発）（NL:2880-2887）
  足りたら resources[0] -= resources[1]（余りは浮く）、turn[0] を元に戻す（NL:2901-2913）
  起動能力なら ここで「装備／Ally の追加コスト」（EquipPayAdditionalCosts / AllyPayAdditionalCosts：タップ等）（NL:2934-2935）
  AP の支払い（NL:3080-3091）
  各種カウンター（§11）、PayAdditionalCosts（捨てる・破壊する等）（NL:3159）
  墓地からなら墓地から取り除く（NL:3168-3177。実際は入力時に既に除いている扱い）
  プレイ時の誘発（CardPlayTrigger、オーラ・キャラクターのプレイ時）
  RESUMEPLAY → 層のパラメータを確定 → 優先権（§4.2）
```

- **資源は「払うべき額」まで 1 枚ずつ**。浮き資源で足りればピッチしない [実機 E4: 浮き 1 で Riggermortis（コスト 1）を墓地から出すと P にならない]。
- 余った資源は浮いて、同じターンの次の支払いに使える。ターン終了（FinalizeTurn 5.）で 0 になる。
- P ではパス不可（CanPassPhase、CoL:3191）[実機 E11]。払えないカードを出すと詰む（§12.1）。
- AP の支払いは**資源を払い終えた後**（宣言時ではない）[実機: コスト 1 の攻撃は P の間 ap=1、払うと 0]。

### 5.2 自動ピッチ（AutoPitchForced）

[コード] PM:78-89、PM:171-200。[実機] E16。

```
ForcedPitchIndex(p): P のとき
  手札が空 → -1
  手札の全カードがピッチ値>0 かつ IsPlayable(…, "P") でなければ -1
  available + 合計 < required → -1（足りない：聞く）
  available + 合計 - 最小ピッチ値 >= required → -1（どれかを残せる：聞く）
  それ以外（手札全部が必要）→ 0（手札の先頭をピッチ）
```

手札全部が必要なら、**手札の並び順（先頭から）**で 1 枚ずつ自動でピッチされる（ピッチゾーンの順もこの順）。
1 枚ピッチするたびに再判定（PM のループ）。例 [実機 E16]: 手札 [Riggermortis(2), Sunken Treasure(3)] で Chum（4）→ 2 枚とも自動、浮き 1。

### 5.3 アクションポイントと go again

[コード] NL:3079-3092、CoL:3260-3337、NL:2142-2152。

- AP を使うのは「アクション（A / AA）としてプレイ・起動したもの」で、Instant として出せないもの（NL:3082-3090）。
  Action 起動能力（Gold、Carrion Crown、Mage Master Boots、Gold-Baited Hook、Ally の Attack）も AP を 1 使う。Instant（英雄能力・Compass・Dead Threads・Sawbones の Instant・Goldkiss Rum）は使わない。
- **非攻撃（攻撃にならないもの）の go again** は、その層の解決の最後に `ResolveGoAgain`（Await で予約、NL:5047-5049）で AP+1。
  対象: カードの go again、Mage Master Boots の効果（CS_NextNAACardGoAgain、CoL:3275-3279）、Compass（今ターン最初に墓地から出した watery grave のカード、CoL:3288-3292）。
  Ally を出す（場に出る）ことも「攻撃にならない解決」なので、Compass の go again はここで付く [実機 E4: Riggermortis を墓地から出して AP 0→1]。
- **攻撃の go again** はリンクの解決（FinalizeChainLink、チェインを閉じない場合）で `DoesAttackHaveGoAgain`（CoL:2483-）が真なら AP+1（NL:2134-2152）。
  命中・ダメージの**後**、解決ステップに入る時点。
- 手番以外は AP を得ない（CoL:3021、CoL:3325）。

### 5.4 追加コスト（捨てる・破壊する・タップ）

- 英雄能力（Gravy）: 支払い時に「Gold を 1 個破壊」（必須）と英雄のタップ（CharacterAbilities.php:1379-1388）。Gold が全部同じなら選択は自動（§4.6）。
- Chum・Anka の Instant: watery grave の手札 1 枚を捨てる（`CHOOSEHAND`、NL:3950-3961）。Ally のタップ（AllyAbilities.php:587-603）。
- Ally の起動能力は全部、支払い時に**タップして状態を 2 に戻す**（＝「1 回使ったら使用済み」ではなく「タップ中は使えない」で管理、AllyAbilities.php:601-602）[実機 E3]。
- アイテム（Gold）は資源を払った後に破壊される（ログ「Gold was destroyed」がピッチの後）[実機 E4]。
- 能力の選択が要る Ally（Sawbones・Chum・Anka は「Instant / Attack」）は、起動直後に `BUTTONINPUT`（例 `Instant,Attack`）で選ぶ [実機 E4]。
  出せるのが片方だけなら選択肢 1 つで自動。

---

## 6. コンバットチェイン

### 6.1 攻撃の宣言と対象

[コード] NL:3830-3914、NL:4807-4834。[実機] E3、E3b。

- 対象の候補: 相手ヒーロー（`THEIRCHAR-0`）と相手の各 Ally（`THEIRALLY-i`）。Chum の効果がある間はその Chum（複数あればそれら）だけ（NL:3887-3897）。
- 候補が 2 つ以上 → `CHOOSEMULTIZONE`（「Choose a target for the attack」）を手番に聞く。1 つ → 聞かずに決まる（NL:3899-3907）。
- 対象の宣言は**コストの支払いより前**（§5.1）。対象は層に「ゾーン-uid」で保存され、攻撃の層が解決した時に初めてチェインの状態
  （CCS_AttackTarget）へ写す（NL:3807-3828）。解決前に対象の Ally が場を離れていたら対象から外れる。
- 攻撃の層が解決: `AddCombatChain`（CoL:262）でチェインの先頭に載る → AA なら ATTACKSTEP 層（NL:4950）
  → 攻撃時の処理（`OnAttackEffects`、Ally の `AllyAttackAbilities`）→ カードのプレイ能力（「攻撃時」の効果）
  → ATTACKSTEP は自動パス → B。
- Ally の攻撃もチェインの先頭（index 0）に Ally のカード ID で載る（「攻撃の代理」）。Ally 自体は Ally ゾーンに残る。

### 6.2 ブロック（B）

[コード] CD:1778-1869、NL:57-71、NL:1814-1819、CoL:262-281。[実機] E2、E7。

- B で出せるもの: 手札のうち防御値が -1 でないカード（`BlockValue > -1`、CD:1869）、未破壊・未ブロックの装備（mode 3）。
  - **防御リアクション（Blood in the Water）は B では出せない**（CD:1869 の分岐で DR は除かれ、最後の switch で D 以外は偽）[実機 E7]。
  - Ally のカード（Anka・Chum・Riggermortis・Sawbones・Scooba）、Riches（Gem）、英雄、Compass は防御値 -1 でブロックできない。
  - Mage Master Boots は防御 0 でもブロックできる（-1 でないので）。
  - アーセナルからはブロックできない（CD:1849）。
- ブロックは 1 枚ずつ（入力ごとに即座にチェインへ。層なし）。B でパスすると確定: `AddLayer("DEFENDSTEP")`、防御時の効果（`OnBlockResolveEffects`）、
  誘発（Sunken Treasure など）が DEFENDSTEP の上に積まれる → 優先権は手番から（§4.2）。
- **Ally が攻撃対象のとき**: B は自動パス（PM:41-47）、D で防御リアクションも出せない（CD:1827-1828）。つまり Ally は守れない。
  ただし D の窓自体は来る（Instant は出せる）。
- ブロックした装備は `[+6]=1`（チェイン上）になり、チェインが閉じるまで再ブロック不可（CD:1779）。閉じると 0（CC:1629-1637）。

### 6.3 リアクションの窓（A・D）

[コード] NL:1809-1841、CL:4356-4362。[実機] E6。

```
DEFENDSTEP 解決 → A（手番）
A でパス: turn[2]=="D"（直前に D がパス）なら解決へ、そうでなければ D（非手番、turn[2]="A"）
D でパス: turn[2]=="A" なら解決へ、そうでなければ A（turn[2]="D"）
A / D で何か出す → 層 → 優先権（出した本人から）→ 解決後 FinalizeAction: D なら A に戻して手番から（turn[2]=""）
```

- つまり**連続した 2 回のパス（A→D または D→A）**でリンクの解決へ進む。間に何か解決すると A からやり直し [実機 E6: DR の解決後 A（手番）→ D → 解決]。
- 防御リアクションは解決時にチェインへ載り（防御カード扱い）、「防御時」の誘発（Blood in the Water）は TRIGGER 層になる [実機 E6]。
- Gravy ミラーに攻撃リアクション（AR）は無い。A で手番が出せるのは Instant（英雄能力・Compass・Sawbones の Instant・Goldkiss Rum・Fearless Confrontation の起動など）。

### 6.4 ダメージ計算とリンクの解決

[コード] NL:1843-1972、NL:1974-2124、CoL:702-900。[実機] E2、E3、E7、E8。

```
BeginChainLinkResolution: turn[0]="M"、RESOLVECHAINLINK
ResolveChainLink():
  EvaluateCombatChain(総攻撃力, 総防御力)
  対象ごと（ヒーローは最後に回す）:
    Ally: 与える = max(0, 攻撃力 - 防御力)（対象が 1 つのとき）→ Ally の軽減 → Ally のライフを直接減らす
          → RESOLVECOMBATDAMAGE("n,ALLY")
          ライフ 0 以下の Ally は CHECKALLYDEATH で破壊（墓地へ）[実機 E3: 6 点で Chum（6）が即座に墓地]
    ヒーロー: DamageTrigger(def, 攻撃力 - 防御力, "COMBAT") → DEALDAMAGE → TAKEDAMAGE → DealDamageAsync → FINALIZEDAMAGE
          → RESOLVECOMBATDAMAGE("-,HERO")
ResolveCombatDamage(n):
  FINALIZECHAINLINK 層を一番上に（無ければ）
  命中（n>0）なら: 命中カウンター、チェイン上の自分のカードの命中時誘発（AddOnHitTrigger）、効果の命中時（AddEffectHitTrigger…）、
                   英雄・アーセナル・オーラ・アイテムの命中時 … → いずれも TRIGGER（PRETRIGGER）
  命中しなければ NonHitEffects
  currentPlayer = main
```

- 0 点でも DEALDAMAGE の経路は通る（ログ「took 0 damage」）。命中は `damage > 0`。
- ダメージの後、FINALIZECHAINLINK 層（＋命中時の誘発）に対して手番から優先権 [実機]。
- **致死**: ヒーローのライフが 0 以下になると、その入力の処理中に OVER（命中時の誘発などは解決しない）[実機 E8]。

### 6.5 リンクの終わり（FinalizeChainLink）と解決ステップ

[コード] NL:2126-2272。

```
FinalizeChainLink(閉じる=false):
  go again なら AP+1（§5.3）
  解決ステップの誘発（ResolutionStep*Triggers）
  今のリンクのカードを chainLinks に移す（墓地へは送らない：GY 行きは「まだチェイン上」=1 で残る）
  CleanUpCombatEffects（このリンクで使った効果の回数を減らす／消す）
  ChainLinkResolvedEffects: 攻撃した Ally のライフが 0 以下なら破壊（CoL:1521-1531）
  combatChain = []、ResetChainLinkState（「The chain link was resolved.」）
  ENDTURN が無ければ RESOLUTIONSTEP 層を一番上に（NL:2266-2271）
```

- 解決ステップ: 手番は M（AP があれば攻撃をプレイして次のリンク、無ければ Instant か パス）、相手は INSTANT。
- 次の攻撃をプレイすると RESOLUTIONSTEP 層は即座に消える（`EndResolutionStep`、NL:2768-2770、NL:5241-5267）。チェインは続く（`links` が増える）[実機 E7]。
- 手番がパス → 相手 → 相手もパス → RESOLUTIONSTEP が解決 → `ResetCombatChainState`（チェインを閉じる）→ M [実機 E2]。
- 非攻撃アクションや装備の Action 能力を解決ステップで出すと**近道（パス扱い）**になる（§12.5）。

### 6.6 チェインが閉じるとき（ResetCombatChainState）

[コード] Constants.php:610-650、CC:1599-1640、CoL:1675-1770。[実機] E7。

```
ResetCombatChainState():
  CombatChainCloseAbilities（各カードの閉鎖時）、CombatChainClosedTriggers
  Await ClearCombatChain           # 下の 1. を決定キューに予約（すぐには動かない）
  CombatChainClosedCharacterEffects  # 2. 防御側の装備の後始末（即座）
  …、RemoveEffectsFromCombatChain、RemoveThisLinkEffects
  Await CloseCombatChain           # 3.
1. ClearCombatChain（CC:1599-1627）: リンク順・リンク内の順（攻撃カード→防御カード）に、「まだチェイン上」のカードを行き先（通常は持ち主の墓地）へ。
   攻撃の代理（index 0 で AA でないもの = Ally の攻撃）は飛ばす。トークンは飛ばす。
2. 装備（CoL:1675-1770）: リンクごとに防御側の装備について
     Battleworn（Gold-Baited Hook）→ 防御カウンター -1（破壊はしない）
     Blade Break（Carrion Crown、Dead Threads）→ 破壊（墓地へ。キャラクター配列から抜ける）
3. CloseCombatChain（CC:1629-1640）: 防御側の装備の [+6] を 0、chainLinks を空、EndResolutionStep
```

- **墓地の順**: Blade Break の装備（2.、即座）が先、チェインのカード（1.、予約）が後 [実機 E7: p2 の墓地 = [carrion_crown, sunken_treasure_blue]]。
- 閉じた後は `turn[0]="M"`、currentPlayer=main。
- 攻撃の対象がいなくなった（MISSINGTARGET）攻撃は、チェインに載らずに閉じる（NL:4910-4944）。Gravy ミラーでは
  「対象の Ally が攻撃の解決前に場を離れた」場合に起こりうる（推測。未実験）。

---

## 7. Ally 一般

[コード] AllyAbilities.php:3-180、AllyAbilities.php:520-603、NL:389-398、CD:1787-1803、CD:1911-1922、CD:3185-3196。

- **場に出る**: Ally カードは非攻撃の解決で `PlayAlly`（`ResolvePermanent` 経由）。状態=2、ライフ=基本値、タップ=0、使用回数=1（AllyAbilities.php:37-52）。
  墓地から（Gravy の watery grave）でも同じ。**出たターンから攻撃・起動できる**（召喚酔いなし）[実機 E4]。
- **ライフ**: `[+2]`。ダメージは直接減らす（ヒーローのような DEALDAMAGE の決定キューは通らない）。0 以下で破壊。
  ターン終了時（PassTurn の先頭）に**両者の Ally のライフを全回復**（AllyAbilities.php:537-550）。
- **起動**（mode 24）: 入力時に状態=1 にし、支払い時にタップして状態=2 に戻す（§5.4）。
  使えるかは「タップしていないか」（CD:3185-3196 の IsPlayRestricted、CD:1911-1922）と、Attack ならアクションの条件（手番・M・AP≥1）。
- **攻撃**: Ally のカード ID がチェインの index 0 に載る。攻撃力は Ally の攻撃力（`PowerValue`）。攻撃コストは能力のコスト
  （Riggermortis・Sawbones・Anka {r}、Scooba {r}{r}{r}、Chum 0）。B・A・D の流れはカードの攻撃と同じ（Ally が対象なら B なし）。
  チェインが閉じても Ally は墓地へ行かない（攻撃の代理は飛ばす）。
- **攻撃した Ally のダメージ**: 攻撃中の Ally がライフ 0 以下ならリンク解決時に破壊（CoL:1521-1531）。
- **攻撃対象になった Ally**: 守れない（§6.2）。ダメージは max(0, 攻撃力 − 防御力)（対象が 1 つ）。ライフ 0 以下で即座に破壊。
- **破壊**（`DestroyAlly`、AllyAbilities.php:87-117）: 破壊時の能力 → 墓地へ（トークンでなければ。Ally の墓地カウンター +1）→ Ally ゾーンから抜く（以降の index が詰まる）。
  watery grave の Ally が場から墓地へ行くと **WATERYGRAVE の誘発**（CS:876-878）が積まれ、解決で墓地のそのカードを**裏向き**にする（CL:3952-3958）。
  裏向きのカードは墓地から出せない（CD:4240）。誘発が解決するまでは表向き（推測: その間の優先権で墓地から出し直せる）。
- 攻撃中の Ally がダメージ前に場を離れたらチェインを閉じる（AllyAbilities.php:98-100）。

---

## 8. ゾーンとカードの移動

### 8.1 プレイしたカードの行き先

| 種類 | 解決時 | 根拠 |
|---|---|---|
| 攻撃アクション（AA） | チェインへ。チェインが閉じたとき持ち主の墓地 | NL:4920、§6.6 |
| 非攻撃アクション（A） | 解決後に墓地（`ResolveCard`） | NL:5059 |
| Ally（A - Ally） | Ally ゾーン | `ResolvePermanent` |
| オーラ（Loan Shark） | オーラゾーン | 同上 |
| Block（Sunken Treasure） | M でプレイ不可（コスト -1）。ブロックとピッチだけ | cards.json |
| Gem（Riches） | ピッチだけ | cards.json |
| 防御リアクション | 解決でチェインへ（防御カード）。閉じたら墓地 | §6.3 |
| 装備の Action 能力で自分を破壊するもの（Carrion Crown、Mage Master Boots） | 墓地（キャラクター配列から抜ける） | CoL:2868-2904 |
| トークン（Gold、Goldkiss Rum） | 場を離れたら消える（墓地へ行かない） | CS:825 |

### 8.2 移動の細則

- 手札: 引いたカードは末尾に追加（CoL:4170）。取り除くと詰める。
- 山札: `[0]` が一番上。下へは末尾に追加（Classes/Deck.php:141-147）。**山札が空で引くと何も起きない**（負けない。CoL:4157）。
- 墓地: 末尾に追加（CS:967-972）。向きは `[+2]`（`"-"` 表、`"DOWN"` 裏）。
- ピッチゾーン: 末尾に追加。終了時に §3.4。
- アーセナル: 終了時に手札から 1 枚裏向き（ARS）。アーセナルからのプレイは mode 5。
- 装備・Ally・アイテムが場を離れると配列から抜け、後ろの index が詰まる（Snapshot の `char`・`allies`・`items` も短くなる）[実機 E7: Carrion Crown 破壊で char が 5 枚]。

### 8.3 「墓地に置かれた」を数える仕組み（AddGraveyard、CS:797-903）

`AddGraveyard(card, player, from, …)` を通る移動だけが数える。順に:

1. **Gravy の「青が墓地に置かれた」フラグ**: 持ち主の英雄が Gravy で、カードが青で、まだ無ければ currentTurnEffects に
   `gravy_bones_shipwrecked_looter`（プレイヤー=持ち主）を足す（CS:812-814）。トークン・刹那のチェックより**前**なので、
   この関数に来た青は必ず数える。経路: 捨てる、チェインの閉鎖、非攻撃アクションの解決、山札から墓地（Chart the High Seas、Call to the Grave など）、Ally の破壊、Blade Break 等。
   ピッチゾーン → 山札は通らない（数えない）。
   効果: watery grave のカードを墓地から出せる（CD:4243-4246。英雄が `SearchCharacterActive` = 生きている必要）。ターン終了で currentTurnEffects ごと消える。
2. Instant が置かれた数（CS_NumInstantsPutInGrave）。
3. トークン・刹那 → ここで終わり（墓地へ行かない）。
4. **Ally が置かれた数**（CS_NumAllyPutInGraveyard、CS:826-828）: Dead Threads の条件（CD:3183-3184）。
5. カード固有の処理 → 墓地へ追加 → `CS_CardsEnteredGY` +1。
6. watery grave のカードが**場（PLAY）から**来たら WATERYGRAVE 誘発（CS:876-878）。
7. 場のキャラクター・Ally・オーラの「墓地に置かれたとき」能力。

- 山札からデッキ外へ「アクション・装備の効果で表向きに」置かれたとき Back Alley Breakline の誘発（CS:802-805。B2）。

---

## 9. ダメージと軽減

[コード] CoL:702-900、GL:1667-1690、CoL:3450-3522。

```
DamageTrigger(player, dmg, type, source) → 決定キュー: PASSPARAMETER, DEALDAMAGE
DEALDAMAGE: Ally なら DamageAlly（直接）。ヒーローなら TAKEDAMAGE → DealDamageAsync
DealDamageAsync:
  dmg = max(dmg, 0)
  preventable = CanDamageBePrevented（Gravy ミラーのカードは全部軽減可能）
  dmg>0 なら currentTurnEffects と チェインのダメージ修正を足す
  軽減可能なら: 「次のダメージを全部防ぐ」系（ConsumeDamagePrevention）→ 0
  オーラ・チェイン・層の「受けるダメージ」能力（選択なし）
  FINALIZEDAMAGE を予約
  dmg>0 なら AddDamagePreventionSelection: 軽減に使える物の一覧（GetDamagePreventionIndices: オーラ、装備のワード、アイテム、
           currentTurnEffects（Sawbones の効果など））→ CHOOSEMULTIZONE → PROCESSDAMAGEPREVENTION（1 つずつ、残りがある限り）
FinalizeDamage: 被ダメージのカウンター、攻撃した Ally の与ダメ、PlayerLoseHealth（ライフを減らす、CS_HealthLost）
```

- 軽減の選択は**候補があるときだけ**聞く（候補 1 つなら AutopassPhaseWithOneOption で自動。§4.6）。Gravy ミラーで候補になるのは Sawbones の Instant の効果
  （「次にあなたかパイレーツが受けるダメージを 1 軽減」）くらい（B2）。
- ライフ 0 の判定: 決定キューが空になったとき（CL:519-528）。両方 0 以下なら引き分け（winner=0）。
- 英雄が場を離れたらライフを全部失う（CoL:2918-2921。通常起きない）。

---

## 10. トークンとアイテム

[コード] ItemAbilities.php:4-75、ItemAbilities.php:292-310、NL:160-168、SEA:1207-1249。

- **生成**: `PutItemIntoPlayForPlayer`。アイテム配列の末尾に追加（状態 2、使用回数、uid、ジェム）。Gold を作ると **CS_NumGoldCreated** +n（ItemAbilities.php:64-66。
  Loan Shark・Gold-Baited Hook の「今ターン Gold を作った／奪った」）。破壊済みの Hook を戻す処理（UndestroyHook）もここ。
- **奪う**（Gold-Baited Hook の命中時「Gold を奪う」）: `StealItem`（ItemAbilities.php:292-）。奪った側の CS_NumGoldCreated +1。
- **起動**（mode 10）: 入力時に使用回数 -1 → PlayCard（from=PLAY）。Gold は「Action - {r}{r}, 自分を破壊: 1 枚引く、go again」。
  AP を 1 使い、解決で go again（AP+1）[実機 E4]。Gold の破壊は資源の支払いの後。
- **Goldkiss Rum**: 「Instant - 英雄をタップ, 自分を破壊」。英雄がタップ中なら使えない（CD:3230-3232）。Gravy の英雄能力とタップを取り合う。
  自動パスの判定では数えない（§12.3）。
- アイテムの状態はターン開始時に両者とも 2 に戻る（CoL:368-373、CoL:389-395）。アイテムのタップは手番の終わりに解除（EndTurnUntap）。
- トークンは墓地へ行かない（CS:825）。山札の下などへ行くときも消える（`TokenCeasesToExist`、Classes/Deck.php:143）。

---

## 11. ターン単位の状態

### 11.1 currentTurnEffects

- 1 件 = [効果 ID, プレイヤー, 付く先の uid, 残り回数]。ターンの終わり（FinalizeTurn 9.）で全部消える（nextTurnEffects のうち今ターン分だけ入れ直す）。
- 戦闘の効果はリンク解決時に `CleanUpCombatEffects`（NL:2274-2326）が回数を減らし、0 で消す。
- Gravy ミラーで共通の流れに関わるもの: `gravy_bones_shipwrecked_looter`（青が墓地に置かれた、§8.3）、`mage_master_boots`（次の非攻撃アクションに go again の目印。
  実体は CS_NextNAACardGoAgain、CoL:3275-3279）、`chum_friendly_first_mate_yellow`（攻撃対象の強制、NL:3887-3897）、`anka_drag_under_yellow`（相手のドローで捨てさせる、CoL:4189-4199）、
  `sawbones_dock_hand_yellow`（ダメージ軽減）。中身は B2。

### 11.2 クラス状態（`$CS_*`、プレイヤーごと）

すべてターン交代で既定値に戻る（§3.2）。増える場所:

| 名前 | 増える時 | 根拠 | 使う所（Gravy ミラー） |
|---|---|---|---|
| NumCardsDrawn | 1 枚引くたび（開始時の初手は 0 に戻す） | CoL:4171、GL:2115 | — |
| NumCardsPlayed | プレイ・起動のたび（支払い後） | NL:2939 | — |
| NumActionsPlayed | A/AA（Instant 扱いでない）のプレイ | NL:3097 | — |
| NumNonAttackCards | 非攻撃アクションのプレイ | NL:3092-3096 | — |
| NumAttackCards | 攻撃アクションのプレイ、または B でブロックに使った | NL:3133-3135、NL:3161-3164 | — |
| NumAttacks / NumTimesAttacked | 攻撃したとき（AA として解決） | NL:3180、NL:4964 | — |
| NumBluePlayed / NumRedPlayed | 青／赤のカードのプレイ（場の起動・Instant を除く） | NL:3110-3111 | — |
| ActionsPlayed / NamesOfCardsPlayed | プレイしたカード ID の列 | NL:3003-3022 | — |
| NumWateryGrave | watery grave のカードを墓地からプレイ | NL:2942 | Compass の go again（==1 のとき） |
| NumAllyPutInGraveyard | Ally が墓地に置かれた（トークン除く） | CS:826-828 | Dead Threads |
| CardsEnteredGY | 墓地に置かれた | CS:865 | — |
| NumGoldCreated | Gold を作った・奪った | ItemAbilities.php:66、ItemAbilities.php:298 | Loan Shark、Gold-Baited Hook |
| NextNAACardGoAgain | Mage Master Boots | CoL:3275-3279 | 次の非攻撃アクションに go again |
| DamageTaken / HealthLost / DamageDealt | ダメージ・ライフ減少 | CoL:869、CoL:1230 | — |
| HitCounter | 命中 | NL:2003 | — |
| LastAttack | リンク解決時の攻撃カード | NL:2259 | — |

チェインの状態（`$CCS_*`、Constants.php:493-）はリンクごと（ResetChainLinkState）・チェインごと（ResetCombatChainState）に戻る。
攻撃対象（CCS_AttackTarget）、go again を得たか（CCS_CurrentAttackGainedGoAgain）、与えたダメージ（CCS_DamageDealt）など。

---

## 12. Talishar 特有の挙動（紙のルールと違う・簡略化している所。エンジンはこれに合わせる）

### 12.1 払えないカードもプレイできる（P で詰む）[実機 E12]

`IsPlayable`（CD:1735-）は資源が足りるかを見ない。手札 [Chum（4）, Avast Ye!（3）] で Chum を出し、Avast をピッチすると
P・手札 0・資源 3/4 で止まり、パスもできない（CanPassPhase、CoL:3191）。実際の Talishar では「元に戻す」で抜ける。
**エンジン**: Talishar の合法手の集合（判断点の照合）には「払えないプレイ」も入る。記録（record.py）はこれを選ばないこと。
学習・探索では払えないプレイを合法手から外すラッパーが要る（エンジン本体は Talishar と同じ集合を返し、外すのはラッパー。DESIGN.md §3-4 に合わせる）。

### 12.2 PDECK でパスすると山札に空のカードが入る [実機 E5]

`PassInput` の PDECK 分岐（NL:1777-1784）が「ピッチ配列の要素数」（1 枚 2 要素）回 `PitchDeck(…, 0)` を呼ぶので、
2 枚なら 2 枚を戻したあと空文字 `""` を 2 つ山札の下に足す（`RemovePitch` が空を返し、`AddBottom` がそのまま足す、CS:404-413）。
**エンジン**: PDECK のパスは合法手に含めない（record.py は既に除外している: `record.py:30`）。

### 12.3 Goldkiss Rum は自動パスの判定に数えない

アイテムのジェムの既定値が 0（CD:3889-3899）で、`HasPlayableCard` は「ジェム追跡アイテム」をジェム≠0 のときだけ数える（PM:546-552）。
Goldkiss Rum しか出せるものが無いプレイヤーは INSTANT・AP 0 の M で自動パスされる（聞かれない）。一方、聞かれた時には合法手に入る。

### 12.4 Ally を守れない

Ally が攻撃対象だと B は自動パス（PM:41-47）、D で防御リアクションも出せない（CD:1827-1828）。紙のルールでは防御できる。
コメント（NL:1940-1943）では「対象が 1 つなら防御カードが Ally を守る」計算になっているが、実際には防御カードを出す手段が無い。

### 12.5 解決ステップでの非攻撃アクション・Action 能力は「パス」になる [実機 E14、E15]

RESOLUTIONSTEP 中に手番が Instant でない非攻撃アクションをプレイすると（NL:2722-2741）:
カードを手札の元の位置に戻し、「保留中の非攻撃アクション」（CS_PendingNAACard）に記録し、手番がパスしたことにする。
相手もパスしてチェインが閉じると、その入力の後の ProcessMacros が保留中のカードを自動でプレイする（PM:142-165）[実機 E14: Portside Exchange]。
装備・アイテムの Action 能力（Gold-Baited Hook、Mage Master Boots、Carrion Crown、Gold）は（NL:2742-2759）使用を戻して**ただのパス**になる
（起動されない）[実機 E15: Hook はタップされない]。
**エンジン**: 解決ステップの M で「非攻撃アクションのプレイ」「装備・アイテムの Action 能力」はパスと同じ遷移（＋前者は保留の記録）。
A の合法手の列挙では、これらがパスと同じ結果になることに注意（重複）。保留が自動で出るのは「M・手番・AP>0・RESOLUTIONSTEP なし」の ProcessMacros の時点。

### 12.6 「攻撃時」の効果は誘発ではない [実機 E6、E7]

Jittery Bones・Saltwater Swell・Murderous Rabble・Golden Tipple の「When this attacks」は、攻撃の層が解決してチェインに載った直後の
プレイ能力（`PlayAbility`、NL:5035）として、ATTACKSTEP 層が積まれた状態で処理される。誘発の層・優先権は無い。
ただし中の選択（MAYCHOOSEMULTIZONE 等）は聞かれる。Ally の攻撃時（Scooba）は `AllyAttackAbilities`（NL:5017-5021）。詳細は B2。

### 12.7 チェイン上のカードは閉じるまで墓地へ行かない

紙のルールでも同じだが、Talishar ではリンクの解決時に「GY 行き」のカードを `chainLinks` に残し（NL:4720）、閉鎖時の予約処理で墓地へ送る。
そのため Gravy の青フラグ（§8.3）・墓地の枚数は**チェインが閉じた時点**で変わる。Blade Break の装備はチェインのカードより先に墓地へ（§6.6）。

### 12.8 非手番のタップは自分のターンが終わるまで残る [実機 E17]

アンタップは手番の終了時だけ（EndTurnUntap）。紙のルールと同じだが、Compass・Gravy の英雄能力・Chum/Anka/Sawbones の Instant を
相手のターンに使うと、自分のターンには使えないことに注意。

### 12.9 その他

- 攻撃を宣言した後でも、対象の宣言はコストの支払いより前（§6.1）。払えずに詰む場合も対象は決まっている。
- 層が 1 つ解決するたびに優先権は手番から（相手が出した層の解決後も）。紙のルール（解決後は手番から）と同じ。
- 先攻 1 ターン目の終了時に非手番も知性まで引く（§2）。
- `currentTurn` は「先攻のターンが終わるたびに +1」（先攻の 1 ターン目 = 0、後攻の 1 ターン目 = 1、先攻の 2 ターン目 = 1、…）。
- 誘発の順番の既定: 同じプレイヤーの誘発は「最後に作られたものが先に解決」、両者にあれば手番が選ぶ（パス = 手番の誘発が先）。

---

## 13. 他の文書との関係・未確認点

- A の `docs/TALISHAR_PROTOCOL.md` は、この文書を書き終えた時点ではまだ無かった（`docs/` に `card_texts_raw.txt` のみ）。照合はできていない。
- runner.php の Snapshot の `layer_players` は `Stride(array_slice($layers, 1), 7)` なので、**最後の層のプレイヤーが落ちる**
  （層が 1 つなら空、2 つなら 1 つだけ）。`layer_cards` は実は層のパラメータ（`$layers[i+2]`：カードの層なら `from|…`、誘発なら誘発元 ID）。
  照合に使うなら A に直してもらう必要がある。
- 推測のまま: §4.5 の 2 種類の命中時誘発の並べ替え、§6.6 の MISSINGTARGET、§7 の WATERYGRAVE 誘発の解決前に墓地から出し直せるか、
  §9 の軽減の選択（Sawbones の効果）の実際のプロンプト。

---

## 14. 実機で確かめた入力列（再現手順）

共通: `python3 tools/talishar/make_scenario.py data/decks/gravy_best_1207.json --seed 3` の出力を基に、`first`・`p1.hand`・`p2.hand`・
`p1.allies`・`p2.allies`・`p1.grave`・`p1.auras`・`p2.life` を書き換え、`php tools/talishar/runner.php /tmp/Talishar --serve` に 1 行目シナリオ、以後 1 行 1 入力。
スクラッチの補助スクリプト: `/tmp/agentB1/mk.py`（書き換え）、`/tmp/agentB1/run.py`（要約表示）。seed 3 の山札の上は p1 = Fearless Confrontation, Golden Tipple, Call to the Grave …、
p2 = Murderous Rabble, Golden Tipple, Back Alley Breakline …。入力の `p` はパス（mode 99）では無視され、現在のプレイヤーが使われる。

**E0 開始**: first=1、入力なし → `phase=M cur=1 ap=1 turn=0`、両者 4 枚、ライフ 40、装備 5 個とも状態 2。

**E1 何もしないターン**: `{"mode":99}`×… → M でパス → `INSTANT, layers=[ENDTURN], cur=1`（Compass があるので聞かれる）→ パス → `cur=2` → パス → `ARS cur=1` → パス → `M cur=2 main=2 turn=1`。

**E2 攻撃とブロック**: p1 手札 [saltwater_swell_blue, jittery_bones_blue, sunken_treasure_blue, chart_the_high_seas_blue]、p2 [blood_in_the_water_red, sunken_treasure_blue, portside_exchange_blue, golden_tipple_blue]。
`{"p":1,"mode":27,"name":"saltwater_swell_blue"}` → `P, layers=[saltwater_swell_blue], ap=1`（対象は自動でヒーロー）→
`{"p":1,"mode":27,"name":"sunken_treasure_blue"}`（ピッチ）→ `INSTANT cur=1 ap=0 res=2` → パス → `cur=2` → パス →
`B cur=2, chain=[saltwater]`（攻撃時効果で山札の上の青をピッチ: res 5）→ `{"p":2,"mode":27,"name":"sunken_treasure_blue"}` → `B, chain=[saltwater, sunken]` →
パス → `INSTANT cur=1 layers=[TRIGGER, DEFENDSTEP]` → パス×2 → `A cur=1` → パス → `D cur=2` → パス → 0 点、`INSTANT layers=[FINALIZECHAINLINK]` →
パス×2 → `M cur=1 ap=1 layers=[RESOLUTIONSTEP] links=1`（go again）→ パス → `INSTANT cur=2` → パス → `M`、両者の墓地に各カード。

**E3 Ally で Ally を攻撃**: p1 allies=[riggermortis_yellow]、p2 allies=[chum_friendly_first_mate_yellow]。
`{"p":1,"mode":24,"name":"riggermortis_yellow","zone":"ally"}` → `CHOOSEMULTIZONE opts=THEIRCHAR-0,THEIRALLY-0`、Ally は状態 1 →
`{"p":1,"mode":16,"card":"THEIRALLY-0"}` → `P` → ピッチ → `INSTANT`、Ally は状態 2・タップ 1 → パス → **B は自動パス**で `A cur=1` →
パス → `D cur=2` → パス → 6 点で Chum が即座に墓地、`layers=[TRIGGER(WATERYGRAVE, p2), FINALIZECHAINLINK]`。
**E3b** 同じで対象をヒーロー → `B` が来る。Sunken Treasure でブロック → 3 点。チェインが閉じても Riggermortis は場に残る。

**E4 アイテム・英雄・墓地**: p1 手札 [loan_shark_yellow, sunken_treasure_blue, chart_the_high_seas_blue, jittery_bones_blue]、allies=[sawbones_dock_hand_yellow]、grave=[riggermortis_yellow]。
Loan Shark（コスト 0：即 `INSTANT ap=0`）→ 解決で Gold 2・AP 1 → Sawbones 起動 → `BUTTONINPUT opts=Instant,Attack` → `{"mode":17,"button":"Instant"}` →
`{"p":1,"mode":10,"name":"gold","zone":"item"}` → `P` → ピッチ → Gold 破壊、`ap=0 res=1` → 解決で 1 枚引き AP 1 →
`{"p":1,"mode":3,"name":"gravy_bones_shipwrecked_looter","zone":"char"}` → Gold の選択なしで破壊、英雄タップ → 解決で引いて `CHOOSEHAND` →
`{"mode":16,"card":"3"}`（golden_tipple_blue を捨てる：青）→ `{"p":1,"mode":36,"name":"riggermortis_yellow","zone":"grave"}` → 浮き 1 で払い `INSTANT ap=0` →
解決で Ally 状態 2・タップ 0、**AP 1**（Compass の go again）→ ターン終了で ARS → `{"mode":4,"card":"jittery_bones_blue"}` → 次のターン、p1 の Ally・英雄はアンタップ、2 枚引く。

**E5 PDECK**: p1 手札 [chum, sunken_treasure_blue, riggermortis_yellow, avast_ye_blue]。Chum → Sunken をピッチ（P のまま res 3）→ Riggermortis をピッチ → `INSTANT res=1` →
… ARS でパス → `PDECK cur=1` → `{"p":1,"mode":6,"card":"riggermortis_yellow"}` → 山札の下 = [..., riggermortis, sunken]。
同じ所で `{"mode":99}` → 山札 57 枚、下 = [riggermortis, "", ""]（§12.2）。

**E6 防御リアクション**: p1 [jittery_bones_blue, …]、p2 [blood_in_the_water_red, …]。Jittery（コスト 0）→ パス×2 → `MAYCHOOSEMULTIZONE`（攻撃時効果、層は ATTACKSTEP）→ パス →
`B` → パス → `A` → パス → `D` → `{"p":2,"mode":27,"name":"blood_in_the_water_red"}` → `INSTANT cur=2`（出した本人）→ パス → `cur=1` → パス →
DR がチェインへ、`layers=[TRIGGER]` で `cur=1`（解決後は手番から）→ パス×2 → p2 の `MAYCHOOSEMULTIZONE` → パス → **`A cur=1`**（やり直し）→ パス → `D` → パス → 解決。

**E7 ブロックの制限・Blade Break・2 リンク**: p1 [murderous_rabble_blue, jittery_bones_blue, …]、p2 [blood_in_the_water_red, sunken_treasure_blue, …]。
Rabble → B で `blood_in_the_water_red` は「input had no effect」、`{"p":2,"mode":3,"name":"carrion_crown","zone":"char"}` と Sunken Treasure でブロック →
… 解決ステップで Jittery Bones をプレイ（`links=1` のまま新しいリンク）→ … 閉鎖で p2 の墓地 = [carrion_crown, sunken_treasure_blue]、p2 の char は 5 枚。

**E8 致死**: p2.life=3、Rabble（+3）→ ブロックなし → D でパスした入力の中で `phase=OVER winner=1 life=0`。

**E9 終了フェイズの誘発**: p1 auras=[loan_shark_yellow]（Gold を作らずにターン終了）→ ENDTURN の後、優先権なしで Loan Shark の誘発が解決し
`MAYCHOOSEMULTIZONE`（捨てるか 2 点失うか）、Loan Shark は既に墓地。

**E10 ENDTURN 中の相手の行動**: E1 の ENDTURN で p2 が Compass → `layers=[compass, RESUMETURN] cur=1`（p2 は他に出せず自動パス）→ 解決 → `INSTANT cur=1 layers=[RESUMETURN]` →
パス → `M cur=1`（手番に戻る）→ パス → 再び ENDTURN。

**E11 P でパス**: Chum を出して P で `{"mode":99}` → 「input had no effect」。

**E12 払えないプレイ**: p1 手札 [chum, avast_ye_blue] → Chum → Avast をピッチ → `P hand=[] res=3` で詰み。

**E13 ピッチ時の誘発**: p1 [chum, riches_of_tropal_dhani_yellow, sunken_treasure_blue, avast_ye_blue]。Chum → Riches をピッチ → `layers=[PRETRIGGER, chum]` →
Sunken をピッチ → `layers=[TRIGGER(riches), chum]` → パス×2 → Gold が出る → パス×2 → Chum が場に。

**E14 解決ステップの非攻撃アクション**: Rabble の解決ステップ（AP 1）で `{"p":1,"mode":27,"name":"portside_exchange_blue"}` → ログ「Player 1 passed」、`INSTANT cur=2` →
p2 パス → チェインが閉じ、「Player 1 played Portside Exchange from hand」、`layers=[portside]`。
**E15** 同じ所で `{"p":1,"mode":3,"name":"gold_baited_hook","zone":"char"}` → パス扱い、p2 パスで閉鎖、Hook は未タップ。

**E16 自動ピッチ**: p1 手札 [chum, riggermortis_yellow, sunken_treasure_blue] → Chum の 1 入力で両方自動ピッチ、ピッチ = [riggermortis, sunken]、res 1。

**E17 非手番のタップ**: E10 の後ターン終了まで進める → p2 のターンでも p2 の Compass はタップのまま。
