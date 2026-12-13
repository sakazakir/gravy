# 人間の Gravy リスト（Talishar CC、2026-12-07〜12-12、禁止改定後）

`python3 tools/talishar/import_human_lists.py` が作る。相手のデッキ・候補プールの出どころとして使う（学習の教師にはしない）。
同じリスト（メインと装備が同じ）をまとめ、使用回数の多い順に、プール（`data/pool.txt` ∪ `data/pool_v11.txt`）で全カードが賄える上位を置いた。
勝率は人間どうしの対局（相手のヒーローは問わない）。メインが 64 枚を超えるリストはエンジン（`MAX_DECK`）に入らない（印 ×）。

## 集計

- 対局（デッキの登場）886、異なるリスト 715
- プール（69 枚）で全カードが賄える: 登場 815/886（92.0%）、リスト 646/715（90.3%）
- v1 プール（30 枚）だけで賄える: 登場 0/886（0.0%）
- v1 プールでメインだけ賄える（装備は問わない）: 登場 3/886（0.3%）
- 賄えないリストで足りないカードの上位（登場数／リスト数）:
  - fate_foreseen_red: 11／9
  - command_and_conquer_red: 11／11
  - diamond_amulet_blue: 10／10
  - nullrune_boots: 7／7
  - gallow_end_of_the_line_yellow: 7／7
  - swiftwater_sloop_blue: 6／5
  - barnacle_yellow: 6／6
  - pummel_red: 5／5
  - flying_high_blue: 5／5
  - overcrowded_blue: 4／3
  - throw_caution_to_the_wind_blue: 4／4
  - fiddlers_green_yellow: 4／4
  - cutty_shark_quick_clip_yellow: 4／4
  - hms_marlin_yellow: 3／2
  - shelter_from_the_storm_red: 3／2
  - battalion_barque_blue: 3／2
  - hms_kraken_yellow: 3／2
  - hms_barracuda_yellow: 3／2
  - looking_for_a_scrap_red: 3／3
  - cutting_retort_red: 3／3

## 一覧

| file | 使用 | 勝-敗 | 勝率 | メイン | v1 プールだけ | 装備（頭・胴・腕・脚・オフハンド） | v1.1 の追加カード（枚数） |
|---|---|---|---|---|---|---|---|
| h01.json | 17 | 7-10 | 41% | 60 | - | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | eye_of_ophidia_blue×1, last_ditch_effort_blue×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| h02.json | 15 | 6-9 | 40% | 60 | - | crown_of_providence, dead_threads, gold_baited_hook, scuttle_toes, compass_of_sunken_depths | eye_of_ophidia_blue×1, last_ditch_effort_blue×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| h03.json | 14 | 7-7 | 50% | 60 | - | nullrune_hood, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths | eye_of_ophidia_blue×1, fiddlers_green_red×1, last_ditch_effort_blue×1, loot_the_hold_blue×1, oysten_heart_of_gold_yellow×1 |
| h04.json | 12 | 6-6 | 50% | 60 | - | crown_of_providence, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths | eye_of_ophidia_blue×1, oysten_heart_of_gold_yellow×1, swiftwater_sloop_red×1, violent_gusto_red×1 |
| h05.json | 8 | 4-4 | 50% | 60 | - | balance_of_justice, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, oysten_heart_of_gold_yellow×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| h06.json | 7 | 5-2 | 71% | 62 | - | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | eye_of_ophidia_blue×1, last_ditch_effort_blue×1, loot_the_hold_blue×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| h07.json | 7 | 4-3 | 57% | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths | eye_of_ophidia_blue×1, fiddlers_green_red×1, last_ditch_effort_blue×1, loot_the_hold_blue×1, oysten_heart_of_gold_yellow×1 |
| h08.json | 7 | 1-6 | 14% | 60 | - | crown_of_providence, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths | last_ditch_effort_blue×1, swiftwater_sloop_red×1 |
| h09.json | 7 | 1-6 | 14% | 60 | - | crown_of_providence, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths | eye_of_ophidia_blue×1, fiddlers_green_red×1, loot_the_hold_blue×1, oysten_heart_of_gold_yellow×1 |
| h10.json | 6 | 1-5 | 17% | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, base_of_the_mountain, compass_of_sunken_depths | exorcism_red×1, loot_the_hold_blue×1, oysten_heart_of_gold_yellow×1, swiftwater_sloop_red×1 |
| h11.json | 4 | 3-1 | 75% | 60 | - | carrion_crown, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths | last_ditch_effort_blue×1, loot_the_hold_blue×3 |
| h12.json | 4 | 3-1 | 75% | 60 | - | crown_of_providence, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths | eye_of_ophidia_blue×1, fiddlers_green_red×1, last_ditch_effort_blue×1, loot_the_hold_blue×1, oysten_heart_of_gold_yellow×1 |
| h13.json | 4 | 2-2 | 50% | 60 | - | nullrune_hood, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths | eye_of_ophidia_blue×1, fiddlers_green_red×1, loot_the_hold_blue×3, oysten_heart_of_gold_yellow×1 |
| h14.json | 3 | 3-0 | 100% | 70 × | - | crown_of_providence, dead_threads, gold_baited_hook, base_of_the_mountain, compass_of_sunken_depths | chowder_hearty_cook_yellow×1, last_ditch_effort_blue×1, loot_the_hold_blue×3, sea_floor_salvage_blue×1, sink_below_red×1, swiftwater_sloop_red×2, wailer_humperdinck_yellow×1 |
| h15.json | 3 | 3-0 | 100% | 62 | - | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, loot_the_hold_blue×1, swabbie_yellow×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| h16.json | 3 | 3-0 | 100% | 60 | - | balance_of_justice, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths | exorcism_red×1, loot_the_hold_blue×1, oysten_heart_of_gold_yellow×1, swiftwater_sloop_red×1 |
| h17.json | 3 | 2-1 | 67% | 60 | - | crown_of_providence, dead_threads, gold_baited_hook, scuttle_toes, compass_of_sunken_depths | exorcism_red×2, last_ditch_effort_blue×1, oysten_heart_of_gold_yellow×1 |
| h18.json | 3 | 2-1 | 67% | 60 | - | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | swiftwater_sloop_red×1 |
| h19.json | 3 | 2-1 | 67% | 63 | - | balance_of_justice, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, limpit_hop_a_long_yellow×1, loot_the_hold_blue×3, oysten_heart_of_gold_yellow×1, wailer_humperdinck_yellow×1 |
| h20.json | 3 | 1-2 | 33% | 70 × | - | crown_of_providence, dead_threads, gold_baited_hook, scuttle_toes, compass_of_sunken_depths | chowder_hearty_cook_yellow×1, last_ditch_effort_blue×1, loot_the_hold_blue×3, sea_floor_salvage_blue×1, sink_below_red×1, swiftwater_sloop_red×2, wailer_humperdinck_yellow×1 |
| h21.json | 3 | 1-2 | 33% | 60 | - | nullrune_hood, dead_threads, gold_baited_hook, scuttle_toes, compass_of_sunken_depths | eye_of_ophidia_blue×1, fiddlers_green_red×1, last_ditch_effort_blue×1, swiftwater_sloop_red×1 |
| h22.json | 3 | 1-2 | 33% | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, scuttle_toes, compass_of_sunken_depths | eye_of_ophidia_blue×1, last_ditch_effort_blue×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| h23.json | 3 | 1-2 | 33% | 61 | - | nullrune_hood, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths | chowder_hearty_cook_yellow×1, loot_the_hold_blue×3, sea_floor_salvage_blue×1, sink_below_red×1 |
| h24.json | 3 | 0-3 | 0% | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths | eye_of_ophidia_blue×1, fiddlers_green_red×1, loot_the_hold_blue×2 |
| h25.json | 3 | 0-3 | 0% | 60 | - | crown_of_providence, dead_threads, gold_baited_hook, base_of_the_mountain, compass_of_sunken_depths | eye_of_ophidia_blue×1, last_ditch_effort_blue×1, swiftwater_sloop_red×1 |
| h26.json | 2 | 2-0 | 100% | 60 | - | carrion_crown, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | cheating_scoundrel_red×2, eye_of_ophidia_blue×1, swiftwater_sloop_red×2, wailer_humperdinck_yellow×1 |
| h27.json | 2 | 2-0 | 100% | 60 | - | carrion_crown, dead_threads, gold_baited_hook, scuttle_toes, compass_of_sunken_depths | cheating_scoundrel_red×2, eye_of_ophidia_blue×1, loot_the_hold_blue×3, oysten_heart_of_gold_yellow×2, skeletal_puppetry_blue×2, swabbie_yellow×2 |
| h28.json | 2 | 2-0 | 100% | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths | eye_of_ophidia_blue×1, fiddlers_green_red×1, oysten_heart_of_gold_yellow×1, swiftwater_sloop_red×2 |
| h29.json | 2 | 2-0 | 100% | 60 | - | circlet_of_eternal_end, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | exorcism_red×2, loot_the_hold_blue×2, swabbie_yellow×1, violent_gusto_red×1 |
| h30.json | 2 | 2-0 | 100% | 60 | - | carrion_crown, dead_threads, gold_baited_hook, base_of_the_mountain, compass_of_sunken_depths | eye_of_ophidia_blue×1, fiddlers_green_red×1, loot_the_hold_blue×3, swiftwater_sloop_red×2 |
| h31.json | 2 | 2-0 | 100% | 66 × | - | tricorn_of_saltwater_death, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×2, scrub_the_deck_blue×3, sea_floor_salvage_blue×3, swabbie_yellow×1, wailer_humperdinck_yellow×2 |
| h32.json | 2 | 2-0 | 100% | 60 | - | crown_of_providence, dead_threads, gold_baited_hook, base_of_the_mountain, compass_of_sunken_depths | last_ditch_effort_blue×1, swiftwater_sloop_red×1 |
| h33.json | 2 | 2-0 | 100% | 60 | - | carrion_crown, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths | cheating_scoundrel_red×2, loot_the_hold_blue×3 |
| h34.json | 2 | 2-0 | 100% | 60 | - | crown_of_providence, dead_threads, gold_baited_hook, quickdodge_flexors, compass_of_sunken_depths | eye_of_ophidia_blue×1, fiddlers_green_red×1, loot_the_hold_blue×2 |
| h35.json | 2 | 2-0 | 100% | 69 × | - | crown_of_providence, dead_threads, gold_baited_hook, base_of_the_mountain, compass_of_sunken_depths | last_ditch_effort_blue×1, loot_the_hold_blue×3, sea_floor_salvage_blue×2, sink_below_red×1, swiftwater_sloop_red×2, wailer_humperdinck_yellow×1 |
| h36.json | 2 | 2-0 | 100% | 71 × | - | carrion_crown, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×2, loot_the_hold_blue×3, oysten_heart_of_gold_yellow×1, swabbie_yellow×2, wailer_humperdinck_yellow×1 |
| h37.json | 2 | 2-0 | 100% | 63 | - | tricorn_of_saltwater_death, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, limpit_hop_a_long_yellow×1, loot_the_hold_blue×3, oysten_heart_of_gold_yellow×1, wailer_humperdinck_yellow×1 |
| h38.json | 2 | 2-0 | 100% | 60 | - | nullrune_hood, dead_threads, gold_baited_hook, scuttle_toes, compass_of_sunken_depths | fiddlers_green_red×1, last_ditch_effort_blue×1, swiftwater_sloop_red×1 |
| h39.json | 2 | 2-0 | 100% | 64 | - | carrion_crown, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, saltwater_swell_red×2, wailer_humperdinck_yellow×2 |
| h40.json | 2 | 2-0 | 100% | 60 | - | tricorn_of_saltwater_death, dead_threads, gold_baited_hook, scuttle_toes, compass_of_sunken_depths | fiddlers_green_red×1, loot_the_hold_blue×3, oysten_heart_of_gold_yellow×1, sink_below_red×1, violent_gusto_red×2 |
