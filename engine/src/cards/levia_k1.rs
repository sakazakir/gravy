//! v2（Levia）担当 K1: IAR の Shadow Brute の攻撃 12 枚。
//!
//! カード: Cleave the Heavens（赤・青）、Feeding Frenzy（赤・青）、Rumbling Hunger（赤・青）、Feasting Shadowbeast（赤）、
//! Beckoning Hunger（赤）、Consuming Lash（黄）、Fallen Herald（黄）、Blood Harvest、Mark of the Beast（黄）。
//! これらが作るトークン（Blasmophet, the Insatiable Hunger: Rumbling Hunger・Beckoning Hunger、Gate to i'Arathael: Cleave the Heavens の
//! 能力）と追放からのプレイの仕組みは cards/levia_k2.rs にある（統合で K2 の実装に寄せた）。
//!
//! 根拠（Talishar、/tmp/Talishar のコミット b34ad12b）は各関数のコメントに ファイル:行 で書く。
//! 番号の割り当て（K_common.md）: 効果 E_ 100〜109、DQ の操作 OP_ 60〜69、フェイズ PH_ 25〜27、誘発 TR_ 40〜49。
#![allow(unused_imports)]

use super::*;

// ---- 今ターンの効果（E_*、K1 の範囲 100〜109）----
pub use crate::effects::levia_k1::*; // 今ターンの効果の ID（E_*）は宣言表 src/effects.rs

// ---- 誘発の引数（TR_*、K1 の範囲 40〜49。Layer.ability）----
/// 攻撃時の誘発（ATTACKTRIGGER）: デッキの上を追放する
pub const TR_K1_ATTACK: u8 = 40;
/// ヒット時の誘発（ONHITEFFECT）
pub const TR_K1_HIT: u8 = 41;

// ---- 決定キューの操作（OP_*、K1 の範囲 60〜69）----
/// 選択の無い小さな操作（p = K1S_*）
pub const OP_K1_STATIC: u8 = 67;
/// PASSPARAMETER "Attack"（SETABILITYTYPEATTACK の前半。後ろに OP_SETABILITY を積む）
pub const K1S_ATTACK: u16 = 1;
/// PASSPARAMETER + BANISHCARD "HAND" + CONVERTLAYERTOABILITY（能力として使ったカードを追放し、層を能力にする）
pub const K1S_ABILITY_BANISH: u16 = 2;
#[inline]
pub fn is_mine(c: CardId) -> bool {
    family(c) == FAM_LEVIA_K1 // data/card_family.txt の [levia_k1]
}

#[inline]
pub fn is_my_effect(id: u8) -> bool {
    (100..=109).contains(&id)
}

#[inline]
pub fn is_my_op(op: u8) -> bool {
    op == OP_K1_STATIC // 60〜69 のうち統合後に残ったのはこれだけ（トークンの操作は levia_k2.rs）
}

/// CleanUpCombatEffects で消えるか。
pub fn combat_effect_active(_g: &Game, id: u8) -> bool {
    id == E_LASH // CombatEffectActive は常に真（IARCards.php:2414-2416）
}

/// 名前に "Blasmophet" を含む Ally（Unique の規則の Moniker、CardDictionary.php:4880-4885。ControlsBlasmo、IARShared.php:142-153）。
#[inline]
fn is_blasmo(c: CardId) -> bool {
    matches!(c, BLASMOPHET_THE_INSATIABLE_HUNGER | BLASMOPHET_THE_SOUL_HARVESTER)
}

/// ControlsBlasmo（IARShared.php:142-153）: 名前に Blasmophet を含む Ally を持つ（ヒーローの Blasmophet はプールに無い）。
pub fn controls_blasmo(g: &Game, p: u8) -> bool {
    g.p[p as usize].allies().iter().any(|a| is_blasmo(a.card))
}

// ======================= コンバットの値 =======================
/// 攻撃のカード自身のパワーの修正（PowerModifier、CombatChain.php:107）。
/// Feasting Shadowbeast: 持ち主がこのターンに 6 以上のパワーを追放していれば +2（IARCards.php:7061-7064）。
#[inline]
pub fn attack_power_mod(g: &Game) -> i16 {
    let a = g.chain[0];
    if a.card == FEASTING_SHADOWBEAST_RED && a.from != F_PLAY && a.from != F_EQUIP && g.p[a.player as usize].num6_ban > 0 {
        2
    } else {
        0
    }
}

/// DoesAttackHaveGoAgain: Feeding Frenzy は持ち主がこのターンに 6 以上のパワーを追放していれば go again（IARCards.php:7102-7105）。
#[inline]
pub fn attack_go_again(g: &Game, a: ChainCard) -> bool {
    matches!(a.card, FEEDING_FRENZY_RED | FEEDING_FRENZY_BLUE) && a.from != F_PLAY && a.from != F_EQUIP && g.p[a.player as usize].num6_ban > 0
}

// ======================= 追放 =======================
/// AddGraveyardEffect の後の switch（CardSetters.php:836-839）: Mark of the Beast は墓地に置かれる代わりに追放（mod "NA" = 表向き）。
/// $cardController は既定の ""（どの経路も渡していない）なので、どちらの墓地へ置かれるときも持ち主の追放領域へ。
#[inline]
pub fn grave_replaced(g: &mut Game, card: CardId, player: u8, from: u8) -> bool {
    if card == MARK_OF_THE_BEAST_YELLOW {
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
    match l.card {
        // 攻撃時の誘発（AddLayer TRIGGER … ATTACKTRIGGER。IARCards.php:1541-1543、7051-7054、7092-7095）
        FEEDING_FRENZY_RED | FEEDING_FRENZY_BLUE | FEASTING_SHADOWBEAST_RED | BECKONING_HUNGER_RED | BECKONING_HUNGER_YELLOW => {
            g.add_layer(Layer { kind: LK_TRIGGER, player: p, card: l.card, ability: TR_K1_ATTACK, ..Default::default() });
        }
        _ => {}
    }
}

/// ヒット時の誘発（AddOnHitTrigger → AnyHitTrigger、CardLogic.php:853-858: ヒーローでも Ally でも）。
pub fn hit_effects(g: &mut Game) {
    if g.n_chain == 0 {
        return;
    }
    let a = g.chain[0];
    if a.from == F_PLAY || a.from == F_EQUIP {
        return;
    }
    if matches!(a.card, RUMBLING_HUNGER_RED | RUMBLING_HUNGER_BLUE | BECKONING_HUNGER_RED | BECKONING_HUNGER_YELLOW) {
        g.add_layer(Layer { kind: LK_TRIGGER, player: g.main, card: a.card, ability: TR_K1_HIT, ..Default::default() });
    }
}

/// 誘発の解決（ProcessTrigger → ProcessAttackTrigger / HitEffect）。
pub fn process_trigger(g: &mut Game, l: Layer) {
    let p = l.player;
    match (l.card, l.ability) {
        // IARCards.php:1545-1548、7056-7059、7097-7100
        (FEEDING_FRENZY_RED | FEEDING_FRENZY_BLUE | FEASTING_SHADOWBEAST_RED | BECKONING_HUNGER_RED | BECKONING_HUNGER_YELLOW, TR_K1_ATTACK) => {
            levia_k2::banish_top(g, p);
        }
        // IARCards.php:7016-7023: このターンに 6 以上のパワーを追放していれば Blasmophet を作り、攻撃に go again
        (RUMBLING_HUNGER_RED | RUMBLING_HUNGER_BLUE, TR_K1_HIT) => {
            if g.p[p as usize].num6_ban > 0 {
                levia_k2::play_ally(g, p, BLASMOPHET_THE_INSATIABLE_HUNGER);
                g.cc_go_again = true; // GiveAttackGoAgain（CCS_CurrentAttackGainedGoAgain）
            }
        }
        // IARCards.php:1554-1556
        (BECKONING_HUNGER_RED | BECKONING_HUNGER_YELLOW, TR_K1_HIT) => levia_k2::play_ally(g, p, BLASMOPHET_THE_INSATIABLE_HUNGER),
        _ => {}
    }
}

// ======================= 決定キューの操作 =======================
pub fn exec_op(g: &mut Game, f: Frame, last: Lr) -> Ret {
    match f.op {
        OP_K1_STATIC => exec_modal_op(g, f, last),
        _ => {
            debug_assert!(false, "unknown K1 op {}", f.op);
            Ret::Static(last)
        }
    }
}

// ======================= 能力か攻撃かを選ぶカード（種類 "I,AA"） =======================
/// Cleave the Heavens・Blood Harvest・Fallen Herald・Consuming Lash（GetAbilityTypes "I,AA"。IARCards.php:1027、2423、6128、6601）。
#[inline]
pub fn modal(c: CardId) -> bool {
    matches!(c, CLEAVE_THE_HEAVENS_RED | CLEAVE_THE_HEAVENS_BLUE | BLOOD_HARVEST | FALLEN_HERALD_YELLOW | CONSUMING_LASH_YELLOW | CONSUMING_STRENGTH_YELLOW | CONSUMING_APPETITE_YELLOW)
}

/// 能力（Instant）のコスト（CardCost: 能力なら Consuming Lash は 1、他は 0。IARCards.php:1042、2418、6149、6617）。
#[inline]
fn instant_cost(c: CardId) -> i8 {
    (needs_blasmo(c) || c == CONSUMING_APPETITE_YELLOW) as i8 // v3 K5: Consuming Strength も 1（IARCards.php:2369-2372）、v3 L: Appetite も 1（:4650-4653）
}

/// 名前が 2 つあって Blasmophet をコントロールしていなければ先頭（Ability）だけになるカード（Lash IARCards.php:2431-2435、
/// v3 K5: Consuming Strength IARCards.php:2378-2382）。
#[inline]
fn needs_blasmo(c: CardId) -> bool {
    matches!(c, CONSUMING_LASH_YELLOW | CONSUMING_STRENGTH_YELLOW)
}

/// 選べる名前（GetEasyAbilityNames、CardDictionary.php:1306-1330）: bit0 Ability（手札からなら常に）、bit1 Attack（CanAttack）。
/// Consuming Lash は名前が 2 つあって Blasmophet をコントロールしていなければ先頭（Ability）だけ（IARCards.php:2431-2435。
/// 文面とは逆に見えるが Talishar のとおり: Blasmophet がいないと手札からは攻撃として出せない）。
fn ability_names(g: &Game, p: u8, c: CardId, from: u8) -> u16 {
    let mut names = 0u16;
    if from == F_HAND {
        names |= 1;
    }
    if super::ally_can_attack(g, p) {
        names |= 2;
    }
    // GetEasyAbilityNames は名前を必ず 2 つ（"-" を含む）返すので、Blasmophet がいなければ先頭（Ability か "-"）だけになる:
    // 手札以外（アーセナル・追放）からは出せない（統合の記録 /tmp/integ/rec/gravy_k3_flexors_vs_levia_all_a/g80206 #82）
    if needs_blasmo(c) && !controls_blasmo(g, p) {
        names &= 1;
    }
    names
}

/// IsPlayable（この担当の能力を選ぶカードだけ Some）。手札からは Instant を出せる所ならいつでも（CanActivateAsInstant）、
/// 攻撃としては他の攻撃アクションと同じ。strict では払える選び方が 1 つ以上あること（行き止まりの除外）。
pub fn hand_playable(g: &Game, p: u8, c: CardId, phase: u8, main_ok: bool, from: u8, strict: bool) -> Option<bool> {
    if !modal(c) {
        return None;
    }
    let excl = if from == F_HAND { c } else { 0 };
    let afford = |cost: i8| !strict || super::affordable(g, p, cost, excl);
    let attack_cost = ci(c).cost - levia::cost_reduction(g, p, c, from);
    if from != F_HAND {
        // Consuming Lash は Blasmophet がいないと手札以外からは名前が "-" だけになり出せない（ability_names）
        return Some(main_ok && !(needs_blasmo(c) && !controls_blasmo(g, p)) && afford(attack_cost));
    }
    if !super::instant_phase(phase) {
        return Some(false);
    }
    if !strict {
        return Some(true);
    }
    // ボタンは自分の層を積んだ後に出る。今すでに層（解決ステップ以外）があれば Attack は残らない（CanAttack の層の数）
    let attack = main_ok && !(needs_blasmo(c) && !controls_blasmo(g, p));
    Some(afford(instant_cost(c)) || (attack && afford(attack_cost)))
}

/// BUTTONINPUT の Ability を選んだ後に払えるか（Consuming Lash の能力は 1）。
pub fn button_instant_affordable(g: &Game) -> bool {
    !(g.pend_from == F_HAND && modal(g.pend_card)) || super::affordable(g, g.current, instant_cost(g.pend_card), 0)
}

/// コストの上書き（能力として使うとき）。
#[inline]
pub fn play_cost(card: CardId, from: u8, ability: u8) -> Option<i8> {
    if modal(card) && from == F_HAND && ability == BTN_INSTANT {
        Some(instant_cost(card))
    } else {
        None
    }
}

/// AddPrePitchDecisionQueue（IARCards.php:1045-1062 など、windup HVYCards.php:39-60）。
pub fn add_prepitch_dq(g: &mut Game, card: CardId, from: u8) {
    let p = g.current;
    if from == F_HAND {
        let names = ability_names(g, p, card, from);
        g.add_dq(OP_ABILITYCHOICE, p, names, false);
        g.add_dq(OP_SETABILITY, p, 0, false);
    } else {
        // SETABILITYTYPEATTACK
        g.add_dq(OP_K1_STATIC, p, K1S_ATTACK, false);
        g.add_dq(OP_SETABILITY, p, 0, false);
    }
    g.add_dq(OP_C_FEARLESS_NOTEQ, p, 0, false); // NOTEQUALPASS "Ability"
    g.add_dq(OP_K1_STATIC, p, K1S_ABILITY_BANISH, true);
}

/// ProcessAbility（能力の層の解決）。
pub fn process_ability(g: &mut Game, l: Layer) {
    let p = l.player;
    match l.card {
        // IARCards.php:6169-6171: Gate to i'Arathael を作る（PlayAura）
        CLEAVE_THE_HEAVENS_RED | CLEAVE_THE_HEAVENS_BLUE => g.create_gate(p),
        // IARCards.php:1064-1066: 資源 3
        BLOOD_HARVEST => g.p[p as usize].res += 3,
        // IARCards.php:6642-6644: 4 まで防ぐ効果
        FALLEN_HERALD_YELLOW => g.add_effect(E_HERALD, p, 4),
        // IARCards.php:2410-2412: AddCurrentTurnEffectNextAttack（層のステップ・チェイン中は今のリンクの後で効果になる。CardLogic.php:76-81）
        CONSUMING_LASH_YELLOW => {
            if is_layer_step(g) || g.n_chain > 0 {
                let n = g.n_eff_cc as usize;
                if n < g.eff_cc.len() {
                    g.eff_cc[n] = Effect { id: E_LASH, player: p, uid: 0, active: false };
                    g.n_eff_cc += 1;
                }
            } else {
                g.add_effect(E_LASH, p, 0);
            }
        }
        // v3 K5: IARCards.php:2357-2359（Lash と同じ AddCurrentTurnEffectNextAttack、効果は +2）
        CONSUMING_STRENGTH_YELLOW => {
            let id = viserai_k5::E_STRENGTH;
            if is_layer_step(g) || g.n_chain > 0 {
                let n = g.n_eff_cc as usize;
                if n < g.eff_cc.len() {
                    g.eff_cc[n] = Effect { id, player: p, uid: 0, active: false };
                    g.n_eff_cc += 1;
                }
            } else {
                g.add_effect(id, p, 0);
            }
        }
        // v3 L: IARCards.php:4631-4633（AddCurrentTurnEffect。名前の絞り込みは無い）
        CONSUMING_APPETITE_YELLOW => g.add_effect(viserai_l::E_APPETITE, p, 0),
        _ => {}
    }
}

/// 攻撃が始まったとき: Consuming Lash の効果を当てる（go again）。
pub fn on_attack(g: &mut Game) {
    let m = g.main;
    for k in 0..g.n_eff as usize {
        let e = g.eff[k];
        if e.player == m && !e.active && e.id == E_LASH {
            g.cc_ga = true;
            g.eff[k].active = true;
        }
    }
}

// ======================= Fallen Herald の軽減 =======================
/// 選んで使う「ダメージを防ぐ効果」か（GetDamagePreventionIndices の今ターンの効果、CoreLogic.php:3510-3518）。
#[inline]
pub fn is_prevention(id: u8) -> bool {
    id == E_HERALD
}

/// PROCESSDAMAGEPREVENTION で効果 i を使う（FloatingPrevention）: 防いだ量を返す。残りが尽きたら効果を消す。
pub fn prevent(g: &mut Game, i: usize, dmg: i16) -> i16 {
    let left = g.eff[i].uid as i16;
    if dmg >= left {
        g.remove_effect_at(i);
        left
    } else {
        g.eff[i].uid = (left - dmg) as u16;
        dmg
    }
}

/// 観測用: Fallen Herald の効果の残りの軽減量の合計。
pub fn herald_left(g: &Game, p: u8) -> u16 {
    g.eff[..g.n_eff as usize].iter().filter(|e| e.id == E_HERALD && e.player == p).map(|e| e.uid).sum()
}

fn exec_modal_op(g: &mut Game, f: Frame, last: Lr) -> Ret {
    let p = f.player;
    match (f.op, f.p) {
        (OP_K1_STATIC, K1S_ATTACK) => Ret::Static(Lr::Num(BTN_ATTACK as i16)),
        (OP_K1_STATIC, K1S_ABILITY_BANISH) => {
            let card = g.pend_card;
            let pow = levia::modified_power(g, card, p);
            g.banish_card(card, p, F_HAND, BM_NONE, p, pow);
            // CONVERTLAYERTOABILITY（GameLogic.php:4154-4165）: そのカードの層のうち一番上のものを能力にする
            if let Some(k) = (0..g.n_layers as usize).find(|&k| g.layers[k].kind == LK_CARD && g.layers[k].card == card) {
                g.layers[k].kind = LK_ABILITY;
            }
            Ret::Static(last)
        }
        _ => Ret::Static(last),
    }
}
