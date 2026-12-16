//! v3: Viserai の基本のカード（担当 A。土台 viserai.rs から振り分ける。family は FAM_VISERAI）。
//!
//! カード: Nullrune Gloves（Arcane Barrier 1 だけ。量は viserai::barrier_amount）、Vantom Wraith（Rune Gate だけ）、
//! Widespread Destruction / Annihilation / Ruin（チェインが閉じたときの誘発）、Murmuring Gloomblade 赤・青（Usurp・攻撃時と
//! ヒット時に Runechant・追放からプレイできる）、Cull（失ったライフがあれば Instant・両者の手札を 1 枚追放）、
//! Deadwood Dirge 赤（オーラを 1 つ壊して Runechant 3）、Face Purgatory（防御時の誘発）、Fyendal's Spring Tunic（エネルギー
//! カウンター 3 で資源 1）。
//!
//! Rune Gate（追放からプレイする許可 "Runegate"）は levia_k2 の許可の仕組み（MODE_RUNEGATE）に足した。
//!
//! 根拠（Talishar、コミット b34ad12b）は各関数のコメントに ファイル:行 で書く。
//! 番号: DQ の操作 OP_V_* 173..=181（170..=172 は v11_k2 の OPT が使っている）、今ターンの効果 E_* 121..=122（effects.rs の viserai_basic）。

use super::*;

pub use crate::effects::viserai_basic::*;

// ---- 決定キューの操作（173..=181。170..=172 は v11_k2 の OP_C_OPT_*）----
/// Usurp（IARShared.php:22-59）: Runechant を 1 つ壊す（選択肢は自分・相手の Runechant を 1 つずつ。このプールは自分だけなので
/// 選ばない）→ UsurpAwait（:61-76）: その Runechant の誘発の層を消し、Runechant を壊し、CS_AdditionalCosts = USURPED
pub const OP_V_USURP: u8 = 173;
/// MULTIZONEINDICES MYHAND / MYARS → CHOOSEMULTIZONE（MZChooseAndBanish、MZLogic.php:721-733）。p = 0: 手札、1: アーセナル
pub const OP_V_BAN_OPTS: u8 = 174;
/// MZBANISH "HAND,-" / "ARS,-" + MZREMOVE
pub const OP_V_BAN_DO: u8 = 175;
/// MULTIZONEINDICES MYAURAS → CHOOSEMULTIZONE（Deadwood Dirge、ROSShared.php:255-272）
pub const OP_V_AURA_OPTS: u8 = 176;
/// MZDESTROY + PLAYAURA runechant-3（p = Runechant の数）
pub const OP_V_AURA_DO: u8 = 177;
/// ClearCombatChain の Await（CombatChain.php:1599-1627）: チェインが閉じた誘発（Widespread）の決定キューの後で、残ったカードを墓地へ
pub const OP_V_CLEARCHAIN: u8 = 178;

#[inline]
pub fn is_my_op(op: u8) -> bool {
    (173..=181).contains(&op)
}

#[inline]
pub fn is_my_effect(id: u8) -> bool {
    matches!(id, E_GLOOM_R | E_GLOOM_B)
}

// ======================= Rune Gate・追放からのプレイ =======================
/// HasRunegate（GeneratedHasRuneGate.php）のうちこのプールのカード。
#[inline]
pub fn has_runegate(c: CardId) -> bool {
    matches!(c, VANTOM_WRAITH_RED | VANTOM_WRAITH_BLUE | WIDESPREAD_ANNIHILATION_BLUE | WIDESPREAD_DESTRUCTION_YELLOW | WIDESPREAD_RUIN_RED | DEEP_RECESSES_OF_EXISTENCE_BLUE) // 担当 H: Deep Recesses
}

/// GetBanishPlayModes の "Runegate"（NetworkingLibraries.php:2631: Runechant の数 ≥ 追放からのコスト）と、
/// PlayableFromBanish のカードの分（"Pay_resources"、:2633-2634）: Murmuring Gloomblade（IARCards.php:6508-6510）と
/// Cull（CardDictionary.php:4181 付近）は常に追放からプレイできる。戻り値は levia_k2::MODE_* のビット。
pub fn banish_modes(g: &Game, p: u8, c: CardId) -> u8 {
    let mut m = 0u8;
    if has_runegate(c) && viserai::num_runechants(g, p) as i32 >= ci(c).cost as i32 {
        m |= 1 << levia_k2::MODE_RUNEGATE;
    }
    if matches!(c, MURMURING_GLOOMBLADE_RED | MURMURING_GLOOMBLADE_BLUE | CULL_RED) {
        m |= 1 << levia_k2::MODE_PAY;
    }
    m
}

/// IsAlternativeCostPaid の Runegate（CoreLogic.php:3688-3693）: 許可が Runegate で Runechant の数 ≥ コストならコスト 0。
pub fn runegate_free(g: &Game, p: u8, c: CardId, mode: u8) -> bool {
    mode == levia_k2::MODE_RUNEGATE && has_runegate(c) && viserai::num_runechants(g, p) as i32 >= ci(c).cost as i32
}

// ======================= 合法手 =======================
/// CanPlayAsInstant（CoreLogic.php:2058-2064）: Cull は自分か相手がこのターンにライフを失っていれば Instant で出せる。
#[inline]
pub fn can_play_as_instant(g: &Game, card: CardId, from: u8) -> bool {
    (card == CULL_RED && from != F_NONE && (g.p[g.current as usize].health_lost > 0 || g.p[1 - g.current as usize].health_lost > 0))
        || super::viserai_g::can_play_as_instant(g, card) // v3 担当 G: Succumb to Temptation
}

/// IsPlayable のこのモジュールのカードの分（手札・アーセナル・追放から）。None なら共通の判定。
pub fn hand_playable(g: &Game, p: u8, c: CardId, phase: u8, main_ok: bool, from: u8, strict: bool) -> Option<bool> {
    let excl = if from == F_HAND { c } else { 0 };
    let afford = |cost: i8| !strict || super::affordable(g, p, cost, excl);
    match c {
        CULL_RED => {
            let inst = matches!(phase, PH_M | PH_A | PH_D | PH_INSTANT) && can_play_as_instant(g, c, from);
            Some((main_ok || inst) && afford(ci(c).cost))
        }
        _ if from == F_BANISH && has_runegate(c) => {
            // 追放からは Rune Gate の許可（コスト 0）だけ（TT の印があれば払っても出せる）
            let free = banish_modes(g, p, c) >> levia_k2::MODE_RUNEGATE & 1 != 0;
            Some(main_ok && (free || afford(ci(c).cost)))
        }
        _ => None,
    }
}

// ======================= 支払い =======================
/// PayAdditionalCosts（NetworkingLibraries.php:3132）: Murmuring Gloomblade の Usurp（IARCards.php:6496-6498 → IARShared.php:22-59）。
/// 起動でない（手札・アーセナル・追放から）ときだけ。Runechant があれば OP_V_USURP を積む（選択肢は 1 つなので選ばない）。
pub fn pay_additional_costs(g: &mut Game, card: CardId, from: u8) {
    if !matches!(card, MURMURING_GLOOMBLADE_RED | MURMURING_GLOOMBLADE_BLUE) || from == F_EQUIP || from == F_PLAY {
        return;
    }
    let p = g.current;
    // 相手の Runechant も選択肢になる（このプールの相手は Runechant を作らないが、両方にあれば選ぶ必要がある: TODO）
    if viserai::num_runechants(g, p) > 0 || viserai::num_runechants(g, 1 - p) > 0 {
        g.add_dq(OP_V_USURP, p, 0, false);
    }
}

// ======================= 解決 =======================
/// PlayAbility（手札・アーセナル・追放から）。
pub fn play_ability(g: &mut Game, l: Layer) {
    let p = l.player;
    let pl = p as usize;
    match l.card {
        // murmuring_gloomblade::PlayAbility（IARCards.php:6475-6479）: 攻撃時の誘発。Usurp したら +2（CombatEffectActive は常に真）
        MURMURING_GLOOMBLADE_RED | MURMURING_GLOOMBLADE_BLUE => {
            g.add_layer(Layer { kind: LK_TRIGGER, player: p, card: l.card, ability: TR_V_ATTACK, ..Default::default() });
            if g.p[pl].usurped {
                g.p[pl].usurped = false;
                let id = if l.card == MURMURING_GLOOMBLADE_RED { E_GLOOM_R } else { E_GLOOM_B };
                g.add_effect(id, p, 0);
                // 攻撃は既にチェインにある（on_attack の後）ので、ここで当てる
                if g.n_chain > 0 && g.chain[0].card == l.card {
                    let k = g.n_eff as usize - 1;
                    g.eff[k].active = true;
                    g.chain[0].pow_mod += 2;
                }
            }
        }
        // CoreLogic.php:2062 付近（PlayAbility の switch、cull_red）: 自分、相手の順に手札を 1 枚選んで追放
        CULL_RED => {
            g.add_dq(OP_V_BAN_OPTS, p, 0, false);
            g.add_dq(OP_V_BAN_DO, p, 0, true);
            g.add_dq(OP_V_BAN_OPTS, 1 - p, 0, false);
            g.add_dq(OP_V_BAN_DO, 1 - p, 0, true);
        }
        // ROSShared.php:255-272: 手番なら MYAURAS から 1 つ壊して Runechant 3
        DEADWOOD_DIRGE_RED => {
            g.add_dq(OP_V_AURA_OPTS, p, 0, false);
            g.add_dq(OP_V_AURA_DO, p, 3, true);
        }
        _ => {}
    }
}

/// 起動（装備）の PlayAbility: Fyendal's Spring Tunic（WTRShared.php:307-309）は資源 1。
pub fn play_ability_equip(g: &mut Game, l: Layer) {
    if l.card == FYENDALS_SPRING_TUNIC {
        g.p[l.player as usize].res += 1;
    }
}

/// 誘発の種類（Layer.ability）: 攻撃時（ATTACKTRIGGER）とヒット時
pub const TR_V_ATTACK: u8 = 90;
pub const TR_V_HIT: u8 = 91;

/// ヒット時の誘発（AddOnHitTrigger → AnyHitTrigger、IARCards.php:6489-6491: ヒーローでも Ally でも）。
pub fn hit_effects(g: &mut Game) {
    if g.n_chain == 0 {
        return;
    }
    let a = g.chain[0];
    if a.from == F_PLAY || a.from == F_EQUIP {
        return;
    }
    if matches!(a.card, MURMURING_GLOOMBLADE_RED | MURMURING_GLOOMBLADE_BLUE) {
        g.add_layer(Layer { kind: LK_TRIGGER, player: g.main, card: a.card, ability: TR_V_HIT, ..Default::default() });
    }
}

/// 防御が確定したとき（OnBlockResolveEffects、CombatChain.php:1103-1120）: Face Purgatory は、今回の防御のカードに AA と
/// 種類 A のカード（DelimStringContains なので "AA" は数えない）が両方あれば誘発。
pub fn on_block_resolve(g: &mut Game, card: CardId, player: u8) {
    if card != FACE_PURGATORY {
        return;
    }
    let mut aa = false;
    let mut a = false;
    for i in 1..g.n_chain as usize {
        let t = ci(g.chain[i].card).ty;
        aa |= t == TY_ATTACK;
        a |= t == TY_ACTION;
    }
    if aa && a {
        g.add_layer(Layer { kind: LK_TRIGGER, player, card, ..Default::default() });
    }
}

/// 誘発の解決（ProcessTrigger）。
pub fn process_trigger(g: &mut Game, l: Layer) {
    let p = l.player;
    match (l.card, l.ability) {
        // ProcessAttackTrigger / HitEffect → PlayAura("runechant")（IARCards.php:6493-6507）
        (MURMURING_GLOOMBLADE_RED | MURMURING_GLOOMBLADE_BLUE, TR_V_ATTACK | TR_V_HIT) => viserai::play_runechant(g, p, 1),
        // CardLogic.php:3534-3537: チェインに今のリンクがあれば相手が手札を 1 枚捨て（PummelHit）、自分が 1 枚引く
        (FACE_PURGATORY, _) => {
            let o = 1 - p;
            if g.n_chain > 0 {
                g.add_dq(OP_C_CHOOSEHAND, o, 0, false);
                g.add_dq(OP_C_DISCARD_HAND, o, 0, true);
            }
            g.draw(p, g.phase == PH_M);
        }
        _ => {}
    }
}

// ======================= チェインが閉じたとき =======================
/// CombatChainClosedTriggers（CombatChain.php:1648-1700、ResetCombatChainState から。Constants.php:640）: 解決済みのリンクの、手番側の
/// まだチェインにあるカード。Widespread は手番・相手の順に、このターンにライフを失っていれば手札・アーセナルから 1 枚追放
/// （MZChooseAndBanish。決定キュー）・デッキの上を追放（すぐ）。決定キューを積んだら true（残ったカードを墓地へ置くのは
/// その後の Await ClearCombatChain = OP_V_CLEARCHAIN。呼び出し側が積む）。
pub fn chain_closed_triggers(g: &mut Game) -> bool {
    let m = g.main;
    let d = 1 - m;
    let mut queued = false;
    for i in 0..g.n_past as usize {
        let c = g.past[i];
        if c.player != m || !c.still_on_chain {
            continue;
        }
        match c.card {
            WIDESPREAD_ANNIHILATION_BLUE | WIDESPREAD_DESTRUCTION_YELLOW => {
                let z = if c.card == WIDESPREAD_ANNIHILATION_BLUE { 0 } else { 1 };
                for q in [m, d] {
                    if g.p[q as usize].health_lost > 0 {
                        g.add_dq(OP_V_BAN_OPTS, q, z, false);
                        g.add_dq(OP_V_BAN_DO, q, z, true);
                        queued = true;
                    }
                }
            }
            WIDESPREAD_RUIN_RED => {
                for q in [m, d] {
                    if g.p[q as usize].health_lost > 0 {
                        banish_top_ctx(g, q);
                    }
                }
            }
            _ => queued |= viserai_h::chain_closed_trigger(g, i), // v3 担当 H: Deep Recesses of Existence（CombatChain.php:1717-1723）
        }
    }
    queued
}

/// Deck::BanishTop（Classes/Deck.php:88-101）。効果の元（$EffectContext）が A・AA なら Back Alley Breakline の誘発
/// （CardSetters.php:119-123）。チェインが閉じるときの $EffectContext は直前に解決したもの（推測: ctx の値をそのまま見る）。
fn banish_top_ctx(g: &mut Game, p: u8) {
    let ctx = g.ctx;
    let aa = ctx < 0x1000 && ctx != 0 && matches!(ci(ctx as CardId).ty, TY_ACTION | TY_ATTACK);
    if aa {
        levia_k2::banish_top(g, p);
    } else {
        let pl = p as usize;
        if g.p[pl].deck.is_empty() {
            return;
        }
        let c = g.p[pl].deck.remove(0);
        g.kn_deck_removed(p, 0, c, false);
        let pow = levia::modified_power(g, c, p);
        g.banish_card(c, p, F_DECK, BM_NONE, p, pow);
    }
}

// ======================= 装備 =======================
/// Fyendal's Spring Tunic の開始フェイズ（CharacterStartTurnAbility、CharacterAbilities.php:45-51）: 手番の Tunic に、カウンターが
/// 3 未満なら 1 つ足す（ManualTunicSetting は既定で切）。
pub fn start_turn(g: &mut Game) {
    let m = g.main as usize;
    if let Some(k) = g.p[m].chr_slot(FYENDALS_SPRING_TUNIC) {
        let e = &mut g.p[m].chr[k];
        if e.status != 0 && e.counters < 3 {
            e.counters += 1;
        }
    }
}

/// IsPlayable（装備の起動）。Tunic は Instant（WTRShared.php:27）で、カウンターが 3 のときだけ出せる（CardDictionary.php:2481-2487）。
pub fn equip_playable(g: &Game, p: u8, i: usize, phase: u8) -> Option<bool> {
    let e = g.p[p as usize].chr[i];
    match e.card {
        FYENDALS_SPRING_TUNIC => Some(matches!(phase, PH_M | PH_A | PH_D | PH_INSTANT) && e.counters >= 3),
        FACE_PURGATORY | NULLRUNE_GLOVES => Some(false),
        _ => None,
    }
}

#[inline]
pub fn equip_is_instant(c: CardId) -> bool {
    c == FYENDALS_SPRING_TUNIC
}

/// EquipPayAdditionalCosts（CharacterAbilities.php:1110-1115）: Tunic はカウンターを 3 つ取り除く（使用回数は減らさない）。
pub fn pay_zone_costs_equip(g: &mut Game, c: CardId, p: u8, i: usize) -> bool {
    if c == FYENDALS_SPRING_TUNIC {
        let e = &mut g.p[p as usize].chr[i];
        e.counters = e.counters.saturating_sub(3);
        return true;
    }
    false
}

// ======================= 決定キューの操作 =======================
pub fn exec_op(g: &mut Game, f: Frame, last: Lr) -> Ret {
    let p = f.player;
    let pl = p as usize;
    match f.op {
        OP_V_USURP => {
            // UsurpAwait: 自分の最初の Runechant（MYAURAS の最初の添字）を壊し、その誘発の層を消す（Stack::FindCardSourceUID → Negate。
            // Runechant の誘発はどれも同じなので、自分の Runechant の誘発の層を 1 つ消す）
            let q = if viserai::num_runechants(g, p) > 0 { p } else { 1 - p };
            let ql = q as usize;
            if let Some(k) = g.p[ql].auras.find(RUNECHANT) {
                g.p[ql].auras.remove(k);
                let n = g.n_layers as usize;
                if let Some(j) = (0..n).find(|&j| matches!(g.layers[j].kind, LK_TRIGGER | LK_PRETRIGGER) && g.layers[j].card == RUNECHANT && g.layers[j].player == q) {
                    g.layers.copy_within(j + 1..n, j);
                    g.n_layers -= 1;
                }
                g.p[pl].usurped = true;
                g.p[pl].usurps = g.p[pl].usurps.saturating_add(1); // IncrementClassState CS_UsurpedThisTurn（IARShared.php:75）
            }
            Ret::Static(last)
        }
        OP_V_BAN_OPTS => {
            g.n_opts = 0;
            if f.p == 0 {
                for i in 0..g.p[pl].hand.len() {
                    push_opt(g, Z_MYHAND, i);
                }
            } else if g.p[pl].arsenal != 0 {
                push_opt(g, Z_MYARS, 0);
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            prompt(g, PH_CHOOSEMZ, 0)
        }
        OP_V_BAN_DO => {
            let (c, from) = match last {
                Lr::Mz(Z_MYHAND, i) if (i as usize) < g.p[pl].hand.len() => {
                    let c = g.p[pl].hand.remove(i as usize);
                    g.kn_hand_public(p, c);
                    (c, F_HAND)
                }
                Lr::Mz(Z_MYARS, _) if g.p[pl].arsenal != 0 => {
                    let c = g.p[pl].arsenal;
                    g.p[pl].arsenal = 0;
                    (c, F_ARS)
                }
                _ => return Ret::Static(Lr::Pass),
            };
            let pow = levia::modified_power(g, c, p);
            g.banish_card(c, p, from, BM_NONE, p, pow);
            Ret::Static(Lr::Card(c))
        }
        OP_V_AURA_OPTS => {
            let n = g.p[pl].auras.len();
            if n == 0 {
                return Ret::Static(Lr::Pass);
            }
            g.n_opts = 0;
            for i in 0..n {
                push_opt(g, levia_k3::Z_K3, i);
            }
            prompt(g, PH_CHOOSEMZ, DEADWOOD_DIRGE_RED)
        }
        OP_V_AURA_DO => {
            let Lr::Mz(_, i) = last else { return Ret::Static(Lr::Pass) };
            let i = i as usize;
            if i < g.p[pl].auras.len() {
                // MZDESTROY → DestroyAura: トークン（Runechant）は消え、カードは墓地へ
                let c = g.p[pl].auras.remove(i);
                if ci(c).ty != TY_TOKEN {
                    g.add_graveyard(c, p, false);
                }
            }
            viserai::play_runechant(g, p, f.p as u8);
            Ret::Static(last)
        }
        OP_V_CLEARCHAIN => {
            g.clear_past_to_grave();
            // CloseCombatChainAwait（CombatChain.php:1631-1636）: 装備の「チェインにある」印を消す
            for q in 0..2 {
                for k in 0..g.p[q].n_chr as usize {
                    g.p[q].chr[k].on_chain = false;
                }
            }
            Ret::Static(last)
        }
        _ => Ret::Static(last),
    }
}
