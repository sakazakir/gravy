//! Gravy Bones（CC）ミラー専用の高速ルールエンジン。挙動の正は Talishar（コミット b34ad12b）。
//! 構成は engine/README.md を参照。

pub mod cards;
pub mod cards_gen;
pub mod config;
pub mod effects;
pub mod flow;
pub mod game;
pub mod know;
pub mod legal;
pub mod obs;
pub mod rig;
pub mod snapshot;
pub mod types;
pub mod view;

pub use config::{Config, SideConfig};
pub use game::Game;
pub use types::{Action, ActionList, N_ACTIONS};
pub use view::CardView;
