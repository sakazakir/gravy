//! 速さの計測（1 コア）。使い方: bench [局数=2000] [デッキ JSON=../data/decks/gravy_best_1207.json] [2 人目のデッキ JSON]
//! 2 人目のデッキを渡すと席ごとに別のデッキ（p1 = 1 つ目、p2 = 2 つ目。例: Gravy 対 Levia
//! `bench 2000 ../data/decks/gravy_best_1207.json ../data/decks_levia/levia_all_a.json`）。省くとミラー。
//!
//! 出すもの:
//! - 1 手の時間（legal で合法手を列挙 + 無作為に 1 つ選んで step）
//! - 判断の必要な 1 手の時間（step_auto: 合法手が 1 つの間は自動で進める薄いラッパー。合法手 2 つ以上の判断点ごと）
//! - 1 局の平均手数（step の数と、step_auto での判断の数）
//! - Game の大きさ（バイト）と clone 1 回の時間
//!
//! 山札切れで進まなくなる局（Talishar は山札切れで負けにならない）は 6000 手で打ち切る。

use gravy_engine::types::*;
use gravy_engine::{Config, Game};
use std::hint::black_box;
use std::time::Instant;

const STEP_CAP: u32 = 6000;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let n: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(2000);
    let path = args.get(2).cloned().unwrap_or_else(|| "../data/decks/gravy_best_1207.json".to_string());
    let deck = std::fs::read_to_string(&path).expect("deck json");
    let deck2 = args.get(3).map(|p| std::fs::read_to_string(p).expect("deck json (2 人目)"));
    let mut l = ActionList::default();

    // 初期局面は計測の外で作る（デッキの読み込み・切り混ぜを含めない）
    let config = |s: u64| match &deck2 {
        Some(d2) => Config::from_deck_jsons(&deck, d2, s).unwrap(),
        None => Config::from_deck_json(&deck, s).unwrap(),
    };
    let starts: Vec<Game> = (0..n).map(|s| Game::new(&config(s + 1), s + 1)).collect();

    // 1) legal + step
    let mut steps = 0u64;
    let mut capped = 0u64;
    let t0 = Instant::now();
    for (gi, g0) in starts.iter().enumerate() {
        let mut g = *g0;
        let mut rng = Rng::new(gi as u64 ^ 0x5EED);
        let mut k = 0u32;
        while !g.is_over() {
            g.legal(&mut l);
            let a = l.a[rng.below(l.len())];
            g.step(a);
            k += 1;
            if k >= STEP_CAP {
                capped += 1;
                break;
            }
        }
        steps += k as u64;
    }
    let dt = t0.elapsed().as_secs_f64();
    println!(
        "legal+step: {} 局 {} 手 {:.3} 秒 → {:.0} ns/手（{:.2} M 手/秒）、平均 {:.1} 手/局、打ち切り {}",
        n,
        steps,
        dt,
        dt * 1e9 / steps as f64,
        steps as f64 / dt / 1e6,
        steps as f64 / n as f64,
        capped
    );

    // 2) step_auto（判断点ごと）
    let mut decisions = 0u64;
    let mut capped2 = 0u64;
    let t0 = Instant::now();
    for (gi, g0) in starts.iter().enumerate() {
        let mut g = *g0;
        let mut rng = Rng::new(gi as u64 ^ 0x5EED);
        let mut k = 0u32;
        // 最初の判断点まで進める
        g.legal(&mut l);
        while l.len() == 1 && !g.is_over() {
            g.step(l.a[0]);
            g.legal(&mut l);
        }
        while !g.is_over() {
            g.legal(&mut l);
            let a = l.a[rng.below(l.len())];
            g.step_auto(a);
            k += 1;
            if g.steps >= STEP_CAP {
                capped2 += 1;
                break;
            }
        }
        decisions += k as u64;
    }
    let dt2 = t0.elapsed().as_secs_f64();
    println!(
        "step_auto: {} 判断 {:.3} 秒 → {:.0} ns/判断、平均 {:.1} 判断/局、打ち切り {}",
        decisions,
        dt2,
        dt2 * 1e9 / decisions as f64,
        decisions as f64 / n as f64,
        capped2
    );

    // 3) 大きさと clone
    let g = starts[0];
    let reps = 2_000_000u64;
    let t0 = Instant::now();
    let mut acc = 0u64;
    for _ in 0..reps {
        let c = black_box(g);
        acc = acc.wrapping_add(c.steps as u64);
    }
    let dt3 = t0.elapsed().as_secs_f64();
    black_box(acc);
    println!(
        "Game: {} バイト、clone {:.1} ns/回",
        std::mem::size_of::<Game>(),
        dt3 * 1e9 / reps as f64
    );
}
