//! デバッグ用: 開始局面に手順を流し、各手の後の状態を 1 行ずつ出す。
//! 使い方: stepper <seed> <Action::index をカンマ区切り> [何手目から出すか=0] [デッキ JSON] [p2 のデッキ JSON]
//!         stepper --scenario <シナリオ JSON のファイル> <手順> [から]

use gravy_engine::types::*;
use gravy_engine::{Config, Game};

fn brief(g: &Game) -> String {
    let s = g.snapshot();
    let mut o = format!(
        "ph={} cur={} main={} ap={} layers={} chain={} links={} opts={}",
        s["phase"], s["current"], s["main"], s["ap"], s["layers"], s["chain"], s["links"], s["options"]
    );
    for k in ["p1", "p2"] {
        let q = &s[k];
        o += &format!(
            "\n   {k}: life={} res={} hand={} pitch={} grave={} ars={} items={} auras={} allies={} char={} n={}",
            q["life"], q["resources"], q["hand"], q["pitch"], q["grave"], q["arsenal"], q["items"], q["auras"], q["ally_state"], q["char"],
            g.card_count(if k == "p1" { 0 } else { 1 })
        );
    }
    o
}

fn main() {
    // 開発用: GRAVY_ALLOW_UNIMPL=1 なら、未実装の印のカードを含むデッキも受け付ける（config.rs）
    if gravy_engine::config::allow_unimplemented_from_env() {
        eprintln!("注意: GRAVY_ALLOW_UNIMPL=1（未実装の印のカードも受け付ける。開発用）");
    }
    let args: Vec<String> = std::env::args().collect();
    let (cfg, seed, rest) = if args[1] == "--scenario" {
        let s = std::fs::read_to_string(&args[2]).unwrap();
        (Config::from_scenario_json(&s).unwrap(), 1, 3)
    } else {
        let seed: u64 = args[1].parse().unwrap();
        let path = args.get(4).cloned().unwrap_or_else(|| "../data/decks/gravy_best_1207.json".to_string());
        let d1 = std::fs::read_to_string(path).unwrap();
        // v2 K1: p2 のデッキ（省略すると同じ）
        let d2 = args.get(5).map(|p| std::fs::read_to_string(p).unwrap()).unwrap_or_else(|| d1.clone());
        (Config::from_deck_jsons(&d1, &d2, seed).unwrap(), seed, 2)
    };
    let acts: Vec<usize> = args.get(rest).map(|s| s.split(',').filter(|x| !x.is_empty()).map(|x| x.parse().unwrap()).collect()).unwrap_or_default();
    let from: usize = args.get(rest + 1).and_then(|s| s.parse().ok()).unwrap_or(0);
    let mut g = Game::new(&cfg, seed);
    if from == 0 {
        println!("start {}", brief(&g));
    }
    let mut l = ActionList::default();
    for (i, &a) in acts.iter().enumerate() {
        let a = Action::from_index(a);
        g.legal(&mut l);
        let ok = l.contains(a);
        g.step(a);
        if i + 1 >= from {
            println!("#{} {:?}{} {}", i + 1, (a.kind(), a.arg()), if ok { "" } else { " 非合法!" }, brief(&g));
        }
    }
    g.legal(&mut l);
    println!("legal: {:?}", l.as_slice().iter().map(|a| (a.kind(), a.arg())).collect::<Vec<_>>());
}
