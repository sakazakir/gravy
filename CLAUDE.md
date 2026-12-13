# CLAUDE.md

FaB CC の Gravy Bones 専用の高速ルールエンジン（Rust）と強化学習。設計は [DESIGN.md](DESIGN.md)。日本語で書く。

## よく使うコマンド

```bash
cd engine && cargo test --release -q                 # エンジンのテスト（まずこれ）
cd engine && cargo run --release -q --bin bench      # 速さ（1 手の時間、1 コア）
cd engine && cargo run --release -q --bin replay -- ../traces/*.jsonl   # Talishar の記録と照合
python3 tools/talishar/record.py --games 8 --out traces/   # Talishar で無作為対局を記録（要 /tmp/Talishar と php）
python3 -m pytest -q                                  # Python 側（VecEnv・学習）のテスト
```

- Talishar は `git clone https://github.com/Talishar/Talishar /tmp/Talishar` の後、`tools/talishar/TALISHAR_COMMIT` の版に合わせる。
- 1 回の実行は 2 分以内を目安にする。長いものは対象を減らすかバックグラウンド。

## 守ること

- ルールの正は Talishar。違いはすべてこちらのバグで、「Talishar 側の誤り」として残さない。回避策で隠さない（TODO か `docs/KNOWN_DIFF.md` に残す）。
- 性能が最優先: 状態は固定長でヒープなし、効果は直書き、1 手の中で動的確保をしない。エンジンを触る PR は `bench` の前後の数値を本文に 1 行。
- 判断点は Talishar と 1:1。近道（自動で進める）はラッパー側に置き、エンジン本体に入れない。
- 変更はブランチから PR。PR 本文に「確認に使ったコマンドと結果」を 1 行（「通った」だけにしない）。
- PR を出したら別のサブエージェント（model: opus）に差分をレビューさせる。見る点は Talishar との一致・テストを弱めていないか・学習を壊さないか。ドキュメントだけの PR は省略可。
- 重いテスト（大量の対局、長い学習）は `#[ignore]`（Rust）か `@pytest.mark.slow`（Python）にする。
- 人間のログ・リスト・ユーザーの意見は学習に入れない（相手のリストとして人間のリストをそのまま使うのは可）。
- GPU やクラウドの有料マシンは、見積もりを出してユーザーが「進めて」と言うまで使わない。
- Talishar（GPL-3.0）のコードは呼び出すだけで、このリポジトリに写さない。カードの挙動は読んで自分の言葉とコードで書く。
