# gravy_bones_shipwrecked_looter の人間リスト（Gravy 対 Levia の対局、Talishar CC 2026-12-07〜2026-12-13）

`python3 tools/talishar/import_levia_lists.py` が作る。そのまま使う（カード・装備を差し替えない）。学習の教師にはしない。
重みは使用回数に比例、`split` は `data/decks_meta/gravy_vs_levia_1207.json`（holdout は最終確認だけ）。勝-敗はこのリストの側から見た人間どうしの結果。

## 集計

- Gravy 対 levia_shadowborn_abomination（2026-12-07〜2026-12-13）: 113 局、Gravy 56 勝（49.6%）、先攻の勝ち 58
- levia_shadowborn_abomination: リストの分かる登場 106（リスト無し 7）、エンジンで使える 68 登場・60 リスト、使えない 38 登場。使えない理由のカード上位: consuming_strength_yellow×15, consuming_appetite_yellow×8, headstrong_stampede_red×8, agile_windup_yellow×7, shaden_death_hydra_yellow×7, beckoning_hunger_yellow×6, devouring_doomwake_red×6, gamblers_gloves×6, ingest_the_unknown_yellow×6, cast_bones_red×5, runner_runner_red×5, corrupt_and_conquer_red×4
- gravy_bones_shipwrecked_looter: リストの分かる登場 100（リスト無し 13）、エンジンで使える 92 登場・74 リスト、使えない 8 登場。使えない理由のカード上位: fate_foreseen_red×3, cutting_retort_red×2, barnacle_yellow×1, command_and_conquer_red×1, flying_high_blue×1, pummel_red×1, scrub_the_deck_blue×1

| file | 用途 | 使用 | 勝-敗 | メイン | 武器 | 装備 |
|---|---|---|---|---|---|---|
| g01.json | train | 6 | 1-5 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, base_of_the_mountain, compass_of_sunken_depths |
| g02.json | train | 3 | 3-0 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g03.json | train | 3 | 1-2 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, base_of_the_mountain, compass_of_sunken_depths |
| g04.json | train | 2 | 2-0 | 60 | - | balance_of_justice, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g05.json | train | 2 | 2-0 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths |
| g06.json | train | 2 | 2-0 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g07.json | train | 2 | 1-1 | 60 | - | balance_of_justice, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g08.json | train | 2 | 1-1 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, base_of_the_mountain, compass_of_sunken_depths |
| g09.json | train | 2 | 1-1 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g10.json | train | 2 | 0-2 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, base_of_the_mountain, compass_of_sunken_depths |
| g11.json | train | 2 | 0-2 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths |
| g12.json | train | 2 | 0-2 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g13.json | train | 1 | 1-0 | 60 | - | balance_of_justice, dead_threads, gold_baited_hook, base_of_the_mountain, compass_of_sunken_depths |
| g14.json | train | 1 | 1-0 | 61 | - | balance_of_justice, dead_threads, gold_baited_hook, base_of_the_mountain, compass_of_sunken_depths |
| g15.json | train | 1 | 1-0 | 60 | - | balance_of_justice, dead_threads, gold_baited_hook, base_of_the_mountain, compass_of_sunken_depths |
| g16.json | train | 1 | 1-0 | 67 | - | balance_of_justice, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths |
| g17.json | train | 1 | 1-0 | 60 | - | balance_of_justice, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g18.json | train | 1 | 1-0 | 60 | - | balance_of_justice, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g19.json | train | 1 | 1-0 | 60 | - | balance_of_justice, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g20.json | train | 1 | 1-0 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, base_of_the_mountain, compass_of_sunken_depths |
| g21.json | train | 1 | 1-0 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, base_of_the_mountain, compass_of_sunken_depths |
| g22.json | train | 1 | 1-0 | 62 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, base_of_the_mountain, compass_of_sunken_depths |
| g23.json | train | 1 | 1-0 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, base_of_the_mountain, compass_of_sunken_depths |
| g24.json | train | 1 | 1-0 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, base_of_the_mountain, compass_of_sunken_depths |
| g25.json | train | 1 | 1-0 | 62 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, base_of_the_mountain, compass_of_sunken_depths |
| g26.json | train | 1 | 1-0 | 61 | - | carrion_crown, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths |
| g27.json | train | 1 | 1-0 | 60 | - | carrion_crown, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g28.json | train | 1 | 1-0 | 61 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths |
| g29.json | train | 1 | 1-0 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths |
| g30.json | train | 1 | 1-0 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths |
| g31.json | train | 1 | 1-0 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g32.json | train | 1 | 1-0 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g33.json | train | 1 | 1-0 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g34.json | train | 1 | 1-0 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g35.json | train | 1 | 1-0 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g36.json | train | 1 | 1-0 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g37.json | train | 1 | 1-0 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g38.json | train | 1 | 1-0 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g39.json | train | 1 | 1-0 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g40.json | train | 1 | 1-0 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g41.json | train | 1 | 1-0 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g42.json | train | 1 | 1-0 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g43.json | train | 1 | 1-0 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g44.json | train | 1 | 1-0 | 61 | - | crown_of_providence, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g45.json | train | 1 | 0-1 | 65 | - | balance_of_justice, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths |
| g46.json | train | 1 | 0-1 | 60 | - | balance_of_justice, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g47.json | train | 1 | 0-1 | 60 | - | balance_of_justice, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g48.json | train | 1 | 0-1 | 67 | - | balance_of_justice, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g49.json | train | 1 | 0-1 | 60 | - | balance_of_justice, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g50.json | train | 1 | 0-1 | 60 | - | balance_of_justice, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g51.json | train | 1 | 0-1 | 60 | - | balance_of_justice, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g52.json | train | 1 | 0-1 | 62 | - | carrion_crown, dead_threads, gold_baited_hook, base_of_the_mountain, compass_of_sunken_depths |
| g53.json | train | 1 | 0-1 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, base_of_the_mountain, compass_of_sunken_depths |
| g54.json | train | 1 | 0-1 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, base_of_the_mountain, compass_of_sunken_depths |
| g55.json | train | 1 | 0-1 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, base_of_the_mountain, compass_of_sunken_depths |
| g56.json | train | 1 | 0-1 | 64 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, base_of_the_mountain, compass_of_sunken_depths |
| g57.json | train | 1 | 0-1 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, base_of_the_mountain, compass_of_sunken_depths |
| g58.json | train | 1 | 0-1 | 62 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, base_of_the_mountain, compass_of_sunken_depths |
| g59.json | train | 1 | 0-1 | 60 | - | carrion_crown, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g60.json | train | 1 | 0-1 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths |
| g61.json | train | 1 | 0-1 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g62.json | train | 1 | 0-1 | 64 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g63.json | train | 1 | 0-1 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g64.json | train | 1 | 0-1 | 62 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g65.json | train | 1 | 0-1 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g66.json | train | 1 | 0-1 | 61 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g67.json | train | 1 | 0-1 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g68.json | train | 1 | 0-1 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g69.json | train | 1 | 0-1 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g70.json | train | 1 | 0-1 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g71.json | train | 1 | 0-1 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g72.json | train | 1 | 0-1 | 61 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g73.json | train | 1 | 0-1 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
| g74.json | train | 1 | 0-1 | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths |
