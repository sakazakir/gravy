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
- **共通のバグ修正**: `snapshot()` の option_cards が ORDERTRIGGERS の opts（idx = カード ID）を opt_card で手札の添字として読み、カード ID ≥ 24 で範囲外 panic
  （Sunken Treasure＋Crown of Providence の同時の防御誘発で発生）。ORDERTRIGGERS のときは idx をそのままカードにした。

## 使った定数

E_GNQ = 80、OP_K4_* = 220〜224、Z_MYARS = 14。LK・PH・BTN・TR は使っていない。

## 記録の一致（随時更新）

- 自分の記録 tr1（seed 44000〜44015、7 枚を swap-from）: 16/16 局が最後まで一致（11,177 手）。
- traces_v11b（198 局）: 最後まで一致 1 局（他の担当の未実装で止まる）。最初のずれのうち自分のカードが原因 0（自動分類＋14 局を手で確認: Saltwater Swell 赤・黄、Skeletal Puppetry、Loot the Hold、Eye of Ophidia、Fiddler's Green など）。
