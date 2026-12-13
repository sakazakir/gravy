# NOTES_fix.md — 担当 C2（エンジンを Talishar の記録と全一致にする）の作業メモ

基準: コミット 549f06e で replay = 66 局中 38 局が最後まで一致、35,524 手。bench 約 360〜455 ns/手（他の負荷でぶれる）。

## 直したずれ
1. Jittery Bones の選択肢: デッキが空なら MYDECK-0 を足さない（SEAShared.php:425-428）。Blood in the Water は空でも足す。→ 43 局 / 36,434 手。

2. Blood in the Water でデッキの上を壊しても Back Alley Breakline は誘発しない（AddGraveyard の誘発は EffectContext が A/AA/E のときだけ、CardSetters.php:803-806）。→ 45 局。
3. 自動処理の上限で止まった B（対象が Ally）でブロックすると、攻撃対象 "THEIRALLY-i" を防御側から見て引くので、攻撃側に i 番目の Ally が無いと
   MISSINGTARGET → カードはチェインに入らず墓地、CloseCombatChain（CLOSESTEP の層）。AA・Ally・オーラ以外は ResolveCard で手番側の墓地にも複製。
   Tip the Barkeep は行き先 "-" で消える。不変量用に Player.card_adj を追加。→ 49 局 / 39,193 手。
   調べ方: /tmp/agentC2/Tal（Talishar の複製）に backtrace を書く print を入れ、/tmp/agentC2/tal.py で trace の raw 入力を流して再現。

4. Sawbones の防止の選択（CHOOSEMULTIZONE、CURRENTTURNEFFECTS-i）と繰り返し（ダメージが残る間、効果を 1 つずつ使う）。
   DEALDAMAGE を FINALIZEDAMAGE と PROCESSDAMAGEPREVENTION に分けた。行動 A_EFFECT（index 496..528、N_ACTIONS 496→528）を追加。→ 59 局 / 42,694 手。

5. ABILITY の層: 解決で CS_LayerResolved を立てない／CountPlayedLayers に ABILITY・CLOSESTEP を数える（優先権の相手）。→ 61 局 / 43,868 手。

6. ORDERTRIGGERS（同時誘発の順）: TRIGGERORDERING を Talishar どおり 1 人ずつ（ORDERTRIGGERS か ADDPRELAYERTOSTACK FIRST）、
   最後に TRIGGERTRIGGERS 相当（答える人を手番に）。ヒット時の効果の誘発は効果を後ろから積む（cc_hit_seq）。A_ORDER の引数 = 違う並びの番号。
   CHOOSETRIGGERS（両者に誘発）は未実装（trace に出ない）。→ 63 局 / 44,980 手。

## 残っているずれ（最新の replay の止まった所）
（下に更新）

## 試した仮説と結果

## 修正7・8（コミット済み）
- 7: Goldkiss Rum の次の攻撃効果は層のステップ・チェイン中なら currentTurnEffectsFromCombat に保留し、リンクの終わりで効果へ（CardLogic.php:76-81,203-219; NetworkingLibraries.php:2226）。
- 8: $EffectContext を Game.ctx として持ち、Gravy の文脈で全部同じカードの選択は自動で先頭（AI/PlayerMacros.php:351-380）。
- 結果: traces 66/66 局、45662 手。selfplay 1000 局 OK（621 ns/手）。

## traces2（96 局）の修正（コミット済み）
- 最初 93/96（g2014・g2036・g2089 がずれ）。
- 9: PlayCard の 1 回目に CS_AbilityIndex = プレイ元の添字（NetworkingLibraries.php:2776）。層の解決でも能力を選ばないカードは添字（RESUMEPLAY の $cachedAbilityIndex）。g2014。
- 10: Fearless の名前が "-" だけのときもボタンが自動で選ばれ Ability になる（NetworkingLibraries.php:3576-3583）。9 で g1008 などが崩れたのを直した。
- 11: 手札から出した Ally は種類 ""（CardDictionary.php:1257）なので is_layer_step で添字を見ない。g2067・g2072。
- 12: 一番下が CLOSESTEP の層は優先権なしで解決（CardLogic.php:468-470）。g2036。
- 13: 1 枚の防御の下限 0（CoreLogic.php:258）。g2089。
- 結果: traces 66/66・traces2 96/96（計 162 局、116858 手）。selfplay 1000 局 OK。

## 厳しい照合（コミット済み）
- replay は既定で state.x も比べる（--loose で外す）。比べる項目: 今ターンの効果（名前/プレイヤーの多重集合）、class state（NumGoldCreated・
  NumAllyPutInGraveyard・NumWateryGrave・NextNAACardGoAgain・NumActionsPlayed・NumCardsPlayed）、墓地の裏向き、アーセナルの向き、
  Ally（status・life・tapped）、装備（status・防御カウンター・on chain・tapped）、資源 2 つ、ccs（AttackTarget・DamageDealt・AttackPlayedFrom）。
- 入れた直後は 0/162 局（#0 で装備の uses が違う → Talishar の値はカードごとの定数なので外した）。
- 直したもの: NumActionsPlayed（場以外からの Chum/Anka/Sawbones は "I"）、AttackTarget の添字を対象決定時に固定、
  攻撃に当たった効果をリンクの終わりの CleanUpCombatEffects まで残す（Leyline は層に当たるので攻撃開始で消える）、
  防御側の効果も消す、StealItem で NumGoldCreated、Chum の効果は最初の 1 つだけ消す。
- 外したもの: CurrentAttackGainedGoAgain（CacheCombatResult の呼ばれる時刻に依存。このプールでは規則に効かない）。
- 結果: 162/162 局、116858 手（厳しい照合込み）。selfplay 1000 局 OK。

## 文書と最終確認
- engine/README.md（構成・フックの足し方・使い方・照合の項目と比べない理由）、engine/TODO.md（未実装・簡略化・推測・他の担当へ）。
- block_target_missing の「推測」は Constants.php:782-792（GetAttackTarget が UID で今の添字を引き直す）で確かめ、コメントを直した。
- lockstep（Talishar と並走）: seed 5001-5008 の 8 局、5,742 手が終局まで一致。selfplay 3000 局（seed 7）OK。
- bench（taskset -c 3、10 回ずつ交互、ノイズ大）: 549f06e 中央値 660 ns/判断（最小 557）、今 704 ns/判断（最小 641）。
  callgrind（40 局）で bench 自身の clone の memcpy を除いた 1 手あたりの命令数は約 3,870 → 4,080（+5%）。増えたのは DQ のフレーム
  （ダメージ防止の選択・誘発の順番の ORDER_PLAYER/NOOP）と macros の判定。局の進み方も変わっている（判断数 769.7 → 764.0/局）。
