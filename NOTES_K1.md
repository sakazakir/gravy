# NOTES_K1.md — 担当 K1（v1.1: Last Ditch Effort、Loot the Hold、Loot the Arsenal、Sink Below、Skeletal Puppetry、Cheating Scoundrel）

作業ツリー `/home/user/wt/k1`（ブランチ `wt-k1`、出発点 b4170d4）。スクラッチ `/tmp/agentK1/`（記録 `tr*/`、照合の道具 `scripts/`）。

## カードごとの状態（2026-12-13）

| カード | 状態 | 根拠にした確認 |
|---|---|---|
| Last Ditch Effort | 済 | s4、単体テスト 2 件、lock2 `mod_lde.py`（デッキ 0 / 3 枚） |
| Loot the Hold | 済 | s1・s2、記録の ORDERTRIGGERS・CHOOSEHAND、単体テスト |
| Loot the Arsenal | 済 | s1・s3、記録、単体テスト |
| Sink Below（MAYCHOOSEHAND） | 済 | s7・s8、記録・lock2 の MAYCHOOSEHAND（選ぶ・パス）、単体テスト |
| Skeletal Puppetry（代替コスト） | 済 | s12、記録（MAYCHOOSEMULTIZONE の choose / pass）、単体テスト |
| Cheating Scoundrel（wager） | 済 | s9・s10・s15、記録の YESNO yes/no と MAYCHOOSEHAND、lock2 `mod_wager0.py`（手札 0 で負け）、単体テスト |
| CHOOSETRIGGERS | 済 | 記録 6 回・lock2 15 回が一致、単体テスト |

## 決めたこと

- 効果 ID: E_LOOT_H 16、E_LOOT_A 17、E_LDE 18、E_PUPPETRY 19、E_PUP_PAID 20、E_CS_BUFF 21、E_CS_WAGER 22、E_CS_MARK 23。
- 決定キュー: OP_K1_MAYHAND 140 〜 OP_K1_LOOTA_DO 148。フェイズ PH_CHOOSETRIG 21。ゾーン Z_THEIRARS 10。ボタン BTN_MINE 2・BTN_THEIRS 3。誘発の引数 TR_CS_ATTACK 10・TR_CS_WAGER 11。
- 攻撃のパワーの上乗せ（LDE +4、Puppetry +1、Scoundrel +3）は既存の `cc_pow`（使われていなかった。リンクの終わりに 0）に足す。go again は `cc_ga`／`cc_go_again`。
- ヒット時の効果の誘発は `cc_hit_seq` をやめ、今ターンの効果（`active`）を後ろから見て積む（Avast/Hook/Loot ×2 の並びを混ぜるため）。`cc_hit_seq`・`cc_hit_n` は on_attack が書くが読まれなくなった。
- -PAID（代替コスト）は今ターンの効果として持ち、`pay_additional_costs` で消す（観測される時点は無い）。
- 手札をデッキの底へ（非公開）: `put_hand_card_on_bottom`。既知情報は「手札にあると知られていたカード → どこかにある」「下の公開の区間 → デッキのどこかにある」に崩す（持ち主だけが知る底は追跡しない）。
- 手札から墓地への新しい経路（代替コストの捨て札、Loot the Hold・wager の置き換えの捨て札）は `add_graveyard_from(…, F_HAND, …)`。Loot the Arsenal の破壊は `F_ARS`。

## 見つけた既存のバグ（直した）

- `snapshot()` の `option_cards` が ORDERTRIGGERS・BUTTONINPUT の opts（ゾーン 0 にカード ID や ボタン番号を入れている）を手札の添字として読み、カード ID 24 以上（v1.1 のカード）で範囲外パニック。該当フェイズでは空にした。

## 計測（条件つきの参考値。コンテナは負荷 15 前後）

- bench（v1 のデッキ）: 変更前 1089 ns/手・1382 ns/判断、変更後 1028〜1299 ns/手（3 回。手数は同じ 2011076 手で挙動は不変）。Game 2456 バイト（変わらず）。

## 照合の結果（2026-12-13 最終）

- 自分の記録: 96 局（seed 41000〜41023・41024〜41055: 6 枚、41100〜41107: Scoundrel/Puppetry/Arsenal、41200〜41231: Scoundrel/Puppetry/Arsenal/Sink）が**全局最後まで一致**（63877 手）。
  `/mnt/project-files/gravy/traces_k/K1.tar.gz`（tr〜tr5 と照合の道具）。CHOOSETRIGGERS 19 回、MAYCHOOSEHAND 120 回、ORDERTRIGGERS、Puppetry の pass 341 回などを含む。
- エンジン主導: lockstep.py 4 局一致。lock2.py（`mod_k1.py`）80 局: 78 局一致、2 局（seed 136・166）は連鎖上の Dead Threads の自動パスのずれ（F の担当範囲。K1 のカードではない）。
  `mod_wager0.py`（手札 0 で wager に負け）・`mod_lde.py`（デッキ 0 の LDE）も一致。
- traces_v11b（200 局）: 最後まで一致 0 局（他の担当のカードが未実装で早く止まる。一致手数の分布は 0〜49 手 187 局、50〜99 手 12 局、100〜149 手 1 局）。
  止まった所の前後に K1 のカードが出る 22 局を見たが、原因はすべて他のカード（Crown of Dominion の開始時の Gold、Restless Bones／Jittery 色違いの攻撃時の選択、Crown of Providence、Sea Floor Salvage、Oysten など）。K1 のカードが原因のずれは 0。
- cargo test 75 件成功、replay traces 66/66・traces2 96/96、selfplay 300 局×2（K1 のカード入りデッキ）不変量 OK。
