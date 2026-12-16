//! 無作為の方策で N 局を流し、毎手の不変量を確かめる。
//! 使い方: selfplay [局数=1000] [seed=1] [デッキ JSON=../data/decks/gravy_best_1207.json] [p2 のデッキ JSON（v2: Gravy 対 Levia。省略すると同じ）]
//! 不変量: カードの保存（各プレイヤーのカード総数が一定）、ライフ・資源・AP の範囲、終局前の合法手が空でない、
//! 手数の上限内に終わる、既知情報の不変量（know.rs の kn_check: 既知の枚数 ≤ 実際の枚数、既知の上のカードが実際の上のカードと一致）、
//! 一定の手ごとに determinize の不変量（カードの総数が保存される、viewer の方策の観測が 1 バイトも変わらない、既知情報の不変量）、
//! 合法手の行動番号（`Action::index`）が互いに重ならない（重なるとマスクで区別できない）、ゾーン・Ally が上限を超えて
//! 捨てていない（`Game::overflowed`）、観測の表に入らないフェイズ・効果が無い（`obs::uncovered`）。
//! 違反したら局と手順を出して非 0 で終わる。

use gravy_engine::game::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};
use std::time::Instant;

const STEP_CAP: u32 = 6000;

/// 案 2・6 の前（e65161c まで）の行動番号（カードの区間は 128 枚ぶんの固定）。ハッシュをリファクタの前後で比べるため、手順はこの番号で混ぜる
/// （今の行動番号はビューの関数で、全カードのビューでも区間の大きさが違う）。
fn legacy_index(a: Action) -> usize {
    const MC: usize = 128;
    let mut start = [0usize; N_KINDS + 1];
    for k in 0..N_KINDS {
        let b = if CARD_BLOCK_MUL[k] != 0 { CARD_BLOCK_MUL[k] * MC } else { FIXED_BLOCKS[k] };
        start[k + 1] = start[k] + b;
    }
    let k = a.kind() as usize;
    let arg = a.arg() as usize;
    if CARD_BLOCK_MUL[k] != 0 {
        // 区間の番号（ゾーン・組）とカード（u16 のカード ID の後も同じ番号になるよう、符号化ではなく値で引く）
        start[k] + a.zone() as usize * MC + a.card() as usize
    } else {
        start[k] + arg % FIXED_BLOCKS[k]
    }
}

fn main() {
    // 開発用: GRAVY_ALLOW_UNIMPL=1 なら、未実装の印のカードを含むデッキも受け付ける（config.rs）
    if gravy_engine::config::allow_unimplemented_from_env() {
        eprintln!("注意: GRAVY_ALLOW_UNIMPL=1（未実装の印のカードも受け付ける。開発用）");
    }
    let args: Vec<String> = std::env::args().collect();
    let n: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1000);
    let seed0: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1);
    let path = args.get(3).cloned().unwrap_or_else(|| "../data/decks/gravy_best_1207.json".to_string());
    let deck = std::fs::read_to_string(&path).expect("deck json");
    let deck2 = args.get(4).map(|p| std::fs::read_to_string(p).expect("deck json (p2)")).unwrap_or_else(|| deck.clone());
    let t0 = Instant::now();
    let mut total_steps = 0u64;
    let mut wins = [0u64; 3];
    let mut capped = 0u64;
    let mut capped_decked = 0u64; // 打ち切りのうち、どちらかの山札が尽きていたもの
    let mut l = ActionList::default();
    // 既知情報が立った手の数（追跡が実際に働いているかの目安）
    let mut kn_stats = [0u64; 5]; // top_pub>0, top_own>0, bot_pub>0, khand, kdeck/khid
    let mut det_checks = 0u64;
    let (mut o1, mut o2) = (vec![0u8; gravy_engine::obs::OBS_DIM], vec![0u8; gravy_engine::obs::OBS_DIM]);
    // 全局の手順と最終局面の観測（両席）のハッシュ（FNV-1a）。リファクタの前後で同じ局が同じに進むかを比べる
    let mut fnv: u64 = 0xcbf29ce484222325;
    // 手順だけのハッシュ（観測の版・カード表が変わっても、同じ局が同じ手順で進むかを比べられる）
    let mut fnv_a: u64 = 0xcbf29ce484222325;
    let mix = |h: &mut u64, b: u8| {
        *h ^= b as u64;
        *h = h.wrapping_mul(0x100000001b3);
    };
    for gi in 0..n {
        let seed = seed0.wrapping_add(gi);
        let cfg = Config::from_deck_jsons(&deck, &deck2, seed).unwrap();
        let mut g = Game::new(&cfg, seed);
        let mut rng = Rng::new(seed ^ 0xABCDEF);
        let base = [g.card_count(0), g.card_count(1)];
        let mut hist: Vec<Action> = Vec::new();
        let mut fail: Option<String> = None;
        let mut steps = 0u32;
        while !g.is_over() {
            g.legal(&mut l);
            if l.is_empty() {
                fail = Some(format!("合法手が空: phase {}", phase_name(g.phase)));
                break;
            }
            let ls = l.as_slice();
            if let Some(i) = (0..ls.len()).find(|&i| ls[..i].iter().any(|b| b.index() == ls[i].index())) {
                fail = Some(format!("合法手の行動番号が重なる: {:?} の番号 {}", ls[i], ls[i].index()));
                break;
            }
            let a = l.a[rng.below(l.len())];
            hist.push(a);
            g.step(a);
            steps += 1;
            if steps >= STEP_CAP {
                if capped == capped_decked && std::env::var("SHOW_CAPPED").is_ok() && !g.p.iter().any(|p| p.deck.is_empty()) {
                    let s: Vec<String> = hist.iter().map(|a| a.index().to_string()).collect();
                    eprintln!("打ち切り seed {seed}: {}", s.join(","));
                }
                capped += 1;
                if g.p.iter().any(|p| p.deck.is_empty()) {
                    capped_decked += 1;
                }
                break;
            }
            for k in 0..2 {
                let c = g.card_count(k);
                let (tip, gy) = gravy_engine::cards::in_transit(&g, k as u8);
                let c = c + tip;
                if c != base[k] && c != base[k] + gy {
                    fail = Some(format!("カードの数 p{} {} → {}", k + 1, base[k], c));
                }
                let p = &g.p[k];
                // v1.1 K2・K3: ライフ回復（Fiddler's Green・Chowder の GainHealth）に上限は無いので開始時の 40 を超えてよい
                //（CoreLogic.php:1153-1190）。上は「回復が暴走していない」ことの目安
                if p.life > 1000 || p.res < 0 || p.res > 30 {
                    fail = Some(format!("範囲外 p{} life {} res {}", k + 1, p.life, p.res));
                }
            }
            if g.overflowed() {
                fail = Some("ゾーンか Ally が上限を超えた（Game::overflowed）".to_string());
            }
            if g.ap < 0 || g.ap > 20 {
                fail = Some(format!("AP 範囲外 {}", g.ap));
            }
            if let Err(e) = g.kn_check() {
                fail = Some(format!("既知情報: {e}"));
            }
            // 観測の表に入らないフェイズ・効果・Ally が無い（one-hot は範囲外を黙って落とすので、足し忘れをここで見つける）
            if let Some(e) = gravy_engine::obs::uncovered(&g) {
                fail = Some(format!("観測に入らない: {e}"));
            }
            for p in &g.p {
                let k = &p.kn;
                kn_stats[0] += (k.top_pub > 0) as u64;
                kn_stats[1] += (k.top_own > 0) as u64;
                kn_stats[2] += (k.bot_pub > 0) as u64;
                kn_stats[3] += (!k.khand.is_empty()) as u64;
                kn_stats[4] += (!k.kdeck.is_empty() || !k.khid.is_empty()) as u64;
            }
            if steps % 17 == 0 && fail.is_none() {
                // determinize: 総数の保存・viewer の観測が変わらない・既知情報の不変量
                for v in 0..2u8 {
                    let mut h = g;
                    h.determinize(v, seed ^ steps as u64 ^ (v as u64) << 40);
                    det_checks += 1;
                    for k in 0..2 {
                        if h.card_count(k) != g.card_count(k) {
                            fail = Some(format!("determinize（viewer {v}）でカードの数 p{} {} → {}", k + 1, g.card_count(k), h.card_count(k)));
                        }
                    }
                    gravy_engine::obs::write_policy_obs(&g, v, &mut o1);
                    gravy_engine::obs::write_policy_obs(&h, v, &mut o2);
                    if o1 != o2 {
                        let j = o1.iter().zip(&o2).position(|(a, b)| a != b).unwrap();
                        let name = gravy_engine::obs::obs_layout_name(j);
                        fail = Some(format!("determinize（viewer {v}）で方策の観測が変わった: {name}"));
                    }
                    if let Err(e) = h.kn_check() {
                        fail = Some(format!("determinize（viewer {v}）の後の既知情報: {e}"));
                    }
                }
            }
            if fail.is_some() {
                break;
            }
        }
        if let Some(f) = fail {
            eprintln!("局 {gi}（seed {seed}）手 {steps}: {f}");
            let s: Vec<String> = hist.iter().map(|a| a.index().to_string()).collect();
            eprintln!("手順（Action::index）: {}", s.join(","));
            std::process::exit(1);
        }
        total_steps += steps as u64;
        for a in &hist {
            for b in legacy_index(*a).to_le_bytes() {
                mix(&mut fnv, b);
                mix(&mut fnv_a, b);
            }
        }
        for v in 0..2u8 {
            gravy_engine::obs::write_policy_obs(&g, v, &mut o1);
            for &b in &o1 {
                mix(&mut fnv, b);
            }
        }
        match g.winner() {
            Some(w) => wins[w as usize] += 1,
            None => {}
        }
    }
    let dt = t0.elapsed().as_secs_f64();
    println!("手順と最終観測のハッシュ: {fnv:016x}");
    println!("手順だけのハッシュ: {fnv_a:016x}");
    println!(
        "既知情報が立った手（プレイヤー×手）: 上の公開 {} 上を持ち主が知る {} 下の公開 {} 手札に既知 {} 位置の分からない既知 {}、determinize の確認 {det_checks} 回",
        kn_stats[0], kn_stats[1], kn_stats[2], kn_stats[3], kn_stats[4]
    );
    println!(
        "{n} 局 OK: 手数 {total_steps}（平均 {:.1}/局）、上限打ち切り {capped}（うち山札切れ {capped_decked}）、勝ち p1 {} p2 {} 引き分け {}、{:.2} 秒（{:.0} ns/手）",
        total_steps as f64 / n as f64,
        wins[0],
        wins[1],
        wins[2],
        dt,
        dt * 1e9 / total_steps.max(1) as f64
    );
}
