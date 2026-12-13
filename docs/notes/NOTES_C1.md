# NOTES_C1（担当 C1: 局ごとのデッキ、デッキ評価・探索、学習用デッキの分布、方策の頭、対局を読む道具）

## 進み具合（2026-12-13）
- [x] 1. pyenv: 局ごとのデッキ（set_deck_pool / set_deck_assign / set_first_mode / set_seed_slots、deck_id・first のバッファ）、
  合法性の検査（gravy_validate_deck）、仮の action_table（gravy_action_table）、gravy_card_ids、gravy_phase_names、action_cards。
  テスト pyenv/tests/test_deck_pool.py（16 件）
- [x] 2. train/decks.py（テスト test_decks.py）
- [x] 3. train/deck_eval.py（テスト test_deck_eval.py）
- [x] 4. train/deck_search.py（v1 で符号の確認。下）
- [x] 5. run.py の --deck-pool（deck_dist.py、テスト test_deck_dist.py。再開で同じ結果）
- [x] 6. --head shared（テスト test_head.py。bench mlp --heads）
- [x] 7. show_game（上位 3 手・価値・ターンの要約）/ play_stats.py
- [x] 8. README（pyenv・train）

## 決めたこと
- デッキは集合を作るときに開始時の `Player`（POD）にしておき、reset では写して切り混ぜるだけ（1 手の経路で確保なし）。
- デッキの選択の乱数は局の種から（切り混ぜとは別の系列）。スレッド数に依らない。重みは合計 2^40 の整数に丸めて累積和を二分探索。
- deck_id / first は「done の局は終わった局のもの、それ以外は今の局のもの」。step_one で reset の前に書く。
- 対比較用に「種の番号」（seed_slot）を局ごとに変えられる。deck_eval は種の番号 = (相手, 複製) で全候補に共通の種。
- Legendary の印はエンジンのカード表に無いので、Rust 側の検査は Legendary 以外。Legendary は train/decks.py（data/cards.json）。
- GravyEnv に deck_ids を足したので状態の大きさが変わった（古いチェックポイントの env_state は set_state できない。ネットは読める）。
- 自己対戦の学習用分布は「(1−opp_frac)×自分側の変種 + opp_frac×相手のリスト」の混合を両席が独立に引く（指示書の「両席が同じ分布」の解釈）。
- 装備のスロットは壊れると詰まる（観測した: 同じ index 34 が carrion_crown のときも compass のときもある）ので、
  スロット → 札はデッキの並びから決められない。統計は VecEnv.action_cards（状態から引く）を使う。

## 計測（共有 4 コア、load average 6〜9、参考値）
- VecEnv（4,096 局、無作為）: 変更前 step 0.53〜0.59 / 0.60〜0.64 M 判断/秒（1/2 スレッド）、変更後 0.55〜0.57 / 0.68〜0.71。差は見えない。
- 学習（linear、N=1024、T=32、CPU）: 無作為に 20 反復 0.82、40 反復 0.996、120 反復 0.996（/tmp/agentC1/g1）。
- 学習（shared＋デッキ分布 swap 0..3、相手 = 基本のリスト）: 20 反復 0.86、40 反復 0.98（/tmp/agentC1/g2）。
- deck_eval: 3 候補 × 128 局 = 384 局で 14 秒、同じ seed で 2 回とも JSON が一致。−Chum +Fearless は −16.0 [−28.0, −4.1]%pt（悪い）。
- deck_search（v1、ckpt 120、近傍 48×16 → 6×64 → 256、onecard 6×256、約 3 分）: 直接比較で区間が 0 をまたがない 3 個は回帰と符号一致。
- 頭の速さ: README の表（528 行動ではほぼ同じ、1,776 行動でも同程度。負荷で ±30%）。
