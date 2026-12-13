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
- クラス: `ToyVecEnv`（観測 14・critic 6・行動 13）、`ToyBigVecEnv`（同じゲームを観測 600・行動 400 に広げた計測用）。
- 本物のエンジンを繋ぐ手順は `src/gravy_adapter.rs` の冒頭。

ファイル: `src/core.rs`（`EnvCore` トレイトと `VecCore`）、`src/toy.rs`（おもちゃのゲーム）、`src/lib.rs`（Python のクラス）、
`src/gravy_adapter.rs`（本物のエンジン用の雛形。まだモジュールに入れていない）、`build.py`。
