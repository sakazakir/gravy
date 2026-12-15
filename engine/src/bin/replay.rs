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

/// HTML のタグを落とした文字列（Talishar のログはカード名をリンクのタグで包む）。
fn strip_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut depth = 0;
    for ch in s.chars() {
        match ch {
            '<' => depth += 1,
            '>' if depth > 0 => depth -= 1,
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out
}

/// この手の Talishar のログに出た無作為の処理の跡（PR #22 レビュー 軽微9: 照合を緩めないよう、ログに捨てる・追放の行が
/// あるカードだけを rig の候補にする）。
/// - 捨てた: 「<名前> was discarded」（DiscardRandom の WriteLog、CardLogic.php:4450-4465 の流れ）
/// - 追放した: 「<名前> was banished.」「<名前>, <名前>, <名前> were banished.」（RandomBanish3GY、MONBrute.php:98）
/// - 威圧: 「Player N banishes a card face down」
struct RandLog {
    discarded: Vec<String>,
    banished: Vec<String>,
    face_down: usize,
}

impl RandLog {
    fn read(log: &Value) -> RandLog {
        let mut r = RandLog { discarded: Vec::new(), banished: Vec::new(), face_down: 0 };
        for l in log.as_array().into_iter().flatten().filter_map(|x| x.as_str()) {
            let t = strip_tags(l);
            let t = t.trim();
            if let Some(n) = t.strip_suffix(" was discarded") {
                r.discarded.push(n.to_string());
            } else if t.ends_with(" was banished.") || t.ends_with(" were banished.") {
                r.banished.push(t.to_string());
            } else if t.contains("banishes a card face down") {
                r.face_down += 1;
            }
        }
        r
    }
    fn was_discarded(&self, c: u8) -> bool {
        let n = gravy_engine::cards_gen::CARDS[c as usize & 0x7f].name;
        self.discarded.iter().any(|x| x == n)
    }
    fn was_banished(&self, c: u8) -> bool {
        let n = gravy_engine::cards_gen::CARDS[c as usize & 0x7f].name;
        // ログの行から名前を完全一致で探す（"Vigor" ⊂ "Vigorous Smashup" のような部分一致を避ける。PR #22 再レビュー R6）。
        // 1 行に複数の名前が並ぶことがあるので、区切り（", " と " and "）で分けた各片と比べる。名前自体がカンマを含むカード
        // （"Blasmophet, the Soul Harvester" など）は、行全体の中で前後が名前の境目になっている出現も数える
        self.banished.iter().any(|x| name_in_line(x, n))
    }
}

/// line の中に name が「名前として」出てくるか（前後が英数字でない、かつ後ろに ", the" などの続きが付かない）。
fn name_in_line(line: &str, name: &str) -> bool {
    let b = line.as_bytes();
    let mut from = 0;
    while let Some(k) = line[from..].find(name) {
        let s = from + k;
        let e = s + name.len();
        let pre_ok = s == 0 || !(b[s - 1] as char).is_alphanumeric();
        let post_ok = e == b.len() || !(b[e] as char).is_alphanumeric();
        // "Blasmophet" の後ろに ", the …" が続くなら、それは別の（長い）名前の一部
        let longer = gravy_engine::cards_gen::CARDS.iter().any(|c| c.name.len() > name.len() && c.name.starts_with(name) && line[s..].starts_with(c.name));
        if pre_ok && post_ok && !longer {
            return true;
        }
        from = s + 1;
    }
    false
}

/// 次の行の state から、この手で Talishar が無作為に選んだ結果を読む（v2）。
/// - ダイス: この行の入力の Talishar のログの「🎲N was rolled.」（CS_DieRoll は層の解決の後に消える: CardLogic.php:628 ClearDieRoll）
/// - 捨てるカード: 墓地の末尾に増えたカード（今の墓地が次の墓地の先頭と同じとき）と、追放に増えたカードのうち手札にあるもの
///   （Engulfing Shadows は墓地の代わりに追放へ）。DiscardRandom は手札にある最初の候補を使う
/// - 墓地から追放（RandomBanish3GY）: 追放に増えた表向きのカードを、今の墓地の表向きのカードから順に探した添字（取り除きながら）
/// どれも、この手のログにそのカードを捨てた・追放した行（RandLog）があるときだけ入れる。無作為の処理でない手（選んで捨てる・
/// 効果で追放する）では、エンジンが無作為に選んでも記録の結果を押し付けないので、違いは不一致として出る。
fn rig_from(g: &Game, log: &Value, next: &Value) -> gravy_engine::game::Rig {
    use gravy_engine::cards_gen::card_by_id;
    use gravy_engine::game::FACE_DOWN;
    let mut r = gravy_engine::game::Rig::default();
    let rl = RandLog::read(log);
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
        // v2 K1・K2: 追放からプレイしたカードは同じ手で追放領域から抜ける（NetworkingLibraries.php:3139-3141）。今の並びのうち次にも
        // 残っている分（前から突き合わせ、次に無いカードは抜けたとみなす）の後ろが新しい分
        let mut kept = 0;
        for &c in pl.banish.as_slice() {
            if kept < ban_next.len() && ban_next[kept].0 == c & 0x7f {
                kept += 1;
            }
        }
        let new_ban: Vec<(u8, bool)> = ban_next[kept..].to_vec();
        // 捨てるカードの候補
        // K1: 次の行で手札の枚数が減っていないカードは候補にしない（同じ手でプレイ中の同名のカードが墓地へ置かれ、手札の別のカードが
        // 捨てられて追放へ行った g21132 #162: Bloodrush Bellow の解決と Engulfing Shadows）。引き直しで枚数が戻る筋（捨てた後に同名の
        // カードを引いた /tmp/k2/s_h2/g73011 #230）では候補が残らないので、そのときは絞らずにもう一度集める（統合で足した）
        let hand_next: Vec<u8> = ids_of(&next[*p]["hand"]).iter().filter_map(|s| card_by_id(s)).collect();
        let left_hand = |c: u8| hand_next.iter().filter(|&&x| x == c).count() < pl.hand.count(c);
        let any_left = pl.hand.as_slice().iter().any(|&c| left_hand(c));
        let push_hand = |c: u8, filt: bool, r: &mut gravy_engine::game::Rig| {
            // v2 K2: 「1 枚引いてから無作為に捨てる」（Deadwood Rumbler）は引いたカード（今のデッキの一番上）も候補
            let drawn = !pl.deck.is_empty() && pl.deck.c[0] == c;
            if ((pl.hand.find(c).is_some() && (!filt || !any_left || left_hand(c))) || drawn) && (r.n_hand as usize) < r.hand.len() {
                r.hand[r.n_hand as usize] = c;
                r.n_hand += 1;
            }
        };
        let n_hand0 = r.n_hand;
        for filt in [true, false] {
            if !filt && r.n_hand != n_hand0 {
                break;
            }
            if grave_next.len() > grave_now.len() && grave_next[..grave_now.len()] == grave_now[..] {
                for &c in &grave_next[grave_now.len()..] {
                    if rl.was_discarded(c) {
                        push_hand(c, filt, &mut r);
                    }
                }
            }
            for (j, &(c, down)) in new_ban.iter().enumerate() {
                // 裏向きでも威圧（":int"。Intimidate は手札から無作為に追放する: GameLogic.php:3269-3282）は候補にする（v2 K3）
                let int = ids_of(&next[*p]["banish"]).get(kept + j).map_or(false, |s| s.ends_with(":int"));
                if (!down && (rl.was_discarded(c) || rl.was_banished(c))) || (int && rl.face_down > 0) {
                    push_hand(c, filt, &mut r);
                }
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
            if down || !rl.was_banished(c) {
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
/// 複数選択の組（エンジンの 1 枚ずつの選び方を最後までたどる）を、記録の正規化入力と同じ文字列にして集める。
fn multi_sets(g: &Game, path: &mut Vec<u8>, out: &mut BTreeSet<String>) {
    let mut l = ActionList::default();
    g.legal(&mut l);
    for &a in l.as_slice() {
        path.push(a.card());
        if path.len() == 6 {
            let mut names: Vec<&str> = path.iter().map(|&c| gravy_engine::cards_gen::CARDS[c as usize].id).collect();
            names.sort();
            let items: Vec<Value> = names.iter().map(|n| serde_json::json!({"zone": "mygrave", "card": n})).collect();
            out.insert(serde_json::json!({"t": "multi", "items": items}).to_string());
        } else {
            let mut h = g.clone();
            h.step(a);
            multi_sets(&h, path, out);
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
            let pool = &row["legal"][0];
            if pool["t"] == "multi_pool" {
                // 記録は選べるカードの一覧と枚数の範囲だけを持つ（legal.php）。エンジンの選択肢（墓地の表向きのカード）と名前の多重集合で比べる
                let mut tn: Vec<String> = pool["items"].as_array().map(|a| a.iter().map(|x| x["card"].as_str().unwrap_or("").to_string() + if x["down"] == true { "(down)" } else { "" }).collect()).unwrap_or_default();
                let mut en: Vec<String> = g.opts[..g.n_opts as usize].iter().filter(|o| o.zone == Z_MYGRAVE).map(|o| gravy_engine::cards_gen::CARDS[g.opt_card(*o) as usize & 0x7f].id.to_string()).collect();
                tn.sort();
                en.sort();
                if tn != en || pool["min"] != 6 || pool["max"] != 6 {
                    return (matched, format!("合法手 #{} (複数選択の一覧): engine {:?} / talishar {:?} min {} max {}", row["k"], en, tn, pool["min"], pool["max"]));
                }
            } else {
                let tk: BTreeSet<String> = row["legal"].as_array().map(|a| a.iter().map(|x| x.to_string()).collect()).unwrap_or_default();
                let mut ek = BTreeSet::new();
                multi_sets(&g, &mut Vec::new(), &mut ek);
                if ek != tk {
                    return (matched, format!("合法手 #{} (複数選択): engine {} 組 / talishar {} 組", row["k"], ek.len(), tk.len()));
                }
            }
            let mut ids: Vec<u8> = row["input"]["items"].as_array().map(|a| a.iter().filter_map(|x| gravy_engine::cards_gen::card_by_id(x["card"].as_str().unwrap_or(""))).collect()).unwrap_or_default();
            ids.sort();
            if let Some(next) = rows.get(ri + 1) {
                g.rig = rig_from(&g, &row["log"], &next["state"]);
            }
            for c in ids {
                g.legal(&mut l);
                let Some(&a) = l.as_slice().iter().find(|a| a.kind() == A_CHOOSE && a.card() == c) else {
                    return (matched, format!("入力が見つからない #{}（複数選択の {}）", row["k"], c));
                };
                g.step(a);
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
