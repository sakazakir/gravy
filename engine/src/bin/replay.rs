//! Talishar の記録（traces/g<seed>.jsonl、docs/TALISHAR_PROTOCOL.md §6）をエンジンで再生して照合する。
//! 使い方: replay [-v] [--loose] <trace.jsonl>…
//!
//! 1 行目のシナリオで開始し、各行で (1) 状態の主な項目（tools/lockstep.py の KEYS・PKEYS と同じ）、(2) 合法手の集合
//! （正規化入力）を比べ、(1b) 既定では state.x の項目（今ターンの効果、class state のカウンター、墓地の裏向き、アーセナルの向き、
//! Ally・装備の状態、資源、combat chain state の一部。Game::snapshot_x）も比べ、(3) 記録の input をエンジンの合法手から探して進める。最初の食い違いでその局を止める。
//! 乱数（Call to the Grave のシャッフル）は、記録の行に `shuffled` があるプレイヤーだけ、次の行の state のデッキ順で上書きする。
//! v2: 毎手、無作為の結果（捨てるカード・墓地から追放するカード・ダイスの目）を
//! 次の行の state から読んで `Game.rig` に入れてから進める（`rig_from`）。読めた値が使えなければエンジンは自分の乱数で選ぶので、
//! 違えば次の行の照合で不一致として出る。

use gravy_engine::types::*;
use gravy_engine::rig::rig_from;
use gravy_engine::{Config, Game};
use serde_json::Value;
use std::collections::BTreeSet;

const KEYS: [&str; 11] = ["phase", "current", "main", "winner", "ap", "layers", "chain", "chain_owner", "links", "turn", "past_links"];
const PKEYS: [&str; 13] =
    ["life", "hand", "deck", "grave", "banish", "pitch", "arsenal", "auras", "items", "allies", "resources", "ally_state", "char"];
const PROMPTS: [&str; 8] = ["CHOOSEHAND", "MAYCHOOSEHAND", "CHOOSEMULTIZONE", "MAYCHOOSEMULTIZONE", "MAYCHOOSEDECK", "BUTTONINPUT", "CHOOSEARCANE", "CHOOSEHANDCANCEL"];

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

/// 前の行の入力でシャッフルされた（記録の `shuffled` に入っている）プレイヤーだけ、デッキ順を記録で上書きする。
/// それ以外のプレイヤーは上書きしないので、並びが違えば diff_state が不一致として報告する（PR #1 レビュー 軽微2）。
fn sync_decks(g: &mut Game, t: &Value, shuffled: [bool; 2]) {
    for (k, p) in ["p1", "p2"].iter().enumerate() {
        if !shuffled[k] {
            continue;
        }
        if let Some(a) = t[*p]["deck"].as_array() {
            let ids: Vec<gravy_engine::types::CardId> = a.iter().filter_map(|x| gravy_engine::cards_gen::card_by_id(x.as_str().unwrap_or(""))).collect();
            let cur: Vec<gravy_engine::types::CardId> = g.p[k].deck.as_slice().to_vec();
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
/// 複数選択の組（エンジンの 1 枚ずつの選び方を最後までたどる）を、記録の正規化入力と同じ文字列にして集める。
/// v3 担当 H: 枚数は `viserai_h::multi_total`（Soul Harvest は 6、Call for Backup は 1〜2、Permanent Interment は払った量）。
fn multi_sets(g: &Game, total: usize, zone: &str, path: &mut Vec<gravy_engine::types::CardId>, out: &mut BTreeSet<String>) {
    let mut l = ActionList::default();
    g.legal(&mut l);
    for &a in l.as_slice() {
        path.push(a.card());
        if path.len() == total {
            let mut names: Vec<&str> = path.iter().map(|&c| gravy_engine::cards_gen::CARDS[c as usize].id).collect();
            names.sort();
            let items: Vec<Value> = names.iter().map(|n| serde_json::json!({"zone": zone, "card": n})).collect();
            out.insert(serde_json::json!({"t": "multi", "items": items}).to_string());
        } else {
            let mut h = g.clone();
            h.step(a);
            multi_sets(&h, total, zone, path, out);
        }
        path.pop();
    }
}

fn replay(path: &str, verbose: bool, strict: bool) -> (usize, String) {
    let text = std::fs::read_to_string(path).expect("trace");
    let mut lines = text.lines();
    let head: Value = serde_json::from_str(lines.next().unwrap_or("{}")).unwrap_or(Value::Null);
    let cfg = match Config::from_scenario_json(&head["scenario"].to_string()) {
        Ok(c) => c,
        Err(e) => return (0, format!("シナリオを読めない: {e}")),
    };
    let mut g = Game::new(&cfg, head["seed"].as_u64().unwrap_or(1));
    // 記録の版 1（PR #22 レビュー 重大3・4 の前）の legal.php は、追放のカード・今ターンの効果の同じ名前の入力を状態によらず 1 つに
    // まとめていた（"i" が無い）。その記録では、エンジンの状態の組（A_ALT の "i"）を名前に戻して比べる（前と同じ照合）。
    // 記録の入力は Talishar の最初の添字（= エンジンの 1 組目）なので、手も 1 組目を選ぶ。版 2 以降は組ごとに比べる
    let by_name = head["v"].as_u64().unwrap_or(1) < 2;
    let norm = |g: &Game, a: Action| -> String {
        let mut v = g.normalize(a);
        if by_name {
            if let Some(o) = v.as_object_mut() {
                o.remove("i");
            }
        }
        v.to_string()
    };
    let mut l = ActionList::default();
    let mut matched = 0usize;
    let ctx_diag = std::env::var("CTX_DIAG").is_ok();
    let mut ctx_reported = false;
    let mut shuffled = [false; 2];
    let rows: Vec<Value> = lines.filter_map(|l| serde_json::from_str(l).ok()).collect();
    for (ri, row) in rows.iter().enumerate() {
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
            d = gravy_engine::snapshot::diff_x(&g.snapshot_x(), &gravy_engine::snapshot::talishar_x(t));
        }
        if !d.is_empty() {
            if std::env::var("DUMP_DIFF").is_ok() {
                // 診断用: 食い違った時点の engine の状態を出す
                println!("  engine: {}", e);
                g.legal(&mut l);
                let ek: Vec<String> = l.as_slice().iter().map(|&a| norm(&g, a)).collect();
                println!("  engine legal: {:?}", ek);
            }
            return (matched, format!("状態 #{}: {}", row["k"], d[..d.len().min(3)].join(" | ")));
        }
        if row["input"].is_null() {
            return (matched, if row.get("stop").is_some() { "打ち切り（記録側）".into() } else { "終局".into() });
        }
        // v2 K2: 複数選択（MULTICHOOSEDISCARD）。エンジンは 1 枚ずつ 6 手に分けるので、組の集合を比べてから順に与える
        if row["input"]["t"] == "multi" {
            let total = gravy_engine::cards::viserai_h::multi_total(&g).unwrap_or(6);
            let (mzone, zname) = if g.phase == gravy_engine::cards::viserai_h::PH_VH_MULTIBAN { (gravy_engine::cards::levia_k2::Z_MYBANISH, "mybanish") } else { (Z_MYGRAVE, "mygrave") };
            let pool = &row["legal"][0];
            if pool["t"] == "multi_pool" {
                // 記録は選べるカードの一覧と枚数の範囲だけを持つ（legal.php）。エンジンの選択肢（墓地の表向きのカード）と名前の多重集合で比べる
                // v3 担当 G: Invert Existence（MULTICHOOSETHEIRDISCARD、0〜2 枚）
                if let Some((cards, max)) = gravy_engine::cards::viserai_g::multi_pool(&g) {
                    let mut tn: Vec<String> = pool["items"].as_array().map(|a| a.iter().map(|x| x["card"].as_str().unwrap_or("").to_string() + if x["down"] == true { "(down)" } else { "" }).collect()).unwrap_or_default();
                    let mut en: Vec<String> = cards.iter().map(|&c| gravy_engine::cards_gen::CARDS[c as usize].id.to_string()).collect();
                    tn.sort();
                    en.sort();
                    if tn != en || pool["min"] != 0 || pool["max"] != max {
                        return (matched, format!("合法手 #{} (複数選択の一覧): engine {:?} max {} / talishar {:?} min {} max {}", row["k"], en, max, tn, pool["min"], pool["max"]));
                    }
                } else {
                let mut tn: Vec<String> = pool["items"].as_array().map(|a| a.iter().map(|x| x["card"].as_str().unwrap_or("").to_string() + if x["down"] == true { "(down)" } else { "" }).collect()).unwrap_or_default();
                // v3 I: Spoiled Skull（MULTICHOOSEBANISH）は追放領域から 3 枚、v3 担当 H は multi_total のゾーン
                let (zone, need) = if gravy_engine::cards::viserai_i::is_my_phase(g.phase) { (gravy_engine::cards::levia_k2::Z_MYBANISH, 3) } else { (mzone, total) };
                let mut en: Vec<String> = g.opts[..g.n_opts as usize].iter().filter(|o| o.zone() == zone).map(|o| gravy_engine::cards_gen::CARDS[g.opt_card(*o) as usize].id.to_string()).collect();
                tn.sort();
                en.sort();
                if tn != en || pool["min"] != need || pool["max"] != need {
                    return (matched, format!("合法手 #{} (複数選択の一覧): engine {:?} / talishar {:?} min {} max {}", row["k"], en, tn, pool["min"], pool["max"]));
                }
                }
            } else {
                let tk: BTreeSet<String> = row["legal"].as_array().map(|a| a.iter().map(|x| x.to_string()).collect()).unwrap_or_default();
                let mut ek = BTreeSet::new();
                multi_sets(&g, total, zname, &mut Vec::new(), &mut ek);
                if ek != tk {
                    return (matched, format!("合法手 #{} (複数選択): engine {} 組 / talishar {} 組", row["k"], ek.len(), tk.len()));
                }
            }
            let mut ids: Vec<gravy_engine::types::CardId> = row["input"]["items"].as_array().map(|a| a.iter().filter_map(|x| gravy_engine::cards_gen::card_by_id(x["card"].as_str().unwrap_or(""))).collect()).unwrap_or_default();
            ids.sort();
            for c in ids {
                // rig は step の終わりに捨てられるので、1 枚ごとに入れ直す（v3 I: Spoiled Skull は 3 枚目の後に解決まで進む）
                if let Some(next) = rows.get(ri + 1) {
                    g.rig = rig_from(&g, &row["log"], &next["state"]);
                }
                g.legal(&mut l);
                let Some(&a) = l.as_slice().iter().find(|a| a.kind() == A_CHOOSE && a.card() == c) else {
                    return (matched, format!("入力が見つからない #{}（複数選択の {}）", row["k"], c));
                };
                g.step(a);
            }
            // v3 担当 G: 上限まで選ばなかったら、パスで選び終える
            if g.phase == gravy_engine::cards::viserai_g::PH_VG_MULTI {
                g.step(Action::PASS);
            }
            matched += 1;
            continue;
        }
        g.legal(&mut l);
        let ek: BTreeSet<String> = l.as_slice().iter().map(|&a| norm(&g, a)).collect();
        let tk: BTreeSet<String> = row["legal"].as_array().map(|a| a.iter().map(|x| x.to_string()).collect()).unwrap_or_default();
        if ek != tk {
            let eo: Vec<_> = ek.difference(&tk).cloned().collect();
            let to: Vec<_> = tk.difference(&ek).cloned().collect();
            return (matched, format!("合法手 #{} ({}): engine だけ {:?} / talishar だけ {:?}", row["k"], t["phase"], eo, to));
        }
        let want = row["input"].to_string();
        let Some(&a) = l.as_slice().iter().find(|&&a| norm(&g, a) == want) else {
            return (matched, format!("入力が見つからない #{}: {want}", row["k"]));
        };
        if verbose {
            println!("  #{} {} p{} -> {want}", row["k"], t["phase"], t["current"]);
        }
        // 記録の `rand` は当てにしない（Scabskin の目は Talishar が合法手の列挙の中で振ってファイルに残し、本番の入力ではその目を
        // 乱数なしで使う: ParseGamestate.php RecordedScabskinRoll）。毎手、次の行から読む（無作為の処理が無い手では使われない）
        if let Some(next) = rows.get(ri + 1) {
            g.rig = rig_from(&g, &row["log"], &next["state"]);
        }
        g.step(a);
        matched += 1;
    }
    (matched, "記録の終わり".into())
}

fn main() {
    // 開発用: GRAVY_ALLOW_UNIMPL=1 なら、未実装の印のカードを含むデッキも受け付ける（config.rs）
    if gravy_engine::config::allow_unimplemented_from_env() {
        eprintln!("注意: GRAVY_ALLOW_UNIMPL=1（未実装の印のカードも受け付ける。開発用）");
    }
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
