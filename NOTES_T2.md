# NOTES_T2（policy fuzz）

## 2026-12-13
- 作ったもの: `engine/src/bin/policy_serve.rs`（serve.rs を手本にした別バイナリ。観測・版・check コマンド）、
  `tools/talishar/policy_fuzz.py`、`tools/talishar/test_policy_fuzz.py`（7 件、約 55 秒、全部通過）。
- チェックポイント `ckpt_cpu_v1/ckpt_000080.pt`: obs_version 1、obs_dim 1454（エンジンと一致）、n_actions 496（エンジンは 528。
  A_EFFECT 496..527 が後から足された。前方互換なので、その番号が合法な判断点だけ一様に選ぶ = uniform_fallback として数える）。
- 1 局約 16〜30 秒（2 並列・共有機）。96 局（seed 7000..7095）を 24 局 ×4 でバックグラウンド実行中 → /tmp/agentT2/fuzz96/。
- 無作為の記録の集計（比較用）: /tmp/agentT2/random_stats_traces2.json（traces2 の 96 局）。

## 96 局の結果（ckpt_000080、temp 1.0、seed 7000..7095、--jobs 2）
- 96/96 局が最後まで一致（終局 95、打ち切り 1 = g7040、4000 手。471 ターン、両者のデッキ切れでパスが続く）。
  一致した判断点 68,965（方策が選んだ 57,225）。ずれ 0。Talishar のシャッフルに合わせた回数 463。uniform_fallback 0。
- 所要: 1 局 9〜99 秒（共有機、負荷 8 前後）。96 局で約 33 分。
- 筋の比較（方策 / 無作為 traces2 96 局）: 1 ターンの行動数 4.05 / 3.46、墓地からのプレイ 17.3 / 13.6 局あたり、
  ブロック（手札）10.6 / 6.1、アイテム起動 8.5 / 4.8、Gold ≥1 の判断点 16.1% / 9.5%、Gold 3 枚に達した局 6 / 16（4 枚は 0 / 3）、
  Ally の最大数 2〜6（中央 4）/ 2〜9（中央 5）、平均ターン 32.8 / 40.9。
  方策で薄い所: `no`（0 / 1.4）、choose:mygrave（0.1 / 2.8）、choose:theirgrave（1.3 / 2.8）、order（0 / 0.1）、choose:effect（≈0 / 0.3）。
- 保存: /mnt/project-files/gravy/fuzz_v1/（policy_fuzz96_ckpt80.tar.gz、summary、無作為の集計）。

## 追加の 48 局（同じチェックポイント）
- --epsilon 0.1（seed 8000..8023）: 24/24 一致（終局 24）、判断点 17,948（方策 14,770、うち無作為 1,474）。
- --greedy（seed 9000..9023）: 24/24 一致（終局 23、打ち切り 1 = g9012）、判断点 24,265。平均 63.5 ターンと長く、
  Gold 6 枚・Ally 8 体に達した局がある。保存: /mnt/project-files/gravy/fuzz_v1/policy_fuzz_eps_greedy_ckpt80.tar.gz。
- 合計 144 局・111,178 判断点でずれ 0。
