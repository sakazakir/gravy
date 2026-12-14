//! v2（Levia）担当 K1: IAR の Shadow Brute の攻撃 12 枚と、それが作るトークン 2 種。
//!
//! カード: Cleave the Heavens（赤・青）、Feeding Frenzy（赤・青）、Rumbling Hunger（赤・青）、Feasting Shadowbeast（赤）、
//! Beckoning Hunger（赤）、Consuming Lash（黄）、Fallen Herald（黄）、Blood Harvest、Mark of the Beast（黄）。
//! トークン: Blasmophet, the Insatiable Hunger（Ally。Rumbling Hunger・Beckoning Hunger が作る）、
//! Gate to i'Arathael（オーラ。Cleave the Heavens の能力が作る）。
//!
//! 根拠（Talishar、/tmp/Talishar のコミット b34ad12b）は各関数のコメントに ファイル:行 で書く。
//! 番号の割り当て（K_common.md）: 効果 E_ 100〜109、DQ の操作 OP_ 60〜69、フェイズ PH_ 25〜27、誘発 TR_ 40〜49。
#![allow(unused_imports)]

use super::*;

// ---- 今ターンの効果（E_*、K1 の範囲 100〜109）----
/// "blasmophet_the_insatiable_hunger"（uid = その Ally の uid）: 追放領域の Blood Debt のアクションを 1 回プレイしてよい
/// （IARCards.php:1486-1501 GenerateEffect、CardDictionary.php:4129）
pub const E_BLASMO: u8 = 100;

/// "consuming_lash_yellow": 次の攻撃に go again（IARCards.php:2410-2420）
pub const E_LASH: u8 = 101;
/// "fallen_herald_yellow": 次のダメージを合計 4 まで防ぐ（uid = 残りの量。IARCards.php:6642-6652、FloatingPrevention OMNShared.php:135-147）。
/// 防ぐ効果の選択（A_EFFECT、区間 64）の引数は効果 ID の下 6 ビット（102 → 38。64 未満の効果 ID 24〜39 は空きなので重ならない）
pub const E_HERALD: u8 = 102;
/// "gate_to_iarathael"（uid = 追放領域の添字。カードが追放領域を離れたら GATE_GONE）: その追放のカードをプレイしてよい
/// （IARCards.php:924-932、CardDictionary.php:4123-4125）
pub const E_GATE: u8 = 103;
/// E_GATE の対象のカードが追放領域を離れた後（Talishar では固有 ID の合わない効果としてターンの終わりまで残る）
pub const GATE_GONE: u16 = 0xFFFF;

// ---- ボタン（BTN_*。追放からのプレイの方法、NetworkingLibraries.php:2615-2636。v1.1 K1 の 2・3 の続き）----
pub const BTN_MODE_GATE: u8 = 4; // "Gate_to_iArathael"
pub const BTN_MODE_BLASMO: u8 = 5; // "Blasmophet_the_Insatiable_Hunger"

// ---- 選択肢のゾーン（Opt.zone だけ。A_CHOOSE の 4 ビットには入れず、行動は A_BANISH(カード) にする）----
pub const Z_MYBANISH: u8 = 16;

// ---- 誘発の引数（TR_*、K1 の範囲 40〜49。Layer.ability）----
/// 攻撃時の誘発（ATTACKTRIGGER）: デッキの上を追放する
pub const TR_K1_ATTACK: u8 = 40;
/// ヒット時の誘発（ONHITEFFECT）
pub const TR_K1_HIT: u8 = 41;

// ---- 決定キューの操作（OP_*、K1 の範囲 60〜69）----
/// 追放からのプレイの方法が 2 つ以上あるときの BUTTONINPUT（p = 方法のビット: bit0 Gate、bit1 Blasmophet）
pub const OP_K1_MODE_CHOICE: u8 = 65;
/// SETCLASSSTATE CS_BanishPlayMode
pub const OP_K1_MODE_SET: u8 = 66;
/// 選択の無い小さな操作（p = K1S_*）
pub const OP_K1_STATIC: u8 = 67;
/// PASSPARAMETER "Attack"（SETABILITYTYPEATTACK の前半。後ろに OP_SETABILITY を積む）
pub const K1S_ATTACK: u16 = 1;
/// PASSPARAMETER + BANISHCARD "HAND" + CONVERTLAYERTOABILITY（能力として使ったカードを追放し、層を能力にする）
pub const K1S_ABILITY_BANISH: u16 = 2;
/// Gate to i'Arathael の対象: MYBANISH の Blood Debt のアクション → CHOOSEMULTIZONE（SetTargets、CoreLogic.php:4811-4835）
pub const OP_K1_GATE_OPTS: u8 = 68;
/// SetLayerTarget（Gate の層の target = 追放領域の添字 + 1）
pub const OP_K1_GATE_SET: u8 = 69;
/// Blasmophet の終了フェイズ: MYHAND → MAYCHOOSEMULTIZONE（手札が無ければ PASS。IARCards.php:1455-1466）
pub const OP_K1_BLASMO_OPTS: u8 = 60;
/// 選んだ手札を追放する（MZBanish + MZRemove）
pub const OP_K1_BLASMO_BANISH: u8 = 61;
/// 飢えの判定（SpecificLogic、IARCards.php:1476-1484。p = Ally の添字）
pub const OP_K1_BLASMO_CHECK: u8 = 62;
/// Unique の規則: 同じ名前（Blasmophet）の Ally から 1 体を選ぶ（CHOOSEMULTIZONE。IARShared.php:84-127）
pub const OP_K1_UNIQUE_OPTS: u8 = 63;
/// 選んだ Ally を取り除く（ProcessUnique、IARShared.php:129-139）
pub const OP_K1_UNIQUE_DO: u8 = 64;

#[inline]
pub fn is_mine(c: u8) -> bool {
    matches!(
        c,
        CLEAVE_THE_HEAVENS_RED
            | CLEAVE_THE_HEAVENS_BLUE
            | FEEDING_FRENZY_RED
            | FEEDING_FRENZY_BLUE
            | RUMBLING_HUNGER_RED
            | RUMBLING_HUNGER_BLUE
            | FEASTING_SHADOWBEAST_RED
            | BECKONING_HUNGER_RED
            | CONSUMING_LASH_YELLOW
            | FALLEN_HERALD_YELLOW
            | BLOOD_HARVEST
            | MARK_OF_THE_BEAST_YELLOW
            | BLASMOPHET_THE_INSATIABLE_HUNGER
            | GATE_TO_IARATHAEL
    )
}

#[inline]
pub fn is_my_effect(id: u8) -> bool {
    (100..=109).contains(&id)
}

#[inline]
pub fn is_my_op(op: u8) -> bool {
    (60..=69).contains(&op)
}

pub fn effect_name(id: u8) -> &'static str {
    match id {
        E_BLASMO => "blasmophet_the_insatiable_hunger",
        E_GATE => "gate_to_iarathael",
        E_LASH => "consuming_lash_yellow",
        E_HERALD => "fallen_herald_yellow",
        _ => "?",
    }
}

pub fn effect_card(id: u8) -> u8 {
    match id {
        E_BLASMO => BLASMOPHET_THE_INSATIABLE_HUNGER,
        E_GATE => GATE_TO_IARATHAEL,
        E_LASH => CONSUMING_LASH_YELLOW,
        E_HERALD => FALLEN_HERALD_YELLOW,
        _ => 0,
    }
}

/// CleanUpCombatEffects で消えるか。
pub fn combat_effect_active(_g: &Game, id: u8) -> bool {
    id == E_LASH // CombatEffectActive は常に真（IARCards.php:2414-2416）
}

/// 名前に "Blasmophet" を含む Ally（Unique の規則の Moniker、CardDictionary.php:4880-4885。ControlsBlasmo、IARShared.php:142-153）。
#[inline]
fn is_blasmo(c: u8) -> bool {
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
/// Deck::BanishTop（Classes/Deck.php:88-101）: デッキの上を表向きで追放する。追放した側は `p`（$currentPlayer）。
/// デッキから効果で追放された Back Alley Breakline は誘発する（CardSetters.php:120-124: $from == "DECK" で $EffectContext が
/// アクションのとき。呼ぶのは攻撃アクションの誘発だけなので常に当たる）。
pub fn banish_top(g: &mut Game, p: u8) -> u8 {
    let pl = p as usize;
    if g.p[pl].deck.is_empty() {
        return 0;
    }
    let c = g.p[pl].deck.remove(0);
    g.kn_deck_removed(p, 0, c, false);
    if v11_k2::is_back_alley(c) {
        g.add_layer(Layer { kind: LK_TRIGGER, player: p, card: c, ..Default::default() });
    }
    let pow = levia::modified_power(g, c, p);
    g.banish_card(c, p, F_DECK, BM_NONE, p, pow);
    c
}

/// 手札の添字 i のカードを表向きで追放する（BANISHCARD "HAND"・MZBanish "MYHAND"）。
fn banish_from_hand(g: &mut Game, p: u8, i: usize) -> u8 {
    let pl = p as usize;
    if i >= g.p[pl].hand.len() {
        return 0;
    }
    let c = g.p[pl].hand.remove(i);
    g.kn_hand_public(p, c);
    let pow = levia::modified_power(g, c, p);
    g.banish_card(c, p, F_HAND, BM_NONE, p, pow);
    c
}

/// AddGraveyardEffect の後の switch（CardSetters.php:836-839）: Mark of the Beast は墓地に置かれる代わりに追放（mod "NA" = 表向き）。
/// $cardController は既定の ""（どの経路も渡していない）なので、どちらの墓地へ置かれるときも持ち主の追放領域へ。
#[inline]
pub fn grave_replaced(g: &mut Game, card: u8, player: u8, from: u8) -> bool {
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
        FEEDING_FRENZY_RED | FEEDING_FRENZY_BLUE | FEASTING_SHADOWBEAST_RED | BECKONING_HUNGER_RED => {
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
    if matches!(a.card, RUMBLING_HUNGER_RED | RUMBLING_HUNGER_BLUE | BECKONING_HUNGER_RED) {
        g.add_layer(Layer { kind: LK_TRIGGER, player: g.main, card: a.card, ability: TR_K1_HIT, ..Default::default() });
    }
}

/// 誘発の解決（ProcessTrigger → ProcessAttackTrigger / HitEffect）。
pub fn process_trigger(g: &mut Game, l: Layer) {
    let p = l.player;
    match (l.card, l.ability) {
        // IARCards.php:1545-1548、7056-7059、7097-7100
        (FEEDING_FRENZY_RED | FEEDING_FRENZY_BLUE | FEASTING_SHADOWBEAST_RED | BECKONING_HUNGER_RED, TR_K1_ATTACK) => {
            banish_top(g, p);
        }
        // IARCards.php:7016-7023: このターンに 6 以上のパワーを追放していれば Blasmophet を作り、攻撃に go again
        (RUMBLING_HUNGER_RED | RUMBLING_HUNGER_BLUE, TR_K1_HIT) => {
            if g.p[p as usize].num6_ban > 0 {
                play_blasmo(g, p);
                g.cc_go_again = true; // GiveAttackGoAgain（CCS_CurrentAttackGainedGoAgain）
            }
        }
        // IARCards.php:1554-1556
        (BECKONING_HUNGER_RED, TR_K1_HIT) => play_blasmo(g, p),
        _ => {}
    }
}

// ======================= Blasmophet, the Insatiable Hunger =======================
/// PlayAlly（AllyAbilities.php:3-75）: トークンの Ally を場に出し、EntersArenaAbility（その Ally の uid つきの効果、
/// IARCards.php:1486-1501）、Unique の規則（CheckUnique、IARShared.php:84-127）。
pub fn play_blasmo(g: &mut Game, p: u8) {
    let pl = p as usize;
    let uid = g.new_uid();
    let n0 = g.p[pl].n_allies;
    g.p[pl].add_ally(Ally { card: BLASMOPHET_THE_INSATIABLE_HUNGER, status: 2, life: ci(BLASMOPHET_THE_INSATIABLE_HUNGER).ally_health, tapped: false, uid, power: 0 });
    if g.p[pl].n_allies == n0 {
        return; // 溢れ（ally_over）
    }
    g.add_effect(E_BLASMO, p, uid);
    check_unique(g, p);
}

/// CheckUnique: 同じ Moniker（Blasmophet）の Ally が 2 体以上なら、1 体を選んで取り除く（選択は必須）。
fn check_unique(g: &mut Game, p: u8) {
    if g.p[p as usize].allies().iter().filter(|a| is_blasmo(a.card)).count() > 1 {
        g.add_dq(OP_K1_UNIQUE_OPTS, p, 0, false);
        g.add_dq(OP_K1_UNIQUE_DO, p, 0, true);
    }
}

/// Ally が場を離れたとき（RemoveAllyEffects、AllyAbilities.php:110-118）: その Ally の効果を消す。
pub fn ally_removed(g: &mut Game, _player: u8, a: Ally) {
    if a.card == BLASMOPHET_THE_INSATIABLE_HUNGER {
        if let Some(k) = g.eff[..g.n_eff as usize].iter().position(|e| e.id == E_BLASMO && e.uid == a.uid) {
            g.remove_effect_at(k);
        }
    }
}

/// 手番の始め（AllyStartTurnAbilities、AllyAbilities.php:220-245）: 手番 → 非手番の順に、場の Blasmophet ごとに効果を足す
/// （StartTurnAbility / OppStartTurnAbility → GenerateEffect、IARCards.php:1491-1497）。
pub fn start_turn(g: &mut Game) {
    for p in [g.main, 1 - g.main] {
        for i in 0..g.p[p as usize].n_allies as usize {
            let a = g.p[p as usize].allies[i];
            if a.card == BLASMOPHET_THE_INSATIABLE_HUNGER {
                g.add_effect(E_BLASMO, p, a.uid);
            }
        }
    }
}

/// 終了フェイズの始まり（EndStep → AllyBeginEndPhaseTriggers、AllyAbilities.php:485-518）: 手番 → 非手番の順に、場の Blasmophet ごとに
/// 「手札を 1 枚追放してよい → このターンに Blood Debt を追放していなければ去る」を決定キューに積む（誘発の層ではない。
/// IARCards.php:1455-1474 PermanentEndPhaseAbility / DefenderPermanentEndPhaseAbility）。
pub fn end_step(g: &mut Game) {
    for p in [g.main, 1 - g.main] {
        for i in 0..g.p[p as usize].n_allies as usize {
            if g.p[p as usize].allies[i].card != BLASMOPHET_THE_INSATIABLE_HUNGER {
                continue;
            }
            // 手札の有無は積むときに見る（:1458）
            if !g.p[p as usize].hand.is_empty() {
                g.add_dq(OP_K1_BLASMO_OPTS, p, 0, false);
                g.add_dq(OP_K1_BLASMO_BANISH, p, 0, true);
            }
            g.add_dq(OP_K1_BLASMO_CHECK, p, i as u16, false);
        }
    }
}

// ======================= 決定キューの操作 =======================
pub fn exec_op(g: &mut Game, f: Frame, last: Lr) -> Ret {
    let p = f.player;
    let pl = p as usize;
    match f.op {
        OP_K1_BLASMO_OPTS => {
            let n = g.p[pl].hand.len();
            if n == 0 {
                return Ret::Static(Lr::Pass);
            }
            g.n_opts = 0;
            for i in 0..n {
                push_opt(g, Z_MYHAND, i);
            }
            g.ctx = BLASMOPHET_THE_INSATIABLE_HUNGER;
            prompt(g, PH_MAYCHOOSEMZ, BLASMOPHET_THE_INSATIABLE_HUNGER)
        }
        OP_K1_BLASMO_BANISH => match last {
            Lr::Mz(Z_MYHAND, i) => {
                let c = banish_from_hand(g, p, i as usize);
                Ret::Static(Lr::Card(c))
            }
            _ => Ret::Static(Lr::Pass),
        },
        OP_K1_BLASMO_CHECK => {
            let i = f.p as usize;
            if i < g.p[pl].n_allies as usize && g.p[pl].allies[i].card == BLASMOPHET_THE_INSATIABLE_HUNGER && g.p[pl].bd_banished == 0 {
                g.destroy_ally(p, i);
            }
            Ret::Static(Lr::Num(0))
        }
        OP_K1_UNIQUE_OPTS => {
            g.n_opts = 0;
            for i in 0..g.p[pl].n_allies as usize {
                if is_blasmo(g.p[pl].allies[i].card) {
                    push_opt(g, Z_MYALLY, i);
                }
            }
            if g.n_opts < 2 {
                g.n_opts = 0;
                return Ret::Static(Lr::Pass);
            }
            prompt(g, PH_CHOOSEMZ, BLASMOPHET_THE_INSATIABLE_HUNGER)
        }
        OP_K1_UNIQUE_DO => {
            if let Lr::Mz(Z_MYALLY, i) = last {
                if (i as usize) < g.p[pl].n_allies as usize {
                    // Destroy(skipDestroy: true): 死亡時の能力は起きない。このプールの Blasmophet に死亡時の能力は無い
                    g.destroy_ally(p, i as usize);
                }
            }
            check_unique(g, p);
            Ret::Static(Lr::Num(0))
        }
        OP_K1_MODE_CHOICE | OP_K1_MODE_SET => exec_mode_op(g, f, last),
        OP_K1_STATIC | OP_K1_GATE_OPTS | OP_K1_GATE_SET => exec_modal_op(g, f, last),
        _ => {
            debug_assert!(false, "unknown K1 op {}", f.op);
            Ret::Static(last)
        }
    }
}

// ======================= 追放からのプレイ =======================
/// ボタンの名前（BUTTONINPUT の選択肢。照合用）。
pub fn button_label(b: u8) -> Option<&'static str> {
    match b {
        BTN_MODE_GATE => Some("Gate_to_iArathael"),
        BTN_MODE_BLASMO => Some("Blasmophet_the_Insatiable_Hunger"),
        _ => None,
    }
}

/// GetBanishPlayModes（NetworkingLibraries.php:2615-2636）のうちこの担当の方法: bit0 Gate（その位置に付いた効果）、
/// bit1 Blasmophet（Blood Debt のアクション・攻撃アクションで、Blasmophet の効果がある）。裏向きは不可（CardDictionary.php:4111）。
pub fn banish_modes(g: &Game, p: u8, i: usize) -> u8 {
    let me = &g.p[p as usize];
    if i >= me.banish.len() {
        return 0;
    }
    let c = me.banish.c[i];
    if c & FACE_DOWN != 0 {
        return 0;
    }
    let info = ci(c);
    let mut m = 0;
    for e in &g.eff[..g.n_eff as usize] {
        if e.player != p {
            continue;
        }
        match e.id {
            E_GATE if e.uid as usize == i => m |= 1,
            E_BLASMO if info.blood_debt && matches!(info.ty, TY_ACTION | TY_ATTACK) => m |= 2,
            _ => {}
        }
    }
    m
}

/// 追放からプレイできるようにする効果があるか（合法手の列挙の早い打ち切り用）。
#[inline]
fn has_banish_play_effect(g: &Game, p: u8) -> bool {
    g.eff[..g.n_eff as usize].iter().any(|e| e.player == p && matches!(e.id, E_GATE | E_BLASMO))
}

/// 追放領域のカードのプレイ（mode 14）を合法手に足す（IsPlayable の BANISH の分岐、CardDictionary.php:1745-1750）。
pub fn gen_banish_moves(g: &Game, p: u8, phase: u8, main_ok: bool, shortcut: bool, strict: bool, out: &mut ActionList) {
    if !has_banish_play_effect(g, p) {
        return;
    }
    let me = &g.p[p as usize];
    for i in 0..me.banish.len() {
        let c = me.banish.c[i];
        if c & FACE_DOWN != 0 || banish_modes(g, p, i) == 0 {
            continue;
        }
        if super::hand_playable(g, p, c, phase, main_ok, F_BANISH, strict) && !(shortcut && super::is_shortcut_action(c, F_BANISH)) {
            out.push(Action::new(A_BANISH, c));
        }
    }
}

/// A_BANISH の適用: 選択（Gate の対象）ならその選択肢、そうでなければプレイできる最初の同名のカードをプレイする
/// （記録の合法手は同じ正規化入力の最初の 1 つ: tools/talishar/legal.php:414）。
pub fn apply_banish(g: &mut Game, card: u8) {
    let p = g.current;
    if matches!(g.phase, PH_CHOOSEMZ | PH_MAYCHOOSEMZ) {
        for k in 0..g.n_opts as usize {
            let o = g.opts[k];
            if o.zone == Z_MYBANISH && g.p[p as usize].banish.c[o.idx as usize] & 0x7f == card {
                g.continue_dq(Lr::Mz(Z_MYBANISH, o.idx));
                return;
            }
        }
        return;
    }
    let n = g.p[p as usize].banish.len();
    if let Some(i) = (0..n).find(|&i| g.p[p as usize].banish.c[i] == card && banish_modes(g, p, i) != 0) {
        g.play_card(card, F_BANISH, i as u8);
    }
}

/// AddPrePitchDecisionQueue の冒頭（NetworkingLibraries.php:3487-3496）: 方法が 1 つならそれ、2 つ以上ならボタンで選ぶ。
pub fn banish_prepitch(g: &mut Game, _card: u8, idx: u8) {
    let p = g.current;
    let m = banish_modes(g, p, idx as usize);
    g.ban_mode = 0; // PlayCard の 1 回目に "-"（:2767）
    match m {
        1 => g.ban_mode = BTN_MODE_GATE,
        2 => g.ban_mode = BTN_MODE_BLASMO,
        3 => {
            g.add_dq(OP_K1_MODE_CHOICE, p, m as u16, false);
            g.add_dq(OP_K1_MODE_SET, p, 0, true);
        }
        _ => {}
    }
}

/// ApplyBanishPlayMode（NetworkingLibraries.php:2638-2660。PlayCard の 2 回目 :2827）: 使った方法の効果を消す。
pub fn apply_banish_mode(g: &mut Game) {
    if g.pend_from != F_BANISH {
        return;
    }
    let p = g.current;
    match g.ban_mode {
        BTN_MODE_GATE => {
            let i = g.pend_idx as u16;
            if let Some(k) = g.eff[..g.n_eff as usize].iter().position(|e| e.id == E_GATE && e.player == p && e.uid == i) {
                g.remove_effect_at(k);
            }
        }
        BTN_MODE_BLASMO => {
            // SearchCurrentTurnEffects(…, remove) は後ろから探して最初の 1 つを消す
            g.remove_last_effect(E_BLASMO, p);
        }
        _ => {}
    }
    g.ban_mode = 0;
}

/// 支払いの後、プレイしたカードを追放領域から取り除く（NetworkingLibraries.php:3139-3141）。
pub fn pay_banish(g: &mut Game, card: u8, from: u8, idx: u8) {
    if from != F_BANISH {
        return;
    }
    let p = g.current;
    let i = idx as usize;
    if i < g.p[p as usize].banish.len() && g.p[p as usize].banish.c[i] & 0x7f == card {
        g.banish_remove(p, i);
    }
}

/// 追放領域の添字 i が取り除かれる前に呼ばれる（game.rs banish_remove）: 位置に付いた効果（Gate）の添字を詰める。
pub fn on_banish_remove(g: &mut Game, player: u8, i: usize) {
    for e in g.eff[..g.n_eff as usize].iter_mut() {
        if e.id == E_GATE && e.player == player && e.uid != GATE_GONE {
            if e.uid as usize == i {
                e.uid = GATE_GONE;
            } else if e.uid as usize > i {
                e.uid -= 1;
            }
        }
    }
}

/// K1 の決定キューの操作のうち、追放からのプレイのもの。
fn exec_mode_op(g: &mut Game, f: Frame, last: Lr) -> Ret {
    match f.op {
        OP_K1_MODE_CHOICE => {
            g.n_opts = 0;
            for (b, bit) in [(BTN_MODE_GATE, 1u16), (BTN_MODE_BLASMO, 2u16)] {
                if f.p & bit != 0 {
                    g.opts[g.n_opts as usize] = Opt { zone: 0, idx: b };
                    g.n_opts += 1;
                }
            }
            g.phase = PH_BUTTON;
            Ret::Prompt
        }
        _ => {
            if let Lr::Num(b) = last {
                g.ban_mode = b as u8;
            }
            Ret::Static(last)
        }
    }
}

/// Unique の規則の選択か。新しく出た Blasmophet は固有 ID つきの効果（E_BLASMO）を必ず持つので、状態が同じでも
/// 自動では選ばれない（InterchangeableChoices、AI/PlayerMacros.php:264-294 の references。記録 g21126 #95）。
#[inline]
pub fn is_unique_prompt(g: &Game) -> bool {
    g.phase == PH_CHOOSEMZ && g.n_dq > 0 && g.dq[0].op == OP_K1_UNIQUE_DO
}

// ======================= 能力か攻撃かを選ぶカード（種類 "I,AA"） =======================
/// Cleave the Heavens・Blood Harvest・Fallen Herald・Consuming Lash（GetAbilityTypes "I,AA"。IARCards.php:1027、2423、6128、6601）。
#[inline]
pub fn modal(c: u8) -> bool {
    matches!(c, CLEAVE_THE_HEAVENS_RED | CLEAVE_THE_HEAVENS_BLUE | BLOOD_HARVEST | FALLEN_HERALD_YELLOW | CONSUMING_LASH_YELLOW)
}

/// 能力（Instant）のコスト（CardCost: 能力なら Consuming Lash は 1、他は 0。IARCards.php:1042、2418、6149、6617）。
#[inline]
fn instant_cost(c: u8) -> i8 {
    (c == CONSUMING_LASH_YELLOW) as i8
}

/// 選べる名前（GetEasyAbilityNames、CardDictionary.php:1306-1330）: bit0 Ability（手札からなら常に）、bit1 Attack（CanAttack）。
/// Consuming Lash は名前が 2 つあって Blasmophet をコントロールしていなければ先頭（Ability）だけ（IARCards.php:2431-2435。
/// 文面とは逆に見えるが Talishar のとおり: Blasmophet がいないと手札からは攻撃として出せない）。
fn ability_names(g: &Game, p: u8, c: u8, from: u8) -> u16 {
    let mut names = 0u16;
    if from == F_HAND {
        names |= 1;
    }
    if super::ally_can_attack(g, p) {
        names |= 2;
    }
    if c == CONSUMING_LASH_YELLOW && names == 3 && !controls_blasmo(g, p) {
        names = 1;
    }
    names
}

/// IsPlayable（この担当の能力を選ぶカードだけ Some）。手札からは Instant を出せる所ならいつでも（CanActivateAsInstant）、
/// 攻撃としては他の攻撃アクションと同じ。strict では払える選び方が 1 つ以上あること（行き止まりの除外）。
pub fn hand_playable(g: &Game, p: u8, c: u8, phase: u8, main_ok: bool, from: u8, strict: bool) -> Option<bool> {
    if !modal(c) {
        return None;
    }
    let excl = if from == F_HAND { c } else { 0 };
    let afford = |cost: i8| !strict || super::affordable(g, p, cost, excl);
    let attack_cost = ci(c).cost - levia::cost_reduction(g, p, c, from);
    if from != F_HAND {
        return Some(main_ok && afford(attack_cost));
    }
    if !super::instant_phase(phase) {
        return Some(false);
    }
    if !strict {
        return Some(true);
    }
    // ボタンは自分の層を積んだ後に出る。今すでに層（解決ステップ以外）があれば Attack は残らない（CanAttack の層の数）
    let attack = main_ok && !(c == CONSUMING_LASH_YELLOW && !controls_blasmo(g, p));
    Some(afford(instant_cost(c)) || (attack && afford(attack_cost)))
}

/// BUTTONINPUT の Ability を選んだ後に払えるか（Consuming Lash の能力は 1）。
pub fn button_instant_affordable(g: &Game) -> bool {
    !(g.pend_from == F_HAND && modal(g.pend_card)) || super::affordable(g, g.current, instant_cost(g.pend_card), 0)
}

/// コストの上書き（能力として使うとき）。
#[inline]
pub fn play_cost(card: u8, from: u8, ability: u8) -> Option<i8> {
    if modal(card) && from == F_HAND && ability == BTN_INSTANT {
        Some(instant_cost(card))
    } else {
        None
    }
}

/// AddPrePitchDecisionQueue（IARCards.php:1045-1062 など、windup HVYCards.php:39-60）。
pub fn add_prepitch_dq(g: &mut Game, card: u8, from: u8) {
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
        CLEAVE_THE_HEAVENS_RED | CLEAVE_THE_HEAVENS_BLUE => g.p[p as usize].auras.push(GATE_TO_IARATHAEL),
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

// ======================= Gate to i'Arathael =======================
/// Gate の対象になれる追放のカード（MYBANISH:bloodDebtOnly;type=A / AA。裏向きは不可。IARCards.php:914-921）。
#[inline]
fn gate_target_ok(c: u8) -> bool {
    c & FACE_DOWN == 0 && ci(c).blood_debt && matches!(ci(c).ty, TY_ACTION | TY_ATTACK)
}

/// オーラの起動（mode 22）を合法手に足す。行動は A_ITEM(カード)（場のパーマネントの起動。照合用の正規化入力は "aura"）。
/// Gate: Instant、コスト 1、対象が無ければ不可（IARCards.php:934-952）。
pub fn gen_aura_moves(g: &Game, p: u8, phase: u8, strict: bool, out: &mut ActionList) {
    let me = &g.p[p as usize];
    if me.auras.find(GATE_TO_IARATHAEL).is_none() || !super::instant_phase(phase) {
        return;
    }
    if !me.banish.as_slice().iter().any(|&c| gate_target_ok(c)) {
        return;
    }
    if strict && !super::affordable(g, p, 1, 0) {
        return;
    }
    out.push(Action::new(A_ITEM, GATE_TO_IARATHAEL));
}

/// PayAdditionalCosts（IARCards.php:942-946）: 対象を選び（SetTargets）、Gate を破壊する（トークンなのでどこにも行かない）。
pub fn pay_additional_costs(g: &mut Game, card: u8, from: u8, idx: u8) {
    if from != F_PLAY || card != GATE_TO_IARATHAEL {
        return;
    }
    let p = g.current;
    g.add_dq(OP_K1_GATE_OPTS, p, 0, false);
    g.add_dq(OP_K1_GATE_SET, p, 0, true);
    let au = &mut g.p[p as usize].auras;
    let i = idx as usize;
    if i < au.len() && au.c[i] == GATE_TO_IARATHAEL {
        au.remove(i);
    } else if let Some(k) = au.find(GATE_TO_IARATHAEL) {
        au.remove(k);
    }
}

/// PlayAbility（IARCards.php:923-932）: 対象の追放のカードに「プレイしてよい」効果を付ける。
pub fn play_ability_gate(g: &mut Game, l: Layer) {
    if l.target > 0 {
        g.add_effect(E_GATE, l.player, l.target - 1);
    }
}

/// Gate の対象の選択で、選択肢が入れ替え可能か（InterchangeableChoices、AI/PlayerMacros.php:264-294: 同じカード・同じ状態で、
/// どの固有 ID も層・今ターンの効果から指されていない）。
pub fn banish_interchangeable(g: &Game) -> bool {
    let p = g.current;
    let me = &g.p[p as usize];
    let first = me.banish.c[g.opts[0].idx as usize];
    for o in &g.opts[..g.n_opts as usize] {
        if o.zone != Z_MYBANISH || me.banish.c[o.idx as usize] != first {
            return false;
        }
        let i = o.idx as u16;
        if g.eff[..g.n_eff as usize].iter().any(|e| e.id == E_GATE && e.player == p && e.uid == i) {
            return false;
        }
        if g.layers().iter().any(|l| l.kind == LK_CARD && l.card == GATE_TO_IARATHAEL && l.player == p && l.target == i + 1) {
            return false;
        }
        if (me.ban_tt >> o.idx) & 1 != (me.ban_tt >> g.opts[0].idx) & 1 {
            return false;
        }
    }
    true
}

fn exec_modal_op(g: &mut Game, f: Frame, last: Lr) -> Ret {
    let p = f.player;
    let pl = p as usize;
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
        (OP_K1_GATE_OPTS, _) => {
            g.n_opts = 0;
            for i in 0..g.p[pl].banish.len() {
                if gate_target_ok(g.p[pl].banish.c[i]) {
                    push_opt(g, Z_MYBANISH, i);
                }
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            prompt(g, PH_CHOOSEMZ, GATE_TO_IARATHAEL)
        }
        (OP_K1_GATE_SET, _) => {
            if let Lr::Mz(Z_MYBANISH, i) = last {
                if let Some(k) = (0..g.n_layers as usize).find(|&k| g.layers[k].kind == LK_CARD && g.layers[k].card == GATE_TO_IARATHAEL && g.layers[k].player == p) {
                    g.layers[k].target = i as u16 + 1;
                }
            }
            Ret::Static(last)
        }
        _ => Ret::Static(last),
    }
}
