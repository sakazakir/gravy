//! v3 担当 L（3 回目）: Levia 側のカード。
//!
//! カード: Consuming Appetite（黄、windup。能力の部分は levia_k1 の「能力か攻撃かを選ぶカード」）、Nourishing Emptiness（赤）、
//! Swing Big（赤）と、Swing Big が相手に作らせるトークン Quicken（オーラ）。
//! 未実装・違いは TODO.md の「v3 L」。
//!
//! 根拠（Talishar、コミット b34ad12b）は各関数のコメントに ファイル:行 で書く。
//! 番号の割り当て（/tmp/vk/COMMON3.md）: DQ の操作 OP_ 135..=139・68・69・129・149（今は使わない）、効果 E_ 246..=255、フェイズ 40・41（使わない）。
#![allow(unused_imports)]

use super::*;

// ---- 今ターンの効果（E_*、範囲 246〜255）----
pub use crate::effects::viserai_l::*; // 宣言表 src/effects.rs

/// このモジュールの処理を呼ぶ印（Game.feat のビット）。game.rs の FT_* と他の担当のビット（K5 1 << 24、I 1 << 28）と重ならない上の方。
/// 親が取り込むときに並べ直してよい。
pub const FT_VISERAI_L: u32 = 1 << 30;

// ---- 誘発の引数（Layer.ability。カードで区別するので値は何でもよい）----
/// Nourishing Emptiness のヒット時の誘発（ONHITEFFECT）
const TR_L_HIT: u8 = 1;

/// Swing Big の効果の uid: 下位 8 ビット = その攻撃のリンクの番号 + 1、SWING_HIT = そのリンクでダメージを与えた。
const SWING_HIT: u16 = 0x100;

#[inline]
pub fn is_mine(c: CardId) -> bool {
    family(c) == FAM_VISERAI_L // data/card_family.txt の [viserai_l]
}

#[inline]
pub fn is_my_effect(id: u8) -> bool {
    (246..=255).contains(&id)
}

/// CleanUpCombatEffects で消えるか（IsCombatEffectActive かつ持続でない）。
/// - Consuming Appetite: CombatEffectActive は「攻撃が Blasmophet, the Insatiable Hunger」だが IsCombatEffectPersistent が真
///   （IARCards.php:4636-4648）なので消えない → 偽。
/// - Quicken: CombatEffectActive は常に真（WTRCards.php:2083-2085）。
/// - Nourishing Emptiness（知性）・Swing Big: CombatEffectActive の case が無い（偽）。
pub fn combat_effect_active(_g: &Game, id: u8) -> bool {
    id == E_QUICKEN
}

// ======================= 合法手 =======================
/// 手札・アーセナルのカード（この担当のカード）をプレイできるか。他のカードは None。
pub fn hand_playable(g: &Game, p: u8, c: CardId, phase: u8, main_ok: bool, from: u8, strict: bool) -> Option<bool> {
    if !is_mine(c) {
        return None;
    }
    if levia_k1::modal(c) {
        return levia_k1::hand_playable(g, p, c, phase, main_ok, from, strict); // Consuming Appetite（windup、"I,AA"）
    }
    let info = ci(c);
    let excl = if from == F_HAND { c } else { 0 };
    let afford = |cost: i8| !strict || super::affordable(g, p, cost, excl);
    Some(match info.ty {
        TY_ATTACK => main_ok && afford(info.cost - levia::cost_reduction(g, p, c, from)),
        _ => false,
    })
}

/// Consuming Appetite の効果があるか（AbilityType の "AA"、CardDictionary.php:1176-1178。AllyAttackCosts・AllyAbilityRestricted・
/// PayAllyAbilityAdditionalCosts も同じ条件、AllyAbilities.php:688-721）。
#[inline]
pub fn appetite_active(g: &Game, p: u8) -> bool {
    g.eff[..g.n_eff as usize].iter().any(|e| e.id == E_APPETITE && e.player == p)
}

/// 場の Blasmophet, the Insatiable Hunger を攻撃として起動できるか（Consuming Appetite の効果があるときだけ能力の種類が "AA"。
/// それ以外は "" で起動できない）。タップしていれば AllyAbilityRestricted（ally_playable が先に見る）。
#[inline]
pub fn hunger_can_attack(g: &Game, p: u8) -> bool {
    g.feat & FT_VISERAI_L != 0 && appetite_active(g, p)
}

/// PayAllyAbilityAdditionalCosts（AllyAbilities.php:698-708、NetworkingLibraries.php:4028-4030）: Appetite の効果があれば
/// Hunger をタップする（TapForCost）。status は 2 のまま（記録 /tmp/vk/rec_l0 g9701 #6 で Talishar の ally_state が [hunger, 2, 6, 1]）。
pub fn pay_hunger(g: &mut Game, p: u8, i: usize) {
    if i < g.p[p as usize].n_allies as usize && appetite_active(g, p) {
        g.p[p as usize].allies[i].tapped = true;
        g.p[p as usize].allies[i].status = 2;
    }
}

// ======================= Dominate（Nourishing Emptiness）=======================
/// 墓地（表向き）に攻撃アクションカードが無い（SearchDiscard($mainPlayer, "AA") == ""。裏向きは数えない: Search.php:215）。
#[inline]
fn no_aa_in_grave(g: &Game, p: u8) -> bool {
    let gr = &g.p[p as usize].grave;
    !gr.as_slice().iter().enumerate().any(|(i, &c)| !gr.is_down(i) && ci(c).ty == TY_ATTACK)
}

/// IsDominateActive（CombatChain.php:1469-1507）: 攻撃が Nourishing Emptiness で、手番の墓地に攻撃アクションカードが無い
/// （CanHaveDominate、CardDictionary.php:4517-4518。null でない値を返すのでキャッシュは見ない）。Fearless Confrontation の効果
/// （手番）があれば無い（CombatChain.php:1474）。
pub fn dominate_active(g: &Game) -> bool {
    if g.n_chain == 0 {
        return false;
    }
    let a = g.chain[0];
    let m = g.main;
    a.card == NOURISHING_EMPTINESS_RED
        && a.from != F_PLAY
        && a.from != F_EQUIP
        && no_aa_in_grave(g, m)
        && !g.eff[..g.n_eff as usize].iter().any(|e| e.id == E_FEARLESS && e.player == m)
}

/// CanBlock の dominate（CardDictionary.php:1680・1684）: dominate があり、手札から 1 枚以上防御していれば、手札からはもう防御できない
/// （NumDefendedFromHand、CoreLogic.php:1788-1792）。
pub fn dominate_blocks(g: &Game) -> bool {
    dominate_active(g) && g.chain[1..g.n_chain as usize].iter().any(|c| c.from == F_HAND)
}

/// IsPlayable の dominate（CardDictionary.php:1831-1833）: 手札の防御リアクション（能力の種類に I を含むもの = Shelter from the Storm を除く）は、
/// dominate があって手札から 1 枚以上防御していれば出せない。Talishar はキャッシュ（CachedDominateActive・CachedNumDefendedFromHand、
/// CacheCombatResult の時点の値）と今の値の両方を見るが、ここでは今の値だけ（TODO.md）。
pub fn dr_dominated(g: &Game, c: CardId, from: u8) -> bool {
    from == F_HAND && ci(c).ty == TY_DR && c != SHELTER_FROM_THE_STORM_RED && dominate_blocks(g)
}

// ======================= 解決 =======================
/// PlayAbility（手札・アーセナルからのプレイ）。
pub fn play_ability(g: &mut Game, l: Layer) {
    let p = l.player;
    if l.card == SWING_BIG_RED && g.is_hero_attack_target() {
        // EVRShared.php:187-191: ヒーローを攻撃していれば効果（リンクの番号を uid に持つ）
        g.add_effect(E_SWING, p, g.links as u16 + 1);
    }
}

/// ヒット時（攻撃のカード自身。AddOnHitTrigger、CardLogic.php:1032-1036）: Nourishing Emptiness は墓地に攻撃アクションカードが
/// 無ければ AnyHitTrigger（ヒーローでも Ally でも）。
pub fn hit_effects(g: &mut Game) {
    if g.n_chain == 0 {
        return;
    }
    let a = g.chain[0];
    if a.card == NOURISHING_EMPTINESS_RED && a.from != F_PLAY && a.from != F_EQUIP && no_aa_in_grave(g, g.main) {
        g.add_layer(Layer { kind: LK_TRIGGER, player: g.main, card: a.card, ability: TR_L_HIT, ..Default::default() });
    }
}

/// 誘発の解決。
pub fn process_trigger(g: &mut Game, l: Layer) {
    let p = l.player;
    match l.card {
        // MONGeneric.php:78: まだ墓地に攻撃アクションカードが無ければ AddCurrentTurnEffectFromCombat（知性 +1）
        NOURISHING_EMPTINESS_RED => {
            if no_aa_in_grave(g, g.main) {
                let n = g.n_eff_cc as usize;
                if n < g.eff_cc.len() {
                    g.eff_cc[n] = Effect { id: E_NOURISH, player: g.main, uid: 0, active: false };
                    g.n_eff_cc += 1;
                }
            }
        }
        // WTRCards.php:2073-2078: Quicken を 1 つ壊し、効果（今の攻撃に go again）
        QUICKEN => {
            let pl = p as usize;
            if let Some(k) = g.p[pl].auras.find(QUICKEN) {
                g.p[pl].auras.remove(k);
            }
            g.add_effect(E_QUICKEN, p, 0);
        }
        _ => {}
    }
}

/// 手番の終わりに引く枚数の修正（CurrentEffectIntellectModifier、CurrentEffectAbilities.php:1936-1960: 手番の
/// Nourishing Emptiness の効果 1 つにつき +1）。
pub fn intellect_mod(g: &Game) -> usize {
    let m = g.main;
    g.eff[..g.n_eff as usize].iter().filter(|e| e.id == E_NOURISH && e.player == m).count()
}

/// DoesAttackHaveGoAgain（CurrentEffectGrantsGoAgain、CurrentEffectAbilities.php:1717-1735）: 手番の効果のうち
/// Quicken（常に）と Consuming Appetite（攻撃が Blasmophet, the Insatiable Hunger のとき。IARCards.php:4631-4638）。
pub fn attack_go_again(g: &Game) -> bool {
    let m = g.main;
    let a = g.chain[0];
    let hunger = a.card == BLASMOPHET_THE_INSATIABLE_HUNGER && a.from == F_PLAY;
    g.eff[..g.n_eff as usize].iter().any(|e| e.player == m && (e.id == E_QUICKEN || (e.id == E_APPETITE && hunger)))
}

/// チェインのリンクが解決したとき（chainLinkSummary の DamageDealt、NetworkingLibraries.php:2151）: Swing Big のリンクで
/// ダメージを与えたかをそのリンクの効果に書く。
pub fn chain_link_resolved(g: &mut Game) {
    let a = g.chain[0];
    if a.card != SWING_BIG_RED || g.cc_damage <= 0 {
        return;
    }
    let key = g.links as u16 + 1;
    let m = g.main;
    for k in 0..g.n_eff as usize {
        let e = g.eff[k];
        if e.id == E_SWING && e.player == m && e.uid & 0xff == key {
            g.eff[k].uid |= SWING_HIT;
        }
    }
}

/// CombatChainCloseAbilities（Constants.php:625-637 → CombatChain.php:1382-1386）: リンクの順に、チェインに残っている手番の
/// Swing Big（リンクの攻撃）ごとに、手番の Swing Big の効果があれば 1 つ消し（SearchCurrentTurnEffects の remove）、
/// そのリンクで与えたダメージが 0 なら防御側が Quicken を作る（PlayAura）。
/// リンクのダメージはそのリンクの効果から読む（効果の無いリンク = ヒーロー以外を攻撃したリンクは 0 とみなす。TODO.md）。
pub fn combat_chain_closing(g: &mut Game) {
    let n = g.n_past as usize;
    let m = g.main;
    for i in 0..n {
        let c = g.past[i];
        let first_of_link = i == 0 || g.past[i - 1].link != c.link;
        if !first_of_link || !c.still_on_chain || c.card != SWING_BIG_RED || c.player != m {
            continue;
        }
        let key = c.link as u16 + 1;
        let hit = g.eff[..g.n_eff as usize].iter().any(|e| e.id == E_SWING && e.player == m && e.uid & 0xff == key && e.uid & SWING_HIT != 0);
        let Some(k) = g.eff[..g.n_eff as usize].iter().position(|e| e.id == E_SWING && e.player == m) else { continue };
        g.remove_effect_at(k);
        if !hit {
            create_quicken(g, 1 - m);
        }
    }
}

/// PlayAura("quicken", player)（AuraAbilities.php:31-198）: トークンなので CS_NumAuras を数える（:162-166。EffectContext が
/// 相手に作らせるカードでも effectController = player）。
pub fn create_quicken(g: &mut Game, p: u8) {
    let pl = p as usize;
    g.p[pl].auras.push(QUICKEN);
    g.p[pl].vk1.num_auras = g.p[pl].vk1.num_auras.saturating_add(1);
}

/// AuraPlayAbilities の Quicken（WTRCards.php:2062-2071、AuraAbilities.php:1495-1505。オーラの並びの後ろから、Runechant より先に
/// 積む）: 攻撃アクションカード（能力の種類 "" か AA）か武器の攻撃（能力の種類 A 以外）で、能力の種類が I でなければ
/// Quicken 1 つごとに誘発。
pub fn card_play_triggers(g: &mut Game, card: CardId, from: u8) {
    let p = g.current;
    let n = g.p[p as usize].auras.count(QUICKEN);
    if n == 0 {
        return;
    }
    let at = resolved_ability_type(g, card, from, 0);
    let ok = at != AT_I && ((ci(card).ty == TY_ATTACK && at == AT_AA) || (levia::is_weapon(card) && from == F_EQUIP && at != AT_A));
    if !ok {
        return;
    }
    for _ in 0..n {
        g.add_layer(Layer { kind: LK_TRIGGER, player: p, card: QUICKEN, ..Default::default() });
    }
}
