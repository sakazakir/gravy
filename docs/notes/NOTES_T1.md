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
- [x] v1.1 のデッキで試走（/tmp/agentT1/try1・try3、16 局、--check 0.05）→ 検査の bad は OPT のパス 1 件だけ（パス＝今の並びのまま opt。数えない入力に追加、状態が同じことをテストで確認）。
  - 新しいプロンプト: OPT（Eye of Ophidia）、MAYCHOOSEHAND（Sink Below）、MAYCHOOSEMULTIZONE（Crown of Providence、Tricorn、Base of the Mountain、Restless Bones、Sea Floor Salvage、Skeletal Puppetry）、CHOOSEMULTIZONE（Scrub the Deck）。語彙の追加は不要（opt は既にあった）。
  - 乱数は Call to the Grave のサーチだけ（v1 と同じ）。Crown of Dominion は開始時に Gold（最初の state の items）。
  - 両者のデッキと手札が尽きると終局しない局が 16 局中 2 局（4000 手で打ち切り）。本番は --max-moves 2000、打ち切りは unfinished/ に分ける。
- [x] 重み: v1.1 のカード ×2、v1.1 の装備のブロック ×6（ブロックの確率 0.35→0.7）。v1 のデッキの局は不変。入れ替えで足す札・装備は seed の順に候補を回す。
- [x] 本番: /home/user/gravy/traces_v11（seed 3000〜3159 の --swap-from v11 から 155 局＋3200〜3231 の少ない分岐を狙った 32 局 = 187 局、--check 0.02、--max-moves 2000）
  - 187 局すべて終局、判断点 122,441、検査 2,536 点で bad 0。打ち切り 5 局は unfinished/。COVERAGE.txt、/mnt/project-files/gravy/traces_v11.tar.gz（38 MB）。
  - Crown of Dominion 以外の全カードが 54 回以上。未出現: Violent Gusto のオーラ戻し、Circlet の裏向き。Cheating Scoundrel の YESNO は yes だけ（3 回）。
  - 新しい判断点 CHOOSETRIGGERS（Mine/Theirs。賭けの誘発と watery grave の誘発が重なったとき）。
- [x] test_record.py 13 件すべて通る（32 秒）。
- [x] TALISHAR_PROTOCOL.md: §1・§2（v1.1 の表）・§3.8・§4（opt、theirauras/theirbanish）・§5.3（OPT・CHOOSETRIGGERS のパス）・§6（decks、乱数）・§8・§9.2。
- 発見: Golden Tipple 赤・黄は Talishar の CC で禁止（APIs/JoinGame.php の禁止リスト）。pool_v11.txt からは外していない（他の担当が実装中のため。親に報告）。
- [ ] traces_v11 128 局以上
- [ ] test_record.py、TALISHAR_PROTOCOL.md
