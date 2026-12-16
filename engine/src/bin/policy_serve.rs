//! 方策の手で Talishar と並走するための対話プロセス（tools/talishar/policy_fuzz.py が使う）。serve.rs を手本にした別バイナリ。
//!
//! 1 行目（開始）: 次のどれか
//!   {"scenario": シナリオ JSON}           runner.php と同じシナリオ（make_scenario.py の出力）
//!   {"deck": デッキ JSON（文字列か値）, "seed": n}   Config::from_deck_json（両席同じデッキ、seed で切り混ぜ）
//!   シナリオ JSON そのもの（"p1" を持つ）
//! 以後 1 行 1 コマンド（どれも 1 行の JSON を返す）:
//!   {"a": Action::index}          1 手進める（Game::step。合法手が 1 つでも自動では進めない）
//!     "rig": {"log": Talishar のこの手のログ, "next": この手の後の Talishar の state} を付けると、Talishar が無作為に選んだ結果
//!     （ダイス・無作為に捨てる・追放する）をエンジンに合わせてから進める（replay と同じ rig::rig_from）
//!   {"n": 正規化入力}              同じ正規化入力の合法手で 1 手進める（無ければ "error"）
//!   {"deck": [席(1/2), [カード ID…]]}  デッキ順を上書き（Talishar のシャッフルに合わせる）
//!   {"check": Talishar の state}  デッキ順の同期（同じ枚数・同じ中身で順だけ違うとき。replay と同じ）の後、
//!                                 replay と同じ厳しさで比べた差（"diff"、主な項目 → 一致なら state.x）を返す
//!   {}                            何もしない
//! 返す内容: {"state": Snapshot, "x": snapshot_x, "legal": [[index, 正規化入力], …], "current": 答える席(1/2, 0 は終局),
//!           "winner": Option<0/1/2>, "obs": [u8…]（答える席から見た write_policy_obs）, "diff": […]（check のときだけ）,
//!           "error": 文字列（あれば）}
//! 開始の返答には加えて "obs_version"・"obs_dim"・"cobs_dim"・"n_actions" を付ける（obs.rs・types.rs の定数。版を変えても書き換え不要）。
//! マスクは "legal" の index の集合（返す量を減らすため 528 個の 0/1 は送らない）。

use gravy_engine::obs::{self, OBS_DIM, OBS_VERSION};
use gravy_engine::types::*;
use gravy_engine::{Config, Game, N_ACTIONS};
use serde_json::{json, Map, Value};
use std::io::{BufRead, Write};

/// 主な項目（replay.rs・lockstep.py の KEYS・PKEYS・PROMPTS と同じ）。
const KEYS: [&str; 11] = ["phase", "current", "main", "winner", "ap", "layers", "chain", "chain_owner", "links", "turn", "past_links"];
const PKEYS: [&str; 13] =
    ["life", "hand", "deck", "grave", "banish", "pitch", "arsenal", "auras", "items", "allies", "resources", "ally_state", "char"];
const PROMPTS: [&str; 8] = ["CHOOSEHAND", "MAYCHOOSEHAND", "CHOOSEMULTIZONE", "MAYCHOOSEMULTIZONE", "MAYCHOOSEDECK", "BUTTONINPUT", "CHOOSEARCANE", "CHOOSEHANDCANCEL"];

fn diff_state(e: &Value, t: &Value) -> Vec<Value> {
    let mut d = Vec::new();
    for k in KEYS {
        if e[k] != t[k] {
            d.push(json!([k, e[k], t[k]]));
        }
    }
    for p in ["p1", "p2"] {
        for k in PKEYS {
            if e[p][k] != t[p][k] {
                d.push(json!([format!("{p}.{k}"), e[p][k], t[p][k]]));
            }
        }
    }
    if let Some(ph) = t["phase"].as_str() {
        if PROMPTS.contains(&ph) && e["options"] != t["options"] {
            d.push(json!(["options", e["options"], t["options"]]));
        }
    }
    d
}

/// snapshot_x と talishar_x の葉を比べる（replay.rs の walk と同じ: エンジン側にある葉だけ）。
fn walk(path: &str, e: &Value, t: &Value, d: &mut Vec<Value>) {
    match (e, t) {
        (Value::Object(a), Value::Object(b)) => {
            for (k, v) in a {
                walk(&format!("{path}.{k}"), v, b.get(k).unwrap_or(&Value::Null), d);
            }
        }
        _ => {
            if e != t {
                d.push(json!([path, e, t]));
            }
        }
    }
}

fn sync_decks(g: &mut Game, t: &Value) -> Vec<u8> {
    let mut synced = Vec::new();
    for (k, p) in ["p1", "p2"].iter().enumerate() {
        if let Some(a) = t[*p]["deck"].as_array() {
            let ids: Vec<gravy_engine::types::CardId> = a.iter().filter_map(|x| gravy_engine::cards_gen::card_by_id(x.as_str().unwrap_or(""))).collect();
            let cur: Vec<gravy_engine::types::CardId> = g.p[k].deck.as_slice().to_vec();
            let mut a1 = ids.clone();
            let mut b1 = cur.clone();
            a1.sort_unstable();
            b1.sort_unstable();
            if ids != cur && a1 == b1 && g.set_deck_order(k as u8, &ids) {
                synced.push(k as u8 + 1);
            }
        }
    }
    synced
}

fn reply(g: &Game, extra: Map<String, Value>, out: &mut impl Write) {
    let mut l = ActionList::default();
    g.legal(&mut l);
    let legal: Vec<Value> = l.as_slice().iter().map(|&a| json!([a.index(), g.normalize(a)])).collect();
    let mut ob = vec![0u8; OBS_DIM];
    let viewer = g.to_act();
    obs::write_policy_obs(g, viewer, &mut ob);
    let mut v = json!({
        "state": g.snapshot(),
        "x": g.snapshot_x(),
        "legal": legal,
        "current": if g.is_over() { 0 } else { viewer as u64 + 1 },
        "winner": g.winner(),
        "obs": ob,
    });
    let m = v.as_object_mut().unwrap();
    for (k, x) in extra {
        m.insert(k, x);
    }
    writeln!(out, "{}", v).unwrap();
    out.flush().unwrap();
}

fn start(first: &str) -> Result<(Config, u64), String> {
    let v: Value = serde_json::from_str(first).map_err(|e| e.to_string())?;
    if let Some(sc) = v.get("scenario") {
        return Ok((Config::from_scenario_json(&sc.to_string())?, v["seed"].as_u64().unwrap_or(1)));
    }
    if let Some(d) = v.get("deck") {
        let seed = v["seed"].as_u64().unwrap_or(1);
        let txt = match d {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        return Ok((Config::from_deck_json(&txt, seed)?, seed));
    }
    if v.get("p1").is_some() {
        return Ok((Config::from_scenario_json(first)?, 1));
    }
    Err("開始の行は {\"scenario\":…}・{\"deck\":…,\"seed\":n}・シナリオのどれか".into())
}

fn main() {
    // 開発用: GRAVY_ALLOW_UNIMPL=1 なら、未実装の印のカードを含むデッキも受け付ける（config.rs）
    if gravy_engine::config::allow_unimplemented_from_env() {
        eprintln!("注意: GRAVY_ALLOW_UNIMPL=1（未実装の印のカードも受け付ける。開発用）");
    }
    let stdin = std::io::stdin();
    let mut lines = stdin.lock().lines();
    let first = lines.next().unwrap().unwrap();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    let (cfg, seed) = match start(&first) {
        Ok(x) => x,
        Err(e) => {
            writeln!(out, "{}", json!({ "error": e })).unwrap();
            return;
        }
    };
    let mut g = Game::new(&cfg, seed);
    let mut hello = Map::new();
    hello.insert("obs_version".into(), json!(OBS_VERSION));
    hello.insert("obs_dim".into(), json!(OBS_DIM));
    hello.insert("cobs_dim".into(), json!(gravy_engine::obs::COBS_DIM));
    hello.insert("n_actions".into(), json!(N_ACTIONS));
    reply(&g, hello, &mut out);
    let mut l = ActionList::default();
    for line in lines {
        let line = line.unwrap();
        if line.trim().is_empty() {
            break;
        }
        let v: Value = serde_json::from_str(&line).unwrap_or(json!({}));
        let mut extra = Map::new();
        if let Some(a) = v.get("a").and_then(|x| x.as_u64()) {
            g.legal(&mut l);
            let act = Action::from_index(a as usize);
            if l.as_slice().iter().any(|&b| b == act && b.index() == a as usize) {
                // Talishar がこの手で無作為に選んだ結果（ダイス・無作為に捨てる・追放する）に合わせる（replay と同じ rig_from）
                if let Some(r) = v.get("rig") {
                    g.rig = gravy_engine::rig::rig_from(&g, &r["log"], &r["next"]);
                }
                g.step(act);
            } else {
                extra.insert("error".into(), json!(format!("合法手にない行動 {a}")));
            }
        }
        if let Some(n) = v.get("n") {
            g.legal(&mut l);
            match l.as_slice().iter().copied().find(|&a| &g.normalize(a) == n) {
                Some(a) => g.step(a),
                None => {
                    extra.insert("error".into(), json!(format!("合法手にない正規化入力 {n}")));
                }
            }
        }
        if let Some(d) = v.get("deck").and_then(|d| d.as_array()) {
            let p = d.first().and_then(|x| x.as_u64()).unwrap_or(1).clamp(1, 2) as u8 - 1;
            let ids: Vec<gravy_engine::types::CardId> = d
                .get(1)
                .and_then(|x| x.as_array())
                .map(|a| a.iter().filter_map(|x| gravy_engine::cards_gen::card_by_id(x.as_str().unwrap_or(""))).collect())
                .unwrap_or_default();
            if !g.set_deck_order(p, &ids) {
                extra.insert("error".into(), json!("デッキ順を上書きできない（中身が違う）"));
            }
        }
        if let Some(t) = v.get("check") {
            let synced = sync_decks(&mut g, t);
            let e = g.snapshot();
            let mut d = diff_state(&e, t);
            if d.is_empty() && t.get("x").is_some() {
                walk("x", &g.snapshot_x(), &gravy_engine::snapshot::talishar_x(t), &mut d);
            }
            extra.insert("diff".into(), Value::Array(d));
            if !synced.is_empty() {
                extra.insert("synced".into(), json!(synced));
            }
        }
        reply(&g, extra, &mut out);
    }
}
