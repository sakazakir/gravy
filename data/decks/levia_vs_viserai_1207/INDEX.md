# levia_shadowborn_abomination の人間リスト（Viserai 対 Levia の対局、Talishar CC 2026-12-07〜2026-12-12）

`python3 tools/talishar/import_viserai_lists.py` が作る。そのまま使う（カード・装備を差し替えない）。学習の教師にはしない。
重みは使用回数に比例、`split` は `data/decks_meta/levia_vs_viserai_1207.json`（holdout は最終確認だけ）。勝-敗はこのリストの側から見た人間どうしの結果。

## 集計

- Viserai 対 Levia（2026-12-07〜2026-12-12）: 210 局、Viserai 81 勝（38.6%）
- levia_shadowborn_abomination: リストの分かる登場 193（リスト無し 17）、エンジンで使える 169 登場・125 リスト（その勝率 62.7%）、使えない 24 登場。使えない理由のカード上位: headstrong_stampede_red×9, devouring_doomwake_red×8, gamblers_gloves×7, shaden_death_hydra_yellow×7, ingest_the_unknown_yellow×6, agile_windup_yellow×5, cast_bones_red×4, runner_runner_red×4, shadow_of_blasmophet_red×4, tear_limb_from_limb_blue×3, blood_dripping_frenzy_blue×2, consuming_command_blue×2
- viserai_the_forsaken: リストの分かる登場 184（リスト無し 26）、エンジンで使える 116 登場・81 リスト（その勝率 39.7%）、使えない 68 登場。使えない理由のカード上位: heart_of_fyendal_blue×13, runechant_of_sloth_yellow×11, runechant_of_greed_yellow×8, murmuring_gloomblade_yellow×7, sigil_of_solace_red×7, eloquent_eulogy_red×6, humble_red×5, runeblood_incantation_red×5, rouse_the_ancients_blue×4, shadowrealm_walker_red×4, warmongers_diplomacy_blue×4, douse_in_runeblood_red×3

| file | 用途 | 使用 | 勝-敗 | メイン | 武器 | 装備 |
|---|---|---|---|---|---|---|
| l01.json | train | 8 | 5-3 | 60 | hexagore_the_death_hydra | spoiled_skull, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l02.json | holdout | 8 | 4-4 | 60 | hexagore_the_death_hydra | spoiled_skull, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l03.json | train | 5 | 1-4 | 60 | hexagore_the_death_hydra | crown_of_providence, savage_sash, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l04.json | train | 4 | 4-0 | 60 | hexagore_the_death_hydra | circlet_of_eternal_end, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l05.json | train | 4 | 3-1 | 60 | hexagore_the_death_hydra | boneseer_skullcap, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l06.json | holdout | 4 | 2-2 | 60 | hexagore_the_death_hydra | circlet_of_eternal_end, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l07.json | holdout | 3 | 3-0 | 60 | hexagore_the_death_hydra | circlet_of_eternal_end, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l08.json | holdout | 3 | 3-0 | 60 | hexagore_the_death_hydra | scowling_flesh_bag, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l09.json | train | 3 | 2-1 | 60 | hexagore_the_death_hydra | circlet_of_eternal_end, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l10.json | holdout | 2 | 2-0 | 60 | hexagore_the_death_hydra | boneseer_skullcap, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l11.json | train | 2 | 2-0 | 62 | hexagore_the_death_hydra | boneseer_skullcap, carrion_husk, nullrune_gloves, hooves_of_the_shadowbeast |
| l12.json | train | 2 | 2-0 | 60 | hexagore_the_death_hydra | circlet_of_eternal_end, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l13.json | train | 2 | 2-0 | 60 | hexagore_the_death_hydra | circlet_of_eternal_end, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l14.json | train | 2 | 2-0 | 60 | hexagore_the_death_hydra | spoiled_skull, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l15.json | train | 2 | 2-0 | 60 | hexagore_the_death_hydra | scowling_flesh_bag, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l16.json | train | 2 | 2-0 | 60 | hexagore_the_death_hydra | spoiled_skull, savage_sash, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l17.json | train | 2 | 1-1 | 65 | hexagore_the_death_hydra | spoiled_skull, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l18.json | train | 2 | 0-2 | 61 | hexagore_the_death_hydra | boneseer_skullcap, carrion_husk, nullrune_gloves, hooves_of_the_shadowbeast |
| l19.json | holdout | 2 | 0-2 | 60 | hexagore_the_death_hydra | spoiled_skull, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l20.json | train | 2 | 0-2 | 60 | hexagore_the_death_hydra | scowling_flesh_bag, savage_sash, nullrune_gloves, hooves_of_the_shadowbeast |
| l21.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | boneseer_skullcap, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l22.json | holdout | 1 | 1-0 | 62 | hexagore_the_death_hydra | boneseer_skullcap, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l23.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | boneseer_skullcap, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l24.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | boneseer_skullcap, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l25.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | boneseer_skullcap, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l26.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | boneseer_skullcap, carrion_husk, nullrune_gloves, hooves_of_the_shadowbeast |
| l27.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | boneseer_skullcap, carrion_husk, nullrune_gloves, hooves_of_the_shadowbeast |
| l28.json | holdout | 1 | 1-0 | 60 | hexagore_the_death_hydra | boneseer_skullcap, carrion_husk, nullrune_gloves, hooves_of_the_shadowbeast |
| l29.json | holdout | 1 | 1-0 | 60 | hexagore_the_death_hydra | boneseer_skullcap, carrion_husk, nullrune_gloves, hooves_of_the_shadowbeast |
| l30.json | holdout | 1 | 1-0 | 60 | hexagore_the_death_hydra | boneseer_skullcap, carrion_husk, nullrune_gloves, hooves_of_the_shadowbeast |
| l31.json | holdout | 1 | 1-0 | 66 | hexagore_the_death_hydra | boneseer_skullcap, carrion_husk, nullrune_gloves, scabskin_leathers |
| l32.json | train | 1 | 1-0 | 63 | hexagore_the_death_hydra | boneseer_skullcap, carrion_husk, nullrune_gloves, scabskin_leathers |
| l33.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | boneseer_skullcap, carrion_husk, nullrune_gloves, scabskin_leathers |
| l34.json | holdout | 1 | 1-0 | 60 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l35.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l36.json | holdout | 1 | 1-0 | 60 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l37.json | holdout | 1 | 1-0 | 60 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l38.json | holdout | 1 | 1-0 | 60 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l39.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l40.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, nullrune_gloves, hooves_of_the_shadowbeast |
| l41.json | train | 1 | 1-0 | 61 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, nullrune_gloves, hooves_of_the_shadowbeast |
| l42.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, nullrune_gloves, scabskin_leathers |
| l43.json | train | 1 | 1-0 | 64 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, nullrune_gloves, scabskin_leathers |
| l44.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, nullrune_gloves, scabskin_leathers |
| l45.json | train | 1 | 1-0 | 61 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, nullrune_gloves, scabskin_leathers |
| l46.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | circlet_of_eternal_end, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l47.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | circlet_of_eternal_end, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l48.json | holdout | 1 | 1-0 | 60 | hexagore_the_death_hydra | circlet_of_eternal_end, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l49.json | holdout | 1 | 1-0 | 60 | hexagore_the_death_hydra | circlet_of_eternal_end, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l50.json | train | 1 | 1-0 | 62 | hexagore_the_death_hydra | circlet_of_eternal_end, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l51.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | circlet_of_eternal_end, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l52.json | holdout | 1 | 1-0 | 60 | hexagore_the_death_hydra | circlet_of_eternal_end, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l53.json | train | 1 | 1-0 | 65 | hexagore_the_death_hydra | circlet_of_eternal_end, carrion_husk, nullrune_gloves, scabskin_leathers |
| l54.json | train | 1 | 1-0 | 61 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l55.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l56.json | holdout | 1 | 1-0 | 60 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l57.json | holdout | 1 | 1-0 | 60 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l58.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l59.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, nullrune_gloves, hooves_of_the_shadowbeast |
| l60.json | holdout | 1 | 1-0 | 60 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, nullrune_gloves, hooves_of_the_shadowbeast |
| l61.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, nullrune_gloves, hooves_of_the_shadowbeast |
| l62.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, nullrune_gloves, hooves_of_the_shadowbeast |
| l63.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, nullrune_gloves, hooves_of_the_shadowbeast |
| l64.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | spoiled_skull, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l65.json | train | 1 | 1-0 | 66 | hexagore_the_death_hydra | spoiled_skull, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l66.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | scowling_flesh_bag, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l67.json | holdout | 1 | 1-0 | 65 | hexagore_the_death_hydra | spoiled_skull, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l68.json | holdout | 1 | 1-0 | 64 | hexagore_the_death_hydra | scowling_flesh_bag, carrion_husk, nullrune_gloves, hooves_of_the_shadowbeast |
| l69.json | train | 1 | 1-0 | 64 | hexagore_the_death_hydra | scowling_flesh_bag, carrion_husk, nullrune_gloves, hooves_of_the_shadowbeast |
| l70.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | circlet_of_eternal_end, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l71.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | circlet_of_eternal_end, savage_sash, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l72.json | holdout | 1 | 1-0 | 60 | hexagore_the_death_hydra | circlet_of_eternal_end, savage_sash, nullrune_gloves, hooves_of_the_shadowbeast |
| l73.json | holdout | 1 | 1-0 | 60 | hexagore_the_death_hydra | circlet_of_eternal_end, savage_sash, nullrune_gloves, scabskin_leathers |
| l74.json | holdout | 1 | 1-0 | 60 | hexagore_the_death_hydra | crown_of_providence, savage_sash, nullrune_gloves, hooves_of_the_shadowbeast |
| l75.json | train | 1 | 1-0 | 61 | hexagore_the_death_hydra | scowling_flesh_bag, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l76.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | scowling_flesh_bag, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l77.json | holdout | 1 | 1-0 | 60 | hexagore_the_death_hydra | scowling_flesh_bag, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l78.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | spoiled_skull, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l79.json | holdout | 1 | 1-0 | 60 | hexagore_the_death_hydra | spoiled_skull, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l80.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | spoiled_skull, savage_sash, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l81.json | holdout | 1 | 1-0 | 60 | hexagore_the_death_hydra | spoiled_skull, savage_sash, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l82.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | scowling_flesh_bag, savage_sash, nullrune_gloves, hooves_of_the_shadowbeast |
| l83.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | scowling_flesh_bag, savage_sash, nullrune_gloves, hooves_of_the_shadowbeast |
| l84.json | train | 1 | 1-0 | 60 | hexagore_the_death_hydra | scowling_flesh_bag, savage_sash, nullrune_gloves, scabskin_leathers |
| l85.json | train | 1 | 0-1 | 60 | hexagore_the_death_hydra | boneseer_skullcap, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l86.json | holdout | 1 | 0-1 | 66 | hexagore_the_death_hydra | boneseer_skullcap, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l87.json | train | 1 | 0-1 | 60 | hexagore_the_death_hydra | boneseer_skullcap, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l88.json | train | 1 | 0-1 | 65 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l89.json | holdout | 1 | 0-1 | 62 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l90.json | train | 1 | 0-1 | 61 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l91.json | holdout | 1 | 0-1 | 60 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l92.json | train | 1 | 0-1 | 63 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l93.json | train | 1 | 0-1 | 60 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l94.json | train | 1 | 0-1 | 61 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l95.json | train | 1 | 0-1 | 60 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, nullrune_gloves, hooves_of_the_shadowbeast |
| l96.json | holdout | 1 | 0-1 | 60 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, nullrune_gloves, hooves_of_the_shadowbeast |
| l97.json | train | 1 | 0-1 | 63 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, nullrune_gloves, hooves_of_the_shadowbeast |
| l98.json | holdout | 1 | 0-1 | 60 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, nullrune_gloves, scabskin_leathers |
| l99.json | train | 1 | 0-1 | 64 | hexagore_the_death_hydra | boneseer_skullcap, savage_sash, nullrune_gloves, scabskin_leathers |
| l100.json | holdout | 1 | 0-1 | 60 | hexagore_the_death_hydra | circlet_of_eternal_end, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l101.json | train | 1 | 0-1 | 60 | hexagore_the_death_hydra | circlet_of_eternal_end, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l102.json | train | 1 | 0-1 | 60 | hexagore_the_death_hydra | circlet_of_eternal_end, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l103.json | holdout | 1 | 0-1 | 60 | hexagore_the_death_hydra | circlet_of_eternal_end, carrion_husk, nullrune_gloves, hooves_of_the_shadowbeast |
| l104.json | train | 1 | 0-1 | 60 | hexagore_the_death_hydra | circlet_of_eternal_end, carrion_husk, nullrune_gloves, scabskin_leathers |
| l105.json | holdout | 1 | 0-1 | 62 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l106.json | holdout | 1 | 0-1 | 65 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l107.json | train | 1 | 0-1 | 61 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l108.json | train | 1 | 0-1 | 61 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, nullrune_gloves, hooves_of_the_shadowbeast |
| l109.json | holdout | 1 | 0-1 | 65 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, nullrune_gloves, hooves_of_the_shadowbeast |
| l110.json | train | 1 | 0-1 | 60 | hexagore_the_death_hydra | crown_of_providence, carrion_husk, nullrune_gloves, hooves_of_the_shadowbeast |
| l111.json | train | 1 | 0-1 | 61 | hexagore_the_death_hydra | scowling_flesh_bag, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l112.json | train | 1 | 0-1 | 67 | hexagore_the_death_hydra | scowling_flesh_bag, carrion_husk, gauntlets_of_tyrannical_rex, scabskin_leathers |
| l113.json | holdout | 1 | 0-1 | 68 | hexagore_the_death_hydra | scowling_flesh_bag, carrion_husk, nullrune_gloves, hooves_of_the_shadowbeast |
| l114.json | train | 1 | 0-1 | 60 | hexagore_the_death_hydra | circlet_of_eternal_end, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l115.json | train | 1 | 0-1 | 60 | hexagore_the_death_hydra | circlet_of_eternal_end, savage_sash, nullrune_gloves, hooves_of_the_shadowbeast |
| l116.json | train | 1 | 0-1 | 60 | hexagore_the_death_hydra | circlet_of_eternal_end, savage_sash, nullrune_gloves, hooves_of_the_shadowbeast |
| l117.json | train | 1 | 0-1 | 60 | hexagore_the_death_hydra | circlet_of_eternal_end, savage_sash, nullrune_gloves, scabskin_leathers |
| l118.json | holdout | 1 | 0-1 | 66 | hexagore_the_death_hydra | crown_of_providence, savage_sash, nullrune_gloves, scabskin_leathers |
| l119.json | holdout | 1 | 0-1 | 64 | hexagore_the_death_hydra | scowling_flesh_bag, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l120.json | train | 1 | 0-1 | 60 | hexagore_the_death_hydra | spoiled_skull, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l121.json | holdout | 1 | 0-1 | 64 | hexagore_the_death_hydra | spoiled_skull, savage_sash, gauntlets_of_tyrannical_rex, hooves_of_the_shadowbeast |
| l122.json | holdout | 1 | 0-1 | 61 | hexagore_the_death_hydra | scowling_flesh_bag, savage_sash, nullrune_gloves, hooves_of_the_shadowbeast |
| l123.json | holdout | 1 | 0-1 | 60 | hexagore_the_death_hydra | scowling_flesh_bag, savage_sash, nullrune_gloves, hooves_of_the_shadowbeast |
| l124.json | holdout | 1 | 0-1 | 62 | hexagore_the_death_hydra | scowling_flesh_bag, savage_sash, nullrune_gloves, scabskin_leathers |
| l125.json | holdout | 1 | 0-1 | 61 | hexagore_the_death_hydra | scowling_flesh_bag, savage_sash, nullrune_gloves, scabskin_leathers |
