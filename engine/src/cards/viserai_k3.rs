//! v3（Viserai 対 Levia）担当 K3: 汎用・Runeblade の汎用・Shadow のカード。
//!
//! 実装したカード: Fate Foreseen（赤）、Looking for a Scrap（赤・黄・青）、Pull from Beyond（赤。青は levia_k2.rs と同じ処理）、
//! Dam the Shadowake（赤・黄）、Pummel（赤）、Sigil of Suffering（赤）、Command and Conquer（赤）、Overcrowded（青）。
//! 未実装（implemented = false のまま）: Call for Backup、Shelter from the Storm、Painful Passage、Deep Recesses of Existence、
//! Permanent Interment（engine/TODO.md）。
//!
//! 根拠（Talishar、コミット b34ad12b）は各関数のコメントに ファイル:行 で書く。
//! 番号の割り当て: DQ の操作 OP_ 214〜219（割り当ての 214〜229 のうち 220 以上は v11_k4・levia_k3 と重なる）、効果 E_ 181〜200（src/effects.rs の viserai_k3）、誘発の引数 TR_ 214〜219。
#![allow(unused_imports)]

use super::*;

pub use crate::effects::viserai_k3::*; // 今ターンの効果の ID（E_*）は宣言表 src/effects.rs

// ---- 決定キューの操作（214〜229）----
/// OPT のプロンプト（v11_k2 の OP_C_OPT_FIND・OP_C_OPT_DO と組む）。p = プロンプトのカード
pub const OP_VK3_OPT_PROMPT: u8 = 214;
/// Pull from Beyond の Opt の後（IARCards.php:1385-1390）: デッキの上を追放し、色（p = ピッチ値）が合えば Gate to i'Arathael
pub const OP_VK3_PULL: u8 = 215;
/// SPECIFICCARD SIGILOFSUFFERING（DecisionQueueEffects.php:1033-1038）
pub const OP_VK3_SIGIL: u8 = 216;
/// Looking for a Scrap の追加コスト: MULTIZONEINDICES "MYDISCARD:maxAttack=1;minAttack=1" → MAYCHOOSEMULTIZONE（NetworkingLibraries.php:4439-4447）
pub const OP_VK3_SCRAP_OPTS: u8 = 217;
/// MZBANISH "GY,-,<player>" → MZREMOVE → APPENDCLASSSTATE BANISH1ATTACK（層に印）
pub const OP_VK3_SCRAP_DO: u8 = 218;

#[inline]
pub fn is_my_op(op: u8) -> bool {
    // 割り当ては 214..=229 だったが、220..=224 は v11_k4、225..=229 は levia_k3 が使っている。使えるのは 214..=219 だけ
    (214..=219).contains(&op)
}

#[inline]
pub fn is_my_effect(id: u8) -> bool {
    (181..=184).contains(&id) // 185..=195 は viserai_g（2 回目の担当 G）
}

// ---- 誘発の引数（Layer.ability）----
/// Overcrowded の ATTACKTRIGGER（攻撃: Layer.idx = 0、防御: Layer.idx = チェインの位置）
pub const TR_VK3_CROWD: u8 = 214;
/// Command and Conquer の ONHITEFFECT
pub const TR_VK3_CNC_HIT: u8 = 215;
/// Pummel の EFFECTHITEFFECT
pub const TR_VK3_PUMMEL_HIT: u8 = 216;

/// Looking for a Scrap の層の印（CS_AdditionalCosts に BANISH1ATTACK。層の additionalCosts）。手札のカードの層の ability は
/// 普段 AB_NONE で、モーダルでないカードでは読まれない
pub const AB_SCRAP: u8 = 0xA0;

#[inline]
pub fn is_mine(c: CardId) -> bool {
    family(c) == FAM_VISERAI_K3
}

#[inline]
fn is_scrap(c: CardId) -> bool {
    matches!(c, LOOKING_FOR_A_SCRAP_RED | LOOKING_FOR_A_SCRAP_YELLOW | LOOKING_FOR_A_SCRAP_BLUE)
}

// ======================= 合法手 =======================
/// IsDefenseReactionPlayable（CardDictionary.php:3283-3302）の Command and Conquer: 今の攻撃が C&C なら防御リアクションのカードを出せない。
#[inline]
pub fn dr_blocked(g: &Game) -> bool {
    g.n_chain > 0 && g.chain[0].card == COMMAND_AND_CONQUER_RED
}

/// Pummel の制限（IsPlayRestricted、CardDictionary.php:2497-2505）を満たすか: 今のリンクの攻撃が Club・Hammer か、コスト 2 以上の攻撃アクション。
/// CCS_AttackCost は X コストのカードだけが書くので、このプールでは -1 のまま。このプールに Club・Hammer の武器は無い。
#[inline]
fn pummel_ok(g: &Game) -> bool {
    if g.n_chain == 0 {
        return false;
    }
    let a = ci(g.chain[0].card);
    a.ty == TY_ATTACK && a.cost >= 2
}

/// HasPlayableCard の連鎖の今のリンクのカード（AI/PlayerMacros.php:565-570 → IsPlayable("CC")）: 防御に出た Pummel は
/// CanPlayAsInstant（CoreLogic.php:2150）で攻撃側に出せる扱い。呼ぶ側が反応フェイズと手番側を確かめる。
pub fn chain_ar_playable(g: &Game) -> bool {
    pummel_ok(g) && g.chain[..g.n_chain as usize].iter().any(|c| c.card == PUMMEL_RED)
}

/// IsPlayable（この担当のカードで共通の判定と違うもの）。None なら共通の判定。
pub fn hand_playable(g: &Game, p: u8, c: CardId, phase: u8, _main_ok: bool, from: u8, strict: bool) -> Option<bool> {
    match c {
        // 攻撃の反応（AR）: 攻撃側が A ステップ（CardDictionary.php:1950-1951）か、反応フェイズ中の INSTANT（CanPlayAsInstant、
        // CoreLogic.php:2150）。Pummel は今のリンクの攻撃が Club・Hammer か、コスト 2 以上の攻撃アクションのときだけ（CardDictionary.php:2497-2505。
        // CCS_AttackCost は X コストのカードだけが書くので、このプールでは -1 のまま）
        PUMMEL_RED => {
            let window = phase == PH_A || (matches!(phase, PH_M | PH_A | PH_D | PH_INSTANT) && g.is_reaction_phase());
            if p != g.main || !window {
                return Some(false);
            }
            let ok = pummel_ok(g);
            let excl = if from == F_HAND { c } else { 0 };
            Some(ok && (!strict || affordable(g, p, ci(c).cost, excl)))
        }
        _ => None,
    }
}

/// HasAmbush（CardDictionary.php:4556-4563、GeneratedHasAmbush.php）: アーセナルから防御できる。
#[inline]
pub fn has_ambush(c: CardId) -> bool {
    c == OVERCROWDED_BLUE
}

// ======================= 追加コスト =======================
/// PayAdditionalCosts（NetworkingLibraries.php:4439-4447）。
pub fn pay_additional_costs(g: &mut Game, card: CardId, from: u8) {
    if from == F_EQUIP || from == F_PLAY {
        return;
    }
    if is_scrap(card) {
        let p = g.current;
        g.add_dq(OP_VK3_SCRAP_OPTS, p, 0, false);
        g.add_dq(OP_VK3_SCRAP_DO, p, card, true);
    }
}

// ======================= 解決 =======================
/// PlayAbility（この担当のカード）。
pub fn play_ability(g: &mut Game, l: Layer) {
    let p = l.player;
    let pl = p as usize;
    if l.from == F_EQUIP || l.from == F_PLAY {
        return;
    }
    match l.card {
        // ARCGeneric.php:44-46 → PlayerOpt(1)（CardLogic.php:4423-4435）
        FATE_FORESEEN_RED => add_opt(g, p, 1, FATE_FORESEEN_RED),
        // IARCards.php:1393-1407 → pull_from_beyond::PlayAbility（Opt 2、IARCards.php:1378-1383）→ SpecificLogic(1)（赤）
        PULL_FROM_BEYOND_RED => {
            add_opt(g, p, 2, PULL_FROM_BEYOND_RED);
            g.add_dq(OP_VK3_PULL, p, 1, true);
        }
        // OUTShared.php:416-421: 追加コストで BANISH1ATTACK なら効果（+1）と GiveAttackGoAgain
        c if is_scrap(c) => {
            if l.ability == AB_SCRAP {
                let id = match c {
                    LOOKING_FOR_A_SCRAP_RED => E_SCRAP_R,
                    LOOKING_FOR_A_SCRAP_YELLOW => E_SCRAP_Y,
                    _ => E_SCRAP_B,
                };
                add_active_effect(g, id, p);
                g.cc_pow += 1;
                g.cc_go_again = true;
            }
        }
        // WTRShared.php:363-365: AddCurrentTurnEffect（今の攻撃に当たる。+4: WTRShared.php:93）
        PUMMEL_RED => {
            add_active_effect(g, E_PUMMEL, p);
            g.cc_pow += 4;
        }
        // ELERuneblade.php:50-54: DealArcane(1, 1) → SPECIFICCARD SIGILOFSUFFERING（subsequent）
        SIGIL_OF_SUFFERING_RED => {
            viserai::deal_arcane(g, p, 1);
            g.add_dq(OP_VK3_SIGIL, p, 0, true);
        }
        // SUPShared.php:92-94: ATTACKTRIGGER（攻撃した側。対象は "-" = 今の攻撃）
        OVERCROWDED_BLUE => {
            g.add_layer(Layer { kind: LK_TRIGGER, player: p, card: l.card, ability: TR_VK3_CROWD, idx: 0, ..Default::default() });
        }
        _ => {}
    }
    let _ = pl;
}

/// PlayerOpt（CardLogic.php:4423-4435）: FINDINDICES DECKTOPXREMOVE,n → OPT（v11_k2 の OPT）。
fn add_opt(g: &mut Game, p: u8, n: u16, card: CardId) {
    g.add_dq(v11_k2::OP_C_OPT_FIND, p, n, false);
    g.add_dq(OP_VK3_OPT_PROMPT, p, card, true);
    // パス（今の並びのまま）は結果が PASS なので subsequent にしない（v11_k2 の Eye of Ophidia と同じ）
    g.add_dq(v11_k2::OP_C_OPT_DO, p, 0, false);
}

/// AddCurrentTurnEffect を今の攻撃に当たる形で（リンクの終わりの CleanUpCombatEffects で消える）。
fn add_active_effect(g: &mut Game, id: u8, p: u8) {
    g.add_effect(id, p, 0);
    let n = g.n_eff as usize;
    if n > 0 && g.eff[n - 1].id == id {
        g.eff[n - 1].active = true;
    }
}

/// CombatEffectActive（Scrap: OUTShared.php:158、Pummel: WTRShared.php:143）。
#[inline]
pub fn combat_effect_active(id: u8) -> bool {
    matches!(id, E_SCRAP_R | E_SCRAP_Y | E_SCRAP_B | E_PUMMEL)
}

/// OnBlockResolveEffects（防御が確定したとき）。
pub fn on_block_resolve(g: &mut Game, card: CardId, player: u8, i: usize) {
    match card {
        // IARCards.php:6658-6669: 攻撃側のヒーローが Shadow なら誘発（解決で Gate to i'Arathael）
        DAM_THE_SHADOWAKE_RED | DAM_THE_SHADOWAKE_YELLOW => {
            if ci(g.p[g.main as usize].chr[0].card).talent & TL_SHADOW != 0 {
                g.add_layer(Layer { kind: LK_TRIGGER, player, card, ..Default::default() });
            }
        }
        // CombatChain.php:1147-1151: 防御したこのカードを対象に ATTACKTRIGGER
        OVERCROWDED_BLUE => {
            g.add_layer(Layer { kind: LK_TRIGGER, player, card, ability: TR_VK3_CROWD, idx: i as u8, ..Default::default() });
        }
        _ => {}
    }
}

/// ヒット時の誘発（攻撃のカード自身）。Command and Conquer は HeroHitTrigger（CardLogic.php:983-984、861-865）。
pub fn hit_effects(g: &mut Game, hero: bool) {
    if !hero || g.n_chain == 0 {
        return;
    }
    let a = g.chain[0];
    if a.card == COMMAND_AND_CONQUER_RED && a.from != F_PLAY && a.from != F_EQUIP {
        g.add_layer(Layer { kind: LK_TRIGGER, player: g.main, card: a.card, ability: TR_VK3_CNC_HIT, ..Default::default() });
    }
}

/// 攻撃に付いた効果のヒット時（EFFECTHITEFFECT）。Pummel: ヒーローに当たり、元が攻撃アクションのとき（CardLogic.php:1431-1438）。
/// 今ターンの効果を後ろから見て積む（v11_k1::effect_hit_triggers と同じ並び）。
pub fn effect_hit_triggers(g: &mut Game, hero: bool) {
    if !hero || g.n_chain == 0 || ci(g.chain[0].card).ty != TY_ATTACK || g.chain[0].from == F_PLAY || g.chain[0].from == F_EQUIP {
        return;
    }
    let m = g.main;
    let mut k = g.n_eff as usize;
    while k > 0 {
        k -= 1;
        let e = g.eff[k];
        if e.player == m && e.active && e.id == E_PUMMEL {
            g.add_layer(Layer { kind: LK_TRIGGER, player: m, card: PUMMEL_RED, ability: TR_VK3_PUMMEL_HIT, ..Default::default() });
        }
    }
}

/// 誘発の解決（ProcessTrigger）。
pub fn process_trigger(g: &mut Game, l: Layer) {
    let p = l.player;
    match (l.card, l.ability) {
        // IARCards.php:6668-6670
        (DAM_THE_SHADOWAKE_RED | DAM_THE_SHADOWAKE_YELLOW, _) => g.create_gate(p),
        // ARCGeneric.php:77-82: ヒーローが対象なら相手のアーセナルを全部破壊（Arsenal::DestroyAll、Classes/Arsenal.php:29-38 → 墓地へ）
        (COMMAND_AND_CONQUER_RED, _) => {
            let d = 1 - p;
            let dl = d as usize;
            if g.is_hero_attack_target() && g.p[dl].arsenal != 0 {
                let c = g.p[dl].arsenal;
                g.p[dl].arsenal = 0;
                g.p[dl].arsenal_up = false;
                g.kn_hand_public(d, c);
                g.add_graveyard_from(c, d, F_ARS, false);
            }
        }
        // PummelHit（CardLogic.php:6-27）: 相手が手札を 1 枚選んで捨てる（FINDINDICES HAND が空なら何もしない）
        (PUMMEL_RED, _) => {
            let d = 1 - p;
            g.add_dq(OP_C_CHOOSEHAND, d, 0, false);
            g.add_dq(OP_C_DISCARD_HAND, d, 0, true);
        }
        // ProcessAttackTrigger（CardLogic.php:4267-4303）: 両者のトークンのオーラの名前の種類の数だけ、対象のチェインのカードに +N/+N
        (OVERCROWDED_BLUE, _) => {
            let n = unique_token_auras(g);
            let i = l.idx as usize;
            if n > 0 && i < g.n_chain as usize && g.chain[i].card == OVERCROWDED_BLUE && g.chain[i].player == p {
                g.chain[i].pow_mod += n as i8;
                g.chain[i].def_mod += n as i8;
            }
        }
        _ => {}
    }
}

/// 両者のオーラのうちトークン（種類 T）の名前の種類の数（CardLogic.php:4268-4290。$auras[i+4] のトークンの印は PlayAura の
/// isToken で、このプールに立てるカードは無い。キャラクターのトークンのオーラもプールに無い）。
fn unique_token_auras(g: &Game) -> usize {
    let mut seen = [0 as CardId; 8];
    let mut n = 0;
    for q in 0..2 {
        for &c in g.p[q].auras.as_slice() {
            let info = ci(c);
            if info.ty == TY_TOKEN && info.sub == SUB_AURA && !seen[..n].contains(&c) && n < seen.len() {
                seen[n] = c;
                n += 1;
            }
        }
    }
    n
}

pub fn exec_op(g: &mut Game, f: Frame, last: Lr) -> Ret {
    let p = f.player;
    let pl = p as usize;
    match f.op {
        OP_VK3_OPT_PROMPT => prompt(g, PH_OPT, f.p as CardId),
        OP_VK3_PULL => {
            // pull_from_beyond::SpecificLogic（IARCards.php:1385-1390）: Deck::BanishTop → ColorContains なら PlayAura(Gate)
            let c = levia_k2::banish_top(g, p);
            if c != 0 && ci(c).pitch as u16 == f.p {
                g.create_gate(p);
            }
            Ret::Static(Lr::Card(c))
        }
        OP_VK3_SIGIL => {
            // 防御側（ここではこのカードを出した側）がこのターンに秘術ダメージを与えていれば、チェインの最後のカード（このカード）に +1 防御
            if g.p[pl].arc_dealt > 0 && g.n_chain > 0 {
                let k = g.n_chain as usize - 1;
                g.chain[k].def_mod += 1;
            }
            Ret::Static(last)
        }
        OP_VK3_SCRAP_OPTS => {
            // SearchDiscard の maxAttack・minAttack（印刷のパワー、表向きのカード）。無ければ PASS
            g.n_opts = 0;
            let gr = g.p[pl].grave;
            for (i, (c, down)) in gr.iter_down().enumerate() {
                if !down && ci(c).power == 1 {
                    push_opt(g, Z_MYGRAVE, i);
                }
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            prompt(g, PH_MAYCHOOSEMZ, f.p as CardId)
        }
        OP_VK3_SCRAP_DO => {
            let Lr::Mz(Z_MYGRAVE, i) = last else { return Ret::Static(Lr::Pass) };
            let i = i as usize;
            if i >= g.p[pl].grave.len() {
                return Ret::Static(Lr::Pass);
            }
            let c = g.p[pl].grave.remove(i);
            let pow = levia::modified_power(g, c, p);
            g.banish_card(c, p, F_GY, BM_NONE, p, pow);
            // APPENDCLASSSTATE CS_AdditionalCosts BANISH1ATTACK → 層の additionalCosts
            let card = f.p as CardId;
            if let Some(l) = g.layers[..g.n_layers as usize].iter_mut().find(|l| l.kind == LK_CARD && l.card == card && l.player == p) {
                l.ability = AB_SCRAP;
            }
            Ret::Static(Lr::Card(c))
        }
        _ => {
            debug_assert!(false, "unknown viserai_k3 op {}", f.op);
            Ret::Static(last)
        }
    }
}
