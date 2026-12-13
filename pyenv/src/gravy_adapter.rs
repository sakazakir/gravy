//! 本物のエンジン（engine/、クレート gravy_engine）を `EnvCore` に繋ぐアダプタの雛形。
//! まだモジュールに入れていない（lib.rs の `// pub mod gravy_adapter;`）。エンジンの API が固まったら次の手順で有効にする。
//!
//! 手順
//! 1. pyenv/Cargo.toml の [dependencies] に `gravy_engine = { path = "../engine" }` を足す。
//!    engine の release プロファイルは panic = "abort"。pyenv 側（cdylib）のプロファイルが使われるので問題はないが、
//!    エンジンの panic は Python の例外にならずプロセスごと落ちる点に注意（推測: 学習中に落ちたら --resume で戻る）。
//! 2. 観測の符号化は engine の `obs.rs`（DESIGN.md 3 章の最後: ルールとは別のモジュールで版番号を持つ）に置き、
//!    ここでは `OBS_DIM`・`COBS_DIM` とその書き込み関数を呼ぶだけにする。Python 側は次元をクラスの定数から読むので変更不要。
//! 3. 下の `impl EnvCore for GravyEnv` のコメントを外し、lib.rs で
//!       `define_vecenv!(GravyVecEnv, "GravyVecEnv", crate::gravy_adapter::GravyEnv);`
//!    と `m.add_class::<GravyVecEnv>()?;` を足す。train/envs.py の ENV_KINDS に `"gravy": "GravyVecEnv"` を足す。
//! 4. `VecCore::save_state` は状態のバイト列をそのまま写す。Game がヒープ（Vec・Box・String）を持たない POD であることを
//!    `const _: () = assert!(std::mem::needs_drop::<Game>() == false);` で確かめる（下に置いてある）。
//! 5. pyenv/tests/test_vecenv.py の決定性・状態の保存と同じテストを GravyVecEnv でも回す（クラスを parametrize に足すだけ）。
//!    加えて「マスクの 1 の数 == engine の legal() の数」（step_auto の後は 2 以上）を確かめる。
//!
//! 設計の注意
//! - 行動は `Action::index()`（0..N_ACTIONS）。マスクは legal() の各手の index に 1 を立てる。
//!   index → Action は「今の局面の合法手から index が一致するものを探す」（`Action::from_index` が引数を
//!   完全に戻せない種類がある場合に備えて。合法手同士は index が衝突しない前提が engine/src/types.rs の Action::index にある）。
//! - 開始の設定（デッキ・装備）は `Config` を 1 つ作って全局で共有する（`&'static` に置く）。局ごとに変えたいときは
//!   種から決定的に選ぶ（スレッド数に依らない）。
//! - 引き分けは winner() == Some(2)（engine の legal.rs と同じ約束）。VecEnv の result は 0 になる。
//! - step_auto はエンジンの `Game::step_auto`（合法手が 1 つの間は自動で進める）をそのまま使う。
//! - 下の素直な形は 1 手で legal() を 2 回呼ぶ（write_obs のマスクと step_auto の照合）。速さが要るなら
//!   `GravyEnv { g, legal: ActionList }` にして reset/step_auto の最後で 1 回だけ列挙し、write_obs と次の step_auto で使い回す。
//!
//! ```ignore
//! use crate::core::EnvCore;
//! use gravy_engine::{game::Game, types::{Action, ActionList, N_ACTIONS as ENGINE_N_ACTIONS}};
//! use gravy_engine::obs; // 観測の符号化（C の担当。まだ無い）
//!
//! const _: () = assert!(!std::mem::needs_drop::<Game>(), "Game は POD であること");
//!
//! static CONFIG: std::sync::OnceLock<gravy_engine::Config> = std::sync::OnceLock::new();
//!
//! #[derive(Clone)]
//! pub struct GravyEnv {
//!     g: Game,
//! }
//!
//! impl EnvCore for GravyEnv {
//!     const OBS_DIM: usize = obs::OBS_DIM;
//!     const COBS_DIM: usize = obs::COBS_DIM;
//!     const N_ACTIONS: usize = ENGINE_N_ACTIONS;
//!
//!     fn blank() -> Self {
//!         GravyEnv { g: Game::new(CONFIG.get().expect("Config を先に設定する"), 0) }
//!     }
//!     fn reset(&mut self, seed: u64) {
//!         self.g = Game::new(CONFIG.get().unwrap(), seed);
//!         // 開始時に合法手が 1 つなら進める（Game::new が判断点で止まる約束なら不要）
//!         let mut l = ActionList::default();
//!         loop {
//!             self.g.legal(&mut l);
//!             if self.g.is_over() || l.len() != 1 { break; }
//!             self.g.step(l.as_slice()[0]);
//!         }
//!     }
//!     fn to_act(&self) -> u8 { self.g.to_act() }
//!     fn winner(&self) -> Option<u8> { self.g.winner() }
//!     fn write_obs(&self, o: &mut [u8], c: &mut [u8], mask: &mut [u8]) {
//!         let p = self.g.to_act();
//!         obs::write_policy_obs(&self.g, p, o);   // p から見える情報だけ
//!         obs::write_critic_extra(&self.g, p, c); // 相手の手札・山札の順など隠れ情報
//!         mask.fill(0);
//!         let mut l = ActionList::default();
//!         self.g.legal(&mut l);
//!         for a in l.as_slice() { mask[a.index()] = 1; }
//!     }
//!     fn step_auto(&mut self, idx: usize) {
//!         let mut l = ActionList::default();
//!         self.g.legal(&mut l);
//!         let a = *l.as_slice().iter().find(|a| a.index() == idx).expect("VecEnv がマスクで確かめ済み");
//!         self.g.step_auto(a);
//!     }
//! }
//! ```
