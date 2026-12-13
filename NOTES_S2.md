# NOTES_S2（担当 S2: v1.1 の Ally・装備・色違いの仕様書）

## 進み具合
- 2026-12-13: 指示書 3 つ、rules_cards.md / TALISHAR_PROTOCOL.md / rules_core.md の該当節を読んだ。
- Talishar のコードを読み、実機（runner.php --serve、ドライバは /tmp/agentS2/drv.py、t1〜t19）で 23 枚すべてを 1 回以上確かめた。
- docs/rules_cards_v11_b.md を書いた（一覧表、0 章の新しい仕組み、カードごと、色違いの表、相互作用、エンジンに足す仕組み、未確認、入力列）。

## 決めたこと・発見
- Oysten の死亡時誘発は WATERYGRAVE と同時 → ORDERTRIGGERS（既定は WATERYGRAVE が先）。
- Scuttle Toes の破壊は FinalizeTurn の先頭 → 誘発は次のターンの STARTTURN の下で解決（Gold は相手の手番の作成カウント）。
- Moray の +1 力カウンターは Ally の piece 9。Snapshot の ally_state に出ない（記録ツールの担当へ）。
- Base of the Mountain は手札の Ally（type A）も追放して防御 0 で加えられる（v1 の「Ally のカードはブロックできない」の例外）。
- Quickdodge Flexors はブロック・DR 起動のどちらでも、その手番の FinalizeTurn で破壊（両者のキャラクターの piece 7 を見る）。
- Golden Tipple の赤・黄は Talishar の CC 禁止カード（APIs/JoinGame.php:1064）。探索の候補から外すべき。
- 新しいプロンプトの種類・入力の種類は出なかった（legal.php で全部正規化できた）。

## 計測
- 実機の 1 スクリプトは 20〜60 秒（4 コアを 8 人で共有）。
