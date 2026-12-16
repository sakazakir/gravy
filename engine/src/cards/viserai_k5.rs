//! v3 担当 K5: Levia 側の残りのカードと Viserai 側の装備。
//!
//! カード（Levia 側）: Consuming Strength（黄）、Depths of Despair（青）、Soul Cleaver（赤）、Beckoning Hunger（黄）、
//! Pound of Flesh（青）、Wild Ride（赤）、Reckless Swing（青）。
//! 未実装（implemented = false のまま）は TODO.md の「v3 K5」。
//!
//! 根拠（Talishar、コミット b34ad12b）は各関数のコメントに ファイル:行 で書く。
//! 番号の割り当て（/tmp/vk/COMMON.md）: DQ の操作 OP_ 230..=249（実際は 246..=249）、効果 E_ 201..=220。
#![allow(unused_imports)]

use super::*;

// ---- 今ターンの効果（E_*、範囲 201〜220）----
pub use crate::effects::viserai_k5::*; // 宣言表 src/effects.rs

/// このモジュールの処理を呼ぶ印（Game.feat のビット）。game.rs の FT_* と重ならない上の方のビットを使う
/// （親が取り込むときに game.rs の表へ移してよい）。
pub const FT_VISERAI_K5: u32 = 1 << 24;

// ---- 決定キューの操作（OP_*。割り当ては 230〜249 だが levia_k3.rs が 225..=245 を自分の範囲にしていて 230〜237 を使っているので、
// 重ならない 246〜249 だけを使う）----
/// Pound of Flesh: MULTIZONEINDICES MYHAND → CHOOSEMULTIZONE（f.player が選ぶ）
pub const OP_K5_POUND_OPTS: u8 = 246;
/// Pound of Flesh: MZBANISH + MZREMOVE → POUNDOFFLESHCHOICE（6 未満なら 1 点失う）
pub const OP_K5_POUND_DO: u8 = 247;

#[inline]
pub fn is_mine(c: CardId) -> bool {
    family(c) == FAM_VISERAI_K5 // data/card_family.txt の [viserai_k5]
}

#[inline]
pub fn is_my_effect(id: u8) -> bool {
    (201..=220).contains(&id)
}

#[inline]
pub fn is_my_op(op: u8) -> bool {
    (246..=249).contains(&op)
}

/// CleanUpCombatEffects で消えるか（IsCombatEffectActive）。
pub fn combat_effect_active(_g: &Game, id: u8) -> bool {
    match id {
        E_STRENGTH => true, // IARCards.php:2361-2363
        E_SNAP => true, // WTRShared.php:136
        _ => false,
    }
}

// ======================= 合法手 =======================
/// IsPlayRestricted と RequiresDiscard（Reckless Swing: 手札から出すなら自分を含めて 2 枚以上。WTRCards.php:2227-2232）。
fn play_restricted(g: &Game, p: u8, c: CardId, from: u8) -> bool {
    let me = &g.p[p as usize];
    match c {
        RECKLESS_SWING_BLUE => {
            if from == F_HAND {
                me.hand.len() < 2
            } else {
                me.hand.is_empty()
            }
        }
        _ => false,
    }
}

/// HasPlayableCard がチェイン上の防御リアクションを IsPlayable("CC") で見るときの IsPlayRestricted（AI/PlayerMacros.php:556-561。
/// "CC" からは手札 1 枚以上が要る: WTRCards.php:2227-2232）。真なら「出せるカード」に数えない。
#[inline]
pub fn chain_dr_restricted(g: &Game, p: u8, c: CardId) -> bool {
    is_mine(c) && play_restricted(g, p, c, F_NONE)
}

/// 手札・アーセナル・追放のカード（この担当のカード）をプレイできるか。他のカードは None。
pub fn hand_playable(g: &Game, p: u8, c: CardId, phase: u8, main_ok: bool, from: u8, strict: bool) -> Option<bool> {
    if !is_mine(c) {
        return None;
    }
    if levia_k1::modal(c) {
        return levia_k1::hand_playable(g, p, c, phase, main_ok, from, strict); // Consuming Strength（windup、"I,AA"）
    }
    let info = ci(c);
    let excl = if from == F_HAND { c } else { 0 };
    // 手札を無作為に 1 枚捨てる追加コスト: 払った後に手札が 1 枚残ること（levia::hand_playable と同じ）
    let keep = (c == RECKLESS_SWING_BLUE) as usize;
    let afford = |cost: i8| !strict || super::affordable_keep(g, p, cost, excl, keep);
    Some(match info.ty {
        TY_ATTACK | TY_ACTION => {
            main_ok && !play_restricted(g, p, c, from) && afford(info.cost - levia::cost_reduction(g, p, c, from))
        }
        TY_DR => p == g.def() && g.is_hero_attack_target() && dr_window(g, phase) && !play_restricted(g, p, c, from) && afford(info.cost),
        _ => false,
    })
}

// ======================= 装備 =======================
/// 起動の窓（IsPlayable の種類 AR: A ステップ、または反応フェイズの Instant で手番側。CardDictionary.php:1950-1951、CoreLogic.php:2150）。
#[inline]
fn ar_window(g: &Game, p: u8, phase: u8) -> bool {
    p == g.main && (phase == PH_A || (matches!(phase, PH_M | PH_A | PH_D | PH_INSTANT) && g.is_reaction_phase()))
}

/// 装備の起動（この担当の装備）。
pub fn equip_playable(g: &Game, p: u8, i: usize, phase: u8, _main_ok: bool, _strict: bool) -> bool {
    let e = g.p[p as usize].chr[i];
    if e.status != 2 {
        return false;
    }
    match e.card {
        // Snapdragon Scalers（AR、コスト 0）: 今のリンクの攻撃がアクションカードの攻撃（AA）でコスト 1 以下のときだけ
        // （IsPlayRestricted、CardDictionary.php:2488-2492）
        SNAPDRAGON_SCALERS => {
            ar_window(g, p, phase) && g.n_chain > 0 && {
                let a = g.chain[0];
                a.from != F_EQUIP && a.from != F_PLAY && ci(a.card).ty == TY_ATTACK && ci(a.card).cost <= 1
            }
        }
        _ => false,
    }
}

/// 起動が AP を使わない（AR）装備。
#[inline]
pub fn equip_is_instant(card: CardId) -> bool {
    card == SNAPDRAGON_SCALERS
}

/// EquipPayAdditionalCosts: Snapdragon Scalers は破壊（CharacterAbilities.php:1098-1170 の一覧）。
pub fn pay_zone_costs_equip(g: &mut Game, c: CardId, p: u8, i: usize) {
    if c == SNAPDRAGON_SCALERS {
        g.destroy_character(p, i);
    }
}

/// DoesAttackHaveGoAgain の今ターンの効果の分（Snapdragon。武器の攻撃でなければ: CurrentEffectAbilities.php:1753-1770）。
#[inline]
pub fn attack_go_again(g: &Game) -> bool {
    let m = g.main;
    g.n_chain > 0
        && g.chain[0].from != F_EQUIP
        && g.eff[..g.n_eff as usize].iter().any(|e| e.id == E_SNAP && e.player == m && e.active)
}

/// CombatChainCloseAbilities（Constants.php:625-637）: チェインに残っているカードをリンクの順に見て、Reach of the Abyss（防御した装備）が
/// あれば、全部のリンクの攻撃以外のカード（2 枚目以降）を Reach のコントローラーの追放領域へ表向きで追放してチェインから外す
/// （IARCards.php:4688-4699。装備は "CC" からの追放で DestroyCharacter(wasBanished)、CardSetters.php:163-168）。
/// 違い（TODO.md）: Talishar はもうチェインに無い（Remove 済みの）カードも追放するが、ここではチェインに残っているものだけ。
pub fn combat_chain_closing(g: &mut Game) {
    let n = g.n_past as usize;
    let Some(r) = (0..n).find(|&i| g.past[i].card == REACH_OF_THE_ABYSS && g.past[i].from == F_EQUIP && g.past[i].still_on_chain) else {
        return;
    };
    let rp = g.past[r].player;
    for i in 0..n {
        let c = g.past[i];
        let first_of_link = i == 0 || g.past[i - 1].link != c.link;
        if first_of_link || !c.still_on_chain {
            continue;
        }
        g.past[i].still_on_chain = false;
        if c.from == F_EQUIP {
            // 防御した装備: キャラクターから取り除いて追放（levia::banish_equipment。チェインの印は先に外す）
            if let Some(k) = g.p[c.player as usize].chr_slot(c.card) {
                g.p[c.player as usize].chr[k].on_chain = false;
                levia::banish_equipment(g, c.player, k);
            }
        } else if c.from != F_PLAY {
            let pow = levia::modified_power(g, c.card, rp);
            g.banish_card(c.card, rp, F_NONE, BM_NONE, rp, pow);
        }
    }
}

// ======================= 追加コスト =======================
/// 支払い中のカードの層（levia.rs の pending_layer と同じ探し方）。
fn pending_layer(g: &mut Game) -> Option<&mut Layer> {
    let (c, f, p) = (g.pend_card, g.pend_from, g.current);
    g.layers[..g.n_layers as usize].iter_mut().find(|l| l.kind == LK_CARD && l.card == c && l.from == f && l.player == p)
}

/// PayAdditionalCosts。Reckless Swing: 手札を無作為に 1 枚捨て、そのカードを CS_AdditionalCosts に（WTRCards.php:2234-2243）。
/// 解決のときに読むので層の target に入れる（防御リアクションは対象を持たない）。
pub fn pay_additional_costs(g: &mut Game, card: CardId, from: u8) {
    if from == F_EQUIP || from == F_PLAY {
        return;
    }
    if card == RECKLESS_SWING_BLUE {
        let p = g.current;
        let d = g.discard_random(p);
        if let Some(l) = pending_layer(g) {
            l.target = d as u16;
        }
    }
}

// ======================= 墓地の置き換え =======================
/// AddGraveyardEffect: Depths of Despair は防御側がコントロールしていてチェインから墓地へ置かれるなら、代わりに表向きで追放
/// （PENCards.php:2551-2558）。チェインのカードは reset_combat_chain_state が F_NONE で墓地へ置く（他に F_NONE で
/// 防御側の Depths が墓地へ行く経路は無い: 解決したアクション・破壊した装備・Ally だけ）。
#[inline]
pub fn grave_replaced(g: &mut Game, card: CardId, player: u8, from: u8) -> bool {
    if card == DEPTHS_OF_DESPAIR_BLUE && from == F_NONE && player == g.def() {
        let pow = levia::modified_power(g, card, player);
        g.banish_card(card, player, from, BM_NONE, player, pow);
        return true;
    }
    false
}

// ======================= 解決 =======================
/// PlayAbility（手札・アーセナル・追放からのプレイ）。
pub fn play_ability(g: &mut Game, l: Layer) {
    let p = l.player;
    if l.from == F_EQUIP {
        // WTRShared.php:316-318: 手番側に効果（今の攻撃に当たる。IsCombatEffectActive は常に真なのでリンクの終わりに消える）
        if l.card == SNAPDRAGON_SCALERS {
            g.add_effect(E_SNAP, g.main, 0);
            let n = g.n_eff as usize;
            if g.n_chain > 0 && n > 0 && g.eff[n - 1].id == E_SNAP {
                g.eff[n - 1].active = true;
            }
        }
        return;
    }
    match l.card {
        // IARCards.php:1584-1594（beckoning_hunger の PlayAbility: 攻撃時の誘発）。処理は K1 の赤と同じ
        BECKONING_HUNGER_YELLOW => levia_k1::play_ability(g, l),
        // EVRShared.php:209-213: 1 枚引き、無作為に 1 枚捨て、6 以上のパワーなら攻撃に go again
        WILD_RIDE_RED => {
            g.draw(p, true);
            let d = g.discard_random(p);
            if d != 0 && levia::modified_power(g, d, p) >= 6 {
                g.cc_go_again = true; // GiveAttackGoAgain
            }
        }
        // WTRCards.php:2218-2225: 捨てたカードが 6 以上のパワーなら、攻撃側に 2 点（DamageTrigger(mainPlayer, 2, …)）
        RECKLESS_SWING_BLUE => {
            let d = l.target as CardId;
            if d != 0 && levia::modified_power(g, d, p) >= 6 {
                g.prepend_dq(OP_DEALDAMAGE, g.main, 2, false);
            }
        }
        // PENCards.php:3326-3340: 自分 → 相手の順に、手札があれば 1 枚選んで追放（6 未満なら 1 点失う）、無ければすぐ 1 点失う
        POUND_OF_FLESH_BLUE => {
            for q in [p, 1 - p] {
                if !g.p[q as usize].hand.is_empty() {
                    g.add_dq(OP_K5_POUND_OPTS, q, 0, false);
                    g.add_dq(OP_K5_POUND_DO, q, 0, true);
                } else {
                    g.lose_life(q, 1);
                }
            }
        }
        _ => {}
    }
}

/// 誘発の解決（ProcessTrigger）。
pub fn process_trigger(g: &mut Game, l: Layer) {
    match l.card {
        BECKONING_HUNGER_YELLOW => levia_k1::process_trigger(g, l), // IARCards.php:1596-1606
        _ => {}
    }
}

/// 攻撃が始まったとき: Consuming Strength の効果を当てる（+2。EffectPowerModifier IARCards.php:2365-2367）。
pub fn on_attack(g: &mut Game) {
    let m = g.main;
    for k in 0..g.n_eff as usize {
        let e = g.eff[k];
        if e.player == m && !e.active && e.id == E_STRENGTH {
            g.chain[0].pow_mod += 2;
            g.eff[k].active = true;
        }
    }
}

/// LayerStepPower に入る効果のパワー（levia::layer_step_power から。CombatChain.php:2195-2214）。
#[inline]
pub fn layer_step_effect_power(id: u8) -> i16 {
    if id == E_STRENGTH {
        2
    } else {
        0
    }
}

// ======================= 決定キューの操作 =======================
pub fn exec_op(g: &mut Game, f: Frame, last: Lr) -> Ret {
    let p = f.player;
    let pl = p as usize;
    match f.op {
        OP_K5_POUND_OPTS => {
            let n = g.p[pl].hand.len();
            g.n_opts = 0;
            for i in 0..n {
                push_opt(g, Z_MYHAND, i);
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            prompt(g, PH_CHOOSEMZ, POUND_OF_FLESH_BLUE)
        }
        OP_K5_POUND_DO => match last {
            Lr::Mz(Z_MYHAND, i) if (i as usize) < g.p[pl].hand.len() => {
                let c = g.p[pl].hand.remove(i as usize);
                g.kn_hand_public(p, c);
                let pow = levia::modified_power(g, c, p);
                g.banish_card(c, p, F_HAND, BM_NONE, p, pow);
                // POUNDOFFLESHCHOICE（GameLogic.php:4213-4216）: ModifiedPowerValue(…, "BANISH") < 6 なら 1 点失う
                if levia::modified_power(g, c, p) < 6 {
                    g.lose_life(p, 1);
                }
                Ret::Static(Lr::Card(c))
            }
            _ => Ret::Static(Lr::Pass),
        },
        _ => {
            debug_assert!(false, "unknown K5 op {}", f.op);
            Ret::Static(last)
        }
    }
}
