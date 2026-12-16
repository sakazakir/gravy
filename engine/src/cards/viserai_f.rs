//! v3 担当 F: Viserai の 2 回目のカード（family は FAM_VISERAI_F）。
//!
//! カード: Spellbound Creepers（脚。Instant の起動で次のアクションカードを Instant に、終了時に秘術ダメージが足りなければ壊れる）、
//! Machinations of Dominion（Runeblade の攻撃に go again）、Seven Sin Nebula（武器。追放からプレイしていれば起動でき、ヒットで Runechant）。
//! Vantom Wraith 青は赤と同じ Rune Gate だけなので viserai_basic.rs の has_runegate に足した（family は FAM_VISERAI）。
//!
//! 根拠（Talishar、コミット b34ad12b）は各関数のコメントに ファイル:行 で書く。
//! 番号: DQ の操作 OP 37..=49、今ターンの効果 E_* 161..=170（effects.rs の viserai_f）。

use super::*;

pub use crate::effects::viserai_f::*; // 宣言表 src/effects.rs

#[inline]
pub fn is_my_op(op: u8) -> bool {
    (37..=49).contains(&op)
}

#[inline]
pub fn is_my_effect(id: u8) -> bool {
    (161..=170).contains(&id)
}

/// 誘発の引数（Layer.ability）: ヒット時
pub const TR_VF_HIT: u8 = 1;

/// このモジュールの class state（Player.vkf）。ResetMainClassState（Constants.php:704-717）で両者とも戻す。
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct State {
    /// CS_NextNAAInstant（次のアクションカードを Instant として出せる。Spellbound Creepers、ELERuneblade.php:44-46）
    pub naa_instant: bool,
    /// CS_NumAttackCardsAttacked（攻撃アクションカードで攻撃した数。NetworkingLibraries.php:5045）
    pub aa_attacked: u8,
    /// CS_NumAttackCardsBlocked（攻撃アクションカードでブロックした数。NetworkingLibraries.php:3135-3138）
    pub aa_blocked: u8,
    /// CS_NumPlayedFromBanish（追放からプレイした数。NetworkingLibraries.php:3099）
    pub from_banish: u8,
}

pub fn reset_turn(p: &mut Player) {
    p.vkf = State::default();
}

// ======================= 数える所 =======================
/// PlayCard の支払いの後（ブロック以外）: CS_NumPlayedFromBanish（NetworkingLibraries.php:3099）と、ResetCardPlayed
/// （Constants.php:759-763。Instant の起動でないとき、:3133）: 種類 A のカードで、解決した能力の種類が A か "" なら CS_NextNAAInstant を戻す。
pub fn card_play_triggers(g: &mut Game, card: CardId, from: u8) {
    let pl = g.current as usize;
    if from == F_BANISH {
        g.p[pl].vkf.from_banish = g.p[pl].vkf.from_banish.saturating_add(1);
    }
    if from != F_EQUIP && from != F_PLAY && ci(card).ty == TY_ACTION && resolved_ability_type(g, card, from, 0) == AT_A {
        g.p[pl].vkf.naa_instant = false;
    }
}

/// PlayCardEffect で攻撃のカードの PlayAbility を呼ぶとき（NetworkingLibraries.php:5045）: 種類 AA で能力の種類が AA なら
/// CS_NumAttackCardsAttacked を足す。
pub fn on_attack(g: &mut Game, card: CardId, from: u8) {
    if from == F_EQUIP || from == F_PLAY || ci(card).ty != TY_ATTACK {
        return;
    }
    let m = g.main as usize;
    g.p[m].vkf.aa_attacked = g.p[m].vkf.aa_attacked.saturating_add(1);
    // Machinations of Dominion: Runeblade の攻撃アクションに当たる（ROSShared.php:57）
    if ci(card).class == CL_RUNEBLADE {
        for k in 0..g.n_eff as usize {
            let e = g.eff[k];
            if e.player == g.main && !e.active && e.id == E_MACH {
                g.eff[k].active = true;
            }
        }
    }
}

/// ブロックが確定したとき: 手札などから攻撃アクションカードでブロックした（NetworkingLibraries.php:3135-3138 は B での PlayCard で数える。
/// ここではブロックの確定でまとめて数える。B の間に読む所は無い）。
pub fn on_block_resolve(g: &mut Game, card: CardId, player: u8) {
    if ci(card).ty == TY_ATTACK {
        let pl = player as usize;
        g.p[pl].vkf.aa_blocked = g.p[pl].vkf.aa_blocked.saturating_add(1);
    }
}

// ======================= Instant として出せる =======================
/// CanPlayAsInstant の CS_NextNAAInstant（CoreLogic.php:2085）: 起動でない種類 A のカード。
#[inline]
pub fn can_play_as_instant(g: &Game, card: CardId, from: u8) -> bool {
    from != F_EQUIP && from != F_PLAY && ci(card).ty == TY_ACTION && g.p[g.current as usize].vkf.naa_instant
}

/// IsPlayable（CardDictionary.php:1924）: Instant を出せるフェイズで CanPlayAsInstant なら、メインフェイズと同じ判定にする。
#[inline]
pub fn naa_instant_ok(g: &Game, p: u8, card: CardId, phase: u8, from: u8) -> bool {
    g.p[p as usize].vkf.naa_instant && from != F_EQUIP && from != F_PLAY && ci(card).ty == TY_ACTION && instant_phase(phase)
}

// ======================= 装備・武器 =======================
/// HasPlayableCard の連鎖の今のリンクのカード（AI/PlayerMacros.php:564-569）: ブロックに出た Spellbound Creepers は、判断する
/// プレイヤーが攻撃アクションカードで攻撃かブロックをしていれば出せる扱い（IsPlayable("CC")。状態・回数は見ない。ジェム状態は 1）。
/// CS_NextNAAInstant があれば、連鎖の今のリンクのアクションカード（防御に出たものも。持ち主を問わない）も CanPlayAsInstant で出せる扱い
/// （CoreLogic.php:2085。"CC" は IsStaticType が偽。記録 f g6106 #11）。
pub fn chain_playable(g: &Game, p: u8, phase: u8) -> bool {
    let s = g.p[p as usize].vkf;
    if !instant_phase(phase) {
        return false;
    }
    let chain = &g.chain[..g.n_chain as usize];
    ((s.aa_attacked > 0 || s.aa_blocked > 0) && chain.iter().any(|c| c.card == SPELLBOUND_CREEPERS && c.from == F_EQUIP))
        || (s.naa_instant
            && chain.iter().any(|c| {
                // v3 担当 N: RequiresDiscard のカード（Bloodrush Bellow）は手札 0 枚なら出せない（IsPlayable、CardDictionary.php:1887-1891。
                // 記録 n g9646 #26・n2 g9677 #14・g9691 #28: 防御に出た相手の Bloodrush Bellow で Talishar は自動パス）
                c.from != F_EQUIP && c.from != F_PLAY && ci(c.card).ty == TY_ACTION && !(levia::requires_discard(c.card) && g.p[p as usize].hand.is_empty())
            }))
}

#[inline]
pub fn equip_is_instant(c: CardId) -> bool {
    c == SPELLBOUND_CREEPERS
}

pub fn equip_playable(g: &Game, p: u8, i: usize, phase: u8, main_ok: bool, strict: bool) -> bool {
    let me = &g.p[p as usize];
    let e = me.chr[i];
    if e.status != 2 {
        return false;
    }
    let afford = |cost: i8| !strict || super::affordable(g, p, cost, 0);
    match e.card {
        // Instant の起動（ELEShared.php:19,53）、コスト 1。攻撃アクションカードで攻撃もブロックもしていなければ出せない
        // （IsPlayRestricted、CardDictionary.php:2672-2673）
        SPELLBOUND_CREEPERS => instant_phase(phase) && (me.vkf.aa_attacked > 0 || me.vkf.aa_blocked > 0) && afford(1),
        // 種類 AA の起動、コスト 1。このターンに追放からプレイしていて、タップしていない（IARCards.php:1641-1670）
        SEVEN_SIN_NEBULA => main_ok && !e.tapped && me.vkf.from_banish > 0 && afford(1),
        _ => false,
    }
}

/// 起動のコスト（AbilityCost）。
pub fn equip_cost(c: CardId) -> i8 {
    match c {
        SPELLBOUND_CREEPERS | SEVEN_SIN_NEBULA => 1,
        _ => 0,
    }
}

/// EquipPayAdditionalCosts。
pub fn pay_zone_costs_equip(g: &mut Game, c: CardId, p: u8, i: usize) {
    let e = &mut g.p[p as usize].chr[i];
    match c {
        // CharacterAbilities.php:1139-1143: カウンターを 1 つ置き、回数を 1 減らし、0 なら使用済み
        SPELLBOUND_CREEPERS => {
            e.counters = e.counters.saturating_add(1);
            e.uses = e.uses.saturating_sub(1);
            if e.uses == 0 {
                e.status = 1;
            }
        }
        // Card::EquipPayAdditionalCosts の既定（Classes/Card.php:105-112）の後、PayAdditionalCosts の TapForCost
        // （IARCards.php:1653-1656、Character.php:277-281）: タップして回数を戻し、状態を 2 に。差し引きはタップだけ
        SEVEN_SIN_NEBULA => {
            e.tapped = true;
            e.status = 2;
        }
        _ => {}
    }
}

/// PlayAbility（起動）。Creepers は CS_NextNAAInstant（ELERuneblade.php:44-46）。Nebula は何もしない（攻撃）。
pub fn play_ability(g: &mut Game, l: Layer) {
    let p = l.player;
    match (l.from, l.card) {
        (F_EQUIP, SPELLBOUND_CREEPERS) => g.p[p as usize].vkf.naa_instant = true,
        (_, MACHINATIONS_OF_DOMINION_BLUE) => {
            // ROSShared.php:225-228: AddCurrentTurnEffect。チェインがあって今の攻撃に当たるなら（解決のときは CS_NextNAAInstant が
            // 戻っているので CanPlayAsInstant は偽）currentTurnEffectsFromCombat に置き、リンクの終わりに移る（CardLogic.php:94-97。記録 f g6117 #10）
            if g.n_chain > 0 && combat_effect_active(g, E_MACH) {
                let n = g.n_eff_cc as usize;
                if n < g.eff_cc.len() {
                    g.eff_cc[n] = Effect { id: E_MACH, player: p, uid: 0, active: false };
                    g.n_eff_cc += 1;
                }
            } else {
                g.add_effect(E_MACH, p, 0);
            }
        }
        _ => {}
    }
}

/// IsCombatEffectActive（ROSShared.php:57）: Runeblade の攻撃アクションカード。
pub fn combat_effect_active(g: &Game, id: u8) -> bool {
    let a = g.chain[0];
    match id {
        E_MACH => ci(a.card).ty == TY_ATTACK && a.from != F_EQUIP && a.from != F_PLAY && ci(a.card).class == CL_RUNEBLADE,
        _ => false,
    }
}

/// DoesCurrentTurnEffectGrantGoAgain（CurrentEffectAbilities.php:1842-1844）: 手番の CS_NumAuras ≥ 1。
pub fn attack_go_again(g: &Game) -> bool {
    let m = g.main;
    g.p[m as usize].vk1.num_auras >= 1 && g.eff[..g.n_eff as usize].iter().any(|e| e.id == E_MACH && e.player == m && e.active)
}

/// Overpower の制限（CanBlock、CardDictionary.php:1678-1690、IsOverpowerActive CombatChain.php:1509-1521、DoesEffectGrantsOverpower
/// :3667-3675、NumActionsBlocking CoreLogic.php:1810-1824）: 手番の Machinations の効果が今の攻撃に当たっていて、種類 A・AA の
/// カードが 1 枚以上防御していれば、A・AA のカードではもうブロックできない。
pub fn overpower_blocks(g: &Game) -> bool {
    let m = g.main;
    g.n_chain > 0
        && g.eff[..g.n_eff as usize].iter().any(|e| e.id == E_MACH && e.player == m && e.active)
        && g.chain[1..g.n_chain as usize].iter().any(|c| c.from != F_EQUIP && matches!(ci(c.card).ty, TY_ACTION | TY_ATTACK))
}

/// ヒット時（攻撃のカード自身）: Seven Sin Nebula は HeroHitTrigger（IARCards.php:1658-1664、CardLogic.php:861-865）。
pub fn hit_effects(g: &mut Game, hero: bool) {
    if !hero || g.n_chain == 0 {
        return;
    }
    let a = g.chain[0];
    if a.card == SEVEN_SIN_NEBULA && a.from == F_EQUIP {
        g.add_layer(Layer { kind: LK_TRIGGER, player: g.main, card: a.card, ability: TR_VF_HIT, ..Default::default() });
    }
}

pub fn process_trigger(g: &mut Game, l: Layer) {
    if l.card == SEVEN_SIN_NEBULA {
        viserai::play_runechant(g, l.player, 1);
    }
}

/// MainCharacterEndTurnAbilities（CharacterAbilities.php:337-339、FinalizeTurn NetworkingLibraries.php:2502）: 手番の Creepers は、
/// このターンに与えた秘術ダメージ（CS_ArcaneDamageDealt）がカウンターの数より少なければ壊れる。
pub fn end_turn(g: &mut Game) {
    let m = g.main;
    let ml = m as usize;
    let mut i = 0;
    while i < g.p[ml].n_chr as usize {
        let e = g.p[ml].chr[i];
        if e.card == SPELLBOUND_CREEPERS && e.status != 0 && (g.p[ml].arc_dealt as u16) < e.counters as u16 {
            g.destroy_character(m, i);
            continue;
        }
        i += 1;
    }
}

pub fn exec_op(_g: &mut Game, _f: Frame, last: Lr) -> Ret {
    Ret::Static(last)
}
