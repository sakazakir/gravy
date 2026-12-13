# NOTES_K4 — v1.1 の K4 担当（頭の装備 4 種・Swiftwater Sloop・Sea Floor Salvage・Give No Quarter）

作業ツリー `/home/user/wt/k4`（ブランチ `wt-k4`、出発点 b4170d4）。スクラッチ `/tmp/agentK4/`。

## カードごとの状態

| カード | 状態 | 根拠にした実機確認（/tmp/agentK4/s/*.py を drv.py でエンジンと 1 手ずつ並べて一致） |
|---|---|---|
| Swiftwater Sloop | 済 | sal.py（Gold を青でピッチ → Sloop を青でピッチ → go again）。High Tide だけ、力 +1 なし |
| Sea Floor Salvage | 済 | sal.py（相手の墓地の Chum を裏向き → Gold）。Sunken Treasure の探索・処理を流用 |
| Give No Quarter | 済 | gnq.py（仕様書 a s13 と同じ: Scooba で 2→1、Chum 4→1、効果が消える） |
| Balance of Justice | 済 | boj.py（Portside ×2 の後、Golden Tipple の層で p2 が起動 → 破壊 → 引く）、grd.py（Guardwell で -2） |
| Crown of Providence | 済 | cop.py（アーセナルの Chum を底へ → 引く）、cop0.py（手札・アーセナルが空 → 質問なし、層と優先権だけ） |
| Tricorn of Saltwater Death | 済 | tri.py（Anka を捨てて引く）、tri0.py（watery grave なし → 層と優先権だけ） |
| Crown of Dominion | 済 | sal.py（開始時の Gold、NumGoldCreated は 0、B の候補に出ない） |

## 決めた共通の仕組み

- **回数つきのコスト軽減**: 効果 `E_GNQ`（80）の `Effect.uid` を残り回数に使う（`Effect` に項目を足すと他の担当の構造体リテラルが壊れるため）。
  消費は `flow.rs play_card_second` の 1 行（`cards::v11_k4::cost_modifier`、Talishar の CurrentEffectCostModifiers と同じく効果を後ろから見て当たるごとに -3・回数 -1）。
  合法手の「払えるか」は `hand_playable` の TY_ACTION の行で `v11_k4::cost_reduction` を引く（消費しない）。K3 の Ally も Ally・watery grave・`from != F_PLAY` なら自動で当たる。
- **アーセナルを選択肢に入れる**: `types.rs` の `Z_MYARS = 14`。`opt_card`（legal.rs）、`zone_prefix`（"MYARS"）・`zone_name`（"myarsenal"）に 1 行ずつ。
- **相手の今ターンのドロー数**: `Player.drawn`（CS_NumCardsDrawn）。`Game::draw` で +1、`finalize_turn` で 0。`snapshot_x`／`talishar_x` の class_state に `NumCardsDrawn` を足して厳しい照合に入れた（v1 の traces 66/66・traces2 96/96 は変わらず一致）。
  Balance of Justice の判定は「`$currentPlayer` の相手」の値（CardDictionary.php:2392 が `$player` ではなく `$currentPlayer` から相手を決める）。
- **手札・アーセナル → デッキの底（非公開）**: `put_hand_card_on_bottom`・`put_arsenal_card_on_bottom`（v11_k4.rs）。既知情報は「手札にあると知られている」を「どこかにある」へ、
  底の既知の区間を「デッキのどこかにある」へ移す（どのカードが動いたか相手に分からないため）。表向きのアーセナルなら公開の底として数える。
- **連鎖上の Balance of Justice**（has_playable）: HasPlayableCard は今のリンクのカードを IsPlayable("CC") で見るので、ブロックに出た BoJ は持ち主でない側の自動パスを止めうる
  （相手 = 持ち主が今ターン 2 枚以上引いていれば）。F の節は触らず、`has_playable` の最後に 1 行（`v11_k4::chain_equip_playable`）。コードの読み、実機は未確認。

## 共有ファイルに足した行

- `cards/mod.rs`: hand_playable（GNQ の軽減を引く）、equip_playable・pay_zone_costs（F_EQUIP）・play_ability（F_EQUIP と手札）・process_trigger・exec_op・effect_name・effect_card の各 match に 1 行、
  can_play_as_instant・resolved_ability_type・resolved_ability_type_layer（BoJ は I）、on_block_resolve・equip_leaves_chain・attack_has_go_again に 1 行。
- `flow.rs`: play_card_second（cost_modifier）、finalize_turn（drawn = 0）。
- `game.rs`: Player.drawn、draw の +1。`types.rs`: Z_MYARS。`legal.rs`: opt_card の Z_MYARS、has_playable の 1 行。
- `snapshot.rs`: zone_prefix・zone_name・class_state の NumCardsDrawn（両側）、option_cards の ORDERTRIGGERS（下）。`config.rs`: Game::new の最後に game_start。
- `flow.rs destroy_character`: チェインに載っている装備は今のリンクから取り除く（CoreLogic.php:2880。ブロックした BoJ を起動したとき。tr3 g44236 #371）。
- **共通のバグ修正**: `snapshot()` の option_cards が ORDERTRIGGERS の opts（idx = カード ID）を opt_card で手札の添字として読み、カード ID ≥ 24 で範囲外 panic
  （Sunken Treasure＋Crown of Providence の同時の防御誘発で発生）。ORDERTRIGGERS のときは idx をそのままカードにした。

## 使った定数

E_GNQ = 80、OP_K4_* = 220〜224、Z_MYARS = 14。LK・PH・BTN・TR は使っていない。

## 記録の一致（最終）

- 自分の記録（gravy_best_1207 を基本に --swap 12、記録は /mnt/project-files/gravy/traces_k/K4.tar.gz）:
  tr1（7 枚、seed 44000〜44015）16/16、tr2（装備 4 種だけ、44100〜44123）24/24、tr3（7 枚、44200〜44255）55/56。合計 **96 局中 95 局が最後まで一致（70,962 手）**。
  残る 1 局 g44236 は #592 で、Ally が対象の攻撃に B でブロックした MISSINGTARGET の経路（F の節）で Fearless Confrontation がエンジンだけ攻撃側の墓地に入る
  （自分のカードではない。#371 の「ブロックした BoJ の起動でチェインから取り除く」は直した）。
- エンジン主導の照合（engine/tools/lockstep.py、頭を各装備にし Sloop×3・Salvage×3・GNQ×2 を入れたデッキ /tmp/agentK4/deck_*.json）: 4 デッキ × 3 局 = 12/12 局が終局まで一致。
- traces_v11b（200 局）: 最後まで一致 1 局（他の担当の未実装で止まる。止まった手数 中央値 32、四分位 16〜75）。最初のずれのうち自分のカードが原因 0
  （自動分類で 182 局は他の担当のカード名が直前の入力・ログ・層に出る。残り 17 局を手で確認: Saltwater Swell 赤・黄、Fiddler's Green、Skeletal Puppetry、Loot the Hold、Eye of Ophidia、Wailer、Moray、Restless Bones）。
  一致した範囲に自分のカードの入力が 118 局・約 240 回（BoJ のブロック 54・起動 6、Providence のブロック 33、Tricorn のブロック 32、Sloop のプレイ 36 など）。
- v1: traces 66/66、traces2 96/96（NumCardsDrawn・GNQ の回数を厳しい照合に足した後も一致）。cargo test 全部通過（v11_k4.rs 10 件を足した）。
  selfplay 300（v1）と、各頭の装備のデッキで selfplay 300 ×4: 不変量の違反なし。
- bench（v1 のデッキ、共有 CPU で大きくぶれる）: 前 491 ns/手・Game 2456 バイト → 後 447〜500 ns/手・Game 2464 バイト（Player.drawn の分）。手数は前後で同じ（2,011,076 手）。
