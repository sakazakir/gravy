# rules_cards_v11 の誤り・補足（担当 K2）

対象: K2 のカード（色違い 6 種、Restless Bones、Fiddler's Green、Sea Legs、Eye of Ophidia）。Talishar b34ad12b。
「実機」は `record.py` の記録（seed 42000〜）か、局面を作った並走（`lock2.py` と下の mod。エンジンと Talishar を 1 手ずつ並べて状態・合法手を比べた）で確かめたもの。
局面の mod は K2 のスクラッチ（`/tmp/agentK2/mods/`、揮発）: `eye.py`（両者の手札に Eye と Saltwater/Chart、デッキ 0〜3 枚か 40 枚）、`eye0.py`（デッキ 0 枚で Eye をピッチ）、
`eyedeck.py`（デッキの上の Eye を Saltwater Swell がピッチ）、`grave.py`（手札・デッキの上・アーセナルに Fiddler's Green・Sea Legs・Back Alley 赤黄・Jittery 赤黄・Restless）。

## 推測だった点の確認（rules_cards_v11_a.md 5 章の 2、TALISHAR_PROTOCOL.md §3.8）

1. **Eye of Ophidia、デッキ 1 枚**: 1 枚だけ取り除いて **OPT を聞く**（選択肢 1 つでも自動にしない。合法手は `top:[X]` と `bottom:[X]` の 2 通り）。実機: mod `eye.py` の並走で 9 回、Talishar の合法手も 2 通りで一致。
   TALISHAR_PROTOCOL.md §3.8 の「見たカードが 1 枚のときも聞くかは未確認: 推測では聞く」は**聞く**で確定。
2. **Eye of Ophidia、デッキ 0 枚**: `DECKTOPXREMOVE` が空 → FINDINDICES が PASS を返し、OPT は**飛ぶ**（プロンプトもログも無い）。実機: mod `eye0.py`（p1 のデッキ 0 で Eye をピッチ → 誘発の層を両者パス → そのまま次の判断点、以後 60 手一致）。
3. **Saltwater Swell / Chart がデッキの上の Eye をピッチ**: `Pitch`（CoreLogic.php:4768-4777）→ `PitchAbility`（:4047-4056）を通るので**誘発する**（持ち主はピッチした本人）。実機: mod `eyedeck.py`（Saltwater Swell 赤 → 上の Eye がピッチ置き場へ → 層 TRIGGER → OPT、一致）。
4. **相手の手番に Eye をピッチ**: このプールでは起きない。相手の手番に払うコストが無い（防御リアクションの Blood in the Water・Sink Below はコスト 0、インスタントの起動もコスト 0）。
5. Fiddler's Green の「アーセナルの破壊・デッキから墓地」の経路（5 章の 11）: デッキの上の破壊（Jittery 赤黄・Restless の `MYDECK-0`）で誘発することを mod `grave.py` の並走で確認（20 局、回復 47 回すべて一致）。アーセナルの破壊（Conqueror）はコードの読み（同じ AddGraveyard を通る）。
6. Sea Legs の「Gravy の能力・Anka・Loan Shark の捨て」（5 章の 10）: 手札から捨てる経路は Portside・Golden Tipple・Restless / Jittery の捨てで誘発することを記録と mod `grave.py` の並走で確認（Goldkiss Rum が一致）。Gravy の能力・Anka・Loan Shark の捨ては同じ DISCARDCARD "HAND"・ADDDISCARD HAND（コードの読み。エンジンは同じ `discard_from_hand` を通る）。

## 補足（仕様書に無い挙動）

- **Sea Legs と Anka の誘発が同時に出ると ORDERTRIGGERS**（同じプレイヤーの別 ID の誘発。v1 0.2 と同じ規則）。記録 g42115 #72-73: p1 の Anka（Instant）の効果がある間に、
  p2 が Golden Tipple で Sea Legs（黄）を捨てる → Sea Legs の誘発、続けて Tipple の引きで Anka の誘発 → ORDERTRIGGERS `sea_legs_yellow|2;TRIGGER;…,anka_drag_under_yellow|2;TRIGGER;…`。
  エンジンは既存の ORDERTRIGGERS の処理でそのまま一致した（ただし Snapshot の `option_cards` を出すときに、選択肢のカード ID（42）を手札の添字として読んで範囲外で落ちていた。
  v1 の誘発のカード ID は 24 未満だったので出なかった。snapshot.rs で直した）。
- **OPT の答えの形**: `$turn[2]` は見た順のカンマ区切り（`a,b`。セミコロンは付かない）。パスは「見た順のまま全部上」（NetworkingLibraries.php:1762-1778）。ログは枚数だけ（「has put 2 cards on top of their deck.」）。
- **Fiddler's Green と「対象の無いブロック（MISSINGTARGET）」**（推測・コードの読み）: Fiddler's Green は防御側の墓地に入り、さらに ResolveCard の GOESWHERE で手番側の墓地にもう 1 枚入る（v1 の既知の挙動）。
  後者は `ResolveGoesWhere` が `$destPlayer = $player`・`$cardController = $player` で AddGraveyard を呼ぶので、手番側にも Fiddler's Green の誘発が出る（CoreLogic.php:4706-4723、CardSetters.php:851-854）。エンジンも両方で誘発する。記録では未確認（自動処理の上限で止まった B でしか起きない）。
- **ライフは 40 を超える**（GainHealth に上限なし）。selfplay の不変量「life ≤ 40」は v1.1 では成り立たない（上限の目安を 99 にした）。

## 誤り

- 見つからなかった（K2 のカードについて、仕様書の記述はすべて実機と一致した）。
