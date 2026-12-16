# 指示書: 先読みの「中間案」= 試し打ちの司令塔を Rust に移す（道の溜まり + 詰め替え）

作業場所: /home/user/wt/lanepool（git worktree、ブランチ claude/project-thread-mjy8mq、origin/main 8dbd5db + doc 1 コミット）。
このブランチにコミットしてよい（push はしない。PR はこちらで出す）。/home/user/gravy は触らない。日本語でコメント・文書を書く。
リポジトリの CLAUDE.md と DESIGN.md を最初に読むこと（性能最優先、1 手の中で動的確保しない、判断点は Talishar と 1:1、重いテストは #[ignore]/slow）。

## 背景（測定済み）
- 今の先読み lookahead/turn.py（TurnSearcher）: 方策で p≥p_min（既定 0.01、12-16 に 0.03 から）が 2 手以上の判断で、上位 K≤6 手 × N=8 決定化世界
  （determinize、全候補で同じ世界）を、手番の持ち主が替わる（相手が my_turn=1 で最初に判断する）まで両者の方策（温度 1 の抽選）で試し打ち、
  葉は価値ネット（cobs、席で符号）、途中終局は結果、max_steps 200 で打ち切り。q = 世界の平均、選ぶ手 argmax log π + c_q·q（c_q 25）。
- 手元 4 コアのプロファイル: torch.multinomial 38%、ネット 38%、エンジン 11%、Python その他 11%。試し打ちの 1 回の推論は平均 14 行（バッチが痩せる）。
  先読み 1 回 ≈ 313 行・平均深さ 18（p90 37）・候補平均 2.1。エンジン step 2.2 µs/道。obs 5,808 バイト（非零 1.9%）、cobs 1,218。
- _sample を train.model.sample_masked に替えるだけで 18.1 s → 11.3 s（1.6 倍）。

## 作るもの
1. pyenv（PyO3、pyenv/src/lib.rs）に新しいクラス（例 `RolloutPool`）。容量 C 本の道（lane）の枠を持つ。
   - `submit(root_rec: bytes, base_seed: bytes, me: u8, owner: u8, cands: list[int], n_worlds: int, seed: u64) -> root_id`:
     Rust の中で determinize して n_worlds 個の世界を作り、(候補, 世界) の道を待ち行列に入れる（全候補で同じ世界）。
   - `pump(actions_for_last_policy_rows, values_for_last_value_rows)`（形は自由）: 前回渡した行の答えを受け取って道を進め、
     終わった道（ターン終わり → 価値の行を出す、終局 → 結果、max_steps → 価値）を片付け、空いた枠に待ち行列から次の道を詰める（詰め替え）。
     返すもの: 方策が要る行の (道の番号, obs, mask)、価値が要る行の (道の番号, obs, cobs)、終わった根の (root_id, q の配列 per 候補, 必要なら世界ごとの値)。
     obs/mask/cobs は numpy にゼロコピーか 1 回のコピーで渡す（既存 VecEnv の bufs と同じやり方を参考に）。
   - 葉の判定・終局・符号の付け方は turn.py の _rollout と同じ意味にする。step の中のエンジンのコードは変えない（ラッパー側だけ）。
   - 枠の中の道は並列（rayon、既存 VecEnv の n_threads と同じ方式）で進める。1 手の中で動的確保しない（枠は最初に確保）。
2. Python 側（lookahead/ に新しいファイル、例 lookahead/pool.py）: `PoolSearcher`（TurnSearcher と同じ choose(roots) の口）と、
   多数の本局を同時に進める対局ループ（compare.py の play と同じ結果の形）。推論は PyTorch で、方策の行と価値の行をそれぞれ 1 回でまとめて計算。
   抽選は Gumbel-max を推論の後にまとめて（torch、デバイス上で）。乱数は道ごとの種（(root, 候補, 世界, 手の番号) から決まる）にして、
   バッチの並びに依存しないようにする。CPU でも GPU（`--device cuda`）でも動くこと（この機械に GPU は無い。CUDA の行は書くだけでよいが、
   CPU で同じコードの道を通ること）。
3. 本局の進め方: 先読みが要る局は根を submit して待ち、その間ほかの局は進める。先読みが要らない局の方策の推論も、できれば同じ回の推論にまとめる。
4. TurnSearcher の _sample を sample_masked（または同等の速い抽選）に替える小さな改善も入れてよい（別コミット）。

## 確かめ（必須、結果を最後に報告）
- cargo test（engine、pyenv）と python -m pytest -q -m "not slow" が通る。新しいテスト: 小さな根で、同じ種なら pool の q が決定的、
  候補が 1 手しかない根、途中終局、max_steps、詰め替え（C を小さくして多数の根）を確かめる。
- q の一致（統計的）: 同じ根の集合（100 根以上、/tmp/lv/la/rr_main.pkl の roots を使ってよい。rec, base_seed, cands, feat[my_turn]）で、
  TurnSearcher（N=32）と PoolSearcher（N=32）の q の差の平均 ≈ 0、相関が高いこと（乱数の流れが違うので一致はしない）。
- 強さ: Gravy（/mnt/project-files/gravy/results/levia/gravy_vs_levia_best.json）先読み 対 Levia holdout（data/decks_meta/levia_1207.json）方策だけ、
  ckpt /tmp/lv/ck/gravy/gravy-levia0/run/ckpt_034555.pt、30 ラウンド・引き分け 1/3 の規則で、以前の 63.3 ± 3.3%（210 局）と矛盾しないこと
  （例 84〜168 局）。参考スクリプト /tmp/lv/la_levia.py（lookahead.compare.play を使う）。
- 速さ（CPU 4 コア、同じ局数）: 今の TurnSearcher と PoolSearcher の 1 局あたりの秒数、推論 1 回あたりの平均行数、時間の内訳。
  1 回の実行は 2 分以内を目安（長いものは timeout を明示、背景で回して待つ）。この機械は 4 コアしかないので同時に重いものを回さない。
- ファイルは /home/user/wt/lanepool と /tmp/pool_work/ 以外に書かない。有料の機械は使わない。/mnt/project-files は読むだけ。

## 報告（最後のメッセージ、2,000 字以内）
コミットの一覧、変えたファイル、API、テストの結果（コマンドと数字）、q の一致、強さ、速さ（前後）、残っている問題・TODO。

## 並行開発の分担（ユーザー指示「並行で開発速度を重視」）
3 人が別の worktree・別のファイルで同時に作る。下の API をそのまま守る（変えたいときは報告に書き、勝手に変えない）。
- A（Rust）: /home/user/wt/lp_a、ブランチ lp_a。pyenv/src/ に RolloutPool（新ファイル pyenv/src/pool.rs 推奨、lib.rs には登録だけ）+ Rust/pytest のテスト。
- B（Python 探索・対局）: /home/user/wt/lp_b、ブランチ lp_b。lookahead/pool.py（PoolSearcher と対局ループ）+ lookahead/tests/test_pool.py。
  A ができるまでは、同じ API を Python と既存の VecEnv で真似た参照実装 `PyRolloutPool`（lookahead/pool_ref.py）で開発・テストする
  （参照実装は q の一致の確かめにも使うので残す）。
- C（抽選の改善と測る道具）: /home/user/wt/lp_c、ブランチ lp_c。lookahead/turn.py の _sample を速い抽選に（別コミット）、
  測る道具 lookahead/bench_pool.py（searcher を名前で選べる: turn / pool / pool_ref。q の一致、強さ、速さの 3 つ）。今の TurnSearcher で
  抽選の前後の速さと強さ（search 対 plain0、84 局以上）を測って報告。
統合（ブランチのマージ、最後の測定）はこちら（親）でやる。各自 自分のブランチにコミットする。

## 固定する API（gravy_py.RolloutPool）
```
pool = gravy_py.RolloutPool(capacity: int, n_threads: int, seed: int, **kw)   # kw は GravyVecEnv と同じ（max_decisions, max_rounds, life_win）
pool.set_deck_pool(seat, decks, ...)   # GravyVecEnv と同じ引数（state のデッキ参照の解決に要るなら）
rid = pool.submit(rec: bytes, base_seed: bytes, me: int, owner: int, cands: np.ndarray[int64], n_worlds: int, seed: int, max_steps: int) -> int
    # rec, base_seed は lookahead.turn.split_records の形（局ごとの記録 = ep_count u64 + cur_len i32 + 状態）。
    # Rust の中で determinize(viewer=me, 種は seed から世界ごとに決める) で n_worlds 世界、(候補 c, 世界 w) の道を待ち行列へ。
    # 候補が 1 つでも受け付ける（q は 1 つ）。
out = pool.pump(pol_actions: np.ndarray[int64], values: np.ndarray[float32]) -> dict
    # 引数は「前回の pump が返した行」への答え（同じ順、同じ長さ。最初は空配列）。values は価値ネットの生の出力（その局面の手番の席から見た値）。
    # Rust が符号（席 == me なら +、違えば −）を付け、手を進め、葉・終局・max_steps を片付け、空いた枠に待ち行列から詰める。
    # 返す dict:
    #   "pol_obs" u8[P, OBS], "pol_mask" u8[P, A], "pol_key" u64[P]  … 方策が要る行。pol_key は抽選の種
    #        = hash(rid, 世界 w, その道の何回目の判断か)（候補 c は入れない → 同じ世界の道は k 回目の判断で同じ雑音 = 共通乱数）
    #   "val_obs" u8[V, OBS], "val_cobs" u8[V, COBS]                 … 価値が要る行（葉）
    #   "done" list[(rid, q: np.ndarray[float64, K], v: np.ndarray[float32, K*N])]  … 全部の道が終わった根（v は c 主、w 従）
pool.pending() -> int      # 待ち行列 + 枠の中の道の数
```
- 抽選（Python 側、デバイス上）: g = -log(-log(u))、u = 一様乱数を (pol_key, 行動の番号) の整数ハッシュから作る。手 = argmax(logits + g)（非合法は logits がマスク値）。
  ハッシュは lookahead/pool.py の関数 `gumbel_from_keys(keys: LongTensor[P], n_actions) -> Tensor[P, A]` に置く（B が作る。C も使ってよい）。
- 葉の定義は turn.py と同じ: 1 手打った後、手番の持ち主 owner と違う席が my_turn=1 で判断する局面 → 価値。終局 → env の結果を me の側から。
  手の数 ≥ max_steps → 価値。
