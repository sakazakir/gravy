//! gravy_py: N 局を Rust のスレッドで同時に進め、観測とマスクを numpy のバッファへその場で書く VecEnv。
//!
//! Python から見えるクラス（どれも同じメソッドを持つ。違いはゲームの種類だけ）:
//! - `ToyVecEnv`     : おもちゃのゲーム（観測 14、critic 追加 6、行動 13）
//! - `ToyBigVecEnv`  : 同じゲームを本物の大きさ（観測 600、行動 400）に広げた版（配管の計測用）
//! - `GravyVecEnv`   : 本物のエンジン（engine/。観測は engine/src/obs.rs、行動は Action::index()）。
//!   追加の引数 `decks`（デッキ JSON のパス 1 つか 2 つ）、`max_decisions`（判断の数の上限。超えたら引き分けで打ち切り）、
//!   `max_rounds`（ラウンドの上限。0 = なし）、`life_win`（打ち切りの局をライフの多い席の勝ちにする）
//! - `RolloutPool`   : 先読みの試し打ちの道の溜まり（pool.rs。lookahead の PoolSearcher が使う）
//!
//! 使い方は `pyenv/README.md`。

pub mod core;
pub mod toy;
pub mod gravy_adapter;
pub mod pool;

#[cfg(feature = "python")]
pub(crate) mod py {
    use crate::core::{Bufs, EnvCore, VecCore};
    use crate::toy::ToyGame;
    use crate::core::DeckCfg;
    use numpy::{PyArray1, PyArray2, PyArrayMethods, PyReadonlyArray1, PyUntypedArrayMethods};
    use pyo3::exceptions::PyValueError;
    use pyo3::prelude::*;
    use pyo3::types::{PyBytes, PyDict};

    /// クラスごとの開始の設定を Python のキーワード引数から作る。
    pub trait FromKw: Sized {
        fn from_kw(kw: Option<&Bound<'_, PyDict>>) -> PyResult<Self>;
    }

    impl FromKw for () {
        fn from_kw(kw: Option<&Bound<'_, PyDict>>) -> PyResult<Self> {
            if let Some(k) = kw {
                if !k.is_empty() {
                    return Err(PyValueError::new_err(format!("このクラスは追加の引数を取らない: {k}")));
                }
            }
            Ok(())
        }
    }

    impl FromKw for crate::gravy_adapter::GravyCfg {
        fn from_kw(kw: Option<&Bound<'_, PyDict>>) -> PyResult<Self> {
            use crate::gravy_adapter::*;
            let mut decks: Vec<String> = vec![DEFAULT_DECK.to_string()];
            let mut maxd = DEFAULT_MAX_DECISIONS;
            let mut max_rounds: u32 = 0;
            let mut life_win = false;
            let mut view = None;
            if let Some(k) = kw {
                for (key, v) in k.iter() {
                    let key: String = key.extract()?;
                    match key.as_str() {
                        "decks" => {
                            if v.is_none() {
                                continue;
                            }
                            decks = if let Ok(s) = v.extract::<String>() { vec![s] } else { v.extract::<Vec<String>>()? };
                        }
                        "max_decisions" => maxd = v.extract()?,
                        "max_rounds" => max_rounds = v.extract()?,
                        "life_win" => life_win = v.extract()?,
                        "view" => view = view_from_py(&v)?,
                        _ => {
                            return Err(PyValueError::new_err(format!("知らない引数 {key}（decks, max_decisions, max_rounds, life_win, view）")))
                        }
                    }
                }
            }
            let mut c = GravyCfg::from_paths(&decks, maxd).map_err(PyValueError::new_err)?;
            c.max_rounds = max_rounds;
            c.life_win = life_win;
            if let Some(v) = view {
                for p in &c.pools {
                    p.check_view(&v).map_err(PyValueError::new_err)?;
                }
                c.view = v;
            }
            Ok(c)
        }
    }

    /// Python の値からカードのビュー（案 2）: None なら全カード、カードの名前（Talishar のカード ID）か エンジンのカード ID の列。
    /// トークンは常に入る（view.rs CardView::from_ids）。名前の列には「その他」の印 "<other>"・"<no-other>" を入れられる（CardView::from_names）。
    pub fn view_from_py(v: &Bound<'_, PyAny>) -> PyResult<Option<gravy_engine::view::CardView>> {
        use gravy_engine::view::CardView;
        if v.is_none() {
            return Ok(None);
        }
        if let Ok(names) = v.extract::<Vec<String>>() {
            return CardView::from_names(&names).map(Some).map_err(PyValueError::new_err);
        }
        let ids: Vec<i64> = v.extract().map_err(|_| PyValueError::new_err("view はカードの名前か ID の列（None で全カード）"))?;
        let mut b = Vec::with_capacity(ids.len());
        for x in ids {
            if !(0..=gravy_engine::types::MAX_CARD_ID as i64).contains(&x) {
                return Err(PyValueError::new_err(format!("カード ID {x} が範囲外")));
            }
            b.push(x as gravy_engine::types::CardId);
        }
        CardView::from_ids(&b).map(Some).map_err(PyValueError::new_err)
    }

    fn view_arg(v: Option<&Bound<'_, PyAny>>) -> PyResult<gravy_engine::view::CardView> {
        Ok(match v {
            None => gravy_engine::view::CardView::all(),
            Some(x) => view_from_py(x)?.unwrap_or_else(gravy_engine::view::CardView::all),
        })
    }

    /// クラスの設定からビューのカードの名前（ローカル番号 1.. の順）を取る（gravy 以外は None）。
    pub trait ViewNames {
        fn view_names(&self) -> Option<Vec<String>> {
            None
        }
    }
    impl ViewNames for () {}
    impl ViewNames for crate::gravy_adapter::GravyCfg {
        fn view_names(&self) -> Option<Vec<String>> {
            Some(self.view.names())
        }
    }

    macro_rules! define_vecenv {
        ($cls:ident, $pyname:literal, $game:ty) => {
            /// N 局の VecEnv。バッファ（obs, cobs, mask, seat, done, result, ep_len）は numpy 配列で、step のたびにその場で書き換わる。
            #[pyclass(name = $pyname, module = "gravy_py")]
            pub struct $cls {
                core: VecCore<$game>,
                obs: Py<PyArray2<u8>>,
                cobs: Py<PyArray2<u8>>,
                mask: Py<PyArray2<u8>>,
                seat: Py<PyArray1<u8>>,
                done: Py<PyArray1<u8>>,
                result: Py<PyArray1<i8>>,
                ep_len: Py<PyArray1<i32>>,
                deck_id: Py<PyArray2<i32>>,
                first: Py<PyArray1<u8>>,
                n_threads: usize,
            }

            impl $cls {
                fn bufs(&self, py: Python<'_>) -> Bufs {
                    {
                        Bufs {
                            obs: self.obs.bind(py).data(),
                            cobs: self.cobs.bind(py).data(),
                            mask: self.mask.bind(py).data(),
                            seat: self.seat.bind(py).data(),
                            done: self.done.bind(py).data(),
                            result: self.result.bind(py).data(),
                            ep_len: self.ep_len.bind(py).data(),
                            deck_id: self.deck_id.bind(py).data(),
                            first: self.first.bind(py).data(),
                        }
                    }
                }
            }

            #[pymethods]
            impl $cls {
                #[classattr]
                const OBS_DIM: usize = <$game as EnvCore>::OBS_DIM;
                #[classattr]
                const COBS_DIM: usize = <$game as EnvCore>::COBS_DIM;
                #[classattr]
                const N_ACTIONS: usize = <$game as EnvCore>::N_ACTIONS;

                /// VecEnv(n_envs, n_threads, seed, **設定)。作った時点で全局を始め、観測を書く。
                #[new]
                #[pyo3(signature = (n_envs, n_threads = 1, seed = 0, **kw))]
                fn new(py: Python<'_>, n_envs: usize, n_threads: usize, seed: u64, kw: Option<&Bound<'_, PyDict>>) -> PyResult<Self> {
                    if n_envs == 0 || n_threads == 0 {
                        return Err(PyValueError::new_err("n_envs と n_threads は 1 以上"));
                    }
                    let cfg = <<$game as EnvCore>::Cfg as FromKw>::from_kw(kw)?;
                    let core = VecCore::new(n_envs, n_threads, seed, cfg);
                    let (od, cd, na) = (core.od, core.cd, core.na);
                    let s = Self {
                        core,
                        obs: PyArray2::<u8>::zeros(py, [n_envs, od], false).unbind(),
                        cobs: PyArray2::<u8>::zeros(py, [n_envs, cd], false).unbind(),
                        mask: PyArray2::<u8>::zeros(py, [n_envs, na], false).unbind(),
                        seat: PyArray1::<u8>::zeros(py, [n_envs], false).unbind(),
                        done: PyArray1::<u8>::zeros(py, [n_envs], false).unbind(),
                        result: PyArray1::<i8>::zeros(py, [n_envs], false).unbind(),
                        ep_len: PyArray1::<i32>::zeros(py, [n_envs], false).unbind(),
                        deck_id: PyArray2::<i32>::zeros(py, [n_envs, 2], false).unbind(),
                        first: PyArray1::<u8>::zeros(py, [n_envs], false).unbind(),
                        n_threads,
                    };
                    let mut s = s;
                    s.reset(py);
                    Ok(s)
                }

                #[getter]
                fn n_envs(&self) -> usize {
                    self.core.n()
                }
                /// この VecEnv の観測の長さ（gravy はカードのビューで決まる。クラス属性 OBS_DIM は全カードのビューの値）。
                #[getter]
                fn obs_dim(&self) -> usize {
                    self.core.od
                }
                /// この VecEnv の critic の追加の長さ。
                #[getter]
                fn cobs_dim(&self) -> usize {
                    self.core.cd
                }
                /// この VecEnv の行動番号の数。
                #[getter]
                fn n_actions(&self) -> usize {
                    self.core.na
                }
                /// カードのビュー（ローカル番号 1.. の順のカードの名前と末尾に "<other>" か "<no-other>" の印。gravy 以外は None）。
                #[getter]
                fn view(&self) -> Option<Vec<String>> {
                    self.core.cfg.view_names()
                }
                #[getter]
                fn n_threads(&self) -> usize {
                    self.n_threads
                }
                #[getter]
                fn obs<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray2<u8>> {
                    self.obs.bind(py).clone()
                }
                #[getter]
                fn cobs<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray2<u8>> {
                    self.cobs.bind(py).clone()
                }
                #[getter]
                fn mask<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray2<u8>> {
                    self.mask.bind(py).clone()
                }
                #[getter]
                fn seat<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<u8>> {
                    self.seat.bind(py).clone()
                }
                #[getter]
                fn done<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<u8>> {
                    self.done.bind(py).clone()
                }
                #[getter]
                fn result<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<i8>> {
                    self.result.bind(py).clone()
                }
                #[getter]
                fn ep_len<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<i32>> {
                    self.ep_len.bind(py).clone()
                }
                /// (n, 2) int32。done の局は終わった局の、それ以外は今の局の (席 0・席 1 のデッキの ID)。
                #[getter]
                fn deck_id<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray2<i32>> {
                    self.deck_id.bind(py).clone()
                }
                /// (n,) u8。done の局は終わった局の、それ以外は今の局の先攻の席。
                #[getter]
                fn first<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<u8>> {
                    self.first.bind(py).clone()
                }

                /// 席 seat（0/1、-1 で両席）のデッキの集合を差し替える（次の reset から効く。進行中の局はそのまま）。
                /// decks: デッキ JSON の本文かパスの列。weights: 選ばれる重み（None で等確率）。ids: deck_id に出す番号（None で添字）。
                /// 合法でないデッキがあれば ValueError（集合は変わらない）。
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
                    self.core.cfg.set_deck_pool(seat, &txt, weights.as_deref(), ids.as_deref(), min_cards).map_err(PyValueError::new_err)
                }

                /// 局 i の席 seat のデッキを集合の添字 idx[i] に固定する（-1 はその局だけ重みで選ぶ）。None で固定を外す。
                #[pyo3(signature = (seat, idx = None))]
                fn set_deck_assign(&mut self, seat: i32, idx: Option<PyReadonlyArray1<'_, i32>>) -> PyResult<()> {
                    let n = self.core.n();
                    match idx {
                        None => self.core.cfg.set_deck_assign(seat, None, n),
                        Some(a) => {
                            let v = a.as_slice().map_err(|_| PyValueError::new_err("idx は連続した int32"))?.to_vec();
                            self.core.cfg.set_deck_assign(seat, Some(&v), n)
                        }
                    }
                    .map_err(PyValueError::new_err)
                }

                /// 先攻の決め方: "seed"（既定）か "alternate"（(種の番号 + 何局目か) の偶奇。偶数なら席 0 が先攻）。
                fn set_first_mode(&mut self, mode: &str) -> PyResult<()> {
                    self.core.cfg.set_first_mode(mode).map_err(PyValueError::new_err)
                }

                /// 局ごとの種の番号（uint64 の (n,)。既定は局の番号）。同じ値の局は同じ種の系列で始まる（対比較用）。
                /// None で既定に戻す。次の reset から効く。
                #[pyo3(signature = (slots = None))]
                fn set_seed_slots(&mut self, slots: Option<PyReadonlyArray1<'_, u64>>) -> PyResult<()> {
                    let n = self.core.n();
                    match slots {
                        None => self.core.seed_slot = (0..n as u64).collect(),
                        Some(a) => {
                            let v = a.as_slice().map_err(|_| PyValueError::new_err("slots は連続した uint64"))?;
                            if v.len() != n {
                                return Err(PyValueError::new_err(format!("slots の長さ {} != n_envs {n}", v.len())));
                            }
                            self.core.seed_slot = v.to_vec();
                        }
                    }
                    Ok(())
                }

                /// 今の判断点で各局が actions[i] を選んだときに動くカードの ID（int32 の (n,)、統計用）。
                /// 装備・Ally はスロットの札、アーセナルからのプレイはアーセナルの札、攻撃対象は対象の札。無ければ −1。
                fn action_cards<'py>(&self, py: Python<'py>, actions: PyReadonlyArray1<'_, i64>) -> PyResult<Bound<'py, PyArray1<i32>>> {
                    let a = actions.as_slice().map_err(|_| PyValueError::new_err("actions は連続した int64"))?;
                    if a.len() != self.core.n() {
                        return Err(PyValueError::new_err("actions の長さが n_envs と違う"));
                    }
                    let v: Vec<i32> = self.core.envs.iter().zip(a).map(|(e, &x)| if x < 0 { -1 } else { e.action_card(&self.core.cfg, x as usize) }).collect();
                    Ok(PyArray1::from_vec(py, v))
                }

                /// 席 seat の集合の deck_id の一覧（集合の並び順）。
                fn deck_pool_ids(&self, seat: usize) -> Vec<i32> {
                    self.core.cfg.deck_pool_ids(seat)
                }

                /// 全局を最初から始める（各局の「何局目か」も 0 に戻る）。
                fn reset(&mut self, py: Python<'_>) {
                    let b = self.bufs(py);
                    let core = &mut self.core;
                    py.detach(|| unsafe { core.reset_all(b) });
                }

                /// 全局を 1 手進める。actions は int64 の (n,)。終局した局は次の局を始めた後の観測が入る。
                /// done/result/ep_len は今回の手で終わった局のもの（result は席 0 から見た +1/-1/0）。
                /// skip_neg=True のときは行動 −1 の局を今回は進めない（観測・マスクはそのまま、done=0）。それ以外の非合法な行動はエラー。
                #[pyo3(signature = (actions, skip_neg = false))]
                fn step(&mut self, py: Python<'_>, actions: PyReadonlyArray1<'_, i64>, skip_neg: bool) -> PyResult<()> {
                    let a = actions.as_slice().map_err(|_| PyValueError::new_err("actions は連続した int64 の配列"))?;
                    if a.len() != self.core.n() {
                        return Err(PyValueError::new_err(format!("actions の長さ {} != n_envs {}", a.len(), self.core.n())));
                    }
                    let b = self.bufs(py);
                    let core = &mut self.core;
                    let bad = py.detach(|| unsafe { core.step(a, b, skip_neg) });
                    if bad > 0 {
                        return Err(PyValueError::new_err(format!("非合法な行動が {bad} 局（その局は進めていない）")));
                    }
                    Ok(())
                }

                /// 今のマスクから一様に合法手を選んで out（int64 の (n,)）に書く。乱数は (seed, 局の番号) で決まる。
                fn random_actions(&self, py: Python<'_>, out: Bound<'_, PyArray1<i64>>, seed: u64) -> PyResult<()> {
                    if out.len() != self.core.n() {
                        return Err(PyValueError::new_err("out の長さが n_envs と違う"));
                    }
                    let mut rw = out.try_readwrite().map_err(|_| PyValueError::new_err("out に書けない"))?;
                    let o = rw.as_slice_mut().map_err(|_| PyValueError::new_err("out は連続した int64"))?;
                    let m = self.mask.bind(py).data() as usize;
                    let core = &self.core;
                    py.detach(|| unsafe { core.random_actions(m as *const u8, o, seed) });
                    Ok(())
                }

                /// 無作為の手で steps 回、全局を進める（Python を挟まない配管の上限の計測用）。終わった局の数を返す。
                fn run_random(&mut self, py: Python<'_>, steps: usize, seed: u64) -> u64 {
                    let b = self.bufs(py);
                    let core = &mut self.core;
                    py.detach(|| unsafe { core.run_random(steps, seed, b) })
                }

                /// 全局の状態（保存と再開用のバイト列）。
                fn get_state<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
                    PyBytes::new(py, &self.core.save_state())
                }

                /// get_state のバイト列から全局を戻し、観測を書き直す。
                fn set_state(&mut self, py: Python<'_>, data: &[u8]) -> PyResult<()> {
                    self.core.load_state(data).map_err(PyValueError::new_err)?;
                    let b = self.bufs(py);
                    let core = &self.core;
                    py.detach(|| unsafe { core.rewrite_obs(b) });
                    Ok(())
                }

                /// 局ごとの「今の局が何局目か」（テスト・確認用）。
                fn episode_counts<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<u64>> {
                    PyArray1::from_slice(py, &self.core.ep_count)
                }

                /// 局ごとの、打ち切り（判断の数の上限による引き分け）で終わった局の数の累計（保存・復元はしない）。
                fn truncated_counts<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<u64>> {
                    PyArray1::from_slice(py, &self.core.n_trunc)
                }

                /// 局ごとの、最後に終わった局のターン数（done の局について読む。保存・復元はしない）。
                fn last_turns<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<u32>> {
                    PyArray1::from_slice(py, &self.core.last_turns)
                }

                /// 局 i を複製して `viewer` から見て決定化した局面ごとに（種 `seeds` の数だけ）、`viewer` から見た観測と critic 用の追加を返す
                /// （(K, OBS_DIM), (K, COBS_DIM)）。局 i の状態は変えない（人の対局の局面評価用）。おもちゃはエラー。
                fn determinized_obs<'py>(&self, py: Python<'py>, i: usize, viewer: u8, seeds: Vec<u64>)
                    -> PyResult<(Bound<'py, PyArray2<u8>>, Bound<'py, PyArray2<u8>>)> {
                    let e = self.core.envs.get(i).ok_or_else(|| PyValueError::new_err("i が範囲外"))?;
                    if viewer > 1 {
                        return Err(PyValueError::new_err("viewer は 0 か 1"));
                    }
                    let (od, cd) = (self.core.od, self.core.cd);
                    let mut o = vec![0u8; seeds.len() * od];
                    let mut c = vec![0u8; seeds.len() * cd];
                    for (k, &sd) in seeds.iter().enumerate() {
                        if !e.determinized_obs(&self.core.cfg, viewer, sd, &mut o[k * od..(k + 1) * od], &mut c[k * cd..(k + 1) * cd]) {
                            return Err(PyValueError::new_err("このゲームは決定化に対応していない"));
                        }
                    }
                    let o = numpy::PyArray1::from_vec(py, o).reshape([seeds.len(), od])?;
                    let c = numpy::PyArray1::from_vec(py, c).reshape([seeds.len(), cd])?;
                    Ok((o, c))
                }

                /// 局 i の隠れ札を `viewer` から見て決定化する（その場で書き換え、観測を書き直す）。局 i の相手の手札と山札が配り直される
                /// ので、人の対局には呼ばない（打ち直しの道具用）。合法手は数え直すが、合法手が 1 つでも自動では進めない
                /// （viewer が手番でないと、ふだんは出ない判断点のまま止まりうる。viewer = 手番の席で呼ぶのが基本）。おもちゃはエラー。
                fn determinize(&mut self, py: Python<'_>, i: usize, viewer: u8, seed: u64) -> PyResult<()> {
                    if viewer > 1 {
                        return Err(PyValueError::new_err("viewer は 0 か 1"));
                    }
                    let e = self.core.envs.get_mut(i).ok_or_else(|| PyValueError::new_err("i が範囲外"))?;
                    if !e.determinize(viewer, seed) {
                        return Err(PyValueError::new_err("このゲームは決定化に対応していない"));
                    }
                    let b = self.bufs(py);
                    let core = &self.core;
                    py.detach(|| unsafe { core.rewrite_obs(b) });
                    Ok(())
                }

                /// 局 i の今の局面と合法手の説明（JSON の文字列。おもちゃは空文字列）。
                fn describe(&self, i: usize) -> PyResult<String> {
                    self.core.envs.get(i).map(|e| e.describe(&self.core.cfg)).ok_or_else(|| PyValueError::new_err("i が範囲外"))
                }
            }
        };
    }

    define_vecenv!(ToyVecEnv, "ToyVecEnv", ToyGame<0, 0>);
    define_vecenv!(ToyBigVecEnv, "ToyBigVecEnv", ToyGame<586, 387>);
    define_vecenv!(GravyVecEnv, "GravyVecEnv", crate::gravy_adapter::GravyEnv);

    /// 方策の観測の区間の表 [(名前, 長さ, 最大値の目安)]（GravyVecEnv。長さの合計は obs_dim）。view はカードのビュー
    /// （名前か ID の列。None で全カード）。名前と並びはビューに依らず、カードの区間の長さだけが変わる。
    #[pyfunction]
    #[pyo3(signature = (view = None))]
    fn gravy_obs_layout(view: Option<&Bound<'_, PyAny>>) -> PyResult<Vec<(String, usize, u8)>> {
        Ok(gravy_engine::obs::obs_layout_view(&view_arg(view)?))
    }

    /// critic 用の追加の区間の表（長さの合計は cobs_dim）。
    #[pyfunction]
    #[pyo3(signature = (view = None))]
    fn gravy_critic_layout(view: Option<&Bound<'_, PyAny>>) -> PyResult<Vec<(String, usize, u8)>> {
        Ok(gravy_engine::obs::critic_layout_view(&view_arg(view)?))
    }

    /// 観測＋critic の追加の区間の種類（gravy_obs_layout・gravy_critic_layout をつなげた並び）: "index"・"count"（カードの枚数、
    /// 長さ = 幅、ローカル番号 l は l − 1）・"onehot"（長さ = 幅 + 1、0 = なし）・"equip"・"ally"。
    #[pyfunction]
    #[pyo3(signature = (view = None))]
    fn gravy_obs_seg_kinds(view: Option<&Bound<'_, PyAny>>) -> PyResult<Vec<&'static str>> {
        use gravy_engine::obs::*;
        let v = view_arg(view)?;
        Ok(seg_kinds(&v, true)
            .into_iter()
            .chain(seg_kinds(&v, false))
            .map(|k| match k {
                SEG_COUNT => "count",
                SEG_ONEHOT => "onehot",
                SEG_EQUIP => "equip",
                SEG_ALLY => "ally",
                _ => "index",
            })
            .collect())
    }

    /// カードのビューの情報（dict）: cards（ローカル番号の順のカードの名前。0 = なし は ""、「その他」があれば末尾に
    /// "<other>"）、ids（同じ並びのカード ID。その他は 0）、n・width・is_all・has_other、names（チェックポイントに残す形:
    /// カードの名前と末尾に "<other>" か "<no-other>" の印。view に渡すと同じビューに戻る）、equip_cards・ally_cards（装備・Ally の one-hot に並ぶ
    /// カードのローカル番号）、obs_dim・cobs_dim・n_actions。
    #[pyfunction]
    #[pyo3(signature = (view = None))]
    fn gravy_view_info<'py>(py: Python<'py>, view: Option<&Bound<'_, PyAny>>) -> PyResult<Bound<'py, PyDict>> {
        let v = view_arg(view)?;
        let mut names = vec![String::new()];
        let mut ids = vec![0 as gravy_engine::types::CardId];
        for &c in v.cards() {
            names.push(gravy_engine::cards_gen::CARDS[c as usize].id.to_string());
            ids.push(c);
        }
        if v.has_other() {
            names.push(gravy_engine::view::OTHER_MARK.into());
            ids.push(0);
        }
        let d = PyDict::new(py);
        d.set_item("cards", names)?;
        d.set_item("ids", ids)?;
        d.set_item("n", v.n())?;
        d.set_item("width", v.width())?;
        d.set_item("is_all", v.is_all())?;
        d.set_item("has_other", v.has_other())?;
        d.set_item("names", v.names())?;
        d.set_item("equip_cards", v.equip_cards().iter().map(|&c| v.loc(c)).collect::<Vec<u16>>())?;
        d.set_item("ally_cards", v.ally_cards().iter().map(|&c| v.loc(c)).collect::<Vec<u16>>())?;
        d.set_item("obs_dim", gravy_engine::obs::obs_dim(&v))?;
        d.set_item("cobs_dim", gravy_engine::obs::cobs_dim(&v))?;
        d.set_item("n_actions", v.n_actions())?;
        Ok(d)
    }

    /// A_CHOOSE のゾーンの名前（docs/TALISHAR_PROTOCOL.md §4 の zone と同じ綴り。engine の snapshot.rs の zone_name は非公開なので写し。
    /// 公開されたらそれを使う）。
    fn zone_name(z: u8) -> &'static str {
        use gravy_engine::types::*;
        match z {
            Z_MYHAND => "myhand",
            Z_MYDECK => "mydeck",
            Z_MYGRAVE => "mygrave",
            Z_THEIRGRAVE => "theirgrave",
            Z_MYITEMS => "myitems",
            Z_THEIRITEMS => "theiritems",
            Z_MYALLY => "myally",
            Z_THEIRALLY => "theirally",
            Z_THEIRHERO => "theirchar",
            Z_EFFECT => "effect",
            gravy_engine::cards::levia_k2::Z_K2_MISC => "k2mode",
            _ => "zone?",
        }
    }

    /// カード ID → Talishar のカード ID（表に無い ID は `#番号`）。
    fn card_name(c: gravy_engine::types::CardId) -> String {
        match gravy_engine::cards_gen::CARDS.get(c as usize) {
            Some(x) if c != 0 => x.id.to_string(),
            _ => format!("#{c}"),
        }
    }

    /// 行動番号 → 人が読む名前。`種類:引数`。種類はエンジンの kind_name()（play_stats.py・show_game.py が使う）。
    /// 引数は、カードの行動（hand・item・grave・to_arsenal・pitch_to_deck）はカード名、`choose` は `ゾーン名:カード名`、
    /// 他（スロット・対象・ボタン・並び・効果 ID）は番号。数としての引数は `action_table()` の列から取る（名前を解析しない）。
    #[pyfunction]
    #[pyo3(signature = (i, view = None))]
    fn gravy_action_name(i: usize, view: Option<&Bound<'_, PyAny>>) -> PyResult<String> {
        Ok(action_name(&view_arg(view)?, i))
    }

    fn action_name(v: &gravy_engine::view::CardView, i: usize) -> String {
        use gravy_engine::types::*;
        let a = v.from_index(i);
        // 「その他」の番号（ビューが全カードでないとき。合法手には出ない）
        let t = v.action_table_row(i);
        if t.2 >= 0 && t.2 as usize == v.width() && v.has_other() {
            return format!("{}:<other>", kind_name(a.kind()));
        }
        let k = a.kind();
        let kind = kind_name(k);
        match k {
            A_HAND | A_ITEM | A_GRAVE | A_TO_ARS | A_PDECK => format!("{kind}:{}", card_name(a.card())),
            // 裏向きで出る「デッキの上を破壊」（カードによらない番号。legal.rs opt_action_card）
            A_CHOOSE if a.zone() == Z_MYDECK && a.card() == 0 => format!("{kind}:mydeck:(top)"),
            // 番号そのもののゾーン（Levia の許可の選択）: モードの名前（PR #30 再レビュー 軽微2）
            A_CHOOSE if gravy_engine::view::is_mode_zone(a.zone()) => {
                let m = gravy_engine::cards::levia_k2::MODE_NAMES.get(a.card() as usize).copied().unwrap_or("(unused)");
                format!("{kind}:{}:{m}", zone_name(a.zone()))
            }
            A_CHOOSE => format!("{kind}:{}:{}", zone_name(a.zone()), card_name(a.card())),
            // v2: 状態の違う同名の 2 組目以降（組の番号 1..=MAX_ALT とカード）
            A_ALT => format!("{kind}:{}:{}", a.alt_v(), card_name(a.card())),
            _ => format!("{kind}:{}", a.arg()),
        }
    }

    /// エンジンの行動番号の表 `CardView::action_table()` そのもの: int32 の (n_actions, 4) =
    /// (種類 A_*, ゾーン Z_* か −1, カードのローカル番号か −1, その他の引数（スロット・対象・ボタン・並び・効果 ID）か −1)。
    /// view はカードのビュー（None で全カード。ローカル番号 = カード ID）。
    #[pyfunction]
    #[pyo3(signature = (view = None))]
    fn action_table<'py>(py: Python<'py>, view: Option<&Bound<'_, PyAny>>) -> PyResult<Bound<'py, PyArray2<i32>>> {
        let v: Vec<Vec<i32>> = view_arg(view)?
            .action_table()
            .into_iter()
            .map(|(k, z, c, o)| vec![k as i32, z as i32, c as i32, o as i32])
            .collect();
        Ok(PyArray2::from_vec2(py, &v).expect("表の形"))
    }

    /// エンジンのカード表（添字 = カード ID。添字 0 は「なし」で id は空文字列）。各行は dict:
    /// id・name・type（Talishar の綴り C/E/T/A/AA/DR/B/R）・ty（エンジンの TY_*）・subtype（Head/Chest/Arms/Legs/Off-Hand/Item/Ally/Aura/Gem/Block か空）・
    /// sub（SUB_*）・color（1 赤 2 黄 3 青 0 なし）・class（CL_* のビット）・pitch・cost・power・block・legendary・implemented。
    /// デッキの合法性（train/decks.py）はこれを使い、data/cards.json を直接読まない。
    #[pyfunction]
    fn gravy_card_table<'py>(py: Python<'py>) -> PyResult<Vec<Bound<'py, PyDict>>> {
        use gravy_engine::types::*;
        let mut out = Vec::new();
        for (i, c) in gravy_engine::cards_gen::CARDS.iter().enumerate() {
            let d = PyDict::new(py);
            let ty = match c.ty {
                TY_HERO => "C",
                TY_EQUIP => "E",
                TY_TOKEN => "T",
                TY_ACTION => "A",
                TY_ATTACK => "AA",
                TY_DR => "DR",
                TY_BLOCK => "B",
                TY_RESOURCE => "R",
                TY_WEAPON => "W",
                TY_INSTANT => "I",
                _ => "",
            };
            let sub = match c.sub {
                SUB_HEAD => "Head",
                SUB_OFFHAND => "Off-Hand",
                SUB_CHEST => "Chest",
                SUB_ARMS => "Arms",
                SUB_LEGS => "Legs",
                SUB_ITEM => "Item",
                SUB_ALLY => "Ally",
                SUB_AURA => "Aura",
                SUB_GEM => "Gem",
                SUB_FLAIL => "Flail",
                _ => "",
            };
            d.set_item("index", i)?;
            d.set_item("id", if i == 0 { "" } else { c.id })?;
            d.set_item("name", c.name)?;
            d.set_item("type", ty)?;
            d.set_item("ty", c.ty)?;
            d.set_item("subtype", sub)?;
            d.set_item("sub", c.sub)?;
            d.set_item("color", c.color)?;
            d.set_item("class", c.class)?;
            d.set_item("pitch", c.pitch)?;
            d.set_item("cost", c.cost)?;
            d.set_item("power", c.power)?;
            d.set_item("block", c.block)?;
            d.set_item("legendary", c.legendary)?;
            d.set_item("talent", c.talent)?; // v2: タレントのビット（TL_*）
            d.set_item("blood_debt", c.blood_debt)?;
            d.set_item("implemented", c.implemented && i != 0)?;
            out.push(d);
        }
        Ok(out)
    }

    /// デッキの合法性の規則の定数（正は pyenv/src/gravy_adapter.rs の parse_side とエンジンの上限）。Python に数を書かないため。
    #[pyfunction]
    fn gravy_deck_rules<'py>(py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        use crate::gravy_adapter as ga;
        let d = PyDict::new(py);
        d.set_item("min_cards", ga::CC_MIN_CARDS)?;
        d.set_item("max_cards", gravy_engine::game::MAX_DECK)?;
        d.set_item("max_copies", ga::MAX_COPIES)?;
        d.set_item("max_legendary_copies", ga::MAX_LEGENDARY_COPIES)?;
        d.set_item("max_equip", ga::MAX_EQUIP)?;
        d.set_item("max_weapons", ga::MAX_WEAPONS)?; // v2
        d.set_item("generic_class", gravy_engine::types::CL_GENERIC)?; // v2: class_allowed のクラスのビット
        d.set_item("max_ally_cards", gravy_engine::game::MAX_ALLY)?;
        d.set_item("banned", ga::banned_cc())?;
        Ok(d)
    }

    /// デッキ JSON の本文を確かめ、問題があれば ValueError（集合に入れるときと同じ検査。規則は gravy_adapter.rs の parse_side）。
    #[pyfunction]
    #[pyo3(signature = (text, min_cards = 60))]
    fn gravy_validate_deck(text: &str, min_cards: usize) -> PyResult<()> {
        crate::gravy_adapter::parse_side(text, min_cards).map(|_| ()).map_err(PyValueError::new_err)
    }

    /// エンジンのカード ID → Talishar のカード ID（文字列）。添字 0 は空文字列（なし）。未実装のカードも含む（印は gravy_card_table）。
    #[pyfunction]
    fn gravy_card_ids() -> Vec<String> {
        gravy_engine::cards_gen::CARDS.iter().map(|c| c.id.to_string()).collect()
    }

    /// フェイズの番号 → 名前（観測の phase の one-hot の並び。engine の phase_name）。
    #[pyfunction]
    fn gravy_phase_names() -> Vec<String> {
        (0..=255u8).map(gravy_engine::game::phase_name).take_while(|s| *s != "?").map(|s| s.to_string()).collect()
    }

    #[pymodule]
    fn gravy_py(m: &Bound<'_, PyModule>) -> PyResult<()> {
        m.add_class::<ToyVecEnv>()?;
        m.add_class::<ToyBigVecEnv>()?;
        m.add_class::<GravyVecEnv>()?;
        m.add_class::<crate::pool::py::RolloutPool>()?;
        m.add_function(wrap_pyfunction!(gravy_obs_layout, m)?)?;
        m.add_function(wrap_pyfunction!(gravy_critic_layout, m)?)?;
        m.add_function(wrap_pyfunction!(gravy_obs_seg_kinds, m)?)?;
        m.add_function(wrap_pyfunction!(gravy_view_info, m)?)?;
        m.add_function(wrap_pyfunction!(gravy_action_name, m)?)?;
        m.add_function(wrap_pyfunction!(gravy_validate_deck, m)?)?;
        m.add_function(wrap_pyfunction!(gravy_card_ids, m)?)?;
        m.add_function(wrap_pyfunction!(action_table, m)?)?;
        m.add_function(wrap_pyfunction!(gravy_card_table, m)?)?;
        m.add_function(wrap_pyfunction!(gravy_deck_rules, m)?)?;
        m.add_function(wrap_pyfunction!(gravy_phase_names, m)?)?;
        m.add("GRAVY_OBS_VERSION", gravy_engine::obs::OBS_VERSION)?;
        m.add("GRAVY_MAX_CARD_ID", gravy_engine::types::MAX_CARD_ID)?;
        // A_CHOOSE で引数がカードでなく選択肢の番号そのもののゾーン（action_table ではカードの欄 -1、その他の引数に番号）
        m.add("GRAVY_CHOOSE_MODE_ARGS", gravy_engine::view::N_MODE_ARGS)?;
        m.add("GRAVY_CHOOSE_MODE_ZONES", (0u8..16).filter(|&z| gravy_engine::view::is_mode_zone(z)).map(i64::from).collect::<Vec<i64>>())?;
        m.add("ENV_CLASSES", vec!["toy", "toy_big", "gravy"])?;
        Ok(())
    }
}
