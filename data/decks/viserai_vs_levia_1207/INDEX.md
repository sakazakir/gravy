# viserai_the_forsaken の人間リスト（Viserai 対 Levia の対局、Talishar CC 2026-12-07〜2026-12-12）

`python3 tools/talishar/import_viserai_lists.py` が作る。そのまま使う（カード・装備を差し替えない）。学習の教師にはしない。
重みは使用回数に比例、`split` は `data/decks_meta/viserai_vs_levia_1207.json`（holdout は最終確認だけ）。勝-敗はこのリストの側から見た人間どうしの結果。

## 集計

- Viserai 対 Levia（2026-12-07〜2026-12-12）: 210 局、Viserai 81 勝（38.6%）
- levia_shadowborn_abomination: リストの分かる登場 193（リスト無し 17）、エンジンで使える 169 登場・125 リスト（その勝率 62.7%）、使えない 24 登場。使えない理由のカード上位: headstrong_stampede_red×9, devouring_doomwake_red×8, gamblers_gloves×7, shaden_death_hydra_yellow×7, ingest_the_unknown_yellow×6, agile_windup_yellow×5, cast_bones_red×4, runner_runner_red×4, shadow_of_blasmophet_red×4, tear_limb_from_limb_blue×3, blood_dripping_frenzy_blue×2, consuming_command_blue×2
- viserai_the_forsaken: リストの分かる登場 184（リスト無し 26）、エンジンで使える 116 登場・81 リスト（その勝率 39.7%）、使えない 68 登場。使えない理由のカード上位: heart_of_fyendal_blue×13, runechant_of_sloth_yellow×11, runechant_of_greed_yellow×8, murmuring_gloomblade_yellow×7, sigil_of_solace_red×7, eloquent_eulogy_red×6, humble_red×5, runeblood_incantation_red×5, rouse_the_ancients_blue×4, shadowrealm_walker_red×4, warmongers_diplomacy_blue×4, douse_in_runeblood_red×3

| file | 用途 | 使用 | 勝-敗 | メイン | 武器 | 装備 |
|---|---|---|---|---|---|---|
| v01.json | train | 6 | 3-3 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v02.json | train | 6 | 1-5 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, quickdodge_flexors |
| v03.json | train | 5 | 3-2 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v04.json | train | 4 | 3-1 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, quickdodge_flexors |
| v05.json | train | 4 | 2-2 | 60 | reaping_blade | face_purgatory, carrion_husk, grasp_of_the_arknight, quickdodge_flexors |
| v06.json | train | 4 | 2-2 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v07.json | train | 3 | 2-1 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v08.json | train | 3 | 0-3 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v09.json | train | 2 | 2-0 | 63 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v10.json | train | 2 | 1-1 | 60 | reaping_blade | face_purgatory, carrion_husk, grasp_of_the_arknight, quickdodge_flexors |
| v11.json | train | 2 | 1-1 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, quickdodge_flexors |
| v12.json | train | 2 | 1-1 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v13.json | train | 2 | 1-1 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v14.json | train | 2 | 1-1 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v15.json | train | 2 | 0-2 | 60 | reaping_blade | face_purgatory, carrion_husk, grasp_of_the_arknight, quickdodge_flexors |
| v16.json | train | 2 | 0-2 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v17.json | train | 1 | 1-0 | 60 | reaping_blade | face_purgatory, carrion_husk, grasp_of_the_arknight, spellbound_creepers |
| v18.json | train | 1 | 1-0 | 60 | reaping_blade | circlet_of_eternal_end, dyadic_carapace, grasp_of_the_arknight, spellbound_creepers |
| v19.json | train | 1 | 1-0 | 60 | reaping_blade | circlet_of_eternal_end, fyendals_spring_tunic, grasp_of_the_arknight, quickdodge_flexors |
| v20.json | train | 1 | 1-0 | 62 | reaping_blade | circlet_of_eternal_end, fyendals_spring_tunic, grasp_of_the_arknight, quickdodge_flexors |
| v21.json | train | 1 | 1-0 | 60 | reaping_blade | face_purgatory, dyadic_carapace, grasp_of_the_arknight, quickdodge_flexors |
| v22.json | train | 1 | 1-0 | 60 | reaping_blade | face_purgatory, dyadic_carapace, grasp_of_the_arknight, spellbound_creepers |
| v23.json | train | 1 | 1-0 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, quickdodge_flexors |
| v24.json | train | 1 | 1-0 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, quickdodge_flexors |
| v25.json | train | 1 | 1-0 | 61 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, quickdodge_flexors |
| v26.json | train | 1 | 1-0 | 61 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, quickdodge_flexors |
| v27.json | train | 1 | 1-0 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, quickdodge_flexors |
| v28.json | train | 1 | 1-0 | 69 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, quickdodge_flexors |
| v29.json | train | 1 | 1-0 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v30.json | train | 1 | 1-0 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v31.json | train | 1 | 1-0 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v32.json | train | 1 | 1-0 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v33.json | train | 1 | 1-0 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v34.json | train | 1 | 1-0 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v35.json | train | 1 | 1-0 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v36.json | train | 1 | 1-0 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v37.json | train | 1 | 1-0 | 61 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v38.json | train | 1 | 1-0 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v39.json | train | 1 | 1-0 | 65 | seven_sin_nebula | face_purgatory, dyadic_carapace, grasp_of_the_arknight, quickdodge_flexors |
| v40.json | train | 1 | 0-1 | 60 | reaping_blade | balance_of_justice, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v41.json | train | 1 | 0-1 | 60 | reaping_blade | balance_of_justice, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v42.json | train | 1 | 0-1 | 60 | reaping_blade | balance_of_justice, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v43.json | train | 1 | 0-1 | 60 | reaping_blade | balance_of_justice, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v44.json | train | 1 | 0-1 | 60 | reaping_blade | balance_of_justice, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v45.json | train | 1 | 0-1 | 60 | reaping_blade | circlet_of_eternal_end, carrion_husk, grasp_of_the_arknight, spellbound_creepers |
| v46.json | train | 1 | 0-1 | 60 | reaping_blade | face_purgatory, carrion_husk, grasp_of_the_arknight, spellbound_creepers |
| v47.json | train | 1 | 0-1 | 64 | reaping_blade | circlet_of_eternal_end, dyadic_carapace, grasp_of_the_arknight, quickdodge_flexors |
| v48.json | train | 1 | 0-1 | 60 | reaping_blade | face_purgatory, dyadic_carapace, grasp_of_the_arknight, spellbound_creepers |
| v49.json | train | 1 | 0-1 | 60 | reaping_blade | face_purgatory, dyadic_carapace, grasp_of_the_arknight, spellbound_creepers |
| v50.json | train | 1 | 0-1 | 60 | reaping_blade | face_purgatory, dyadic_carapace, grasp_of_the_arknight, spellbound_creepers |
| v51.json | train | 1 | 0-1 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, quickdodge_flexors |
| v52.json | train | 1 | 0-1 | 70 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, quickdodge_flexors |
| v53.json | train | 1 | 0-1 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, quickdodge_flexors |
| v54.json | train | 1 | 0-1 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, quickdodge_flexors |
| v55.json | train | 1 | 0-1 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, quickdodge_flexors |
| v56.json | train | 1 | 0-1 | 72 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, quickdodge_flexors |
| v57.json | train | 1 | 0-1 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, quickdodge_flexors |
| v58.json | train | 1 | 0-1 | 62 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, quickdodge_flexors |
| v59.json | train | 1 | 0-1 | 62 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, quickdodge_flexors |
| v60.json | train | 1 | 0-1 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, quickdodge_flexors |
| v61.json | train | 1 | 0-1 | 66 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, snapdragon_scalers |
| v62.json | train | 1 | 0-1 | 65 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v63.json | train | 1 | 0-1 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v64.json | train | 1 | 0-1 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v65.json | train | 1 | 0-1 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v66.json | train | 1 | 0-1 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v67.json | train | 1 | 0-1 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v68.json | train | 1 | 0-1 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v69.json | train | 1 | 0-1 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v70.json | train | 1 | 0-1 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v71.json | train | 1 | 0-1 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v72.json | train | 1 | 0-1 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v73.json | train | 1 | 0-1 | 62 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v74.json | train | 1 | 0-1 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v75.json | train | 1 | 0-1 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v76.json | train | 1 | 0-1 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v77.json | train | 1 | 0-1 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, spellbound_creepers |
| v78.json | train | 1 | 0-1 | 60 | reaping_blade | face_purgatory, fyendals_spring_tunic, reach_of_the_abyss, spellbound_creepers |
| v79.json | train | 1 | 0-1 | 60 | seven_sin_nebula | circlet_of_eternal_end, dyadic_carapace, grasp_of_the_arknight, quickdodge_flexors |
| v80.json | train | 1 | 0-1 | 60 | seven_sin_nebula | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, quickdodge_flexors |
| v81.json | train | 1 | 0-1 | 60 | seven_sin_nebula | face_purgatory, fyendals_spring_tunic, grasp_of_the_arknight, snapdragon_scalers |
