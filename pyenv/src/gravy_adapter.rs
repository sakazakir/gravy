//! 本物のエンジン（engine/、クレート gravy_engine）を `EnvCore` に繋ぐアダプタ（Python のクラスは `GravyVecEnv`）。
//!
//! - 開始の設定 `GravyCfg`: 席ごとのデッキ（data/decks/*.json。既定は両席 gravy_best_1207.json）と、判断の数の上限。
//!   局ごとに種から 両者のデッキを切り混ぜて上 4 枚を手札にし、先攻を決める（`Config::from_deck_json` と同じ形の開始局面。
//!   乱数の系列は違う）。確保は設定を作るときだけで、reset は `Game::new` と切り混ぜだけ。
//! - 1 手は `step_auto` と同じ（1 手進め、合法手が 1 つの間は自動で進める）。ただし最後の列挙を `legal` に残し、
//!   マスクの書き込みと次の手の照合に使い回す（1 手で `legal()` を余分に呼ばない）。
//! - 打ち切り: 判断の数（この局で step_auto を呼んだ回数。両席の合計）が `max_decisions` に達したら引き分け（result 0）。
//!   無作為の方策ではデッキが尽きて終わらない局がある（Talishar は山札切れで終局しない）ため。
//! - 状態は POD（`Game` も `ActionList` も固定長）。`VecCore::save_state` はバイト列をそのまま写す。
//!   設定（デッキ）は状態に入れない（再開するときは同じ設定で VecEnv を作る）。

use crate::core::{splitmix64, EnvCore};
use gravy_engine::game::{phase_name, Game};
use gravy_engine::obs;
use gravy_engine::types::{Action, ActionList, Rng, N_ACTIONS as ENGINE_N_ACTIONS};
use gravy_engine::{Config, SideConfig};

const _: () = assert!(!std::mem::needs_drop::<Game>(), "Game は POD であること");
const _: () = assert!(!std::mem::needs_drop::<GravyEnv>(), "GravyEnv は POD であること");

/// 既定のデッキ（このクレートから見た相対パス。ビルドした作業ツリーのもの）。
pub const DEFAULT_DECK: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../data/decks/gravy_best_1207.json");
pub const DEFAULT_MAX_DECISIONS: u32 = 2000;

/// 全局で共有する設定。
#[derive(Clone)]
pub struct GravyCfg {
    /// 切り混ぜる前の開始局面の設定（席ごとのヒーロー・装備・デッキ 60 枚。手札は空）。
    pub template: Config,
    pub max_decisions: u32,
    pub deck_paths: [String; 2],
}

impl Default for GravyCfg {
    fn default() -> Self {
        GravyCfg::from_paths(&[DEFAULT_DECK.to_string()], DEFAULT_MAX_DECISIONS).expect("既定のデッキを読めない")
    }
}

impl GravyCfg {
    /// デッキ JSON の文字列（1 つなら両席、2 つなら席 0・席 1）から。
    pub fn from_json(decks: &[String], max_decisions: u32) -> Result<GravyCfg, String> {
        if decks.is_empty() || decks.len() > 2 {
            return Err(format!("デッキは 1 つか 2 つ（{} 個）", decks.len()));
        }
        let mut sides: [SideConfig; 2] = Default::default();
        for k in 0..2 {
            let txt = &decks[k.min(decks.len() - 1)];
            // from_deck_json は切り混ぜて 4 枚を手札にするので、手札とデッキを合わせて 60 枚の並びに戻す（順は reset で切り混ぜる）
            let c = Config::from_deck_json(txt, 0)?;
            let s = &c.p[0];
            let mut all = s.hand.clone();
            all.extend_from_slice(&s.deck);
            if all.len() > gravy_engine::game::MAX_DECK {
                return Err(format!("デッキが {} 枚（上限 {}）", all.len(), gravy_engine::game::MAX_DECK));
            }
            all.sort_unstable();
            sides[k] = SideConfig { hero: s.hero, equip: s.equip.clone(), deck: all, hand: vec![], life: None, ..Default::default() };
        }
        if max_decisions == 0 {
            return Err("max_decisions は 1 以上".into());
        }
        Ok(GravyCfg { template: Config { p: sides, first: 0, turn: 0 }, max_decisions, deck_paths: Default::default() })
    }

    pub fn from_paths(paths: &[String], max_decisions: u32) -> Result<GravyCfg, String> {
        let txt: Result<Vec<String>, String> =
            paths.iter().map(|p| std::fs::read_to_string(p).map_err(|e| format!("{p}: {e}"))).collect();
        let mut c = GravyCfg::from_json(&txt?, max_decisions)?;
        c.deck_paths = [paths[0].clone(), paths[paths.len() - 1].clone()];
        Ok(c)
    }
}

#[derive(Clone, Copy)]
pub struct GravyEnv {
    pub g: Game,
    /// 今の判断点の合法手（step_auto の最後の列挙。write_obs と次の step_auto で使う）
    pub legal: ActionList,
    /// この局で step_auto を呼んだ回数
    pub decisions: u32,
    pub truncated: bool,
}

impl GravyEnv {
    /// 合法手が 1 つの間は自動で進め、最後の列挙を `legal` に残す。
    #[inline]
    fn advance(&mut self) {
        loop {
            if self.g.is_over() {
                self.legal.clear();
                return;
            }
            self.g.legal(&mut self.legal);
            if self.legal.len() != 1 {
                return;
            }
            self.g.step(self.legal.a[0]);
        }
    }

    /// 合法手を [{"index": 行動番号, "action": 正規化した入力}] の JSON 文字列に（show_game 用。対局の経路の外）。
    fn legal_json(&self) -> String {
        let parts: Vec<String> = self
            .legal
            .as_slice()
            .iter()
            .map(|a| format!("{{\"index\":{},\"action\":{}}}", a.index(), self.g.normalize(*a)))
            .collect();
        format!("[{}]", parts.join(","))
    }
}

impl EnvCore for GravyEnv {
    const OBS_DIM: usize = obs::OBS_DIM;
    const COBS_DIM: usize = obs::COBS_DIM;
    const N_ACTIONS: usize = ENGINE_N_ACTIONS;
    type Cfg = GravyCfg;

    fn blank(cfg: &GravyCfg) -> Self {
        GravyEnv { g: Game::new(&cfg.template, 0), legal: ActionList::default(), decisions: 0, truncated: false }
    }

    fn reset(&mut self, cfg: &GravyCfg, seed: u64) {
        self.g = Game::new(&cfg.template, seed);
        let mut rng = Rng::new(splitmix64(seed ^ 0x6772_6176_7900_0001));
        for k in 0..2 {
            let p = &mut self.g.p[k];
            let n = p.deck.len();
            for i in (1..n).rev() {
                let j = rng.below(i + 1);
                p.deck.c.swap(i, j);
            }
            // 上 4 枚を手札に（from_deck_json と同じ: 手札 = 切り混ぜた並びの先頭 4 枚）
            let h = n.min(4);
            for i in 0..h {
                p.hand.push(p.deck.c[i]);
            }
            p.deck.c.copy_within(h..n, 0);
            for x in &mut p.deck.c[n - h..n] {
                *x = 0;
            }
            p.deck.n -= h as u8;
        }
        let first = (rng.next() & 1) as u8;
        self.g.first = first;
        self.g.current = first;
        self.g.main = first;
        self.decisions = 0;
        self.truncated = false;
        self.advance();
    }

    #[inline]
    fn to_act(&self) -> u8 {
        self.g.to_act()
    }

    #[inline]
    fn winner(&self) -> Option<u8> {
        match self.g.winner() {
            Some(w) => Some(w),
            None if self.truncated => Some(2),
            None => None,
        }
    }

    #[inline]
    fn write_obs(&self, o: &mut [u8], c: &mut [u8], mask: &mut [u8]) {
        let p = self.g.to_act();
        obs::write_policy_obs(&self.g, p, o);
        obs::write_critic_extra(&self.g, p, c);
        mask.fill(0);
        for a in self.legal.as_slice() {
            mask[a.index()] = 1;
        }
    }

    #[inline]
    fn step_auto(&mut self, cfg: &GravyCfg, idx: usize) {
        let a: Action = match self.legal.as_slice().iter().find(|a| a.index() == idx) {
            Some(a) => *a,
            None => panic!("マスクにない行動 {idx}（VecEnv がマスクで確かめているはず）"),
        };
        self.g.step(a);
        self.decisions += 1;
        self.advance();
        if !self.g.is_over() && self.decisions >= cfg.max_decisions {
            self.truncated = true;
            self.legal.clear();
        }
    }

    fn truncated(&self) -> bool {
        self.truncated && !self.g.is_over()
    }

    fn turns(&self) -> u32 {
        self.g.turn_no as u32
    }

    fn describe(&self) -> String {
        let g = &self.g;
        let p = g.to_act() as usize;
        format!(
            "{{\"seat\":{},\"phase\":\"{}\",\"turn\":{},\"main\":{},\"life\":[{},{}],\"hand\":[{},{}],\"deck\":[{},{}],\"res\":[{},{}],\"ap\":{},\"decisions\":{},\"winner\":{},\"truncated\":{},\"snapshot\":{},\"legal\":{}}}",
            p,
            phase_name(g.phase),
            g.turn_no,
            g.main,
            g.p[0].life,
            g.p[1].life,
            g.p[0].hand.len(),
            g.p[1].hand.len(),
            g.p[0].deck.len(),
            g.p[1].deck.len(),
            g.p[0].res,
            g.p[1].res,
            g.ap,
            self.decisions,
            match self.winner() {
                Some(w) => w.to_string(),
                None => "null".to_string(),
            },
            self.truncated,
            g.snapshot(),
            self.legal_json()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{pick_uniform, VecCore};

    fn run_one(cfg: &GravyCfg, seed: u64, rseed: u64) -> (u32, Option<u8>, Vec<usize>) {
        let mut e = GravyEnv::blank(cfg);
        e.reset(cfg, seed);
        let (mut o, mut c, mut m) = (vec![0u8; obs::OBS_DIM], vec![0u8; obs::COBS_DIM], vec![0u8; ENGINE_N_ACTIONS]);
        let mut rng = rseed | 1;
        let mut hist = Vec::new();
        let mut l = ActionList::default();
        while e.winner().is_none() {
            e.write_obs(&mut o, &mut c, &mut m);
            e.g.legal(&mut l);
            let n = m.iter().filter(|&&x| x != 0).count();
            assert_eq!(n, l.len(), "マスクの数 == legal() の数");
            assert!(n >= 2, "自動進行の後は合法手が 2 つ以上");
            let a = pick_uniform(&m, &mut rng);
            hist.push(a);
            e.step_auto(cfg, a);
        }
        (e.decisions, e.winner(), hist)
    }

    #[test]
    fn random_games_end_or_truncate() {
        let cfg = GravyCfg::from_paths(&[DEFAULT_DECK.to_string()], 3000).unwrap();
        let mut trunc = 0;
        for s in 0..60 {
            let (d, w, _) = run_one(&cfg, s, s + 11);
            assert!(w.is_some());
            if d >= 3000 {
                trunc += 1;
            }
        }
        assert!(trunc < 30, "打ち切り {trunc}/60");
    }

    #[test]
    fn deterministic() {
        let cfg = GravyCfg::default();
        for s in 0..5 {
            assert_eq!(run_one(&cfg, s, 3), run_one(&cfg, s, 3));
        }
    }

    #[test]
    fn start_matches_deck() {
        let cfg = GravyCfg::default();
        let mut e = GravyEnv::blank(&cfg);
        let mut firsts = [0; 2];
        for s in 0..200 {
            e.reset(&cfg, s);
            firsts[e.g.first as usize] += 1;
            for k in 0..2 {
                // 開始の自動進行で手札が動くことはあっても、カードの総数は 60
                let p = &e.g.p[k];
                assert_eq!(p.hand.len() + p.deck.len() + p.pitch.len() + p.grave.len() + (p.arsenal != 0) as usize, 60);
            }
        }
        assert!(firsts[0] > 60 && firsts[1] > 60, "先攻 {firsts:?}");
    }

    #[test]
    fn vec_core_truncation_counts() {
        let cfg = GravyCfg::from_paths(&[DEFAULT_DECK.to_string()], 50).unwrap();
        let mut v: VecCore<GravyEnv> = VecCore::new(64, 2, 1, cfg);
        let n = 64;
        let (mut o, mut c, mut m) = (vec![0u8; n * obs::OBS_DIM], vec![0u8; n * obs::COBS_DIM], vec![0u8; n * ENGINE_N_ACTIONS]);
        let (mut seat, mut done, mut res, mut len) = (vec![0u8; n], vec![0u8; n], vec![0i8; n], vec![0i32; n]);
        let b = crate::core::Bufs {
            obs: o.as_mut_ptr(),
            cobs: c.as_mut_ptr(),
            mask: m.as_mut_ptr(),
            seat: seat.as_mut_ptr(),
            done: done.as_mut_ptr(),
            result: res.as_mut_ptr(),
            ep_len: len.as_mut_ptr(),
        };
        unsafe {
            v.reset_all(b);
            v.run_random(120, 5, b);
        }
        // 上限 50 なので、120 手のうちに全局が少なくとも 1 回終わる。打ち切りは多い（無作為では 50 判断で終わる局はまれ）
        assert!(v.ep_count.iter().all(|&x| x >= 2));
        let t: u64 = v.n_trunc.iter().sum();
        let e: u64 = v.ep_count.iter().sum();
        assert!(t * 10 > e * 8, "打ち切り {t}/{e}");
    }
}
