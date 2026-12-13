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

## 節目 2: 既知情報の追跡（know.rs）、determinize、観測 v2
- src/know.rs: Player.kn（Know: top_pub・top_own＋ktop[4]・bot_pub・kdeck・khand・khid）。経路: draw、pitch_from_deck、Jittery/Blood の破壊、
  Chart の墓地、Call（取り除き＋kn_shuffle）、ピッチ戻し・Scooba・Tip の下、Rabble・Saltwater の公開、Chart・Compass の持ち主だけの確認、
  手札（と裏向きアーセナル）から公開ゾーン（プレイ・ピッチ・強制ピッチ・捨てる・Conqueror の破壊・アーセナルのプレイ。解決ステップで戻る場合は除く）。
- determinize: 相手の手札＋裏向きアーセナル＋デッキの非公開の位置を配り直し（khand は手札側、kdeck はデッキ側に取り分け）、自分のデッキの知らない部分を混ぜる。
- obs v2: OBS_VERSION 2、OBS_DIM 1454 → 3522、COBS_DIM 338 → 767（NC 30 → 69、Ally/装備の one-hot を表から、op.cards.unseen を外し既知情報を足した）。
- selfplay に kn_check と determinize の確認（17 手ごと、総数・観測・kn_check）を足した。selfplay 1000 OK（determinize 確認 122,780 回）。debug ビルドの selfplay 200 も OK。
- 計測（base = 6a0f01c を /tmp/agentA1/base で同じ時間に交互に 2 回。共有 CPU で大きくぶれる）:
  legal+step base 558/493 ns、new 542/495 ns。step_auto base 921/775、new 852/938。Game 2200 → 2456 バイト、clone 31〜33 → 26〜38 ns。
  obs の書き込み 方策 1009 → 1285 ns、critic 319 → 291 ns。

## 節目 3: README・TODO、最終確認
- engine/README.md: カード表、行動番号の表、既知情報と determinize、観測の版。TODO.md: 既知情報の残り、他の担当への変更点。
- 最終: cargo test --release 61 件 OK（0 失敗）、警告 0。replay 66/66（45,662 手）・96/96（71,196 手）。selfplay 1000（seed 1・7）OK。
  pyenv は cargo check が通る（API の名前は変えていない）。
