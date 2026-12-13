# NOTES_I1（担当 I1: Vast.ai の起動スクリプト。起動はしない）

## 2026-12-13 進み具合
- scripts/vast/ に api.py（Vast の薄いクライアント）、state.py（pods.json・悪いマシンの記録。iar-simu と同じファイル・形）、
  sync.py（台の中で out/ と ckpt を HF へ）、pod.sh（台の中の本体）、launch.py、ctl.py（ls/status/logs/fetch/down/check）、
  hfread.py（手元から HF を読む）、dryrun_job.sh（予行）、test_vast.py（19 件、API を呼ばない）。
- 決めたこと:
  - gravy リポジトリは **公開**（GitHub API の visibility=public、鍵なしで 200）。台は鍵なしで clone。private 化に備え --github-token-env（git の extraheader で渡す。URL・ログに出さない）。
  - 結果は iar-simu と同じ HF の非公開データセット sakazaki-r/iar-out/<vast-番号>/、ckpt は sakazaki-r/iar-ckpt/gravy/<run>/（どちらも存在・private を確認。HF_TOKEN は write）。
    status.json・DONE の形を iar-simu と同じにしたので、iar-simu の `check` も gravy の台を安全網として見られる（推測: 動作は iar-simu の check のコードを読んだだけで、実際には未確認）。
  - pods.json には project="gravy"、kind="gravy" で記録。
  - 上限: MAX_SEC = min(max_hours, budget/料金)×3600 − 取得 600 秒 − 最後の見張り 120 秒。予行は --max-hours 0.75 --budget 0.5。
- 無料の検索（2026-12-13、verified・信頼度≥0.98・CUDA≥12.8・ディスク 40GB 込み）: /tmp/agentI1/offers_20261213.json
  4090 vCPU≥16: 52 件、最安 $0.348/h、中央値 $0.535/h。vCPU≥64: 13 件、最安 $0.389/h。
  5090 vCPU≥16: 52 件、最安 $0.501/h、中央値 $0.815/h。3090 vCPU≥16: 最安 $0.183/h。

## 2026-12-13 追記（完了）
- 追加: --cmd-file（手元の台本を台本ごと送る。予行はコミットに無くても走る）、--sort vcpu（1 ドルあたりの vCPU 最大）、
  pod.sh の終わり方のテスト（curl を差し替えて手元で走らせる: 成功・エラー・時間なし・準備の締め切り）、curl の無い台の自己削除（python）。
- 確認: `python3 -m pytest -q scripts/vast/test_vast.py` 22 passed（約 1 秒）。
  実 API の無料の読み取り: `launch --dry-run`（出品 29 件、最安 4090 $0.3844/h 16 vCPU、--sort vcpu で 64 vCPU $0.4098/h）、`ctl ls`（残り 0 台）、`ctl check`（gravy の記録なし）。
  dry-run の出力に秘密の値が含まれないことを機械的に確認。
- 未確認（実機が要る）: イメージの取得時間、apt・rustup・cargo build の秒数、nproc と cpu_cores_effective の関係、runtime イメージに curl/git があるか、
  HF への ckpt の上げの速さ、iar-simu の check が gravy の台を正しく扱うか。予行 1 回で全部分かる。
- 残り TODO: --resume-from（HF の最新 ckpt を次の台に置いて続ける）、train/bench.py mlp の --device（今は予行の台本の中で GPU 版を書いた）、
  pytest.ini の testpaths に scripts/vast を足す（担当外のファイル）。
