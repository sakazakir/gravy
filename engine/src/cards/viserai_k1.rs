//! v3 担当 B（viserai_k1）: Runeblade の攻撃と Runechant を作るカード。
//!
//! カード: Gloomblade（Cullingsong 赤・Demonbound 赤青・Bloodfrenzy 赤青・Bloodsong 赤・Plundersong 赤・Sinspeaker 赤）、
//! Swarming Gloomveil 赤、Mordred Tide 赤、Read the Runes 赤、Revel in Runeblood 赤、Malefic Incantation 赤黄、
//! Spellblade Assault 青黄。
//! （Runechant of Lust 黄・Sonata Fantasmia 青は未実装: 報告を見よ）
//!
//! - Usurp（IARShared.php:22-76）: Gloomblade を（起動でなく）出すとき、Runechant（どちらのでも）があれば 1 枚を「奪う」。
//!   選択肢は (持ち主, カード) ごとに 1 つ。このプールで Runechant を作るのは Viserai 側だけで、Runechant of Lust は未実装なので
//!   選択肢はいつも「自分の Runechant」1 つで、聞かずに決まる（PASSPARAMETER）。UsurpAwait は、その Runechant の誘発の層
//!   （AuraPlayAbilities で積まれたばかり）を打ち消し、Runechant を壊し、CS_AdditionalCosts を "USURPED" にする。
//!   エンジンは層の uid を持たないので、層に USURPED の印（`Layer.uid = USURPED`）を書き、Runechant の誘発の層を 1 つ消す。
//! - Gloomblade は usurp したら「この攻撃 +2」（効果の名前はカード ID、CombatEffectActive 真）。追放から（表向きなら）プレイできる
//!   （PlayableFromBanish 真。levia_k2 の追放からのプレイの許可 Pay_resources）。
//!
//! 根拠（Talishar、/tmp/Talishar_b のコミット b34ad12b）は各関数のコメントに ファイル:行 で書く。
//! 番号（COMMON.md）: DQ の操作 OP_ 182..=195、効果 E_ 136..=155。
#![allow(unused_imports)]

use super::*;

pub use crate::effects::viserai_k1::*; // 今ターンの効果の ID（E_*）は宣言表 src/effects.rs

// ---- 決定キューの操作（182..=195）----
/// Usurp: 自分の Runechant を 1 つ奪う（UsurpAwait、IARShared.php:61-76）。選択肢が 1 つなので聞かない
pub const OP_VK1_USURP: u8 = 182;
/// BanishFromHand（IARShared.php:155-161）: MultiZoneIndices MYHAND → ChooseMultiZone（may なし）
pub const OP_VK1_HAND_OPTS: u8 = 183;
/// MZRemoveAndBanish（AwaitEffects.php:233-243。from HAND、表向き、banisher = 選んだ側）
pub const OP_VK1_HAND_BANISH: u8 = 184;
/// BanishFromArsenal（IARShared.php:163-167）: MultiZoneIndices MYARS → ChooseMultiZone
pub const OP_VK1_ARS_OPTS: u8 = 185;
/// MZRemoveAndBanish（from ARS）
pub const OP_VK1_ARS_BANISH: u8 = 186;
/// Bloodsong: SetTargets THEIRAURAS（may）→ AddTrigger（IARCards.php:2762-2769）
pub const OP_VK1_BSONG_OPTS: u8 = 187;
/// AddTrigger（ONHITEFFECT、対象 = 選んだオーラの位置）
pub const OP_VK1_BSONG_TRIG: u8 = 188;

#[inline]
pub fn is_my_op(op: u8) -> bool {
    (182..=194).contains(&op) // 195 は v11_k3 の範囲と重なるので使わない
}

/// 層の uid に書く USURPED の印（カードの層の uid は他で使わない）。
pub const USURPED: u16 = 0xFFF0;

/// 誘発の引数（Layer.ability）: ヒット時（ONHITEFFECT）
pub const TR_VK1_HIT: u8 = 1;

/// このモジュールの class state・オーラの状態（Player.vk1）。
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct State {
    /// CS_NumAuras（このターンに出した・作ったオーラの数。AuraAbilities.php:161-164、NetworkingLibraries.php:3068-3069）
    pub num_auras: u8,
    /// CS_NumNonAttackCards（NetworkingLibraries.php:3091-3092）
    pub naa: u8,
    /// CS_NumAttackCards（出した・ブロックした攻撃アクションカード。NetworkingLibraries.php:3122-3123）
    pub aa: u8,
    /// CS_DamageDealtToOpponent（FinalizeDamage、CoreLogic.php:853）
    pub dealt_opp: u8,
    /// Malefic Incantation のオーラの状態（オーラの並びで k 番目の Malefic）。下 4 ビット = verse カウンター、ビット 7 = このターンに使った
    /// （AuraNumUses 1。AuraEndTurnCleanup で戻る）
    pub mal: [u8; 4],
}

pub const MAL_USED: u8 = 0x80;

#[inline]
pub fn is_mine(c: CardId) -> bool {
    family(c) == FAM_VISERAI_K1
}

#[inline]
pub fn is_my_effect(id: u8) -> bool {
    (136..=155).contains(&id)
}

/// ターンの始め（ResetMainClassState、両者）と AuraEndTurnCleanup（NetworkingLibraries.php:2559、AuraAbilities.php:1269-1278）。
pub fn reset_turn(p: &mut Player) {
    let s = &mut p.vk1;
    s.num_auras = 0;
    s.naa = 0;
    s.aa = 0;
    s.dealt_opp = 0;
    for m in s.mal.iter_mut() {
        *m &= !MAL_USED;
    }
}

/// Gloomblade（Usurp と「usurp したら +2」と PlayableFromBanish）。
#[inline]
pub fn is_gloomblade(c: CardId) -> bool {
    matches!(
        c,
        CULLINGSONG_GLOOMBLADE_RED
            | DEMONBOUND_GLOOMBLADE_RED
            | DEMONBOUND_GLOOMBLADE_BLUE
            | BLOODFRENZY_GLOOMBLADE_RED
            | BLOODFRENZY_GLOOMBLADE_BLUE
            | BLOODSONG_GLOOMBLADE_RED
            | PLUNDERSONG_GLOOMBLADE_RED
            | SINSPEAKER_GLOOMBLADE_RED
    )
}

/// PlayableFromBanish が常に真のカード（IARCards.php の各 class）。
#[inline]
pub fn playable_from_banish(c: CardId) -> bool {
    is_gloomblade(c)
}

fn usurp_effect(c: CardId) -> u8 {
    match c {
        CULLINGSONG_GLOOMBLADE_RED => E_CULL,
        DEMONBOUND_GLOOMBLADE_RED => E_DEMON_R,
        DEMONBOUND_GLOOMBLADE_BLUE => E_DEMON_B,
        BLOODFRENZY_GLOOMBLADE_RED => E_BFRENZY_R,
        BLOODFRENZY_GLOOMBLADE_BLUE => E_BFRENZY_B,
        BLOODSONG_GLOOMBLADE_RED => E_BSONG,
        PLUNDERSONG_GLOOMBLADE_RED => E_PLUNDER,
        _ => E_SINSPEAK,
    }
}

/// CleanUpCombatEffects で消えるか（CombatEffectActive）。Gloomblade の +2 は真。Swarming・Mordred・Revel は攻撃の効果ではない。
pub fn combat_effect_active(id: u8) -> bool {
    matches!(id, E_CULL | E_DEMON_R | E_DEMON_B | E_BFRENZY_R | E_BFRENZY_B | E_BSONG | E_PLUNDER | E_SINSPEAK)
}

/// Mordred Tide: Runechant を作る数に効果の数を足す（AuraAbilities.php:93）。
#[inline]
pub fn runechant_bonus(g: &Game, p: u8) -> u8 {
    if g.n_eff == 0 {
        return 0;
    }
    g.eff[..g.n_eff as usize].iter().filter(|e| e.id == E_MORDRED && e.player == p).count() as u8
}

// ======================= 支払い =======================
/// PayAdditionalCosts（NetworkingLibraries.php:3132）: Gloomblade の Usurp（IARShared.php:22-59）。起動（IsActivated）でないとき。
pub fn pay_additional_costs(g: &mut Game, card: CardId, from: u8) {
    if !is_gloomblade(card) || from == F_PLAY || from == F_EQUIP {
        return;
    }
    let p = g.current;
    if viserai::num_runechants(g, p) == 0 {
        return; // 相手の Runechant はこのプールでは作られない（相手が Viserai でない）
    }
    g.add_dq(OP_VK1_USURP, p, 0, true);
}

/// PlayCard の支払いの後（AuraPlayAbilities の後半、AuraAbilities.php:1556-1571）: Malefic Incantation の誘発（Runechant の誘発の後）。
/// あわせて class state を数える（NetworkingLibraries.php:3068-3069・3091-3092・3122-3123。PlayCard の同じ回の中なので時刻は同じ）。
pub fn card_play_triggers(g: &mut Game, card: CardId, from: u8) {
    let p = g.current;
    let pl = p as usize;
    let info = ci(card);
    let activated = from == F_PLAY || from == F_EQUIP;
    if !activated {
        if info.sub == SUB_AURA {
            g.p[pl].vk1.num_auras = g.p[pl].vk1.num_auras.saturating_add(1);
        }
        let at = resolved_ability_type(g, card, from, 0);
        if info.ty == TY_ACTION && at != AT_I {
            g.p[pl].vk1.naa = g.p[pl].vk1.naa.saturating_add(1);
        }
        if info.ty == TY_ATTACK && at == AT_AA {
            g.p[pl].vk1.aa = g.p[pl].vk1.aa.saturating_add(1);
        }
    }
    // Malefic: 種類 AA のカード（能力の種類が "" か AA）で、使える回数が残っている（auras[i+5] > 0）
    if info.ty != TY_ATTACK || activated || resolved_ability_type(g, card, from, 0) != AT_AA {
        return;
    }
    let n = malefic_count(g, p);
    if n == 0 {
        return;
    }
    // オーラの並びの後ろから（AuraAbilities.php:1557）
    for k in (0..n).rev() {
        let m = g.p[pl].vk1.mal[k];
        if m & MAL_USED != 0 {
            continue;
        }
        g.p[pl].vk1.mal[k] |= MAL_USED;
        let c = malefic_card(g, p, k);
        g.add_layer(Layer { kind: LK_TRIGGER, player: p, card: c, idx: k as u8, ..Default::default() });
    }
}

#[inline]
fn is_malefic(c: CardId) -> bool {
    matches!(c, MALEFIC_INCANTATION_RED | MALEFIC_INCANTATION_YELLOW)
}

fn malefic_count(g: &Game, p: u8) -> usize {
    g.p[p as usize].auras.as_slice().iter().filter(|&&c| is_malefic(c)).count().min(4)
}

/// k 番目の Malefic のオーラの位置。
fn malefic_pos(g: &Game, p: u8, k: usize) -> Option<usize> {
    g.p[p as usize].auras.as_slice().iter().enumerate().filter(|(_, &c)| is_malefic(c)).nth(k).map(|(i, _)| i)
}

fn malefic_card(g: &Game, p: u8, k: usize) -> CardId {
    malefic_pos(g, p, k).map_or(MALEFIC_INCANTATION_RED, |i| g.p[p as usize].auras.c[i])
}

/// オーラの位置 i が場を離れる前に呼ぶ（Malefic の状態を詰める）。levia_k3 の Violent Gusto のバウンスからも呼ぶ。
pub fn on_aura_removed(g: &mut Game, p: u8, i: usize) {
    let pl = p as usize;
    if i >= g.p[pl].auras.len() || !is_malefic(g.p[pl].auras.c[i]) {
        return;
    }
    let k = g.p[pl].auras.as_slice()[..i].iter().filter(|&&c| is_malefic(c)).count();
    if k < 4 {
        let s = &mut g.p[pl].vk1.mal;
        s.copy_within(k + 1.., k);
        s[3] = 0;
    }
    // 待っている Malefic の誘発（Layer.idx = 何番目の Malefic か）を詰める。Talishar は誘発をオーラの uid で引くので、
    // 場を離れた Malefic の誘発は何もしない（SearchAurasForUniqueID が -1）
    for l in g.layers[..g.n_layers as usize].iter_mut() {
        if l.kind == LK_TRIGGER && l.player == p && is_malefic(l.card) {
            if l.idx as usize == k {
                l.idx = 0xFF;
            } else if l.idx as usize > k && l.idx != 0xFF {
                l.idx -= 1;
            }
        }
    }
}

// ======================= 解決 =======================
/// PlayAbility（手札・アーセナル・追放から）。
pub fn play_ability(g: &mut Game, l: Layer) {
    let p = l.player;
    let pl = p as usize;
    match l.card {
        c if is_gloomblade(c) => {
            // if ($additionalCosts == "USURPED") AddCurrentTurnEffect（IARCards.php の各 PlayAbility）
            if l.uid == USURPED {
                g.add_effect(usurp_effect(c), p, 0);
                // この攻撃に当たる（EffectPowerModifier 2、CombatEffectActive 真）
                if g.n_chain > 0 && g.chain[0].card == c {
                    g.chain[0].pow_mod += 2;
                    let n = g.n_eff as usize;
                    g.eff[n - 1].active = true;
                }
            }
            super::viserai_k::sinspeaker_play(g, l); // v3 担当 K: Sinspeaker の追放からの攻撃時の誘発
        }
        // ARCRuneblade.php:40-42
        SPELLBLADE_ASSAULT_BLUE | SPELLBLADE_ASSAULT_YELLOW => viserai::play_runechant(g, p, 2),
        // ARCRuneblade.php:54
        READ_THE_RUNES_RED => viserai::play_runechant(g, p, 3),
        // ARCRuneblade.php:16-18
        MORDRED_TIDE_RED => g.add_effect(E_MORDRED, p, 0),
        // EVRShared.php:338-341: このターンに非アタックアクションを 2 枚以上（これを含む）と攻撃アクションを 1 枚以上出していれば 4 枚
        REVEL_IN_RUNEBLOOD_RED => {
            if g.p[pl].vk1.naa > 1 && g.p[pl].vk1.aa > 0 {
                viserai::play_runechant(g, p, 4);
            }
            g.add_effect(E_REVEL, p, 0);
        }
        // オーラは場に出た（resolve_permanent）。verse カウンター（AuraPlayCounters、AuraAbilities.php:415-437）と使える回数 1
        MALEFIC_INCANTATION_RED | MALEFIC_INCANTATION_YELLOW => {
            let n = malefic_count(g, p);
            if n > 0 && n <= 4 {
                g.p[pl].vk1.mal[n - 1] = if l.card == MALEFIC_INCANTATION_RED { 3 } else { 2 };
            }
        }
        _ => {}
    }
}

/// 攻撃のカード自身のパワーの修正: Swarming Gloomveil はこのターンにオーラを 2 つ以上出していれば +1（CombatChain.php:241-242）。
pub fn attack_power_mod(g: &Game) -> i16 {
    let a = g.chain[0];
    if a.card == SWARMING_GLOOMVEIL_RED && a.from != F_PLAY && a.from != F_EQUIP && g.p[g.main as usize].vk1.num_auras >= 2 {
        1
    } else {
        0
    }
}

/// DoesAttackHaveGoAgain: Swarming Gloomveil（CoreLogic.php:2665-2669: オーラを出していれば）、
/// Bloodfrenzy（IARCards.php:6544-6547: このターンに相手にダメージを与えていれば）。
pub fn attack_go_again(g: &Game, a: ChainCard) -> bool {
    if a.from == F_PLAY || a.from == F_EQUIP {
        return false;
    }
    let s = &g.p[g.main as usize].vk1;
    match a.card {
        SWARMING_GLOOMVEIL_RED => s.num_auras > 0,
        BLOODFRENZY_GLOOMBLADE_RED | BLOODFRENZY_GLOOMBLADE_BLUE => s.dealt_opp > 0,
        _ => false,
    }
}

/// ヒット時（ヒーローに当たったとき。HeroHitTrigger、CardLogic.php:861-865）。
pub fn hit_effects(g: &mut Game, hero: bool) {
    if !hero || g.n_chain == 0 {
        return;
    }
    let a = g.chain[0];
    if a.from == F_PLAY || a.from == F_EQUIP {
        return;
    }
    let m = g.main;
    match a.card {
        CULLINGSONG_GLOOMBLADE_RED | PLUNDERSONG_GLOOMBLADE_RED => {
            g.add_layer(Layer { kind: LK_TRIGGER, player: m, card: a.card, ability: TR_VK1_HIT, ..Default::default() });
        }
        // CardLogic.php:1224-1228: このターンにオーラを 3 つ以上出していれば
        SWARMING_GLOOMVEIL_RED if g.p[m as usize].vk1.num_auras >= 3 => {
            g.add_layer(Layer { kind: LK_TRIGGER, player: m, card: a.card, ability: TR_VK1_HIT, ..Default::default() });
        }
        // IARCards.php:2762-2771: 対象（相手のオーラ、may）を選んでから誘発を積む
        BLOODSONG_GLOOMBLADE_RED => {
            g.add_dq(OP_VK1_BSONG_OPTS, m, 0, false);
            g.add_dq(OP_VK1_BSONG_TRIG, m, 0, true);
        }
        _ => {}
    }
}

/// 誘発の解決。
pub fn process_trigger(g: &mut Game, l: Layer) {
    let p = l.player;
    let o = 1 - p;
    match (l.card, l.ability) {
        (SINSPEAKER_GLOOMBLADE_RED, super::viserai_k::TR_VK_SINSPEAK) => super::viserai_k::sinspeaker_trigger(g, l), // v3 担当 K
        // IARCards.php:3602-3605: 相手が手札を 1 枚追放する（BanishFromHand。GAINACTIONPOINTS は相手のターンでないので何もしない）
        (CULLINGSONG_GLOOMBLADE_RED, TR_VK1_HIT) => {
            g.add_dq(OP_VK1_HAND_OPTS, o, 0, false);
            g.add_dq(OP_VK1_HAND_BANISH, o, 0, true);
        }
        // IARCards.php:4086-4089: 相手がアーセナルを 1 枚追放する
        (PLUNDERSONG_GLOOMBLADE_RED, TR_VK1_HIT) => {
            g.add_dq(OP_VK1_ARS_OPTS, o, 0, false);
            g.add_dq(OP_VK1_ARS_BANISH, o, 0, true);
        }
        // EVRShared.php:598-600
        (SWARMING_GLOOMVEIL_RED, TR_VK1_HIT) => g.add_effect(E_SWARM, o, 0),
        // IARCards.php:2774-2778: 対象のオーラを追放（トークンは消える）
        (BLOODSONG_GLOOMBLADE_RED, TR_VK1_HIT) => {
            let i = l.target as usize;
            let ol = o as usize;
            if i < g.p[ol].auras.len() {
                let c = g.p[ol].auras.c[i];
                on_aura_removed(g, o, i);
                g.p[ol].auras.remove(i);
                if ci(c).ty != TY_TOKEN {
                    let pow = levia::modified_power(g, c, o);
                    g.banish_card(c, o, F_NONE, BM_NONE, p, pow);
                }
            }
        }
        // Malefic（CardLogic.php:3538-3547）: カウンターを 1 つ取り除き Runechant を作る。0 なら壊す（墓地へ）
        (MALEFIC_INCANTATION_RED | MALEFIC_INCANTATION_YELLOW, _) => {
            let k = l.idx as usize;
            let Some(i) = malefic_pos(g, p, k) else { return };
            let pl = p as usize;
            let ctr = (g.p[pl].vk1.mal[k] & 0x0F).saturating_sub(1);
            g.p[pl].vk1.mal[k] = g.p[pl].vk1.mal[k] & MAL_USED | ctr;
            viserai::play_runechant(g, p, 1);
            if ctr == 0 {
                let c = g.p[pl].auras.c[i];
                on_aura_removed(g, p, i);
                g.p[pl].auras.remove(i);
                g.add_graveyard(c, p, false);
            }
        }
        _ => {}
    }
}

/// BeginEndPhaseEffects（CurrentEffectAbilities.php:2287-2300）: Revel in Runeblood は手番側に Runechant があれば、効果の持ち主の
/// Runechant を全部壊す（DestroyAllThisAura）。
pub fn begin_end_phase_effects(g: &mut Game) {
    let m = g.main;
    for k in 0..g.n_eff as usize {
        let e = g.eff[k];
        if e.id != E_REVEL {
            continue;
        }
        if viserai::num_runechants(g, m) > 0 {
            let pl = e.player as usize;
            let mut i = g.p[pl].auras.len();
            while i > 0 {
                i -= 1;
                if g.p[pl].auras.c[i] == RUNECHANT {
                    g.p[pl].auras.remove(i);
                }
            }
        }
    }
}

/// TAKEARCANE（GameLogic.php:1901）: Swarming Gloomveil の効果を受けたプレイヤーへの秘術ダメージは防げない（CoreLogic.php:713-714）。
#[inline]
pub fn arcane_unpreventable(g: &Game, target: u8) -> bool {
    g.n_eff > 0 && g.has_effect(E_SWARM, target)
}

// ======================= 決定キューの操作 =======================
pub fn exec_op(g: &mut Game, f: Frame, last: Lr) -> Ret {
    let p = f.player;
    let pl = p as usize;
    match f.op {
        OP_VK1_USURP => {
            // UsurpAwait: 最初の Runechant を壊し、その誘発の層を打ち消す（Stack.php:209-220 の Negate = 層を取り除く）
            if let Some(k) = g.p[pl].auras.find(RUNECHANT) {
                g.p[pl].auras.remove(k);
            }
            let n = g.n_layers as usize;
            if let Some(i) = (0..n).find(|&i| {
                let l = g.layers[i];
                (l.kind == LK_TRIGGER || l.kind == LK_PRETRIGGER) && l.card == RUNECHANT && l.player == p
            }) {
                g.layers.copy_within(i + 1..n, i);
                g.n_layers -= 1;
            }
            g.p[pl].usurps = g.p[pl].usurps.saturating_add(1); // IncrementClassState CS_UsurpedThisTurn（IARShared.php:75）
            // CS_AdditionalCosts = "USURPED"（層の additionalCosts になる）
            let (c, fr) = (g.pend_card, g.pend_from);
            if let Some(l) = g.layers[..g.n_layers as usize].iter_mut().find(|l| l.kind == LK_CARD && l.card == c && l.from == fr && l.player == p) {
                l.uid = USURPED;
            }
            Ret::Static(last)
        }
        OP_VK1_HAND_OPTS => {
            let n = g.p[pl].hand.len();
            if n == 0 {
                return Ret::Static(Lr::Pass);
            }
            g.n_opts = 0;
            for i in 0..n {
                push_opt(g, Z_MYHAND, i);
            }
            prompt(g, PH_CHOOSEMZ, CULLINGSONG_GLOOMBLADE_RED)
        }
        OP_VK1_HAND_BANISH => {
            let Lr::Mz(Z_MYHAND, i) = last else { return Ret::Static(Lr::Pass) };
            let i = i as usize;
            if i >= g.p[pl].hand.len() {
                return Ret::Static(Lr::Pass);
            }
            // MZBanish（"HAND,-,-,player"）→ MZRemove: 表向き、banisher は選んだ側
            let c = g.p[pl].hand.remove(i);
            g.kn_hand_public(p, c);
            let pow = levia::modified_power(g, c, p);
            g.banish_card(c, p, F_HAND, BM_NONE, p, pow);
            Ret::Static(last)
        }
        OP_VK1_ARS_OPTS => {
            if g.p[pl].arsenal == 0 {
                return Ret::Static(Lr::Pass);
            }
            g.n_opts = 0;
            push_opt(g, Z_MYARS, 0);
            prompt(g, PH_CHOOSEMZ, PLUNDERSONG_GLOOMBLADE_RED)
        }
        OP_VK1_ARS_BANISH => {
            let c = g.p[pl].arsenal;
            if c == 0 {
                return Ret::Static(Lr::Pass);
            }
            g.p[pl].arsenal = 0;
            g.p[pl].arsenal_up = false;
            g.kn_hand_public(p, c);
            let pow = levia::modified_power(g, c, p);
            g.banish_card(c, p, F_ARS, BM_NONE, p, pow);
            Ret::Static(last)
        }
        OP_VK1_BSONG_OPTS => {
            let o = 1 - pl;
            let n = g.p[o].auras.len();
            if n == 0 {
                return Ret::Static(Lr::Pass);
            }
            g.n_opts = 0;
            for i in 0..n {
                push_opt(g, levia_k3::Z_K3, i);
            }
            prompt(g, PH_MAYCHOOSEMZ, BLOODSONG_GLOOMBLADE_RED)
        }
        OP_VK1_BSONG_TRIG => {
            let Lr::Mz(_, i) = last else { return Ret::Static(Lr::Pass) };
            g.add_layer(Layer { kind: LK_TRIGGER, player: p, card: BLOODSONG_GLOOMBLADE_RED, ability: TR_VK1_HIT, target: i, ..Default::default() });
            Ret::Static(last)
        }
        _ => {
            debug_assert!(false, "unknown viserai_k1 op {}", f.op);
            Ret::Static(last)
        }
    }
}
