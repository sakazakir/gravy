//! Talishar の記録（traces/g<seed>.jsonl、docs/TALISHAR_PROTOCOL.md §6）をエンジンで再生して照合する。
//! 使い方: replay [-v] [--loose] <trace.jsonl>…
//!
//! 1 行目のシナリオで開始し、各行で (1) 状態の主な項目（tools/lockstep.py の KEYS・PKEYS と同じ）、(2) 合法手の集合
//! （正規化入力）を比べ、(1b) 既定では state.x の項目（今ターンの効果、class state のカウンター、墓地の裏向き、アーセナルの向き、
//! Ally・装備の状態、資源、combat chain state の一部。Game::snapshot_x）も比べ、(3) 記録の input をエンジンの合法手から探して進める。最初の食い違いでその局を止める。
//! 乱数（Call to the Grave のシャッフル）は、記録の行に `shuffled` があるプレイヤーだけ、次の行の state のデッキ順で上書きする。

use gravy_engine::types::*;
use gravy_engine::{Config, Game};
use serde_json::Value;
use std::collections::BTreeSet;

const KEYS: [&str; 11] = ["phase", "current", "main", "winner", "ap", "layers", "chain", "chain_owner", "links", "turn", "past_links"];
const PKEYS: [&str; 13] =
    ["life", "hand", "deck", "grave", "banish", "pitch", "arsenal", "auras", "items", "allies", "resources", "ally_state", "char"];
const PROMPTS: [&str; 6] = ["CHOOSEHAND", "MAYCHOOSEHAND", "CHOOSEMULTIZONE", "MAYCHOOSEMULTIZONE", "MAYCHOOSEDECK", "BUTTONINPUT"];

fn diff_state(e: &Value, t: &Value) -> Vec<String> {
    let mut d = Vec::new();
    for k in KEYS {
        if e[k] != t[k] {
            d.push(format!("{k}: engine {} / talishar {}", e[k], t[k]));
        }
    }
    for p in ["p1", "p2"] {
        for k in PKEYS {
            if e[p][k] != t[p][k] {
                d.push(format!("{p}.{k}: engine {} / talishar {}", e[p][k], t[p][k]));
            }
        }
    }
    if let Some(ph) = t["phase"].as_str() {
        if PROMPTS.contains(&ph) && e["options"] != t["options"] {
            d.push(format!("options: engine {} / talishar {}", e["options"], t["options"]));
        }
    }
    d
}

/// 厳しい照合: snapshot_x と talishar_x の葉を比べる。
fn diff_x(e: &Value, t: &Value) -> Vec<String> {
    let mut d = Vec::new();
    walk("x", e, t, &mut d);
    d
}

fn walk(path: &str, e: &Value, t: &Value, d: &mut Vec<String>) {
    match (e, t) {
        (Value::Object(a), Value::Object(b)) => {
            for (k, v) in a {
                walk(&format!("{path}.{k}"), v, b.get(k).unwrap_or(&Value::Null), d);
            }
        }
        _ => {
            if e != t {
                d.push(format!("{path}: engine {e} / talishar {t}"));
            }
        }
    }
}

/// 前の行の入力でシャッフルされた（記録の `shuffled` に入っている）プレイヤーだけ、デッキ順を記録で上書きする。
/// それ以外のプレイヤーは上書きしないので、並びが違えば diff_state が不一致として報告する（PR #1 レビュー 軽微2）。
fn sync_decks(g: &mut Game, t: &Value, shuffled: [bool; 2]) {
    for (k, p) in ["p1", "p2"].iter().enumerate() {
        if !shuffled[k] {
            continue;
        }
        if let Some(a) = t[*p]["deck"].as_array() {
            let ids: Vec<u8> = a.iter().filter_map(|x| gravy_engine::cards_gen::card_by_id(x.as_str().unwrap_or(""))).collect();
            let cur: Vec<u8> = g.p[k].deck.as_slice().to_vec();
            let mut a1 = ids.clone();
            let mut b1 = cur.clone();
            a1.sort_unstable();
            b1.sort_unstable();
            if ids != cur && a1 == b1 {
                g.set_deck_order(k as u8, &ids);
            }
        }
    }
}

/// 1 局を再生。戻り値: (一致した手数, 止まった理由)
fn replay(path: &str, verbose: bool, strict: bool) -> (usize, String) {
    let text = std::fs::read_to_string(path).expect("trace");
    let mut lines = text.lines();
    let head: Value = serde_json::from_str(lines.next().unwrap_or("{}")).unwrap_or(Value::Null);
    let cfg = match Config::from_scenario_json(&head["scenario"].to_string()) {
        Ok(c) => c,
        Err(e) => return (0, format!("シナリオを読めない: {e}")),
    };
    let mut g = Game::new(&cfg, head["seed"].as_u64().unwrap_or(1));
    let mut l = ActionList::default();
    let mut matched = 0usize;
    let ctx_diag = std::env::var("CTX_DIAG").is_ok();
    let mut ctx_reported = false;
    let mut shuffled = [false; 2];
    for line in lines {
        let row: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let t = &row["state"];
        sync_decks(&mut g, t, shuffled);
        shuffled = [false; 2];
        if let Some(a) = row["shuffled"].as_array() {
            for x in a {
                if let Some(pn @ 1..=2) = x.as_u64() {
                    shuffled[pn as usize - 1] = true;
                }
            }
        }
        let e = g.snapshot();
        if ctx_diag && !ctx_reported && e["context"] != t["x"]["context"] {
            ctx_reported = true;
            println!("  context #{}: engine {} / talishar {}", row["k"], e["context"], t["x"]["context"]);
        }
        let mut d = diff_state(&e, t);
        if d.is_empty() && strict && t.get("x").is_some() {
            d = diff_x(&g.snapshot_x(), &gravy_engine::snapshot::talishar_x(t));
        }
        if !d.is_empty() {
            if std::env::var("DUMP_DIFF").is_ok() {
                // 診断用: 食い違った時点の engine の状態を出す
                println!("  engine: {}", e);
                g.legal(&mut l);
                let ek: Vec<String> = l.as_slice().iter().map(|&a| g.normalize(a).to_string()).collect();
                println!("  engine legal: {:?}", ek);
            }
            return (matched, format!("状態 #{}: {}", row["k"], d[..d.len().min(3)].join(" | ")));
        }
        if row["input"].is_null() {
            return (matched, if row.get("stop").is_some() { "打ち切り（記録側）".into() } else { "終局".into() });
        }
        g.legal(&mut l);
        let ek: BTreeSet<String> = l.as_slice().iter().map(|&a| g.normalize(a).to_string()).collect();
        let tk: BTreeSet<String> = row["legal"].as_array().map(|a| a.iter().map(|x| x.to_string()).collect()).unwrap_or_default();
        if ek != tk {
            let eo: Vec<_> = ek.difference(&tk).cloned().collect();
            let to: Vec<_> = tk.difference(&ek).cloned().collect();
            return (matched, format!("合法手 #{} ({}): engine だけ {:?} / talishar だけ {:?}", row["k"], t["phase"], eo, to));
        }
        let want = row["input"].to_string();
        let Some(&a) = l.as_slice().iter().find(|&&a| g.normalize(a).to_string() == want) else {
            return (matched, format!("入力が見つからない #{}: {want}", row["k"]));
        };
        if verbose {
            println!("  #{} {} p{} -> {want}", row["k"], t["phase"], t["current"]);
        }
        g.step(a);
        matched += 1;
    }
    (matched, "記録の終わり".into())
}

fn main() {
    let mut verbose = false;
    let mut strict = true;
    let mut files = Vec::new();
    for a in std::env::args().skip(1) {
        if a == "-v" {
            verbose = true;
        } else if a == "--loose" {
            // 厳しい照合（state.x）を外す。診断用
            strict = false;
        } else {
            files.push(a);
        }
    }
    let mut total = 0usize;
    let mut full = 0usize;
    for f in &files {
        let (m, why) = replay(f, verbose, strict);
        total += m;
        if why == "終局" || why.starts_with("打ち切り") {
            full += 1;
        }
        println!("{f}: 一致 {m} 手、{why}");
    }
    println!("合計: {} 局、最後まで一致 {} 局、一致 {} 手", files.len(), full, total);
}
