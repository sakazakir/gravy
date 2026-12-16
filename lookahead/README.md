# lookahead: 今のターンの終わりまでの先読み

探索する席が迷った局面（確率 3% 以上の手が 2 つ以上）で、方策の上位 6 手を、相手の見えない札と自分のデッキの知らない順を
`determinize` で引き直した 8 個の世界（全部の手で同じ世界）で試し打ちし、ターンの持ち主が変わるまで両席を方策で打って、
葉の価値ネット（途中の終局は結果）の平均 q で `argmax log π + c_q·q` を選ぶ。本当の隠れ札・本当の局の乱数は使わない。

```bash
python3 -m lookahead.compare CKPT --a search --b plain0 --pairs 32 --seed 1 --out /tmp/la/s1.json   # 64 局、4 コアで約 6〜7 分
```

測り方は train/ladder.py と同じ（holdout の人間リスト、同じ配牌で席を入れ替えて 2 局、50 ラウンド + ライフ勝ち）。

結果（12-15、gravy-lrlow2 it63947、CPU 4 コア）:

| 腕 | 相手 | 局 | 先読み側の得点 |
|---|---|---|---|
| search c_q 6 | 温度 0 | 256 | 57.4% ± 2.5% |
| search c_q 6 | 温度 1 | 256 | 57.0% ± 2.6% |
| search c_q 25（既定） | 温度 0 | 128 | 67.6% ± 3.7% |
| 温度 0 | 温度 1 | 256 | 51.2% ± 2.8% |

1 局あたり約 120 回探索、1 回 45〜52 ms（4 コア、10〜数十の根をまとめた場合）、手が変わるのは c_q 6 で 2%、25 で 6%。

## 道の溜まり（pool.py、12-16）

試し打ちの道を Rust の `gravy_py.RolloutPool`（pyenv/src/pool.rs）が持ち、終わった道の枠にすぐ次の道を詰める（詰め替え）。
推論は Python（PyTorch）で、本局と試し打ちの方策の行を 1 回にまとめる。抽選は Gumbel-max で、雑音は (根の種, 世界, 何回目の判断) と
行動の番号のハッシュ（バッチの並びに依らない）。Python の参照実装 `pool_ref.PyRolloutPool` と同じ種なら同じ q になる（テストで確認）。
設計は docs/lookahead_pool_brief.md。

```bash
# Gravy（先読み）対 Levia holdout（方策だけ）。--loop async = 根を待つ間ほかの局を進める対局ループ
python3 -m lookahead.bench_pool play --searcher pool --loop async --reps 4 --seed 2 --capacity 2048 --threads 2 --torch-threads 2
python3 -m lookahead.bench_pool play --searcher turn --reps 4 --seed 2 --threads 2 --torch-threads 2   # 今までの TurnSearcher
```

結果（12-16、gravy-levia0 ckpt_034555、CPU 4 コア、Gravy 席 0、84 局 × 種 2 と 3）:

| 探索器 | 局 | Gravy の得点 | 1 局の秒 | 推論 1 回の行 |
|---|---|---|---|---|
| turn（TurnSearcher、同期） | 168 | 56.0% | 1.93 / 2.16 | 28 |
| pool（Rust の溜まり、非同期） | 168 | 59.5% | 1.10 / 1.31 | 279〜404 |

CPU では時間の約 8 割がネット（2 スレッド）なので 1.7 倍止まり。エンジンの時間は 34〜38 秒 → 5.5〜6.8 秒。GPU ではネットが軽くなるので差が開く見込み（推測、未測定）。
