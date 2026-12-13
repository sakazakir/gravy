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
gravy_py.gravy_deck_rules()                          # 検査の数: min_cards・max_cards（MAX_DECK）・max_copies・max_legendary_copies・max_equip・max_ally_cards（MAX_ALLY）・banned
gravy_py.gravy_card_ids()                            # エンジンのカード ID → Talishar の ID（0 は ""。未実装のカードも含む）
gravy_py.gravy_card_table()                          # カード表（添字 = カード ID）の dict の列: id・name・type・subtype・color・class・pitch・cost・power・block・legendary・implemented など
gravy_py.action_table()                              # (N_ACTIONS, 4) int32: エンジンの types::action_table() そのもの = (種類 A_*, ゾーン Z_* or -1, カード ID or -1, その他の引数 or -1)
gravy_py.gravy_action_name(i)                        # "hand:avast_ye_blue"・"choose:mygrave:anka_drag_under_yellow"・"equip:2"（種類はエンジンの kind_name()）
gravy_py.GRAVY_MAX_CARD_ID, gravy_py.GRAVY_OBS_VERSION
gravy_py.gravy_phase_names()                         # 観測の phase の one-hot の並び
```

- 選び方: reset のたびに、局の種から作った乱数（切り混ぜとは別の系列）で席ごとに独立に、重みに比例して 1 つ選ぶ。
  スレッド数・n_envs に依らない（テストあり）。重みは合計 2^40 の整数に丸めた累積和の二分探索（偏り 2^-24 未満）。
- デッキは集合を作るときに開始時の `Player`（POD）にしておき、reset ではそれを写して切り混ぜるだけ（1 手の経路で確保なし）。
  計測（4,096 局、無作為の手）で集合の有無による速さの差は見えなかった（step 1 スレッド 0.53〜0.59 M 判断/秒、共有 CPU）。
- 差し替えは次の reset から効く。進行中の局は元のデッキのまま（その局の deck_id も元のまま）。固定が新しい集合の範囲を超えるなら外れる。
- 検査（Rust、`parse_side`。**デッキの合法性の規則の正**）: カード表に無いカード・CC の禁止カード（`data/banned_cc.txt`）・
  未実装のカード（開発用の `GRAVY_ALLOW_UNIMPL` を立てても VecEnv は必ず拒否）、ヒーローの種類、武器なし、装備の種類・部位の重複・5 つまで、
  メインに装備/ヒーロー/トークン、メインの枚数（`min_cards`（既定 60）以上・エンジンの MAX_DECK 以下。合計を最初に見る）、
  同じカード 3 枚まで・Legendary 1 枚、Ally のカードがエンジンの MAX_ALLY 以下。失敗したら集合は変わらない。
  `train/decks.py`（入れ替え候補を作る写し）と `tools/talishar/decks.py`（記録用の写し。未実装と Ally の上限は見ない）が
  食い違わないことは train/tests/test_decks.py が候補 200 個で確かめる。
- 状態に `deck_ids` を足したので、この版より前の `get_state` のバイト列は `set_state` できない（大きさが違う）。

### 観測（engine/src/obs.rs、版 3）
次元は `GravyVecEnv.OBS_DIM`・`COBS_DIM`（カード表の枚数で決まるので数を書かない。2026-12-13、プール 59 枚・版 3 で 3611・657）。区間の表は
`gravy_obs_layout()`・`gravy_critic_layout()`（名前・長さ・最大値の目安）、中身は engine/README.md「観測の版」。
手番の席から見た形で、相手の手札・裏向きアーセナル・両者のデッキの順番・**相手のリスト**は入れない（版 2 で外した）。
デッキの上の既知の部分（Compass・Saltwater Swell などで見た・公開されたカード）は engine/src/know.rs が追跡して観測に入れる。
