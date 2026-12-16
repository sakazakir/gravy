//! v3 担当 C（viserai_k2）: IAR の Viserai・Arknight・Ursur・Gate の系のカード。
//!
//! 実装したカード（根拠は各所の ファイル:行。Talishar /tmp/Talishar のコミット b34ad12b）:
//! - Arknight Shard（Gem、ピッチで Runechant。CoreLogic.php:4049、CardLogic.php:2222-2224）
//! - Soul of Existence（Gem、ピッチで 1 ライフを失う。IARCards.php:998-1015）
//! - Become the Shadow Lord（手札を 1 枚追放、Runeblade なら Runechant・Shadow なら Gate。IARCards.php:1674-1706）
//! - Otherworldly Sins（Runechant と、次の Shadow / Runeblade の攻撃 +3。IARCards.php:2147-2179）
//! - Embrace Ursur 赤・青（攻撃時に手札を 1 枚追放してよい、Runeblade なら Runechant・Shadow なら go again。IARCards.php:4505-4617）
//! - Open the Gate to i'Arathael（ヒット時・手札かデッキから追放されたとき Gate。IARCards.php:1242-1268）
//! - Corrupt and Conquer（追放からプレイしたら防御リアクション不可、ヒーローに当たればアーセナルを追放。IARCards.php:1215-1240、
//!   CardDictionary.php:3299）
//! - Arknight Descendancy（Runechant の数だけコスト減、追放されたら 0〜3 ライフを払って同じ数の Runechant。IARCards.php:5576-5607）
//! - Shadow of Ursur（追放からプレイできる、追加コストで手札の Blood Debt を追放すると go again。MONCards.php:3457-3495）
//! - Become the Arknight（手札の A か AA を捨ててよい → 切り混ぜ → 違う種類の Runeblade をデッキから手札へ。ARCRuneblade.php:19-27、
//!   DecisionQueueEffects.php:601-608）
//! - Enshrine Sin 赤（Opt 1 → Runechant。追放からプレイできて、Gate 以外ならコスト +1。IARCards.php:8274-8306）
//!
//! 番号の割り当て（担当 C）: DQ の操作 OP_ 197..=213（割り当ては 196..=213 だが 196 は v11_k3 の OP_C_MORAY_SET）、効果 E_ 156..=180。新しいフェイズ・ゾーンは作らない。
//! 「選ばない」の選択肢（ChooseMultiZone の exp_may: CHOOSEMULTIZONE に "CARDID-SKIP" を足す、AwaitEffects.php:158-176）は
//! levia_k3 の Z_K3（プロンプトのカードで意味が決まるゾーン）を借りる（`is_skip_prompt`）。
#![allow(unused_imports)]

use super::*;

// ---- DQ の操作（197..=213）----
/// MultiZoneIndices MYHAND → CHOOSEMULTIZONE（p = プロンプトのカード。Become the Shadow Lord は選ばないの無し）
pub const OP_VK2_HAND_OPTS: u8 = 197;
/// 選んだ手札を追放し、Runeblade なら Runechant、Shadow なら Gate（Become the Shadow Lord の SpecificLogic、IARCards.php:1691-1705）
pub const OP_VK2_SHADOWLORD_DO: u8 = 198;
/// MultiZoneIndices MYHAND → CHOOSEMULTIZONE ＋ CARDID-SKIP（Embrace Ursur の攻撃時の誘発、IARCards.php:4510-4514）。p = カード
pub const OP_VK2_EMBRACE_OPTS: u8 = 199;
/// Embrace Ursur の SpecificLogic（IARCards.php:4516-4529）。p = カード
pub const OP_VK2_EMBRACE_DO: u8 = 200;
/// MYHAND:bloodDebtOnly → CHOOSEMULTIZONE ＋ CARDID-SKIP（Shadow of Ursur の追加コスト、MONCards.php:3472-3476）
pub const OP_VK2_SOU_OPTS: u8 = 201;
/// Shadow of Ursur の SpecificLogic（MONCards.php:3478-3486）
pub const OP_VK2_SOU_DO: u8 = 202;
/// ButtonInput "0,1,2,3"（Arknight Descendancy の誘発、IARCards.php:5594-5597）
pub const OP_VK2_DESC_BTN: u8 = 203;
/// Arknight Descendancy の SpecificLogic（IARCards.php:5599-5606）
pub const OP_VK2_DESC_DO: u8 = 204;
/// Enshrine Sin の OPT のプロンプト（v11_k2 の OP_C_OPT_FIND・OP_C_OPT_DO と組む）
pub const OP_VK2_OPT_PROMPT: u8 = 205;
/// Await PlayAura runechant（Enshrine Sin、IARCards.php:8277）
pub const OP_VK2_RUNECHANT: u8 = 206;
/// Become the Arknight（ARCRuneblade.php:19-27）: MULTIZONEINDICES "MYHAND:type=A&MYHAND:type=AA" → MAYCHOOSEMULTIZONE
pub const OP_VK2_BTA_OPTS: u8 = 207;
/// MZREMOVE（手札から取り除く。捨てるのは切り混ぜの後）
pub const OP_VK2_BTA_REMOVE: u8 = 208;
/// SHUFFLEDECK（subsequent でない: 選ばなくても切り混ぜる）
pub const OP_VK2_BTA_SHUFFLE: u8 = 209;
/// DISCARDCARD "HAND-p"（CardDiscarded と AddGraveyard、GameLogic.php:1160-1164）
pub const OP_VK2_BTA_DISCARD: u8 = 210;
/// SPECIFICCARD BECOMETHEARKNIGHT（DecisionQueueEffects.php:601-608）: 捨てたのが A なら AA、そうでなければ A の Runeblade を
/// デッキから MAYCHOOSEMULTIZONE（p = 探す種類）
pub const OP_VK2_BTA_DECK_OPTS: u8 = 211;
/// MZREMOVE → REVEALCARDS → MULTIADDHAND
pub const OP_VK2_BTA_TAKE: u8 = 212;

#[inline]
pub fn is_my_op(op: u8) -> bool {
    (197..=213).contains(&op) // 196 は v11_k3（Moray）が使っている
}

// ---- 今ターンの効果（156..=180）----
pub use crate::effects::viserai_k2::*;

#[inline]
pub fn is_my_effect(id: u8) -> bool {
    (156..=180).contains(&id)
}

/// 誘発の種類（Layer.ability）: 追放されたとき（GetBanishedEffect）。ヒット時は mod.rs の TR_HIT。
pub const TR_VK2_BANISHED: u8 = 2;

/// k2_ban_mode の印: 追放から Gate の許可でプレイした（CS_PlayedFromGateUID == CS_PlayUniqueID。levia_k2::apply_banish_mode が書く）
pub const BAN_MODE_GATE_USED: u8 = 0x80;

#[inline]
pub fn is_mine(c: CardId) -> bool {
    family(c) == FAM_VISERAI_K2
}

#[inline]
fn is_runeblade(c: CardId) -> bool {
    ci(c).class == CL_RUNEBLADE
}

#[inline]
fn is_shadow(c: CardId) -> bool {
    ci(c).talent & TL_SHADOW != 0
}

// ======================= 「選ばない」の選択肢（CARDID-SKIP）=======================
/// プロンプトのカードが「選ばない」の選択肢（Z_K3）を持つプロンプトか。
#[inline]
pub fn is_skip_prompt(prompt_card: CardId) -> bool {
    matches!(prompt_card, EMBRACE_URSUR_RED | EMBRACE_URSUR_BLUE | SHADOW_OF_URSUR_BLUE)
}

/// 正規化入力（legal.php の LegalOption が null → {"t":"choose","zone":"raw","card":"CARDID-SKIP"}）。
pub fn normalize_choose(g: &Game, zone: u8) -> Option<serde_json::Value> {
    (zone == levia_k3::Z_K3 && is_skip_prompt(g.prompt_card)).then(|| serde_json::json!({"t": "choose", "zone": "raw", "card": "CARDID-SKIP"}))
}

fn push_skip(g: &mut Game) {
    push_opt(g, levia_k3::Z_K3, 0);
}

// ======================= 合法手・コスト =======================
/// PlayableFromBanish のカード自身の分（CardDictionary.php:4140-4182 と各クラス）。GetBanishPlayModes の "Pay_resources"。
#[inline]
pub fn playable_from_banish(c: CardId) -> bool {
    matches!(c, SHADOW_OF_URSUR_BLUE | ENSHRINE_SIN_RED)
}

/// SelfCostModifier（このモジュールのカード）。gate = Gate の許可で追放からプレイ。
fn self_cost_modifier(g: &Game, p: u8, c: CardId, from: u8, gate: bool) -> i8 {
    match c {
        // IARCards.php:5586-5588
        ARKNIGHT_DESCENDANCY_BLUE => -(viserai::num_runechants(g, p) as i8),
        // IARCards.php:8285-8297
        ENSHRINE_SIN_RED if from == F_BANISH && !gate => 1,
        _ => 0,
    }
}

/// 支払う資源（CardCost + SelfCostModifier）。このモジュールでコストの変わるカードだけ Some。
pub fn play_cost(g: &Game, card: CardId, from: u8) -> Option<i8> {
    if !matches!(card, ARKNIGHT_DESCENDANCY_BLUE | ENSHRINE_SIN_RED) {
        return None;
    }
    let gate = g.k2_ban_mode == BAN_MODE_GATE_USED;
    Some((ci(card).cost + self_cost_modifier(g, g.current, card, from, gate)).max(0))
}

/// 追放からのプレイで Pay_resources を選んだとき払えるか（このモジュールでコストの変わるカードだけ見る。他は true）。
pub fn pay_mode_affordable(g: &Game) -> bool {
    let c = g.pend_card;
    if c != ENSHRINE_SIN_RED || g.pend_from != F_BANISH {
        return true;
    }
    let p = g.current;
    super::affordable(g, p, (ci(c).cost + self_cost_modifier(g, p, c, F_BANISH, false)).max(0), 0)
}

/// 手札・アーセナル・追放からプレイできるか（コストの変わるカードだけ。他は共通の判定へ）。
pub fn hand_playable(g: &Game, p: u8, c: CardId, _phase: u8, main_ok: bool, from: u8, strict: bool) -> Option<bool> {
    if !matches!(c, ARKNIGHT_DESCENDANCY_BLUE | ENSHRINE_SIN_RED) {
        return None;
    }
    let info = ci(c);
    let excl = if from == F_HAND { c } else { 0 };
    // 追放から: Gate の許可があれば Gate で払う方が安い（コストの判定だけ。どの許可で出すかはプレイの後で選ぶ）
    let gate = from == F_BANISH && g.p[p as usize].banish.find_up(c).map_or(false, |i| levia_k2::banish_modes(g, p, i) & 1 << levia_k2::MODE_GATE != 0);
    let red = if info.ty == TY_ATTACK && g.feat & FT_LEVIA != 0 { levia::cost_reduction(g, p, c, from) } else { 0 };
    let cost = (info.cost + self_cost_modifier(g, p, c, from, gate)).max(0) - red;
    Some(main_ok && (!strict || super::affordable(g, p, cost, excl)))
}

/// 防御リアクションを出せないか（Corrupt and Conquer の効果、CardDictionary.php:3299。IsActivated でないプレイ = 手札・アーセナルの DR）。
#[inline]
pub fn dr_blocked(g: &Game, c: CardId) -> bool {
    g.n_eff > 0 && ci(c).ty == TY_DR && g.has_effect(E_CORRUPT, g.main)
}

// ======================= 追加コスト =======================
/// PayAdditionalCosts（Shadow of Ursur、MONCards.php:3472-3476）。
pub fn pay_additional_costs(g: &mut Game, card: CardId, from: u8) {
    if card == SHADOW_OF_URSUR_BLUE && from != F_PLAY && from != F_EQUIP {
        let p = g.current;
        g.add_dq(OP_VK2_SOU_OPTS, p, 0, false);
        g.add_dq(OP_VK2_SOU_DO, p, 0, true);
    }
}

// ======================= 解決 =======================
pub fn play_ability(g: &mut Game, l: Layer) {
    let p = l.player;
    let pl = p as usize;
    match l.card {
        // IARCards.php:1680-1689: 手札があれば 1 枚選んで（選ばないは無し）追放
        BECOME_THE_SHADOW_LORD_BLUE => {
            if !g.p[pl].hand.is_empty() {
                g.add_dq(OP_VK2_HAND_OPTS, p, l.card, false);
                g.add_dq(OP_VK2_SHADOWLORD_DO, p, 0, true);
            }
        }
        // ARCRuneblade.php:19-27
        BECOME_THE_ARKNIGHT_BLUE => {
            g.add_dq(OP_VK2_BTA_OPTS, p, 0, false);
            g.add_dq(OP_VK2_BTA_REMOVE, p, 0, true);
            g.add_dq(OP_VK2_BTA_SHUFFLE, p, 0, false);
            g.add_dq(OP_VK2_BTA_DISCARD, p, 0, true);
            g.add_dq(OP_VK2_BTA_DECK_OPTS, p, 0, true);
        }
        // IARCards.php:2148-2151
        OTHERWORLDLY_SINS_RED => {
            viserai::play_runechant(g, p, 1);
            g.add_effect(E_OTHERWORLDLY, p, 0);
        }
        // IARCards.php:4506-4508: 攻撃時の誘発
        EMBRACE_URSUR_RED | EMBRACE_URSUR_BLUE => {
            g.add_layer(Layer { kind: LK_TRIGGER, player: p, card: l.card, ..Default::default() });
        }
        // IARCards.php:1221-1224: 追放からプレイしたら（この攻撃に当たる）防御リアクション不可の効果
        CORRUPT_AND_CONQUER_RED => {
            if l.from == F_BANISH {
                g.add_effect(E_CORRUPT, p, 0);
                let n = g.n_eff as usize;
                if g.n_chain > 0 && n > 0 && g.eff[n - 1].id == E_CORRUPT {
                    g.eff[n - 1].active = true; // CombatEffectActive は真（:1227-1229）。リンクの終わりで消える
                }
            }
        }
        // IARCards.php:8275-8279: Opt 1 → PlayAura runechant（subsequent:0 なので Opt の結果によらず）
        ENSHRINE_SIN_RED => {
            g.add_dq(v11_k2::OP_C_OPT_FIND, p, 1, false);
            g.add_dq(OP_VK2_OPT_PROMPT, p, 0, true);
            g.add_dq(v11_k2::OP_C_OPT_DO, p, 0, false);
            g.add_dq(OP_VK2_RUNECHANT, p, 0, false);
        }
        _ => {}
    }
}

/// 攻撃が始まったとき: Otherworldly Sins の +3（Shadow か Runeblade の攻撃。IARCards.php:2153-2157、2172-2174）と
/// Shadow of Ursur の go again（追加コストで置いた効果、MONCards.php:3488-3494）。
pub fn on_attack(g: &mut Game, card: CardId) {
    let m = g.main;
    for k in 0..g.n_eff as usize {
        let e = g.eff[k];
        if e.player != m || e.active {
            continue;
        }
        match e.id {
            E_OTHERWORLDLY if is_shadow(card) || is_runeblade(card) => g.chain[0].pow_mod += 3,
            E_SHADOW_URSUR => g.cc_ga = true,
            _ => continue,
        }
        g.eff[k].active = true;
    }
}

/// IsCombatEffectActive（リンクの終わりに消える効果）。
pub fn combat_effect_active(g: &Game, id: u8) -> bool {
    let a = g.chain[0].card;
    match id {
        E_OTHERWORLDLY => is_shadow(a) || is_runeblade(a),
        E_EMBRACE_RED | E_EMBRACE_BLUE | E_SHADOW_URSUR | E_CORRUPT => true,
        _ => false,
    }
}

/// ヒット時の誘発（攻撃のカード自身）。Open the Gate は AnyHitTrigger（Ally でも）、Corrupt and Conquer は HeroHitTrigger。
pub fn hit_effects(g: &mut Game, hero: bool) {
    if g.n_chain == 0 {
        return;
    }
    let a = g.chain[0];
    let ok = match a.card {
        OPEN_THE_GATE_TO_IARATHAEL_RED => true,
        CORRUPT_AND_CONQUER_RED => hero,
        _ => false,
    };
    if ok {
        g.add_layer(Layer { kind: LK_TRIGGER, player: g.main, card: a.card, ability: TR_HIT, ..Default::default() });
    }
}

/// GetBanishedEffect（CardSetters.php:116-117。表向きで追放されたとき）。owner = 持ち主（誘発の持ち主）。
pub fn on_banished(g: &mut Game, c: CardId, owner: u8, from: u8) {
    let trig = match c {
        // IARCards.php:5590-5592
        ARKNIGHT_DESCENDANCY_BLUE => true,
        // IARCards.php:1264-1267: 手札かデッキから
        OPEN_THE_GATE_TO_IARATHAEL_RED => from == F_HAND || from == F_DECK,
        _ => false,
    };
    if trig {
        g.add_layer(Layer { kind: LK_TRIGGER, player: owner, card: c, ability: TR_VK2_BANISHED, ..Default::default() });
    }
}

/// PitchAbility（CoreLogic.php:4041-4053）。
#[inline]
pub fn on_pitch(g: &mut Game, player: u8, card: CardId) {
    if matches!(card, ARKNIGHT_SHARD_BLUE | SOUL_OF_EXISTENCE_PURPLE) {
        g.add_layer(Layer { kind: LK_TRIGGER, player, card, ..Default::default() });
    }
}

/// ProcessTrigger。
pub fn process_trigger(g: &mut Game, l: Layer) {
    let p = l.player;
    match l.card {
        // CardLogic.php:2222-2224
        ARKNIGHT_SHARD_BLUE => viserai::play_runechant(g, p, 1),
        // IARCards.php:1012-1014: PlayerLoseHealth(1)
        SOUL_OF_EXISTENCE_PURPLE => g.lose_life(p, 1),
        // IARCards.php:4510-4514
        EMBRACE_URSUR_RED | EMBRACE_URSUR_BLUE => {
            g.add_dq(OP_VK2_EMBRACE_OPTS, p, l.card, false);
            g.add_dq(OP_VK2_EMBRACE_DO, p, l.card, true);
        }
        // ヒット時（IARCards.php:1256-1258）・追放されたとき（:1260-1262）のどちらも Gate を作る
        OPEN_THE_GATE_TO_IARATHAEL_RED => g.create_gate(p),
        // IARCards.php:1235-1239: 防御側のアーセナルを全部追放（banisher = 攻撃側。Arsenal::BanishAll → BanishCardForPlayer "ARS"）
        CORRUPT_AND_CONQUER_RED => {
            let d = 1 - g.main;
            let dl = d as usize;
            let c = g.p[dl].arsenal;
            if c != 0 {
                g.p[dl].arsenal = 0;
                g.p[dl].arsenal_up = false;
                g.kn_hand_public(d, c);
                let pow = levia::modified_power(g, c, d);
                g.banish_card(c, d, F_ARS, BM_NONE, p, pow);
            }
        }
        // IARCards.php:5594-5597
        ARKNIGHT_DESCENDANCY_BLUE => {
            g.add_dq(OP_VK2_DESC_BTN, p, 0, false);
            g.add_dq(OP_VK2_DESC_DO, p, 0, true);
        }
        _ => {}
    }
}

/// 手札から選んだカードを取り除いて追放する（Hand::Remove → BanishCardForPlayer(.., "HAND")、mod "-"、banisher = 本人）。
fn banish_from_hand(g: &mut Game, p: u8, last: Lr) -> CardId {
    let pl = p as usize;
    let Lr::Mz(Z_MYHAND, i) = last else { return 0 };
    let i = i as usize;
    if i >= g.p[pl].hand.len() {
        return 0;
    }
    let c = g.p[pl].hand.remove(i);
    g.kn_hand_public(p, c);
    let pow = levia::modified_power(g, c, p);
    g.banish_card(c, p, F_HAND, BM_NONE, p, pow);
    c
}

/// 今の攻撃に当たる効果を足す（攻撃の途中で足した CombatEffectActive の効果）。go again を与える。
fn add_attack_effect_ga(g: &mut Game, id: u8, p: u8) {
    g.add_effect(id, p, 0);
    let n = g.n_eff as usize;
    if g.n_chain > 0 && n > 0 && g.eff[n - 1].id == id {
        g.eff[n - 1].active = true;
        g.cc_ga = true;
    }
}

/// Arknight Descendancy の ButtonInput の選択肢（A_BUTTON の引数 = viserai::BTN_ARC0 + 量。snapshot は量の文字列）。
#[inline]
pub fn is_desc_prompt(g: &Game) -> bool {
    g.phase == PH_BUTTON && g.prompt_card == ARKNIGHT_DESCENDANCY_BLUE
}

pub fn exec_op(g: &mut Game, f: Frame, last: Lr) -> Ret {
    let p = f.player;
    let pl = p as usize;
    match f.op {
        OP_VK2_HAND_OPTS => {
            g.n_opts = 0;
            for i in 0..g.p[pl].hand.len() {
                push_opt(g, Z_MYHAND, i);
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            prompt(g, PH_CHOOSEMZ, f.p as CardId)
        }
        OP_VK2_SHADOWLORD_DO => {
            let c = banish_from_hand(g, p, last);
            if c == 0 {
                return Ret::Static(Lr::Pass);
            }
            // IARCards.php:1700-1703
            if is_runeblade(c) {
                viserai::play_runechant(g, p, 1);
            }
            if is_shadow(c) {
                g.create_gate(p);
            }
            Ret::Static(last)
        }
        OP_VK2_EMBRACE_OPTS => {
            g.n_opts = 0;
            for i in 0..g.p[pl].hand.len() {
                push_opt(g, Z_MYHAND, i);
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            push_skip(g);
            prompt(g, PH_CHOOSEMZ, f.p as CardId)
        }
        OP_VK2_EMBRACE_DO => {
            let c = banish_from_hand(g, p, last);
            if c == 0 {
                return Ret::Static(Lr::Pass);
            }
            // IARCards.php:4524-4527
            if is_runeblade(c) {
                viserai::play_runechant(g, p, 1);
            }
            if is_shadow(c) {
                let id = if f.p as CardId == EMBRACE_URSUR_RED { E_EMBRACE_RED } else { E_EMBRACE_BLUE };
                add_attack_effect_ga(g, id, p);
            }
            Ret::Static(last)
        }
        OP_VK2_SOU_OPTS => {
            g.n_opts = 0;
            for i in 0..g.p[pl].hand.len() {
                if ci(g.p[pl].hand.c[i]).blood_debt {
                    push_opt(g, Z_MYHAND, i);
                }
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            push_skip(g);
            prompt(g, PH_CHOOSEMZ, SHADOW_OF_URSUR_BLUE)
        }
        OP_VK2_SOU_DO => {
            let c = banish_from_hand(g, p, last);
            if c == 0 {
                return Ret::Static(Lr::Pass);
            }
            // MONCards.php:3484: 支払い中（攻撃が始まる前）なので、攻撃が始まるとき on_attack で当てる
            g.add_effect(E_SHADOW_URSUR, p, 0);
            Ret::Static(last)
        }
        OP_VK2_DESC_BTN => {
            g.n_opts = 0;
            for a in 0..=3u16 {
                g.opts[g.n_opts as usize] = Opt::new(0, viserai::BTN_ARC0 as u16 + a);
                g.n_opts += 1;
            }
            prompt(g, PH_BUTTON, ARKNIGHT_DESCENDANCY_BLUE)
        }
        OP_VK2_DESC_DO => {
            let n = match last {
                Lr::Num(x) => (x - viserai::BTN_ARC0 as i16).max(0),
                _ => 0,
            };
            if n > 0 {
                // IARCards.php:5604-5605
                g.lose_life(p, n);
                viserai::play_runechant(g, p, n as u8);
            }
            Ret::Static(last)
        }
        OP_VK2_OPT_PROMPT => prompt(g, PH_OPT, ENSHRINE_SIN_RED),
        OP_VK2_RUNECHANT => {
            viserai::play_runechant(g, p, 1);
            Ret::Static(last)
        }
        OP_VK2_BTA_OPTS => {
            // 検索の順: 種類 A の後に AA
            g.n_opts = 0;
            for ty in [TY_ACTION, TY_ATTACK] {
                for i in 0..g.p[pl].hand.len() {
                    if ci(g.p[pl].hand.c[i]).ty == ty {
                        push_opt(g, Z_MYHAND, i);
                    }
                }
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            prompt(g, PH_MAYCHOOSEMZ, BECOME_THE_ARKNIGHT_BLUE)
        }
        OP_VK2_BTA_REMOVE => {
            let Lr::Mz(Z_MYHAND, i) = last else { return Ret::Static(Lr::Pass) };
            let i = i as usize;
            if i >= g.p[pl].hand.len() {
                return Ret::Static(Lr::Pass);
            }
            let c = g.p[pl].hand.remove(i);
            g.kn_hand_public(p, c);
            Ret::Static(Lr::Card(c))
        }
        OP_VK2_BTA_SHUFFLE => {
            g.shuffle_deck(p);
            Ret::Static(last)
        }
        OP_VK2_BTA_DISCARD => {
            let Lr::Card(c) = last else { return Ret::Static(Lr::Pass) };
            levia::card_discarded(g, p, c);
            g.add_graveyard_from(c, p, F_HAND, false);
            Ret::Static(Lr::Card(c))
        }
        OP_VK2_BTA_DECK_OPTS => {
            let Lr::Card(c) = last else { return Ret::Static(Lr::Pass) };
            let want = if ci(c).ty == TY_ACTION { TY_ATTACK } else { TY_ACTION };
            // MULTIZONEINDICES は前に積まれ subsequent でなく、続く MAYCHOOSEMULTIZONE 以降は subsequent
            g.prepend_dq(OP_VK2_BTA_TAKE, p, 0, true);
            g.n_opts = 0;
            for i in 0..g.p[pl].deck.len() {
                let d = g.p[pl].deck.c[i];
                if ci(d).ty == want && is_runeblade(d) {
                    push_opt(g, Z_MYDECK, i);
                }
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            prompt(g, PH_MAYCHOOSEMZ, BECOME_THE_ARKNIGHT_BLUE)
        }
        OP_VK2_BTA_TAKE => {
            let Lr::Mz(Z_MYDECK, i) = last else { return Ret::Static(Lr::Pass) };
            let i = i as usize;
            if i >= g.p[pl].deck.len() {
                return Ret::Static(Lr::Pass);
            }
            let c = g.p[pl].deck.remove(i);
            // 公開して手札へ（REVEALCARDS → MULTIADDHAND）
            g.kn_deck_removed(p, i, c, false);
            g.p[pl].hand.push(c);
            g.kn_hand_add(p, c);
            Ret::Static(Lr::Card(c))
        }
        _ => Ret::Static(last),
    }
}
