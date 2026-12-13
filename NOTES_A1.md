# NOTES_A1 — 担当 A1（エンジンの土台を v1.1 に備える）の作業メモ

## 開始時の計測（2026-12-13、wt-core = 6a0f01c、共有 4 コア、負荷あり）
- replay traces 66/66（45,662 手）、traces2 96/96（71,196 手）
- bench 2000: legal+step 449 ns/手、step_auto 600 ns/判断、Game 2,200 バイト、clone 23.2 ns
- selfplay 300: OK

## 節目 1: カード表（複数プール・implemented）、行動番号（カード ID 上限 128）、ゾーンの上限
- tools/gen_cards.py: POOLS = pool.txt → pool_v11.txt。`--dump` で Talishar から取り直し（implemented は残す）。69 枚、30 枚 implemented。
  CardInfo に color・class（CL_*）・legendary・temper・implemented、SUB_GEM。ALLY_CARDS・EQUIP_CARDS（観測用）を生成。
- Config は表に無い／未実装のカードをエラーで拒否（config::implemented_card）。
- Action: 種類 5 ビット<<11 | 引数 11 ビット。A_CHOOSE = ゾーン 4 ビット<<7 | カード 7 ビット（Action::choose / zone() / card()）。
  arg() は u16 を返す（pyenv は format にしか使っていないので影響なし）。N_ACTIONS 528 → 2868（ACTION_BLOCKS の表）。action_table()。
- MAX_DECK 64→80、MAX_GRAVE 72→96、MAX_OPTS 160→192、banish 8→16、MAX_LEGAL（ActionList）64→128。Game 2200→2360 バイト。
- replay 66/66・96/96 のまま。bench 417 ns/手、clone 16 ns（負荷でぶれる）。
