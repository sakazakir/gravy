# gravy

Flesh and Blood の Classic Constructed、Gravy Bones, Shipwrecked Looter 専用の高速ルールエンジン（Rust）と強化学習。

- 設計: [DESIGN.md](DESIGN.md)
- 作業の決まり: [CLAUDE.md](CLAUDE.md)
- ルールの正は [Talishar](https://github.com/Talishar/Talishar)（版は `tools/talishar/TALISHAR_COMMIT`）。

## 中身

- `engine/` — ルールエンジン（Rust、固定長の状態、Talishar と判断点 1:1）。照合の `replay`、速さの `bench`。
- `pyenv/` — N 局を Rust のスレッドで進める VecEnv（PyO3 の `gravy_py`）。行動表・カード表・デッキの検査もここから出す。
- `train/` — PPO の自己対戦、デッキ評価（`deck_eval`）・探索（`deck_search`）、対局を読む道具（`show_game`・`play_stats`）。
- `tools/talishar/` — Talishar を headless で動かす記録・方策の fuzz・人間のリストの取り込み。
- `data/` — プール（59 枚）、カード表、デッキ（相手用のミラーのリスト `decks/mirror_1207/` とその重み・train/holdout）。
- `scripts/vast/` — Vast.ai の起動・退避・予行（有料なので見積もりの後だけ）。

よく使うコマンドは [CLAUDE.md](CLAUDE.md)。
