# ミラー用の相手のリスト（人間の Gravy リスト。Talishar CC、2026-12-07〜12-12、禁止改定後）

`python3 tools/talishar/import_human_lists.py` が作る。相手のデッキ・探索の出発点として使う（学習の教師にはしない。リストはそのまま使い、カードを差し替えない）。

- `m??.json`: **ミラー（Gravy 対 Gravy）の対局で使われたリスト**。使用回数の多い順。
- `s???.json`: **補うリスト**。ほかの対面で使われた Gravy リストのうち、(1) 入っているカード（メインと装備）が全部ミラーのリストに 1 回以上出ていて、
  (2) ミラーで少なすぎるカード（下の集計の表）を含まないもの（サイドボードの、特定の対面にしか効かないカードが入ったリストを除くため）。
  使用回数の多い順（同数は勝ち数の多い順）。ミラー用の札（Balance of Justice、Oysten など）はミラーのリストより少ない。
- どちらも、エンジンのプール（`data/pool.txt` ∪ `data/pool_v11.txt`）で全カードが賄えるリストだけ。同じリスト（メインと装備が同じ）は 1 つにまとめた。
- `data/decks_meta/mirror_1207.json`（このディレクトリの外。ここにはデッキの .json だけを置く）: `weights` = 相手を選ぶ重みの既定（ミラーのリストの合計 50%、補うリストの合計 50%。それぞれの中は使用回数に比例）、
  `split` = `train`（学習・探索で相手に使う）と `holdout`（最終確認だけに使う。3 つに 1 つ）。重みは使う側の中で正規化する。
- 勝率は人間どうしの対局のもの（m はミラーの中、s はそのリストが使われた対面）。

## 集計

- 改定後（12/7〜12/12）の Gravy のリスト: ミラーの対局 27 登場（17 リスト）、ほかの対面 859 登場（698 リスト）
- ミラーのリストのうち、プール（59 枚）で全カードが賄える: 23/27 登場（14 リスト）。足りないカード: exorcism_red×2, diamond_amulet_blue×1, cutty_shark_quick_clip_yellow×1
- ミラーのリストに 1 回以上出たカード: 49 種
- 補うリスト: ほかの対面のうち (1) 入っているカードが全部ミラーのリストに出たもの 167/859 登場（134 リスト）、そのうち (2) ミラーで少なすぎるカードを含まないもの 97 登場（68 リスト）。うちプールで賄える: 95 登場（66 リスト、人間どうしの勝率 58.9%）。足りないカード: diamond_amulet_blue×1, exorcism_red×1
- 補うリストが使われた対面の上位: jarl_vetreidi×22, dr_mortimer_blight_of_the_pits×14, arakni_huntsman×11, teklovossen_esteemed_magnate×9, riptide_lurker_of_the_deep×6, marlynn_treasure_hunter×5
- 参考: 改定前（11/6〜12/6）はミラー 41 登場、ほかの対面 2003 登場（禁止改定の前なので相手のリストには使わない）
- ミラーで少なすぎるカード（全 Gravy リスト（11/6〜12/12）での使用率 → ミラーのリスト（改定前後 68 登場）での回数、偶然でそうなる確率）。これを含むリストは補うリストに使わない:
  - quickdodge_flexors: 32.9% → 1 回（p=0.0000）  ※プールに無い
  - fiddlers_green_red: 31.0% → 8 回（p=0.0002）
  - carrion_crown: 27.7% → 8 回（p=0.0013）
  - base_of_the_mountain: 19.2% → 1 回（p=0.0000）  ※プールに無い
  - violent_gusto_red: 18.0% → 1 回（p=0.0000）  ※プールに無い
  - scuttle_toes: 12.4% → 0 回（p=0.0001）  ※プールに無い
  - nullrune_hood: 10.7% → 0 回（p=0.0004）  ※プールに無い
  - circlet_of_eternal_end: 10.2% → 0 回（p=0.0006）  ※プールに無い

## ミラーの対局で使われたリスト

| file | 用途 | 使用 | 勝-敗 | メイン | 装備（頭・胴・腕・脚・オフハンド） | v1 のプールに無いカード（枚数） |
|---|---|---|---|---|---|---|
| m01.json | train | 8 | 4-4 | 60 | balance_of_justice, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, oysten_heart_of_gold_yellow×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| m02.json | train | 3 | 2-1 | 63 | balance_of_justice, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, limpit_hop_a_long_yellow×1, loot_the_hold_blue×3, oysten_heart_of_gold_yellow×1, wailer_humperdinck_yellow×1 |
| m03.json | holdout | 1 | 1-0 | 62 | balance_of_justice, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | cheating_scoundrel_red×2, eye_of_ophidia_blue×1, loot_the_hold_blue×3, oysten_heart_of_gold_yellow×2, skeletal_puppetry_blue×2, swabbie_yellow×2, swiftwater_sloop_red×2 |
| m04.json | train | 1 | 1-0 | 60 | balance_of_justice, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | oysten_heart_of_gold_yellow×1, swabbie_yellow×2, wailer_humperdinck_yellow×1 |
| m05.json | holdout | 1 | 1-0 | 62 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, swabbie_yellow×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| m06.json | holdout | 1 | 1-0 | 64 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, loot_the_hold_blue×1, swabbie_yellow×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| m07.json | holdout | 1 | 1-0 | 70 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | chowder_hearty_cook_yellow×1, last_ditch_effort_blue×1, loot_the_hold_blue×3, sea_floor_salvage_blue×1, sink_below_red×1, swiftwater_sloop_red×2, wailer_humperdinck_yellow×1 |
| m08.json | train | 1 | 1-0 | 62 | balance_of_justice, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | eye_of_ophidia_blue×1, last_ditch_effort_blue×1, oysten_heart_of_gold_yellow×1 |
| m09.json | holdout | 1 | 0-1 | 71 | balance_of_justice, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | cheating_scoundrel_red×2, eye_of_ophidia_blue×1, fiddlers_green_red×1, last_ditch_effort_blue×1, loot_the_hold_blue×3, moray_le_fay_yellow×2, oysten_heart_of_gold_yellow×1, swabbie_yellow×2, wailer_humperdinck_yellow×2 |
| m10.json | train | 1 | 0-1 | 66 | carrion_crown, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | fiddlers_green_red×1, last_ditch_effort_blue×1, limpit_hop_a_long_yellow×2, loot_the_hold_blue×3, oysten_heart_of_gold_yellow×1, restless_bones_blue×1, skeletal_puppetry_blue×2, swabbie_yellow×2 |
| m11.json | train | 1 | 0-1 | 65 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | eye_of_ophidia_blue×1, sea_floor_salvage_blue×2, swiftwater_sloop_red×2, wailer_humperdinck_yellow×2 |
| m12.json | train | 1 | 0-1 | 65 | balance_of_justice, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | eye_of_ophidia_blue×1, loot_the_hold_blue×3, oysten_heart_of_gold_yellow×1, skeletal_puppetry_blue×3, swabbie_yellow×2, wailer_humperdinck_yellow×2 |
| m13.json | train | 1 | 0-1 | 65 | balance_of_justice, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | eye_of_ophidia_blue×1, last_ditch_effort_blue×1, oysten_heart_of_gold_yellow×1, swiftwater_sloop_red×2, wailer_humperdinck_yellow×1 |
| m14.json | train | 1 | 0-1 | 67 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | eye_of_ophidia_blue×1, fiddlers_green_red×1, last_ditch_effort_blue×1, loot_the_hold_blue×3, oysten_heart_of_gold_yellow×1, sea_floor_salvage_blue×3, sea_legs_yellow×2, swabbie_yellow×2, wailer_humperdinck_yellow×1 |

## 補うリスト（ほかの対面で使われ、ミラーに出たカードだけでできていて、ミラーで少なすぎるカードを含まないもの）

| file | 用途 | 使用 | 勝-敗 | メイン | 装備（頭・胴・腕・脚・オフハンド） | v1 のプールに無いカード（枚数） |
|---|---|---|---|---|---|---|
| s001.json | train | 17 | 7-10 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | eye_of_ophidia_blue×1, last_ditch_effort_blue×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| s002.json | train | 7 | 5-2 | 62 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | eye_of_ophidia_blue×1, last_ditch_effort_blue×1, loot_the_hold_blue×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| s003.json | train | 3 | 3-0 | 62 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, loot_the_hold_blue×1, swabbie_yellow×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| s004.json | train | 3 | 2-1 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | swiftwater_sloop_red×1 |
| s005.json | train | 2 | 1-1 | 66 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | chowder_hearty_cook_yellow×1, last_ditch_effort_blue×1, loot_the_hold_blue×3, sea_floor_salvage_blue×1, swiftwater_sloop_red×2, wailer_humperdinck_yellow×1 |
| s006.json | train | 2 | 1-1 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, restless_bones_blue×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| s007.json | train | 2 | 0-2 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, sea_floor_salvage_blue×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| s008.json | train | 1 | 1-0 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | eye_of_ophidia_blue×1, last_ditch_effort_blue×1, oysten_heart_of_gold_yellow×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| s009.json | train | 1 | 1-0 | 61 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, loot_the_hold_blue×3, oysten_heart_of_gold_yellow×1, swabbie_yellow×1, wailer_humperdinck_yellow×1 |
| s010.json | holdout | 1 | 1-0 | 63 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, oysten_heart_of_gold_yellow×1, sea_floor_salvage_blue×3, wailer_humperdinck_yellow×1 |
| s011.json | train | 1 | 1-0 | 63 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | loot_the_hold_blue×3, oysten_heart_of_gold_yellow×1, swabbie_yellow×1 |
| s012.json | holdout | 1 | 1-0 | 61 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | cheating_scoundrel_red×2, last_ditch_effort_blue×1, swiftwater_sloop_red×2, wailer_humperdinck_yellow×1 |
| s013.json | holdout | 1 | 1-0 | 61 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | cheating_scoundrel_red×2, loot_the_hold_blue×2, oysten_heart_of_gold_yellow×1, swiftwater_sloop_red×2 |
| s014.json | holdout | 1 | 1-0 | 62 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, loot_the_hold_blue×2, oysten_heart_of_gold_yellow×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| s015.json | train | 1 | 1-0 | 60 | balance_of_justice, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| s016.json | train | 1 | 1-0 | 63 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | eye_of_ophidia_blue×1, last_ditch_effort_blue×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| s017.json | train | 1 | 1-0 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | eye_of_ophidia_blue×1, loot_the_hold_blue×1, swiftwater_sloop_red×1 |
| s018.json | train | 1 | 1-0 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | eye_of_ophidia_blue×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| s019.json | holdout | 1 | 1-0 | 67 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, loot_the_hold_blue×3, sea_floor_salvage_blue×2, sink_below_red×1, wailer_humperdinck_yellow×1 |
| s020.json | train | 1 | 1-0 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1 |
| s021.json | holdout | 1 | 1-0 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, swiftwater_sloop_red×1 |
| s022.json | holdout | 1 | 1-0 | 70 | balance_of_justice, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×2, loot_the_hold_blue×3, oysten_heart_of_gold_yellow×1, swabbie_yellow×2 |
| s023.json | train | 1 | 1-0 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | - |
| s024.json | train | 1 | 1-0 | 62 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | cheating_scoundrel_red×2, last_ditch_effort_blue×1, loot_the_hold_blue×1, oysten_heart_of_gold_yellow×1, swiftwater_sloop_red×2, wailer_humperdinck_yellow×1 |
| s025.json | holdout | 1 | 1-0 | 60 | balance_of_justice, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | cheating_scoundrel_red×1, last_ditch_effort_blue×1, swiftwater_sloop_red×2, wailer_humperdinck_yellow×1 |
| s026.json | train | 1 | 1-0 | 63 | balance_of_justice, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | cheating_scoundrel_red×2, last_ditch_effort_blue×1, swiftwater_sloop_red×2, wailer_humperdinck_yellow×1 |
| s027.json | train | 1 | 1-0 | 64 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | chowder_hearty_cook_yellow×1, last_ditch_effort_blue×1, loot_the_hold_blue×3, swiftwater_sloop_red×2, wailer_humperdinck_yellow×1 |
| s028.json | train | 1 | 1-0 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, loot_the_hold_blue×2, oysten_heart_of_gold_yellow×1, swiftwater_sloop_red×2, wailer_humperdinck_yellow×1 |
| s029.json | train | 1 | 1-0 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | oysten_heart_of_gold_yellow×1, sea_legs_yellow×2, swiftwater_sloop_red×2 |
| s030.json | train | 1 | 1-0 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | eye_of_ophidia_blue×1 |
| s031.json | train | 1 | 1-0 | 65 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | eye_of_ophidia_blue×1, last_ditch_effort_blue×1, oysten_heart_of_gold_yellow×1, swiftwater_sloop_red×2, wailer_humperdinck_yellow×1 |
| s032.json | holdout | 1 | 1-0 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | eye_of_ophidia_blue×1, last_ditch_effort_blue×1, sea_floor_salvage_blue×2 |
| s033.json | train | 1 | 1-0 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | eye_of_ophidia_blue×1, last_ditch_effort_blue×1, swiftwater_sloop_red×2 |
| s034.json | train | 1 | 1-0 | 60 | balance_of_justice, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | eye_of_ophidia_blue×1, last_ditch_effort_blue×1, loot_the_hold_blue×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| s035.json | holdout | 1 | 1-0 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | eye_of_ophidia_blue×1, last_ditch_effort_blue×1, loot_the_hold_blue×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| s036.json | train | 1 | 1-0 | 61 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | eye_of_ophidia_blue×1, last_ditch_effort_blue×1, loot_the_hold_blue×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| s037.json | train | 1 | 1-0 | 62 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | eye_of_ophidia_blue×1, last_ditch_effort_blue×1, oysten_heart_of_gold_yellow×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| s038.json | holdout | 1 | 1-0 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, sea_floor_salvage_blue×1, swiftwater_sloop_red×1 |
| s039.json | train | 1 | 1-0 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, loot_the_hold_blue×2, oysten_heart_of_gold_yellow×1, skeletal_puppetry_blue×2, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| s040.json | holdout | 1 | 1-0 | 62 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, loot_the_hold_blue×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| s041.json | train | 1 | 1-0 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, sea_floor_salvage_blue×1, sink_below_red×1, swiftwater_sloop_red×1 |
| s042.json | train | 1 | 1-0 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | loot_the_hold_blue×3 |
| s043.json | train | 1 | 1-0 | 60 | balance_of_justice, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | loot_the_hold_blue×3 |
| s044.json | train | 1 | 1-0 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, swiftwater_sloop_red×2 |
| s045.json | train | 1 | 0-1 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, oysten_heart_of_gold_yellow×1, sea_floor_salvage_blue×1, swiftwater_sloop_red×2, wailer_humperdinck_yellow×1 |
| s046.json | train | 1 | 0-1 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×2, loot_the_hold_blue×3, oysten_heart_of_gold_yellow×1, wailer_humperdinck_yellow×1 |
| s047.json | train | 1 | 0-1 | 63 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | cheating_scoundrel_red×2, last_ditch_effort_blue×1, oysten_heart_of_gold_yellow×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| s048.json | holdout | 1 | 0-1 | 61 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, loot_the_hold_blue×3, sea_legs_yellow×1, wailer_humperdinck_yellow×1 |
| s049.json | holdout | 1 | 0-1 | 63 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, loot_the_hold_blue×1, oysten_heart_of_gold_yellow×1, swiftwater_sloop_red×2, wailer_humperdinck_yellow×1 |
| s050.json | holdout | 1 | 0-1 | 61 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | cheating_scoundrel_red×2, eye_of_ophidia_blue×1, loot_the_hold_blue×3, oysten_heart_of_gold_yellow×1, sink_below_red×1 |
| s051.json | holdout | 1 | 0-1 | 66 | balance_of_justice, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | cheating_scoundrel_red×2, last_ditch_effort_blue×1, swiftwater_sloop_red×2 |
| s052.json | holdout | 1 | 0-1 | 63 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | chowder_hearty_cook_yellow×1, last_ditch_effort_blue×1, loot_the_hold_blue×1 |
| s053.json | holdout | 1 | 0-1 | 63 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | eye_of_ophidia_blue×1, last_ditch_effort_blue×1, loot_the_hold_blue×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| s054.json | train | 1 | 0-1 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | eye_of_ophidia_blue×1, loot_the_hold_blue×3, oysten_heart_of_gold_yellow×1, swabbie_yellow×2, swiftwater_sloop_red×2, wailer_humperdinck_yellow×1 |
| s055.json | holdout | 1 | 0-1 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | oysten_heart_of_gold_yellow×1 |
| s056.json | holdout | 1 | 0-1 | 65 | balance_of_justice, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | loot_the_hold_blue×3, oysten_heart_of_gold_yellow×1, swabbie_yellow×2 |
| s057.json | train | 1 | 0-1 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, sea_floor_salvage_blue×2, swiftwater_sloop_red×1 |
| s058.json | train | 1 | 0-1 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | eye_of_ophidia_blue×1, last_ditch_effort_blue×1, wailer_humperdinck_yellow×1 |
| s059.json | train | 1 | 0-1 | 62 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | cheating_scoundrel_red×2, eye_of_ophidia_blue×1, last_ditch_effort_blue×1, loot_the_hold_blue×3, oysten_heart_of_gold_yellow×1, sink_below_red×1, swiftwater_sloop_red×2, wailer_humperdinck_yellow×1 |
| s060.json | train | 1 | 0-1 | 66 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | cheating_scoundrel_red×2, eye_of_ophidia_blue×1, last_ditch_effort_blue×1, loot_the_hold_blue×3, oysten_heart_of_gold_yellow×1, sink_below_red×1, swiftwater_sloop_red×2, wailer_humperdinck_yellow×1 |
| s061.json | train | 1 | 0-1 | 60 | balance_of_justice, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | eye_of_ophidia_blue×1, last_ditch_effort_blue×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| s062.json | holdout | 1 | 0-1 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, loot_the_hold_blue×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| s063.json | train | 1 | 0-1 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| s064.json | holdout | 1 | 0-1 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, loot_the_hold_blue×1, swiftwater_sloop_red×1, wailer_humperdinck_yellow×1 |
| s065.json | train | 1 | 0-1 | 60 | crown_of_providence, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | last_ditch_effort_blue×1, loot_the_hold_blue×3, oysten_heart_of_gold_yellow×1, sea_legs_yellow×1, wailer_humperdinck_yellow×1 |
| s066.json | train | 1 | 0-1 | 60 | balance_of_justice, dead_threads, gold_baited_hook, mage_master_boots, compass_of_sunken_depths | eye_of_ophidia_blue×1, loot_the_hold_blue×3, oysten_heart_of_gold_yellow×1, swabbie_yellow×2 |

