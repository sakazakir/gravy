# rules_cards_v11_errata_k1.md — 担当 K1 が実装で見つけた仕様書（docs/rules_cards_v11_a.md）の誤り・補足

対象: Last Ditch Effort、Loot the Hold、Loot the Arsenal、Sink Below、Skeletal Puppetry、Cheating Scoundrel、MAYCHOOSEHAND、CHOOSETRIGGERS。
確かめ方: K1 の記録（`rec.py --swap-from` の 6 枚・3 枚、Talishar b34ad12b）をエンジンで再生、`lock2.py`（作った局面でエンジン主導）。

## 誤り

1. **5 章 9.（Skeletal Puppetry の「資源が足りないときのパスは legal から除かれる」）は誤り**。
   `tools/talishar/legal.php` の `LegalInputs` は `pass` を行き止まりの判定にかけない（`$x["n"]["t"] == "pass" || LegalLeadsAlive(...)`）。
   代替コストの MAYCHOOSEMULTIZONE の `pass` は、払えなくても常に合法手に入る（エンジンも同じにした）。払えないときに pass を選ぶと P で行き止まりになる（Talishar の記録でも同じ）。

## 補足（実装で確かめたこと）

1. **ヒット時の効果の誘発の並び**: Avast Ye!・Gold-Baited Hook・Loot the Hold・Loot the Arsenal は同じ一覧（`CardLogic.php:1549-1561`、
   `NetworkingLibraries.php:2044-2050` の今ターンの効果を後ろから見るループ）で積まれる。エンジンは 4 種を今ターンの効果の並びのまま後ろから積む
   （以前の `cc_hit_seq` は Avast/Hook の 2 種しか表せなかった）。記録で ORDERTRIGGERS（Loot ×2、Loot と Avast）が一致。
2. **Loot the Arsenal の CHOOSEMULTIZONE**（`THEIRARS`、選択肢 1 つ）は ProcessMacros の自動選択で進む。自動の行動 1 回として 10 回の上限（`unsettled`）に数えるので、
   エンジンもプロンプト（ゾーン `Z_THEIRARS`）を作って自動で選ばせる（省くと回数がずれうる）。
3. **CHOOSETRIGGERS**（`CardLogic.php:488-507`、`GameLogic.php:3555-3610`）: 両者に PRETRIGGER があるとき手番に聞く。"Mine" → 防御側から積む（手番の誘発が先に解決）。
   K1 の記録で 6 回（Mine 2、Theirs 4）、lock2 で 15 回出て、すべて一致。出た組み合わせは wager の勝敗（攻撃側）＋攻撃で倒れた防御側の watery grave の Ally の誘発。
4. **wager の印 `cheating_scoundrel_red`**（パラメータなし）は `CombatEffectActive` が偽（パラメータ "-"）なので、`AddCurrentTurnEffect` でそのまま currentTurnEffects に入り、
   リンクの終わりの CleanUpCombatEffects では消えず、ResolveWagers で消える（`Keywords.php:471-520`）。
5. **攻撃側の手札 0 で wager に負けたとき**（5 章 4. の推測）: lock2 で作った局面（Scoundrel → Golden Tipple を 6 点で防御、攻撃側の手札 0）で YESNO は出ず、防御側に Gold。
   Talishar と状態が一致した（-WAGER が消えたかは lock2 の比較項目に無いので未確認。コードの読みでは条件式の評価順で消える）。
6. **WINWAGER の後の ProcessWager の再入**: YES → パス／NO の後の `WINWAGER`（防御側）は `ProcessWager` をもう一度呼ぶ。-WAGER を 2 つ持つ（Scoundrel を 2 枚）と、
   2 回目でも負けの置き換えの質問が出る（コードの読み。エンジンも同じ再入にした。記録では未出現）。
7. **Last Ditch Effort**: s4 のとおり（+4 と go again、効果はリンクの解決で消える）。単体テストで確認。lock2 の作った局面（`mod_lde.py`: デッキ 0 で LDE → 8 点、リンクの後 AP 1）でも Talishar と一致した。
8. **Sink Below**: 選んだカードを底へ置いた後の DRAW は `mainPhase` が既定の真（`GameLogic.php:652-660`）なので Anka の効果を持つ側なら誘発する（エンジンの `draw(p, true)`）。
