//! gravy_py: N 局を Rust のスレッドで同時に進め、観測とマスクを numpy のバッファへその場で書く VecEnv。
//!
//! Python から見えるクラス（どれも同じメソッドを持つ。違いはゲームの種類だけ）:
//! - `ToyVecEnv`     : おもちゃのゲーム（観測 14、critic 追加 6、行動 13）
//! - `ToyBigVecEnv`  : 同じゲームを本物の大きさ（観測 600、行動 400）に広げた版（配管の計測用）
//! - （本物のエンジンが来たら `GravyVecEnv` を `gravy_adapter.rs` の手順で足す）
//!
//! 使い方は `pyenv/README.md`。

pub mod core;
pub mod toy;
// pub mod gravy_adapter; // 本物のエンジン（engine/）が出来たら有効にする。手順はファイルの冒頭。

#[cfg(feature = "python")]
mod py {
    use crate::core::{Bufs, EnvCore, VecCore};
    use crate::toy::ToyGame;
    use numpy::{PyArray1, PyArray2, PyArrayMethods, PyReadonlyArray1, PyUntypedArrayMethods};
    use pyo3::exceptions::PyValueError;
    use pyo3::prelude::*;
    use pyo3::types::PyBytes;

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

                /// VecEnv(n_envs, n_threads, seed)。作った時点で全局を始め、観測を書く。
                #[new]
                #[pyo3(signature = (n_envs, n_threads = 1, seed = 0))]
                fn new(py: Python<'_>, n_envs: usize, n_threads: usize, seed: u64) -> PyResult<Self> {
                    if n_envs == 0 || n_threads == 0 {
                        return Err(PyValueError::new_err("n_envs と n_threads は 1 以上"));
                    }
                    let g = <$game as EnvCore>::OBS_DIM;
                    let s = Self {
                        core: VecCore::new(n_envs, n_threads, seed),
                        obs: PyArray2::<u8>::zeros(py, [n_envs, g], false).unbind(),
                        cobs: PyArray2::<u8>::zeros(py, [n_envs, <$game as EnvCore>::COBS_DIM], false).unbind(),
                        mask: PyArray2::<u8>::zeros(py, [n_envs, <$game as EnvCore>::N_ACTIONS], false).unbind(),
                        seat: PyArray1::<u8>::zeros(py, [n_envs], false).unbind(),
                        done: PyArray1::<u8>::zeros(py, [n_envs], false).unbind(),
                        result: PyArray1::<i8>::zeros(py, [n_envs], false).unbind(),
                        ep_len: PyArray1::<i32>::zeros(py, [n_envs], false).unbind(),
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

                /// 全局を最初から始める（各局の「何局目か」も 0 に戻る）。
                fn reset(&mut self, py: Python<'_>) {
                    let b = self.bufs(py);
                    let core = &mut self.core;
                    py.detach(|| unsafe { core.reset_all(b) });
                }

                /// 全局を 1 手進める。actions は int64 の (n,)。終局した局は次の局を始めた後の観測が入る。
                /// done/result/ep_len は今回の手で終わった局のもの（result は席 0 から見た +1/-1/0）。
                fn step(&mut self, py: Python<'_>, actions: PyReadonlyArray1<'_, i64>) -> PyResult<()> {
                    let a = actions.as_slice().map_err(|_| PyValueError::new_err("actions は連続した int64 の配列"))?;
                    if a.len() != self.core.n() {
                        return Err(PyValueError::new_err(format!("actions の長さ {} != n_envs {}", a.len(), self.core.n())));
                    }
                    let b = self.bufs(py);
                    let core = &mut self.core;
                    let bad = py.detach(|| unsafe { core.step(a, b) });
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
            }
        };
    }

    define_vecenv!(ToyVecEnv, "ToyVecEnv", ToyGame<0, 0>);
    define_vecenv!(ToyBigVecEnv, "ToyBigVecEnv", ToyGame<586, 387>);

    #[pymodule]
    fn gravy_py(m: &Bound<'_, PyModule>) -> PyResult<()> {
        m.add_class::<ToyVecEnv>()?;
        m.add_class::<ToyBigVecEnv>()?;
        m.add("ENV_CLASSES", vec!["toy", "toy_big"])?;
        Ok(())
    }
}
