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
