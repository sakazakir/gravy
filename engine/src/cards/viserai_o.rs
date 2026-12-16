//! v3（Viserai 対 Levia）4 回目の担当 O: Painful Passage（赤）。
//!
//! 根拠（Talishar、コミット b34ad12b）は各関数のコメントに ファイル:行 で書く。
//! 番号の割り当て（/tmp/vk/COMMON4.md）: DQ の操作 OP_ 68・69・149、効果 E_ 238・239、フェイズは使わない。
//!
//! Painful Passage の PlayAbility（SUPCards.php:2781-2791）:
//! MZMoveCard(MYHAND:type=AA → "MYBANISH,HAND,", may) で手札の攻撃アクションカードを 1 枚選んで追放（選ばなくてよい）→
//! BUTTONINPUT "buff,go_again" → その追放のカードの uid に限った今ターンの効果 "painful_passage_red-buff"（攻撃 +3）か
//! "painful_passage_red-go_again"（go again）を足す（ADDLIMITEDCURRENTEFFECT、GameLogic.php:1455-1458）。
//! 効果は IsCombatEffectLimited（CardLogic.php:268-289）で「攻撃のカードの uid（追放から出したカードは追放の uid を引き継ぐ、
//! NetworkingLibraries.php:225・2777-2780、CoreLogic.php:277）が効果の uid と同じとき」だけ当たる。つまり Gate・Rune Gate などで
//! そのカードを追放から出して攻撃したときだけ効く。
//!
//! エンジンの追放領域は uid を持たないので、効果の uid に追放の位置を持たせ（取り除かれたら詰める）、
//! 追放からプレイしたら「そのカードを追放から出した」印（UID_PLAYED | カード）に変える。攻撃が始まるとき（on_attack）、
//! 追放から出した攻撃がそのカードなら当てる（+3 は pow_mod、go again は cc_ga）。リンクの終わりに消える（active）。
#![allow(unused_imports)]

use super::*;

pub use crate::effects::viserai_o::*; // 今ターンの効果の ID（E_*）は宣言表 src/effects.rs

/// このモジュールの処理を呼ぶ印（Game.feat のビット。K5 1 << 24、I 1 << 28、L 1 << 30 と重ならない）。
pub const FT_VISERAI_O: u32 = 1 << 29;

// ---- 決定キューの操作（68・69・149）----
/// MULTIZONEINDICES "MYHAND:type=AA" → MAYCHOOSEMULTIZONE（MZLogic.php:695-698）
pub const OP_VO_OPTS: u8 = 68;
/// MZADDZONE "MYBANISH,HAND,," → MZREMOVE（MZLogic.php:707-709）→ BUTTONINPUT "buff,go_again"（SUPCards.php:2783-2784）
pub const OP_VO_BANISH: u8 = 69;
/// LASTMZINDEX MYBANISH → GETUNIQUEID → ADDLIMITEDCURRENTEFFECT（SUPCards.php:2786-2790）
pub const OP_VO_EFFECT: u8 = 149;

/// ボタン（BTN_MINE・BTN_THEIRS と同じ値。プロンプトのカードで区別する）
pub const BTN_BUFF: u8 = 2;
pub const BTN_GO_AGAIN: u8 = 3;

/// 効果の uid: 追放のカードを追放から出した印（下位 12 ビットはカード）。
pub const UID_PLAYED: u16 = 0x8000;
/// 効果の uid: 結び付いたカードがプレイ以外で追放から離れた（どの攻撃にも当たらない）。
pub const UID_GONE: u16 = 0x7fff;

#[inline]
pub fn is_my_op(op: u8) -> bool {
    matches!(op, OP_VO_OPTS | OP_VO_BANISH | OP_VO_EFFECT)
}

#[inline]
pub fn is_my_effect(id: u8) -> bool {
    id == E_PP_BUFF || id == E_PP_GA
}

/// ボタンの名前（"buff"・"go_again"）。
#[inline]
pub fn button_label(g: &Game, b: u16) -> Option<&'static str> {
    if g.prompt_card != PAINFUL_PASSAGE_RED {
        return None;
    }
    match b {
        x if x == BTN_BUFF as u16 => Some("buff"),
        x if x == BTN_GO_AGAIN as u16 => Some("go_again"),
        _ => None,
    }
}

// ======================= 解決 =======================
/// PlayAbility（SUPCards.php:2781-2791）。
pub fn play_ability(g: &mut Game, l: Layer) {
    if l.card == PAINFUL_PASSAGE_RED {
        g.add_dq(OP_VO_OPTS, l.player, 0, false);
        g.add_dq(OP_VO_BANISH, l.player, 0, true);
        g.add_dq(OP_VO_EFFECT, l.player, 0, true);
    }
}

pub fn exec_op(g: &mut Game, f: Frame, last: Lr) -> Ret {
    let p = f.player;
    let pl = p as usize;
    match f.op {
        OP_VO_OPTS => {
            // SearchHand type=AA（手札の順）
            g.n_opts = 0;
            for i in 0..g.p[pl].hand.len() {
                if ci(g.p[pl].hand.c[i]).ty == TY_ATTACK {
                    push_opt(g, Z_MYHAND, i);
                }
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            prompt(g, PH_MAYCHOOSEMZ, PAINFUL_PASSAGE_RED)
        }
        OP_VO_BANISH => {
            let Lr::Mz(Z_MYHAND, i) = last else { return Ret::Static(Lr::Pass) };
            let i = i as usize;
            if i >= g.p[pl].hand.len() {
                return Ret::Static(Lr::Pass);
            }
            // MZAddZone の MYBANISH（MZLogic.php:255-262 → BanishCardForPlayer(.., "HAND", mod "")）→ MZREMOVE
            let c = g.p[pl].hand.remove(i);
            g.kn_hand_public(p, c);
            let pow = levia::modified_power(g, c, p);
            g.banish_card(c, p, F_HAND, BM_NONE, p, pow);
            // BUTTONINPUT "buff,go_again"（SETDQCONTEXT・WRITELOGLASTRESULT は状態を変えない）
            g.n_opts = 0;
            for b in [BTN_BUFF, BTN_GO_AGAIN] {
                g.opts[g.n_opts as usize] = Opt::new(0, b as u16);
                g.n_opts += 1;
            }
            prompt(g, PH_BUTTON, PAINFUL_PASSAGE_RED)
        }
        OP_VO_EFFECT => {
            let id = match last {
                Lr::Num(x) if x == BTN_BUFF as i16 => E_PP_BUFF,
                Lr::Num(x) if x == BTN_GO_AGAIN as i16 => E_PP_GA,
                _ => return Ret::Static(last),
            };
            // MZLastIndex(MYBANISH): 追放の最後のカード（今追放したカード。誘発は層なのでまだ動いていない）
            let n = g.p[pl].banish.len();
            let uid = if n == 0 { UID_GONE } else { (n - 1) as u16 };
            g.add_effect(id, p, uid);
            Ret::Static(last)
        }
        _ => Ret::Static(last),
    }
}

// ======================= 追放の位置の追跡 =======================
/// 追放からプレイしたカード（位置 i）を取り除く前（levia_k2::remove_played_from_banish から）: そこに結び付いた効果を
/// 「追放から出した」印に変える（攻撃の uid は追放の uid を引き継ぐ。NetworkingLibraries.php:225・2777-2780）。
pub fn on_play_from_banish(g: &mut Game, player: u8, i: usize, card: CardId) {
    for k in 0..g.n_eff as usize {
        let e = g.eff[k];
        if is_my_effect(e.id) && e.player == player && e.uid as usize == i {
            g.eff[k].uid = UID_PLAYED | card as u16;
        }
    }
}

/// 追放領域の位置 i のカードが取り除かれたとき（levia_k2::on_banish_remove から）: 位置を詰める。そのカード自身に
/// 結び付いた効果（プレイ以外で離れた）はどれにも当たらない。
pub fn on_banish_remove(g: &mut Game, player: u8, i: usize) {
    for k in 0..g.n_eff as usize {
        let e = g.eff[k];
        if !is_my_effect(e.id) || e.player != player || e.uid >= 0x100 {
            continue;
        }
        let u = e.uid as usize;
        if u == i {
            g.eff[k].uid = UID_GONE;
        } else if u > i {
            g.eff[k].uid -= 1;
        }
    }
}

/// LegalBanishClass の Painful Passage の分（tools/talishar/legal.php）: 追放の位置 pos のカードに結び付いた効果（buff = 1、go_again = 2）。
pub fn banish_class_bits(g: &Game, owner: u8, pos: usize) -> u32 {
    let mut b = 0u32;
    for e in &g.eff[..g.n_eff as usize] {
        if e.player == owner && e.uid as usize == pos && e.uid < 0x100 {
            if e.id == E_PP_BUFF {
                b |= 1;
            } else if e.id == E_PP_GA {
                b |= 2;
            }
        }
    }
    b
}

/// 攻撃が始まったとき: 追放から出した攻撃が、効果の結び付いたカードなら当てる（IsCombatEffectLimited が偽になる。
/// EffectPowerModifier "buff" は +3、CurrentEffectGrantsGoAgain "go_again"。SUPCards.php:2793-2803）。
pub fn on_attack(g: &mut Game, card: CardId, from: u8) {
    if from != F_BANISH {
        return;
    }
    let m = g.main;
    let key = UID_PLAYED | card as u16;
    for k in 0..g.n_eff as usize {
        let e = g.eff[k];
        if !is_my_effect(e.id) || e.player != m || e.active || e.uid != key {
            continue;
        }
        if e.id == E_PP_BUFF {
            g.chain[0].pow_mod += 3;
        } else {
            g.cc_ga = true;
        }
        g.eff[k].active = true;
    }
}
