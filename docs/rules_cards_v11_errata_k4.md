# rules_cards_v11 の誤り・補足（担当 K4）

Talishar b34ad12b を runner.php で動かし、エンジンと 1 手ずつ並べて確かめた（局面と入力列は `NOTES_K4.md` の表、スクリプトは /tmp/agentK4/s/、揮発）。

## 確かめて仕様書どおりだったもの

- Give No Quarter: 残り回数 2、コスト 0 の Scooba でも 1 回分を使う、Chum 4→1、2 回で効果が消える（a §15、s13 を再現）。
- Swiftwater Sloop: ピッチ置き場に青 2 枚で go again、力 +1 なし（a §3）。
- Sea Floor Salvage: 選択肢は相手の墓地 → 自分の墓地、黄なら Gold・NumGoldCreated +1（a §7）。
- Balance of Justice: 相手の NumCardsDrawn が 2 になるまで legal に無い、起動で即座に墓地、両者パスで 1 枚引く（b §2.14、t9）。
- Guardwell: ブロックした BoJ はチェインが閉じるときに -2 カウンター（Snapshot の char の 4 番目が -2）。
- Crown of Providence: アーセナルの選択肢は `MYARS-0`、正規化は `choose myarsenal`（b §2.8、t4）。
- Tricorn: 選択肢は手札の watery grave だけ、捨てて引く（b §2.15、t5）。
- Crown of Dominion: 開始時に Gold、NumGoldCreated は増えない、B の候補に出ない（b §2.16、t10）。

## 補足（仕様書で未確認・推測だったもの）

1. **Crown of Providence で手札もアーセナルも空**（b §6 の 5）: 質問なし。誘発の層と両者の優先権は出る（cop0.py）。推測どおり。
2. **Tricorn で watery grave が手札に無い**: 質問なし、層と両者の優先権だけ（tri0.py。b §2.15 の t5 の 2 回目と同じ）。
3. **Balance of Justice の起動条件の「相手」**: IsPlayRestricted の `$otherPlayer` は `$player` ではなく `3 - $currentPlayer`（CardDictionary.php:2392）。
   通常は起動する本人が `$currentPlayer` なので同じだが、HasPlayableCard が今のリンクのカードを `IsPlayable(..., "CC")` で見る経路（AI/PlayerMacros.php:565-570）では、
   **ブロックに出た BoJ は持ち主でない側（攻撃側）の自動パスを、持ち主（防御側）が今ターン 2 枚以上引いていれば止める**（コードの読み。実機では未確認。エンジンは `chain_equip_playable` で写した）。
4. **NumCardsDrawn は終了時の引きも数える**（CoreLogic.php:4171、Draw の中で常に +1）。ターンの始めに両者 0（t15 と同じ）。開始時の手札（DRAWTOINTELLECT）は 0 に戻す（GameLogic.php:2115）。
5. BoJ の char の piece 9（ジェム状態）は 2（Talishar の Snapshot `x.char`）。HasPlayableCard の `GetCharacterGemState` で飛ばされない。

## 仕様書の誤り

- 見つかっていない（7 枚とも仕様書の記述どおりに動いた）。
