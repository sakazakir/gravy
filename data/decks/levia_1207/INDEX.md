# levia_shadowborn_abomination の人間リスト（Gravy 対 Levia の対局、Talishar CC 2026-12-07〜2026-12-13）

`python3 tools/talishar/import_levia_lists.py` が作る。そのまま使う（カード・装備を差し替えない）。学習の教師にはしない。
重みは使用回数に比例、`split` は `data/decks_meta/levia_1207.json`（holdout は最終確認だけ）。勝-敗はこのリストの側から見た人間どうしの結果。

## 集計

- Gravy 対 levia_shadowborn_abomination（2026-12-07〜2026-12-13）: 113 局、Gravy 56 勝（49.6%）、先攻の勝ち 58
- levia_shadowborn_abomination: リストの分かる登場 106（リスト無し 7）、エンジンで使える 68 登場・60 リスト、使えない 38 登場。使えない理由のカード上位: consuming_strength_yellow×15, consuming_appetite_yellow×8, headstrong_stampede_red×8, agile_windup_yellow×7, shaden_death_hydra_yellow×7, beckoning_hunger_yellow×6, devouring_doomwake_red×6, gamblers_gloves×6, ingest_the_unknown_yellow×6, cast_bones_red×5, runner_runner_red×5, corrupt_and_conquer_red×4
- gravy_bones_shipwrecked_looter: リストの分かる登場 100（リスト無し 13）、エンジンで使える 92 登場・74 リスト、使えない 8 登場。使えない理由のカード上位: fate_foreseen_red×3, cutting_retort_red×2, barnacle_yellow×1, command_and_conquer_red×1, flying_high_blue×1, pummel_red×1, scrub_the_deck_blue×1

| file | 用途 | 使用 | 勝-敗 | メイン | 武器 | 装備 |
|---|---|---|---|---|---|---|
| l01.json | train | 3 | 3-0 | 60 | hexagore_the_death_hydra | crown_of_providence, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l02.json | train | 2 | 2-0 | 65 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l03.json | train | 2 | 2-0 | 60 | hexagore_the_death_hydra | crown_of_providence, savage_sash, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l04.json | train | 2 | 2-0 | 60 | hexagore_the_death_hydra | crown_of_providence, savage_sash, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l05.json | train | 2 | 1-1 | 61 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l06.json | holdout | 2 | 0-2 | 60 | hexagore_the_death_hydra | crown_of_providence, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l07.json | holdout | 2 | 0-2 | 65 | hexagore_the_death_hydra | crown_of_providence, savage_sash, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l08.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | balance_of_justice, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l09.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | boneseer_skullcap, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l10.json | holdout | 1 | 1-0 | 60 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l11.json | train | 1 | 1-0 | 67 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l12.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l13.json | train | 1 | 1-0 | 61 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l14.json | holdout | 1 | 1-0 | 65 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l15.json | holdout | 1 | 1-0 | 60 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l16.json | train | 1 | 1-0 | 61 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l17.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l18.json | holdout | 1 | 1-0 | 60 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l19.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l20.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l21.json | train | 1 | 1-0 | 61 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l22.json | holdout | 1 | 1-0 | 60 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l23.json | train | 1 | 1-0 | 62 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l24.json | train | 1 | 1-0 | 61 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l25.json | holdout | 1 | 1-0 | 63 | hexagore_the_death_hydra | crown_of_providence, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l26.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | crown_of_providence, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l27.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | crown_of_providence, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l28.json | holdout | 1 | 1-0 | 64 | hexagore_the_death_hydra | crown_of_providence, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l29.json | holdout | 1 | 1-0 | 62 | hexagore_the_death_hydra | crown_of_providence, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l30.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | crown_of_providence, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l31.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | crown_of_providence, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l32.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | crown_of_providence, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l33.json | holdout | 1 | 1-0 | 60 | hexagore_the_death_hydra | crown_of_providence, savage_sash, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l34.json | holdout | 1 | 1-0 | 60 | hexagore_the_death_hydra | crown_of_providence, savage_sash, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l35.json | train | 1 | 1-0 | 62 | hexagore_the_death_hydra | scowling_flesh_bag, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l36.json | train | 1 | 1-0 | 63 | hexagore_the_death_hydra | scowling_flesh_bag, savage_sash, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l37.json | train | 1 | 0-1 | 60 | hexagore_the_death_hydra | balance_of_justice, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l38.json | holdout | 1 | 0-1 | 60 | hexagore_the_death_hydra | boneseer_skullcap, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l39.json | train | 1 | 0-1 | 62 | hexagore_the_death_hydra | boneseer_skullcap, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l40.json | holdout | 1 | 0-1 | 60 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l41.json | train | 1 | 0-1 | 60 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l42.json | train | 1 | 0-1 | 60 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l43.json | train | 1 | 0-1 | 64 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l44.json | holdout | 1 | 0-1 | 60 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l45.json | holdout | 1 | 0-1 | 60 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l46.json | train | 1 | 0-1 | 60 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l47.json | train | 1 | 0-1 | 60 | hexagore_the_death_hydra | circlet_of_eternal_end, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l48.json | train | 1 | 0-1 | 60 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l49.json | holdout | 1 | 0-1 | 60 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l50.json | train | 1 | 0-1 | 60 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l51.json | train | 1 | 0-1 | 62 | hexagore_the_death_hydra | scowling_flesh_bag, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l52.json | holdout | 1 | 0-1 | 64 | hexagore_the_death_hydra | scowling_flesh_bag, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l53.json | train | 1 | 0-1 | 60 | hexagore_the_death_hydra | crown_of_providence, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l54.json | holdout | 1 | 0-1 | 60 | hexagore_the_death_hydra | crown_of_providence, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l55.json | train | 1 | 0-1 | 60 | hexagore_the_death_hydra | crown_of_providence, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l56.json | train | 1 | 0-1 | 60 | hexagore_the_death_hydra | crown_of_providence, savage_sash, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l57.json | holdout | 1 | 0-1 | 60 | hexagore_the_death_hydra | crown_of_providence, savage_sash, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l58.json | train | 1 | 0-1 | 60 | hexagore_the_death_hydra | crown_of_providence, savage_sash, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l59.json | train | 1 | 0-1 | 60 | hexagore_the_death_hydra | crown_of_providence, savage_sash, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l60.json | holdout | 1 | 0-1 | 60 | hexagore_the_death_hydra | crown_of_providence, savage_sash, gauntlets_of_tyrannical_rex, scabskin_leathers |
