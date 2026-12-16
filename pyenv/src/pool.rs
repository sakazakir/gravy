//! 先読みの試し打ちの「道の溜まり」（`RolloutPool`）: lookahead/turn.py の TurnSearcher._rollout と同じ意味の試し打ちを、
//! 容量 C 本の道（lane）の枠で進め、終わった道の枠に待ち行列から次の道を詰める（詰め替え）。推論（方策・価値ネット）と
//! 抽選は呼び出し側（Python）がまとめて行い、ここはエンジンを進めて行を出すだけ。
//!
//! 流れ:
//! - `submit`: 根の記録（VecEnv の 1 局分 = ep_count u64 + cur_len i32 + GravyEnv の状態）から、`me` から見て決定化した
//!   世界を n_worlds 個作り（世界 w の種は (プールの種, 根の種, w) から）、(候補 c, 世界 w) の道を待ち行列に入れる（全候補で同じ世界）。
//! - `pump(行動, 価値)`: 前回出した行への答えを受け取り、価値の行は符号（その席 == me なら +、違えば −）を付けて道の値にし、
//!   方策の行は手を進める。空いた枠に待ち行列から道を詰め、その最初の 1 手（候補の手）も同じ回に進める。進めた道ごとに
//!   終局（結果を me から見て）→ 葉（手番の持ち主 owner と違う席が my_turn=1 で判断する局面 → 価値の行）→ 手の数 ≥ max_steps
//!   （→ 価値の行）→ それ以外は方策の行、の順に分ける（turn.py の _rollout と同じ順と意味）。
//! - 方策の行の抽選の種 `key` = H(プールの種, 根の種, 世界 w, その道で何回目の抽選か)。候補 c は入れない（同じ世界の道は
//!   k 回目の判断で同じ雑音 = 共通乱数）。行の並び（バッチの組み方）には依らない。
//!
//! 枠（C 本の GravyEnv）と行の番号の表は最初に確保し、pump の中の 1 手では確保しない（世界の保存は submit のとき、
//! 終わった根の q の配列は根が終わったときだけ確保する）。道は rayon で並列に進める（VecEnv と同じくスレッド数は作るときに決める）。

use crate::core::{splitmix64, EnvCore};
use crate::gravy_adapter::{GravyCfg, GravyEnv};
use gravy_engine::obs;
use rayon::prelude::*;
use std::collections::VecDeque;

/// 局の記録の先頭（ep_count u64 + cur_len i32）。lookahead/turn.py の REC_EXTRA。
pub const REC_EXTRA: usize = 12;

const ST_FREE: u8 = 0;
/// 次の pump で `act` を打つ（詰めたばかりの道は候補の手、方策の行の答えを受けた道は抽選の手）
const ST_STEP: u8 = 1;
/// 方策の行を出して答えを待っている
const ST_WAIT_POL: u8 = 2;
/// 価値の行を出して答えを待っている
const ST_WAIT_VAL: u8 = 3;
/// 詰めたばかり（次の並列の段で世界を写してから候補の手を打つ）
const ST_FILL: u8 = 4;

/// 1 手進めた後の分類（並列の段で書き、直列の段で行に並べる）
const EV_POL: u8 = 0;
const EV_TERM: u8 = 1;
const EV_LEAF: u8 = 2;
const EV_CAP: u8 = 3;

#[derive(Clone, Copy)]
struct Lane {
    env: GravyEnv,
    st: u8,
    ev: u8,
    me: u8,
    owner: u8,
    /// 価値の行を出したときの手番の席（答えの符号に使う）
    seat: u8,
    /// 根の枠の番号
    root: u32,
    c: u32,
    w: u32,
    /// この道で打った手の数（候補の手を含む。max_steps と比べる）
    depth: u32,
    /// この道で出した方策の行の数（抽選の種の k）
    k: u32,
    max_steps: u32,
    act: usize,
    /// 終局の値（me から見て）
    term: f32,
    /// 抽選の種の元（根ごと。H(プールの種, 根の種)）
    rs: u64,
}


struct Root {
    rid: u64,
    worlds: Vec<GravyEnv>,
    cands: Vec<i64>,
    n: usize,
    me: u8,
    owner: u8,
    rs: u64,
    max_steps: u32,
    /// (c, w) ごとの値（c 主、w 従）
    vals: Vec<f32>,
    remaining: usize,
}

/// 終わった根: (rid, 候補ごとの q（世界の平均）, 道ごとの値（c 主、w 従）)
pub type DoneRoot = (u64, Vec<f64>, Vec<f32>);

/// 集計（計測・確認用）
#[derive(Clone, Copy, Default, Debug)]
pub struct PoolStats {
    /// 道の手の合計（候補の手を含む）
    pub lane_steps: u64,
    pub leaves_value: u64,
    pub leaves_terminal: u64,
    pub leaves_cap: u64,
    pub lanes_done: u64,
    /// 終わった道の手の数の合計（depth_sum / lanes_done = 平均の深さ）
    pub depth_sum: u64,
    pub roots_done: u64,
    pub pumps: u64,
    pub pol_rows: u64,
    pub val_rows: u64,
    /// pump と行の書き込み（Rust 側）の時間の合計（秒）
    pub sec: f64,
}

pub struct LanePool {
    cfg: GravyCfg,
    seed: u64,
    lanes: Vec<Lane>,
    roots: Vec<Root>,
    free_roots: Vec<u32>,
    queue: VecDeque<(u32, u32, u32)>,
    next_rid: u64,
    /// 前回の pump で出した方策の行・価値の行の道の番号（行の順）
    pol_rows: Vec<u32>,
    val_rows: Vec<u32>,
    in_lanes: usize,
    pub stats: PoolStats,
    tp: rayon::ThreadPool,
    /// write_csr の 1 段目（密な観測）の置き場所（capacity × OBS、最初に確保）
    scratch: Vec<u8>,
    /// write_csr の 1 段目で拾った非零（行ごとに SP_CAP まで。溢れた行は 2 段目で密な方から拾い直す）
    sp_cols: Vec<u16>,
    sp_vals: Vec<u8>,
}

/// write_csr の行ごとの非零の仮置きの上限（観測の非零は平均約 120、最大 189 を見た）
const SP_CAP: usize = 512;

/// 密な行の非零を (列, 値) で f に渡す。8 バイトずつ見て 0 の語を飛ばす（非零は約 2%）。
#[inline]
fn for_nonzero(o: &[u8], mut f: impl FnMut(usize, u8)) {
    let mut base = 0usize;
    let mut it = o.chunks_exact(8);
    for ch in &mut it {
        if u64::from_ne_bytes(ch.try_into().unwrap()) != 0 {
            for (j, &x) in ch.iter().enumerate() {
                if x != 0 {
                    f(base + j, x);
                }
            }
        }
        base += 8;
    }
    for (j, &x) in it.remainder().iter().enumerate() {
        if x != 0 {
            f(base + j, x);
        }
    }
}

/// 生のポインタを rayon の中で行ごとの別々の範囲に書くための包み（範囲は ptr の前置和で重ならない）
#[derive(Clone, Copy)]
struct SendPtr<T>(*mut T);
unsafe impl<T> Send for SendPtr<T> {}
unsafe impl<T> Sync for SendPtr<T> {}

/// write_csr の出力先（Python が最初に確保して使い回す。pinned のメモリーでもよい）
pub struct CsrBufs<'a> {
    /// 方策の行の観測の非零: 列（u16）と値。行 i は ptr[i]..ptr[i+1]
    pub cols: &'a mut [u16],
    pub vals: &'a mut [u8],
    pub ptr: &'a mut [i32],
    /// 方策の行の合法手（昇順）。行 i は lptr[i]..lptr[i+1]
    pub lact: &'a mut [u16],
    pub lptr: &'a mut [i32],
    pub keys: &'a mut [u64],
    pub own: &'a mut [u8],
    pub rid: &'a mut [u64],
    /// 価値の行は密（少ない）
    pub vobs: &'a mut [u8],
    pub vcobs: &'a mut [u8],
}

#[inline]
fn root_mix(pool_seed: u64, root_seed: u64) -> u64 {
    splitmix64(pool_seed ^ splitmix64(root_seed ^ 0x726f_6f74_0000_0001))
}

/// 世界 w の決定化の種（rs = H(プールの種, 根の種)）
#[inline]
pub fn world_seed(rs: u64, w: u32) -> u64 {
    splitmix64(rs ^ splitmix64(0x776f_726c_6400_0000 ^ w as u64))
}

/// 方策の行の抽選の種（世界 w、その道で k 回目（0 から）の抽選）。候補は入れない。
#[inline]
pub fn pol_key(rs: u64, w: u32, k: u32) -> u64 {
    splitmix64(splitmix64(rs.wrapping_add(0x6b65_7900_0000_0000) ^ splitmix64(w as u64)) ^ k as u64)
}

/// 葉か: 手番の持ち主 owner と違う席が my_turn=1（obs.rs の my_turn = (main == 見る席)）で判断する局面。
#[inline]
fn is_leaf(e: &GravyEnv, owner: u8) -> bool {
    let s = e.g.to_act();
    e.g.main == s && s != owner
}

impl LanePool {
    pub fn new(capacity: usize, n_threads: usize, seed: u64, cfg: GravyCfg) -> Result<Self, String> {
        if capacity == 0 || n_threads == 0 {
            return Err("capacity と n_threads は 1 以上".into());
        }
        if capacity > u32::MAX as usize {
            return Err("capacity が大きすぎる".into());
        }
        let lane = Lane {
            env: GravyEnv::blank(&cfg),
            st: ST_FREE,
            ev: 0,
            me: 0,
            owner: 0,
            seat: 0,
            root: 0,
            c: 0,
            w: 0,
            depth: 0,
            k: 0,
            max_steps: 0,
            act: 0,
            term: 0.0,
            rs: 0,
        };
        let tp = rayon::ThreadPoolBuilder::new().num_threads(n_threads).build().map_err(|e| e.to_string())?;
        let od = GravyEnv::obs_dim(&cfg);
        Ok(LanePool {
            cfg,
            seed,
            lanes: vec![lane; capacity],
            roots: Vec::new(),
            free_roots: Vec::new(),
            queue: VecDeque::new(),
            next_rid: 0,
            pol_rows: Vec::with_capacity(capacity),
            val_rows: Vec::with_capacity(capacity),
            in_lanes: 0,
            stats: PoolStats::default(),
            tp,
            scratch: vec![0u8; capacity * od],
            sp_cols: vec![0u16; capacity * SP_CAP],
            sp_vals: vec![0u8; capacity * SP_CAP],
        })
    }

    /// (観測, critic の追加, 行動番号) の数（設定のビューで決まる）。
    pub fn dims(&self) -> (usize, usize, usize) {
        (GravyEnv::obs_dim(&self.cfg), GravyEnv::cobs_dim(&self.cfg), GravyEnv::n_actions(&self.cfg))
    }

    pub fn cfg(&self) -> &GravyCfg {
        &self.cfg
    }

    /// 設定（デッキの集合を変えるため。ビューは変えない）。
    pub fn cfg_mut(&mut self) -> &mut GravyCfg {
        &mut self.cfg
    }

    pub fn capacity(&self) -> usize {
        self.lanes.len()
    }

    /// 待ち行列 + 枠の中の道の数
    pub fn pending(&self) -> usize {
        self.queue.len() + self.in_lanes
    }

    /// 前回の pump が出した (方策の行の数, 価値の行の数)
    pub fn rows(&self) -> (usize, usize) {
        (self.pol_rows.len(), self.val_rows.len())
    }

    /// 根を受け付けて rid（0 から振る通し番号）を返す。rec は VecEnv の 1 局分の記録（ep_count u64 + cur_len i32 + 状態。
    /// lookahead.turn.split_records の形）。base_seed は 8 バイト（試し打ちの中で次の局を始めないので使わない。形だけ確かめる）。
    #[allow(clippy::too_many_arguments)]
    pub fn submit(
        &mut self,
        rec: &[u8],
        base_seed: &[u8],
        me: u8,
        owner: u8,
        cands: &[i64],
        n_worlds: usize,
        seed: u64,
        max_steps: u32,
        oracle: bool,
        world_seeds: Option<&[u64]>,
    ) -> Result<u64, String> {
        if let Some(ws) = world_seeds {
            if ws.len() != n_worlds {
                return Err(format!("world_seeds の長さ {} != n_worlds {n_worlds}", ws.len()));
            }
        }
        let sz = std::mem::size_of::<GravyEnv>();
        if rec.len() != REC_EXTRA + sz {
            return Err(format!("rec の長さ {} != {}（ep_count + cur_len + 状態 {sz}）", rec.len(), REC_EXTRA + sz));
        }
        if base_seed.len() != 8 {
            return Err(format!("base_seed は 8 バイト（{}）", base_seed.len()));
        }
        if me > 1 || owner > 1 {
            return Err("me と owner は 0 か 1".into());
        }
        if cands.is_empty() || n_worlds == 0 {
            return Err("候補と世界は 1 つ以上".into());
        }
        if max_steps == 0 {
            return Err("max_steps は 1 以上".into());
        }
        if n_worlds > u32::MAX as usize || cands.len() > u32::MAX as usize {
            return Err("候補・世界が多すぎる".into());
        }
        let mut base = GravyEnv::blank(&self.cfg);
        // 安全性: GravyEnv は固定長の POD（gravy_adapter.rs の静的な確認）。VecCore::load_state と同じ写し方。
        unsafe {
            std::ptr::copy_nonoverlapping(rec[REC_EXTRA..].as_ptr(), &mut base as *mut GravyEnv as *mut u8, sz);
        }
        if base.winner().is_some() {
            return Err("終局した局面は根にできない".into());
        }
        let rs = root_mix(self.seed, seed);
        let slot = match self.free_roots.pop() {
            Some(s) => s,
            None => {
                self.roots.push(Root {
                    rid: 0,
                    worlds: Vec::new(),
                    cands: Vec::new(),
                    n: 0,
                    me: 0,
                    owner: 0,
                    rs: 0,
                    max_steps: 0,
                    vals: Vec::new(),
                    remaining: 0,
                });
                (self.roots.len() - 1) as u32
            }
        };
        let r = &mut self.roots[slot as usize];
        r.worlds.clear();
        for w in 0..n_worlds {
            let mut e = base;
            // turn.py の _determinize と同じ（GravyEnv::determinize = Game::determinize + 合法手の数え直し）。
            // oracle は診断専用（本物の隠れ情報で試し打ちして天井を測る。対局の数字・既定の動きには使わない）。
            if !oracle {
                // world_seeds があれば世界 w の決定化の種はそれ（手札の推理で選び直した世界）。無ければ (根の種, w) から
                e.determinize(me, world_seeds.map_or_else(|| world_seed(rs, w as u32), |ws| ws[w]));
            }
            for &a in cands {
                if a < 0 || !e.legal.as_slice().iter().any(|x| self.cfg.view.index(*x) as i64 == a) {
                    r.worlds.clear();
                    self.free_roots.push(slot);
                    return Err(format!("候補 {a} が世界 {w} で合法でない"));
                }
            }
            r.worlds.push(e);
        }
        let rid = self.next_rid;
        self.next_rid += 1;
        r.rid = rid;
        r.cands.clear();
        r.cands.extend_from_slice(cands);
        r.n = n_worlds;
        r.me = me;
        r.owner = owner;
        r.rs = rs;
        r.max_steps = max_steps;
        r.vals.clear();
        r.vals.resize(cands.len() * n_worlds, 0.0);
        r.remaining = cands.len() * n_worlds;
        for c in 0..cands.len() {
            for w in 0..n_worlds {
                self.queue.push_back((slot, c as u32, w as u32));
            }
        }
        Ok(rid)
    }

    /// 道 l を値 v（me から見て）で終える。根の道が全部終われば done に積む。
    fn finish_lane(&mut self, l: usize, v: f32, done: &mut Vec<DoneRoot>) {
        let ln = &mut self.lanes[l];
        ln.st = ST_FREE;
        self.in_lanes -= 1;
        self.stats.lanes_done += 1;
        self.stats.depth_sum += ln.depth as u64;
        let (slot, c, w) = (ln.root as usize, ln.c as usize, ln.w as usize);
        let r = &mut self.roots[slot];
        r.vals[c * r.n + w] = v;
        r.remaining -= 1;
        if r.remaining == 0 {
            let q: Vec<f64> = (0..r.cands.len()).map(|c| r.vals[c * r.n..(c + 1) * r.n].iter().map(|&x| x as f64).sum::<f64>() / r.n as f64).collect();
            done.push((r.rid, q, r.vals.clone()));
            self.stats.roots_done += 1;
            self.free_roots.push(slot as u32);
        }
    }

    /// 前回の行への答えを受け取り、道を進め、新しい行を決める（行の中身は `write_rows` で書く）。終わった根を done に積む。
    /// actions: 方策の行ごとの手（前回と同じ順・長さ）。values: 価値の行ごとの価値ネットの生の出力（その局面の手番の席から見た値）。
    /// 非合法な手・長さの違いはエラー（そのときは何も変えない）。
    pub fn pump(&mut self, actions: &[i64], values: &[f32], done: &mut Vec<DoneRoot>) -> Result<(usize, usize), String> {
        let t0 = std::time::Instant::now();
        if actions.len() != self.pol_rows.len() || values.len() != self.val_rows.len() {
            return Err(format!(
                "答えの長さが違う: 手 {} (行 {}), 価値 {} (行 {})",
                actions.len(),
                self.pol_rows.len(),
                values.len(),
                self.val_rows.len()
            ));
        }
        for (i, &a) in actions.iter().enumerate() {
            let ln = &self.lanes[self.pol_rows[i] as usize];
            if a < 0 || !ln.env.legal.as_slice().iter().any(|x| self.cfg.view.index(*x) as i64 == a) {
                return Err(format!("方策の行 {i} の手 {a} が合法でない"));
            }
        }
        if let Some(i) = values.iter().position(|v| !v.is_finite()) {
            return Err(format!("価値の行 {i} が有限でない"));
        }
        // 価値の答え: 符号を付けて道を終える
        for i in 0..values.len() {
            let l = self.val_rows[i] as usize;
            let ln = &self.lanes[l];
            let v = if ln.seat == ln.me { values[i] } else { -values[i] };
            self.finish_lane(l, v, done);
        }
        // 方策の答え: 次の段で打つ
        for i in 0..actions.len() {
            let ln = &mut self.lanes[self.pol_rows[i] as usize];
            ln.act = actions[i] as usize;
            ln.k += 1;
            ln.st = ST_STEP;
        }
        self.pol_rows.clear();
        self.val_rows.clear();
        // 詰めて進める。終局ですぐ空いた枠には、待ち行列が尽きるまで詰め直す。
        loop {
            let mut filled = 0usize;
            if !self.queue.is_empty() {
                for l in 0..self.lanes.len() {
                    if self.lanes[l].st != ST_FREE {
                        continue;
                    }
                    let Some((slot, c, w)) = self.queue.pop_front() else { break };
                    let r = &self.roots[slot as usize];
                    let ln = &mut self.lanes[l];
                    ln.st = ST_FILL;
                    ln.root = slot;
                    ln.c = c;
                    ln.w = w;
                    ln.me = r.me;
                    ln.owner = r.owner;
                    ln.rs = r.rs;
                    ln.max_steps = r.max_steps;
                    ln.depth = 0;
                    ln.k = 0;
                    ln.act = r.cands[c as usize] as usize;
                    self.in_lanes += 1;
                    filled += 1;
                }
            }
            self.step_lanes();
            let mut freed = 0usize;
            for l in 0..self.lanes.len() {
                let st = self.lanes[l].st;
                if st != ST_STEP && st != ST_FILL {
                    continue;
                }
                self.stats.lane_steps += 1;
                match self.lanes[l].ev {
                    EV_TERM => {
                        self.stats.leaves_terminal += 1;
                        let v = self.lanes[l].term;
                        self.finish_lane(l, v, done);
                        freed += 1;
                    }
                    EV_LEAF | EV_CAP => {
                        if self.lanes[l].ev == EV_LEAF {
                            self.stats.leaves_value += 1;
                        } else {
                            self.stats.leaves_cap += 1;
                        }
                        let ln = &mut self.lanes[l];
                        ln.seat = ln.env.g.to_act();
                        ln.st = ST_WAIT_VAL;
                        self.val_rows.push(l as u32);
                    }
                    _ => {
                        self.lanes[l].st = ST_WAIT_POL;
                        self.pol_rows.push(l as u32);
                    }
                }
            }
            if freed == 0 || self.queue.is_empty() || filled == 0 {
                break;
            }
        }
        self.stats.pumps += 1;
        self.stats.pol_rows += self.pol_rows.len() as u64;
        self.stats.val_rows += self.val_rows.len() as u64;
        self.stats.sec += t0.elapsed().as_secs_f64();
        Ok((self.pol_rows.len(), self.val_rows.len()))
    }

    /// ST_FILL（世界を写して候補の手）と ST_STEP（抽選の手）の道を並列に 1 手進め、分類する。
    fn step_lanes(&mut self) {
        let roots = &self.roots;
        let cfg = &self.cfg;
        let lanes = &mut self.lanes;
        let chunk = (lanes.len() / (self.tp.current_num_threads() * 4)).max(8);
        self.tp.install(|| {
            lanes.par_chunks_mut(chunk).for_each(|ls| {
                for ln in ls.iter_mut() {
                    if ln.st == ST_FILL {
                        ln.env = roots[ln.root as usize].worlds[ln.w as usize];
                    } else if ln.st != ST_STEP {
                        continue;
                    }
                    ln.env.step_auto(cfg, ln.act);
                    ln.depth += 1;
                    ln.ev = if let Some(w) = ln.env.winner() {
                        // turn.py: 結果（席 0 から見た +1/-1/0）を me から見た値に
                        ln.term = if w == 2 {
                            0.0
                        } else if w == ln.me {
                            1.0
                        } else {
                            -1.0
                        };
                        EV_TERM
                    } else if is_leaf(&ln.env, ln.owner) {
                        EV_LEAF
                    } else if ln.depth >= ln.max_steps {
                        EV_CAP
                    } else {
                        EV_POL
                    };
                }
            });
        });
    }

    /// 前回の pump が決めた行を書く。pol_obs (P, OBS)、pol_mask (P, A)、pol_key (P)、val_obs (V, OBS)、val_cobs (V, COBS)。
    pub fn write_rows(&self, pol_obs: &mut [u8], pol_mask: &mut [u8], pol_key: &mut [u64], val_obs: &mut [u8], val_cobs: &mut [u8]) {
        let (od, cd, ad) = self.dims();
        let view = &self.cfg.view;
        let (p, v) = self.rows();
        assert!(pol_obs.len() == p * od && pol_mask.len() == p * ad && pol_key.len() == p);
        assert!(val_obs.len() == v * od && val_cobs.len() == v * cd);
        let lanes = &self.lanes;
        self.tp.install(|| {
            pol_obs
                .par_chunks_mut(od)
                .zip(pol_mask.par_chunks_mut(ad))
                .zip(pol_key.par_iter_mut())
                .zip(self.pol_rows.par_iter())
                .for_each(|(((o, m), k), &l)| {
                    let ln = &lanes[l as usize];
                    let s = ln.env.g.to_act();
                    obs::write_policy_obs_view(&ln.env.g, s, view, o);
                    m.fill(0);
                    for a in ln.env.legal.as_slice() {
                        m[view.index(*a)] = 1;
                    }
                    *k = crate::pool::pol_key(ln.rs, ln.w, ln.k);
                });
            val_obs.par_chunks_mut(od).zip(val_cobs.par_chunks_mut(cd)).zip(self.val_rows.par_iter()).for_each(|((o, c), &l)| {
                let ln = &lanes[l as usize];
                let s = ln.env.g.to_act();
                obs::write_policy_obs_view(&ln.env.g, s, view, o);
                obs::write_critic_extra_view(&ln.env.g, s, view, c);
            });
        });
    }

    /// 根の記録 rec を me から見て seeds で決定化した各世界の、相手の手札側の札（手札 + 裏向きのアーセナル。番号順、0 で埋める）を
    /// out (M × (MAX_HAND+1)) に書く。oracle なら決定化せず本当の札（seeds は 1 つ、値は使わない）。手札の推理の学習・世界の選び直し用。
    pub fn world_hands(&self, rec: &[u8], me: u8, seeds: &[u64], oracle: bool, out: &mut [u8]) -> Result<(), String> {
        let sz = std::mem::size_of::<GravyEnv>();
        let hw = gravy_engine::game::MAX_HAND + 1;
        if rec.len() != REC_EXTRA + sz {
            return Err(format!("rec の長さ {} != {}", rec.len(), REC_EXTRA + sz));
        }
        if me > 1 || out.len() != seeds.len() * hw {
            return Err("me は 0 か 1、out は seeds の数 × (MAX_HAND+1)".into());
        }
        let mut base = GravyEnv::blank(&self.cfg);
        // 安全性: submit と同じ写し方（GravyEnv は固定長の POD）
        unsafe {
            std::ptr::copy_nonoverlapping(rec[REC_EXTRA..].as_ptr(), &mut base as *mut GravyEnv as *mut u8, sz);
        }
        let o = (1 - me) as usize;
        self.tp.install(|| {
            out.par_chunks_mut(hw).zip(seeds.par_iter()).for_each(|(h, &sd)| {
                let mut e = base;
                if !oracle {
                    e.determinize(me, sd);
                }
                let pl = &e.g.p[o];
                h.fill(0);
                let mut n = 0;
                for &c in pl.hand.as_slice() {
                    h[n] = c;
                    n += 1;
                }
                if pl.arsenal != 0 && !pl.arsenal_up {
                    h[n] = pl.arsenal;
                    n += 1;
                }
                h[..n].sort_unstable();
            });
        });
        Ok(())
    }

    /// write_rows の疎な版（転送を軽くする）: 方策の行の観測を非零の (列, 値)、マスクを合法手の番号のリストで書く。
    /// cols・vals・lact の長さが足りなければそれらには書かずに Err((必要な非零の数, 必要な合法手の数)) を返す（ptr・lptr・keys・own・rid は
    /// 書いた後。呼び直しで上書きされる。呼び出し側が広げて呼び直す）。
    /// 何度呼んでも同じ内容（pump の状態を変えない）。Ok((非零の数, 合法手の数))。
    pub fn write_csr(&mut self, b: CsrBufs<'_>) -> Result<(usize, usize), (usize, usize)> {
        let t0 = std::time::Instant::now();
        let (od, cd, _) = self.dims();
        let view = &self.cfg.view;
        let (p, v) = self.rows();
        assert!(b.ptr.len() > p && b.lptr.len() > p && b.keys.len() >= p && b.own.len() >= p && b.rid.len() >= p);
        assert!(b.vobs.len() >= v * od && b.vcobs.len() >= v * cd);
        let lanes = &self.lanes;
        let roots = &self.roots;
        let pol_rows = &self.pol_rows;
        let scratch = &mut self.scratch[..p * od];
        let spc = &mut self.sp_cols[..p * SP_CAP];
        let spv = &mut self.sp_vals[..p * SP_CAP];
        // 1 段目: 密な観測を scratch に書き、非零を仮置きに拾い、行ごとの非零と合法手の数を数える（ptr[i+1], lptr[i+1] に一時的に入れる）
        self.tp.install(|| {
            scratch
                .par_chunks_mut(od)
                .zip(spc.par_chunks_mut(SP_CAP))
                .zip(spv.par_chunks_mut(SP_CAP))
                .zip(b.ptr[1..=p].par_iter_mut())
                .zip(b.lptr[1..=p].par_iter_mut())
                .zip(b.keys[..p].par_iter_mut())
                .zip(b.own[..p].par_iter_mut())
                .zip(b.rid[..p].par_iter_mut())
                .zip(pol_rows.par_iter())
                .for_each(|((((((((o, sc), sv), np_), nl), k), ow), r), &l)| {
                    let ln = &lanes[l as usize];
                    let s = ln.env.g.to_act();
                    obs::write_policy_obs_view(&ln.env.g, s, view, o);
                    let mut n = 0usize;
                    for_nonzero(o, |c, x| {
                        if n < SP_CAP {
                            sc[n] = c as u16;
                            sv[n] = x;
                        }
                        n += 1;
                    });
                    *np_ = n as i32;
                    *nl = ln.env.legal.as_slice().len() as i32;
                    *k = crate::pool::pol_key(ln.rs, ln.w, ln.k);
                    *ow = (s == ln.me) as u8;
                    *r = roots[ln.root as usize].rid;
                });
        });
        b.ptr[0] = 0;
        b.lptr[0] = 0;
        for i in 0..p {
            b.ptr[i + 1] += b.ptr[i];
            b.lptr[i + 1] += b.lptr[i];
        }
        let (nnz, nleg) = (b.ptr[p] as usize, b.lptr[p] as usize);
        if nnz > b.cols.len() || nnz > b.vals.len() || nleg > b.lact.len() {
            return Err((nnz, nleg));
        }
        // 2 段目: 行ごとに自分の範囲へ詰める（範囲は前置和なので重ならない）
        let (pc, pv, pa) = (SendPtr(b.cols.as_mut_ptr()), SendPtr(b.vals.as_mut_ptr()), SendPtr(b.lact.as_mut_ptr()));
        let (ptr, lptr) = (&*b.ptr, &*b.lptr);
        let scratch = &self.scratch[..p * od];
        let (spc, spv) = (&self.sp_cols[..p * SP_CAP], &self.sp_vals[..p * SP_CAP]);
        self.tp.install(|| {
            scratch.par_chunks(od).zip(pol_rows.par_iter()).enumerate().for_each(|(i, (o, &l))| {
                let (pc, pv, pa) = (pc, pv, pa);
                let (s0, n) = (ptr[i] as usize, (ptr[i + 1] - ptr[i]) as usize);
                // 安全性: s0..s0+n はこの行の範囲（前置和）、ほかの行と重ならない
                let (dc, dv) = unsafe { (std::slice::from_raw_parts_mut(pc.0.add(s0), n), std::slice::from_raw_parts_mut(pv.0.add(s0), n)) };
                if n <= SP_CAP {
                    dc.copy_from_slice(&spc[i * SP_CAP..i * SP_CAP + n]);
                    dv.copy_from_slice(&spv[i * SP_CAP..i * SP_CAP + n]);
                } else {
                    let mut j = 0usize;
                    for_nonzero(o, |c, x| {
                        dc[j] = c as u16;
                        dv[j] = x;
                        j += 1;
                    });
                }
                let ln = &lanes[l as usize];
                let mut j = lptr[i] as usize;
                // 合法手は昇順で書く（密なマスクの argmax と同じ並び = 同点なら番号の小さい手）
                let leg = ln.env.legal.as_slice();
                let start = j;
                for x in leg {
                    unsafe {
                        *pa.0.add(j) = view.index(*x) as u16;
                    }
                    j += 1;
                }
                // 安全性: start..j はこの行の範囲
                let sl = unsafe { std::slice::from_raw_parts_mut(pa.0.add(start), j - start) };
                sl.sort_unstable();
            });
            b.vobs[..v * od].par_chunks_mut(od).zip(b.vcobs[..v * cd].par_chunks_mut(cd)).zip(self.val_rows.par_iter()).for_each(
                |((o, c), &l)| {
                    let ln = &lanes[l as usize];
                    let s = ln.env.g.to_act();
                    obs::write_policy_obs_view(&ln.env.g, s, view, o);
                    obs::write_critic_extra_view(&ln.env.g, s, view, c);
                },
            );
        });
        self.stats.sec += t0.elapsed().as_secs_f64();
        Ok((nnz, nleg))
    }

    /// 前回の pump が決めた方策の行ごとに、手番の席が根の me か（1 / 0）と根の rid を書く
    /// （根ごとの設定で、試し打ちの自分の手だけ最大確率にする用）。
    pub fn write_pol_own(&self, own: &mut [u8], rid: &mut [u64]) {
        assert!(own.len() == self.pol_rows.len() && rid.len() == own.len());
        for ((o, r), &l) in own.iter_mut().zip(rid.iter_mut()).zip(self.pol_rows.iter()) {
            let ln = &self.lanes[l as usize];
            *o = (ln.env.g.to_act() == ln.me) as u8;
            *r = self.roots[ln.root as usize].rid;
        }
    }

    /// write_rows と同じで、時間を stats.sec に足す。
    pub fn write_rows_timed(&mut self, pol_obs: &mut [u8], pol_mask: &mut [u8], pol_key: &mut [u64], val_obs: &mut [u8], val_cobs: &mut [u8]) {
        let t0 = std::time::Instant::now();
        self.write_rows(pol_obs, pol_mask, pol_key, val_obs, val_cobs);
        self.stats.sec += t0.elapsed().as_secs_f64();
    }
}

#[cfg(feature = "python")]
pub mod py {
    use super::{CsrBufs, DoneRoot, LanePool};
    use crate::core::{DeckCfg, EnvCore};
    use crate::gravy_adapter::{GravyCfg, GravyEnv};
    use crate::py::FromKw;
    use numpy::{PyArray1, PyArray2, PyArrayMethods, PyReadonlyArray1, PyReadwriteArray1, PyReadwriteArray2};
    use pyo3::exceptions::PyValueError;
    use pyo3::prelude::*;
    use pyo3::types::{PyDict, PyList, PyTuple};

    /// 先読みの試し打ちの道の溜まり（lookahead/pool.py の PoolSearcher が使う）。使い方は pyenv/src/pool.rs の冒頭。
    /// RolloutPool(capacity, n_threads=1, seed=0, **kw)。kw は GravyVecEnv と同じ（decks, max_decisions, max_rounds, life_win）。
    #[pyclass(name = "RolloutPool", module = "gravy_py")]
    pub struct RolloutPool {
        core: LanePool,
        n_threads: usize,
    }

    #[pymethods]
    impl RolloutPool {
        #[classattr]
        const OBS_DIM: usize = GravyEnv::OBS_DIM;
        #[classattr]
        const COBS_DIM: usize = GravyEnv::COBS_DIM;
        #[classattr]
        const N_ACTIONS: usize = GravyEnv::N_ACTIONS;

        #[new]
        #[pyo3(signature = (capacity, n_threads = 1, seed = 0, **kw))]
        fn new(capacity: usize, n_threads: usize, seed: u64, kw: Option<&Bound<'_, PyDict>>) -> PyResult<Self> {
            let cfg = GravyCfg::from_kw(kw)?;
            Ok(RolloutPool { core: LanePool::new(capacity, n_threads, seed, cfg).map_err(PyValueError::new_err)?, n_threads })
        }

        #[getter]
        fn capacity(&self) -> usize {
            self.core.capacity()
        }
        /// この溜まりの観測の長さ（カードのビューで決まる。クラス属性 OBS_DIM は全カードのビューの値）。
        #[getter]
        fn obs_dim(&self) -> usize {
            self.core.dims().0
        }
        #[getter]
        fn cobs_dim(&self) -> usize {
            self.core.dims().1
        }
        #[getter]
        fn n_actions(&self) -> usize {
            self.core.dims().2
        }
        /// カードのビュー（ローカル番号 1.. の順のカードの名前）。
        #[getter]
        fn view(&self) -> Vec<String> {
            self.core.cfg().view.cards().iter().map(|&c| gravy_engine::cards_gen::CARDS[c as usize].id.to_string()).collect()
        }
        #[getter]
        fn n_threads(&self) -> usize {
            self.n_threads
        }

        /// GravyVecEnv.set_deck_pool と同じ引数（試し打ちの中では次の局を始めないので、結果には効かない。口を揃えるため）。
        #[pyo3(signature = (seat, decks, weights = None, ids = None, min_cards = 60))]
        fn set_deck_pool(&mut self, seat: i32, decks: Vec<String>, weights: Option<Vec<f64>>, ids: Option<Vec<i32>>, min_cards: usize) -> PyResult<()> {
            let mut txt = Vec::with_capacity(decks.len());
            for d in decks {
                if d.trim_start().starts_with('{') {
                    txt.push(d);
                } else {
                    txt.push(std::fs::read_to_string(&d).map_err(|e| PyValueError::new_err(format!("{d}: {e}")))?);
                }
            }
            self.core.cfg_mut().set_deck_pool(seat, &txt, weights.as_deref(), ids.as_deref(), min_cards).map_err(PyValueError::new_err)
        }

        /// 根を受け付けて rid を返す（下の LanePool::submit）。cands は int64 の 1 次元。
        #[allow(clippy::too_many_arguments)]
        #[pyo3(signature = (rec, base_seed, me, owner, cands, n_worlds, seed, max_steps = 200, oracle = false, world_seeds = None))]
        fn submit(
            &mut self,
            py: Python<'_>,
            rec: &[u8],
            base_seed: &[u8],
            me: u8,
            owner: u8,
            cands: PyReadonlyArray1<'_, i64>,
            n_worlds: usize,
            seed: u64,
            max_steps: u32,
            oracle: bool,
            world_seeds: Option<PyReadonlyArray1<'_, u64>>,
        ) -> PyResult<u64> {
            let c = cands.as_slice().map_err(|_| PyValueError::new_err("cands は連続した int64"))?.to_vec();
            let ws: Option<Vec<u64>> = match world_seeds {
                Some(a) => Some(a.as_slice().map_err(|_| PyValueError::new_err("world_seeds は連続した uint64"))?.to_vec()),
                None => None,
            };
            let core = &mut self.core;
            py.detach(|| core.submit(rec, base_seed, me, owner, &c, n_worlds, seed, max_steps, oracle, ws.as_deref())).map_err(PyValueError::new_err)
        }

        /// 前回の行への答え（pol_actions int64 (P,)、values float32 (V,)。最初は空）を渡して道を進め、dict を返す:
        /// pol_obs u8 (P, OBS)、pol_mask u8 (P, A)、pol_key u64 (P,)、pol_own u8 (P,)（手番 == 根の me）、pol_rid u64 (P,)、val_obs u8 (V, OBS)、val_cobs u8 (V, COBS)、
        /// done [(rid, q float64 (K,), v float32 (K*N,))]。配列は呼ぶたびに新しく作る（次の pump で書き換わらない）。
        fn pump<'py>(&mut self, py: Python<'py>, pol_actions: PyReadonlyArray1<'_, i64>, values: PyReadonlyArray1<'_, f32>) -> PyResult<Bound<'py, PyDict>> {
            let a = pol_actions.as_slice().map_err(|_| PyValueError::new_err("pol_actions は連続した int64"))?;
            let v = values.as_slice().map_err(|_| PyValueError::new_err("values は連続した float32"))?;
            let mut done: Vec<DoneRoot> = Vec::new();
            let core = &mut self.core;
            let (p, nv) = py.detach(|| core.pump(a, v, &mut done)).map_err(PyValueError::new_err)?;
            let (od, cd, ad) = self.core.dims();
            let po = PyArray2::<u8>::zeros(py, [p, od], false);
            let pm = PyArray2::<u8>::zeros(py, [p, ad], false);
            let pk = PyArray1::<u64>::zeros(py, [p], false);
            let vo = PyArray2::<u8>::zeros(py, [nv, od], false);
            let vc = PyArray2::<u8>::zeros(py, [nv, cd], false);
            {
                // 安全性: 作ったばかりの配列で、ほかに参照が無い。
                let (s_po, s_pm, s_pk, s_vo, s_vc) =
                    unsafe { (po.as_slice_mut()?, pm.as_slice_mut()?, pk.as_slice_mut()?, vo.as_slice_mut()?, vc.as_slice_mut()?) };
                let core = &mut self.core;
                py.detach(|| core.write_rows_timed(s_po, s_pm, s_pk, s_vo, s_vc));
            }
            let d = PyDict::new(py);
            d.set_item("pol_obs", po)?;
            d.set_item("pol_mask", pm)?;
            d.set_item("pol_key", pk)?;
            d.set_item("val_obs", vo)?;
            d.set_item("val_cobs", vc)?;
            let own = PyArray1::<u8>::zeros(py, [p], false);
            let prid = PyArray1::<u64>::zeros(py, [p], false);
            // 安全性: 作ったばかりの配列で、ほかに参照が無い。
            self.core.write_pol_own(unsafe { own.as_slice_mut()? }, unsafe { prid.as_slice_mut()? });
            d.set_item("pol_own", own)?;
            d.set_item("pol_rid", prid)?;
            let lst = PyList::empty(py);
            for (rid, q, vv) in done {
                lst.append(PyTuple::new(py, [rid.into_pyobject(py)?.into_any(), PyArray1::from_vec(py, q).into_any(), PyArray1::from_vec(py, vv).into_any()])?)?;
            }
            d.set_item("done", lst)?;
            Ok(d)
        }

        /// 決定化した各世界の相手の手札側の札（uint8 (M, MAX_HAND+1)、番号順、0 で埋める）。oracle=True なら本当の札（seeds は 1 つ）。
        #[pyo3(signature = (rec, me, seeds, oracle = false))]
        fn world_hands<'py>(&self, py: Python<'py>, rec: &[u8], me: u8, seeds: PyReadonlyArray1<'_, u64>, oracle: bool) -> PyResult<Bound<'py, PyArray2<u8>>> {
            let sd = seeds.as_slice().map_err(|_| PyValueError::new_err("seeds は連続した uint64"))?.to_vec();
            let hw = gravy_engine::game::MAX_HAND + 1;
            let mut out = vec![0u8; sd.len() * hw];
            let core = &self.core;
            py.detach(|| core.world_hands(rec, me, &sd, oracle, &mut out)).map_err(PyValueError::new_err)?;
            Ok(PyArray1::from_vec(py, out).reshape([sd.len(), hw])?)
        }

        /// pump の速い版の 1 段目: 答えを渡して道を進めるだけ（行は write_csr で書く）。(方策の行の数, 価値の行の数, done)。
        fn pump_only<'py>(&mut self, py: Python<'py>, pol_actions: PyReadonlyArray1<'_, i64>, values: PyReadonlyArray1<'_, f32>) -> PyResult<(usize, usize, Bound<'py, PyList>)> {
            let a = pol_actions.as_slice().map_err(|_| PyValueError::new_err("pol_actions は連続した int64"))?;
            let v = values.as_slice().map_err(|_| PyValueError::new_err("values は連続した float32"))?;
            let mut done: Vec<DoneRoot> = Vec::new();
            let core = &mut self.core;
            let (p, nv) = py.detach(|| core.pump(a, v, &mut done)).map_err(PyValueError::new_err)?;
            let lst = PyList::empty(py);
            for (rid, q, vv) in done {
                lst.append(PyTuple::new(py, [rid.into_pyobject(py)?.into_any(), PyArray1::from_vec(py, q).into_any(), PyArray1::from_vec(py, vv).into_any()])?)?;
            }
            Ok((p, nv, lst))
        }

        /// pump_only の後に、前回決めた行を呼び出し側の配列（使い回す。pinned でもよい）へ疎な形で書く:
        /// cols u16・vals u8（方策の行の観測の非零、行 i は ptr[i]..ptr[i+1]）、ptr i32 (≥P+1)、lact u16（合法手の昇順）、lptr i32 (≥P+1)、
        /// keys u64・own u8・rid u64 (≥P)、vobs u8 (≥V, OBS)、vcobs u8 (≥V, COBS)。
        /// 戻り値 (ok, 非零の数, 合法手の数)。ok=False なら長さが足りず何も書いていない（広げて呼び直す）。
        #[allow(clippy::too_many_arguments)]
        fn write_csr(
            &mut self,
            py: Python<'_>,
            mut cols: PyReadwriteArray1<'_, u16>,
            mut vals: PyReadwriteArray1<'_, u8>,
            mut ptr: PyReadwriteArray1<'_, i32>,
            mut lact: PyReadwriteArray1<'_, u16>,
            mut lptr: PyReadwriteArray1<'_, i32>,
            mut keys: PyReadwriteArray1<'_, u64>,
            mut own: PyReadwriteArray1<'_, u8>,
            mut rid: PyReadwriteArray1<'_, u64>,
            mut vobs: PyReadwriteArray2<'_, u8>,
            mut vcobs: PyReadwriteArray2<'_, u8>,
        ) -> PyResult<(bool, usize, usize)> {
            let e = |_| PyValueError::new_err("write_csr の配列は連続していること");
            let b = CsrBufs {
                cols: cols.as_slice_mut().map_err(e)?,
                vals: vals.as_slice_mut().map_err(e)?,
                ptr: ptr.as_slice_mut().map_err(e)?,
                lact: lact.as_slice_mut().map_err(e)?,
                lptr: lptr.as_slice_mut().map_err(e)?,
                keys: keys.as_slice_mut().map_err(e)?,
                own: own.as_slice_mut().map_err(e)?,
                rid: rid.as_slice_mut().map_err(e)?,
                vobs: vobs.as_slice_mut().map_err(e)?,
                vcobs: vcobs.as_slice_mut().map_err(e)?,
            };
            let (p, v) = self.core.rows();
            if b.ptr.len() <= p || b.lptr.len() <= p || b.keys.len() < p || b.own.len() < p || b.rid.len() < p
                || b.vobs.len() < v * self.core.dims().0 || b.vcobs.len() < v * self.core.dims().1
            {
                return Err(PyValueError::new_err(format!("write_csr の配列が行の数（方策 {p}、価値 {v}）より短い")));
            }
            let core = &mut self.core;
            Ok(match py.detach(|| core.write_csr(b)) {
                Ok((n, l)) => (true, n, l),
                Err((n, l)) => (false, n, l),
            })
        }

        /// 根の種 seed のときの世界 0..n の決定化の種（確認用。GravyVecEnv.determinize に渡すと同じ世界になる）。
        fn world_seeds(&self, seed: u64, n: u32) -> Vec<u64> {
            let rs = super::root_mix(self.core.seed, seed);
            (0..n).map(|w| super::world_seed(rs, w)).collect()
        }

        /// 待ち行列 + 枠の中の道の数。
        fn pending(&self) -> usize {
            self.core.pending()
        }

        /// 集計（lane_steps, leaves_value, leaves_terminal, leaves_cap, lanes_done, depth_sum, roots_done, pumps, pol_rows, val_rows, sec）。
        fn stats<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
            let s = &self.core.stats;
            let d = PyDict::new(py);
            d.set_item("lane_steps", s.lane_steps)?;
            d.set_item("leaves_value", s.leaves_value)?;
            d.set_item("leaves_terminal", s.leaves_terminal)?;
            d.set_item("leaves_cap", s.leaves_cap)?;
            d.set_item("lanes_done", s.lanes_done)?;
            d.set_item("depth_sum", s.depth_sum)?;
            d.set_item("roots_done", s.roots_done)?;
            d.set_item("pumps", s.pumps)?;
            d.set_item("pol_rows", s.pol_rows)?;
            d.set_item("val_rows", s.val_rows)?;
            d.set_item("sec", s.sec)?;
            Ok(d)
        }

        /// 集計を 0 に戻す。
        fn reset_stats(&mut self) {
            self.core.stats = Default::default();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::pick_uniform;
    use crate::gravy_adapter::DEFAULT_DECK;

    fn cfg(maxd: u32) -> GravyCfg {
        GravyCfg::from_paths(&[DEFAULT_DECK.to_string()], maxd).unwrap()
    }

    /// 種 s の局を無作為に n 手進めた局面の記録（ep_count + cur_len + 状態）
    fn root_rec(c: &GravyCfg, s: u64, n: usize) -> Option<(Vec<u8>, GravyEnv)> {
        let mut e = GravyEnv::blank(c);
        e.reset(c, s);
        let mut m = vec![0u8; GravyEnv::N_ACTIONS];
        let (mut o, mut cb) = (vec![0u8; GravyEnv::OBS_DIM], vec![0u8; GravyEnv::COBS_DIM]);
        let mut rng = s.wrapping_mul(7) | 1;
        for _ in 0..n {
            if e.winner().is_some() {
                return None;
            }
            e.write_obs(c, &mut o, &mut cb, &mut m);
            let a = pick_uniform(&m, &mut rng);
            e.step_auto(c, a);
        }
        if e.winner().is_some() {
            return None;
        }
        let sz = std::mem::size_of::<GravyEnv>();
        let mut rec = vec![0u8; REC_EXTRA];
        rec.extend_from_slice(unsafe { std::slice::from_raw_parts(&e as *const GravyEnv as *const u8, sz) });
        Some((rec, e))
    }

    fn cands_of(e: &GravyEnv, k: usize) -> Vec<i64> {
        e.legal.as_slice().iter().take(k).map(|a| a.index() as i64).collect()
    }

    /// 方策の代わり: 抽選の種で合法手を一様に選ぶ。価値は一定値 val。
    fn drive(p: &mut LanePool, val: f32) -> Vec<DoneRoot> {
        let (od, cd, ad) = (GravyEnv::OBS_DIM, GravyEnv::COBS_DIM, GravyEnv::N_ACTIONS);
        let mut done = Vec::new();
        let (mut acts, mut vals): (Vec<i64>, Vec<f32>) = (vec![], vec![]);
        for _ in 0..100_000 {
            let (np, nv) = p.pump(&acts, &vals, &mut done).unwrap();
            let (mut po, mut pm, mut pk, mut vo, mut vc) = (vec![0u8; np * od], vec![0u8; np * ad], vec![0u64; np], vec![0u8; nv * od], vec![0u8; nv * cd]);
            p.write_rows(&mut po, &mut pm, &mut pk, &mut vo, &mut vc);
            acts = (0..np).map(|i| { let mut r = pk[i] | 1; pick_uniform(&pm[i * ad..(i + 1) * ad], &mut r) as i64 }).collect();
            // val が NaN なら局面から決まる値（観測のバイトの和から。局面が違えば値も違う）
            vals = (0..nv)
                .map(|i| if val.is_nan() { (vo[i * od..(i + 1) * od].iter().map(|&x| x as u32).sum::<u32>() % 97) as f32 / 97.0 } else { val })
                .collect();
            if np == 0 && nv == 0 && p.pending() == 0 {
                return done;
            }
        }
        panic!("終わらない");
    }

    fn roots(c: &GravyCfg, n: usize) -> Vec<(Vec<u8>, GravyEnv)> {
        (0..200u64).filter_map(|s| root_rec(c, s, 5 + (s as usize % 40))).filter(|(_, e)| e.legal.len() >= 2).take(n).collect()
    }

    fn submit_all(p: &mut LanePool, rs: &[(Vec<u8>, GravyEnv)], nw: usize, ms: u32) {
        for (i, (rec, e)) in rs.iter().enumerate() {
            let me = e.g.to_act();
            let owner = if e.g.main == me { me } else { 1 - me };
            p.submit(rec, &[0u8; 8], me, owner, &cands_of(e, 3), nw, 1000 + i as u64, ms, false, None).unwrap();
        }
    }

    fn sorted(mut d: Vec<DoneRoot>) -> Vec<DoneRoot> {
        d.sort_by_key(|x| x.0);
        d
    }

    /// 同じ種なら同じ q。容量（詰め替えの回数）・スレッド数を変えても同じ（乱数は道ごとの種だけで決まる）。
    #[test]
    fn deterministic_and_capacity_independent() {
        let c = cfg(2000);
        let rs = roots(&c, 12);
        let mut out = Vec::new();
        for (cap, th) in [(1000, 2), (1000, 2), (5, 1), (37, 3)] {
            let mut p = LanePool::new(cap, th, 9, c.clone()).unwrap();
            submit_all(&mut p, &rs, 4, 200);
            let d = sorted(drive(&mut p, f32::NAN));
            assert_eq!(d.len(), rs.len());
            assert_eq!(p.pending(), 0);
            assert_eq!(p.stats.roots_done as usize, rs.len());
            out.push(d);
        }
        for d in &out[1..] {
            for (a, b) in out[0].iter().zip(d) {
                assert_eq!(a.0, b.0);
                assert_eq!(a.1, b.1);
                assert_eq!(a.2, b.2);
            }
        }
        // 種を変えると変わる
        let mut p = LanePool::new(64, 2, 10, c.clone()).unwrap();
        submit_all(&mut p, &rs, 4, 200);
        let d = sorted(drive(&mut p, f32::NAN));
        assert!(d.iter().zip(&out[0]).any(|(a, b)| a.2 != b.2));
    }

    /// 候補 1 つ: q は 1 つ、v は N 個。
    #[test]
    fn single_candidate() {
        let c = cfg(2000);
        let (rec, e) = roots(&c, 1).pop().unwrap();
        let mut p = LanePool::new(8, 1, 0, c).unwrap();
        let me = e.g.to_act();
        let rid = p.submit(&rec, &[0; 8], me, me, &cands_of(&e, 1), 5, 3, 200, false, None).unwrap();
        let d = drive(&mut p, 0.5);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].0, rid);
        assert_eq!(d[0].1.len(), 1);
        assert_eq!(d[0].2.len(), 5);
        let m = d[0].2.iter().map(|&x| x as f64).sum::<f64>() / 5.0;
        assert!((d[0].1[0] - m).abs() < 1e-9);
    }

    /// 葉の符号: 価値ネットが常に +1 を返すとき、owner == me の根の葉（owner と違う席 = me でない席が判断）の値は −1。
    /// max_steps = 1 なら全部の道が 1 手で終わる（終局・葉・打ち切りのどれか）。
    #[test]
    fn leaf_sign_and_max_steps() {
        let c = cfg(2000);
        let rs = roots(&c, 10);
        let mut p = LanePool::new(16, 2, 1, c.clone()).unwrap();
        for (i, (rec, e)) in rs.iter().enumerate() {
            let me = e.g.to_act();
            p.submit(rec, &[0; 8], me, me, &cands_of(e, 3), 4, i as u64, 200, false, None).unwrap();
        }
        let d = drive(&mut p, 1.0);
        let s = p.stats;
        assert!(s.leaves_value > 0);
        assert_eq!(s.leaves_value + s.leaves_terminal + s.leaves_cap, s.lanes_done);
        // owner == me: 葉の手番は me でない → −1。打ち切りは席しだい、終局は ±1/0。
        if s.leaves_cap == 0 && s.leaves_terminal == 0 {
            assert!(d.iter().all(|r| r.2.iter().all(|&v| v == -1.0)));
        }
        let mut p = LanePool::new(16, 2, 1, c.clone()).unwrap();
        submit_all(&mut p, &rs, 4, 1);
        drive(&mut p, 1.0);
        let s = p.stats;
        assert_eq!(s.depth_sum, s.lanes_done, "max_steps 1 なら全部の道が 1 手");
        assert!(s.leaves_cap > 0);
    }

    /// 途中終局: 判断の数の上限を根のすぐ先に置くと、道は打ち切り（引き分け → 0、life_win ならライフの多い席の勝ち）で終わる。
    #[test]
    fn terminal_midway() {
        let c0 = cfg(2000);
        let rs = roots(&c0, 6);
        for life_win in [false, true] {
            let mut c = c0.clone();
            c.max_decisions = 1; // 根の decisions はすでに 1 以上 → 最初の手の後に打ち切り
            c.life_win = life_win;
            let mut p = LanePool::new(32, 2, 4, c).unwrap();
            for (i, (rec, e)) in rs.iter().enumerate() {
                let me = e.g.to_act();
                p.submit(rec, &[0; 8], me, me, &cands_of(e, 2), 3, i as u64, 200, false, None).unwrap();
            }
            let d = drive(&mut p, 0.7);
            assert_eq!(p.stats.leaves_terminal, p.stats.lanes_done);
            for r in &d {
                for &v in &r.2 {
                    if life_win {
                        assert!(v == 1.0 || v == -1.0 || v == 0.0);
                    } else {
                        assert_eq!(v, 0.0);
                    }
                }
            }
        }
    }

    /// 非合法な手・長さ違いはエラーで、状態を変えない。
    #[test]
    fn bad_answers() {
        let c = cfg(2000);
        let rs = roots(&c, 2);
        let mut p = LanePool::new(4, 1, 0, c).unwrap();
        submit_all(&mut p, &rs, 2, 200);
        let mut done = Vec::new();
        let (np, nv) = p.pump(&[], &[], &mut done).unwrap();
        assert!(p.pump(&[], &[], &mut done).is_err() || (np == 0 && nv == 0));
        if np > 0 {
            let bad = vec![-1i64; np];
            assert!(p.pump(&bad, &vec![0.0; nv], &mut done).is_err());
            assert_eq!(p.rows(), (np, nv));
        }
        // 候補が非合法
        let (rec, e) = &rs[0];
        assert!(p.submit(rec, &[0; 8], e.g.to_act(), 0, &[GravyEnv::N_ACTIONS as i64 + 5], 1, 0, 10, false, None).is_err());
        assert!(p.submit(&rec[1..], &[0; 8], 0, 0, &[0], 1, 0, 10, false, None).is_err());
    }
}
