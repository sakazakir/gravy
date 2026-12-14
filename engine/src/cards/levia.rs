//! v2: 相手のヒーロー CC Levia, Shadowborn Abomination の土台と基本のカード。
//!
//! 土台（後の担当もここの関数を使う）:
//! - 武器: キャラクターの配列の hero の次（`chr[1]`。runner.php:48 の [hero, weapons, equip] と同じ）。
//!   Hexagore は「1 ターンに 1 回、{r}{r}: 攻撃」（種類 AA の起動。MONShared.php:14,41）。起動は `F_EQUIP` のプレイで、
//!   チェインに乗る攻撃になる（mod.rs の is_attack_play / goes_on_chain が `is_weapon` を見る）。
//! - 追放: `Game::banish_card`（game.rs、CardSetters.php BanishCard）。6 以上のパワーの追放の誘発は `on_banish6`。
//!   「墓地に置かれる代わりに追放」は `grave_replaced`（AddGraveyardEffect）。
//! - パワーの値: `modified_power`（ModifiedPowerValue: 追放・捨てる・ピッチの判定用）と `chain_base_power`（チェインの攻撃の元の値、
//!   PowerValue）・`base_block`（防御の元の値）。`*` のカード（Diabolic Offering、Rockyard Rodeo）はここに書く。
//! - Blood Debt: 終了フェイズの始まりの誘発（`begin_end_phase_triggers`、CurrentEffectAbilities.php:2364-2365）と解決
//!   （`process_blood_debt`、CardLogic.php:2311-2338）。Levia の能力は `immune_to_blood_debt`（MONTalent.php:185-193）。
//! - 無作為: `Game::discard_random`・`random_grave_index`・`roll_die`（game.rs）。再生では `Game.rig` で Talishar の結果に合わせる。
//!
//! 根拠（Talishar、/tmp/Talishar のコミット b34ad12b）は各関数のコメントに書く。
#![allow(unused_imports)]

use super::*;

// ---- 効果 ID（90 から。他の担当: 1-23、40-42、80）----
/// Endless Maw の「この攻撃 +3」（MONShared.php:102,152）
pub const E_MAW: u8 = 90;
/// Dread Screamer の go again（CurrentEffectAbilities.php:1773-1775、MONShared.php:155）
pub const E_SCREAM_R: u8 = 91;
pub const E_SCREAM_B: u8 = 92;
/// Bloodrush Bellow「Brute の攻撃 +2」（WTRShared.php:62,123。ターンの終わりまで残る: CurrentEffectAbilities.php:2151）
pub const E_BELLOW: u8 = 93;
/// "bloodrush_bellow_yellow-GOAGAIN"（CurrentEffectAbilities.php:1678。非アタックアクションの go again で消える）
pub const E_BELLOW_GA: u8 = 94;
/// Gauntlets of Tyrannical Rex「次の攻撃 +1」（SUPCards.php:1836-1845）
pub const E_GAUNT: u8 = 95;
/// Savage Sash「6 以上のパワーの攻撃アクションのコスト -1」（PlayAbilities.php:7、CurrentEffectAbilities.php:926-928。消えない）
pub const E_SASH: u8 = 96;

/// Blood Debt の誘発の印（Layer.ability。Layer.card は 0、Layer.idx は数えた枚数）
pub const TRIG_BLOOD_DEBT: u8 = 253;
/// ORDERTRIGGERS の並べ替えの鍵（"BLOODDEBT"）
pub const ORDER_KEY_BD: u8 = 0xFD;
/// $EffectContext = "BLOODDEBT"（ProcessTrigger が誘発のパラメータにする）
pub const CTX_BLOODDEBT: u8 = 0xFD;

#[inline]
pub fn is_weapon(c: u8) -> bool {
    ci(c).ty == TY_WEAPON
}

/// この担当が実装したカード（Levia の基本のカード）。
#[inline]
pub fn is_mine(c: u8) -> bool {
    matches!(
        c,
        LEVIA_SHADOWBORN_ABOMINATION
            | HEXAGORE_THE_DEATH_HYDRA
            | GAUNTLETS_OF_TYRANNICAL_REX
            | SAVAGE_SASH
            | SCABSKIN_LEATHERS
            | CARRION_HUSK
            | DREAD_SCREAMER_RED
            | DREAD_SCREAMER_BLUE
            | BONEYARD_MARAUDER_RED
            | ENDLESS_MAW_RED
            | GRAVELING_GROWL_RED
            | GRAVELING_GROWL_YELLOW
            | DIABOLIC_OFFERING_BLUE
            | WRECKER_ROMP_BLUE
            | BLOODRUSH_BELLOW_YELLOW
            | ROCKYARD_RODEO_BLUE
            | ENGULFING_SHADOWS_YELLOW
    )
}

#[inline]
pub fn is_my_effect(id: u8) -> bool {
    (E_MAW..=E_SASH).contains(&id)
}

pub fn effect_name(id: u8) -> &'static str {
    match id {
        E_MAW => "endless_maw_red",
        E_SCREAM_R => "dread_screamer_red",
        E_SCREAM_B => "dread_screamer_blue",
        E_BELLOW => "bloodrush_bellow_yellow",
        E_BELLOW_GA => "bloodrush_bellow_yellow-GOAGAIN",
        E_GAUNT => "gauntlets_of_tyrannical_rex",
        E_SASH => "savage_sash",
        _ => "?",
    }
}

pub fn effect_card(id: u8) -> u8 {
    match id {
        E_MAW => ENDLESS_MAW_RED,
        E_SCREAM_R => DREAD_SCREAMER_RED,
        E_SCREAM_B => DREAD_SCREAMER_BLUE,
        E_BELLOW | E_BELLOW_GA => BLOODRUSH_BELLOW_YELLOW,
        E_GAUNT => GAUNTLETS_OF_TYRANNICAL_REX,
        E_SASH => SAVAGE_SASH,
        _ => 0,
    }
}

/// CleanUpCombatEffects で消えるか（今の攻撃に当たり、ターンの終わりまで残る効果ではない）。
/// Bellow は IsCombatEffectPersistent（CurrentEffectAbilities.php:2151）、Sash と -GOAGAIN は攻撃の効果ではない。
pub fn combat_effect_active(g: &Game, id: u8) -> bool {
    let _ = g;
    matches!(id, E_MAW | E_SCREAM_R | E_SCREAM_B | E_GAUNT)
}

// ======================= パワー =======================
/// 武器（とオーラ）の元のパワーの最大（GetHighestBaseWeaponPower、WeaponLogic.php:34-58）。
pub fn highest_weapon_power(g: &Game, player: u8) -> i16 {
    let me = &g.p[player as usize];
    let mut m = 0i16;
    for e in &me.chr[..me.n_chr as usize] {
        if is_weapon(e.card) {
            m = m.max(ci(e.card).power as i16);
        }
    }
    for &c in me.auras.as_slice() {
        m = m.max(ci(c).power as i16);
    }
    m
}

/// ModifiedPowerValue（CardLogic.php:4554-4605）: チェインの外のカードのパワー（追放・捨てる・ピッチ・墓地の判定）。
/// `*` のカードは CS_Num6PowBan（自分が 6 以上を追放した）を見る Diabolic Offering と、武器の最大の Rockyard Rodeo。
/// アイテムの修正（ItemsPowerModifiers）はこのプールに無い。
pub fn modified_power(g: &Game, c: u8, player: u8) -> i16 {
    let c = c & 0x7f;
    match c {
        DIABOLIC_OFFERING_BLUE => {
            if g.p[player as usize].num6_ban > 0 {
                6
            } else {
                0
            }
        }
        ROCKYARD_RODEO_BLUE => highest_weapon_power(g, player),
        _ => ci(c).power.max(0) as i16,
    }
}

/// チェインの攻撃の元のパワー（PowerValue、CardDictionary.php:1017-1026）。Diabolic Offering は手番の
/// CS_Num6PowPutIntoBanish を見る（ModifiedPowerValue と違う値を読む）。
#[inline]
pub fn chain_base_power(g: &Game, a: ChainCard) -> i16 {
    match a.card {
        DIABOLIC_OFFERING_BLUE => {
            if g.p[g.main as usize].num6_put > 0 {
                6
            } else {
                0
            }
        }
        ROCKYARD_RODEO_BLUE => highest_weapon_power(g, a.player),
        c => ci(c).power as i16,
    }
}

/// 防御の元の値（BlockValue、CardDictionary.php:906-907: Diabolic Offering は持ち主の CS_Num6PowPutIntoBanish）。
#[inline]
pub fn base_block(g: &Game, c: ChainCard) -> i16 {
    if c.card == DIABOLIC_OFFERING_BLUE {
        if g.p[c.player as usize].num6_put > 0 {
            6
        } else {
            0
        }
    } else {
        ci(c.card).block.max(0) as i16
    }
}

/// CardDiscarded（CardLogic.php:4520-4535）: 捨てたカードのパワーが 6 以上なら CS_Num6PowDisc。DISCARDCARD・DiscardCard・
/// DiscardRandom の経路から呼ぶ（ADDDISCARD・MZADDZONE は捨てる扱いでない）。
#[inline]
pub fn card_discarded(g: &mut Game, p: u8, c: u8) {
    if modified_power(g, c, p) >= 6 {
        let x = &mut g.p[p as usize].num6_disc;
        *x = x.saturating_add(1);
    }
}

/// 追放したカードのパワーが 6 以上のとき（CardSetters.php:140-149）。Hooves of the Shadowbeast の誘発（levia_k3.rs）。
#[inline]
pub fn on_banish6(g: &mut Game, card: u8, player: u8) {
    levia_k3::on_banish6(g, card, player); // v2 K3: Hooves of the Shadowbeast
}

// ======================= 墓地の置き換え =======================
/// AddGraveyardEffect（CardSetters.php:832-835）: 墓地に置かれる代わりに別のことが起きるなら行って真を返す。
/// Engulfing Shadows は代わりに持ち主の追放領域へ（PENCards.php:1545-1555、mod "NA"）。
#[inline]
pub fn grave_replaced(g: &mut Game, card: u8, player: u8, from: u8) -> bool {
    if super::levia_k1::grave_replaced(g, card, player, from) {
        return true; // v2 K1: Mark of the Beast
    }
    if card == ENGULFING_SHADOWS_YELLOW {
        let pow = modified_power(g, card, player);
        g.banish_card(card, player, from, BM_NONE, player, pow);
        return true;
    }
    false
}

/// 装備を追放する（BanishCardForPlayer(装備, …, "EQUIP")。BanishCard が DestroyCharacter(wasBanished) で取り除く: CardSetters.php:160-166）。
pub fn banish_equipment(g: &mut Game, player: u8, i: usize) {
    let pl = player as usize;
    if i >= g.p[pl].n_chr as usize {
        return;
    }
    if g.p[pl].chr[i].on_chain {
        v11_k4::remove_from_chain(g, player, g.p[pl].chr[i].card);
    }
    let c = g.p[pl].chr[i].card;
    let n = g.p[pl].n_chr as usize;
    g.p[pl].chr.copy_within(i + 1..n, i);
    g.p[pl].chr[n - 1] = Equip::default();
    g.p[pl].n_chr -= 1;
    let pow = modified_power(g, c, player);
    g.banish_card(c, player, F_EQUIP, BM_NONE, player, pow);
}

// ======================= 合法手 =======================
fn grave_face_up(g: &Game, p: u8) -> usize {
    g.p[p as usize].grave.as_slice().iter().filter(|&&c| c & FACE_DOWN == 0).count()
}

/// IsPlayRestricted（CardDictionary.php:2576-2601）と RequiresDiscard の手札の枚数（CardDictionary.php:1887-1891）。
pub fn play_restricted(g: &Game, p: u8, c: u8, from: u8) -> bool {
    let me = &g.p[p as usize];
    match c {
        GRAVELING_GROWL_RED | GRAVELING_GROWL_YELLOW => me.num6_put == 0,
        // 墓地 3 枚未満は出せない（CardDictionary.php:2580-2601）。3 枚以上でも表向きが 3 枚未満だと RandomBanish3GY の引き直しが
        // 終わらない（MONBrute.php:47-100）ので Talishar の合法手（行き止まりの除外）に出ない: 表向きの枚数で見る
        // （K3: 相手の Sunken Treasure で墓地が裏向きになった記録 /tmp/k3/r1/g31007 #75 で確認）
        ENDLESS_MAW_RED | BONEYARD_MARAUDER_RED | DREAD_SCREAMER_RED | DREAD_SCREAMER_BLUE => grave_face_up(g, p) < 3,
        WRECKER_ROMP_BLUE | BLOODRUSH_BELLOW_YELLOW => {
            // 手札からは自分を含めて 2 枚以上、それ以外は 1 枚以上
            if from == F_HAND {
                me.hand.len() < 2
            } else {
                me.hand.is_empty()
            }
        }
        _ => false,
    }
}

/// RequiresDiscard（CardDictionary.php:3557-）: 追加コストで手札を無作為に 1 枚捨てるカード。
#[inline]
pub fn requires_discard(c: u8) -> bool {
    matches!(c, WRECKER_ROMP_BLUE | BLOODRUSH_BELLOW_YELLOW)
}

/// 手札・アーセナルのカード（この担当のカード）をプレイできるか。他のカードは None。
pub fn hand_playable(g: &Game, p: u8, c: u8, phase: u8, main_ok: bool, from: u8, strict: bool) -> Option<bool> {
    if !is_mine(c) {
        return None;
    }
    let info = ci(c);
    let excl = if from == F_HAND { c } else { 0 };
    // 手札を無作為に 1 枚捨てる追加コスト: 払った後に手札が 1 枚残ること（残らない筋は巻き戻し = 行き止まり）
    let keep = requires_discard(c) as usize;
    let afford = |cost: i8| !strict || super::affordable_keep(g, p, cost, excl, keep);
    Some(match info.ty {
        TY_ATTACK | TY_ACTION => {
            main_ok && !play_restricted(g, p, c, from) && afford(info.cost - cost_reduction(g, p, c, from))
        }
        TY_DR => p == g.def() && g.is_hero_attack_target() && dr_window(g, phase) && afford(info.cost),
        _ => false,
    })
}

/// ピッチ置き場に 6 以上のパワーのカードがあるか（Gauntlets の IsPlayRestricted、SUPCards.php:1807-1815。ModifiedPowerValue "PITCH"）。
fn pitch_has_6(g: &Game, p: u8) -> bool {
    g.p[p as usize].pitch.as_slice().iter().any(|&c| modified_power(g, c, p) >= 6)
}

/// 装備・武器の起動（この担当の装備）。
pub fn equip_playable(g: &Game, p: u8, i: usize, phase: u8, main_ok: bool, strict: bool) -> bool {
    let _ = phase;
    let afford = |cost: i8| !strict || super::affordable(g, p, cost, 0);
    let e = g.p[p as usize].chr[i];
    if e.status != 2 {
        return false;
    }
    match e.card {
        // 種類 AA の起動: IsPlayable の静的な種類 → 能力の種類 AA で M フェイズと AP（CardDictionary.php:1876-1960）。
        // 1 ターンに 1 回は status（使うと 1、EquipPayAdditionalCosts の既定: CharacterAbilities.php 末尾）
        HEXAGORE_THE_DEATH_HYDRA => main_ok && afford(2),
        GAUNTLETS_OF_TYRANNICAL_REX => main_ok && !e.tapped && pitch_has_6(g, p) && (g.is_resolution_step() || afford(1)),
        SAVAGE_SASH | SCABSKIN_LEATHERS => main_ok,
        _ => false,
    }
}

/// 装備の起動の種類（GetAbilityType。武器は AA、他は A）。
#[inline]
pub fn equip_ability_type(c: u8) -> u8 {
    if is_weapon(c) {
        AT_AA
    } else {
        AT_A
    }
}

/// 起動のコスト（AbilityCost）。
#[inline]
pub fn equip_cost(c: u8) -> i8 {
    match c {
        HEXAGORE_THE_DEATH_HYDRA => 2,
        GAUNTLETS_OF_TYRANNICAL_REX => 1,
        _ => 0,
    }
}

/// 起動の go again（AbilityHasGoAgain: Gauntlets SUPCards.php:1831、Sash ActivatedAbilities.php:19）。
#[inline]
pub fn equip_go_again(c: u8) -> bool {
    matches!(c, GAUNTLETS_OF_TYRANNICAL_REX | SAVAGE_SASH)
}

/// EquipPayAdditionalCosts: Gauntlets はタップ（SUPCards.php:1823）、Sash は破壊（CharacterAbilities.php:1249）、
/// Hexagore・Scabskin は既定の「回数を 1 減らし、0 なら status 1」（runner で確認: Hexagore の status 2→1、piece 5 1→0）。
pub fn pay_zone_costs_equip(g: &mut Game, c: u8, p: u8, i: usize) {
    let pl = p as usize;
    match c {
        SAVAGE_SASH => g.destroy_character(p, i),
        _ => {
            let e = &mut g.p[pl].chr[i];
            // Gauntlets: タップに加えて既定の処理も走る（記録で確認: 起動後 status 1・タップ 1。g12013 #30）
            if c == GAUNTLETS_OF_TYRANNICAL_REX {
                e.tapped = true;
            }
            e.uses = e.uses.saturating_sub(1);
            if e.uses == 0 {
                e.status = 1;
            }
        }
    }
}

// ======================= コスト =======================
/// LayerStepPower（CombatChain.php:2195-2214）の見積もり: 層のステップの攻撃のパワー（効果 + ModifiedPowerValue "LAYER"）。
/// 層に積まれる前（合法手の判定）でも同じ式で求める。当たる効果は Bellow（Brute）と Gauntlets（どの攻撃にも）。
fn layer_step_power(g: &Game, p: u8, c: u8) -> i16 {
    let mut pow = modified_power(g, c, p);
    for e in &g.eff[..g.n_eff as usize] {
        if e.player != p || e.active {
            continue;
        }
        match e.id {
            E_BELLOW if ci(c).class & CL_BRUTE != 0 => pow += 2,
            E_GAUNT => pow += 1,
            // Exorcism は攻撃がチェインに乗るまで効果に残り、どのカードにも効く（IARCards.php:4820-4826）。
            // 層のステップの攻撃力にも入る（LayerStepPower、CombatChain.php:2195）
            super::levia_k3::E_EXOR => pow += 3,
            _ => {}
        }
    }
    pow
}

/// Savage Sash の効果で減るコスト（消費しない。合法手の判定とプレイ時のコストの両方）。
pub fn cost_reduction(g: &Game, p: u8, c: u8, from: u8) -> i8 {
    if from == F_EQUIP || from == F_PLAY || ci(c).ty != TY_ATTACK {
        return 0;
    }
    let n = g.eff[..g.n_eff as usize].iter().filter(|e| e.id == E_SASH && e.player == p).count();
    if n == 0 || layer_step_power(g, p, c) < 6 {
        return 0;
    }
    n as i8
}

/// プレイ時のコストの修正（CurrentEffectCostModifiers、NetworkingLibraries.php:2846）。負の値で減る。
/// LayerStepPower は層のステップ（IsLayerStep）でなければ 0 なので、そのときは減らない。
pub fn cost_modifier(g: &Game, card: u8, from: u8) -> i8 {
    if !is_layer_step(g) {
        return 0;
    }
    -cost_reduction(g, g.current, card, from)
}

// ======================= 追加コスト（無作為） =======================
/// 支払い中のカードの層（PROCESSTARGET と同じ探し方）。
fn pending_layer(g: &mut Game) -> Option<&mut Layer> {
    let (c, f, p) = (g.pend_card, g.pend_from, g.current);
    g.layers[..g.n_layers as usize].iter_mut().find(|l| l.kind == LK_CARD && l.card == c && l.from == f && l.player == p)
}

/// RandomBanish3GY（MONBrute.php:47-100）: 墓地から無作為に 3 枚を取り除き、追放する。裏向きのカードが出たら引き直す。
/// 戻り値は「6 以上のパワーを追放した数（あれば Diabolic Offering も数える）」の min(.., 3)。
/// 推測・違い: 表向きが 3 枚未満だと Talishar は引き直しを続けて止まらない。エンジンは表向きが無くなったら止める（TODO.md）。
pub fn random_banish3_gy(g: &mut Game, p: u8) -> u8 {
    let pl = p as usize;
    if g.p[pl].grave.is_empty() {
        return 0;
    }
    let mut taken = [0u8; 3];
    let mut n6 = 0u8;
    let mut dia = 0u8;
    let mut k = 0;
    while k < 3 {
        if g.p[pl].grave.is_empty() || grave_face_up(g, p) == 0 {
            break;
        }
        let i = g.random_grave_index(p);
        let c = g.p[pl].grave.c[i];
        if c & FACE_DOWN != 0 {
            continue; // 引き直し（$i--）
        }
        if modified_power(g, c, p) >= 6 {
            n6 += 1;
        } else if c == DIABOLIC_OFFERING_BLUE {
            dia += 1;
        }
        g.p[pl].grave.remove(i);
        taken[k] = c;
        k += 1;
    }
    if n6 > 0 {
        n6 += dia;
    }
    for &c in &taken[..k] {
        let pow = modified_power(g, c, p);
        g.banish_card(c, p, F_GY, BM_NONE, p, pow);
    }
    n6.min(3)
}

/// PayAdditionalCosts（NetworkingLibraries.php:4035-4043 RequiresDiscard、4180-4199 RandomBanish3GY）。
pub fn pay_additional_costs(g: &mut Game, card: u8, from: u8) {
    if from == F_EQUIP || from == F_PLAY {
        return;
    }
    let p = g.current;
    match card {
        WRECKER_ROMP_BLUE | BLOODRUSH_BELLOW_YELLOW => {
            let d = g.discard_random(p);
            // CS_AdditionalCosts = 捨てたカード（層の additionalCosts になる）。Bellow（攻撃でない・対象なし）だけ読むので、
            // その層の target に入れる（Wrecker Romp の層の target は攻撃対象なので書かない）
            if card == BLOODRUSH_BELLOW_YELLOW {
                if let Some(l) = pending_layer(g) {
                    l.target = d as u16;
                }
            }
        }
        ENDLESS_MAW_RED | DREAD_SCREAMER_RED | DREAD_SCREAMER_BLUE => {
            if random_banish3_gy(g, p) > 0 {
                let id = match card {
                    ENDLESS_MAW_RED => E_MAW,
                    DREAD_SCREAMER_RED => E_SCREAM_R,
                    _ => E_SCREAM_B,
                };
                g.add_effect(id, p, 0);
            }
        }
        BONEYARD_MARAUDER_RED => {
            random_banish3_gy(g, p);
        }
        _ => {}
    }
}

// ======================= 解決 =======================
/// PlayAbility（この担当のカード・起動）。
pub fn play_ability(g: &mut Game, l: Layer) {
    let p = l.player;
    match (l.from, l.card) {
        // MONBrute.php:8-15: 6 から追放領域の Blood Debt の枚数を引いた分のダメージを自分に（DamageTrigger: DEALDAMAGE を前に積む）
        (F_EQUIP, HEXAGORE_THE_DEATH_HYDRA) => {
            let dmg = 6 - g.blood_debt_count(p) as i16;
            if dmg > 0 {
                g.prepend_dq(OP_DEALDAMAGE, p, dmg as u16, false);
            }
        }
        (F_EQUIP, GAUNTLETS_OF_TYRANNICAL_REX) => g.add_effect(E_GAUNT, p, 0),
        (F_EQUIP, SAVAGE_SASH) => g.add_effect(E_SASH, p, 0),
        // WTRShared.php:160-165: ダイスの目の半分（切り捨て）の AP。目は層を解決する直前に振る（CardLogic.php:571 RequiresDieRoll。
        // その目が CS_DieRoll に残っていればもう振らない: CardDictionary.php:4304）
        (F_EQUIP, SCABSKIN_LEATHERS) => {
            let r = if g.p[p as usize].die_roll > 0 { g.p[p as usize].die_roll } else { g.roll_die(p) };
            if p == g.main {
                g.ap += (r / 2) as i8;
            }
        }
        (F_EQUIP, _) => {}
        (_, BLOODRUSH_BELLOW_YELLOW) => {
            // WTRShared.php:168-175
            g.add_effect(E_BELLOW, p, 0);
            let d = l.target as u8;
            if d != 0 && modified_power(g, d, p) >= 6 {
                g.add_effect(E_BELLOW_GA, p, 0);
                g.draw(p, true);
                g.draw(p, true);
                // ResolveGoAgain をここで呼ぶ（-GOAGAIN を使って AP +1）。後の Await の ResolveGoAgain はもう何も得ない
                super::resolve_go_again(g, l);
            }
        }
        _ => {}
    }
}

/// 起動・非アタックアクションの go again の効果を使う（CurrentEffectGrantsNonAttackActionGoAgain、CurrentEffectAbilities.php:1650-1700）。
pub fn take_naa_go_again(g: &mut Game, p: u8) -> bool {
    match g.eff[..g.n_eff as usize].iter().position(|e| e.id == E_BELLOW_GA && e.player == p) {
        Some(i) => {
            g.remove_effect_at(i);
            true
        }
        None => false,
    }
}

/// 攻撃が始まったとき: 今ターンの効果をこの攻撃に当てる（mod.rs on_attack の末尾から）。
pub fn on_attack(g: &mut Game, card: u8, _from: u8) {
    let m = g.main;
    let brute = ci(card).class & CL_BRUTE != 0;
    for k in 0..g.n_eff as usize {
        let e = g.eff[k];
        if e.player != m || e.active {
            continue;
        }
        match e.id {
            E_MAW => {
                g.chain[0].pow_mod += 3;
                g.eff[k].active = true;
            }
            E_GAUNT => {
                g.chain[0].pow_mod += 1;
                g.eff[k].active = true;
            }
            E_SCREAM_R | E_SCREAM_B => {
                g.cc_ga = true;
                g.eff[k].active = true;
            }
            // ターンの終わりまで、Brute の攻撃ごとに当たる（active にしない）
            E_BELLOW if brute => g.chain[0].pow_mod += 2,
            _ => {}
        }
    }
}

// ======================= Carrion Husk =======================
/// チェインが閉じて防御した装備が離れるとき（CombatChainClosedCharacterEffects、CoreLogic.php:1703-1706）: Carrion Husk を追放。
/// 処理したら真（Temper・Battleworn の処理を飛ばす）。
pub fn equip_leaves_chain(g: &mut Game, c: ChainCard) -> bool {
    if c.card != CARRION_HUSK {
        return false;
    }
    // 状態を 0 にしてから BanishCardForPlayer(…, "EQUIP")。BanishCard の FindCharacterIndex（Search.php:681-690）は状態 0 の
    // 装備を見つけないので DestroyCharacter(-1, skipDestroy) は何もせず（CardSetters.php:163-166、CoreLogic.php:2869）、
    // キャラクターの配列には状態 0 の Carrion Husk が残る（記録 /tmp/L0/rec/husk の状態で確かめた）。
    if let Some(k) = g.p[c.player as usize].chr_slot(CARRION_HUSK) {
        g.p[c.player as usize].chr[k].status = 0;
        let pow = modified_power(g, CARRION_HUSK, c.player);
        g.banish_card(CARRION_HUSK, c.player, F_EQUIP, BM_NONE, c.player, pow);
    }
    true
}

/// 手番の始め（StartTurnAbilities → CharacterStartTurnAbility、CharacterAbilities.php:34-61）: ライフ 13 以下なら Carrion Husk を追放。
/// キャラクターの配列を後ろから見る（CoreLogic.php:362）。
pub fn start_turn(g: &mut Game) {
    let m = g.main;
    if let Some(k) = g.p[m as usize].chr_slot(CARRION_HUSK) {
        if g.p[m as usize].chr[k].status == 2 && g.p[m as usize].life <= 13 {
            banish_equipment(g, m, k);
        }
    }
}

// ======================= Blood Debt =======================
/// IsImmuneToBloodDebt（MONTalent.php:185-193）。
pub fn immune_to_blood_debt(g: &Game, p: u8) -> bool {
    let me = &g.p[p as usize];
    me.chr[0].card == LEVIA_SHADOWBORN_ABOMINATION && me.chr[0].status == 2 && me.num6_put > 0
}

/// BeginEndPhaseEffectTriggers の末尾（CurrentEffectAbilities.php:2346,2365）: 手番の追放領域の表向きの Blood Debt の枚数で誘発。
pub fn begin_end_phase_triggers(g: &mut Game) {
    let m = g.main;
    let n = g.blood_debt_count(m);
    if n > 0 {
        g.add_layer(Layer { kind: LK_TRIGGER, player: m, card: 0, idx: n.min(255) as u8, ability: TRIG_BLOOD_DEBT, ..Default::default() });
    }
}

/// "BLOODDEBT" の解決（CardLogic.php:2311-2338）。ライフが 13 を上から越えるときは 13 までをすぐ失い、残りを失う。
/// Levia, Redeemed（インベントリ）への変身の YESNO は扱わない（runner のシナリオでインベントリを空にする。TODO.md）。
pub fn process_blood_debt(g: &mut Game, l: Layer) {
    g.ctx = CTX_BLOODDEBT;
    let m = g.main;
    if immune_to_blood_debt(g, m) {
        return;
    }
    let n = l.idx as i16;
    if n > 0 {
        g.p[m as usize].life -= n;
    }
}

/// ターンの終わり（FinalizeTurn の ResetMainClassState）に今ターンの数を戻す。追放の「このターンにプレイしてよい」も消える
/// （UnsetTurnBanish、CoreLogic.php:1337-1352）。
#[inline]
pub fn reset_turn(p: &mut Player) {
    p.num6_ban = 0;
    p.num6_put = 0;
    p.banished_n = 0;
    p.num6_disc = 0;
    p.bd_banished = 0;
    p.die_roll = 0;
    p.high_roll = 0;
    p.ban_tt = 0;
}
