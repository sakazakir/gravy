# NOTES_T1（担当 T1: 記録ツールの拡張・人間のリスト・v1.1 の trace）

## 進み具合
- [x] 人間のリストの取り込み（`tools/talishar/import_human_lists.py` → `data/decks/human_1207/h01..h40.json`、`INDEX.md`）
  - 12/7〜12/12 の Gravy 886 登場・715 リスト。プール 69 枚で全カードが賄える: 登場 92.0%、リスト 90.3%。v1 プールだけ: 0%（装備を問わずメインだけでも 0.3%）。
  - 足りないカードの上位: fate_foreseen_red 11、command_and_conquer_red 11、diamond_amulet_blue 10、nullrune_boots 7、gallow_end_of_the_line_yellow 7、swiftwater_sloop_blue 6、barnacle_yellow 6。
  - 上位 40 のうちメイン > 64 枚（エンジンの MAX_DECK を超える）: h14 h20 h31 h35 h36 ほか（INDEX の ×）。record.py --decks は飛ばす。
- [x] record.py: `--decks`（ディレクトリか複数ファイル）、`--swap K`（入れ替えデッキ）、`--swap-from all|v1|v11`。デッキの選び方は `tools/talishar/decks.py`。
  - デッキの乱数は入力の乱数と別（`seed*104729+17`）。spec なしの局は以前と同じ。
  - 回帰: `record.py --games 1 --seed0 1000 --check 0.05 --max-moves 3000` が /home/user/gravy/traces/g1000.jsonl と入力列・状態・合法手の一覧すべて一致（738 行）。
- [x] coverage.py: プールを pool.txt ∪ pool_v11.txt に、カードごとの使用回数、--min 未満、答えが 1 種類のプロンプト。
- [ ] v1.1 のデッキで試走 → 新しいプロンプトの対応
- [ ] traces_v11 128 局以上
- [ ] test_record.py、TALISHAR_PROTOCOL.md
