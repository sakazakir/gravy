# play — Gravy ミラーで AI と対戦する

人（席 0）と学習済みの方策（席 1）が 1 局ずつ打つ、ブラウザの画面とサーバー。標準ライブラリの HTTP だけ。
対局の画面は Talishar の画面（Talishar-FE）。`--fe-dist` が無いとき（と `/?simple=1`）は合法手をボタンで並べる簡易画面。

```bash
python3 pyenv/build.py                                    # gravy_py を作る（初回）
python3 -m play --ckpt runs/x/ckpt_037000.pt --fe-dist ../iar-simu/play/talishar_fe/dist   # http://localhost:7860/
PLAY_KEY=<16 文字以上> python3 -m play --ckpt ...          # 鍵あり（最初に ?k=<鍵> で開く）
# 鍵なし: PLAY_KEY を渡さない（Space は deploy の --no-key）。URL を知っていれば誰でも遊べる。同時の対局は GRAVY_MAX_GAMES（既定 40）まで
python3 -m pytest -q play                                 # テスト（AI は無作為、数秒）
python3 -m scripts.hf_space.deploy --user sakazaki-r --ckpt <.pt> --label "<名前>" --fe ../iar-simu/play/talishar_fe   # Space（gravy-play）へ
```

- 判断点はエンジンと同じ（= Talishar と 1:1）。合法手が 1 つの判断点は VecEnv が自動で進める。画面は合法手をボタンで並べる。
- **AI に渡すのはエンジンの観測とマスクだけ**（`play/game.py` の `Game._ai_pick`）。`--lookahead`（Space では deploy の `--lookahead`）なら迷った局面で今のターンの終わりまで先読みする（`lookahead/picker.py`）。先読みは本当の局面を受け取るが、人の手札・デッキの順・裏向きの札は `determinize` で引き直した世界でしか打たない（引き直しの元は人が選んだ公開のリストの残り）。既定は確率どおりに選ぶ
  （学習・強さの測定と同じ）。新しい対局ごとに「最大確率」も選べる。
- 打ち切りなし（Talishar と同じ。学習の 30 ラウンドの上限は使わない）。
- 人に見せるのは公開情報と自分の札だけ。相手の手札・山札は枚数だけ、裏向きのアーセナルは「裏向き 1 枚」。AI の手の記録も、
  裏向きの札（アーセナルに置いた札・山札の下へ入れた札・手札や山札から選んだ札）は名前を伏せる。
- 「1 手戻す」は人の直前の手の前へ戻す（間の AI の手も消える）。山札の順は状態に入っているので、戻すと引いた札や AI の応じ方を
  見てからやり直せてしまう。強さを測るときは「戻さなかった局」の数字を見る（戦績で分けて数える）。
- 相手の AI: 既定の AI のほかに、古いチェックポイントを 1 つ選べる（`--ckpt-old`、Space は deploy の `--ckpt-old`。先読みなし）。「AI の手」と「局面の評価」はどちらの相手でも最新の重みで出す。
- Gravy 対 Levia: `--ckpt-hero levia_shadowborn_abomination=<重み>`（Space は deploy の `--ckpt-hero` と `--label-hero`）で、
  どちらかのデッキが Levia の対局はその重み（Gravy 対 Levia の学習の重み。両方の席を学習しているので人はどちらのヒーローでもよい）が打つ。
  「AI の手」「局面の評価」・観戦も同じ重み。「相手」の古い重みはミラー用なので、この対局では使わない。デッキは
  `play/decks/gravy_vs_levia_best.json`（Gravy の最良リスト）と `play/decks/levia_l37.json`（Levia の人間のリスト l37）。
  Levia の武器（Hexagore）は画面の武器の枠に出す。
- デッキ: `play/decks/`（推奨リスト）と `data/decks/mirror_1207/`（人間のミラーのリスト）。先攻はランダム・あなた・AI から選ぶ。
- 残すのは結果（勝ち負け・先攻・デッキ・戻した回数）だけ（`--results` の JSONL）。**対局の記録は学習に入れない**。
- 裏向きの山札の一番上を選ぶ手は名前を伏せる（エンジンの正規化入力は照合用に本当の名前を入れるため）。
- 既知の差: 相手の裏向きの追放（もしあれば）は見えてしまう。終局の画面は最後の手の直前の局面（VecEnv が終局で次の局を始めるため）。相手のアーセナルが表向きかどうかは、人の番の観測から取る。

- 観戦（AI どうし、`play/spectate.py`）: 「観戦（AI どうし）」で、下 = 最新の AI（「あなた」のデッキ、先攻の「あなた」= 下）、
  上 = 「相手」で選んだ AI（「AI」のデッキ）の 1 局を Talishar の画面で見る。サーバーの 1 本のスレッドが一定の間隔で進める
  （一時停止・1 手進める・速さ 4 段。画面が 2 分読まれなければ止まる）。両者の手札・アーセナルを表向きで見せる。
  AI に渡すのは手番の席の観測とマスクだけ。「下の AI の見込み」は価値ネットに本物の局面（cobs）を渡した値。戦績には入れない。

## Talishar の画面（play/talishar.py）

- Talishar-FE（GPL-3.0）のビルドは**このリポジトリに入れない**（CLAUDE.md）。sakazakir/iar-simu の `play/talishar_fe/`
  （上流のコミット・パッチ・LICENSE つき）を `--fe-dist` で渡す。Space では deploy.py が `--fe` のディレクトリを固めて
  非公開の HF のリポジトリに上げ、起動時に取る。
- サーバーは Talishar の `GetUpdateSSE.php`（状態の JSON を流す）と `ProcessInput.php`（入力）を `/tal/` で真似る。
  押せるカードには札（版-番号）を付け、押されたら札から行動番号を引いて打つ。古い札は断る。
- 盤面に結びつく手: 手札（プレイ・ピッチ・ブロック・アーセナル）、アーセナル、装備とヒーロー（起動・ブロック）、アイテム、Ally、
  墓地からのプレイ、ピッチ置き場（山札の下へ）。選ぶ手（choose）は Talishar と同じく窓にカードを並べ、はい/いいえ・ボタン・
  順番などは窓のボタン。同じ場所に 2 つ以上の手があれば窓で聞く。パスは画面のパスのボタン。1 手戻す・投了・再戦も効く。
- 「AI の手」: 一番の手の札を青く光らせ、上位の手（5% 以上）の札に「62%」のように確率を出す（スマホの幅で切れないよう数字だけ）。窓のボタンなら頭に ★、パスなら案内に「AI: パス」。
- 攻撃・防御の合計と攻撃の対象は、人の番の観測（エンジンの obs の chain.*。公開の情報）から取る。
