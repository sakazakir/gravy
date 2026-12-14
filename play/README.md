# play — Gravy ミラーで AI と対戦する

人（席 0）と学習済みの方策（席 1）が 1 局ずつ打つ、ブラウザの画面とサーバー。標準ライブラリの HTTP と 1 枚の HTML だけ。

```bash
python3 pyenv/build.py                                    # gravy_py を作る（初回）
python3 -m play --ckpt runs/x/ckpt_037000.pt              # http://localhost:7860/
PLAY_KEY=<16 文字以上> python3 -m play --ckpt ...          # 鍵あり（最初に ?k=<鍵> で開く）
python3 -m pytest -q play                                 # テスト（AI は無作為、数秒）
python3 -m scripts.hf_space.deploy --user sakazaki-r --ckpt <.pt> --label "<名前>"   # Hugging Face の Space（gravy-play）へ
```

- 判断点はエンジンと同じ（= Talishar と 1:1）。合法手が 1 つの判断点は VecEnv が自動で進める。画面は合法手をボタンで並べる。
- **AI に渡すのはエンジンの観測とマスクだけ**（`play/game.py` の `Game._ai_pick`）。先読みなし。既定は確率どおりに選ぶ
  （学習・強さの測定と同じ）。新しい対局ごとに「最大確率」も選べる。
- 打ち切りなし（Talishar と同じ。学習の 30 ラウンドの上限は使わない）。
- 人に見せるのは公開情報と自分の札だけ。相手の手札・山札は枚数だけ、裏向きのアーセナルは「裏向き 1 枚」。AI の手の記録も、
  裏向きの札（アーセナルに置いた札・山札の下へ入れた札・手札や山札から選んだ札）は名前を伏せる。
- 「1 手戻す」は人の直前の手の前へ戻す（間の AI の手も消える）。戦績は「戻さなかった局」を分けて数える。
- デッキ: `play/decks/`（推奨リスト）と `data/decks/mirror_1207/`（人間のミラーのリスト）。先攻はランダム・あなた・AI から選ぶ。
- 残すのは結果（勝ち負け・先攻・デッキ・戻した回数）だけ（`--results` の JSONL）。**対局の記録は学習に入れない**。
- 既知の差: 相手の裏向きの追放（もしあれば）は見えてしまう。相手のアーセナルが表向きかどうかは、人の番の観測から取る。
