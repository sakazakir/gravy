# CLAUDE.md

FaB CC の Gravy Bones 専用の高速ルールエンジン（Rust）と強化学習。設計は [DESIGN.md](DESIGN.md)。日本語で書く。

## よく使うコマンド

```bash
cd engine && cargo test --release -q                 # エンジンのテスト（まずこれ）
cd engine && cargo run --release -q --bin bench      # 速さ（1 手の時間、1 コア）
cd engine && cargo run --release -q --bin replay -- ../traces/*.jsonl   # Talishar の記録と照合
python3 -m pytest -q                                  # Python 側（VecEnv・学習・scripts/vast）のテスト。-m "not slow" で速いものだけ
python3 -m pytest -q tools/talishar/test_record.py tools/talishar/test_policy_fuzz.py   # 記録・fuzz の道具（要 php と /tmp/Talishar、約 2 分。testpaths に入れていない）
# 記録（Talishar で無作為対局。ミラー用の相手のリストで、入れ替えデッキも）
python3 tools/talishar/record.py --games 8 --jobs 2 --decks data/decks/mirror_1207 --out traces_x/
# 方策の fuzz（学習の前に必ず。チェックポイントの手でエンジンと Talishar を並走）
cd engine && cargo build --release -j 2 --bin policy_serve && cd ..
python3 tools/talishar/policy_fuzz.py --ckpt runs/g1/ckpt_000040.pt --games 24 --seed0 7000 --jobs 2 --out /tmp/fuzz/
# デッキ評価・探索（相手は data/decks_meta/mirror_1207.json。探索の途中は train、最終確認・報告の数字は holdout だけ）
python3 -m train.deck_eval runs/g1/ckpt_000040.pt --cands a.json b.json --opps-meta data/decks_meta/mirror_1207.json --opps-split holdout --pairs --out /tmp/ev
python3 -m train.deck_search runs/g1/ckpt_000040.pt --out runs/search1
python3 -m train.run --env gravy --out runs/g1 --opps-meta data/decks_meta/mirror_1207.json --head shared   # 学習（相手は train の側）
# Vast の予行の見積もり（--dry-run を外すと課金。ユーザーの「進めて」の後だけ）
python3 -m scripts.vast.launch --max-hours 0.75 --budget 0.5 --cmd-file scripts/vast/dryrun_job.sh --dry-run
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
- 人間のログ・リスト・ユーザーの意見は学習に入れない（相手のリストとして人間のリストをそのまま使うのは可）。相手のリストはミラー用
  （`data/decks/mirror_1207/`）を使い、holdout の側は最終確認だけに使う（学習・探索の途中で見ない）。
- 行動数・観測の次元・デッキの規則の数を Python に書かない（エンジンから取る: `gravy_py.action_table()`・`gravy_deck_rules()`・`gravy_card_table()`）。
  デッキの合法性の正は pyenv の `parse_side`。
- GPU やクラウドの有料マシンは、見積もりを出してユーザーが「進めて」と言うまで使わない。
- Talishar（GPL-3.0）のコードは呼び出すだけで、このリポジトリに写さない。カードの挙動は読んで自分の言葉とコードで書く。
