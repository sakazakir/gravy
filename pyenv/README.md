# pyenv — gravy_py（PyO3 の VecEnv）

N 局を Rust のスレッド（rayon、`n_threads` 本の専用プール）で同時に進め、観測・マスクを numpy の配列へその場で書く。

```bash
python3 pyenv/build.py                                   # cargo build --release -j 2 → pyenv/gravy_py.so
cd pyenv && cargo test --release --no-default-features   # Rust だけのテスト（libpython にリンクしない）
python3 -m pytest -q pyenv/tests                         # VecEnv のテスト（.so が古ければ自動でビルド）
```

```python
import gravy_py, numpy as np
env = gravy_py.ToyVecEnv(4096, 2, 0)        # (n_envs, n_threads, seed)。作った時点で全局が始まっている
env.obs, env.cobs, env.mask                  # (n, OBS_DIM) / (n, COBS_DIM) / (n, N_ACTIONS) の u8。手番の席から見た観測
env.seat, env.done, env.result, env.ep_len   # (n,) 手番の席 / 今の手で終わった / 席 0 から見た +1,-1,0 / 終わった局の手数
a = np.zeros(4096, np.int64); env.random_actions(a, seed=1)
env.step(a)                                  # GIL を放して全局を 1 手。終わった局は次の局を始め、その最初の観測を書く
```

- バッファは作るときに Rust が確保して numpy の配列として渡し、以後は同じ配列を書き換える（`torch.from_numpy` でコピーなしに見られる）。
- 非合法な行動（今のマスクで 0）があれば `ValueError`。その局は進めない。
- 局の種は (seed, 局の番号, 何局目か) で決まる。スレッド数・n_envs に依らず、同じ行動列なら同じ結果（テストあり）。
- `get_state()` / `set_state(bytes)` で全局の状態を保存・復元（学習の再開用）。状態は固定長の POD である前提。
- `run_random(steps, seed)` は Python を挟まず無作為の手で回す（配管の上限の計測用）。
- クラス: `ToyVecEnv`（観測 14・critic 6・行動 13）、`ToyBigVecEnv`（同じゲームを観測 600・行動 400 に広げた計測用）、
  `GravyVecEnv`（本物のエンジン。下の節）。
- `truncated_counts()`（局ごとの打ち切りの累計）、`last_turns()`（局ごとの最後に終わった局のラウンド数）、`describe(i)`（局 i の説明の JSON）。
  この 3 つは統計・表示用で、`get_state` には入らない。

ファイル: `src/core.rs`（`EnvCore`・`DeckCfg` トレイトと `VecCore`）、`src/toy.rs`（おもちゃのゲーム）、`src/lib.rs`（Python のクラス）、
`src/gravy_adapter.rs`（本物のエンジンのアダプタ）、`build.py`（pyenv/src と ../engine/src のどちらが変わっても作り直す）。

## GravyVecEnv（本物のエンジン）

```python
env = gravy_py.GravyVecEnv(4096, 2, 0)                                      # 両席 data/decks/gravy_best_1207.json
env = gravy_py.GravyVecEnv(4096, 2, 0, decks=["a.json", "b.json"], max_decisions=2000)  # 席 0・席 1 のデッキ、判断の数の上限
gravy_py.gravy_obs_layout()      # [(名前, 長さ, 最大値の目安)]。長さの合計 = OBS_DIM。critic は gravy_critic_layout()
gravy_py.GRAVY_OBS_VERSION       # 観測の版（engine/src/obs.rs の OBS_VERSION）
json.loads(env.describe(0))      # {"seat","phase","turn","main","life","hand","deck","res","ap","decisions","winner","truncated","snapshot","legal":[{"index","action"}]}
```

- 行動は `Action::index()`（0..496）。マスクは今の判断点の合法手（`legal()`）の index に 1。
- 1 手（`step`）= エンジンの `step` のあと、合法手が 1 つの間は自動で進める（`step_auto` と同じ）。最後の列挙をアダプタが持ち、
  マスクの書き込みと次の手の照合に使い回す（1 手で legal() を余分に呼ばない）。手番の席から見た観測を書く。
- 開始: 局ごとに種から両者のデッキを切り混ぜ、上 4 枚を手札にし、先攻を決める（`Config::from_deck_json` と同じ形。乱数の系列は違う）。
- **打ち切り**: その局の判断の数（両席の step の合計）が `max_decisions`（既定 2000）に達したら引き分け（result 0）。
  無作為の方策ではデッキが尽きて終わらない局がある（Talishar は山札切れで終局しない）。打ち切りの数は `truncated_counts()`。
- 設定（デッキ）は状態に入らない。`set_state` は同じ設定で作った VecEnv に対して使う。

### 局ごとのデッキ（デッキ評価・探索・学習用デッキの分布）

```python
env.set_deck_pool(0, [json_text_or_path, ...], weights=[...], ids=[...])  # 席 0 の集合（-1 なら両席）。次の reset から効く
env.set_deck_pool(1, [opp_json])                     # 席 1 は別の集合
env.set_deck_assign(0, idx_int32)                    # 局 i の席 0 を集合の idx[i] に固定（-1 はその局だけ重みで選ぶ）。None で外す
env.set_first_mode("alternate")                      # 先攻 = (種の番号 + 何局目か) の偶奇（既定 "seed" = 局の種から）
env.set_seed_slots(slots_uint64)                     # 局ごとの種の番号（既定 = 局の番号）。同じ番号の局は同じ種の系列（対比較）
env.reset()
env.deck_id      # (n, 2) int32: done の局は「終わった局」の、それ以外は今の局の (席 0, 席 1) のデッキの ID（ids、既定は添字）
env.first        # (n,) u8: 同じく先攻の席
env.deck_pool_ids(0)                                 # 集合の ID の一覧
env.action_cards(actions)                            # 各局で actions[i] を選んだら動く札の ID（装備・Ally のスロット、アーセナル、攻撃対象も札に）。統計用
gravy_py.gravy_validate_deck(text)                   # 集合に入れるときと同じ検査（違反なら ValueError）
gravy_py.gravy_card_ids()                            # エンジンのカード ID → Talishar の ID（0 は ""）
gravy_py.gravy_action_table()                        # (N_ACTIONS, 3) int32: 行動番号ごとの (種類 A_*, ゾーン or -1, カード ID or -1)。仮（A1 の action_table() に置き換える）
gravy_py.gravy_phase_names()                         # 観測の phase の one-hot の並び
```

- 選び方: reset のたびに、局の種から作った乱数（切り混ぜとは別の系列）で席ごとに独立に、重みに比例して 1 つ選ぶ。
  スレッド数・n_envs に依らない（テストあり）。重みは合計 2^40 の整数に丸めた累積和の二分探索（偏り 2^-24 未満）。
- デッキは集合を作るときに開始時の `Player`（POD）にしておき、reset ではそれを写して切り混ぜるだけ（1 手の経路で確保なし）。
  計測（4,096 局、無作為の手）で集合の有無による速さの差は見えなかった（step 1 スレッド 0.53〜0.59 M 判断/秒、共有 CPU）。
- 差し替えは次の reset から効く。進行中の局は元のデッキのまま（その局の deck_id も元のまま）。固定が新しい集合の範囲を超えるなら外れる。
- 検査（Rust、`parse_side`）: 知らないカード（エンジンの Config のエラー）、ヒーローの種類、装備の種類・部位の重複・5 つまで、
  メインに装備/ヒーロー/トークン、メインの枚数（`min_cards`（既定 60）以上・エンジンの MAX_DECK 以下）、同じカード 3 枚まで。
  Legendary はエンジンのカード表に印が無いので `train/decks.py`（data/cards.json）が確かめる。失敗したら集合は変わらない。
- 状態に `deck_ids` を足したので、この版より前の `get_state` のバイト列は `set_state` できない（大きさが違う）。

### 観測（engine/src/obs.rs、版 1、方策 1454・critic 追加 338）
手番の席を me、相手を op とする（席の番号そのものは入れない。席を入れ替えた局面は同じ観測になる。テストあり）。値は u8 に切り詰め、
符号つきの値は正・負の 2 次元。区間ごとの最大値の目安を `gravy_obs_layout()` が返し、学習側は 1/最大値を掛ける。

| 区間 | 次元 | 中身 |
|---|---|---|
| 全体 | 183 | フェイズ・turn2 の one-hot、判断するのが自分か・自分のターンか・先攻か、ラウンド数、プロンプトの文脈のカード・支払い中のカード・自分の pending NAA（各 one-hot 31）、支払い元・能力の種類・対象、支払い済み、AP、今ターンの効果（ID 15 種 × 自分/相手の数） |
| プレイヤー ×2 | 各 314 | ライフ、資源・支払い中のコスト（±）、各ゾーンの枚数、アーセナルの有無・表向きか、Gold・Goldkiss Rum・他のアイテム・Loan Shark の数、Ally の数、今ターンのカウンター（Gold を作った数、Ally が墓地へ行った数、墓地からの watery grave の回数、次の NAA の go again、アクションの数）、能力の種類（ab_idx）、装備 6 スロット（カード、状態、防御カウンター±、uses、チェイン上、タップ）、Ally 16 スロット（カード、ライフ、使用済み、タップ、Chum の対象強制、攻撃中、攻撃対象） |
| チェイン | 134 | リンク数など、攻撃のカード・攻撃者が自分か・攻撃元、対象（ヒーロー / Ally スロット）、今のパワーと防御の合計（evaluate_combat）、ブロックしたカードの内訳、攻撃側の追加のカードの内訳、go again・ダメージ・パワー修整・ヒット時 Gold・Hook・Leyline・Fearless など |
| 層 | 119 | 層の数、一番上の種類・カード・持ち主、種類ごとの数、層のカードの内訳（自分/相手） |
| カードの内訳 | 390 | 30 種 × 13（名前は `me.cards.hand` など）: 自分の手札・墓地（表）・墓地（裏）・ピッチ・追放・アーセナル・デッキの残り（順序なし）、相手の墓地（表/裏）・ピッチ・追放・表向きのアーセナル・**見えていないカード（手札＋デッキ＋裏向きアーセナル）の合計** |

- **入れないもの**: 相手の手札の中身、相手の裏向きアーセナル、両者のデッキの順番、相手の pending NAA。テスト（engine/tests/obs.rs）で、
  相手の手札・デッキ・裏アーセナルを混ぜて配り直し、自分のデッキ順を混ぜても方策の観測が 1 バイトも変わらないことを確かめる。
- 墓地の裏向きのカードは両者とも内訳を入れた（表で公開された後に裏になるので、覚えていれば分かる。相手のリストと「見えていないカード」からも導ける）。
- critic 追加（338）: 相手の手札・裏向きアーセナル・デッキの内訳（各 30）、両者のデッキの上 4 枚（各 one-hot 31）。
- 速さ（参考、test プロファイル、他の負荷あり）: 方策 約 550 ns/回、critic 約 110〜140 ns/回。

### 未対応: デッキの上の既知情報（次の版で足す）
Compass of Sunken Depths で見た上のカード、Saltwater Swell・Murderous Rabble で公開されて上に残ったカードなど「デッキの上を知っている」状態は、
エンジンが追跡していないので観測に無い（いまの方策はそれを使えない）。足す場所の案:
1. engine/src/game.rs の `Player` に「席 v から見て、このデッキの上の何枚が分かっているか」`top_known: [u8; 2]` を足す
   （公開なら両席、Compass なら持ち主だけ。引く・上から取り除くたびに 1 減らす、上に置けば 1 増やす、切り混ぜで 0）。
   更新は engine/src/cards/mod.rs の該当カード（Compass の能力、SALTWATER_SWELL_BLUE、MURDEROUS_RABBLE_BLUE）と `Game::draw`・`shuffle_deck`。
2. obs.rs に「自分のデッキの上の既知のカード（K 枚の one-hot）」「相手のデッキの上の既知のカード」を足し、`OBS_VERSION` を 2 にする。
3. `Game::determinize` は既知の上のカードを動かさないようにする（探索用）。
