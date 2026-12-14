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

fn ids_of(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default()
}

/// 次の行の state から、この手で Talishar が無作為に選んだ結果を読む（v2）。
/// - ダイス: この行の入力の Talishar のログの「🎲N was rolled.」（CS_DieRoll は層の解決の後に消える: CardLogic.php:628 ClearDieRoll）
/// - 捨てるカード: 墓地の末尾に増えたカード（今の墓地が次の墓地の先頭と同じとき）と、追放に増えたカードのうち手札にあるもの
///   （Engulfing Shadows は墓地の代わりに追放へ）。DiscardRandom は手札にある最初の候補を使う
/// - 墓地から追放（RandomBanish3GY）: 追放に増えた表向きのカードを、今の墓地の表向きのカードから順に探した添字（取り除きながら）
fn rig_from(g: &Game, log: &Value, next: &Value) -> gravy_engine::game::Rig {
    use gravy_engine::cards_gen::card_by_id;
    use gravy_engine::game::FACE_DOWN;
    let mut r = gravy_engine::game::Rig::default();
    for l in log.as_array().into_iter().flatten().filter_map(|x| x.as_str()) {
        if let Some(pos) = l.find(" was rolled.") {
            let d: String = l[..pos].chars().filter(|c| c.is_ascii_digit()).collect();
            if let Ok(v) = d.parse::<u8>() {
                if (r.n_die as usize) < r.die.len() {
                    r.die[r.n_die as usize] = v;
                    r.n_die += 1;
                }
            }
        }
    }
    for (k, p) in ["p1", "p2"].iter().enumerate() {
        let pl = &g.p[k];
        let grave_now: Vec<u8> = pl.grave.as_slice().iter().map(|&c| c & 0x7f).collect();
        let grave_next: Vec<u8> = ids_of(&next[*p]["grave"]).iter().filter_map(|s| card_by_id(s)).collect();
        let ban_now = pl.banish.len();
        let ban_next: Vec<(u8, bool)> = ids_of(&next[*p]["banish"])
            .iter()
            .filter_map(|s| {
                let (n, down) = match s.strip_suffix(":down") {
                    Some(n) => (n, true),
                    None => (s.strip_suffix(":int").unwrap_or(s), s.ends_with(":int")),
                };
                card_by_id(n).map(|c| (c, down))
            })
            .collect();
        // K1: 追放からプレイしたカードは同じ手で追放領域から抜ける（NetworkingLibraries.php:3139-3141）ので、今の追放を次の追放の先頭と
        // 前から突き合わせ（次に無いカードは抜けたとみなす）、合わなかった残りを「増えたカード」とする
        let _ = ban_now;
        let mut bi = 0;
        for &c in pl.banish.as_slice() {
            if bi < ban_next.len() && ban_next[bi].0 == c & 0x7f {
                bi += 1;
            }
        }
        let new_ban: Vec<(u8, bool)> = ban_next[bi..].to_vec();
        // 捨てるカードの候補
        // K1: 次の行で手札の枚数が減っていないカードは候補にしない（同じ手でプレイ中の同名のカードが墓地へ置かれ、手札の別のカードが
        // 捨てられて追放へ行った g21132 #162: Bloodrush Bellow の解決と Engulfing Shadows）。引き直しで枚数が戻る筋だけは区別できない
        let hand_next: Vec<u8> = ids_of(&next[*p]["hand"]).iter().filter_map(|s| card_by_id(s)).collect();
        let left_hand = |c: u8| hand_next.iter().filter(|&&x| x == c).count() < pl.hand.count(c);
        let any_left = pl.hand.as_slice().iter().any(|&c| left_hand(c));
        let push_hand = |c: u8, r: &mut gravy_engine::game::Rig| {
            if pl.hand.find(c).is_some() && (!any_left || left_hand(c)) && (r.n_hand as usize) < r.hand.len() {
                r.hand[r.n_hand as usize] = c;
                r.n_hand += 1;
            }
        };
        if grave_next.len() > grave_now.len() && grave_next[..grave_now.len()] == grave_now[..] {
            for &c in &grave_next[grave_now.len()..] {
                push_hand(c, &mut r);
            }
        }
        for &(c, down) in &new_ban {
            if !down {
                push_hand(c, &mut r);
            }
        }
        // 墓地から追放した添字: 今の墓地と次の墓地を前から突き合わせ、次に無い位置を「取り除かれた」とする（同じカードが 2 枚あっても
        // どちらの位置かが分かる）。追放に増えた順に、そのカードの取り除かれた位置を、その時点の添字（前に取り除いた分を詰めた値）にする
        let cur: Vec<u8> = pl.grave.as_slice().to_vec();
        let mut removed = vec![false; cur.len()];
        let mut j = 0;
        for (i, &x) in cur.iter().enumerate() {
            if j < grave_next.len() && grave_next[j] == x & 0x7f {
                j += 1;
            } else {
                removed[i] = true;
            }
        }
        let mut taken = vec![false; cur.len()];
        for &(c, down) in &new_ban {
            if down {
                continue;
            }
            if let Some(pos) = (0..cur.len()).find(|&i| removed[i] && !taken[i] && cur[i] == c && cur[i] & FACE_DOWN == 0) {
                let idx = pos - taken[..pos].iter().filter(|&&t| t).count();
                taken[pos] = true;
                if (r.n_grave as usize) < r.grave.len() {
                    r.grave[r.n_grave as usize] = idx as u8;
                    r.n_grave += 1;
                }
            }
        }
    }
    r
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
