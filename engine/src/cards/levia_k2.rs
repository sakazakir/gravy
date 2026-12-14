//! v2: Levia のカード（担当 K2: 大きい効果 9 枚＋トークン）。
//! カード: Shadowrealm Horror（赤）、Soul Harvest（青）、Doomsday（青）と Blasmophet, the Soul Harvester（トークンの Ally）、
//! Deadwood Rumbler（青）、Beast Within（黄）、Pull from Beyond（青）、Rites of Nightfall（青）、Goremass Summoning（青）。
//! 根拠（Talishar、/tmp/Talishar のコミット b34ad12b）は各関数のコメントに ファイル:行 で書く。
//!
//! 番号の割り当て（K2）: 効果 E_ 110〜125、DQ の操作 OP_ 70〜89、フェイズ PH_ 28〜33、誘発 TR_ 50〜69、選択のゾーン Z_ 11・13。
#![allow(unused_imports)]

use super::*;

// ---- DQ の操作（70〜89）----
/// MULTIZONEINDICES "MYDISCARD&THEIRDISCARD" → CHOOSEMULTIZONE（Deadwood Rumbler、MONCards.php:974-976）
pub const OP_K2_DW_OPTS: u8 = 70;
/// MZBANISH "GY,-,<controller>" → MZREMOVE（MONCards.php:977-978）
pub const OP_K2_DW_DO: u8 = 71;
/// SPECIFICCARD BEASTWITHIN（DecisionQueueEffects.php:698-716）
pub const OP_K2_BEAST: u8 = 72;
/// MULTIZONEINDICES "MYHAND:talent=SHADOW" → MAYCHOOSEMULTIZONE（Blasmophet, the Soul Harvester、MONTalent.php:131-136）
pub const OP_K2_BLAS_OPTS: u8 = 73;
/// MZREMOVE → MULTIBANISH "HAND,NA"（MONTalent.php:137-138）
pub const OP_K2_BLAS_DO: u8 = 74;

// ---- 誘発の種類（Layer.ability、50〜69）----
/// 攻撃時の誘発（AddLayer("TRIGGER", …, "ATTACKTRIGGER")。Deadwood Rumbler、MONCards.php:966）
pub const TR_K2_ATTACK: u8 = 50;
/// 墓地に置かれたときの誘発（Beast Within、CardSetters.php:840-842）
pub const TR_K2_GRAVE: u8 = 51;

/// この担当が実装したカード。
#[inline]
pub fn is_mine(c: u8) -> bool {
    matches!(c, DEADWOOD_RUMBLER_BLUE | BEAST_WITHIN_YELLOW | DOOMSDAY_BLUE | BLASMOPHET_THE_SOUL_HARVESTER)
}

#[inline]
pub fn is_my_op(op: u8) -> bool {
    (70..=89).contains(&op)
}

/// 攻撃だけの Ally（能力の種類 AA、コスト 0。MONShared.php:18,45）。v11_k3::attack_only から呼ぶ。
#[inline]
pub fn ally_attack_only(c: u8) -> bool {
    c == BLASMOPHET_THE_SOUL_HARVESTER
}

/// カードの種類が Instant（"I"）。CanPlayInstant の段階ならいつでも出せ、アクションポイントを使わない（CardDictionary.php:1936）。
#[inline]
pub fn is_instant_card(c: u8) -> bool {
    ci(c).ty == TY_INSTANT
}

// ======================= 合法手 =======================
/// IsPlayRestricted（Doomsday: 追放領域の表向きの Blood Debt が 6 枚未満なら出せない。CardDictionary.php:2602-2603）。
pub fn play_restricted(g: &Game, p: u8, c: u8) -> bool {
    match c {
        DOOMSDAY_BLUE => g.blood_debt_count(p) < 6,
        _ => false,
    }
}

/// 手札・アーセナルのカード（この担当のカード）をプレイできるか。他のカードは None。
pub fn hand_playable(g: &Game, p: u8, c: u8, phase: u8, main_ok: bool, from: u8, strict: bool) -> Option<bool> {
    if !is_mine(c) {
        return None;
    }
    let info = ci(c);
    let excl = if from == F_HAND { c } else { 0 };
    let afford = |cost: i8| !strict || super::affordable(g, p, cost, excl);
    Some(match info.ty {
        TY_ATTACK | TY_ACTION => main_ok && !play_restricted(g, p, c) && afford(info.cost - levia::cost_reduction(g, p, c, from)),
        // Instant: CanPlayInstant（M・A・D・INSTANT）で、種類が I なら出せる（CardDictionary.php:1936）
        TY_INSTANT => matches!(phase, PH_M | PH_A | PH_D | PH_INSTANT) && !play_restricted(g, p, c) && afford(info.cost),
        _ => false,
    })
}

// ======================= 追放の小道具 =======================
/// デッキの一番上を追放する（Deck::BanishTop、Classes/Deck.php:88-101。mod "-"、from "DECK"）。追放したカード（無ければ 0）。
/// 効果の元（$EffectContext）が A・AA・能力なら、追放されたカードの BackAlleyTrigger が呼ばれる（CardSetters.php:119-123）。
/// このファイルの呼び出しはどれも元が A か AA（Beast Within・Pull from Beyond）なので、Back Alley Breakline なら誘発を積む。
pub fn banish_top(g: &mut Game, p: u8) -> u8 {
    let pl = p as usize;
    if g.p[pl].deck.is_empty() {
        return 0;
    }
    let c = g.p[pl].deck.remove(0);
    g.kn_deck_removed(p, 0, c, false);
    let pow = levia::modified_power(g, c, p);
    g.banish_card(c, p, F_DECK, BM_NONE, p, pow);
    if v11_k2::is_back_alley(c) {
        g.add_layer(Layer { kind: LK_TRIGGER, player: p, card: c, ..Default::default() });
    }
    c
}

// ======================= 墓地に置かれたとき =======================
/// AddGraveyard の中（CardSetters.php:840-842）: Beast Within は「チェイン以外から」墓地に置かれたら誘発。
/// エンジンでチェインから墓地へ行く経路（リンクの終わり・チェインが閉じる）は from が F_NONE で来るので、
/// 手札（捨てる）・アーセナル・デッキから来たときだけ誘発する。
#[inline]
pub fn grave_trigger(g: &mut Game, card: u8, player: u8, from: u8, from_deck: bool) {
    if card == BEAST_WITHIN_YELLOW && (matches!(from, F_HAND | F_ARS | F_DECK) || from_deck) {
        g.add_layer(Layer { kind: LK_TRIGGER, player, card, ability: TR_K2_GRAVE, ..Default::default() });
    }
}

// ======================= 解決 =======================
/// PlayAbility（この担当のカード）。
pub fn play_ability(g: &mut Game, l: Layer) {
    let p = l.player;
    match (l.from, l.card) {
        // MONTalent.php:131-143: 攻撃したとき、手札の Shadow のカードを 1 枚追放してよい。対象がヒーローなら相手の soul の
        // 一番上を追放する（MULTIBANISHSOUL。このプールの相手は soul を持たないので何も起きない）
        (F_PLAY, BLASMOPHET_THE_SOUL_HARVESTER) => {
            g.add_dq(OP_K2_BLAS_OPTS, p, 0, false);
            g.add_dq(OP_K2_BLAS_DO, p, 0, true);
        }
        (F_PLAY, _) | (F_EQUIP, _) => {}
        // MONCards.php:965-968: 攻撃時の誘発を層に積む
        (_, DEADWOOD_RUMBLER_BLUE) => {
            g.add_layer(Layer { kind: LK_TRIGGER, player: p, card: l.card, ability: TR_K2_ATTACK, ..Default::default() });
        }
        // MONTalent.php:65-67: PlayAlly（トークン。status 2・体力 6: AllyAbilities.php:36-38）
        (_, DOOMSDAY_BLUE) => {
            let uid = g.new_uid();
            let life = ci(BLASMOPHET_THE_SOUL_HARVESTER).ally_health;
            g.p[p as usize].add_ally(Ally { card: BLASMOPHET_THE_SOUL_HARVESTER, status: 2, life, tapped: false, uid, power: 0 });
        }
        _ => {}
    }
}

/// 誘発の解決（ProcessTrigger）。
pub fn process_trigger(g: &mut Game, l: Layer) {
    let p = l.player;
    match l.card {
        // MONCards.php:970-980: 1 枚引き、無作為に 1 枚捨てる。捨てたカードが 6 以上のパワーなら、どちらかの墓地の 1 枚を追放する
        DEADWOOD_RUMBLER_BLUE => {
            g.draw(p, true);
            let d = g.discard_random(p);
            if d != 0 && levia::modified_power(g, d, p) >= 6 {
                g.add_dq(OP_K2_DW_OPTS, p, 0, false);
                g.add_dq(OP_K2_DW_DO, p, 0, true);
            }
        }
        // CardLogic.php:2225-2227
        BEAST_WITHIN_YELLOW => g.add_dq(OP_K2_BEAST, p, 0, false),
        _ => {}
    }
}

// ======================= 決定キューの操作 =======================
pub fn exec_op(g: &mut Game, f: Frame, last: Lr) -> Ret {
    let p = f.player;
    let pl = p as usize;
    let o = 1 - p;
    match f.op {
        OP_K2_DW_OPTS => {
            // SearchMultizone は自分の墓地 → 相手の墓地の順。裏向きは出ない（Search.php:216）
            let mg = g.p[pl].grave;
            let tg = g.p[o as usize].grave;
            g.n_opts = 0;
            for i in 0..mg.len() {
                if mg.c[i] & FACE_DOWN == 0 {
                    push_opt(g, Z_MYGRAVE, i);
                }
            }
            for i in 0..tg.len() {
                if tg.c[i] & FACE_DOWN == 0 {
                    push_opt(g, Z_THEIRGRAVE, i);
                }
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            prompt(g, PH_CHOOSEMZ, DEADWOOD_RUMBLER_BLUE)
        }
        OP_K2_DW_DO => {
            // MZBanish（MZLogic.php:339-391）: 持ち主の追放領域へ。banisher は既定（持ち主）
            let (owner, i) = match last {
                Lr::Mz(Z_MYGRAVE, i) => (p, i as usize),
                Lr::Mz(Z_THEIRGRAVE, i) => (o, i as usize),
                _ => return Ret::Static(Lr::Pass),
            };
            let ol = owner as usize;
            if i < g.p[ol].grave.len() {
                let c = g.p[ol].grave.remove(i) & 0x7f;
                let pow = levia::modified_power(g, c, owner);
                g.banish_card(c, owner, F_GY, BM_NONE, owner, pow);
            }
            Ret::Static(last)
        }
        OP_K2_BEAST => {
            // デッキの上を追放して 1 ライフ失う。6 以上のパワーなら追放領域から手札へ、そうでなければ繰り返す。
            // デッキが空なら 1 ライフ失って終わる（DecisionQueueEffects.php:701-705）。ライフが 0 以下になっても、この処理の間は
            // 勝敗を見ない（PlayerLoseHealth はライフを減らすだけ: CoreLogic.php:1224-1232）ので、1 つの操作で最後まで回す。
            loop {
                if g.p[pl].deck.is_empty() {
                    g.p[pl].life -= 1;
                    break;
                }
                let c = banish_top(g, p);
                g.p[pl].life -= 1;
                if levia::modified_power(g, c, p) >= 6 {
                    let n = g.p[pl].banish.len();
                    g.banish_remove(p, n - 1);
                    g.p[pl].hand.push(c);
                    g.kn_hand_add(p, c);
                    break;
                }
            }
            Ret::Static(Lr::Num(1))
        }
        OP_K2_BLAS_OPTS => {
            let h = g.p[pl].hand;
            g.n_opts = 0;
            for i in 0..h.len() {
                if ci(h.c[i]).talent & TL_SHADOW != 0 {
                    push_opt(g, Z_MYHAND, i);
                }
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            prompt(g, PH_MAYCHOOSEMZ, BLASMOPHET_THE_SOUL_HARVESTER)
        }
        OP_K2_BLAS_DO => match last {
            Lr::Mz(Z_MYHAND, i) if (i as usize) < g.p[pl].hand.len() => {
                let c = g.p[pl].hand.remove(i as usize);
                g.kn_hand_public(p, c);
                let pow = levia::modified_power(g, c, p);
                g.banish_card(c, p, F_HAND, BM_NONE, p, pow);
                Ret::Static(Lr::Card(c))
            }
            _ => Ret::Static(Lr::Pass),
        },
        _ => {
            debug_assert!(false, "unknown K2 op {}", f.op);
            Ret::Static(last)
        }
    }
}
