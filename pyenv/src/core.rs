//! エンジンとの境界（`EnvCore`）と、N 局を rayon のスレッドで同時に進める `VecCore`。
//!
//! - バッファは呼び出し側（Python の numpy 配列）が持ち、ここでは生ポインタ経由でその場に書く（コピーなし）。
//! - 局ごとの乱数の種は (基本の種, 局の番号, その局で何局目か) だけで決まる。スレッド数・チャンクの切り方に依らない。
//! - 終局した局はその場で次の局を始め、次の局の最初の観測を書く（`done`・`result`・`ep_len` は終わった局のもの）。

use rayon::prelude::*;

/// エンジンが実装するトレイト（本物のエンジンは薄いアダプタで実装する。`gravy_adapter.rs` の雛形を参照）。
///
/// 状態は固定長の POD であること（ヒープを持たない）。`VecCore::save_state` は状態のバイト列をそのまま写すので、
/// `Vec`・`Box`・参照を状態に入れてはいけない（DESIGN.md 3 章の原則 1 と同じ前提）。
pub trait EnvCore: Clone + Send + Sync + 'static {
    /// 全局で共有する開始の設定（デッキ・打ち切りの上限など）。おもちゃは `()`。
    type Cfg: Clone + Send + Sync + Default + DeckCfg + 'static;
    /// 方策の観測（手番の席から見える情報）の長さの既定（設定に依らない上限。Python のクラス属性 OBS_DIM）。u8 の固定長。
    /// 実際の長さは設定（gravy はカードのビュー）で決まる `obs_dim(cfg)`。
    const OBS_DIM: usize;
    /// critic だけが見る追加の観測（相手の手札など隠れ情報）の長さの既定。
    const COBS_DIM: usize;
    /// 固定の行動番号の数の既定。
    const N_ACTIONS: usize;
    /// 設定 cfg での観測の長さ（gravy はカードのビューの関数。作った後は変わらない）。
    fn obs_dim(_cfg: &Self::Cfg) -> usize {
        Self::OBS_DIM
    }
    /// 設定 cfg での critic の追加の長さ。
    fn cobs_dim(_cfg: &Self::Cfg) -> usize {
        Self::COBS_DIM
    }
    /// 設定 cfg での行動番号の数。
    fn n_actions(_cfg: &Self::Cfg) -> usize {
        Self::N_ACTIONS
    }
    /// 種から 1 局を始める（開始時の処理と、合法手が 1 つの間の自動進行まで済ませる）。
    fn reset(&mut self, cfg: &Self::Cfg, seed: u64);
    /// 判断する席（0/1）。
    fn to_act(&self) -> u8;
    /// 終局なら Some(勝者)。0/1 が勝者の席、2 が引き分け。
    fn winner(&self) -> Option<u8>;
    /// 手番の席から見た観測、critic 用の追加、合法手のマスク（1=合法）を書く。各スライスの長さは `obs_dim(cfg)` などのとおり。
    fn write_obs(&self, cfg: &Self::Cfg, obs: &mut [u8], cobs: &mut [u8], mask: &mut [u8]);
    /// `reset` に局の場所を添えたもの（VecCore はこちらを呼ぶ）。`env` は局の番号、`slot` は種の番号
    /// （既定は env。対比較で 2 局に同じ種を使うときに同じ値）、`episode` はその局で何局目か。
    /// 局ごとのデッキの固定（`DeckCfg::set_deck_assign`）や先攻の交互（`set_first_mode`）に使う。
    fn reset_at(&mut self, cfg: &Self::Cfg, seed: u64, _env: usize, _slot: u64, _episode: u64) {
        self.reset(cfg, seed)
    }
    /// 今の判断点で行動 `idx` を選んだときに動くカードの ID（統計用）。スロットの行動（装備・Ally）はスロットの札、
    /// アーセナルからのプレイはアーセナルの札、攻撃対象はヒーローか Ally の札。カードに結び付かなければ −1。
    fn action_card(&self, _cfg: &Self::Cfg, _idx: usize) -> i32 {
        -1
    }
    /// 今の局の (席 0・席 1 のデッキの ID, 先攻の席)。デッキの概念が無いゲームは ([0, 0], 0)。
    fn tag(&self) -> ([i32; 2], u8) {
        ([0, 0], 0)
    }
    /// 1 手進め、合法手が 1 つの間は自動で進める（終局か、選択肢が 2 つ以上の判断点で止まる）。
    fn step_auto(&mut self, cfg: &Self::Cfg, action: usize);
    /// 種を与えずに作る空の状態（直後に reset する）。
    fn blank(cfg: &Self::Cfg) -> Self;
    /// 終局が「打ち切り」（判断の数の上限による引き分け）なら true（統計用）。
    fn truncated(&self) -> bool {
        false
    }
    /// 今のターン数（統計用。終局の直前に読む）。
    fn turns(&self) -> u32 {
        0
    }
    /// 人が読むための今の局面と合法手の説明（JSON の文字列。対局の経路の外）。
    fn describe(&self, _cfg: &Self::Cfg) -> String {
        String::new()
    }
    /// 今の局面を複製し、`viewer` から見えない札を既知情報を保ったまま並べ直した（決定化）局面で、`viewer` から見た観測と
    /// critic 用の追加を書く。元の局面は変えない（人の対局の表示・解析用。対局の経路の外）。対応しないゲームは false。
    fn determinized_obs(&self, _cfg: &Self::Cfg, _viewer: u8, _seed: u64, _obs: &mut [u8], _cobs: &mut [u8]) -> bool {
        false
    }
    /// 今の局面の隠れ札を、`viewer` から見て決定化する（その場で書き換える。打ち直しの道具用。人の対局には呼ばない）。
    /// 対応しないゲームは false。
    fn determinize(&mut self, _viewer: u8, _seed: u64) -> bool {
        false
    }
}

/// 局ごとのデッキの設定（Python の `set_deck_pool` などの中身）。デッキを持たないゲーム（おもちゃ）は既定のエラーのまま。
/// 変更は次の reset から効く（進行中の局のデッキは変わらない）。
pub trait DeckCfg {
    /// 席 `seat`（0/1、-1 なら両席）のデッキの集合を差し替える。`decks` はデッキ JSON の本文、`weights` は選ばれる重み
    /// （None なら等確率）、`ids` は `deck_id` に出す番号（None なら集合の中の添字）、`min_cards` はメインの最小枚数。
    fn set_deck_pool(
        &mut self,
        _seat: i32,
        _decks: &[String],
        _weights: Option<&[f64]>,
        _ids: Option<&[i32]>,
        _min_cards: usize,
    ) -> Result<(), String> {
        Err("このクラスはデッキを取らない".into())
    }
    /// 局 i の席 `seat` のデッキを集合の添字 `idx[i]` に固定する（-1 はその局だけ重みで選ぶ）。None で固定を外す。
    fn set_deck_assign(&mut self, _seat: i32, _idx: Option<&[i32]>, _n_envs: usize) -> Result<(), String> {
        Err("このクラスはデッキを取らない".into())
    }
    /// 先攻の決め方: "seed"（局の種から。既定）か "alternate"（(種の番号 + 何局目か) の偶奇。席 0 が先攻 = 偶数）。
    fn set_first_mode(&mut self, _mode: &str) -> Result<(), String> {
        Err("このクラスは先攻の決め方を変えられない".into())
    }
    /// 席の集合の `deck_id` の一覧（集合の並び順）。
    fn deck_pool_ids(&self, _seat: usize) -> Vec<i32> {
        Vec::new()
    }
}

impl DeckCfg for () {}

/// splitmix64（種の混ぜ合わせ用）。
#[inline]
pub fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// (基本の種, 局の番号, 何局目か) から局の種を作る。
#[inline]
pub fn episode_seed(base: u64, env: u64, episode: u64) -> u64 {
    splitmix64(splitmix64(base ^ splitmix64(env.wrapping_mul(0x1000_0000_01B3))) ^ episode)
}

/// 呼び出し側が持つ出力バッファの生ポインタ（長さは n × 各次元）。
#[derive(Clone, Copy)]
pub struct Bufs {
    pub obs: *mut u8,
    pub cobs: *mut u8,
    pub mask: *mut u8,
    pub seat: *mut u8,
    pub done: *mut u8,
    pub result: *mut i8,
    pub ep_len: *mut i32,
    /// (n, 2)。done の局は終わった局の、それ以外は今の局の (席 0・席 1 のデッキの ID)
    pub deck_id: *mut i32,
    /// (n,)。同じく先攻の席
    pub first: *mut u8,
}
// スレッドごとに重ならない範囲だけを書くので共有してよい。
unsafe impl Send for Bufs {}
unsafe impl Sync for Bufs {}

pub struct VecCore<G: EnvCore> {
    pub envs: Vec<G>,
    /// 局ごとに、今の局が何局目か（種の計算に使う）。
    pub ep_count: Vec<u64>,
    /// 局ごとに、今の局で何回 step を呼んだか（自動で進んだ手は数えない）。
    pub cur_len: Vec<i32>,
    /// 局ごとに、打ち切りで終わった局の数（統計用。保存しない）。
    pub n_trunc: Vec<u64>,
    /// 局ごとに、最後に終わった局のターン数（統計用。保存しない）。
    pub last_turns: Vec<u32>,
    /// 局ごとの種の番号（既定は局の番号。同じ値の局は同じ種の系列で始まる。保存しない）。
    pub seed_slot: Vec<u64>,
    pub base_seed: u64,
    pub cfg: G::Cfg,
    /// 観測・critic の追加・行動番号の数（作った時の cfg から。cfg の中でこれを変えるもの（ビュー）は作った後に変えない）
    pub od: usize,
    pub cd: usize,
    pub na: usize,
    pool: rayon::ThreadPool,
    chunk: usize,
}

/// 1 局分の書き込み先。
struct Row<'a> {
    obs: &'a mut [u8],
    cobs: &'a mut [u8],
    mask: &'a mut [u8],
}

#[inline]
unsafe fn write_tag<G: EnvCore>(e: &G, b: &Bufs, i: usize) {
    let (d, f) = e.tag();
    *b.deck_id.add(2 * i) = d[0];
    *b.deck_id.add(2 * i + 1) = d[1];
    *b.first.add(i) = f;
}

impl<G: EnvCore> VecCore<G> {
    pub fn new(n_envs: usize, n_threads: usize, base_seed: u64, cfg: G::Cfg) -> Self {
        assert!(n_envs > 0 && n_threads > 0);
        let pool = rayon::ThreadPoolBuilder::new().num_threads(n_threads).build().expect("thread pool");
        // チャンクはスレッド数の 8 倍程度に切る（局の長さのばらつきを均す）。結果はチャンクの切り方に依らない。
        let chunk = (n_envs / (n_threads * 8)).max(64).min(n_envs);
        let mut envs = Vec::with_capacity(n_envs);
        for _ in 0..n_envs {
            envs.push(G::blank(&cfg));
        }
        let (od, cd, na) = (G::obs_dim(&cfg), G::cobs_dim(&cfg), G::n_actions(&cfg));
        VecCore {
            od,
            cd,
            na,
            envs,
            ep_count: vec![0; n_envs],
            cur_len: vec![0; n_envs],
            n_trunc: vec![0; n_envs],
            last_turns: vec![0; n_envs],
            seed_slot: (0..n_envs as u64).collect(),
            base_seed,
            cfg,
            pool,
            chunk,
        }
    }

    pub fn n(&self) -> usize {
        self.envs.len()
    }

    #[inline]
    unsafe fn row<'a>(d: (usize, usize, usize), b: &Bufs, i: usize) -> Row<'a> {
        let (od, cd, na) = d;
        Row {
            obs: std::slice::from_raw_parts_mut(b.obs.add(i * od), od),
            cobs: std::slice::from_raw_parts_mut(b.cobs.add(i * cd), cd),
            mask: std::slice::from_raw_parts_mut(b.mask.add(i * na), na),
        }
    }

    #[inline]
    fn dims(&self) -> (usize, usize, usize) {
        (self.od, self.cd, self.na)
    }

    /// 全局を最初から始め、観測を書く（ep_count は 0 に戻る）。
    ///
    /// # Safety
    /// `b` の各ポインタは n × 次元の長さの、他から書かれていない領域を指すこと。
    pub unsafe fn reset_all(&mut self, b: Bufs) {
        let base = self.base_seed;
        let chunk = self.chunk;
        let d = self.dims();
        let envs = &mut self.envs;
        let epc = &mut self.ep_count;
        let cl = &mut self.cur_len;
        let cfg = &self.cfg;
        let slots = &self.seed_slot;
        self.pool.install(|| {
            envs.par_chunks_mut(chunk)
                .zip(epc.par_chunks_mut(chunk))
                .zip(cl.par_chunks_mut(chunk))
                .enumerate()
                .for_each(|(c, ((es, eps), lens))| {
                    for k in 0..es.len() {
                        let i = c * chunk + k;
                        eps[k] = 0;
                        lens[k] = 0;
                        let sl = slots[i];
                        es[k].reset_at(cfg, episode_seed(base, sl, 0), i, sl, 0);
                        write_tag(&es[k], &b, i);
                        let r = Self::row(d, &b, i);
                        es[k].write_obs(cfg, r.obs, r.cobs, r.mask);
                        *b.seat.add(i) = es[k].to_act();
                        *b.done.add(i) = 0;
                        *b.result.add(i) = 0;
                        *b.ep_len.add(i) = 0;
                    }
                });
        });
    }

    /// 観測だけを書き直す（状態を読み込んだ後など）。
    ///
    /// # Safety
    /// `reset_all` と同じ。
    pub unsafe fn rewrite_obs(&self, b: Bufs) {
        let chunk = self.chunk;
        let d = self.dims();
        let cfg = &self.cfg;
        self.pool.install(|| {
            self.envs.par_chunks(chunk).enumerate().for_each(|(c, es)| {
                for (k, e) in es.iter().enumerate() {
                    let i = c * chunk + k;
                    let r = Self::row(d, &b, i);
                    e.write_obs(cfg, r.obs, r.cobs, r.mask);
                    *b.seat.add(i) = e.to_act();
                    write_tag(e, &b, i);
                }
            });
        });
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    unsafe fn step_one(e: &mut G, cfg: &G::Cfg, d: (usize, usize, usize), i: usize, a: usize, base: u64, slot: u64, st: (&mut u64, &mut i32, &mut u64, &mut u32), b: &Bufs) {
        let (epc, len, trunc, turns) = st;
        e.step_auto(cfg, a);
        *len += 1;
        // 終わった局のデッキ・先攻（reset の前に書く）。終わっていなければ今の局のもの
        write_tag(e, b, i);
        if let Some(w) = e.winner() {
            *trunc += e.truncated() as u64;
            *turns = e.turns();
            *b.done.add(i) = 1;
            *b.result.add(i) = match w {
                0 => 1,
                1 => -1,
                _ => 0,
            };
            *b.ep_len.add(i) = *len;
            *epc += 1;
            *len = 0;
            e.reset_at(cfg, episode_seed(base, slot, *epc), i, slot, *epc);
        } else {
            *b.done.add(i) = 0;
            *b.result.add(i) = 0;
            *b.ep_len.add(i) = 0;
        }
        let r = Self::row(d, b, i);
        e.write_obs(cfg, r.obs, r.cobs, r.mask);
        *b.seat.add(i) = e.to_act();
    }

    /// 全局を 1 手進める。`actions[i]` が今のマスクで非合法なら、その局は進めずに数を返す（呼び出し側でエラーにする）。
    /// `skip_neg` のときは `actions[i] == -1` の局を「今回は進めない」として数えない（先読みの根を待つ局など）。
    ///
    /// # Safety
    /// `reset_all` と同じ。加えて `b.mask` は直前に書いた今のマスクのままであること。
    pub unsafe fn step(&mut self, actions: &[i64], b: Bufs, skip_neg: bool) -> usize {
        assert_eq!(actions.len(), self.n());
        let base = self.base_seed;
        let chunk = self.chunk;
        let d = self.dims();
        let na = self.na;
        let envs = &mut self.envs;
        let epc = &mut self.ep_count;
        let cl = &mut self.cur_len;
        let tr = &mut self.n_trunc;
        let lt = &mut self.last_turns;
        let cfg = &self.cfg;
        let slots = &self.seed_slot;
        self.pool.install(|| {
            envs.par_chunks_mut(chunk)
                .zip(epc.par_chunks_mut(chunk))
                .zip(cl.par_chunks_mut(chunk))
                .zip(tr.par_chunks_mut(chunk))
                .zip(lt.par_chunks_mut(chunk))
                .enumerate()
                .map(|(c, ((((es, eps), lens), trs), lts))| {
                    let mut bad = 0usize;
                    for k in 0..es.len() {
                        let i = c * chunk + k;
                        let a = actions[i];
                        let skip = skip_neg && a == -1;
                        if skip || a < 0 || a as usize >= na || *b.mask.add(i * na + a as usize) == 0 {
                            bad += !skip as usize;
                            write_tag(&es[k], &b, i);
                            *b.done.add(i) = 0;
                            *b.result.add(i) = 0;
                            *b.ep_len.add(i) = 0;
                            continue;
                        }
                        Self::step_one(&mut es[k], cfg, d, i, a as usize, base, slots[i], (&mut eps[k], &mut lens[k], &mut trs[k], &mut lts[k]), &b);
                    }
                    bad
                })
                .sum()
        })
    }

    /// マスクから一様に合法手を選んで `out` に書く（無作為の方策・計測用）。乱数は (seed, 局の番号) で決まる。
    ///
    /// # Safety
    /// `mask` は n × N_ACTIONS。
    pub unsafe fn random_actions(&self, mask: *const u8, out: &mut [i64], seed: u64) {
        let chunk = self.chunk;
        let na = self.na;
        let m = mask as usize;
        self.pool.install(|| {
            out.par_chunks_mut(chunk).enumerate().for_each(|(c, o)| {
                let mask = m as *const u8;
                for k in 0..o.len() {
                    let i = c * chunk + k;
                    let row = std::slice::from_raw_parts(mask.add(i * na), na);
                    let mut rng = splitmix64(seed ^ splitmix64(i as u64 + 1));
                    o[k] = pick_uniform(row, &mut rng) as i64;
                }
            });
        });
    }

    /// 無作為の手で `steps` 回、全局を進める（Python を挟まない配管の上限の計測用）。各局の手は局ごとの乱数で決まる。
    ///
    /// # Safety
    /// `reset_all` と同じ。
    pub unsafe fn run_random(&mut self, steps: usize, seed: u64, b: Bufs) -> u64 {
        let base = self.base_seed;
        let chunk = self.chunk;
        let d = self.dims();
        let na = self.na;
        let envs = &mut self.envs;
        let epc = &mut self.ep_count;
        let cl = &mut self.cur_len;
        let tr = &mut self.n_trunc;
        let lt = &mut self.last_turns;
        let cfg = &self.cfg;
        let slots = &self.seed_slot;
        self.pool.install(|| {
            envs.par_chunks_mut(chunk)
                .zip(epc.par_chunks_mut(chunk))
                .zip(cl.par_chunks_mut(chunk))
                .zip(tr.par_chunks_mut(chunk))
                .zip(lt.par_chunks_mut(chunk))
                .enumerate()
                .map(|(c, ((((es, eps), lens), trs), lts))| {
                    let mut finished = 0u64;
                    for k in 0..es.len() {
                        let i = c * chunk + k;
                        let mut rng = splitmix64(seed ^ splitmix64(i as u64 + 1));
                        for _ in 0..steps {
                            let row = std::slice::from_raw_parts(b.mask.add(i * na), na);
                            let a = pick_uniform(row, &mut rng);
                            Self::step_one(&mut es[k], cfg, d, i, a, base, slots[i], (&mut eps[k], &mut lens[k], &mut trs[k], &mut lts[k]), &b);
                            finished += *b.done.add(i) as u64;
                        }
                    }
                    finished
                })
                .sum()
        })
    }

    /// 全局の状態をバイト列にする（保存と再開用）。中身: [n, 状態の大きさ, 基本の種] の後に局ごとの (ep_count, cur_len, 状態のバイト)。
    pub fn save_state(&self) -> Vec<u8> {
        let sz = std::mem::size_of::<G>();
        let mut out = Vec::with_capacity(24 + self.n() * (12 + sz));
        out.extend((self.n() as u64).to_le_bytes());
        out.extend((sz as u64).to_le_bytes());
        out.extend(self.base_seed.to_le_bytes());
        for i in 0..self.n() {
            out.extend(self.ep_count[i].to_le_bytes());
            out.extend(self.cur_len[i].to_le_bytes());
            // 安全性: G は固定長の POD（トレイトの前提）。
            let bytes = unsafe { std::slice::from_raw_parts(&self.envs[i] as *const G as *const u8, sz) };
            out.extend_from_slice(bytes);
        }
        out
    }

    pub fn load_state(&mut self, data: &[u8]) -> Result<(), String> {
        let sz = std::mem::size_of::<G>();
        let rd = |o: usize| u64::from_le_bytes(data[o..o + 8].try_into().unwrap());
        if data.len() < 24 {
            return Err("短すぎる".into());
        }
        let (n, s) = (rd(0) as usize, rd(8) as usize);
        if n != self.n() || s != sz || data.len() != 24 + n * (12 + sz) {
            return Err(format!("形が違う: n={n} (今 {}), 状態 {s} バイト (今 {sz})", self.n()));
        }
        self.base_seed = rd(16);
        let mut o = 24;
        for i in 0..n {
            self.ep_count[i] = rd(o);
            self.cur_len[i] = i32::from_le_bytes(data[o + 8..o + 12].try_into().unwrap());
            o += 12;
            unsafe {
                std::ptr::copy_nonoverlapping(data[o..o + sz].as_ptr(), &mut self.envs[i] as *mut G as *mut u8, sz);
            }
            o += sz;
        }
        Ok(())
    }
}

/// マスクの 1 の中から一様に 1 つ選ぶ（xorshift で乱数を進める）。合法手が無ければ 0。
#[inline]
pub fn pick_uniform(mask: &[u8], rng: &mut u64) -> usize {
    let cnt = mask.iter().filter(|&&m| m != 0).count();
    if cnt == 0 {
        return 0;
    }
    *rng ^= *rng << 13;
    *rng ^= *rng >> 7;
    *rng ^= *rng << 17;
    let mut r = ((*rng >> 11) % cnt as u64) as usize;
    for (j, &m) in mask.iter().enumerate() {
        if m != 0 {
            if r == 0 {
                return j;
            }
            r -= 1;
        }
    }
    0
}
