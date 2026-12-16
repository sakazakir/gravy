//! runner.php の Snapshot() と同じキー・並び・文字列 ID の JSON（照合用。対局の経路では使わない）。
//! runner.php の癖もそのまま写す: layer_cards / layer_players は一番下の層を含まない（Stride(array_slice(.., 2)) のため）。

use crate::game::*;
use crate::types::*;
use serde_json::{json, Value};

fn id(c: CardId) -> &'static str {
    ci(c).id
}

fn layer_name(l: &Layer) -> &'static str {
    match l.kind {
        LK_CARD => id(l.card),
        LK_TRIGGER => "TRIGGER",
        LK_PRETRIGGER => "PRETRIGGER",
        LK_ENDTURN => "ENDTURN",
        LK_RESUMETURN => "RESUMETURN",
        LK_FINALIZE => "FINALIZECHAINLINK",
        LK_RESOLUTION => "RESOLUTIONSTEP",
        LK_ATTACKSTEP => "ATTACKSTEP",
        LK_DEFENDSTEP => "DEFENDSTEP",
        LK_STARTTURN => "STARTTURN",
        LK_ENDPHASE => "ENDPHASE",
        LK_ABILITY => "ABILITY",
        LK_CLOSESTEP => "CLOSESTEP",
        _ => "?",
    }
}

fn zone_prefix(z: u8) -> &'static str {
    match z {
        Z_MYHAND => "MYHAND",
        Z_MYDECK => "MYDECK",
        Z_MYGRAVE => "MYDISCARD",
        Z_THEIRGRAVE => "THEIRDISCARD",
        Z_MYITEMS => "MYITEMS",
        Z_THEIRITEMS => "THEIRITEMS",
        Z_MYALLY => "MYALLY",
        Z_THEIRALLY => "THEIRALLY",
        Z_EFFECT => "CURRENTTURNEFFECTS",
        crate::cards::v11_k1::Z_THEIRARS => "THEIRARS", // v1.1 K1
        Z_MYARS => "MYARS",
        crate::cards::levia_k2::Z_MYBANISH => "MYBANISH", // v2 K2
        _ => "THEIRCHAR",
    }
}

impl Game {
    /// プロンプトの選択肢の文字列（$turn[2]）。優先権の判断点では照合しない値なので "-"。
    pub fn options_string(&self) -> String {
        let opts = &self.opts[..self.n_opts as usize];
        match self.phase {
            PH_CHOOSEHAND | PH_MAYCHOOSEHAND | PH_MAYCHOOSEDECK | PH_CHOOSEDECK | crate::cards::viserai::PH_CHOOSEHANDCANCEL => {
                opts.iter().map(|o| o.idx().to_string()).collect::<Vec<_>>().join(",")
            }
            PH_CHOOSEMZ | PH_MAYCHOOSEMZ => opts
                .iter()
                .map(|o| {
                    if o.zone() == crate::cards::levia_k3::Z_K3 {
                        return crate::cards::levia_k3::mz_string(self, *o); // v2 K3
                    }
                    // MZ の添字は配列の要素数をかけた位置（DiscardPieces 3、ItemPieces 14、AllyPieces 15）
                    let k = match o.zone() {
                        Z_MYGRAVE | Z_THEIRGRAVE => 3,
                        Z_MYITEMS | Z_THEIRITEMS => 14,
                        Z_MYALLY | Z_THEIRALLY => 15,
                        Z_EFFECT => 4, // CurrentTurnEffectPieces
                        crate::cards::levia_k2::Z_MYBANISH => 3, // v2 K2: BanishPieces
                        _ => 1,
                    };
                    format!("{}-{}", zone_prefix(o.zone()), o.idx() as usize * k)
                })
                .collect::<Vec<_>>()
                .join(","),
            // v3: CHOOSEARCANE の選択肢は量（"0,1"）
            crate::cards::viserai::PH_CHOOSEARCANE => opts.iter().map(|o| (o.idx() - crate::cards::viserai::BTN_ARC0 as u16).to_string()).collect::<Vec<_>>().join(","),
            PH_BUTTON => {
                let ability = if self.pend_from == F_HAND { "Ability" } else { "Instant" };
                opts.iter().map(|o| if let Some(l) = crate::cards::levia_k2::button_label(*o) { l } else if let Some(l) = crate::cards::viserai_k::button_label(self, o.idx()) { l } else if crate::cards::viserai_k2::is_desc_prompt(self) || crate::cards::viserai_h::is_pi_prompt(self) { ["0", "1", "2", "3"][(o.idx() - crate::cards::viserai::BTN_ARC0 as u16) as usize & 3] } else if o.idx() == BTN_INSTANT as u16 { ability } else { "Attack" }).collect::<Vec<_>>().join(",")
            }
            _ => "-".to_string(),
        }
    }

    pub fn snapshot(&self) -> Value {
        let layers = self.layers();
        let n = layers.len();
        let lname: Vec<&str> = layers.iter().map(layer_name).collect();
        // v2: Blood Debt の誘発の層のカードは "BLOODDEBT"（CurrentEffectAbilities.php:2365）
        let lcards: Vec<&str> =
            layers.iter().take(n.saturating_sub(1)).map(|l| if l.card == 0 && l.ability == crate::cards::levia::TRIG_BLOOD_DEBT { "BLOODDEBT" } else if crate::cards::levia_k3::is_cardless_trigger(l) { "INTIMIDATE" } else if crate::cards::viserai_n::is_usurped_layer(l) { "USURPED" } else { id(l.card) }).collect();
        let lplayers: Vec<u8> = layers.iter().take(n.saturating_sub(1)).map(|l| l.player + 1).collect();
        let chain: Vec<&str> = self.chain[..self.n_chain as usize].iter().map(|c| id(c.card)).collect();
        // runner.php の Stride(array_slice($combatChain, 1)) も最後の 1 枚を含まない
        let chain_owner: Vec<u8> = self.chain[..(self.n_chain as usize).saturating_sub(1)].iter().map(|c| c.player + 1).collect();
        let mut past_links = Vec::new();
        let mut past_link_cards: Vec<Vec<&str>> = Vec::new();
        for c in &self.past[..self.n_past as usize] {
            let l = c.link as usize;
            while past_link_cards.len() <= l {
                past_link_cards.push(Vec::new());
            }
            let first = past_link_cards[l].is_empty();
            past_link_cards[l].push(id(c.card));
            let ally_proxy = first && c.from == F_PLAY && ci(c.card).ty != TY_ATTACK;
            if c.still_on_chain && !ally_proxy {
                past_links.push(json!([id(c.card), c.player + 1]));
            }
        }
        let winner = match self.winner {
            1 | 2 => self.winner,
            _ => 0,
        };
        let mut out = json!({
            "dq_card": "",
            "dq_context": "-",
            "phase": phase_name(self.phase),
            "current": self.current + 1,
            "main": self.main + 1,
            "winner": winner,
            "ap": self.ap,
            "layers": lname,
            "layer_cards": lcards,
            "layer_players": lplayers,
            "chain": chain,
            "links": self.links,
            "options": self.options_string(),
            "turn": self.turn_no,
            "chain_owner": chain_owner,
            "past_links": past_links,
            "past_link_cards": past_link_cards,
            "discard_pieces": 3,
            "context": crate::cards::ctx_name(self.ctx),
            // ORDERTRIGGERS の opts は Opt.idx が並べ替えの鍵（カード ID か v11_k3::ORDER_KEY_*）、BUTTONINPUT・CHOOSETRIGGERS の opts は
            // ゾーンの添字ではないので opt_card を通さない（v1.1: カード ID 24 以上を手札の添字として読んで範囲外になった。g42115 #73）。
            // 照合には使わない表示用
            "option_cards": if matches!(self.phase, PH_BUTTON | crate::cards::v11_k1::PH_CHOOSETRIG | crate::cards::viserai::PH_CHOOSEARCANE) { Vec::new() } else { self.opts[..self.n_opts as usize].iter().map(|&o| if self.phase == PH_ORDERTRIG { crate::cards::v11_k3::order_key_name(o.idx() as CardId) } else { id(self.opt_card(o)) }).collect::<Vec<_>>() },
        });
        for k in 0..2 {
            let p = &self.p[k];
            let ids = |s: &[CardId]| s.iter().map(|&c| id(c)).collect::<Vec<_>>();
            let allies = p.allies();
            out[format!("p{}", k + 1)] = json!({
                "life": p.life,
                "hero": id(p.hero()),
                "hand": ids(p.hand.as_slice()),
                "deck": ids(p.deck.as_slice()),
                "grave": ids(p.grave.as_slice()),
                // runner.php: 裏向き（mod "DOWN"）は ":down"、威圧（"INT"）は ":int" を付ける
                "banish": p.banish.as_slice().iter().enumerate().map(|(i, &c)| {
                    if i < 128 && p.ban_int >> i & 1 != 0 { format!("{}:int", id(c)) } else if p.banish.is_down(i) { format!("{}:down", id(c)) } else { id(c).to_string() }
                }).collect::<Vec<_>>(),
                "pitch": ids(p.pitch.as_slice()),
                "arsenal": if p.arsenal != 0 { vec![id(p.arsenal)] } else { vec![] },
                "auras": ids(p.auras.as_slice()),
                "items": ids(p.items.as_slice()),
                "permanents": Vec::<&str>::new(),
                "allies": allies.iter().map(|a| id(a.card)).collect::<Vec<_>>(),
                "resources": p.res,
                "tapped": allies.iter().filter(|a| a.tapped).map(|a| id(a.card)).collect::<Vec<_>>(),
                "marked": 0,
                "ally_state": allies.iter().map(|a| json!([id(a.card), a.status, a.life, a.tapped as u8])).collect::<Vec<_>>(),
                "char": p.chr[..p.n_chr as usize].iter().map(|e| json!([id(e.card), e.status, e.def_counters, e.tapped as u8])).collect::<Vec<_>>(),
            });
        }
        out
    }
}

// ======================= 厳しい照合（state.x と比べる項目） =======================
fn from_name(f: u8) -> &'static str {
    match f {
        F_HAND => "HAND",
        F_ARS => "ARS",
        F_GY => "GY",
        F_BANISH => "BANISH", // v2 K2
        F_EQUIP => "EQUIP",
        F_PLAY => "PLAY",
        F_DECK => "DECK",
        _ => "NA",
    }
}

impl Game {
    /// runner.php の Snapshot の `x` のうち、エンジンが同じ値を持つ項目を同じ形で出す（照合用。対局の経路では使わない）。
    /// 何を比べ何を比べないかは engine/README.md の「厳しい照合」。
    pub fn snapshot_x(&self) -> Value {
        let mut eff: Vec<String> =
            self.eff[..self.n_eff as usize].iter().map(|e| crate::cards::v11_k4::effect_key(crate::cards::effect_name(e.id), e.player + 1, e.id, e.uid)).collect();
        eff.sort();
        let target = if self.n_chain == 0 && !self.chain_target_set {
            "NA".to_string()
        } else if self.attack_target_ally == 0 {
            "THEIRCHAR-0".to_string()
        } else {
            format!("THEIRALLY-{}", self.cc_target_idx as usize * 15)
        };
        let mut out = json!({
            "effects": eff,
            "ccs": {
                "AttackTarget": target,
                "DamageDealt": self.cc_damage.to_string(),
                "AttackPlayedFrom": if self.n_chain == 0 && !self.chain_target_set { "NA" } else { from_name(self.cc_attack_from) },
            },
        });
        for k in 0..2 {
            let p = &self.p[k];
            out[format!("p{}", k + 1)] = json!({
                "resources": [p.res.to_string(), p.need.to_string()],
                "grave_down": p.grave.iter_down().map(|(_, d)| d).collect::<Vec<_>>(),
                "arsenal_face": if p.arsenal != 0 { vec![if p.arsenal_up { "UP" } else { "DOWN" }] } else { vec![] },
                "allies": p.allies().iter().map(|a| json!([id(a.card), a.status.to_string(), a.life.to_string(), (a.tapped as u8).to_string(), a.power.to_string()])).collect::<Vec<_>>(),
                "char": p.chr[..p.n_chr as usize].iter().map(|e| json!([id(e.card), e.status.to_string(), e.def_counters.to_string(),
                    (e.on_chain as u8).to_string(), (e.tapped as u8).to_string()])).collect::<Vec<_>>(),
                "class_state": {
                    "NumGoldCreated": p.gold_created.to_string(),
                    "NumAllyPutInGraveyard": p.allies_to_grave.to_string(),
                    "NumWateryGrave": p.wg_played.to_string(),
                    "NextNAACardGoAgain": (p.next_naa_ga as u8).to_string(),
                    "NumActionsPlayed": p.actions_played.to_string(),
                    "NumCardsPlayed": p.cards_played.to_string(),
                    "NumCardsDrawn": p.drawn.to_string(), // v1.1 K4
                    // v2（Levia）: 追放・無作為
                    "Num6PowBan": p.num6_ban.to_string(),
                    "Num6PowPutIntoBanish": p.num6_put.to_string(),
                    "CardsBanished": p.banished_n.to_string(),
                    "Num6PowDisc": p.num6_disc.to_string(),
                    "NumBloodDebtBanished": p.bd_banished.to_string(),
                    "DieRoll": p.die_roll.to_string(),
                    "HighestRoll": p.high_roll.to_string(),
                    // v3（Viserai）
                    "NumRunechantsCreated": p.rc_created.to_string(),
                    "IARGatesMadeorUsed": p.gates.to_string(),
                    "HealthLost": p.health_lost.to_string(),
                    "NumBloodDebtAttacksPlayed": p.bd_attacks.to_string(),
                    "UsurpedThisTurn": p.usurps.to_string(), // v3 担当 G
                    "OriginalHero": if p.orig_hero == 0 { "-" } else { id(p.orig_hero) },
                },
                // v2: 追放の各位置の「このターンにプレイしてよい」（mod "TT"）
                "banish_tt": (0..p.banish.len()).map(|i| i < 128 && p.ban_tt >> i & 1 != 0).collect::<Vec<_>>(),
            });
        }
        out
    }
}

/// Talishar の `state.x` から snapshot_x と同じ形を取り出す（照合用）。
pub fn talishar_x(t: &Value) -> Value {
    let x = &t["x"];
    let mut eff: Vec<String> = x["effects"]
        .as_array()
        .map(|a| a.iter().map(|e| crate::cards::v11_k4::talishar_effect_key(e)).collect())
        .unwrap_or_default();
    eff.sort();
    let s = |v: &Value| match v {
        Value::String(s) => s.clone(),
        Value::Null => "0".to_string(),
        v => v.to_string(),
    };
    let ccs = &x["ccs"];
    let mut out = json!({
        "effects": eff,
        "ccs": {
            "AttackTarget": s(&ccs["AttackTarget"]),
            "DamageDealt": s(&ccs["DamageDealt"]),
            "AttackPlayedFrom": s(&ccs["AttackPlayedFrom"]),
        },
    });
    for p in ["p1", "p2"] {
        let xp = &x[p];
        let arr = |k: &str| xp[k].as_array().cloned().unwrap_or_default();
        let cs = &xp["class_state"];
        let csv = |k: &str| if cs[k].is_null() { "0".to_string() } else { s(&cs[k]) };
        out[p] = json!({
            "resources": arr("resources").iter().map(s).collect::<Vec<_>>(),
            "grave_down": arr("grave").iter().map(|g| g[2].as_str() == Some("DOWN")).collect::<Vec<_>>(),
            "arsenal_face": arr("arsenal").iter().map(|a| s(&a[1])).collect::<Vec<_>>(),
            "allies": arr("allies").iter().map(|a| json!([s(&a[0]), s(&a[1]), s(&a[2]), s(&a[11]), s(&a[9])])).collect::<Vec<_>>(),
            "char": arr("char").iter().map(|c| json!([s(&c[0]), s(&c[1]), s(&c[4]), s(&c[6]), s(&c[14])])).collect::<Vec<_>>(),
            "class_state": {
                "NumGoldCreated": csv("NumGoldCreated"),
                "NumAllyPutInGraveyard": csv("NumAllyPutInGraveyard"),
                "NumWateryGrave": csv("NumWateryGrave"),
                "NextNAACardGoAgain": csv("NextNAACardGoAgain"),
                "NumActionsPlayed": csv("NumActionsPlayed"),
                "NumCardsPlayed": csv("NumCardsPlayed"),
                "NumCardsDrawn": csv("NumCardsDrawn"), // v1.1 K4
                "Num6PowBan": csv("Num6PowBan"),
                "Num6PowPutIntoBanish": csv("Num6PowPutIntoBanish"),
                "CardsBanished": csv("CardsBanished"),
                "Num6PowDisc": csv("Num6PowDisc"),
                "NumBloodDebtBanished": csv("NumBloodDebtBanished"),
                "DieRoll": csv("DieRoll"),
                "HighestRoll": csv("HighestRoll"),
                "NumRunechantsCreated": csv("NumRunechantsCreated"),
                "IARGatesMadeorUsed": csv("IARGatesMadeorUsed"),
                "HealthLost": csv("HealthLost"),
                "NumBloodDebtAttacksPlayed": csv("NumBloodDebtAttacksPlayed"),
                "UsurpedThisTurn": csv("UsurpedThisTurn"), // v3 担当 G
                // 古い記録に無ければ "-"（既定値）
                "OriginalHero": if cs["OriginalHero"].is_null() || cs["OriginalHero"] == "0" { "-".to_string() } else { s(&cs["OriginalHero"]) },
            },
            "banish_tt": arr("banish").iter().map(|b| b[1].as_str() == Some("TT")).collect::<Vec<_>>(),
        });
    }
    out
}

// ======================= 正規化入力 =======================
fn zone_name(z: u8) -> &'static str {
    match z {
        Z_MYHAND => "myhand",
        Z_MYDECK => "mydeck",
        Z_MYGRAVE => "mygrave",
        Z_THEIRGRAVE => "theirgrave",
        Z_MYITEMS => "myitems",
        Z_THEIRITEMS => "theiritems",
        Z_MYALLY => "myally",
        Z_THEIRALLY => "theirally",
        crate::cards::v11_k1::Z_THEIRARS => "theirarsenal", // v1.1 K1（推測: 自動で選ばれるので記録には出ない見込み）
        Z_MYARS => "myarsenal",
        crate::cards::levia_k2::Z_MYBANISH => "mybanish", // v2 K2（正規化入力は levia_k2::normalize_choose。ここは表示用）
        _ => "theirchar",
    }
}

impl Game {
/// 行動を docs/TALISHAR_PROTOCOL.md §4 の正規化入力にする（照合用。対局の経路では使わない）。
pub fn normalize(&self, a: Action) -> Value {
    let g = self;
    let p = g.current as usize;
    let arg = a.arg() as u8;
    let id = |c: CardId| ci(c).id;
    match a.kind() {
        A_PASS => {
            if g.phase == PH_OK || g.phase == crate::cards::viserai_k::PH_VK_SHOWDECK {
                json!({"t": "ok"})
            } else {
                json!({"t": "pass"})
            }
        }
        A_HAND => match g.phase {
            PH_P => json!({"t": "pitch", "card": id(a.card())}),
            PH_B => json!({"t": "block", "from": "hand", "card": id(a.card())}),
            _ => json!({"t": "play", "from": "hand", "card": id(a.card())}),
        },
        A_EQUIP => {
            let c = g.p[p].chr[arg as usize].card;
            if g.phase == PH_B {
                json!({"t": "block", "from": "char", "card": id(c)})
            } else {
                json!({"t": "ability", "zone": "char", "card": id(c)})
            }
        }
        A_ITEM if a.card() == crate::cards_gen::GATE_TO_IARATHAEL => json!({"t": "aura", "card": id(a.card())}), // v2 K2: オーラの起動
        A_ITEM => json!({"t": "item", "card": id(a.card())}),
        A_ALLY if crate::cards::v11_k3::is_ally_slot_prompt(g) => json!({"t": "choose", "zone": "myally", "card": id(g.p[p].allies[arg as usize].card), "slot": arg}), // v1.1 K3
        A_ALLY => json!({"t": "ally", "slot": arg, "card": id(g.p[p].allies[arg as usize].card)}),
        A_GRAVE => json!({"t": "play", "from": "grave", "card": id(a.card())}),
        A_ARS_PLAY if g.phase == PH_B => json!({"t": "block", "from": "arsenal", "card": id(g.p[p].arsenal)}), // v3 K3: Ambush
        A_ARS_PLAY => json!({"t": "play", "from": "arsenal", "card": id(g.p[p].arsenal)}),
        A_TO_ARS => json!({"t": "arsenal", "card": id(a.card())}),
        A_PDECK => json!({"t": "bottom", "card": id(a.card())}),
        A_YES => json!({"t": "yes"}),
        A_NO => json!({"t": "no"}),
        A_CHOOSE => {
            let (z, mut c) = (a.zone(), a.card());
            if let Some(v) = crate::cards::viserai_j::normalize_choose(z, c) { return v; } // v3 担当 J: DYNPITCH の数
            if let Some(v) = crate::cards::levia_k2::normalize_choose(g, z, c) { return v; } // v2 K2
            if let Some(v) = crate::cards::viserai_k2::normalize_choose(g, z) { return v; } // v3 C: CARDID-SKIP
            if let Some(v) = crate::cards::viserai_g::normalize_choose(g, c) { return v; } // v3 担当 G: CHOOSEBOTTOM
            // 裏向きで出る「デッキの上」は行動番号にカードを持たない（legal.rs opt_action_card）。Talishar の入力との照合には
            // 選択肢が指すカードの名前を使う（記録の正規化入力は MYDECK-0 のカード名）
            if let Some(o) = g.opts[..g.n_opts as usize].iter().find(|o| o.zone() == z && g.is_hidden_deck_top(**o)) {
                if c == 0 {
                    c = g.opt_card(*o);
                }
            }
            let zn = if z == crate::cards::levia_k3::Z_K3 { crate::cards::levia_k3::zone_name(g) } else { zone_name(z) }; // v2 K3
            let mut v = json!({"t": "choose", "zone": zn, "card": id(c)});
            if z == Z_MYALLY || z == Z_THEIRALLY {
                // 選択肢の添字を slot に
                for o in &g.opts[..g.n_opts as usize] {
                    if o.zone() == z && (g.opt_card(*o)) == c {
                        v["slot"] = json!(o.idx());
                        break;
                    }
                }
            }
            v
        }
        A_TARGET => {
            let o = 1 - p;
            if arg == 0 {
                json!({"t": "choose", "zone": "theirchar", "card": id(g.p[o].hero())})
            } else {
                let i = (arg - 1) as usize;
                json!({"t": "choose", "zone": "theirally", "card": id(g.p[o].allies[i].card), "slot": i})
            }
        }
        A_ORDER => {
            let n = g.n_opts as usize;
            let mut cards = [0 as CardId; 8];
            for (i, o) in g.opts[..n].iter().enumerate() {
                cards[i] = o.idx() as CardId;
            }
            let perm = crate::flow::order_permutation(&cards[..n], arg as usize).unwrap_or([0; 8]);
            json!({"t": "order", "cards": perm[..n].iter().map(|&c| crate::cards::v11_k3::order_key_name(c)).collect::<Vec<_>>()})
        }
        A_EFFECT => {
            // v2 K1: 引数は効果 ID の下 6 ビット。選択肢から元の効果を引く
            let ef = g.opts[..g.n_opts as usize].iter().filter(|o| o.zone() == Z_EFFECT).map(|o| g.eff[o.idx() as usize]).find(|e| crate::effects::action_arg(e.id) == arg);
            if let Some(n) = ef.and_then(|e| crate::cards::viserai_k::effect_name(e.id, e.uid)) {
                return json!({"t": "choose", "zone": "effect", "card": n}); // v3 担当 K: Talishar の効果の名前（量つき）
            }
            let e = ef.map_or(arg, |e| e.id);
            json!({"t": "choose", "zone": "effect", "card": id(crate::cards::effect_card(e))})
        }
        A_OPT => crate::cards::v11_k2::normalize_opt(g, arg), // v1.1 K2
        A_ALT => {
            // v2（PR #22 レビュー 重大3・4）: 1 組目と同じ形に "i"（その組の最初の追放の位置・効果の添字）を足す（legal.php LegalSplitClasses）
            let (v, c) = (a.alt_v(), a.card());
            let (base, i) = if crate::cards::levia_k2::is_banish_play_phase(g) {
                (Action::choose(crate::cards::levia_k2::Z_MYBANISH, c), crate::cards::levia_k2::banish_play_pos(g, v, c).map(|x| x as i64))
            } else {
                match g.alt_opt(v, c) {
                    // v3 担当 K: 名前が状態ごとに違う効果は組の "i" を付けない（legal.php LegalSplitClasses は名前ごとに組を作る）
                    Some(o) if o.zone() == Z_EFFECT && crate::cards::viserai_k::is_my_effect(g.eff[o.idx() as usize].id) => {
                        let e = g.eff[o.idx() as usize];
                        return json!({"t": "choose", "zone": "effect", "card": crate::cards::viserai_k::effect_name(e.id, e.uid)});
                    }
                    Some(o) => (g.opt_base_action(o), Some(o.idx() as i64)),
                    None => (a, None),
                }
            };
            match i {
                Some(i) => {
                    let mut j = g.normalize(base);
                    j["i"] = json!(i);
                    j
                }
                None => json!({"t": "alt", "v": v, "card": id(c)}),
            }
        }
        A_BUTTON if arg >= crate::cards::viserai::BTN_ARC0 => json!({"t": "button", "label": (arg - crate::cards::viserai::BTN_ARC0).to_string()}), // v3: CHOOSEARCANE
        A_BUTTON => {
            let label = if let Some(l) = crate::cards::viserai_k::button_label(g, arg as u16) {
                l // v3 担当 K: Shelter の "Defense Reaction"
            } else if arg == BTN_ATTACK {
                "Attack"
            } else if arg == crate::cards::v11_k1::BTN_MINE {
                "Mine" // v1.1 K1: CHOOSETRIGGERS
            } else if arg == crate::cards::v11_k1::BTN_THEIRS {
                "Theirs"
            } else if g.pend_from == F_HAND {
                "Ability"
            } else {
                "Instant"
            };
            json!({"t": "button", "label": label})
        }
        _ => json!({"t": "unknown"}),
    }
}
}

/// 厳しい照合: `snapshot_x` と `talishar_x` の葉を比べ、違う葉を「パス: engine 値 / talishar 値」で返す
/// （replay と serve/lockstep が同じ比べ方を使う）。
pub fn diff_x(e: &Value, t: &Value) -> Vec<String> {
    let mut d = Vec::new();
    walk_x("x", e, t, &mut d);
    d
}

fn walk_x(path: &str, e: &Value, t: &Value, d: &mut Vec<String>) {
    match (e, t) {
        (Value::Object(a), Value::Object(b)) => {
            for (k, v) in a {
                walk_x(&format!("{path}.{k}"), v, b.get(k).unwrap_or(&Value::Null), d);
            }
        }
        _ => {
            if e != t {
                d.push(format!("{path}: engine {e} / talishar {t}"));
            }
        }
    }
}
