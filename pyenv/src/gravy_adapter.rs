//! 本物のエンジン（engine/、クレート gravy_engine）を `EnvCore` に繋ぐアダプタ（Python のクラスは `GravyVecEnv`）。
//!
//! - 開始の設定 `GravyCfg`: 席ごとのデッキ（data/decks/*.json。既定は両席 gravy_best_1207.json）と、判断の数の上限。
//!   局ごとに種から 両者のデッキを切り混ぜて上 4 枚を手札にし、先攻を決める（`Config::from_deck_json` と同じ形の開始局面。
//!   乱数の系列は違う）。確保は設定を作るときだけで、reset は `Game::new` と切り混ぜだけ。
//! - 1 手は `step_auto` と同じ（1 手進め、合法手が 1 つの間は自動で進める）。ただし最後の列挙を `legal` に残し、
//!   マスクの書き込みと次の手の照合に使い回す（1 手で `legal()` を余分に呼ばない）。
//! - 打ち切り: 判断の数（この局で step_auto を呼んだ回数。両席の合計）が `max_decisions` に達したら引き分け（result 0）。
//!   無作為の方策ではデッキが尽きて終わらない局がある（Talishar は山札切れで終局しない）ため。
//!   `max_rounds`（0 = なし）を置くと、両者が同じ回数（max_rounds 回）のターンを終えた所でも打ち切る
//!   （ラウンド = Talishar の CurrentTurn = `Game::turn_no`。判断の数と違って方策からも見え、引き延ばせない）。
//!   `life_win` を立てると、打ち切りの局はライフの多い席の勝ち（同じなら引き分け）。公式の大会規定の、決勝ラウンドで
//!   時間切れになったときの決め方（ライフの多いヒーローの勝ち）と同じ。立てなければ今までどおり引き分け。
//!   どちらも Talishar のルールの外（学習・評価のための取り決め）なので、エンジン本体ではなくこのラッパーに置く。
//! - 状態は POD（`Game` も `ActionList` も固定長）。`VecCore::save_state` はバイト列をそのまま写す。
//!   設定（デッキ）は状態に入れない（再開するときは同じ設定で VecEnv を作る）。

use crate::core::{splitmix64, DeckCfg, EnvCore};
use gravy_engine::cards_gen::card_by_id;
use gravy_engine::game::{ci, phase_name, Game, Player, MAX_ALLY, MAX_DECK};
use gravy_engine::obs;
use gravy_engine::types::{Action, ActionList, CardId, Rng, CL_GENERIC, N_ACTIONS as ENGINE_N_ACTIONS, SUB_ALLY, TY_EQUIP, TY_HERO, TY_TOKEN, TY_WEAPON};
use gravy_engine::view::CardView;
use gravy_engine::{Config, SideConfig};

const _: () = assert!(!std::mem::needs_drop::<Game>(), "Game は POD であること");
const _: () = assert!(!std::mem::needs_drop::<GravyEnv>(), "GravyEnv は POD であること");

/// 既定のデッキ（このクレートから見た相対パス。ビルドした作業ツリーのもの）。
pub const DEFAULT_DECK: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../data/decks/gravy_best_1207.json");
pub const DEFAULT_MAX_DECISIONS: u32 = 2000;
/// CC のメインデッキの最小枚数。
pub const CC_MIN_CARDS: usize = 60;
/// 同じカード（名前と色が同じ = 同じカード ID）の上限。
pub const MAX_COPIES: usize = 3;
/// Legendary のカードの上限（1 枚）。
pub const MAX_LEGENDARY_COPIES: usize = 1;
/// 装備の数の上限（頭・胴・腕・脚・オフハンドを 1 つずつ）。
pub const MAX_EQUIP: usize = 5;
/// v2: 武器の数の上限。プールの武器は両手（2H）の Hexagore だけなので 1 つ（片手の武器 2 本は、片手の武器がプールに入るときに足す）。
pub const MAX_WEAPONS: usize = 1;

/// v2: カードをこのヒーローのデッキに入れられるか（CC の規則: カードのクラスがヒーローのクラスのどれか・Generic・クラスなしで、
/// タレントがヒーローのタレントに含まれる）。Gravy のデッキに Levia のカード（Brute・Shadow）は入らない。
pub fn class_allowed(hero: CardId, c: CardId) -> bool {
    let (h, x) = (ci(hero), ci(c));
    let cls = x.class & !CL_GENERIC;
    (cls == 0 || cls & h.class != 0) && (x.talent & !h.talent) == 0
}
/// CC の禁止カード（data/banned_cc.txt。1 行 1 枚、`#` から行末は注釈）。今のプールには無いので、カード表に無いカードとして
/// 先に拒否されるはずだが、表に紛れ込んでも通さないよう、ここでも名指しで拒否する。
pub const BANNED_CC_TXT: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../data/banned_cc.txt"));

/// 禁止カードの ID（Talishar のカード ID）の列。
pub fn banned_cc() -> Vec<&'static str> {
    BANNED_CC_TXT.lines().map(|l| l.split('#').next().unwrap_or("").trim()).filter(|l| !l.is_empty()).collect()
}

/// 文字列 ID → カード ID（VecEnv 用）。表に無いカード・禁止カード・未実装のカードは拒否する。
/// 開発用スイッチ（`GRAVY_ALLOW_UNIMPL`、`config::ALLOW_UNIMPLEMENTED`）は見ない: VecEnv では必ず拒否する。
fn vec_card(s: &str) -> Result<CardId, String> {
    if banned_cc().contains(&s) {
        return Err(format!("CC の禁止カード {s}"));
    }
    let id = card_by_id(s).ok_or_else(|| format!("カード表に無いカード {s}"))?;
    if !ci(id).implemented {
        return Err(format!("エンジンが未実装のカード {s}"));
    }
    Ok(id)
}

/// デッキ JSON の本文を、切り混ぜる前の席の設定（手札は空、デッキはカード ID の昇順）にし、合法性を確かめる。
/// **デッキの合法性の規則の正**（Python の train/decks.py の validate は入れ替え候補を作るための同じ規則の写しで、
/// train/tests/test_decks.py が候補 200 個で食い違わないことを確かめる。tools/talishar/decks.py は Talishar で記録するための写しで、
/// 未実装のカードを許す点だけが違う）。
/// 確かめること: 表に無いカード・禁止カード・未実装のカード、ヒーローの種類、武器は MAX_WEAPONS まで（v2）、
/// カードのクラス・タレントがヒーローに合う（class_allowed。v2）、
/// 装備の種類・部位の重複・MAX_EQUIP まで、メインに装備・ヒーロー・トークンを入れない、メインの枚数が min_cards 以上かつ
/// エンジンの上限（MAX_DECK）以下、同じカード MAX_COPIES 枚まで（Legendary は 1 枚）、Ally のカードがエンジンの上限（MAX_ALLY）以下。
pub fn parse_side(txt: &str, min_cards: usize) -> Result<SideConfig, String> {
    let v: serde_json::Value = serde_json::from_str(txt).map_err(|e| format!("JSON: {e}"))?;
    let hero = vec_card(v["hero"].as_str().ok_or("hero が無い")?)?;
    if ci(hero).ty != TY_HERO {
        return Err(format!("ヒーローでないカード {}", ci(hero).id));
    }
    let mut weapons = Vec::new();
    if let Some(a) = v["weapons"].as_array() {
        for x in a {
            weapons.push(vec_card(x.as_str().ok_or("武器のカード ID は文字列")?)?);
        }
    } else if !v["weapons"].is_null() {
        return Err("weapons は配列".into());
    }
    if weapons.len() > MAX_WEAPONS {
        return Err(format!("武器が {} 個（{} つまで）", weapons.len(), MAX_WEAPONS));
    }
    for &w in &weapons {
        if ci(w).ty != TY_WEAPON {
            return Err(format!("武器でないカード {} が武器の欄にある", ci(w).id));
        }
        if !class_allowed(hero, w) {
            return Err(format!("ヒーローのクラス・タレントに合わない {}", ci(w).id));
        }
    }
    let mut equip = Vec::new();
    if let Some(a) = v["equip"].as_array() {
        for x in a {
            equip.push(vec_card(x.as_str().ok_or("装備のカード ID は文字列")?)?);
        }
    } else if !v["equip"].is_null() {
        return Err("equip は配列".into());
    }
    if equip.len() > MAX_EQUIP {
        return Err(format!("装備が {} 個（{} つまで）", equip.len(), MAX_EQUIP));
    }
    let mut subs = Vec::new();
    for &e in &equip {
        let c = ci(e);
        if c.ty != TY_EQUIP {
            return Err(format!("装備でないカード {} が装備の欄にある", c.id));
        }
        if subs.contains(&c.sub) {
            return Err(format!("装備の部位が重なる: {}", c.id));
        }
        if !class_allowed(hero, e) {
            return Err(format!("ヒーローのクラス・タレントに合わない {}", c.id));
        }
        subs.push(c.sub);
    }
    let m = v["deck"].as_object().ok_or("deck（カード ID → 枚数）が無い")?;
    // 枚数の合計を先に見る（上限を超えるデッキは、カードの中身を見る前に上限の理由で拒否する）
    let mut total = 0u64;
    for (name, n) in m {
        total += n.as_u64().ok_or_else(|| format!("{name} の枚数が 0 以上の整数でない"))?;
    }
    if total > MAX_DECK as u64 {
        return Err(format!("メインが {total} 枚（エンジンの上限 {MAX_DECK}）"));
    }
    if (total as usize) < min_cards {
        return Err(format!("メインが {total} 枚（{min_cards} 枚以上）"));
    }
    let mut all = Vec::new();
    let mut allies = 0usize;
    for (name, n) in m {
        let n = n.as_u64().ok_or_else(|| format!("{name} の枚数が 0 以上の整数でない"))? as usize;
        if n == 0 {
            continue;
        }
        let id = vec_card(name)?;
        let c = ci(id);
        if c.ty == TY_HERO || c.ty == TY_EQUIP || c.ty == TY_TOKEN || c.ty == TY_WEAPON {
            return Err(format!("メインに入れられないカード {}", c.id));
        }
        if !class_allowed(hero, id) {
            return Err(format!("ヒーローのクラス・タレントに合わない {}", c.id));
        }
        let lim = if c.legendary { MAX_LEGENDARY_COPIES } else { MAX_COPIES };
        if n > lim {
            return Err(format!("{} が {} 枚（{} 枚まで{}）", c.id, n, lim, if c.legendary { "、Legendary" } else { "" }));
        }
        if c.sub == SUB_ALLY {
            allies += n;
        }
        all.extend(std::iter::repeat(id).take(n));
    }
    if allies > MAX_ALLY {
        return Err(format!("Ally のカードが {} 枚（エンジンの上限 {}）", allies, MAX_ALLY));
    }
    all.sort_unstable();
    Ok(SideConfig { hero, weapons, equip, deck: all, hand: vec![], life: None, ..Default::default() })
}

/// 席ごとのデッキの集合。デッキは開始時の `Player`（POD）にしておき、reset ではそれを写して切り混ぜるだけにする。
#[derive(Clone, Default)]
pub struct DeckPool {
    pub players: Vec<Player>,
    /// 席のデッキのカードが立てる Game.feat のビット（Levia などの処理）。Game::new が Config から決める Game.feat を、席を入れ替える
    /// reset_at で作り直すために持つ（PR #22 再レビュー R1）
    pub feat: Vec<u32>,
    pub ids: Vec<i32>,
    /// 重みの累積（整数。最後の値が合計）
    pub cum: Vec<u64>,
}

impl DeckPool {
    pub fn build(decks: &[String], weights: Option<&[f64]>, ids: Option<&[i32]>, min_cards: usize) -> Result<DeckPool, String> {
        if decks.is_empty() {
            return Err("デッキの集合が空".into());
        }
        if decks.len() > i32::MAX as usize {
            return Err("デッキが多すぎる".into());
        }
        let mut players = Vec::with_capacity(decks.len());
        let mut feat = Vec::with_capacity(decks.len());
        for (k, d) in decks.iter().enumerate() {
            let side = parse_side(d, min_cards).map_err(|e| format!("デッキ {k}: {e}"))?;
            let g = Game::new(&Config { p: [side.clone(), side], first: 0, turn: 0 }, 0);
            players.push(g.p[0]);
            feat.push(g.feat);
        }
        let ids = match ids {
            Some(v) => {
                if v.len() != decks.len() {
                    return Err(format!("ids の長さ {} != デッキの数 {}", v.len(), decks.len()));
                }
                v.to_vec()
            }
            None => (0..decks.len() as i32).collect(),
        };
        let w: Vec<f64> = match weights {
            Some(w) => {
                if w.len() != decks.len() {
                    return Err(format!("weights の長さ {} != デッキの数 {}", w.len(), decks.len()));
                }
                if w.iter().any(|x| !x.is_finite() || *x < 0.0) {
                    return Err("weights は 0 以上の有限の値".into());
                }
                w.to_vec()
            }
            None => vec![1.0; decks.len()],
        };
        let tot: f64 = w.iter().sum();
        if tot <= 0.0 {
            return Err("weights の合計が 0".into());
        }
        // 合計を約 2^40 の整数にする（偏りは 2^-24 未満）
        let scale = (1u64 << 40) as f64 / tot;
        let mut cum = Vec::with_capacity(w.len());
        let mut acc = 0u64;
        for x in &w {
            acc += (x * scale).round() as u64;
            cum.push(acc);
        }
        if acc == 0 {
            return Err("weights の合計が 0".into());
        }
        Ok(DeckPool { players, feat, ids, cum })
    }

    /// 集合の全デッキのカード（ヒーロー・装備・武器・メイン）がビューに入っているか。
    pub fn check_view(&self, view: &CardView) -> Result<(), String> {
        for (k, p) in self.players.iter().enumerate() {
            let chr = p.chr[..p.n_chr as usize].iter().map(|e| e.card);
            for c in chr.chain(p.deck.as_slice().iter().copied()).chain(p.hand.as_slice().iter().copied()) {
                if c != 0 && !view.contains(c) {
                    return Err(format!("デッキ {k} のカード {} がビューに無い（VecEnv の view にそのカードを入れる）", ci(c).id));
                }
            }
        }
        Ok(())
    }

    #[inline]
    fn pick(&self, rng: &mut Rng) -> usize {
        let tot = *self.cum.last().unwrap();
        let r = rng.next() % tot;
        // cum[k] > r となる最初の k（重み 0 のデッキは選ばれない）
        self.cum.partition_point(|&c| c <= r)
    }
}

/// 全局で共有する設定。
#[derive(Clone)]
pub struct GravyCfg {
    /// Game::new に渡す空の開始局面（席の中身は reset で集合のデッキに置き換える）
    pub base: Config,
    pub pools: [DeckPool; 2],
    /// 局ごとの固定（空なら固定なし。値 -1 はその局だけ重みで選ぶ）
    pub assign: [Vec<i32>; 2],
    /// 先攻: false = 局の種から、true = (種の番号 + 何局目か) の偶奇
    pub alternate_first: bool,
    pub max_decisions: u32,
    /// ラウンドの上限（0 = なし）。両者が max_rounds 回のターンを終えた所で打ち切る
    pub max_rounds: u32,
    /// 打ち切りの局をライフの多い席の勝ちにする（同じなら引き分け）。false は引き分け
    pub life_win: bool,
    pub deck_paths: [String; 2],
    /// 観測のカードの区間と行動番号のカードのビュー（案 2）。既定は全カード。VecEnv を作るときに決め、後から変えない
    /// （観測・マスクのバッファの長さがこれで決まる）。デッキのカードがビューに無いと、そのカードは観測で「その他」に数えられ
    /// 行動番号が重なりうるので、set_deck_pool がビューに無いカードのデッキを拒否する
    pub view: CardView,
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
        if max_decisions == 0 {
            return Err("max_decisions は 1 以上".into());
        }
        let p0 = DeckPool::build(&decks[..1], None, None, CC_MIN_CARDS)?;
        let p1 = DeckPool::build(&decks[decks.len() - 1..], None, None, CC_MIN_CARDS)?;
        Ok(GravyCfg {
            base: Config::default(),
            pools: [p0, p1],
            assign: Default::default(),
            alternate_first: false,
            max_decisions,
            max_rounds: 0,
            life_win: false,
            deck_paths: Default::default(),
            view: CardView::all(),
        })
    }

    pub fn from_paths(paths: &[String], max_decisions: u32) -> Result<GravyCfg, String> {
        let txt: Result<Vec<String>, String> =
            paths.iter().map(|p| std::fs::read_to_string(p).map_err(|e| format!("{p}: {e}"))).collect();
        let mut c = GravyCfg::from_json(&txt?, max_decisions)?;
        c.deck_paths = [paths[0].clone(), paths[paths.len() - 1].clone()];
        Ok(c)
    }
}

fn seats(seat: i32) -> Result<std::ops::Range<usize>, String> {
    match seat {
        0 => Ok(0..1),
        1 => Ok(1..2),
        -1 => Ok(0..2),
        _ => Err(format!("seat は 0, 1, -1（両席）: {seat}")),
    }
}

impl DeckCfg for GravyCfg {
    fn set_deck_pool(
        &mut self,
        seat: i32,
        decks: &[String],
        weights: Option<&[f64]>,
        ids: Option<&[i32]>,
        min_cards: usize,
    ) -> Result<(), String> {
        let r = seats(seat)?;
        let pool = DeckPool::build(decks, weights, ids, min_cards)?;
        pool.check_view(&self.view)?;
        for k in r {
            // 固定が新しい集合の範囲を超えるなら外す（呼び出し側が set_deck_assign で付け直す）
            if self.assign[k].iter().any(|&x| x >= pool.players.len() as i32) {
                self.assign[k].clear();
            }
            self.pools[k] = pool.clone();
        }
        Ok(())
    }

    fn set_deck_assign(&mut self, seat: i32, idx: Option<&[i32]>, n_envs: usize) -> Result<(), String> {
        let r = seats(seat)?;
        for k in r {
            match idx {
                None => self.assign[k].clear(),
                Some(v) => {
                    if v.len() != n_envs {
                        return Err(format!("idx の長さ {} != n_envs {}", v.len(), n_envs));
                    }
                    let m = self.pools[k].players.len() as i32;
                    if let Some(bad) = v.iter().find(|&&x| x < -1 || x >= m) {
                        return Err(format!("idx の値 {bad} が範囲外（-1..{m}）"));
                    }
                    self.assign[k] = v.to_vec();
                }
            }
        }
        Ok(())
    }

    fn set_first_mode(&mut self, mode: &str) -> Result<(), String> {
        self.alternate_first = match mode {
            "seed" => false,
            "alternate" => true,
            _ => return Err(format!("先攻の決め方は seed か alternate: {mode}")),
        };
        Ok(())
    }

    fn deck_pool_ids(&self, seat: usize) -> Vec<i32> {
        self.pools.get(seat).map(|p| p.ids.clone()).unwrap_or_default()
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
    /// 打ち切りの局の結果（0 = 席 0 の勝ち、1 = 席 1 の勝ち、2 = 引き分け）。truncated のときだけ意味がある
    pub trunc_winner: u8,
    /// 今の局の席 0・席 1 のデッキの ID（集合の `ids`）
    pub deck_ids: [i32; 2],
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

    /// ラウンドの上限に達したか: 両者が max_rounds 回のターンを終えた（先攻は ラウンド 0..max_rounds-1、後攻は 1..max_rounds）。
    /// turn_no は先攻のターンの終わりに増えるので、turn_no == max_rounds で手番が先攻に戻った所がその時点。
    #[inline]
    fn rounds_up(&self, cfg: &GravyCfg) -> bool {
        let t = self.g.turn_no as u32;
        cfg.max_rounds > 0 && (t > cfg.max_rounds || (t == cfg.max_rounds && self.g.main == self.g.first))
    }

    /// 合法手を [{"index": 行動番号, "action": 正規化した入力}] の JSON 文字列に（show_game 用。対局の経路の外）。
    fn legal_json(&self, view: &CardView) -> String {
        let parts: Vec<String> = self
            .legal
            .as_slice()
            .iter()
            .map(|a| format!("{{\"index\":{},\"action\":{}}}", view.index(*a), self.g.normalize(*a)))
            .collect();
        format!("[{}]", parts.join(","))
    }
}

impl EnvCore for GravyEnv {
    const OBS_DIM: usize = obs::OBS_DIM;
    const COBS_DIM: usize = obs::COBS_DIM;
    const N_ACTIONS: usize = ENGINE_N_ACTIONS;
    type Cfg = GravyCfg;

    fn obs_dim(cfg: &GravyCfg) -> usize {
        obs::obs_dim(&cfg.view)
    }
    fn cobs_dim(cfg: &GravyCfg) -> usize {
        obs::cobs_dim(&cfg.view)
    }
    fn n_actions(cfg: &GravyCfg) -> usize {
        cfg.view.n_actions()
    }

    fn blank(cfg: &GravyCfg) -> Self {
        GravyEnv { g: Game::new(&cfg.base, 0), legal: ActionList::default(), decisions: 0, truncated: false, trunc_winner: 2, deck_ids: [0; 2] }
    }

    fn reset(&mut self, cfg: &GravyCfg, seed: u64) {
        self.reset_at(cfg, seed, usize::MAX, 0, 0)
    }

    fn reset_at(&mut self, cfg: &GravyCfg, seed: u64, env: usize, slot: u64, episode: u64) {
        self.g = Game::new(&cfg.base, seed);
        // デッキの選択（席ごとに独立。固定があればそれ）。乱数は切り混ぜとは別の系列
        let mut drng = Rng::new(splitmix64(seed ^ 0x6465_636b_7069_636b));
        let mut feat = 0u32;
        for k in 0..2 {
            let pool = &cfg.pools[k];
            let fixed = cfg.assign[k].get(env).copied().unwrap_or(-1);
            let idx = if fixed >= 0 { fixed as usize } else { pool.pick(&mut drng) };
            self.g.p[k] = pool.players[idx];
            self.deck_ids[k] = pool.ids[idx];
            feat |= pool.feat[idx];
        }
        self.g.feat = feat;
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
        let coin = (rng.next() & 1) as u8;
        let first = if cfg.alternate_first { ((slot.wrapping_add(episode)) & 1) as u8 } else { coin };
        self.g.first = first;
        self.g.current = first;
        self.g.main = first;
        self.decisions = 0;
        self.truncated = false;
        self.trunc_winner = 2;
        self.advance();
    }

    fn action_card(&self, cfg: &GravyCfg, idx: usize) -> i32 {
        use gravy_engine::types::*;
        let Some(a) = self.legal.as_slice().iter().find(|a| cfg.view.index(**a) == idx) else { return -1 };
        let me = self.g.to_act() as usize;
        let arg = a.arg() as usize;
        let c = match a.kind() {
            A_HAND | A_ITEM | A_GRAVE | A_TO_ARS | A_PDECK => a.card(),
            A_EQUIP => self.g.p[me].chr.get(arg).map(|e| e.card).unwrap_or(0),
            A_ALLY => self.g.p[me].allies.get(arg).map(|x| x.card).unwrap_or(0),
            A_ARS_PLAY => self.g.p[me].arsenal,
            // 裏向きで出る「デッキの上を破壊」は行動番号にカードを持たない（legal.rs opt_action_card）。集計用には実際の上のカード
            A_CHOOSE if a.zone() == Z_MYDECK && a.card() == 0 => self.g.p[me].deck.as_slice().first().copied().unwrap_or(0),
            A_CHOOSE => a.card(),
            A_ALT => a.card(), // v2: 状態の違う同名の 2 組目以降（効果の選択では効果のカード）
            A_TARGET => {
                if arg == 0 {
                    self.g.p[1 - me].chr[0].card
                } else {
                    self.g.p[1 - me].allies.get(arg - 1).map(|x| x.card).unwrap_or(0)
                }
            }
            _ => 0,
        };
        if c == 0 {
            -1
        } else {
            c as i32
        }
    }

    fn tag(&self) -> ([i32; 2], u8) {
        (self.deck_ids, self.g.first)
    }

    #[inline]
    fn to_act(&self) -> u8 {
        self.g.to_act()
    }

    #[inline]
    fn winner(&self) -> Option<u8> {
        match self.g.winner() {
            Some(w) => Some(w),
            None if self.truncated => Some(self.trunc_winner),
            None => None,
        }
    }

    #[inline]
    fn write_obs(&self, cfg: &GravyCfg, o: &mut [u8], c: &mut [u8], mask: &mut [u8]) {
        let p = self.g.to_act();
        let v = &cfg.view;
        obs::write_policy_obs_view(&self.g, p, v, o);
        obs::write_critic_extra_view(&self.g, p, v, c);
        mask.fill(0);
        for a in self.legal.as_slice() {
            mask[v.index(*a)] = 1;
        }
    }

    #[inline]
    fn step_auto(&mut self, cfg: &GravyCfg, idx: usize) {
        let a: Action = match self.legal.as_slice().iter().find(|a| cfg.view.index(**a) == idx) {
            Some(a) => *a,
            None => panic!("マスクにない行動 {idx}（VecEnv がマスクで確かめているはず）"),
        };
        self.g.step(a);
        self.decisions += 1;
        self.advance();
        if !self.g.is_over() && (self.decisions >= cfg.max_decisions || self.rounds_up(cfg)) {
            self.truncated = true;
            let (l0, l1) = (self.g.p[0].life, self.g.p[1].life);
            self.trunc_winner = if !cfg.life_win || l0 == l1 {
                2
            } else if l0 > l1 {
                0
            } else {
                1
            };
            self.legal.clear();
        }
    }

    fn truncated(&self) -> bool {
        self.truncated && !self.g.is_over()
    }

    fn determinized_obs(&self, cfg: &GravyCfg, viewer: u8, seed: u64, o: &mut [u8], c: &mut [u8]) -> bool {
        let mut h = self.g; // Copy の POD。元の局は変えない
        h.determinize(viewer, seed);
        obs::write_policy_obs_view(&h, viewer, &cfg.view, o);
        obs::write_critic_extra_view(&h, viewer, &cfg.view, c);
        true
    }

    fn determinize(&mut self, viewer: u8, seed: u64) -> bool {
        self.g.determinize(viewer, seed);
        if !self.g.is_over() {
            // 相手の待ちのアクションが取り消されうるので合法手を数え直す（判断点は進めない）
            self.g.legal(&mut self.legal);
        }
        true
    }

    fn turns(&self) -> u32 {
        self.g.turn_no as u32
    }

    fn describe(&self, cfg: &GravyCfg) -> String {
        let g = &self.g;
        let p = g.to_act() as usize;
        format!(
            "{{\"seat\":{},\"phase\":\"{}\",\"turn\":{},\"main\":{},\"life\":[{},{}],\"hand\":[{},{}],\"deck\":[{},{}],\"res\":[{},{}],\"ap\":{},\"decisions\":{},\"winner\":{},\"truncated\":{},\"grave_down\":[{},{}],\"snapshot\":{},\"legal\":{}}}",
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
            // 席ごとの墓地の各カードが裏向きか（snapshot の grave と同じ並び。公開情報。表示用）
            grave_down_json(&g.p[0]),
            grave_down_json(&g.p[1]),
            g.snapshot(),
            self.legal_json(&cfg.view)
        )
    }
}

fn grave_down_json(p: &Player) -> String {
    let v: Vec<&str> = p.grave.iter_down().map(|(_, d)| if d { "true" } else { "false" }).collect();
    format!("[{}]", v.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{pick_uniform, VecCore};

    fn run_one(cfg: &GravyCfg, seed: u64, rseed: u64) -> (u32, Option<u8>, Vec<usize>) {
        let mut e = GravyEnv::blank(cfg);
        e.reset(cfg, seed);
        let (mut o, mut c, mut m) = (vec![0u8; GravyEnv::obs_dim(cfg)], vec![0u8; GravyEnv::cobs_dim(cfg)], vec![0u8; GravyEnv::n_actions(cfg)]);
        let mut rng = rseed | 1;
        let mut hist = Vec::new();
        let mut l = ActionList::default();
        while e.winner().is_none() {
            e.write_obs(cfg, &mut o, &mut c, &mut m);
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

    /// 案 2: デッキのカードだけのビューでも同じ局が同じに進む（ローカル番号は ID 順なので、合法手の番号の並びも全カードと同じ）。
    /// 行動番号はビューの番号で、意味（Action）は同じ。ビューに無いカードのデッキは拒否する。
    #[test]
    fn small_view_same_games() {
        let full = GravyCfg::from_paths(&[DEFAULT_DECK.to_string()], 3000).unwrap();
        let mut small = full.clone();
        let p = &full.pools[0].players[0];
        let ids: Vec<CardId> = p.chr[..p.n_chr as usize].iter().map(|e| e.card).chain(p.deck.as_slice().iter().copied()).collect();
        small.view = CardView::from_ids(&ids).unwrap();
        assert!(GravyEnv::obs_dim(&small) < obs::OBS_DIM && GravyEnv::n_actions(&small) < ENGINE_N_ACTIONS);
        for s in 0..8 {
            let (d1, w1, h1) = run_one(&full, s, s + 3);
            let (d2, w2, h2) = run_one(&small, s, s + 3);
            assert_eq!((d1, w1), (d2, w2));
            for (a, b) in h1.iter().zip(&h2) {
                assert_eq!(full.view.from_index(*a), small.view.from_index(*b));
            }
        }
        let levia = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../data/decks/levia_1207/l01.json")).unwrap();
        assert!(small.set_deck_pool(1, &[levia], None, None, 60).unwrap_err().contains("ビューに無い"));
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

    /// ラウンドの上限: 両者が同じ回数のターンを終えた所で初めて打ち切り、life_win ならライフの多い席の勝ち（同じなら引き分け）。
    #[test]
    fn round_cap_and_life_win() {
        const R: u32 = 4;
        let mut cfg = GravyCfg::from_paths(&[DEFAULT_DECK.to_string()], 100_000).unwrap();
        cfg.max_rounds = R;
        let up = |e: &GravyEnv| {
            let t = e.g.turn_no as u32;
            t > R || (t == R && e.g.main == e.g.first)
        };
        for life_win in [true, false] {
            cfg.life_win = life_win;
            let (mut by_life, mut ties, mut natural) = (0, 0, 0);
            let mut m = vec![0u8; ENGINE_N_ACTIONS];
            let (mut o, mut c) = (vec![0u8; obs::OBS_DIM], vec![0u8; obs::COBS_DIM]);
            for s in 0..300u64 {
                let mut e = GravyEnv::blank(&cfg);
                e.reset(&cfg, s);
                let mut rng = (s + 5) | 1;
                // 手番の入れ替わりを数える（自動で進んだターンは見えないので、下限）
                let (mut turns, mut last_main) = ([0u32; 2], e.g.main);
                while e.winner().is_none() {
                    assert!(!up(&e), "上限に達した局面で判断を求めない（種 {s}）");
                    e.write_obs(&cfg, &mut o, &mut c, &mut m);
                    let a = pick_uniform(&m, &mut rng);
                    e.step_auto(&cfg, a);
                    if e.g.main != last_main {
                        turns[last_main as usize] += 1;
                        last_main = e.g.main;
                    }
                }
                if !e.truncated() {
                    natural += 1;
                    continue;
                }
                assert!(up(&e), "打ち切りはラウンドの上限だけ（判断の上限は遠い。種 {s}）");
                assert!(turns[0] <= R && turns[1] <= R, "どちらの席も {R} 回を超えるターンをしていない: {turns:?}（種 {s}）");
                let (l0, l1) = (e.g.p[0].life, e.g.p[1].life);
                let want = if !life_win || l0 == l1 {
                    2
                } else if l0 > l1 {
                    0
                } else {
                    1
                };
                assert_eq!(e.winner(), Some(want), "ライフ {l0}/{l1}（種 {s}）");
                if want == 2 {
                    ties += 1;
                } else {
                    by_life += 1;
                }
            }
            assert!(natural < 30, "{R} ラウンドで終わる無作為の局は少ない: {natural}");
            if life_win {
                // 無作為の 4 ラウンドではまだ誰も削れていない局（40/40）も多い。勝敗の付く局がまとまって出ることだけ見る
                assert!(by_life > 100 && ties > 0, "勝敗 {by_life}・同点 {ties}");
            } else {
                assert_eq!(by_life, 0);
            }
        }
        // max_rounds = 0（既定）は上限なし
        let cfg0 = GravyCfg::from_paths(&[DEFAULT_DECK.to_string()], 400).unwrap();
        assert!(cfg0.max_rounds == 0 && !cfg0.life_win);
        let (d, w, _) = run_one(&cfg0, 1, 3);
        assert!(w.is_some() && d <= 400);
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
        let (mut did, mut first) = (vec![0i32; 2 * n], vec![0u8; n]);
        let b = crate::core::Bufs {
            obs: o.as_mut_ptr(),
            cobs: c.as_mut_ptr(),
            mask: m.as_mut_ptr(),
            seat: seat.as_mut_ptr(),
            done: done.as_mut_ptr(),
            result: res.as_mut_ptr(),
            ep_len: len.as_mut_ptr(),
            deck_id: did.as_mut_ptr(),
            first: first.as_mut_ptr(),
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
