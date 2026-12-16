//! 照合用の対話プロセス（engine/tools/lockstep.py が使う）。
//! 1 行目: runner.php と同じシナリオ JSON。以後 1 行 1 コマンド:
//!   {"a": Action::index}            1 手進める
//!   {"deck": [プレイヤー(1/2), [カード ID…]]}   デッキ順を上書き（Talishar のシャッフルに合わせる）
//!   {"x": Talishar の state}        厳しい照合: snapshot_x と talishar_x(state) の違い（replay と同じ比べ方）を "xdiff" に入れて返す
//!   {}                              何もしない
//! 毎回 {"state": Snapshot, "legal": [[index, 正規化入力], …], "overflow": Game::overflowed} を 1 行で返す
//! （"x" のときは "xdiff": [違う葉…] も）。正規化入力は docs/TALISHAR_PROTOCOL.md §4 の語彙。

use gravy_engine::types::*;
use gravy_engine::{Config, Game};
use serde_json::{json, Value};
use std::io::{BufRead, Write};

fn reply(g: &Game, out: &mut impl Write, xdiff: Option<Vec<String>>) {
    let mut l = ActionList::default();
    g.legal(&mut l);
    let legal: Vec<Value> = l.as_slice().iter().map(|&a| json!([a.index(), g.normalize(a)])).collect();
    let mut v = json!({"state": g.snapshot(), "legal": legal, "overflow": g.overflowed()});
    if let Some(d) = xdiff {
        v["xdiff"] = json!(d);
    }
    writeln!(out, "{}", v).unwrap();
    out.flush().unwrap();
}

fn main() {
    // 開発用: GRAVY_ALLOW_UNIMPL=1 なら、未実装の印のカードを含むデッキも受け付ける（config.rs）
    if gravy_engine::config::allow_unimplemented_from_env() {
        eprintln!("注意: GRAVY_ALLOW_UNIMPL=1（未実装の印のカードも受け付ける。開発用）");
    }
    let stdin = std::io::stdin();
    let mut lines = stdin.lock().lines();
    let first = lines.next().unwrap().unwrap();
    let cfg = Config::from_scenario_json(&first).expect("scenario");
    let mut g = Game::new(&cfg, 1);
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    reply(&g, &mut out, None);
    for line in lines {
        let line = line.unwrap();
        if line.trim().is_empty() {
            break;
        }
        let v: Value = serde_json::from_str(&line).unwrap_or(json!({}));
        if let Some(a) = v.get("a").and_then(|x| x.as_u64()) {
            g.step(Action::from_index(a as usize));
        }
        if let Some(d) = v.get("deck") {
            let p = d[0].as_u64().unwrap_or(1) as u8 - 1;
            let ids: Vec<gravy_engine::types::CardId> = d[1].as_array().map(|a| a.iter().filter_map(|x| gravy_engine::cards_gen::card_by_id(x.as_str().unwrap_or(""))).collect()).unwrap_or_default();
            g.set_deck_order(p, &ids);
        }
        let xdiff = v.get("x").map(|t| gravy_engine::snapshot::diff_x(&g.snapshot_x(), &gravy_engine::snapshot::talishar_x(t)));
        reply(&g, &mut out, xdiff);
    }
}
