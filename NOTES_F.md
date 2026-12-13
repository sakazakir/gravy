# NOTES_F（担当 F: PR #1 の第三者レビューの指摘を直す）

作業ツリー `/home/user/wt/pr1fix`、ブランチ `wt-pr1fix`、出発点 022a43e。スクラッチ `/tmp/agentF/`。

## 進み具合（2026-12-13）

1. 軽微4: claude/v11 の 9b21aee を同じ文面で取り込み（`git apply --3way` で衝突なし）。`pyenv/src/gravy_adapter.rs` の
   `SideConfig { … }` に `..Default::default()` を 1 か所（v11 と同じ。担当外のファイルだが無いとビルドが壊れる）。
2. 重大1: `legal.rs` has_playable の連鎖上の装備を `char_flat_is_one(p, k+14)` で判定。Talishar の runner に eval を足した写し
   （`/tmp/agentF/rt/runner.php`、リポジトリには入れない）で生のキャラクター配列を出力して piece の値を確認:
   Gravy `[…,'999'(uses),…,'1'(active),'-',';;1','UP','0',tapped,'Hero']`、Crown uses 1・active 2、DT/Compass uses 999・active 1、
   Hook は起動後も status 2・uses 1・tapped 1。seed 807（675 手で終局）・811（1377 手で終局）が最後まで一致。
3. 重大2: MISSINGTARGET の Fearless は `ab_idx[防御側] != 1` なら消える。runner で CS_AbilityIndex を "-",0,1,2,3 にして
   IsActivated を確認（1 だけ偽）。プールの全カードで HAND/ARS から IsActivated が真になるのは Fearless だけ（装備・ヒーローは別経路）。
   seed 801 が 1256 手で終局まで一致。
4. 重大3: Config で Ally 16 枚以上のデッキ・16 体以上のシナリオをエラー。`Zone.over`・`Player.ally_over`・`Game::overflowed`。
   selfplay に行動番号の重なりと溢れの不変量。
5. 軽微2: replay は `shuffled` の行の次だけデッキ順を上書き。162/162 一致のまま。
6. 軽微3: serve に `{"x": state}` → `xdiff`（`snapshot::diff_x`、replay も同じ関数）と `overflow`。lockstep に `--policy aggro`・`--mod`・
   厳しい照合・`engine_limit` の停止。mods は `engine/tools/lockstep_mods/`。
7. 軽微5: Talishar は「デッキの上を破壊」をカードの裏で出す（BuildPlayerInputPopup.php:690-693,1048-1050）→ エンジンのマスクの漏れ。
   TODO.md に根拠と直し方。tests/obs.rs にマスクの比較を足し、この判断点だけ数を分けて飛ばす（飛ばさないと落ちることを確認）。
8. 軽微7・1: A_ORDER の文書と debug_assert、`N_CARDS <= 32` の静的検査。軽微6 は TODO.md に「v1.1 で修正済み」。
9. 未確認の疑い 1: selfplay 3000 局で両者の PRETRIGGER が同時にある回数 0（一時的な計測、コードは戻した）。3: 数え方はコードで同じ形。

## 計測

- `cargo test --release`: 53 件（fixes 21・obs 5・rules 27）通過、ignored 2。
- replay: traces 66/66（45,662 手）、traces2 96/96（71,196 手）。
- selfplay 1000: OK（1,052,306 手）。selfplay 3000 も OK。
- bench（負荷 12〜19 の中で交互に 3 回、参考値）: step_auto 1445/1121/1509 ns（base）vs 1301/1059/1901 ns（新）。Game 2200 → 2216 バイト。
- lockstep（厳しい照合込み）。レビューの 66 局の条件をやり直し（seed はレビューに書かれていないので推測で選んだ: 701-720 aggro・
  721-732 many（aggro）・801-812 defend・901-910 deckout（aggro）・921-930 lowlife（aggro）・941-942 wg（aggro））:
  66 局 53,463 手で Talishar との不一致 0。停止は end 61、max_steps 4（deckout 3・many 1、山札切れで進まない局）、engine_limit 1（seed 725、
  場の Ally 16 体で行動番号が重なる = 重大3 の既知の上限で止めたもの）。
  新しい seed 26 局 25,134 手（1801-1810 defend・1721-1728 many・1901-1903 deckout・1921-1923 lowlife・1701-1702 aggro）: 不一致 0
  （end 24、max_steps 2）。
- bench（負荷 3 前後で交互に 4 回。値が 2 つの山に分かれる）: legal+step base 324/413/407/322 ns・新 326/320/404/401 ns、
  step_auto base 475/613/607/476 ns・新 579/476/479/606 ns。最小値どうしで base 322/475、新 320/476（差は誤差の範囲）。
