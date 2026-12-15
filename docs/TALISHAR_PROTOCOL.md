# TALISHAR_PROTOCOL.md — Talishar の判断点・入力の語彙・trace の形式

Rust エンジン（`engine/`）が Talishar と 1 手ずつ照合するための仕様書。担当 A（`tools/talishar/`）が書く。
Talishar の版は `tools/talishar/TALISHAR_COMMIT`（b34ad12b）。行番号はその版のもの（`ファイル:行`）。
**事実**は Talishar を実際に動かして確かめたか、コードを読んで確かめたもの。確かめていないものは「推測」と書く。

版: v1（2026-12-13）、v1.1 の追記（2026-12-13、担当 T1。§2・§3.8・§4・§5.3・§6・§8・§9.2 の「v1.1」）。出現回数は `python3 tools/talishar/coverage.py traces/*.jsonl` の値（§9）。

---

## 1. 道具

| ファイル | 役割 |
|---|---|
| `tools/talishar/runner.php` | Talishar を headless で動かす（既存）。`--serve` で 1 行 1 入力。担当 A は要求を 3 つと Snapshot の `x` を**足しただけ**（既存の動作は不変） |
| `tools/talishar/legal.php` | 合法な入力の列挙（runner.php が include） |
| `tools/talishar/record.py` | 無作為対局を記録して trace（JSONL）を作る。`--check` で列挙の抜き取り検査 |
| `tools/talishar/coverage.py` | trace の集計（カード・能力・プロンプトの分岐の出現回数、終局率、手数） |
| `tools/talishar/test_record.py` | record.py のテスト |
| `tools/talishar/decks.py` | v1.1: 複数デッキからの選び方、入れ替えデッキ（`record.py --decks … --swap K`）、デッキの合法性の確認 |
| `tools/talishar/import_human_lists.py` | v1.1: ミラー（Gravy 対 Gravy）用の相手のリストを `data/decks/mirror_1207/` に取り込む（ミラーの対局のリスト m??＋ミラーに弱いカードを含まない他対面のリスト s???。重みと train/holdout は `data/decks_meta/mirror_1207.json`。学習の教師にはしない） |
| `tools/talishar/pool_meta.json` | v1.1: プール（pool.txt ∪ pool_v11.txt）のカードの種類・部位・Legendary など（`dump_cards.php` の出力） |

runner.php に足した要求（`--serve` で 1 行の JSON）:

| 要求 | 返り値 | 状態 |
|---|---|---|
| `{"legal":true}` | `{"legal":[{"n":正規化入力,"r":生の入力},…], "state":Snapshot, "unsettled":bool}` | 変えない |
| `{"legal":true,"candidates":true}` | 上に加えて `"candidates"`（IsPlayable で絞らない候補。検査用） | 変えない |
| `{"probe":[生の入力,…]}` | 各入力を試した結果 `{"ok","error","same_as_null","alive","phase"}` の列 | 試すたびに書き戻す |
| `{"n":正規化入力}` | その入力を生の入力に直して 1 手進める（エンジン主導の照合用） | 進める |
| 生の入力 `{"p","mode","card","button","chk"}` | 既存どおり（1 手進めて `{"state","log",…}`）。乱数を使ったら `"rand":true` が付く | 進める |

---

## 2. 判断点の全体像

Talishar の判断点は `$turn[0]`（Snapshot の `phase`）と、答えるプレイヤー `$currentPlayer`（`current`）で決まる。
2 種類ある:

- **優先権の判断点**: `M`（メイン）、`A`（攻撃反応）、`D`（防御反応）、`B`（ブロック宣言）、`P`（ピッチ。コストの支払い）、
  `INSTANT`（層がある・ターン終了の試みなどで優先権を持つ）、`ARS`（ターン終了時にアーセナルに置くか）、`PDECK`（ピッチゾーンのカードをデッキの下に戻す順）。
  プレイヤーは手札・装備などを「押す」か、パスする。
- **プロンプト（決定キュー）**: `YESNO`、`BUTTONINPUT`、`CHOOSEHAND`、`CHOOSEMULTIZONE`、`MAYCHOOSEMULTIZONE`、`MAYCHOOSEDECK`、`OK` など。
  選択肢は `$turn[2]`（Snapshot の `options`、カンマ区切り）。

Gravy ミラーで出た判断点（v1 の trace）:

| phase | 誰に聞く | 意味 | 入力（§4 の t） |
|---|---|---|---|
| M | 手番（main）。AP 0 か非手番のときは自動パスの規則あり（§3） | メイン。解決ステップ（層 `RESOLUTIONSTEP`）中もここ | play / ability / ally / item / aura / pass |
| A | 手番 | 攻撃反応ステップ | ability / ally / item / play / pass |
| D | 非手番（def） | 防御反応ステップ | play / ability / ally / item / pass |
| B | 非手番。攻撃の対象がヒーローのときだけ（§3） | ブロック宣言（1 枚ずつ。パスで終わり） | block / pass |
| P | 支払う人 | コストのピッチ（1 枚ずつ） | pitch |
| INSTANT | 優先権を持つ人 | 層（カード・能力・誘発・`ENDTURN` など）の上で優先権 | ability / ally / item / play / pass |
| ARS | 手番 | 手札 1 枚をアーセナルに裏向きで置くか | arsenal / pass（ほかのゾーンの行動も可。§3.6） |
| PDECK | ピッチゾーンの持ち主（手番→非手番） | ピッチゾーンのカードを 1 枚ずつデッキの下へ | bottom |
| CHOOSEMULTIZONE | 選ぶ人 | 攻撃の対象（`Choose_a_target_for_the_attack`）、Chart の 2 枚から青を選ぶ など | choose |
| MAYCHOOSEMULTIZONE | 選ぶ人 | 「選ばなくてもよい」選択（Blood in the Water・Jittery Bones の捨て札/デッキ破壊、Golden Tipple、Scooba、Sunken Treasure、Loan Shark） | choose / pass |
| CHOOSEHAND | 選ぶ人 | 手札を捨てる（Gravy の能力、Portside Exchange、Anka・Chum のコスト、Carrion Crown のコスト） | choose |
| MAYCHOOSEDECK | 選ぶ人 | Call to the Grave のサーチ | choose / pass |
| YESNO | 選ぶ人 | Chart the High Seas「青を 1 枚ピッチするか」 など | yes / no |
| BUTTONINPUT | 選ぶ人 | Ally の能力の選択（`Attack` / `Instant`。両方使えるときだけ） | button |
| OK | 見る人 | Chart the High Seas の 2 枚を見せる | ok |
| CHOOSEMULTIZONE（`Choose_a_card_to_prevent_damage`） | ダメージを受ける人 | 防ぐ効果（Sawbones の「次のダメージを 1 防ぐ」が 2 つ以上あるとき）のどれを使うか。選択肢は `CURRENTTURNEFFECTS-i` | choose（zone `effect`） |
| ORDERTRIGGERS | 誘発の持ち主 | 同時に誘発した自分の誘発の順番（例: Gold-Baited Hook と Avast Ye! の命中時） | order |

v1.1 のプール（`data/pool_v11.txt`）で増えた判断点（v1.1 の trace、§9.2）:

| phase | 誰に聞く | 意味 | 入力 |
|---|---|---|---|
| OPT | ピッチした人 | Eye of Ophidia をピッチしたときの opt 2（誘発。層 `TRIGGER` を両者がパスした後に聞く）。選択肢は `$turn[2]`＝`上;下`（初めは全部が上）。**聞いている間、見た 2 枚はデッキから取り除かれている**（Snapshot の `deck` が 2 枚少ない。`DECKTOPXREMOVE`、S1 の `rules_cards_v11_a.md` §Eye of Ophidia と同じ） | opt |
| MAYCHOOSEHAND | 防御する人 | Sink Below「手札 1 枚をデッキの下に置いてよい（置いたら 1 枚引く）」 | choose（`myhand`）/ pass |
| MAYCHOOSEMULTIZONE | 防御する人 | Crown of Providence「手札かアーセナルの 1 枚をデッキの下に（`Choose_a_card_to_sink`）」、Tricorn of Saltwater Death「watery grave のカードを捨ててよい」 | choose / pass |
| MAYCHOOSEMULTIZONE | 防御する人 | Base of the Mountain「手札のアクションを追放してブロックに足す」。**1 枚ずつ聞き、パスで終わる**（ブロックしない Block カードは選択肢に出ない） | choose（`myhand`）/ pass |
| MAYCHOOSEMULTIZONE | 攻撃する人 | Restless Bones（v1 の Jittery Bones と同じ形）、Sea Floor Salvage「墓地の 1 枚を裏向きに」（`mygrave`／`theirgrave`。Sunken Treasure と同じヘルプ文）、Circlet of Eternal End「攻撃側の追放の 1 枚を裏向きに」（`theirbanish`）、Violent Gusto「相手のオーラ（Loan Shark）を手札に戻す」（`theirauras`） | choose / pass |
| MAYCHOOSEMULTIZONE | 出す人 | Skeletal Puppetry の代替コスト「コストを払う代わりに手札の Ally を 1 枚捨てるか」（`Discard_an_Ally_instead_of_paying_Skeletal_Puppetry's_cost?`。手札に Ally があるとき、ピッチの前に聞く。効果の元 `dq_card` は古い値が残ることがある） | choose（`myhand`）/ pass |
| CHOOSEMULTIZONE | 出す人 | Scrub the Deck「どちらのデッキの上を壊すか」（`Choose_whose_deck_to_scrub`、`mychar`／`theirchar`） | choose |
| CHOOSEHAND | 命中された人 | Loot the Hold の命中時「1 枚捨てる」（`Choose_a_card_to_discard`） | choose |
| BUTTONINPUT | Ally の持ち主 | Chowder・Moray le Fay の `Attack` / `Instant`（v1 の Sawbones と同じ。自分の手番で両方使えるときだけ） | button |
| CHOOSEMULTIZONE | Moray の持ち主 | Moray le Fay の Instant「+1 力カウンターを置く Ally」（`Choose_an_ally_to_receive_Moray_le_Fay's_blessing`。自分と相手の全部の Ally） | choose（`myally`／`theirally`） |
| CHOOSEMULTIZONE | 起動した人 | Scuttle Toes「アンタップする自分の Ally」（`Choose_an_ally_to_untap_an_ally`。1 体なら自動） | choose（`myally`） |
| CHOOSETRIGGERS | 手番 | 両者の誘発が同時に待っているとき「どちらの誘発を先に解決するか」（`Whose_triggers_do_you_want_to_resolve_first?`、ボタン `Mine`/`Theirs`）。v1.1 の trace では、Cheating Scoundrel の賭けの誘発（層 `PRETRIGGER`、パラメータ `WAGER`）と、防御側の watery grave の誘発（`PRETRIGGER WATERYGRAVE`）が鎖のリンクの終わり（`FINALIZECHAINLINK`）に重なったときだけ | button |
| YESNO → MAYCHOOSEHAND | 攻撃する人（手番） | Cheating Scoundrel: 賭け（wager）に負けるとき「代わりに手札を 1 枚捨てて勝つか」（`ProcessWager`、`CardDictionaries/Keywords.php:384-399`）。賭けをするかどうかは聞かない（攻撃時の誘発が `AddOnWagerEffects` を直接呼ぶ: `Classes/CardObjects/PENCards.php` の `cheating_scoundrel_red`。コードを読んだもの） | yes / no |

この表は §9 の集計から作った。trace に出た全種類の一覧と回数は `coverage.py` の「prompt」の節（判断点|効果の元|ヘルプ文 → 答え）。

---

## 3. Talishar がいつ聞き、いつ聞かずに進めるか

エンジンは判断点を Talishar と 1:1 にする（DESIGN.md §3-4）。Talishar は**入力のたびに** `ProcessMacros()`（`AI/PlayerMacros.php:3-160`）を回し、
次の規則で自動的にパス・自動選択する。runner.php のプレイヤー設定は既定値（record.py もそのまま）:
「常に優先権を持つ」0、「自動でターンを流す」0、「攻撃反応を飛ばす」0、「防御反応を飛ばす」0、「攻撃の近道のしきい値」0、
「強制ピッチの自動化」1、「YESNO はパスで答えない」0。装備の宝石（Gem、char の piece 9）はすべてオン（Gravy の装備は既定で 1 か 2）。

### 3.1 優先権の自動パス

| 状況 | Talishar の動き | 根拠 |
|---|---|---|
| `M` で手番・AP ≥ 1 | **必ず聞く**（出せるものが無くても。合法手が `pass` だけの判断点になる） | `AI/PlayerMacros.php:90-106`（条件に当たらない） |
| `M` で AP = 0、または非手番 | そのプレイヤーに `HasPlayableCard` が無ければ自動パス | `AI/PlayerMacros.php:90-99`、`HasPlayableCard`（:510-） |
| `INSTANT` | 同上（`HasPlayableCard` が無ければ自動パス）。ある場合でも、層の先頭が `ATTACKSTEP`・`DEFENDSTEP` なら自動パス | `AI/PlayerMacros.php:90-106,211-235` |
| `A`（手番） | **必ず聞く**（設定が既定なので） | `AI/PlayerMacros.php:27-33` |
| `D`（非手番） | **必ず聞く** | `AI/PlayerMacros.php:34-40` |
| `B` | 攻撃の対象がヒーローでない（Ally を攻撃）なら自動パス。ヒーローなら必ず聞く | `AI/PlayerMacros.php:41-48`、`IsHeroAttackTarget`（`CoreLogic.php:3352`） |
| `ENDPHASE`、`STARTTURN` | 常に自動パス（判断点にならない） | `AI/PlayerMacros.php:70-74` |
| `P` | 手札を全部ピッチしないと払えず、かつ 1 枚でも欠けると足りないとき（強制ピッチ）は、手札の先頭から自動でピッチ | `AI/PlayerMacros.php:78-89`、`ForcedPitchIndex`（:171-200） |
| 解決ステップ（`M` で層 `RESOLUTIONSTEP`）の非手番、`FINALIZECHAINLINK`、`CLOSINGCHAIN` | `HasPlayableCard` が無ければ自動パス（手番の解決ステップは「二重パス」で鎖を閉じる） | `AI/PlayerMacros.php:211-220` |

確かめたこと（v1 の試走 trace、`HasPlayableCard` を runner の作業用の複製から呼んで比べた）: `M`（AP 0 か非手番）と `INSTANT` で聞かれた判断点は、
`unsettled`（§3.4）のものを除き、すべて `HasPlayableCard` が真だった。手番・AP ≥ 1 の `M` は `HasPlayableCard` が偽でも聞かれていた（28/300）。
`B` は攻撃の対象がヒーロー（`THEIRCHAR`）のとき 259 回すべて聞かれ、Ally のときは `unsettled` の 7 回だけ。
`INSTANT` で層の先頭が `ATTACKSTEP` の判断点は `unsettled` のものだけ（10 回）。

ほかの自動パス: `INSTANT` で層の先頭がアイテム・オーラの起動・誘発で、その持ち物の宝石（hold priority、Items piece 5/6、Auras piece 7/8）が 0 なら自動パス
（`GetLayerGemStatus`、`AI/PlayerMacros.php:221-252`）。Gold・Goldkiss Rum は起動のコストで壊れるので、層の元が見つからず（null）この規則は効かない（推測。コードを読んだだけ）。

**重要**: 「聞くかどうか」は `HasPlayableCard`（各ゾーンで `IsPlayable` が真のものが 1 つでもあるか）で決まり、
§5 の「行き止まりの除外」や「解決ステップの近道の除外」の**前**の判定である。だから合法手の一覧が `[pass]` だけの判断点が出る
（例: Anka を押せる（`IsPlayable` は真）が能力の選択肢が空で行き止まり → 一覧は pass だけ。v1 の trace で `INSTANT` の pass だけの判断点の多くがこれ）。
`HasPlayableCard` は手札・アーセナル・装備（status 2 かつ宝石オン）・Ally・アイテム・オーラ…を見るが、**墓地は見ない**（`AI/PlayerMacros.php:510-`）。

### 3.2 プロンプトの自動選択

| 状況 | 動き | 根拠 |
|---|---|---|
| `BUTTONINPUT`、`BUTTONINPUTNOPASS`、`CHOOSENUMBER`、`NUMBERINPUT`、`CHOOSEMULTIZONE`、`CHOOSECHARACTER`、`CHOOSECOMBATCHAIN`、`CHOOSEARCANE`、`CHOOSEARSENAL`、`CHOOSEHAND`、`CHOOSEPERMANENT`、`CHOOSEMYAURA` で選択肢が 1 つ | 自動でそれを選ぶ | `AI/PlayerMacros.php:107-113,489-508` |
| `CHOOSECARD`、`CHOOSECARDID`、`CHOOSETOP`、`CHOOSEBOTTOM`、`CHOOSETHEIRHAND`、`CHOOSETHEIRCHARACTER`、`CHOOSETOPOPPONENT` で選択肢が 1 つ | 同上 | `AI/PlayerMacros.php:49-69` |
| `DYNPITCH` で選択肢が `0` だけ | 同上 | `AI/PlayerMacros.php:75-77` |
| `CHOOSEMULTIZONE`（MAY でない）で、効果の元が Gravy Bones（`gravy_bones_shipwrecked_looter`）などの一覧にあり、選択肢がすべて同じカード | 先頭を自動で選ぶ（Gravy の「Gold を壊す」で Gold が何枚あっても聞かない） | `AI/PlayerMacros.php:351-380` |
| `CHOOSEMULTIZONE`（MAY でない）・`CHOOSEHAND` で、選択肢がすべて「同じ状態の同じカード」（unique ID 以外が同じで、層・効果などから参照されていない） | 先頭を自動で選ぶ（例: 手札の同名カードだけが選択肢） | `InterchangeableChoices`（`AI/PlayerMacros.php:264-294,413-428`） |
| `CHOOSEMULTIZONE` で `MINCOUNT-n` と選べる数がちょうど n | 全部を自動で選ぶ | `AI/PlayerMacros.php:304-326` |
| `MULTICHOOSE*`（MAY でない）で最小数＝選択肢の数 | 全部を自動で選ぶ | `AI/PlayerMacros.php:429-436` |
| `MAY…` のプロンプト | 選択肢が 1 つでも**聞く**（パス＝選ばない、が別の結果になるので） | 上の一覧に無い |
| `YESNO` | 選択肢は常に 2 つなので聞く（「今ターンは聞かない」が押された元は自動で NO だが、record.py はその入力を使わない） | `AI/PlayerMacros.php:300-303` |
| `OK` | 必ず聞く（`ok` だけ） | `BuildPlayerInputPopup.php:245-252` |
| `PDECK` | ピッチゾーンが 2 枚以上で、全部が同じカードでないときだけ聞く（1 枚・全部同名なら自動で戻す）。手番→非手番の順 | `EndTurnPitchHandling`（`CoreLogic.php:3232-3257`） |
| `ARS` | 手番の手札が 1 枚以上で、アーセナルが空いているときだけ聞く | `PassTurn`（`Libraries/NetworkingLibraries.php:2440-2462`） |

### 3.3 解決ステップの「アクションを出す」近道

手番が解決ステップ（`M`、層 `RESOLUTIONSTEP`）でアクション（インスタントとして出せないもの）を押すと、Talishar はそれを出さずに手札に戻し、
パスして鎖を閉じ、鎖が閉じた後の `M` で**自動で出す**（`PlayCard`、`Libraries/NetworkingLibraries.php:2712-2763`、`StorePendingNAA`:1570、
自動で出す所 `AI/PlayerMacros.php:142-160`）。同じ結果は「pass → 鎖が閉じた後の M で押す」で出せるので、**合法手の一覧には入れない**（§5）。
アイテムの Gold（起動はアクション）も同じ扱い。

### 3.4 自動処理の 10 回の上限（`unsettled`）

`ProcessMacros` のループ（`AI/PlayerMacros.php:14-16`）は、1 回の繰り返しで自動の行動（自動パス・自動選択）を高々 1 つ行い、
行動が無ければ終わる。繰り返しの回数 `i` はフェイズ（`$turn[0]`）が変わると 0 に戻るが、**同じフェイズのまま 10 回**続くとループを抜ける。
層が 4〜5 個積まれた `INSTANT` を両者の自動パスで 1 つずつ解決していくと（1 層に 2 回のパス）、フェイズが `INSTANT` のまま上限に達し、
**本来は自動パスされる判断点で止まる**ことがある（v1 の trace 66 局で計 157 回、1 局に 0〜11 回）。その判断点では、次にどんな入力が来ても
（無効な入力でも）入力の処理の後でまた `ProcessMacros` が回り、続きから自動で進む。

- record.py はその判断点の行に `"unsettled": true` を付ける（入力なしで 1 回処理を回すと状態が変わる、で判定。`legal.php` の `LegalUnsettled`）。
- 例: `B` で攻撃の対象が Ally なのに聞かれる（本来は自動パス）。ブロックを 1 枚宣言すると、その直後に自動パスされる。
- **確かめ方（事実）**: Talishar の複製（`/tmp` の作業用。リポジトリには入れない）の `ProcessMacros` に回数の記録を入れて trace 3 局（g21・g23・g26、v1 の試走）を再生し、
  `unsettled` の判断点はすべて「直前の入力の `ProcessMacros` が 10 回目の繰り返しでも行動して終わった」所だった（逆に、10 回目で終わっても
  その後に自動の行動が無いなら `unsettled` にはならない）。
- エンジンは同じ回数の上限を持つ必要がある（`step` の自動処理を「同じフェイズで 10 回まで」にする）。数え方: 繰り返しの頭で「前の繰り返しからフェイズが変わったら i=0」、
  自動の行動を 1 つ行ったら続ける、i を 1 増やし、i=10 か行動が無ければ終わる。

### 3.5 Ally の能力の選び方

Ally（Anka、Chum、Sawbones、Riggermortis、Scooba）を押す（mode 24）と、使える能力が 2 つ（`Attack` と `Instant`）なら `BUTTONINPUT`
（`Choose_which_ability_to_activate`）で聞く。1 つならそれが自動で選ばれる（§3.2）。Anka・Chum は `IsPlayable` が「手札に watery grave が
あるか」で真になるが（`CardDictionary.php:1912-1917`）、能力の選択肢が空になることがあり、そのときは行き止まり（§5.2）として一覧から除く。

### 3.6 ARS でのほかの行動

`ARS` でも Talishar の画面は手札以外のゾーンを `IsPlayable` で押せる（`BuildGameState.php:1367-1368` は phase `P` 以外で Ally を押せる）。
手番に AP が残っていれば Ally の攻撃（`IsPlayable` の Ally の特例、`CardDictionary.php:1912-1923`）が `ARS` で出せる。実際に受け付けられることを確かめた。

### 3.7 プレイヤー設定で判断点が変わる所（runner.php・record.py は既定値のまま）

| 設定（`Libraries/PlayerSettings.php` の `$SET_…`、番号） | 既定 | 変えると |
|---|---|---|
| AlwaysHoldPriority（0） | 0 | 1 なら `M`（AP 0・非手番）・`INSTANT`・解決ステップで `HasPlayableCard` が無くても自動パスしない（`AI/PlayerMacros.php:90-106,211-235`） |
| SkipARs（4）／SkipDRs（5）／PassDRStep（6） | 0 | 1 なら `A`（手番）／`D`（非手番）を自動パス（:27-40） |
| ShortcutAttackThreshold（9） | "0" | "99" なら `B`・`D` を常に自動パス、"1" なら攻撃力 1 以下で自動パス（:117-135） |
| AutoPassTurn（36） | 0 | 1 なら `A`・`D`・`M`・`INSTANT` を自動パス |
| AutoPitchForced（49） | 1 | 0 なら強制ピッチ（§3.1）も聞く |
| RequireYesNoAnswer（50） | 0 | 1 なら `YESNO` でパスできない（どちらにせよ一覧には入れていない） |
| 装備の宝石（char piece 9） | Gravy の装備はすべてオン（1 か 2） | オフの装備は `HasPlayableCard` で数えられず、それしか無ければ自動パスになる |

### 3.8 v1.1 のプールで加わる自動処理・判断点の規則

- **Crown of Dominion**: 開始時に Gold を 1 つ作る（`StartEffects.php:153-161`。決定キューの `PUTPLAY` で、聞かない）。trace の最初の行の `state` で
  その席の `items` に `gold` がある（v1.1 の trace で確認）。エンジンは開始局面にこの Gold を置く。
- **Arcane Barrier**（Nullrune Hood・Scuttle Toes）: プールに秘術（arcane）ダメージを与えるカードが無い（文面で確認）ので、払うかどうかのプロンプト
  （`CHOOSEARCANE`）は出ない。Nullrune Hood は防御 0 の装備としてブロックにだけ使われる。
- **Base of the Mountain** の追放は 1 枚ずつ MAYCHOOSEMULTIZONE で聞き、パスで終わる（選択肢が 1 つでも MAY なので聞く）。
- **OPT**（Eye of Ophidia）: ピッチの誘発が層に積まれ、両者がパスして解決すると OPT で聞く。OPT は選択肢がいくつでも聞く（自動選択の規則に無い。
  見たカードが 1 枚のときも聞くかは未確認: 推測では聞く）。
- **Golden Tipple の赤・黄は Talishar の CC で使用禁止**（`APIs/JoinGame.php:1056-1064` の禁止リスト）。runner.php はデッキの合法性を見ないので
  v1.1 の trace（入れ替えデッキ）には入っている（挙動は青と同じコード）。実戦のデッキ探索では候補から外す（S2 の報告と同じ）。
- **相手のデッキリスト**（席ごとに違うデッキ）で判断点の規則は変わらない（runner.php はデッキファイルを席ごとに書くだけ。v1.1 の trace は席ごとに違うデッキ）。

---

## 4. 正規化した入力の語彙

カード名（Talishar のカード ID）で表す。**同名の手札・墓地・デッキ・アイテム・オーラは同じ入力**（生の入力にするときは先頭の 1 枚）。
Ally は `slot`（Talishar の Ally の配列の順＝場に出た順。0 から。前の Ally が場を離れると詰まる）で区別する。

| t | 他の項目 | 判断点 | 生の入力（runner.php） | 意味 |
|---|---|---|---|---|
| `pass` | — | 優先権・MAY プロンプト | `{"mode":99}` | パス／選ばない（MAY…）。優先権ではブロック宣言の終了、アーセナルに置かない、も兼ねる |
| `play` | `from`: `hand`/`arsenal`/`grave`/`banish`、`card` | M・A・D・INSTANT・ARS | hand: 27（手札の添字）、arsenal: 5、grave: 36、banish: 14 | カードをプレイ（墓地は watery grave） |
| `pitch` | `card` | P | 27 | 手札をピッチ |
| `block` | `from`: `hand`/`char`/`arsenal`、`card` | B | hand: 27、char: 3、arsenal: 5 | ブロックに 1 枚足す |
| `ability` | `zone`:`char`、`card` | 優先権 | 3（char の添字） | ヒーロー・装備の起動能力 |
| `ally` | `slot`、`card` | 優先権 | 24（Ally の添字） | Ally を押す（能力の選択は続く BUTTONINPUT） |
| `item` | `card` | 優先権 | 10 | アイテム（Gold、Goldkiss Rum）の起動 |
| `aura` | `card` | 優先権 | 22 | オーラの起動（v1 のプールには無い） |
| `arsenal` | `card` | ARS | 4（`card` はカード ID） | 手札をアーセナルに裏向きで置く |
| `bottom` | `card` | PDECK | 6（`card` はカード ID） | ピッチゾーンのカードをデッキの下へ |
| `yes` / `no` | — | YESNO | 20、`button` YES/NO | |
| `button` | `label` | BUTTONINPUT など | 17、`button`＝label | ボタン（`Attack`、`Instant` など） |
| `number` | `value` | CHOOSENUMBER など | 7 | 数（v1 では未出現） |
| `choose` | `zone`、`card`、（`slot`、`down`） | CHOOSE…・MAYCHOOSE… | 16（`card`＝選択肢の文字列）。デッキは 11、CHOOSECARD は 23 | 1 つ選ぶ |
| `multi` | `items`（`{zone,card,…}` を並べ替えた列） | MULTICHOOSE…、MAXCOUNT 付きの CHOOSEMULTIZONE | 19、`chk`＝選択肢の添字 | 複数を選ぶ（v1 では未出現） |
| `ok` | — | OK | 99 | 見た |
| `order` | `cards`（誘発のカード ID の列。**後ろほど先に解決**） | ORDERTRIGGERS | `{"mode":"REORDER","button":"a,b"}`（ProcessInput の `REORDER`、`Libraries/NetworkingLibraries.php:1404-1407`、`ApplyTriggerOrder`:1655-） | 誘発の順番 |
| `opt` | `top`、`bottom` | OPT | `{"mode":"OPT","button":上の列,"card":下の列}`（runner.php が `OptAndLog` を呼ぶ） | 見たカードを上下に並べる。`top` の先頭がデッキの一番上、`bottom` は先頭から順にデッキの下へ（`bottom` の最後が一番下）。全部の分け方×並べ方を列挙（2 枚なら 6 通り。同名は 1 つ）。v1.1（Eye of Ophidia）で出現 |
| `handtop` / `handbottom` | `card` | HANDTOPBOTTOM | 12 / 13 | （v1 では未出現） |
| `choosetop`/`choosebottom`※ | `card` | CHOOSETOP / CHOOSEBOTTOM | 8 / 9 | （v1 では未出現。 ） |

`choose` の `zone`（選択肢の接頭辞から）: `myhand`、`theirhand`、`mygrave`、`theirgrave`、`mydeck`、`theirdeck`、`myitems`、`myally`、`theirally`、
`theirauras`（v1.1: Violent Gusto）、`theirbanish`（v1.1: Circlet of Eternal End）、`mychar`、`theirchar`（ヒーローを攻撃の対象にするのは `{"zone":"theirchar","card":"gravy_bones_shipwrecked_looter"}`）、`myarsenal`、`mybanish`、`layer`、`chain`、
`card`（CHOOSECARD などカード ID そのもの）、`effect`（今ターンの効果。`card` は効果 ID。同じ効果が 2 つあっても 1 つの入力。
Talishar は同じ効果どうしでも聞くので、合法手が 1 つだけのこの判断点はエンジンも作る）。Ally には `slot`、墓地の裏向きのカードには `"down":true` が付く（表と裏は別の入力）。
「自分」「相手」は**答えるプレイヤーから見て**。

正規化入力 → 生の入力: runner.php に `{"n":正規化入力}` を送ると、その判断点で Talishar が受け付ける入力（行き止まりの除外の前）から同じ正規化入力のものを探して
1 手進める（見つからなければ `error`）。Python からは record.py の `Talishar.step_norm()`。

---

## 5. 合法な入力の一覧の作り方（legal.php）

### 5.1 受け付けられる入力

優先権の判断点では、各ゾーンの各カードについて、Talishar の画面が押せるとする条件（`BuildGameState.php`）と、ProcessInput の各 mode が
受け付ける条件（`Libraries/NetworkingLibraries.php:31-`、ほぼすべて `IsPlayable`、`CardDictionary.php:1735-`）の**両方**を満たすものを出す:

| ゾーン | 条件 |
|---|---|
| 手札（27） | `IsPlayable(card, phase, "HAND", i)`。`ARS` では全部（mode 4） |
| アーセナル（5） | `P` 以外で `IsPlayable(…,"ARS",i)`（`BuildGameState.php:1173`） |
| 装備・ヒーロー（3） | status > 0（壊れていない）かつ `IsPlayable(…,"CHAR",i)`（`BuildGameState.php:984-985`） |
| 墓地（36） | （`PlayableFromGraveyard` かつ表向き、または `AbilityPlayableFromGraveyard`）かつ `IsPlayable(…,"GY",i)`（`BuildGameState.php:857-858`） |
| アイテム（10） | `IsPlayable(…,"PLAY",i)` |
| Ally（24） | `IsPlayable(…,"PLAY",i)` かつ（status 2 かタップされていない）（`BuildGameState.php:1367`） |
| オーラ（22） | status 2 かつ `IsPlayable`（`BuildGameState.php:1418`） |
| パス（99） | `CanPassPhase(phase)`（`CoreLogic.php:3175-`。`P` ではパスできない。`B` で装備のブロックが必要なときも不可） |

プロンプトでは `$turn[2]` の選択肢をそれぞれ 1 つの入力にする（§4 の表の mode）。`MAY…` には `pass` を足す。

### 5.2 行き止まりの除外

Talishar は**払えないコストのカードのプレイも受け付ける**（`IsPlayable` は資源を見ない）。受け付けた後は `P` で止まり、人は undo するしかない。
同じく、Anka・Chum を `INSTANT` で押すと能力の選択肢が空の `BUTTONINPUT` で止まることがある。これらは対局が進まなくなるので**一覧から除く**:

- 入力を試し（状態は後で書き戻す）、その後の状態が「行き止まり」なら除く。
- 行き止まり: `P` で「浮いている資源（Resources piece 0）＋手札のピッチできるカードのピッチ値の合計 < 必要な資源（piece 1）」、
  またはプロンプトで、受け付けられる入力が 1 つも無いか、どれを選んでも行き止まり（4 段まで先を見る。それより深い連鎖は進められるとみなす。推測）。
- `pass` は除かない。

エンジン側の規則としては「コスト（ピッチで払う分）を払えないカード・能力は出せない」「選べる能力が無い Ally は押せない」に当たる。

### 5.3 数えない入力（Talishar は受け付けるが一覧に入れない）

| 入力 | 理由 |
|---|---|
| YESNO でのパス | NO と同じ（`PassInput`、`Libraries/NetworkingLibraries.php:1729-1731`） |
| BUTTONINPUT でのパス（既定のボタンがあるとき）、CHOOSENUMBER・CHOOSEARCANE でのパス | 既定のボタン・`0` と同じ（:1732-1740） |
| ORDERTRIGGERS でのパス | 既定の順（`DefaultTriggerOrderCardIDs`、:1606-1617）を受け入れる。同じ並びの `order` と同じ結果（2 例で状態を比べて確認） |
| CHOOSETRIGGERS でのパス（v1.1） | `Mine` と同じ（`PassInput`、`Libraries/NetworkingLibraries.php:1732-1734`）。record.py は v1 から `EXCLUDED_PASS_PROMPTS` に入れている |
| OPT でのパス（v1.1） | `$turn[2]` の今の並び（初めは見た順のまま全部が上）で `OptAndLog` する（`PassInput`、`Libraries/NetworkingLibraries.php:1762-1778`）。`{"t":"opt","top":[見た順],"bottom":[]}` と同じ状態になる（test_record.py `test_opt_pass_equals_keeping_order`）。record.py は `OPT` を `EXCLUDED_PASS_PROMPTS` に入れて `pass_shortcut` と数える |
| PDECK でのパス | ピッチゾーンを今の順でまとめて戻す近道（`bottom` を先頭から順に選ぶのと同じ。:1754-） |
| 解決ステップのアクションの近道 | §3.3 |
| 同名の 2 枚目以降 | 同じ正規化入力（先頭の 1 枚と同じ結果。違う状態のもの（裏向きの墓地、Ally）は別の入力にしてある） |
| 設定・表示の入力（26、102〜106、113、115「今ターンは聞かない」、101「ブロックと反応をまとめてパス」、100「鎖を閉じる」） | 判断ではなくプレイヤー設定。設定を変えると以後の判断点が変わる |
| undo・投了など（10000 番台、100000 番台） | 判断ではない |

### 5.4 検査（record.py --check）

判断点を無作為に選び、(a) 一覧の入力をすべて試して受け付けられる（状態が変わり、行き止まりでない）こと、(b) 一覧に無い候補
（手札・アーセナル・装備・墓地・アイテム・Ally・オーラの全部を IsPlayable で絞らずに、と パス）がすべて受け付けられないことを確かめる。
試すたびに runner が書いた gamestate（ファイルとキャッシュ）を書き戻す（Talishar の undo は使わない）。
「受け付けられた」は「状態が変わり、かつ何もしない入力（手札の存在しない添字）を入れたときと結果が違う」で判定する
（§3.4 の止まった判断点では無効な入力でも自動処理が進むため）。5.3 の数えない入力に当たるものは `excluded` として別に数える。
同じ入力列を別のプロセスで再生しても同じ状態になる（Talishar の乱数は状態から種を作る: `SeedRandom`、`Libraries/CoreLibraries.php:65-94`）ことも
test_record.py で確かめる。

---

## 6. trace の形式（traces/g<seed>.jsonl）

1 局 1 ファイル、1 行 1 JSON。

- 1 行目: `{"v":2,"talishar_commit":"<sha>","seed":<int>,"scenario":{…runner.php に渡したもの…}}`
  - 版 2（gravy v2、PR #22 レビュー 重大3・4）: 追放のカード（追放からのプレイ mode 14、MYBANISH・THEIRBANISH の選択肢）と今ターンの効果
    （CURRENTTURNEFFECTS の選択肢）は、同じ名前でも状態（追放は mod の TT・INT・裏向き、Gate の許可、どの Horror の許可か。効果は残りの回数
    NumUses）が違えば別の入力。同じ名前の中で最初に出た組は今までの形、2 組目以降は `"i"`（その組の最初の位置: 追放の位置、効果の添字）が付く
    （legal.php `LegalSplitClasses`、エンジンの `A_ALT`）。版 1 の記録はこれらを名前で 1 つにまとめていたので、replay は名前で比べる。
  - v1.1: `record.py --decks`／`--swap` で作った局は `"decks":{"p1":{"base":元のリストのファイル,"k":入れ替えた枚数,"swaps":[[抜いた札,足した札],…],"trimmed":[60 枚にそろえるため抜いた札],"equip":[…]},"p2":…}` が付く（記録のためだけ。エンジンは `scenario` だけを読む）。
  - `scenario`: `p1`/`p2` の `hero`、`weapons`、`equip`、`deck`（上から順）、`hand`（開始時の手札。make_scenario.py: seed でデッキを切り、先頭 4 枚が手札）、
    `first`（先攻）、`format`（`cc`）、`turn`（0）、`talishar`（空）。runner.php はこの手札・デッキを開始時の引きの後で上書きする（「Rig the zones」）。
- 2 行目から 1 判断点 1 行:
  `{"k":<連番>,"state":<入力前の Snapshot>,"legal":[正規化入力…],"input":<選んだ正規化入力>,"raw":<runner に送った生の入力>,"log":[入力後の Talishar のログ…]}`
  - 付くことがある項目: `"shuffled":[プレイヤー…]`（この入力の間にそのプレイヤーのデッキがシャッフルされた。ログの「deck was shuffled」から）、
    `"rand":true`（この入力の間に Talishar が乱数を引いた: `GetRandom` が種を入れた）、`"unsettled":true`（§3.4）、
    `"check":{…}`（§5.4 の検査の結果。`bad` が空なら合格）、`"error"`（入力が受け付けられなかった。あれば record.py のバグ）。
  - 乱数の結果（シャッフル後のデッキ順など）は**次の行の `state`** にある。エンジンは再生時にそれで上書きする。
- 最終行: `{"k":n,"state":<Snapshot（winner ≠ 0）>,"legal":[],"input":null}`
  - 打ち切った局（`--max-moves`、既定 4000）は最終行が `{"k":n,"state":…,"legal":[…],"input":null,"stop":"max_moves"}`。
    Talishar はデッキが尽きても終局しないので、両者のデッキと手札が尽きて攻撃しない（できない）とパスが永遠に続くことがある
    （v1 の試走 64 局で 1 局。成果物の traces には終局した局だけを入れた）。

ゾーンの並び（エンジンが同じ順を持つと比べやすい）: 手札は引いた順に後ろへ足し、出したカードを抜いて詰める。墓地・ピッチゾーン・追放は後ろへ足す。
デッキは上から。Ally・アイテム・オーラは場に出た順。

### 乱数を使う所（v1 のプール）

v1 の trace で `rand`/`shuffled` が付いたのは **Call to the Grave のサーチでカードを選んだとき**（デッキのシャッフル）だけ。
Call to the Grave でパス（選ばない）したときはシャッフルしない（trace で確認）。デッキが 1 枚以下ならシャッフルしても乱数を引かない（`Deck::Shuffle`、`Classes/Deck.php:171-188`）。
プールのほかのカード（Murderous Rabble・Saltwater Swell の公開、Chart の 2 枚、Blood in the Water・Jittery Bones のデッキの上の破壊、Compass の確認）は
デッキの上を見るだけで乱数を使わない（コードを読んだ範囲と trace の両方で）。開始時のシャッフルは runner がシナリオのデッキ順で上書きするので trace には出ない。

### 乱数を使う所（v1.1 のプール）

v1.1 の trace（§9.2）でも `rand`／`shuffled` が付いたのは **Call to the Grave のサーチでカードを選んだとき**だけ。v1.1 で足したカードの効果
（Eye of Ophidia の opt、Sink Below・Crown of Providence の「デッキの下に置いて 1 枚引く」、Scrub the Deck のデッキの上の破壊、Cheating Scoundrel の賭け、
Sea Floor Salvage・Circlet の裏向き）は乱数を使わない（Talishar のコードを読んだ範囲と trace の両方。賭けの勝敗は戦闘の結果で決まる）。
乱数の結果（シャッフル後のデッキ順）は v1 と同じく次の行の `state` の `deck` にある。

---

## 7. Snapshot の項目（state）

既存の項目（runner.php `Snapshot()`）:

| 項目 | 意味 |
|---|---|
| `phase` | `$turn[0]` |
| `current` / `main` | 答えるプレイヤー / 手番（1 か 2） |
| `winner` | 0 なら続行中 |
| `ap` | 手番の残りのアクションポイント |
| `turn` | ターン数（0 から） |
| `options` | `$turn[2]`（プロンプトの選択肢、優先権では前のフェイズなど） |
| `option_cards` | 選択肢それぞれが指すカード |
| `dq_card`、`dq_context` | プロンプトの元のカード、ヘルプ文（HTML を含む） |
| `layers`、`layer_cards`、`layer_players` | 層（スタック）。先頭が一番上。`TRIGGER`・`RESOLUTIONSTEP`・`ENDTURN` などの特殊な層を含む |
| `chain`、`chain_owner` | 今の鎖のリンクのカード（攻撃・ブロック・反応）と持ち主 |
| `links`、`past_links`、`past_link_cards` | 解決済みのリンクの数・カード |
| `p1`/`p2`.`life`、`hand`、`deck`（上から）、`grave`、`banish`、`pitch`、`arsenal`、`auras`、`items`、`permanents`、`allies`、`resources`、`tapped`、`marked` | 各ゾーンのカード ID の列（Talishar の配列の順） |
| `p1`/`p2`.`ally_state` | Ally ごとの `[id, status(2 使える/1 使った), life, tapped]` |
| `p1`/`p2`.`char` | ヒーロー・装備ごとの `[id, status(2 使える/1 使った/0 壊れた), 防御カウンター, tapped]` |

担当 A が足した `x`（Talishar の配列を piece ごとに切っただけ。各 piece の意味は `Constants.php:25-290` のコメント）:

| 項目 | 中身 |
|---|---|
| `x.turn` | `$turn` 全体 |
| `x.first` | 先攻 |
| `x.effects` | 今ターンの効果（currentTurnEffects）: `[効果 ID, プレイヤー, 対象の unique ID, 残り回数]` の列 |
| `x.next_effects` | 次ターンの効果 |
| `x.layers` | 層の全 piece（`[ID, プレイヤー, パラメータ, 対象, 追加コスト, 元の unique ID, 層の unique ID]`） |
| `x.chain_links`、`x.link_summary` | 解決済みリンクの全 piece |
| `x.ccs` | combat chain state（名前 → 値。攻撃の対象 `AttackTarget`、`CachedTotalPower` など） |
| `x.dq`、`x.context` | 決定キュー、効果の元（EffectContext。古い値が残ることがある） |
| `x.p1`/`x.p2`.`class_state` | class state のうち既定値でないもの（名前 → 値。ターンのカウンター類: `NumCardsPlayed`、`CardsEnteredGY`、`NumAllyPutInGraveyard` など。名前は `Constants.php:331-486`） |
| `.resources` | `[浮いている資源, 支払い中に必要な資源]` |
| `.char`、`.grave`、`.arsenal`、`.items`、`.auras`、`.allies`、`.pitch`、`.banish` | 各ゾーンの全 piece（墓地は `[ID, unique ID, mod（"DOWN" は裏向き）]`、アーセナルは `[ID, 向き(UP/DOWN), …]`、Ally は `[ID, status, life, frozen, …, tapped(11), …]`） |
| `.char_effects` | キャラクター効果 |

比べてよいもの・いけないもの: unique ID（`;;3`、`2;riggermortis_yellow;484` のような値）・`x.context` はエンジンが同じ値を持つ必要はない。
カード ID の並び、数値（ライフ、資源、status、カウンター、AP）、向き、`class_state` のカウンターは一致させる。

---

## 8. Gravy ミラーで知っておくこと（trace から）

- ヒーローの能力（`ability`/`gravy_bones_shipwrecked_looter`）は Gold を壊すコストの選択を聞かない（同じカードなので自動。§3.2）。続けて `CHOOSEHAND`（捨てるカード）を聞く。
- 攻撃の対象: 相手に Ally がいると `CHOOSEMULTIZONE`（`Choose_a_target_for_the_attack`）で相手ヒーロー（`theirchar`）か Ally（`theirally`）を選ぶ。
  対象が Ally の攻撃は `B` を聞かない（§3.1）。
- Chart the High Seas: `OK`（2 枚を見せる）→ 青があれば `YESNO`（ピッチするか）→ はいなら `CHOOSEMULTIZONE`（どれを）。
- Blood in the Water・Jittery Bones: `MAYCHOOSEMULTIZONE` で手札（捨てる）かデッキの上（`mydeck`、破壊）か、パス。
- v1.1: Ally の攻撃の対象の選択（`Choose_a_target_for_the_attack`）が増える（Ally が多いデッキ）。ヘルプ文が `Choose_whose_deck_to_scrub` などのとき、
  `dq_card`（効果の元）には前の効果のカードが残っていることがある（Scrub the Deck・Skeletal Puppetry で確認）。照合に `dq_card` を使わない。
- v1.1: 両者のデッキと手札が尽き、残った Ally が攻撃のコスト（資源）を払えないと、どちらも攻撃できずパスが続いて終局しない（160 局中 5 局。§9.2）。

## 9. 出現回数（v1 の trace）

作り方: `python3 tools/talishar/record.py --games 68 --seed0 1000 --out traces/ --jobs 2 --check 0.05 --max-moves 3000`
（seed 1000〜1067。打ち切りの 2 局 g1050・g1067 は `traces/unfinished/` に移した）。置き場所: `traces/`（git 管理外、612 MB）と
`/mnt/project-files/gravy/traces_v1.tar.gz`（15 MB）。集計の全文は `traces/COVERAGE.txt`（`coverage.py traces/*.jsonl` の出力）。

- 66 局すべて終局。判断点 45,662（1 局 376〜965、平均 691.8）。
- 判断点の種類: INSTANT 13,706、M 10,210、A 4,531、D 4,222、CHOOSEMULTIZONE 3,126、P 2,446、B 2,135、CHOOSEHAND 1,391、
  MAYCHOOSEMULTIZONE 1,324、PDECK 950、ARS 889、OK 249、MAYCHOOSEDECK 217、YESNO 211、BUTTONINPUT 53、ORDERTRIGGERS 2。
- 入力の種類: pass 17,043、ability 7,676、choose 5,408、ally 5,251、play 4,756、pitch 2,446、bottom 950、arsenal 665、block 634、
  item 318、ok 249、yes 107、no 104、button 53、order 2。
- 印: unsettled 157、shuffled 123、rand 120（すべて Call to the Grave のサーチ）。
- 検査（§5.4）: 2,289 判断点で、一覧の 7,254 入力すべてが受け付けられ、一覧に無い 49,287 候補はすべて受け付けられなかった（bad 0）。
  数えない入力として除いたもの: 行き止まり 234、パスの近道 59、解決ステップの近道 49。
- プール（`data/pool.txt`）の全カードが 1 回以上使われた（プレイ・ピッチ・ブロック・起動のどれか）。プロンプトの分岐は §2 の表のものが
  すべて両方向（はい/いいえ、選ぶ/パス、Attack/Instant）出ている。少ないもの: ORDERTRIGGERS 2、Tip the Barkeep の YESNO 17、
  効果の選択（Sawbones の防止）20、BUTTONINPUT 53。
- 出ていないもの（v1 のプールでは起きない、または未確認）: `multi`（複数選択）、`number`、`opt`、`handtop`/`handbottom`、`choosetop`/`choosebottom`、
  `aura`（Loan Shark には起動能力が無い）、Ally・装備以外からのブロック（アーセナルからのブロックは条件が無く不可）。

## 9.2 出現回数（v1.1 の trace、担当 T1。**古いプールでの記録**）

> この節の記録（`traces_v11/`）は、プールが 69 枚（その後に外した Violent Gusto・Exorcism・Circlet of Eternal End・Scuttle Toes・Nullrune Hood・
> Scrub the Deck と、CC 禁止の Golden Tipple 赤・黄を含む）で、相手を問わない人間のリスト 40（`data/decks/human_1207/`、削除済み）を使っていたときのもの。
> 外したカードが出てくる局は今のエンジンの照合に使えない。今のプール（61 枚）とミラー用のリスト（`data/decks/mirror_1207/`）での記録は §9.3。


作り方（`/tmp/agentT1/run_v11.sh` と `run_focus.sh` の中身）:
```
python3 tools/talishar/record.py --decks data/decks/human_1207 data/decks/gravy_best_1207.json --swap 12 --swap-from v11 \
  --games 40 --seed0 {3000,3040,3080,3120} --out traces_v11 --jobs 2 --check 0.02 --max-moves 2000
python3 tools/talishar/record.py --decks …（同じ） --swap 12 --swap-from cheating_scoundrel_red,violent_gusto_red,loan_shark_yellow,skeletal_puppetry_blue,\
  scrub_the_deck_blue,loot_the_arsenal_blue,sink_below_red,back_alley_breakline_red,back_alley_breakline_yellow,saltwater_swell_yellow,restless_bones_blue,give_no_quarter_blue \
  --games 32 --seed0 3200 --out traces_v11 --jobs 2 --check 0.02 --max-moves 2000
```
基本のリストは人間のリスト 40（`data/decks/human_1207/`）と `gravy_best_1207.json` から席ごとに選び、0〜12 枚（平均 6.1）を v1.1 のカードに入れ替え、装備は部位ごとに候補を順に回した。
v1.1 のカードの重みは 2 倍、v1.1 の装備のブロックは 6 倍（record.py `V11_WEIGHT`、`V11_EQUIP_BLOCK_WEIGHT`）。置き場所: `/home/user/gravy/traces_v11/`（git 管理外、1.5 GB）、
`/mnt/project-files/gravy/traces_v11.tar.gz`（38 MB）。集計の全文は `traces_v11/COVERAGE.txt`。打ち切りの 5 局（g3019・g3072・g3091・g3102・g3111、§8）は `traces_v11/unfinished/`。

- 187 局すべて終局。判断点 122,441（1 局 263〜1035、平均 654.8）。
- 判断点の種類: INSTANT 36,869、M 27,342、A 11,150、D 10,566、CHOOSEMULTIZONE 8,003、P 7,797、B 6,761、PDECK 3,399、CHOOSEHAND 3,187、
  MAYCHOOSEMULTIZONE 2,675、ARS 2,427、OK 596、MAYCHOOSEDECK 558、YESNO 453、ORDERTRIGGERS 208、BUTTONINPUT 195、**OPT 157**、**MAYCHOOSEHAND 88**、**CHOOSETRIGGERS 10**。
- 入力の種類: pass 44,380、ability 19,720、ally 13,762、play 13,269、choose 13,200、pitch 7,797、bottom 3,399、block 2,739、arsenal 1,911、item 645、ok 596、
  no 231、yes 222、order 208、button 205、**opt 157**。
- 印: unsettled 529、shuffled 322、rand 312（すべて Call to the Grave のサーチ）。
- 検査（§5.4）: 2,536 判断点で、一覧の 7,880 入力すべてが受け付けられ、一覧に無い 61,139 候補はすべて受け付けられなかった（bad 0）。
  数えない入力: 行き止まり 278、パスの近道 92、解決ステップの近道 72。
- プール（pool.txt ∪ pool_v11.txt、69 枚）のうち Crown of Dominion 以外の全カードが 30 回以上使われた（プレイ・ピッチ・ブロック・起動などの合計。最少は
  Carrion Crown・Circlet・Crown of Providence・Golden Tipple 黄・Tricorn の 54、Loot the Arsenal 63）。Crown of Dominion は起動能力も防御値も無いので
  「使う」入力が無い（52 席で装備、開始時の Gold は §3.8）。
- 少ない・出ていない分岐: Cheating Scoundrel の「負けの置き換え」YESNO は 3 回とも yes（no は未出現）、その後の MAYCHOOSEHAND 3 回、CHOOSETRIGGERS 10 回、
  Scuttle Toes のアンタップの選択 2 回、Skeletal Puppetry の代替コスト 17 回（選ぶ 9・パス 8）。
  **未出現**: Violent Gusto の「相手のオーラを戻す」（`theirauras`。Gusto がヒーローを攻撃し、相手にオーラ（Loan Shark）がある局面が無かった）、
  Circlet of Eternal End の「攻撃側の追放を裏向きに」（攻撃側の追放が空だと聞かない。攻撃側の追放は Base of the Mountain でしか増えない）。
  この 2 つは S1・S2 の仕様書（`rules_cards_v11_a.md` s11、`rules_cards_v11_b.md` t5）の手で作った局面で確かめてある。

