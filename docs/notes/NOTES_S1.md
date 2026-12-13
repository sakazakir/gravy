# NOTES_S1.md — 担当 S1（v1.1 メインのカード、Ally 以外 16 種の仕様書）

- 書くファイル: `docs/rules_cards_v11_a.md`。スクラッチ `/tmp/agentS1/`（drv.py = runner.php --serve の小さなドライバ、t_*.py = 各カードの実機確認）。
- 2026-12-13: 指示書を読んだ。16 種のスタッツを dump_cards.php で取得。Talishar のコードを読み始めた。
- 実機確認 s1〜s14（16 種すべて最低 1 回）を終えた。スクリプトは /tmp/agentS1/t_*.py（揮発）。入力列は docs/rules_cards_v11_a.md 6 章。
- 決めたこと・発見:
  - 「次の攻撃」型の効果は条件に合う攻撃のリンクの解決で消える（命中後も残る）。
  - ORDERTRIGGERS の既定（パス）は選択肢の最後が先に解決。
  - 新しいプロンプト: MAYCHOOSEHAND（Sink Below、Scoundrel）、OPT（Eye）、choose theirauras（Violent Gusto、PROTOCOL §4 の zone 一覧に無い）、Scrub の mychar/theirchar 対象。legal.php はすべて扱えた。
  - Give No Quarter はコスト 0 の Ally でも 1 回分を消費。Skeletal Puppetry の -PAID はコスト計算で即消える。
  - Sea Floor Salvage の候補に裏向きの墓地カードは入らない。
  - Cheating Scoundrel の wager: リンクの与ダメージ > 0 で攻撃側の勝ち。負けると YESNO → MAYCHOOSEHAND。-WAGER は検索時に消える。
- 2026-12-13: docs/rules_cards_v11_a.md を書いて commit。
