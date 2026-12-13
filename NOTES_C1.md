# NOTES_C1（担当 C1: 局ごとのデッキ、デッキ評価・探索、学習用デッキの分布、方策の頭、対局を読む道具）

## 進み具合
- [x] 1. pyenv: 局ごとのデッキ（set_deck_pool / set_deck_assign / set_first_mode / set_seed_slots、deck_id・first のバッファ）、
  合法性の検査（gravy_validate_deck）、仮の action_table（gravy_action_table）、gravy_card_ids。テスト pyenv/tests/test_deck_pool.py（16 件）
- [ ] 2. train/decks.py
- [ ] 3. train/deck_eval.py
- [ ] 4. train/deck_search.py
- [ ] 5. run.py の --deck-pool
- [ ] 6. --head shared
- [ ] 7. show_game / play_stats
- [ ] 8. README

## 決めたこと
- デッキは集合を作るときに開始時の `Player`（POD）にしておき、reset では写して切り混ぜるだけ（1 手の経路で確保なし）。
- デッキの選択の乱数は局の種から（切り混ぜとは別の系列）。スレッド数に依らない。重みは合計 2^40 の整数に丸めて累積和を二分探索。
- deck_id / first は「done の局は終わった局のもの、それ以外は今の局のもの」。step_one で reset の前に書く。
- 対比較用に「種の番号」（seed_slot）を局ごとに変えられる。同じ番号・同じデッキ・同じ行動なら同じ局。
- Legendary の印はエンジンのカード表に無いので、Rust 側の検査は Legendary 以外。Legendary は train/decks.py（data/cards.json）。
- GravyEnv に deck_ids を足したので状態の大きさが変わった（古いチェックポイントの env_state は set_state できない。ネットは読める）。
