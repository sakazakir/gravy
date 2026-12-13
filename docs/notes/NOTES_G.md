# NOTES_G（担当 G: 統合ブランチの Python 側を新しいエンジンに合わせる）

## 2026-12-13
- 開始時: `python3 -m pytest -q -m "not slow"` 9 失敗 / 69 通過（指示書どおりの 9 件）。
- 節目 1（cdec321）: pyenv に `action_table()`（engine の types::action_table そのもの、(N,4)）・`gravy_card_table()`・
  `gravy_deck_rules()`・`GRAVY_MAX_CARD_ID`、`gravy_action_name` を kind_name・ゾーン名・カード名に。仮の `gravy_action_table` は消した。
  `parse_side` を合法性の規則の正に（禁止カード・未実装（スイッチ無視）・武器・Legendary・Ally の上限・枚数の合計を先に）。
  `action_card` の A_CHOOSE が古い符号（arg & 31）だったのを `a.card()` に直した。
  train/decks.py はエンジンのカード表と規則の数を使う（data/cards.json を読まない）。tools/talishar/decks.py は Rust のソースの定数を読む写し
  （未実装と Ally の上限だけは見ない: 人間のミラーのリストの Ally は 12〜21 枚で、MAX_ALLY 16 を超えるものが 20/80）。
  一致のテスト（候補 200 個、Python・Rust・tools）。
- 節目 2（8953b23）: 相手のリストのメタ（`load_opps_meta`、train/holdout・重み）を run・deck_dist・deck_eval・deck_search に。
  deck_search は既定で第 1・2 段 train、第 3 段 holdout。重みつきの評価（層別）。run の再開の検査に n_actions・cobs_dim、
  `--keep-age`（既定 300 秒）、bench mlp `--device`・`--amp-both`、dryrun_job.sh を bench mlp に。pytest.ini に scripts/vast。
- 学習の確認: 最初 minibatch の既定 32768 で始めたら KL が v1 の 1/100 で学習が進まなかった。C1 の v1 の計測は `--minibatch 8192` だったので、
  同じ条件（N=1024、T=32、256×2、minibatch 8192、epochs 2、lr 3e-4）でやり直し中（/tmp/agentG/lin）。
