# rules_cards_v11_b.md の補足・誤り（担当 K3: Ally 6 種）

正は Talishar（b34ad12b）。K3 の記録（`/tmp/agentK3/tr*`、seed 43000 番台、`--swap-from` に 6 枚）とエンジン主導の照合（lock2.py）で確かめた。

## 未確認だった項目（6 章）のうち確かめたもの

- **6 章 7（Moray の攻撃がチェインに載る流れ）**: 一般の AA の規則どおり（Sawbones の Attack と同じ）。記録 tr2・tr3 で Moray の BUTTONINPUT → Attack が 8 回あり、
  チェイン・攻撃力（力 0 + カウンター）・AP まで一致した。
- **6 章 8（Oysten の誘発と WATERYGRAVE の既定の順）**: パス（既定）では WATERYGRAVE が先に解決する。記録 tr2 で ORDERTRIGGERS が出た局で、
  パスと `order` の両方の並び（`["oysten…","WATERYGRAVE"]` 8 回、`["WATERYGRAVE","oysten…"]` 6 回）が状態まで一致。

## 補足

- **ORDERTRIGGERS の選択肢の鍵**: DefaultTriggerOrderCardIDs が並べるのは層のカード（AddLayer の第 3 引数）で、WATERYGRAVE の誘発は文字列 "WATERYGRAVE"
  （CardSetters.php:876-878）。そのため「Oysten の誘発」と「Oysten の WATERYGRAVE」は別の選択肢になる（0.3 のとおり）。逆に、同じプレイヤーの watery grave の
  Ally が同時に 2 体死ぬ場合は、どちらの WATERYGRAVE も同じ鍵なので順番を聞かない（コードの読み。プールの Ally の破壊は 1 体ずつなので記録では起きない。推測）。
- **Moray の選択肢と入力**: 選択肢は `MYALLY-<i×15>` の後に `THEIRALLY-<i×15>`（自分の全部 → 相手の全部）。同じカードの Ally が 2 体以上あると
  正規化入力の `slot` だけで区別される。エンジンはこのプロンプトだけ、自分の Ally を `A_ALLY`（スロット）、相手の Ally を `A_TARGET`（1+スロット）で表す。
- **Chowder のライフ回復**: 開始時のライフ（40）を超える（上限なし。0.2 のとおり）。selfplay の範囲の確認（ライフ ≤ 40）はこれで破れるので広げた。
- **Moray の力カウンターと InterchangeableChoices**: Talishar の InterchangeableChoices（AI/PlayerMacros.php:264-294）は Ally の配列全体（uid を除く。uid が層・効果に
  出ていれば同じでない）を比べるので、力カウンター（piece 9）が違う Ally は同じ扱いにならない。エンジンの `interchangeable` に `power` の比較を足した。
  起動中の Moray の uid が層に出ているか（同じ状態の Moray だけが選択肢のとき自動で選ばれるか）は確かめていない（推測: 起こるのは自分の Ally が全部
  同じ状態の Moray で相手に Ally がいない場合だけ）。

## 記録ツールへの注意

- `record.py --swap-from` に渡すのはカードの**文字列 ID**（`limpit_hop_a_long_yellow,…`）のカンマ区切り。cards_gen.rs の数の ID を渡すと
  プールに無い扱いで黙って捨てられ、v1 だけのデッキになる（`decks.pool_ids`）。K_common.md の「カード ID」はこの意味。
