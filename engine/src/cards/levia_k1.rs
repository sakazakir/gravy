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

// ---- 誘発の引数（TR_*、K1 の範囲 40〜49。Layer.ability）----
/// 攻撃時の誘発（ATTACKTRIGGER）: デッキの上を追放する
pub const TR_K1_ATTACK: u8 = 40;
/// ヒット時の誘発（ONHITEFFECT）
pub const TR_K1_HIT: u8 = 41;

// ---- 決定キューの操作（OP_*、K1 の範囲 60〜69）----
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
        _ => "?",
    }
}

pub fn effect_card(id: u8) -> u8 {
    match id {
        E_BLASMO => BLASMOPHET_THE_INSATIABLE_HUNGER,
        _ => 0,
    }
}

/// CleanUpCombatEffects で消えるか。
pub fn combat_effect_active(_g: &Game, _id: u8) -> bool {
    false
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
        _ => {
            debug_assert!(false, "unknown K1 op {}", f.op);
            Ret::Static(last)
        }
    }
}
