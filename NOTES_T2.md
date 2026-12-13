# NOTES_T2（policy fuzz）

## 2026-12-13
- 作ったもの: `engine/src/bin/policy_serve.rs`（serve.rs を手本にした別バイナリ。観測・版・check コマンド）、
  `tools/talishar/policy_fuzz.py`、`tools/talishar/test_policy_fuzz.py`（7 件、約 55 秒、全部通過）。
- チェックポイント `ckpt_cpu_v1/ckpt_000080.pt`: obs_version 1、obs_dim 1454（エンジンと一致）、n_actions 496（エンジンは 528。
  A_EFFECT 496..527 が後から足された。前方互換なので、その番号が合法な判断点だけ一様に選ぶ = uniform_fallback として数える）。
- 1 局約 16〜30 秒（2 並列・共有機）。96 局（seed 7000..7095）を 24 局 ×4 でバックグラウンド実行中 → /tmp/agentT2/fuzz96/。
- 無作為の記録の集計（比較用）: /tmp/agentT2/random_stats_traces2.json（traces2 の 96 局）。
