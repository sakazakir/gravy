# rules_cards_v11_a.md — v1.1 の候補カード（メイン、Ally 以外の前半 16 種）の Talishar での処理

対象（担当 S1）: loot_the_hold_blue、last_ditch_effort_blue、swiftwater_sloop_red、eye_of_ophidia_blue、fiddlers_green_red、sink_below_red、sea_floor_salvage_blue、
cheating_scoundrel_red、violent_gusto_red、exorcism_red、sea_legs_yellow、skeletal_puppetry_blue、scrub_the_deck_blue、loot_the_arsenal_blue、give_no_quarter_blue、restless_bones_blue。
（Ally と装備・色違いは S2 の `docs/rules_cards_v11_b.md`。）

正は Talishar（`/tmp/Talishar`、commit b34ad12b）のコードと実際の挙動。文面（`docs/card_texts_v11_raw.txt`、Violent Gusto・Exorcism・Skeletal Puppetry は文面なし）と違う所は「文面との違い」に書いた。

- 根拠は `ファイル:行`（Talishar の版 b34ad12b のルートからの相対パス）。
- 「実機」は `tools/talishar/runner.php --serve` を `record.py` の `Talishar` クラスから動かして確かめたこと。局面は `make_scenario.py` の `gravy_best_1207.json`・seed 3・先手 p2 を元に
  hand / deck / grave / allies / arsenal / auras / life を書き換えた。入力の略記は v1 の `docs/rules_cards.md` と同じ（`p2:27 名前` = mode 27、「パス」= mode 99、`until M` / `until B` / `until PROMPT` は runner の `{"until":…}`）。
  正規化入力（`{"n":…}`、`docs/TALISHAR_PROTOCOL.md` §4）で答えたものは `n:choose theirgrave chum` のように書く。実機の記号 s1〜s14 は 6 章の一覧。
- 「推測」と書いたものはコードを読んだだけ、または読みも不確か。末尾 5 章にまとめた。
- 対局の骨組みは `docs/rules_core.md`、v1 のカードと共通の仕組み（watery grave、Gravy のフラグ、Gold の全経路、Back Alley の経路、「次の〜攻撃」型の効果、プロンプトの省略規則）は `docs/rules_cards.md` 0 章。ここでは重ねて書かない。

---

## 0. このファイルで新しく出てくる共通の事実（実機で確認）

### 0.1 「次の〜攻撃」型の効果の寿命（v1 の 0.3 (f) の補足）

- 「次の攻撃に +N・go again・命中時〜」を与える効果（Loot the Hold / Loot the Arsenal / Exorcism / Skeletal Puppetry / Cheating Scoundrel の `-BUFF` / Last Ditch Effort の +4）は、
  条件に合う攻撃がチェインに載っている間は currentTurnEffects に**残ったまま**で（命中の誘発の解決後も残る）、その**チェインリンクの解決（FINALIZECHAINLINK の処理、ログ「The chain link was resolved.」）で消える**。
  条件に合わない攻撃のリンクが解決しても消えない。実機: s12（Puppetry と Hook の効果が命中後も残り、リンク解決で消えた）、s1（Loot の効果が Golden Tipple のリンクを越えて残った）、s4（Last Ditch の +4 がリンク解決で消えた）。
- 効果の残り回数（`x.effects` の 4 番目）は 1。Give No Quarter だけ 2（`CardLogic.php:251-252`）。

### 0.2 命中・攻撃時の誘発の順番（ORDERTRIGGERS）

- 同じプレイヤーの別 ID の誘発が同時に 2 つ以上出ると ORDERTRIGGERS（v1 0.2 と同じ）。このファイルのカードで新しく起こる組み合わせ:
  Loot the Hold＋Loot the Arsenal（s1）、Exorcism＋Gold-Baited Hook（s12）、Loot / Exorcism と Avast Ye! / Hook の任意の組（推測: 同じ規則）、Cheating Scoundrel の攻撃時の誘発と Violent Gusto の攻撃時の誘発（推測: 同じ攻撃に両方が付くとき）。
- 選択肢は `ID|プレイヤー;TRIGGER;層の番号|EFFECTHITEFFECT` の並び。`legal` は 2 通りの `order` を出す。パス（既定の順）は**選択肢の並びの最後のものが先に解決**する
  （s12: 選択肢 `gold_baited_hook…,exorcism_red…` → パス → Exorcism が先、次に Hook で Gold。v1 t7 の Avast/Hook も同じ向き）。`order` の `cards` は「後ろほど先に解決」（s1 で `[loot_the_arsenal_blue, loot_the_hold_blue]` → Hold が先）。

### 0.3 新しいプロンプト・入力（記録ツールは扱えた。エンジン側は新規）

| 判断点 | 出るカード | 選択肢と入力 | `legal` の正規化 |
|---|---|---|---|
| `MAYCHOOSEHAND` | Sink Below、Cheating Scoundrel の「負けの置き換え」 | 手札の index（`0,1,…`）＋パス。選択肢 1 つでも聞く | `choose myhand <ID>` / `pass`（s7、s10） |
| `OPT` | Eye of Ophidia | 見た 2 枚を上と下に分けて並べる | `opt` `top`/`bottom`（全順列。2 枚なら 6 通り。s5） |
| `CHOOSEMULTIZONE` の `MYCHAR-0,THEIRCHAR-0` | Scrub the Deck（プレイ時の対象） | 両方とも Gravy のカード ID だが別ゾーンなので自動選択されず必ず聞く | `choose mychar gravy…` / `choose theirchar gravy…`（s5） |
| `MAYCHOOSEMULTIZONE` の `THEIRAURAS-i` | Violent Gusto | 相手のオーラ＋パス | `choose theirauras <ID>`（s11）。**`TALISHAR_PROTOCOL.md` §4 の zone 一覧に `theirauras` が無い**（足すべき） |
| `YESNO`「You're about to lose a wager! …」 | Cheating Scoundrel | YES / NO | `yes` / `no`（s10） |

いずれも `{"legal":true}` が正しく列挙し、`{"n":…}` で進められた。

---

## 1. 一覧表

スタッツは `php tools/talishar/dump_cards.php /tmp/Talishar` の値（Generated*）。「新しい仕組み」はエンジン（v1）に無いもの。

| # | カード | タイプ・クラス | コスト/ピッチ/力/防 | 要約（Talishar の処理） | 判断点 | 新しい仕組み |
|---|---|---|---|---|---|---|
| 1 | Loot the Hold（青） | A、Pirate Necromancer、go again | 0/3/–/3 | 次の Pirate の Ally の攻撃に「ヒーローに命中 → 相手の手札が 1 枚以上なら**先に** Gold、続けて相手が 1 枚捨てる（必須）」。go again は付けない | 命中時: 相手の CHOOSEHAND（1 枚・同じカードだけなら自動）、ORDERTRIGGERS | なし（Avast と同型＋PummelHit） |
| 2 | Last Ditch Effort（青） | AA、Generic | 3/3/4/3 | プレイ時（層の解決）にデッキが 0 枚なら +4 と go again。go again はデッキ 0 なら後からでも付く | なし | なし（条件だけ） |
| 3 | Swiftwater Sloop（赤） | AA、Pirate、High Tide | 2/1/6/2 | High Tide（ピッチゾーンのピッチ 3 が 2 枚以上）で go again。力の +1 は**無い** | なし | なし |
| 4 | Eye of Ophidia（青） | R（Gem）、Generic、Legendary | –/3/–/– | ピッチしたとき誘発 → Opt 2 | OPT | **OPT（デッキの上 2 枚の並べ替え、非公開）** |
| 5 | Fiddler's Green（赤） | B（Block）、Generic | –/1/–/1 | 自分の墓地に置かれたら（どこからでも）誘発 → 3 ライフ得る | なし | **ライフ回復**、「墓地に置かれた」誘発の入口 |
| 6 | Sink Below（赤） | DR、Generic | 0/1/–/4 | 手札 1 枚をデッキの底に置いてよい → 置いたら 1 枚引く | MAYCHOOSEHAND | **MAYCHOOSEHAND**、手札→デッキの底（非公開） |
| 7 | Sea Floor Salvage（青） | A、Pirate、go again | 0/3/–/3 | どちらかの墓地の表向きのカードを裏向きにしてよい → 黄なら Gold（Sunken Treasure の誘発と同じ処理） | MAYCHOOSEMULTIZONE | なし（Sunken Treasure の処理を流用） |
| 8 | Cheating Scoundrel（赤） | A、Pirate、go again | 0/1/–/3 | 次の攻撃アクションカードに +3 と「攻撃時に wager」。今ターン次に wager に負けそうなとき、捨てれば勝ちに変えられる。勝者が Gold | 攻撃時の誘発（層）、負けるとき YESNO → MAYCHOOSEHAND | **wager**（リンクの解決時の勝敗、相手が Gold を得る） |
| 9 | Violent Gusto（赤） | AA、Generic | 2/1/6/3 | ヒーローを攻撃したとき誘発: 相手のオーラを 1 つ選んで持ち主の手札に戻してよい（名前を記録）。命中時、その名前のオーラを全部戻す | MAYCHOOSEMULTIZONE（相手のオーラがあるとき） | **相手のオーラを手札に戻す**（Loan Shark） |
| 10 | Exorcism（赤） | A、Generic、go again | 1/1/–/3 | 次の攻撃（何でも、Ally 含む）に +3 と「ヒーローに命中 → 相手の追放のカードを裏向き」 | 命中時の誘発（層）、ORDERTRIGGERS | なし（命中誘発は実質空振りだが層は作る） |
| 11 | Sea Legs（黄） | AA、Generic | 3/2/6/3 | 手札から墓地へ置かれたら（捨てる・MZADDZONE・Loan Shark など。`$from` に HAND）誘発 → Goldkiss Rum | なし | なし（Goldkiss Rum の生成は v1 にある）、誘発の入口は新規 |
| 12 | Skeletal Puppetry（青） | A、Necromancer、go again | 2/3/–/2 | 次の Ally の攻撃に +1 と go again。**代替コスト**: 手札の Ally を 1 枚捨ててコストを払わずにプレイしてよい（ピッチの前に聞く） | MAYCHOOSEMULTIZONE（手札に Ally があるとき） | **代替コスト**（ピッチ前の任意の捨て札） |
| 13 | Scrub the Deck（青） | A、Pirate、go again | 0/3/–/3 | プレイ時にどちらのデッキかを選ぶ → 解決でそのデッキの上を破壊、黄なら自分に Gold | CHOOSEMULTIZONE（`MYCHAR-0,THEIRCHAR-0`、必ず聞く） | **相手のデッキの上の破壊**、プレイ時の対象 |
| 14 | Loot the Arsenal（青） | A、Pirate Necromancer、go again | 0/3/–/3 | 次の Pirate の Ally の攻撃に「ヒーローに命中 → 相手のアーセナルを 1 枚破壊、したら Gold」。go again は付けない | 命中時: CHOOSEMULTIZONE（アーセナルは 1 枚なので実質自動）、ORDERTRIGGERS | なし（Conqueror のアーセナル破壊と同系） |
| 15 | Give No Quarter（青） | A、Pirate Necromancer、go again | 0/3/–/3 | 今ターン次の 2 枚の watery grave の Ally カード（手札・墓地から）のコスト -3。**コスト 0 の Ally でも 1 回分を使う** | なし | **コスト軽減の継続効果（回数つき）** |
| 16 | Restless Bones（青） | AA、Pirate Necromancer | 2/3/4/3 | 攻撃時: 手札を捨てるかデッキの上を破壊（任意）。watery grave なら go again。**Jittery Bones と同じコード** | MAYCHOOSEMULTIZONE | なし（Jittery Bones と同じ） |

`data/cards.json` に足すときの注意: `dump_cards.php` の `ally_health` は Ally 以外も 20（意味なし）。Eye of Ophidia と Fiddler's Green は `cost: -1`（プレイできない）、Eye は `block: -1`（防御できない）。
Restless Bones は go again を持たない（効果で得る）。Swiftwater Sloop は `high_tide: true`。Eye は `legendary: true`。

---

## 2. カードごと

### 1. Loot the Hold（青、Action）

- Pirate Necromancer、コスト 0、ピッチ 3、防 3、go again（カード自身）。
- **解決**（`CardDictionaries/ArmoryDecks/AGBShared.php:51-54`）: 自分に効果 `loot_the_hold_blue` を足すだけ。選択なし。解決後、カードは墓地（青なので Gravy のフラグ）。
- **当たる攻撃**（`AGBShared.php:32`）: `IsAllyAttacking()`（チェインの攻撃カードのサブタイプが Ally、`CoreLogic.php:3402-3407`）かつ攻撃カードのクラスが PIRATE。
  Avast Ye! と同じ条件（プールの Ally はすべて Pirate）。Golden Tipple などの非 Ally の攻撃では使われず残る（s2）。寿命は 0.1。
- **付くもの**: go again は**付かない**（`CurrentEffectAbilities.php:1820-1826` の go again の一覧に無い。s1 でリンク解決後 AP 0）。
- **命中**: ヒーローが攻撃対象のときだけ（`CardLogic.php:1549-1561` の一覧、`IsHeroAttackTarget`）、層に `TRIGGER loot_the_hold_blue`（EFFECTHITEFFECT）。
  解決（`CurrentEffectAbilities.php:482-486`）: 防御側の手札が 1 枚以上なら**先に**攻撃側に Gold（`PutItemIntoPlayForPlayer`、作成カウント +1）、続けて `PummelHit()`（防御側、必須の CHOOSEHAND「Choose a card to discard」、`CardLogic.php:6-28`）。
  - 手札 0 枚: Gold なし、プロンプトなし（s2）。
  - 手札 1 枚、または同じ状態の同じカードだけ: CHOOSEHAND は自動（v1 0.2）。
  - 文面「捨てる。捨てたら Gold」と違い、Talishar は**捨てる前**に Gold を作る（捨てられなくても手札があれば Gold。手札があれば必ず捨てるので結果は同じ）。
  - 捨て札は DISCARDCARD（`CardDiscarded` も呼ぶ）。防御側の Sea Legs なら防御側に Goldkiss Rum、Fiddler's Green なら防御側がライフを得る、青なら防御側の Gravy のフラグ。
- **公開**: 捨てたカードは墓地へ（ログ「X was discarded」）。
- **実機**: s1（Loot the Hold → Loot the Arsenal → Riggermortis で攻撃、命中 → ORDERTRIGGERS `loot_the_arsenal_blue|…,loot_the_hold_blue|…` → `order [arsenal, hold]` → Hold が先: p2 に Gold → p1 に CHOOSEHAND `0,1`（Chart, Riggermortis）→ Riggermortis を捨てる → 次に Arsenal が自動で解決）。
  s2（p1 の手札 0・アーセナル 0 → 命中しても Gold なし、プロンプトなし。Golden Tipple の攻撃では効果は使われない）。

### 2. Last Ditch Effort（青、Generic Attack Action）

- コスト 3、ピッチ 3、力 4、防 3。go again は持たない。
- **プレイ時能力**（層の解決時。`CardDictionaries/WelcomeToRathe/WTRShared.php:327-333`）: 自分のデッキが 0 枚なら `GiveAttackGoAgain()`（combat chain state の「この攻撃は go again を得た」、`CardLogic.php:4389-4393`）と効果 `last_ditch_effort_blue` を足す。
  効果の力は +4（`WTRShared.php:89`）、当たり判定は常に真（`:138`）。ログ「Resolving play ability of Last Ditch Effort: Gains go again and +4」。
- **go again の別経路**（`CoreLogic.php:2570-2572` `DoesAttackHaveGoAgain`）: 攻撃が Last Ditch Effort で、その時点でデッキが空なら go again。プレイ時にデッキがあっても、攻撃中にデッキが 0 になれば go again だけ付く（+4 は付かない。推測: その経路は実機未確認）。
- +4 の効果はリンクの解決で消える（0.1）。後の攻撃には乗らない。
- **相互作用**: Gravy は引くカードが多いので、デッキ切れの終盤だけ意味がある。Restless Bones / Jittery Bones / Scrub the Deck（自分のデッキ）でデッキを削ると条件を満たしやすい。
- **実機**: s4（p2 のデッキ 0 → Last Ditch（Sunken Treasure でピッチ）→ ログ「Gains go again and +4」→ 8 点 → リンク解決後 AP 1、効果は消えた）。

### 3. Swiftwater Sloop（赤、Attack Action）

- Pirate、コスト 2、ピッチ 1、力 6、防 2、High Tide。v1.1 の候補は赤だけ（黄 5/青 4 は同じ処理）。
- **High Tide**（`CoreLogic.php:2553-2561`、条件 `SEAShared.php:1297-1300`）: 自分のピッチゾーンにピッチ 3 のカードが 2 枚以上あれば go again。判定は `DoesAttackHaveGoAgain` を呼ぶたび（チェインリンクの解決時の go again の判定で効く）。
- **力の +1 は無い**（`CombatChain.php:86-93` の +1 の一覧は Conqueror と HMS 系だけ）。
- 選択・誘発なし。
- **相互作用**: ピッチゾーンの青は、この攻撃のコストのピッチ・それ以前のピッチ（Gold の起動など）・Chart / Saltwater Swell のデッキからのピッチ・Eye of Ophidia をすべて数える。
- **実機**: s5（Gold を Sunken Treasure で起動 → Sloop を Eye of Ophidia でピッチ → ピッチゾーン `[sunken_treasure, eye_of_ophidia]` → 6 点 → リンク解決後 AP 1）。

### 4. Eye of Ophidia（青、Resource - Gem）

- Generic、Legendary（デッキに 1 枚）、ピッチ 3。プレイできない（`cost -1`）、防御もできない（`block -1`）。
- **ピッチしたとき**（`CoreLogic.php:4047-4056`）: 層に `TRIGGER eye_of_ophidia_blue`（Riches と同じ入口）。支払いの途中で積まれ、プレイしたカードの層の上で先に解決する。
- **解決**（`CardLogic.php:2181-2183` → `Opt` → `PlayerOpt`、`CardLogic.php:4417-4435`）: FINDINDICES `DECKTOPXREMOVE,2`（**デッキの上 2 枚をデッキから取り除いて**選択肢にする、`GameLogic.php:213-216`）→ `OPT` プロンプト（選択肢 = 見た 2 枚の ID、上から順）。
  答え（runner の `"OPT"`、`top` と `bottom` の列）で、`top` を上に、`bottom` を下に置く（`OptAndLog`）。
  - **プロンプトの間、その 2 枚はデッキに無い**（Snapshot の `deck` が 2 枚減る。s5 で 55→53）。エンジンの Snapshot 照合はこれに合わせる必要がある。
  - デッキが 1 枚なら 1 枚、0 枚なら何もしない（推測: `Top(true, 2)` が返す枚数どおり。0 なら OPT は飛ぶ）。
  - `Opt` は `$currentPlayer` を使う（`CardLogic.php:4419`）。誘発の解決時の current は誘発の持ち主（推測: 自分の手番にピッチする限り同じ）。
- **公開**: 非公開。ログは「Player 2 has put 1 card on top and 1 card on the bottom of their deck.」（枚数だけ）。相手から見えるのは上下の枚数だけ。
- **相互作用**: ピッチゾーンの青として High Tide（Sloop / Conqueror）に数える。Saltwater Swell / Chart の「デッキの上の青をピッチ」で Eye がピッチされた場合も同じ誘発（推測: `Pitch` 経由なので同じ処理を通る。未確認）。
  デッキの上を整えるので、Murderous Rabble・Saltwater Swell・Chart・Compass・Restless / Jittery Bones（デッキの上の破壊）の前に使うと効く。
- **実機**: s5（Sloop を Eye でピッチ → 層 `TRIGGER, swiftwater_sloop_red` → 両者パス → `OPT`、選択肢 `golden_tipple_blue,back_alley_breakline_blue`、`legal` は 6 通りの `opt` → `opt top [back_alley] bottom [golden_tipple]` → デッキの上が Back Alley、ログは枚数だけ）。

### 5. Fiddler's Green（赤、Block）

- Generic、ピッチ 1、防 1。プレイできない（Block カード）。防御・ピッチ専用。
- **誘発**（`CardSetters.php:851-854`）: `AddGraveyard` で、このカードが**自分の**墓地に置かれる（`$cardController` が空か持ち主と同じ）と層に `TRIGGER fiddlers_green_red`（持ち主）。経路は問わない:
  防御に使ってチェインが閉じたとき（s7）、手札から捨てる（DISCARDCARD・MZADDZONE・ADDDISCARD。s6 は Restless Bones の捨て）、デッキから墓地（Chart、Call to the Grave、Jittery / Restless Bones・Scrub the Deck のデッキの上の破壊）、アーセナルの破壊（Conqueror、Loot the Arsenal）。
  ピッチ（ピッチゾーン → デッキの底）は墓地を通らないので誘発しない。
- **解決**（`CardLogic.php:3803-3810`）: `GainHealth(3, 持ち主)`（`CoreLogic.php:1153-1190`）。プールにライフ回復を止めるカードは無い。上限なし（40 を超えてよい）。class state `HealthGained` が増える。
- **いつ解決するか**: 層に積まれ、両者のパスで解決。防御に使った場合は**チェインが閉じたとき**（リンクの解決ではない）に墓地へ行き、閉じた後の層で解決（s7: 相手の手番の M で層 `TRIGGER`）。
- **公開**: 墓地に置かれるので公開。
- **実機**: s6（p2 が Restless Bones の攻撃時に `n:choose myhand fiddlers_green_red` → 層 `TRIGGER, ATTACKSTEP` → 両者パス → ログ「Player 2 gained 3 life」、life 30→33）。
  s7（p1 が Fiddler's Green（黄）で防御 → チェインが閉じたとき墓地へ → 層 `TRIGGER`（p1 の誘発、p2 の手番）→ 解決で +2）。

### 6. Sink Below（赤、Defense Reaction）

- Generic、コスト 0、ピッチ 1、防 4。防御リアクション（フェイズ D）としてプレイ。
- **解決**（`WTRShared.php:366-368` → `BottomDeck(自分, may, shouldDraw)`、`CardLogic.php:46-64`）:
  FINDINDICES HAND → SETDQCONTEXT「Choose a card to sink (or Pass)」→ **MAYCHOOSEHAND**（選択肢は手札の index。1 枚でも聞く）→ 手札から除く → `ADDBOTDECK`（デッキの底、`GameLogic.php:1176-1181`）→ `DRAW`（1 枚引く）。
  - パス: 何もしない（ログ「Player 1 did not sink a card」）。
  - 手札 0 枚（Sink Below を出した後に手札が無い）: プロンプトなし、ログ「did not sink a card」（s8）。
  - デッキの底に置いたカードをそのまま引くことはない（底に置いてから上から引く。デッキが 0 枚だと置いたカードを引く。推測）。
- **公開**: 底に置いたカードは**非公開**（ログ「A card was put on the bottom of the deck.」）。引いたカードも非公開。
- **相互作用**: 相手の手番に引く。手番の人が自分の手番に Anka のインスタントを使っていると（Anka の効果は相手 = Sink Below の使い手に付く）、この `Draw` がアクションフェイズ中なので Anka の誘発で 1 枚捨てる（推測: コードの読み、`CoreLogic.php:4188-4199`）。
- **実機**: s7（Restless Bones の攻撃に Fiddler's Green で防御 → D で `p1:27 sink_below_red` → 両者パス → MAYCHOOSEHAND `0`（Chart）→ `n:choose myhand chart` → Chart がデッキの底、Fearless Confrontation を引いた → 0 点）。s8（手札 0 → 質問なし）。

### 7. Sea Floor Salvage（青、Action）

- Pirate、コスト 0、ピッチ 3、防 3、go again。
- **解決**（`CardDictionaries/HighSeas/SEAShared.php:370-376`）: MULTIZONEINDICES `THEIRDISCARD&MYDISCARD` → SETDQCONTEXT「Choose a card to turn face-down」→ MAYCHOOSEMULTIZONE → MZOP TURNDISCARDFACEDOWN（`GameLogic.php:994-997`）→ `SUNKENTREASURE`
  （`DecisionQueue/DecisionQueueEffects.php:1117-1124`: ログ「turned X face-down」、`ColorContains(...,2)`（黄）なら Gold、ログ「found some sunken treasure!」）。**Sunken Treasure の防御時の誘発と同じ処理**（v1 25）。
  - 選択肢の並び: 相手の墓地 → 自分の墓地。`THEIRDISCARD-i` の i は墓地の配列の位置（1 枚 3 要素なので 0, 3, 6, …）。
  - **裏向きのカードは選択肢に入らない**（s5: Chum を裏向きにした後の 2 回目では Chum が消えた）。v1 の未確認 #9（Scooba / Sunken Treasure）もこの探索関数なら同じと推測。
  - 両方の墓地が空（Salvage 自身は解決中なので墓地にない）: 質問なし（s8）。
  - 黄の判定は色（`ColorContains`）。Riches（黄）も Gold になる。
- **相互作用**: 相手の墓地の watery grave の Ally（すべて黄）を裏向きにすれば、相手の Gravy の墓地プレイを止めて Gold も得る。自分の墓地の物も選べる（自分の watery grave を裏向きにすると自分が使えなくなる）。
  カード自身は解決後に墓地（青 → Gravy のフラグ）。Gold は作成カウント（Loan Shark / Hook）に数える。
- **実機**: s5（p1 の墓地 Avast / Back Alley / Chum、p2 の墓地 Scrub ×2 → 選択肢 `THEIRDISCARD-0,-3,-6,MYDISCARD-0,-3` → `n:choose theirgrave chum` → Chum が `DOWN`、p2 に Gold → 2 回目は Chum が選択肢に無い → パス → 何もしない）。s8（両方空 → 質問なし）。

### 8. Cheating Scoundrel（赤、Action）

- Pirate、コスト 0、ピッチ 1、防 3、go again。クラス `Classes/CardObjects/PENCards.php:7353-7395`。
- **解決**（`:7358-7361`）: 自分に効果 2 つ: `cheating_scoundrel_red-BUFF`（+3、`:7380-7382`）と `cheating_scoundrel_red-WAGER`（負けの置き換え）。
- **BUFF の当たる攻撃**（`:7363-7366`）: 攻撃カードの CardType が `AA`（攻撃アクションカード。Generic も含む）。**Ally の攻撃には当たらず、wager も起きず、`-BUFF` は残る**（s15: Riggermortis は 6 点のまま、誘発なし、リンク解決後も `-BUFF` が残った）。寿命は 0.1（当たった AA のリンクの解決で消える。s9）。
- **攻撃時の wager**（`OnAttackEffect` `:7368-7375`、呼び出し `CurrentEffectAbilities.php:699-715`）: `-BUFF` を持つ間に AA で攻撃すると、層に `TRIGGER cheating_scoundrel_red`（攻撃の宣言時。Golden Tipple の攻撃時プロンプトと同時に `PRETRIGGER` として積まれ、プロンプトの後に両者のパスで解決）。
  解決（`:7377-7379`）: 効果 `cheating_scoundrel_red`（wager の印）を足し、`AddOnWagerEffects()`（chain state の wager 数 +1、`CardDictionaries/Keywords.php:367-382`）。
  攻撃の対象が Ally でも wager は付く（推測: `OnAttackEffect` は対象を見ない）。
- **wager の勝敗**（`ResolveWagers`、`Keywords.php:471-520`、呼び出しはリンクのダメージ処理の最後 `Libraries/NetworkingLibraries.php:2117`）: その**リンクで与えたダメージ（`$CCS_DamageDealt`）が 1 以上なら攻撃側、0 なら防御側**が勝者。
  wager の印を消し、層に `TRIGGER cheating_scoundrel_red`（WAGER、対象 = 勝者）を FINALIZECHAINLINK の上に積む。解決（`CardLogic.php:2005-2007` → `ProcessWager`、`Keywords.php:384-401`）:
  - 攻撃側の勝ち: 勝者（攻撃側）に Gold 1（`WonWager`、`PENCards.php:7384-7386`）。s9。
  - 攻撃側の負けで、攻撃側が `-WAGER` を持つ: **`-WAGER` を消す**（この時点で検索と同時に消える）。そのうえで攻撃側の手札が 1 枚以上なら
    YESNO「You're about to lose a wager! Do you want to discard a card to win it instead?」（攻撃側）→
    YES → **MAYCHOOSEHAND**「Choose a card to discard」（パス可）→ 選べば捨てて（DISCARDCARD）攻撃側の勝ち → 攻撃側に Gold。
    YES の後にパス、または NO → 防御側の勝ち → **防御側に Gold**。s10。
  - 攻撃側の手札が 0 枚: `-WAGER` は消費されるが質問なしで防御側の勝ち（推測: 条件式の評価順のコードの読み、`Keywords.php:392`）。
  - `-WAGER` が無い（2 回目の負け、または使用済み）: 質問なしで防御側に Gold。
- **`-WAGER` の寿命**: 負けそうになるまでターン中残る（s9: 勝った後も残り、ターン終了まで）。ターンの終わりに消える。
- **公開**: 捨てたカードは公開（墓地）。
- **相互作用**: 防御側も Gold を得うる（相手の Loan Shark の判定は相手の手番なので無関係。相手の Gravy の能力のコストになる）。Golden Tipple（AA、go again）や Restless Bones に付けやすい。
  攻撃側の捨て札が Sea Legs なら Goldkiss Rum、Fiddler's Green ならライフ、青なら Gravy のフラグ。Sawbones の軽減でダメージが 0 になれば防御側の勝ち（推測）。
- **実機**: s9（Scoundrel → Golden Tipple（Avast でピッチ）→ 攻撃時に Golden Tipple の MAYCHOOSEMULTIZONE（層 `PRETRIGGER, ATTACKSTEP`）→ パス → 層 `TRIGGER` を両者パス → 4 点（1+3）→ 層 `TRIGGER, FINALIZECHAINLINK` → 両者パス → p2 に Gold。リンク解決後 `-BUFF` は消え `-WAGER` は残った）。
  s10（同じ攻撃を Murderous Rabble＋Jittery Bones で 6 点防御 → 0 点 → 層の wager を両者パス → YESNO（p2）→ YES → MAYCHOOSEHAND `0,1` → Riggermortis を捨てる → p2 に Gold／NO → p1 に Gold／YES → パス → p1 に Gold。YESNO の時点で `-WAGER` は既に消えていた）。

### 9. Violent Gusto（赤、Generic Attack Action）

- コスト 2、ピッチ 1、力 6、防 3。go again なし。クラス `Classes/CardObjects/IARCards.php:4997-5056`。文面ファイルに無い。
- **攻撃時**（プレイ時能力 `:5003-5007`）: 攻撃の対象がヒーローなら層に `TRIGGER violent_gusto_red`（ATTACKTRIGGER）。Ally を攻撃したときは誘発しない（推測: コードの読み）。
- **誘発の解決**（`:5009-5015`）: Await で MultiZoneIndices `THEIRAURAS` → ChooseMultiZone（may）「Choose an aura to name and return to hand (or pass)」→ `SpecificLogic`（`:5017-5027`）:
  選んだオーラの名前をログ（「📣Loan Shark was named!」）、そのオーラを**持ち主の手札に戻し**（`Bounce`）、攻撃カードに「violent_gusto_red|名前」の印（StaticBuff）を付ける。
  - 相手のオーラが無い: **誘発の層は作られ（両者のパスが要る）、プロンプトは出ない**（s11 none）。
  - パス: 何もしない、命中時の処理もない。
- **命中時**（`AddOnHitTrigger` `:5029-5032`、`HitEffect` `:5045-5055`）: 名前を付けていればヒーローに命中で層に誘発 → 相手のオーラのうち同じ名前のものを全部手札に戻す（1 枚目は攻撃時に既に戻っているので、2 枚目以降）。名前が無ければ誘発しない。
- **相互作用**: Gravy ミラーで相手のオーラは Loan Shark だけ。戻された Loan Shark は手札に入り、相手は**もう一度プレイして Gold 2 枚**を得られる（手番の終わりの判定も消える）。命中時の誘発は Hook / Avast などと ORDERTRIGGERS になりうる（Gusto は Generic なので Hook・Avast は付かない。Exorcism・Prismatic などとは同じ攻撃に乗る）。
- **実機**: s11（p1 に Loan Shark → Gusto（Avast でピッチ）→ 層 `TRIGGER, ATTACKSTEP` を両者パス → MAYCHOOSEMULTIZONE `THEIRAURAS-0` → `n:choose theirauras loan_shark` → p1 の手札に Loan Shark、オーラが空 → 6 点 → 層 `TRIGGER, FINALIZECHAINLINK`（命中時）→ 両者パス → ログ「Processing hit effect for Violent Gusto」）。
  オーラなし: 層 `TRIGGER` を両者パス → 質問なし。

### 10. Exorcism（赤、Generic Action）

- コスト 1、ピッチ 1、防 3、go again。クラス `IARCards.php:4809-4846`。文面ファイルに無い。
- **解決**（`:4815-4818`）: 自分に効果 `exorcism_red`。
- **当たる攻撃**（`:4824-4826`）: 常に真 → 次の攻撃（攻撃アクション、Ally の攻撃、何でも）が使う。+3（`:4820-4822`）。`IsLayerContinuousBuff` 真（`:4843-4845`、v1 の Prismatic と同じ扱い）。寿命は 0.1。
- **命中時**（`AddEffectHitTrigger` `:4828-4830`）: ヒーローに命中で層に `TRIGGER exorcism_red`（EFFECTHITEFFECT）。解決（`:4832-4841`）: 相手の追放ゾーンの表向きのカードを全部裏向き。
  Gravy ミラーでは追放を使うカードが無いので**状態は変わらない**が、**層は必ず作られ**（両者のパスが 2 回要る）、Hook / Avast / Loot と ORDERTRIGGERS になる。
  `AddedOnHit` の一覧に入っている（`CardDictionaries/Hunted/HNTShared.php:1029`。プールに関係するカードなし）。
- **実機**: s12（Puppetry（+1）・Exorcism（+3）・Hook → Riggermortis の攻撃 → 10 点 → ORDERTRIGGERS `gold_baited_hook…,exorcism_red…` → パス → Exorcism が先（変化なし）→ Hook で Gold。リンク解決で効果は消えた）。

### 11. Sea Legs（黄、Generic Attack Action）

- コスト 3、ピッチ 2、力 6、防 3。go again なし。
- **誘発**（`CardSetters.php:856-859`）: `AddGraveyard` の `$from` に `HAND` を含むとき層に `TRIGGER sea_legs_yellow`（持ち主）。解決（`CardLogic.php:3811-3813`）: Goldkiss Rum（トークン）を持ち主に。
  - 当たる経路: DISCARDCARD（Portside、Golden Tipple、Gravy の能力、Loot the Hold・Anka で相手に捨てさせられる、Cheating Scoundrel の置き換え。`$from = "HAND"`）、
    MZADDZONE（Jittery / Restless Bones・Blood in the Water の手札の捨て。`$from = "MYHAND-i"`）、ADDDISCARD HAND（Loan Shark の捨て、`CardLogic.php:3854`）。
  - 当たらない経路: 防御に使って墓地（`CC`）、プレイして墓地、デッキから墓地（Chart、Scrub the Deck、Restless の上の破壊）、アーセナルの破壊。
  - 文面の「discarded」を Talishar は「手札から墓地」で判定する（Blood in the Water / Jittery の MZADDZONE は `CardDiscarded` を呼ばないが、この誘発は `AddGraveyard` の `$from` で見るので当たる）。
- **相互作用**: 黄（ピッチ 2）なので Golden Tipple の候補・Portside の Gold・Gravy の能力で捨てて Rum。Rum は v1 のとおり（ヒーローのタップ、次のアクションに go again）。
- **実機**: s6（Portside で Sea Legs を捨てる → Gold（黄）と層 `TRIGGER` → 両者パス → Goldkiss Rum）。s14（Restless Bones の攻撃時に `n:choose myhand sea_legs` → 層 `TRIGGER, ATTACKSTEP` → Goldkiss Rum）。

### 12. Skeletal Puppetry（青、Action）

- Necromancer、コスト 2、ピッチ 3、防 2、go again。クラス `IARCards.php:6775-6845`（基底 `skeletal_puppetry` `:6775-6802`、青 `:6832-6845` は +1）。文面ファイルに無い。
- **代替コスト**（`AddPrePitchDecisionQueue` → `DiscardAllyInstead`、`CardDictionaries/IARShared.php:195-202`）: プレイを宣言した直後、**ピッチの前**（`Libraries/NetworkingLibraries.php:2858`、`AddPrePitchDecisionQueue` `:3481-`）に、
  手札に Ally サブタイプのカードが 1 枚以上あれば MAYCHOOSEMULTIZONE「Discard an Ally instead of paying Skeletal Puppetry's cost?」（選択肢 `MYHAND-i`、Ally だけ。1 つでも聞く）。
  - 選ぶ: そのカードを捨て、効果 `skeletal_puppetry_blue-PAID` を足す → コスト計算（`NetworkingLibraries.php:2839-2846`、`IsAlternativeCostPaid` `CoreLogic.php:3661-3694`）でコスト 0 になり `-PAID` は**その場で消える**（s12: 選んだ直後の `x.effects` は空）。ピッチのプロンプトは出ない。
  - パス: 普通に 2 を払う（フェイズ P）。
  - 手札に Ally が無い: 質問なしで 2 を払う。
  - 資源が足りないときの「パス」は行き止まり（`legal` の §5.2 で除かれる。推測: 4 段先読みの範囲）。
- **解決**（基底 `:6776-6778`）: 効果 `skeletal_puppetry_blue`。当たる攻撃は攻撃カードのサブタイプが Ally（`:6780-6783`）。+1（`:6840-6842`）と go again（`CurrentEffectGrantsGoAgain`、`:6785-6787`）。寿命は 0.1。
- **相互作用**: 捨てた Ally で `$CS_NumAllyPutInGraveyard`（Dead Threads が起動可能に）。捨てた watery grave の Ally は**表向き**で墓地にあり、Gravy のフラグ（このカード自身が解決後に墓地へ行けば青なので立つ）で墓地からプレイできる。
  Avast Ye! / Loot と同じ攻撃に重なる（go again は重複しても 1 つ）。
- **実機**: s12（手札 Puppetry / Exorcism / Anka … → `p2:27 skeletal_puppetry_blue` → MAYCHOOSEMULTIZONE `MYHAND-1`（Anka）、`legal` は choose と pass → Anka を選ぶ → 捨てられ、ピッチなしで層へ → 解決 → Riggermortis の攻撃が 6+1+3=10 点 → リンク解決後 AP 1（go again））。

### 13. Scrub the Deck（青、Action）

- Pirate、コスト 0、ピッチ 3、防 3、go again。
- **プレイ時の対象**（`GetLayerTarget`、`Libraries/NetworkingLibraries.php:3403-3410`、呼び出し `:2866`。宣言の直後・**ピッチの前**、Skeletal Puppetry の代替コストと同じ段階）: CHOOSEMULTIZONE「Choose whose deck to scrub」、選択肢 `MYCHAR-0,THEIRCHAR-0`（**常に 2 つ、必ず聞く**。両方のカード ID が同じ Gravy でも別ゾーンなので自動選択されない）。
  選んだ値（`MYCHAR-0` / `THEIRCHAR-0`）が層の対象。ログ「Player 1's  was targeted」。
- **解決**（`SEAShared.php:377-386`）: 対象のプレイヤーのデッキが 0 枚なら何もしない。そうでなければ上のカードを記録し、`DESTROYTOPCARD`（`GameLogic.php:1295-1300`: ログ「Destroyed X on top of Player N deck」、
  `AddGraveyard(…, 対象のプレイヤー, "DECK")`）→ そのカードが黄（`ColorContains(...,2)`）なら**プレイした人**に Gold（`PUTPLAY gold`、`GameLogic.php:633-637`）。
- **公開**: 破壊したカードはログと墓地で公開。
- **相互作用**（墓地へは対象のプレイヤーの `AddGraveyard`、EffectContext は Scrub（A））:
  - 対象のデッキの上が Back Alley Breakline なら**その持ち主**の Back Alley が誘発（`CardSetters.php:801-805`）。相手の Back Alley だと、誘発の層は積まれ両者のパスで解決するが、`GainActionPoints` は手番の人にしか足さない（`CoreLogic.php:3017-3022`）ので**何も起きない**（ログ「Player 1 gained 1 action point …」は出るが AP は変わらない。s5）。自分のデッキなら AP +1。
  - 青なら対象の持ち主の Gravy のフラグ、Ally なら持ち主の Dead Threads のカウント、Fiddler's Green なら持ち主のライフ回復。Sea Legs は誘発しない（`$from` が DECK）。
  - 相手の watery grave の Ally を墓地に落とすと（表向き）、相手の Gravy の墓地プレイの燃料になる。
- **実機**: s5（p1 のデッキの上を Back Alley・Chum に → Scrub → `n:choose theirchar gravy` → 解決: Back Alley が p1 の墓地、層 `TRIGGER`（p1 の Back Alley）→ 両者パス → AP 変わらず。2 枚目の Scrub → Chum が墓地、p2 に Gold）。

### 14. Loot the Arsenal（青、Action）

- Pirate Necromancer、コスト 0、ピッチ 3、防 3、go again（カード自身）。
- **解決**（`AGBShared.php:51-54`）: 自分に効果 `loot_the_arsenal_blue`。当たる攻撃は Loot the Hold と同じ（`AGBShared.php:32`）。go again は付かない。寿命は 0.1。
- **命中**（`CardLogic.php:1549-1561`）: ヒーローに命中で層に `TRIGGER loot_the_arsenal_blue`。解決（`CurrentEffectAbilities.php:487-493`）:
  MULTIZONEINDICES `THEIRARS` → SETDQCONTEXT「Choose a card you want to destroy from their arsenal」→ CHOOSEMULTIZONE（必須。アーセナルは 1 枚なので自動）→ MZDESTROY → `PLAYITEM gold`（攻撃側に Gold）。
  - アーセナルが空: 何もしない（Gold なし。s2）。
  - **裏向きのアーセナルも破壊できる**（s3。ARS で裏向きに置いたカード）。
- **公開**: 破壊したカードはログ（「X was destroyed from the arsenal」）と墓地で公開。
- **相互作用**: 破壊したカードが青なら相手の Gravy のフラグ、Fiddler's Green なら相手のライフ。Conqueror の命中（アーセナル全破壊）と同時なら、先に解決した方が取り、後は空振り（推測）。
- **実機**: s3（p1 が ARS で Chart を裏向きに置く → p2 の手番に Loot the Arsenal → Riggermortis が命中 → 層 `TRIGGER` を両者パス → 選択なしで Chart が p1 の墓地、p2 に Gold）。s1（Loot the Hold と同時 → ORDERTRIGGERS）。

### 15. Give No Quarter（青、Action）

- Pirate Necromancer、コスト 0、ピッチ 3、防 3、go again。
- **解決**（`SEAShared.php:598-600`）: 自分に効果 `give_no_quarter_blue`、残り回数 **2**（`CardLogic.php:251-252`）。
- **コスト軽減**（`CurrentEffectCostModifiers`、`CurrentEffectAbilities.php:965-971`。呼び出しはプレイ時のコスト計算 `NetworkingLibraries.php:2846` だけ）:
  プレイするカードがサブタイプ Ally かつ watery grave かつ `$from != "PLAY"`（手札・墓地から。Ally の能力の起動は対象外）なら -3、残り回数を 1 減らし、0 で効果を消す。
  - **コスト 0 の Ally（Scooba、v1.1 の Oysten / Moray / Limpit など）でも 1 回分を使う**（軽減は 0 で切り捨て、`NetworkingLibraries.php:2849`）。s13。
  - Riggermortis 1→0、Anka / Sawbones 2→0、Chum 4→1、Swabbie 3→0、Wailer 6→3（v1.1 の Ally のコストは S2 の仕様書を参照）。
  - 選択なし。どの Ally に使うかは選べない（次の 2 枚に自動で当たる）。
- **相互作用**: Gravy の墓地プレイ（`$from = "GY"`）にも当たる。Mage Master Boots / Compass の go again とは独立。
- **実機**: s13（GNQ → Boots（Sunken Treasure でピッチ、資源 2 が浮く）→ 手札から Scooba（コスト 0）→ 残り回数 2→1 → Chum（4-3=1、浮いた資源で払い残り 1）→ 効果が消えた）。

### 16. Restless Bones（青、Attack Action）

- Pirate Necromancer、コスト 2、ピッチ 3、力 4、防 3。go again は持たない。
- **攻撃時（プレイ時能力）**: **Jittery Bones（v1 17）と同じコード**（`SEAShared.php:410-441`、go again の効果 `CurrentEffectAbilities.php:1824`、当たり判定 `SEAShared.php:169`）。
  手札＋`MYDECK-0` から MAYCHOOSEMULTIZONE「Choose a card to discard from your hand or destroy from the top of your deck (or pass)」→ MZADDZONE MYDISCARD → 除く → watery grave なら効果 `restless_bones_blue`（go again）。
  手札 0: `MYDECK-0` だけ（文脈「Choose a card to destroy from the top of your deck (or pass)」、s8）。デッキ 0: 手札だけ。両方 0: 何もしない。
- **相互作用**: 手札の Sea Legs → Rum（s14）、Fiddler's Green → ライフ（s6）、デッキの上の Back Alley → 誘発（EffectContext が AA）。デッキの上の破壊は公開（墓地）、選択肢の `MYDECK-0` は選ぶ人にだけデッキの上のカードを見せる（Jittery と同じ）。
- **実機**: s6・s14（Restless Bones の攻撃時プロンプト、選択肢 `MYHAND-0,MYHAND-1,MYDECK-0`。watery grave でないカードを捨てたので go again なし（リンク解決後 AP 0））。s8（手札 0 → `MYDECK-0` だけ）。

---

## 3. 相互作用の表

| 組み合わせ | Talishar の処理 | 根拠・確認 |
|---|---|---|
| Loot the Hold / Arsenal・Avast Ye!・Hook・Exorcism の命中誘発が重なる | 同じ攻撃に複数が乗れば ORDERTRIGGERS。既定は選択肢の最後が先 | 0.2、s1・s12 |
| Loot the Hold と Sea Legs / Fiddler's Green | 防御側が Sea Legs を捨てると防御側に Goldkiss Rum、Fiddler なら防御側がライフ | `CardSetters.php:851-859`（Loot の捨ては DISCARDCARD "HAND"） |
| Loot the Arsenal と Conqueror | どちらもアーセナルを壊して Gold。先に解決した方だけが壊す（推測） | `CurrentEffectAbilities.php:487-493` |
| Scrub the Deck と Back Alley | 自分のデッキ: AP +1。相手のデッキ: 相手の誘発の層は積まれるが AP は変わらない | `CardSetters.php:801-805`、`CoreLogic.php:3017-3022`、s5 |
| Scrub / Restless / Jittery のデッキ破壊と Fiddler's Green | 持ち主がライフを得る（相手のデッキの Fiddler なら相手） | `CardSetters.php:851-854` |
| Sea Legs が当たる「捨て」 | `$from` に HAND を含む墓地行き全部（DISCARDCARD・MZADDZONE MYHAND・ADDDISCARD HAND）。防御・デッキ・アーセナルからは無し | `CardSetters.php:856-859`、s6・s14 |
| Fiddler's Green で防御 | チェインが閉じたとき墓地へ → 層で回復（相手の手番中） | s7 |
| Eye of Ophidia と High Tide | ピッチゾーンの青として数える（Sloop / Conqueror の go again） | `SEAShared.php:1297-1300`、s5 |
| Eye の OPT と Murderous Rabble / Saltwater Swell / Chart / Compass / デッキ破壊 | 上を整えてから公開・ピッチ・破壊できる。OPT の中身は相手に見えない | s5 |
| Give No Quarter とコスト 0 の Ally | 1 回分を消費する（軽減は捨てられる） | `CurrentEffectAbilities.php:965-971`、s13 |
| Give No Quarter と Gravy の墓地プレイ | 墓地からも軽減（`$from = "GY"`） | 同上（推測: 墓地からは未実機） |
| Skeletal Puppetry の代替コストと Dead Threads / Gravy | 捨てた Ally で Dead Threads 起動可。watery grave の Ally は表向きで墓地 → 墓地からプレイの燃料 | `IARShared.php:195-202`、`CardSetters.php:826-828`、s12 |
| Cheating Scoundrel と Golden Tipple / Restless Bones | AA に +3 と wager。Golden Tipple の攻撃時プロンプトの後に wager の誘発 | s9 |
| Cheating Scoundrel の負け | 攻撃側が YESNO → 捨てて勝つ（Gold は攻撃側）か、防御側が Gold | s10 |
| Violent Gusto と Loan Shark | Loan Shark を相手の手札に戻す（相手は再プレイで Gold 2 枚を得られる） | `IARCards.php:5017-5027`、s11 |
| Last Ditch Effort とデッキ破壊（Restless / Jittery / Scrub 自分） | デッキ 0 にすると +4 と go again | `WTRShared.php:327-333`、s4 |
| Sink Below と Anka | Sink Below の引きで、Anka の効果を持つ側が捨てる（推測） | `CoreLogic.php:4188-4199` |
| Sea Floor Salvage / Sunken Treasure / Scooba の候補 | 裏向きの墓地カードは候補外（Salvage で確認。同じ探索なので他も同じと推測） | s5 |

---

## 4. エンジンに足す必要がある共通の仕組み（優先度つき）

| 優先 | 仕組み | 使うカード | 要点 |
|---|---|---|---|
| 高 | 「次の〜攻撃」効果の種類を足す（条件・+力・go again・命中誘発） | Loot ×2、Exorcism、Puppetry、Scoundrel `-BUFF`、Last Ditch | 条件: Pirate かつ Ally／Ally／AA／常に。寿命は条件に合う攻撃のリンクの解決まで（0.1） |
| 高 | 命中時の誘発の種類を足す（層・ORDERTRIGGERS の並び） | Loot ×2、Exorcism、Violent Gusto | 状態が変わらない Exorcism の誘発も層として数える |
| 高 | `MAYCHOOSEHAND` プロンプト | Sink Below、Scoundrel の置き換え | 選択肢は手札の index、パス可、1 つでも聞く |
| 高 | 「墓地に置かれた」誘発の入口（`AddGraveyard` の中、`$from` 付き） | Fiddler's Green（どこからでも）、Sea Legs（HAND を含む） | Gravy のフラグ・Ally カウントと同じ場所。チェインが閉じたときの墓地行きも通す |
| 高 | ライフ回復 | Fiddler's Green | 上限なし。class state `HealthGained` |
| 中 | 回数つきのコスト軽減効果 | Give No Quarter | プレイ時のコスト計算で消費。コスト 0 でも消費 |
| 中 | 代替コスト（ピッチ前の任意の捨て札） | Skeletal Puppetry | 宣言 → MAYCHOOSEMULTIZONE → ピッチ。行き止まりの扱い |
| 中 | wager（攻撃時の誘発、リンクの解決時の勝敗、勝者に Gold、負けの置き換え） | Cheating Scoundrel | 勝敗はリンクの与ダメージ > 0。置き換え効果は検索時に消える |
| 中 | プレイ時の対象（自分か相手のヒーロー）と相手のデッキの上の破壊 | Scrub the Deck | 対象の値を層に持つ。相手の Back Alley の誘発（AP は増えない層） |
| 中 | OPT（デッキの上 N 枚を取り除いて並べ替え） | Eye of Ophidia | プロンプト中はデッキから除かれる。非公開 |
| 中 | 相手のオーラを持ち主の手札に戻す、名前の記録 | Violent Gusto | 相手のオーラが無くても攻撃時の誘発の層は作る |
| 低 | 手札をデッキの底へ（非公開）→ 引く | Sink Below | ADDBOTDECK |
| 低 | 条件つき go again（デッキ 0、High Tide のピッチ 3 の数） | Last Ditch、Sloop | 既存の High Tide の判定を流用 |

---

## 5. 未確認・推測の一覧

1. Last Ditch Effort: プレイ時にデッキがあり、攻撃中にデッキが 0 になったとき go again だけ付く（`CoreLogic.php:2570-2572`）— コードの読み。
2. Eye of Ophidia: デッキが 1 枚・0 枚のときの OPT（1 枚だけ／飛ぶ）、相手の手番にピッチしたときの `Opt` の対象プレイヤー、Saltwater Swell / Chart がデッキから Eye をピッチしたときの誘発 — 未確認。
3. Sink Below: デッキ 0 枚で底に置いた直後に同じカードを引く — 推測。Anka の効果との相互作用 — コードの読み。
4. Cheating Scoundrel: 攻撃側の手札 0 で負けたとき `-WAGER` が質問なしで消費される、攻撃の対象が Ally のときの勝敗（Ally へのダメージが `$CCS_DamageDealt` に入るか）、Sawbones の軽減で 0 点なら負け — いずれもコードの読み。
5. Violent Gusto: Ally を攻撃したときは攻撃時の誘発が無い — コードの読み。同じ名前のオーラが 2 枚以上あるときの命中時の処理 — 未確認（プールでは Loan Shark 2 枚がありうる）。
6. Cheating Scoundrel と Violent Gusto の攻撃時の誘発、Exorcism と Avast / Loot の命中誘発の組み合わせの ORDERTRIGGERS — 0.2 の規則からの推測（Exorcism＋Hook、Loot ×2 は実機）。
7. Loot the Arsenal と Conqueror の命中が同時のとき、後から解決した方は空振り — 推測。
8. Give No Quarter が墓地からのプレイにも当たる — コードの読み（`$from != "PLAY"`）。
9. Skeletal Puppetry: 資源が足りないときの「パス」が `legal` から除かれる — 推測（§5.2 の先読み）。
10. Sea Legs: Gravy の能力・Anka の誘発・Loan Shark での捨てで誘発 — `$from` のコードの読み（Portside・Restless は実機）。
11. Fiddler's Green: アーセナルの破壊・デッキから墓地の経路 — コードの読み（捨て・防御は実機）。

---

## 6. 実機確認の一覧（再現方法）

ドライバは `/tmp/agentS1/drv.py`（リポジトリ外・揮発。`record.py` の `Talishar` と `make_scenario.scenario` を使い、1 入力ごとに Snapshot の要点・ゾーンの差分・ログ・`{"legal":true}` を出す）。各スクリプト `t_*.py` が下の局面と入力列そのもの。
共通: `scenario(gravy_best_1207.json ×2, seed 3, first=2)`（s3 だけ first=1）を元に下のゾーンを上書き。

| 記号 | スクリプト | 局面（上書き） | 入力の要点と結果 |
|---|---|---|---|
| s1 | t_loot.py / t_loot2.py | p2 手札 Loot the Hold・Loot the Arsenal・Sunken Treasure・Avast、Ally Riggermortis・Sawbones。p1 手札 Chart・Riggermortis、アーセナル Anka | 両 Loot → Riggermortis（Sunken でピッチ）→ ORDERTRIGGERS → `order [arsenal, hold]` → Gold → p1 CHOOSEHAND → 捨て → アーセナル破壊・Gold（計 Gold 2） |
| s2 | t_loot3.py | p1 手札 0・アーセナル 0、p2 に Golden Tipple も | Tipple の攻撃では効果が残る。Riggermortis 命中 → ORDERTRIGGERS → 両方空振り |
| s3 | t_lta.py | first=1。p1 が ARS で Chart を裏向き | Loot the Arsenal → 命中 → 自動で裏向きの Chart を破壊、Gold |
| s4 | t_lde.py empty | p2 のデッキ 0 | Last Ditch → +4・go again、8 点、効果はリンク解決で消える |
| s5 | t_scrub.py | p2 手札 Scrub ×2・Salvage ×2・Sloop・Eye・Sunken。p1 のデッキの上 Back Alley・Chum、墓地 Avast | Scrub（対象 THEIRCHAR）×2、Salvage ×2（裏向きは候補外）、Gold → Sloop を Eye でピッチ → OPT → go again |
| s6 | t_misc.py | p2 手札 Portside・Sea Legs・Restless・Fiddler（赤）・Sunken、両者 life 30 | Portside で Sea Legs → Gold・Rum。Restless で Fiddler を捨て → +3 |
| s7 | t_def.py | p1 手札 Fiddler（黄）・Sink Below・Chart、life 30 | Fiddler で防御、Sink Below で Chart を底へ・1 枚引く。チェインが閉じたとき Fiddler の誘発 |
| s8 | t_edge.py | 両者の墓地 0、p1 手札 Sink Below だけ | Salvage → 質問なし。Restless（手札 0）→ `MYDECK-0` だけ。Sink Below → 質問なし |
| s9 | t_cs.py hit | p2 手札 Scoundrel・Golden Tipple・Saltwater Swell・Avast・Riggermortis | Tipple 4 点 → wager 勝ち → p2 に Gold。`-WAGER` は残る |
| s10 | t_cs2.py yes/no/yespass | p1 手札 Murderous Rabble・Jittery（防御 6） | 0 点 → YESNO → YES＋捨て: p2 に Gold／NO: p1 に Gold／YES＋パス: p1 に Gold |
| s11 | t_vg.py aura/none | p1 のオーラ Loan Shark（none は無し） | Gusto → 攻撃時の層 → `choose theirauras loan_shark` → p1 の手札へ → 命中時の層 |
| s12 | t_pup.py | p2 手札 Puppetry・Exorcism・Anka・Sunken・Riches、Ally Riggermortis | Puppetry（Anka を捨てて 0）→ Exorcism → Hook → Riggermortis 10 点 → ORDERTRIGGERS → go again |
| s13 | t_gnq.py | p2 手札 GNQ・Scooba・Chum・Sunken・Riggermortis | GNQ → Boots → Scooba（回数 2→1）→ Chum（コスト 1）→ 効果消える |
| s15 | t_cs3.py | p2 手札 Scoundrel・Sunken、Ally Riggermortis | Scoundrel → Riggermortis の攻撃 6 点、wager の誘発なし、`-BUFF` が残る |
| s14 | t_lde.py sealegs | p2 手札 Restless・Sunken・Sea Legs | Restless の攻撃時に Sea Legs を捨て → Rum |

注意（実機の進め方）: Talishar は優先権を自動でパスし、強制ピッチも自動で行う（s8 で Sunken Treasure が自動でピッチされた）。固定の入力列は `current` を見てパスすること。`{"until":"PROMPT"}` は誘発の層やプロンプトを飛ばして先まで進むことがある（自動選択の 1 択も含めて進む）ので、細かく見るときは 1 回ずつパスする。
