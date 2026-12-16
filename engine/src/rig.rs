//! Talishar の記録（ログと次の状態）から、その手で Talishar が無作為に選んだ結果（ダイス・無作為に捨てる・追放する）を読み、
//! エンジンの `Game.rig` に入れる値を作る。replay（記録の照合）と policy_serve（方策の fuzz）が同じものを使う。
//! 学習の対局では使わない（rig が空ならエンジンは自分の乱数で選ぶ）。
//! 限界: Talishar では選択・決まった処理なのにエンジンが誤って無作為にしていると、rig が Talishar の結果に合わせてしまい
//! そのずれは表に出ない（rig を入れるのはログに無作為の処理の行があるときだけなので、選択の処理は普通は通らない）。

use crate::game::Game;
use serde_json::Value;

pub fn ids_of(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default()
}

/// HTML のタグを落とした文字列（Talishar のログはカード名をリンクのタグで包む）。
pub fn strip_tags(s: &str) -> String {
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
    fn was_discarded(&self, c: crate::types::CardId) -> bool {
        let n = crate::cards_gen::CARDS[c as usize].name;
        self.discarded.iter().any(|x| x == n)
    }
    fn was_banished(&self, c: crate::types::CardId) -> bool {
        let n = crate::cards_gen::CARDS[c as usize].name;
        // ログの行から名前を完全一致で探す（"Vigor" ⊂ "Vigorous Smashup" のような部分一致を避ける。PR #22 再レビュー R6）。
        // 1 行に複数の名前が並ぶことがあるので、区切り（", " と " and "）で分けた各片と比べる。名前自体がカンマを含むカード
        // （"Blasmophet, the Soul Harvester" など）は、行全体の中で前後が名前の境目になっている出現も数える
        self.banished.iter().any(|x| name_in_line(x, n))
    }
}

/// line の中に name が「名前として」出てくるか（前後が英数字でない、かつ後ろに ", the" などの続きが付かない）。
pub fn name_in_line(line: &str, name: &str) -> bool {
    let b = line.as_bytes();
    let mut from = 0;
    while let Some(k) = line[from..].find(name) {
        let s = from + k;
        let e = s + name.len();
        let pre_ok = s == 0 || !(b[s - 1] as char).is_alphanumeric();
        let post_ok = e == b.len() || !(b[e] as char).is_alphanumeric();
        // "Blasmophet" の後ろに ", the …" が続くなら、それは別の（長い）名前の一部
        let longer = crate::cards_gen::CARDS.iter().any(|c| c.name.len() > name.len() && c.name.starts_with(name) && line[s..].starts_with(c.name));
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
pub fn rig_from(g: &Game, log: &Value, next: &Value) -> crate::game::Rig {
    use crate::cards_gen::card_by_id;
    let mut r = crate::game::Rig::default();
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
    // v3 I: Spoiled Skull の無作為の 1 枚（DTDCards.php:2500-2508 の WriteLog「You may play <名前> this turn」）
    for l in log.as_array().into_iter().flatten().filter_map(|x| x.as_str()) {
        let t = strip_tags(l);
        if let Some(n) = t.trim().strip_prefix("You may play ").and_then(|x| x.strip_suffix(" this turn")) {
            if let Some(i) = crate::cards_gen::CARDS.iter().position(|c| c.name == n) {
                r.pick = i as crate::types::CardId;
            }
        }
    }
    for (k, p) in ["p1", "p2"].iter().enumerate() {
        let pl = &g.p[k];
        let grave_now: Vec<crate::types::CardId> = pl.grave.as_slice().iter().map(|&c| c).collect();
        let grave_next: Vec<crate::types::CardId> = ids_of(&next[*p]["grave"]).iter().filter_map(|s| card_by_id(s)).collect();
        let ban_next: Vec<(crate::types::CardId, bool)> = ids_of(&next[*p]["banish"])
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
            if kept < ban_next.len() && ban_next[kept].0 == c {
                kept += 1;
            }
        }
        let new_ban: Vec<(crate::types::CardId, bool)> = ban_next[kept..].to_vec();
        // 捨てるカードの候補
        // K1: 次の行で手札の枚数が減っていないカードは候補にしない（同じ手でプレイ中の同名のカードが墓地へ置かれ、手札の別のカードが
        // 捨てられて追放へ行った g21132 #162: Bloodrush Bellow の解決と Engulfing Shadows）。引き直しで枚数が戻る筋（捨てた後に同名の
        // カードを引いた /tmp/k2/s_h2/g73011 #230）では候補が残らないので、そのときは絞らずにもう一度集める（統合で足した）
        let hand_next: Vec<crate::types::CardId> = ids_of(&next[*p]["hand"]).iter().filter_map(|s| card_by_id(s)).collect();
        let left_hand = |c: crate::types::CardId| hand_next.iter().filter(|&&x| x == c).count() < pl.hand.count(c);
        let any_left = pl.hand.as_slice().iter().any(|&c| left_hand(c));
        let push_hand = |c: crate::types::CardId, filt: bool, r: &mut crate::game::Rig| {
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
        // 切り混ぜの直後にデッキの上から追放された（BanishTop）カード: ログで「Player N deck was shuffled」の後に出た「<名前> was banished.」。
        // 色は次の追放・手札に増えたカードから決める（Beast Within は 6 以上のパワーのカードを追放から手札へ移す）
        {
            let mut after = false;
            let mut names: Vec<String> = Vec::new();
            for l in log.as_array().into_iter().flatten().filter_map(|x| x.as_str()) {
                let t = strip_tags(l);
                let t = t.trim();
                if t.contains(&format!("Player {} deck was shuffled", k + 1)) {
                    after = true;
                    names.clear();
                } else if after {
                    if let Some(n) = t.strip_suffix(" was banished.") {
                        names.push(n.to_string());
                    }
                }
            }
            if !names.is_empty() {
                let mut cands: Vec<crate::types::CardId> = new_ban.iter().map(|&(c, _)| c).collect();
                for &c in &hand_next {
                    if hand_next.iter().filter(|&&x| x == c).count() > pl.hand.count(c) + cands.iter().filter(|&&x| x == c).count() {
                        cands.push(c);
                    }
                }
                r.top_player = k as u8;
                for n in &names {
                    if let Some(pos) = cands.iter().position(|&c| crate::cards_gen::CARDS[c as usize].name == n.as_str()) {
                        if (r.n_top as usize) < r.top.len() {
                            r.top[r.n_top as usize] = cands.remove(pos);
                            r.n_top += 1;
                        }
                    }
                }
            }
        }
        // 墓地から追放した添字: 今の墓地と次の墓地を前から突き合わせ、次に無い位置を「取り除かれた」とする（同じカードが 2 枚あっても
        // どちらの位置かが分かる）。追放に増えた順に、そのカードの取り除かれた位置を、その時点の添字（前に取り除いた分を詰めた値）にする
        let cur: Vec<crate::types::CardId> = pl.grave.as_slice().to_vec();
        let mut removed = vec![false; cur.len()];
        let mut j = 0;
        for (i, &x) in cur.iter().enumerate() {
            if j < grave_next.len() && grave_next[j] == x {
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
            if let Some(pos) = (0..cur.len()).find(|&i| removed[i] && !taken[i] && cur[i] == c && !pl.grave.is_down(i)) {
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
