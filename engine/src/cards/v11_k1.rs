//! v1.1 のカード（担当 K1: 「次の攻撃」効果・命中時の誘発・wager・代替コスト・MAYCHOOSEHAND・CHOOSETRIGGERS。
//! カード: Last Ditch Effort、Loot the Hold、Loot the Arsenal、Sink Below、Skeletal Puppetry、Cheating Scoundrel。
//! 仕様は docs/rules_cards_v11_a.md・docs/rules_cards_v11_b.md。根拠（Talishar の ファイル:行）は各関数のコメントに書く。
#![allow(unused_imports)]

use super::*;

// ---- 今ターンの効果（E_*、K1 の範囲 16〜39）----
pub const E_LOOT_H: u8 = 16; // loot_the_hold_blue: 次の Pirate の Ally の攻撃に「ヒーローに命中 → Gold、相手が 1 枚捨てる」
pub const E_LOOT_A: u8 = 17; // loot_the_arsenal_blue: 次の Pirate の Ally の攻撃に「ヒーローに命中 → 相手のアーセナルを破壊、Gold」
pub const E_LDE: u8 = 18; // last_ditch_effort_blue: この攻撃に +4（デッキ 0 枚でプレイしたとき）
pub const E_PUPPETRY: u8 = 19; // skeletal_puppetry_blue: 次の Ally の攻撃に +1 と go again
pub const E_PUP_PAID: u8 = 20; // skeletal_puppetry_blue-PAID: 代替コストを払った印（コストの計算で消える）
pub const E_CS_BUFF: u8 = 21; // cheating_scoundrel_red-BUFF: 次の攻撃アクションカードに +3 と「攻撃時に wager」
pub const E_CS_WAGER: u8 = 22; // cheating_scoundrel_red-WAGER: 次に wager に負けそうなとき、捨てて勝ちに変えてよい
pub const E_CS_MARK: u8 = 23; // cheating_scoundrel_red: このリンクの wager の印（ResolveWagers で消える）

// ---- 決定キューの操作（OP_*、K1 の範囲 140〜169）----
pub const OP_K1_MAYHAND: u8 = 140; // FINDINDICES HAND → MAYCHOOSEHAND（空なら PASS。p = 文脈のカード）
pub const OP_K1_SINK_DO: u8 = 141; // REMOVEMYHAND → ADDBOTDECK → DRAW（Sink Below）
pub const OP_K1_PUP_OPTS: u8 = 142; // MYHAND:subtype=Ally → MAYCHOOSEMULTIZONE（Skeletal Puppetry の代替コスト）
pub const OP_K1_PUP_DO: u8 = 143; // Discard（手札から）＋ AddCurrentTurnEffect skeletal_puppetry_blue-PAID
pub const OP_K1_DISCARD: u8 = 144; // MULTIREMOVEHAND → DISCARDCARD HAND（$from = HAND）→ Card
pub const OP_K1_WINWAGER: u8 = 145; // WINWAGER（p = 勝者）→ ProcessWager
pub const OP_K1_CHOOSETRIG: u8 = 146; // CHOOSETRIGGERS（Mine / Theirs）
pub const OP_K1_LOOTA_OPTS: u8 = 147; // MULTIZONEINDICES THEIRARS → CHOOSEMULTIZONE（アーセナルは 1 枚なので自動で選ばれる）
pub const OP_K1_LOOTA_DO: u8 = 148; // MZDESTROY → PLAYITEM gold

// ---- フェイズ（PH_*、K1 の範囲 21〜23）----
pub const PH_CHOOSETRIG: u8 = 21; // CHOOSETRIGGERS

// ---- 選択のゾーン（Z_*、K1 の範囲 10・11）----
pub const Z_THEIRARS: u8 = 10; // THEIRARS-0（Loot the Arsenal の対象）

// ---- ボタン（BTN_*、K1 の範囲 2〜5）----
pub const BTN_MINE: u8 = 2; // CHOOSETRIGGERS の "Mine"（手番の誘発を先に解決）
pub const BTN_THEIRS: u8 = 3; // CHOOSETRIGGERS の "Theirs"

// ---- 誘発の引数（TR_*、K1 の範囲 10〜19。Layer.ability）----
pub const TR_CS_ATTACK: u8 = 10; // Cheating Scoundrel の攻撃時の誘発（wager の印を足す）
pub const TR_CS_WAGER: u8 = 11; // wager の勝敗（Layer.idx = 勝者 0/1）

#[inline]
pub fn is_mine(c: u8) -> bool {
    matches!(c, LAST_DITCH_EFFORT_BLUE | LOOT_THE_HOLD_BLUE | LOOT_THE_ARSENAL_BLUE | SINK_BELOW_RED | SKELETAL_PUPPETRY_BLUE | CHEATING_SCOUNDREL_RED)
}

#[inline]
pub fn is_my_effect(id: u8) -> bool {
    (E_LOOT_H..=E_CS_MARK).contains(&id)
}

#[inline]
pub fn is_my_op(op: u8) -> bool {
    (OP_K1_MAYHAND..=OP_K1_LOOTA_DO).contains(&op)
}

pub fn effect_name(id: u8) -> &'static str {
    match id {
        E_LOOT_H => "loot_the_hold_blue",
        E_LOOT_A => "loot_the_arsenal_blue",
        E_LDE => "last_ditch_effort_blue",
        E_PUPPETRY => "skeletal_puppetry_blue",
        E_PUP_PAID => "skeletal_puppetry_blue-PAID",
        E_CS_BUFF => "cheating_scoundrel_red-BUFF",
        E_CS_WAGER => "cheating_scoundrel_red-WAGER",
        E_CS_MARK => "cheating_scoundrel_red",
        _ => "?",
    }
}

pub fn effect_card(id: u8) -> u8 {
    match id {
        E_LOOT_H => LOOT_THE_HOLD_BLUE,
        E_LOOT_A => LOOT_THE_ARSENAL_BLUE,
        E_LDE => LAST_DITCH_EFFORT_BLUE,
        E_PUPPETRY | E_PUP_PAID => SKELETAL_PUPPETRY_BLUE,
        E_CS_BUFF | E_CS_WAGER | E_CS_MARK => CHEATING_SCOUNDREL_RED,
        _ => 0,
    }
}

#[inline]
fn pirate_ally_attack(card: u8, from: u8) -> bool {
    from == F_PLAY && is_ally_card(card) && ci(card).pirate
}

/// IsCombatEffectActive（今の攻撃に当たるか）。
/// Loot ×2: AGBShared.php:32（IsAllyAttacking かつ Pirate）。LDE: WTRShared.php:138（常に）。
/// Puppetry: IARCards.php:6780-6783（攻撃カードのサブタイプが Ally）。Scoundrel: PENCards.php:7363-7366（AA かつ BUFF だけ）。
pub fn combat_effect_active(g: &Game, id: u8) -> bool {
    if g.n_chain == 0 {
        return false;
    }
    let a = g.chain[0];
    match id {
        E_LOOT_H | E_LOOT_A => pirate_ally_attack(a.card, a.from),
        E_LDE => true,
        E_PUPPETRY => a.from == F_PLAY && is_ally_card(a.card),
        E_CS_BUFF => a.from != F_PLAY && ci(a.card).ty == TY_ATTACK,
        _ => false,
    }
}

// ======================= 合法手・コスト =======================
/// IsPlayable の上書き（自分のカードだけ Some）。Skeletal Puppetry は手札に（自分以外の）Ally があれば
/// 代替コスト（IARShared.php:195-202）で払えるので、資源が足りなくても出せる。
pub fn hand_playable(g: &Game, p: u8, c: u8, _phase: u8, main_ok: bool, from: u8, strict: bool) -> Option<bool> {
    if c != SKELETAL_PUPPETRY_BLUE {
        return None;
    }
    let excl = if from == F_HAND { c } else { 0 };
    Some(main_ok && (!strict || hand_has_ally(g, p) || affordable(g, p, ci(c).cost, excl)))
}

/// コストの上書き: IsAlternativeCostPaid（CoreLogic.php:3661-3694、IARCards.php:6793-6801）。
/// 代替コストの印（-PAID）があればコスト 0。
pub fn play_cost(g: &Game, card: u8, _from: u8) -> Option<i8> {
    if card == SKELETAL_PUPPETRY_BLUE && g.has_effect(E_PUP_PAID, g.current) {
        return Some(0);
    }
    None
}

/// AddPrePitchDecisionQueue → DiscardAllyInstead（IARShared.php:195-202、IARCards.php:6789-6791）。
/// 手札に Ally があれば、ピッチの前に「代わりに Ally を捨てるか」を MAYCHOOSEMULTIZONE で聞く（1 つでも聞く）。
pub fn add_prepitch_dq(g: &mut Game, card: u8) {
    let p = g.current;
    if card == SKELETAL_PUPPETRY_BLUE && hand_has_ally(g, p) {
        g.add_dq(OP_K1_PUP_OPTS, p, 0, false);
        g.add_dq(OP_K1_PUP_DO, p, 0, true);
    }
}

/// 支払いの後: -PAID の印はコストの計算（IsAlternativeCostPaid）で消える。
pub fn pay_additional_costs(g: &mut Game, _card: u8) {
    let p = g.current;
    if g.n_eff > 0 {
        g.remove_effect(E_PUP_PAID, p);
    }
}

// ======================= 攻撃 =======================
/// 攻撃が始まったとき（OnAttackEffects、CurrentEffectAbilities.php:699-）。「次の攻撃」系の効果を当てる。
pub fn on_attack(g: &mut Game, card: u8, from: u8) {
    let m = g.main;
    let ally_attack = from == F_PLAY && is_ally_card(card);
    let pirate_ally = ally_attack && ci(card).pirate;
    let aa = from != F_PLAY && ci(card).ty == TY_ATTACK;
    for k in 0..g.n_eff as usize {
        let e = g.eff[k];
        if e.player != m || e.active {
            continue;
        }
        match e.id {
            E_LOOT_H | E_LOOT_A if pirate_ally => g.eff[k].active = true,
            E_PUPPETRY if ally_attack => {
                // IARCards.php:6785-6787（go again）、:6839-6842（+1）
                g.eff[k].active = true;
                g.cc_ga = true;
                g.cc_pow += 1;
            }
            E_CS_BUFF if aa => {
                // PENCards.php:7368-7375: 攻撃時の誘発（wager）を積む。+3 は :7380-7382
                g.eff[k].active = true;
                g.cc_pow += 3;
                g.add_layer(Layer { kind: LK_TRIGGER, player: m, card: CHEATING_SCOUNDREL_RED, ability: TR_CS_ATTACK, ..Default::default() });
            }
            _ => {}
        }
    }
}

/// DoesAttackHaveGoAgain の Last Ditch Effort（CoreLogic.php:2570-2572: 攻撃中にデッキが空なら go again）。
#[inline]
pub fn attack_go_again(g: &Game, a: ChainCard) -> bool {
    a.card == LAST_DITCH_EFFORT_BLUE && a.from != F_PLAY && g.p[a.player as usize].deck.is_empty()
}

/// 攻撃に付いた効果のヒット時の誘発（ResolveCombatDamage、NetworkingLibraries.php:2044-2050 の AddEffectHitTrigger の一覧
/// CardLogic.php:1549-1561）。今ターンの効果を後ろから見て、今の攻撃に当たっている手番の効果ごとに層を 1 つ積む。
/// v1 の Avast Ye!・Gold-Baited Hook もここで積む（並びを Loot と混ぜて正しくするため）。
pub fn effect_hit_triggers(g: &mut Game, m: u8) {
    let mut k = g.n_eff as usize;
    while k > 0 {
        k -= 1;
        let e = g.eff[k];
        if e.player != m || !e.active {
            continue;
        }
        let card = match e.id {
            E_AVAST => AVAST_YE_BLUE,
            E_HOOK => GOLD_BAITED_HOOK,
            E_LOOT_H => LOOT_THE_HOLD_BLUE,
            E_LOOT_A => LOOT_THE_ARSENAL_BLUE,
            _ => continue,
        };
        g.add_layer(Layer { kind: LK_TRIGGER, player: m, card, ability: TR_HIT, ..Default::default() });
    }
}

/// ResolveWagers（Keywords.php:471-520。ResolveCombatDamage の末尾、NetworkingLibraries.php:2117）。
/// このリンクで与えたダメージが 1 以上なら攻撃側、0 なら防御側の勝ち。wager の印を後ろから消し、印ごとに勝敗の誘発を積む。
pub fn resolve_wagers(g: &mut Game) {
    if g.n_eff == 0 {
        return;
    }
    let won = if g.cc_damage > 0 { g.main } else { g.def() };
    let mut k = g.n_eff as usize;
    while k > 0 {
        k -= 1;
        if g.eff[k].id == E_CS_MARK {
            g.add_layer(Layer { kind: LK_TRIGGER, player: g.main, card: CHEATING_SCOUNDREL_RED, ability: TR_CS_WAGER, idx: won, ..Default::default() });
            g.remove_effect_at(k);
        }
    }
}

/// ProcessWager（Keywords.php:384-401）。won = 勝者。
fn process_wager(g: &mut Game, won: u8) {
    let m = g.main;
    let lost = 1 - won;
    // 攻撃側の負けで -WAGER があれば（見つけた時点で消える。手札 0 でも消える: 条件の評価順）、手札があれば YESNO
    if lost == m && g.remove_effect(E_CS_WAGER, m) && !g.p[m as usize].hand.is_empty() {
        g.add_dq(OP_C_YESNO, m, 0, false);
        g.add_dq(OP_C_NOPASS, m, 0, true);
        // PummelHit($mainPlayer, true): FINDINDICES HAND（subsequent）→ MAYCHOOSEHAND → MULTIREMOVEHAND → DISCARDCARD HAND
        g.add_dq(OP_K1_MAYHAND, m, CHEATING_SCOUNDREL_RED as u16, true);
        g.add_dq(OP_K1_DISCARD, m, 0, true);
        g.add_dq(OP_K1_WINWAGER, m, m as u16, true);
        g.add_dq(OP_C_ELSE, m, 0, false);
        g.add_dq(OP_K1_WINWAGER, won, won as u16, true);
        return;
    }
    // cheating_scoundrel_red::WonWager（PENCards.php:7384-7386）: 勝者に Gold
    g.put_item(GOLD, won, 1);
}

// ======================= 解決 =======================
/// PlayAbility（層の解決）。
pub fn play_ability(g: &mut Game, l: Layer) {
    let p = l.player;
    match l.card {
        // AGBShared.php:51-54
        LOOT_THE_HOLD_BLUE => g.add_effect(E_LOOT_H, p, 0),
        LOOT_THE_ARSENAL_BLUE => g.add_effect(E_LOOT_A, p, 0),
        // WTRShared.php:327-333: デッキが 0 枚なら GiveAttackGoAgain と効果（+4、WTRShared.php:89）
        LAST_DITCH_EFFORT_BLUE => {
            if g.p[p as usize].deck.is_empty() {
                g.cc_go_again = true;
                g.add_effect(E_LDE, p, 0);
                let n = g.n_eff as usize;
                if n > 0 && g.eff[n - 1].id == E_LDE {
                    g.eff[n - 1].active = true; // 今の攻撃に当たる。リンクの終わりで消える
                }
                g.cc_pow += 4;
            }
        }
        // WTRShared.php:366-368 → BottomDeck(may, shouldDraw)（CardLogic.php:46-64）
        SINK_BELOW_RED => {
            g.add_dq(OP_K1_MAYHAND, p, SINK_BELOW_RED as u16, false);
            g.add_dq(OP_K1_SINK_DO, p, 0, true);
        }
        // IARCards.php:6776-6778
        SKELETAL_PUPPETRY_BLUE => g.add_effect(E_PUPPETRY, p, 0),
        // PENCards.php:7358-7361
        CHEATING_SCOUNDREL_RED => {
            g.add_effect(E_CS_BUFF, p, 0);
            g.add_effect(E_CS_WAGER, p, 0);
        }
        _ => {}
    }
}

/// ProcessTrigger（誘発の層の解決）。
pub fn process_trigger(g: &mut Game, l: Layer) {
    let p = l.player;
    let d = g.def();
    match (l.card, l.ability) {
        // CurrentEffectAbilities.php:482-486: 相手の手札があれば先に Gold、続けて PummelHit（相手、必須の CHOOSEHAND）
        (LOOT_THE_HOLD_BLUE, _) => {
            if !g.p[d as usize].hand.is_empty() {
                g.put_item(GOLD, g.main, 1);
            }
            g.add_dq(OP_C_CHOOSEHAND, d, 0, false);
            g.add_dq(OP_K1_DISCARD, d, 0, true);
        }
        // CurrentEffectAbilities.php:487-493
        (LOOT_THE_ARSENAL_BLUE, _) => {
            g.add_dq(OP_K1_LOOTA_OPTS, g.main, 0, true);
            g.add_dq(OP_K1_LOOTA_DO, g.main, 0, true);
        }
        // PENCards.php:7377-7379: wager の印（AddOnWagerEffects の数は照合しないので持たない）
        (CHEATING_SCOUNDREL_RED, TR_CS_ATTACK) => g.add_effect(E_CS_MARK, p, 0),
        // CardLogic.php:2005-2007 → ProcessWager
        (CHEATING_SCOUNDREL_RED, TR_CS_WAGER) => process_wager(g, l.idx),
        _ => {}
    }
}

// ======================= 決定キュー =======================
/// 手札の i 枚目を捨てる（DISCARDCARD "HAND"、GameLogic.php:1160-1163。$from = HAND）。
fn discard_hand(g: &mut Game, p: u8, i: usize) -> u8 {
    let pl = p as usize;
    if i >= g.p[pl].hand.len() {
        return 0;
    }
    let c = g.p[pl].hand.remove(i);
    g.kn_hand_public(p, c);
    g.add_graveyard_from(c, p, F_HAND, false);
    c
}

/// 手札の i 枚目をデッキの一番下へ（非公開。REMOVEMYHAND → ADDBOTDECK、GameLogic.php:727-735,1176-1181）。
/// K4（Crown of Providence）も同じ名前の関数を持つ（マージのときに 1 つにする）。
/// 既知情報: 相手にはどのカードか分からないので、手札にあると知られていたカードは「どこかにある」へ、
/// 下の公開の区間は新しい（知られていない）1 枚の上になるので「デッキのどこかにある」へ移す（持ち主だけが知る底は追跡しない）。
pub fn put_hand_card_on_bottom(g: &mut Game, p: u8, i: usize) -> u8 {
    let pl = p as usize;
    if i >= g.p[pl].hand.len() {
        return 0;
    }
    let c = g.p[pl].hand.remove(i);
    let len_before = g.p[pl].deck.len();
    {
        let pp = &mut g.p[pl];
        let k = &mut pp.kn;
        let top = k.top_pub as usize;
        let bot = k.bot_pub as usize;
        for j in len_before.saturating_sub(bot)..len_before {
            if j >= top && k.kdeck.len() < 16 {
                k.kdeck.push(pp.deck.c[j]);
            }
        }
        k.bot_pub = 0;
        for j in 0..k.khand.len() {
            if k.khid.len() < 16 {
                let x = k.khand.c[j];
                k.khid.push(x);
            }
        }
        k.khand.clear();
    }
    g.p[pl].deck.push(c);
    c
}

fn k1_prompt(g: &mut Game, phase: u8, card: u8) -> Ret {
    g.phase = phase;
    g.prompt_card = card;
    Ret::Prompt
}

pub fn exec_op(g: &mut Game, f: Frame, last: Lr) -> Ret {
    let p = f.player;
    let pl = p as usize;
    let o = 1 - p;
    match f.op {
        OP_K1_MAYHAND => {
            let n = g.p[pl].hand.len();
            if n == 0 {
                return Ret::Static(Lr::Pass);
            }
            set_opts(g, (0..n).map(|i| Opt { zone: Z_MYHAND, idx: i as u8 }));
            k1_prompt(g, PH_MAYCHOOSEHAND, f.p as u8)
        }
        OP_K1_SINK_DO => match last {
            Lr::Mz(Z_MYHAND, i) => {
                let c = put_hand_card_on_bottom(g, p, i as usize);
                g.draw(p, true);
                Ret::Static(Lr::Card(c))
            }
            _ => Ret::Static(Lr::Pass),
        },
        OP_K1_PUP_OPTS => {
            let h = g.p[pl].hand;
            g.n_opts = 0;
            for i in 0..h.len() {
                if is_ally_card(h.c[i]) {
                    push_opt(g, Z_MYHAND, i);
                }
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            k1_prompt(g, PH_MAYCHOOSEMZ, SKELETAL_PUPPETRY_BLUE)
        }
        OP_K1_PUP_DO => match last {
            Lr::Mz(Z_MYHAND, i) => {
                let c = discard_hand(g, p, i as usize);
                g.add_effect(E_PUP_PAID, p, 0);
                Ret::Static(Lr::Card(c))
            }
            _ => Ret::Static(Lr::Pass),
        },
        OP_K1_DISCARD => match last {
            Lr::Mz(Z_MYHAND, i) => {
                let c = discard_hand(g, p, i as usize);
                Ret::Static(Lr::Card(c))
            }
            _ => Ret::Static(Lr::Pass),
        },
        OP_K1_WINWAGER => {
            process_wager(g, f.p as u8);
            Ret::Static(last)
        }
        OP_K1_CHOOSETRIG => {
            g.n_opts = 2;
            g.opts[0] = Opt { zone: 0, idx: BTN_MINE };
            g.opts[1] = Opt { zone: 0, idx: BTN_THEIRS };
            k1_prompt(g, PH_CHOOSETRIG, 0)
        }
        OP_K1_LOOTA_OPTS => {
            if g.p[o as usize].arsenal == 0 {
                return Ret::Static(Lr::Pass);
            }
            g.n_opts = 1;
            g.opts[0] = Opt { zone: Z_THEIRARS, idx: 0 };
            k1_prompt(g, PH_CHOOSEMZ, LOOT_THE_ARSENAL_BLUE)
        }
        OP_K1_LOOTA_DO => {
            if let Lr::Mz(Z_THEIRARS, _) = last {
                let ol = o as usize;
                let c = g.p[ol].arsenal;
                if c != 0 {
                    g.p[ol].arsenal = 0;
                    g.p[ol].arsenal_up = false;
                    g.kn_hand_public(o, c);
                    g.add_graveyard_from(c, o, F_ARS, false);
                    g.put_item(GOLD, p, 1);
                }
                return Ret::Static(Lr::Card(c));
            }
            Ret::Static(Lr::Pass)
        }
        _ => Ret::Static(last),
    }
}
