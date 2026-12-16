//! v3 担当 I（2 回目）: Levia 側のカード。
//!
//! カード: Spoiled Skull（Levia の頭の装備）。
//! 未実装（implemented = false のまま）は TODO.md の「v3 I」。
//!
//! 根拠（Talishar、コミット b34ad12b）は各関数のコメントに ファイル:行 で書く。
//! 番号の割り当て（/tmp/vk/COMMON2.md）: DQ の操作 OP_ 189..=194・248..=255（189..=194 は viserai_k1 の is_my_op 182..=194 と、
//! 248..=249 は viserai_k5 の 246..=249 と重なるので 250..=255 だけを使う）、効果 E_ 230..=245、フェイズ PH 35..=36。
#![allow(unused_imports)]

use super::*;
use super::levia_k2::Z_MYBANISH;

/// このモジュールの処理を呼ぶ印（Game.feat のビット）。game.rs の FT_* と重ならない上の方のビット（K5 は 1 << 24）。
/// 親が取り込むときに並べ直してよい。
pub const FT_VISERAI_I: u32 = 1 << 28;

// ---- フェイズ（35..=36）----
/// MULTICHOOSEBANISH（Spoiled Skull の 3 枚）。Talishar は 3 枚の組を 1 回の入力（mode 19）で選ぶ。エンジンは levia_k2 の
/// PH_K2_MULTI（Soul Harvest）と同じく 1 枚ずつ 3 回選ぶ（カード ID の昇順でだけ選べるので、選び方は組と 1 対 1）。
pub const PH_I_MULTIBAN: u8 = 35;
/// 選び終えた選択肢の印（levia_k2 と同じ値。観測の k2.multi_picked が数える）。
const ZM_PICKED: u8 = 0xF0;

// ---- 決定キューの操作（OP_*、250..=255）----
/// Spoiled Skull: FINDINDICES MULTIACTIONSBANISH → MULTICHOOSEBANISH "3-…-3"（DTDCards.php:2525-2531）
pub const OP_I_SKULL_FIND: u8 = 250;
/// 1 枚ずつ選ぶ（3 枚まで）
pub const OP_I_SKULL_PICK: u8 = 251;
/// SpecificLogic: 選んだ 3 枚を層の対象にする（DTDCards.php:2534-2551）
pub const OP_I_SKULL_SET: u8 = 252;

#[inline]
pub fn is_mine(c: CardId) -> bool {
    family(c) == FAM_VISERAI_I // data/card_family.txt の [viserai_i]
}

#[inline]
pub fn is_my_op(op: u8) -> bool {
    (250..=255).contains(&op)
}

#[inline]
pub fn is_my_phase(ph: u8) -> bool {
    ph == PH_I_MULTIBAN
}

// ======================= Spoiled Skull =======================
// 層の対象: 選んだ 3 枚の追放の位置 + 1 を uid の下位・上位バイトと target の下位バイトに持つ（Talishar は uniqueID の一覧
// "MYBANISH-uid,…"）。層の uid は層を探すのに使われない（viserai_k1 の USURPED と同じ使い方）。target の SKULL_SET は「対象を決めた」印。追放領域から取り除かれたら位置を詰め、そのカード自身なら SKULL_GONE（FindCardUID が -1）。
const SKULL_GONE: u8 = 0xFF;
const SKULL_SET: u16 = 0x8000;

#[inline]
fn skull_slots(l: &Layer) -> [u8; 3] {
    [(l.uid & 0xff) as u8, (l.uid >> 8) as u8, (l.target & 0xff) as u8]
}

#[inline]
fn set_skull_slots(l: &mut Layer, s: [u8; 3]) {
    l.uid = s[0] as u16 | (s[1] as u16) << 8;
    l.target = s[2] as u16 | SKULL_SET;
}

/// SearchBanish(AA) と SearchBanish(A)（表向きだけ: Search.php:198）。f(位置) を AA → A の順に呼ぶ（CombineSearches）。
fn for_banish_actions(g: &Game, p: u8, mut f: impl FnMut(usize, CardId)) {
    let b = &g.p[p as usize].banish;
    for ty in [TY_ATTACK, TY_ACTION] {
        for i in 0..b.len() {
            let c = b.c[i];
            if !b.is_down(i) && ci(c).ty == ty {
                f(i, c);
            }
        }
    }
}

/// IsPlayRestricted: 追放領域の表向きの A・AA の名前が 3 種未満なら起動できない（GetTargets の RemoveCardSameNames、
/// DTDCards.php:2512-2522）。
fn skull_names(g: &Game, p: u8) -> usize {
    let mut names: [&str; 8] = [""; 8];
    let mut n = 0;
    for_banish_actions(g, p, |_, c| {
        let nm = ci(c).name;
        if n < 8 && !names[..n].contains(&nm) {
            names[n] = nm;
            n += 1;
        }
    });
    n
}

/// 装備の起動（この担当の装備）。Spoiled Skull: 種類 A（DTDCards.php:2553-2555）・コスト 1（:2557-2559）・go again（:2561-2563）。
pub fn equip_playable(g: &Game, p: u8, i: usize, _phase: u8, main_ok: bool, strict: bool) -> bool {
    let e = g.p[p as usize].chr[i];
    if e.status != 2 {
        return false;
    }
    match e.card {
        SPOILED_SKULL => {
            main_ok && skull_names(g, p) >= 3 && (g.is_resolution_step() || !strict || super::affordable(g, p, 1, 0))
        }
        _ => false,
    }
}

#[inline]
pub fn equip_cost(c: CardId) -> Option<i8> {
    (c == SPOILED_SKULL).then_some(1)
}

#[inline]
pub fn equip_go_again(c: CardId) -> bool {
    c == SPOILED_SKULL
}

/// EquipPayAdditionalCosts の既定（回数を 1 減らし 0 なら status 1: Classes/Card.php:105-112）。
pub fn pay_zone_costs_equip(g: &mut Game, _c: CardId, p: u8, i: usize) {
    g.p[p as usize].chr[i].status = 1;
}

/// PayAdditionalCosts。Spoiled Skull: 自分を追放し（CharacterCard::Banish、from "EQUIP"）、追放領域の A・AA から 3 枚
/// （同じカードは 1 枚目だけ: RemoveDuplicateCards、GameLogic.php:309-312）を選ぶ（DTDCards.php:2525-2532）。
pub fn pay_additional_costs(g: &mut Game, card: CardId, from: u8, idx: u8) {
    if from != F_EQUIP || card != SPOILED_SKULL {
        return;
    }
    let p = g.current;
    let pl = p as usize;
    let i = if (idx as usize) < g.p[pl].n_chr as usize && g.p[pl].chr[idx as usize].card == SPOILED_SKULL {
        Some(idx as usize)
    } else {
        g.p[pl].chr_slot(SPOILED_SKULL)
    };
    if let Some(i) = i {
        levia::banish_equipment(g, p, i);
    }
    g.add_dq(OP_I_SKULL_FIND, p, 0, false);
    g.add_dq(OP_I_SKULL_PICK, p, 0, true);
    g.add_dq(OP_I_SKULL_SET, p, 0, true);
}

/// PH_I_MULTIBAN の合法手: まだ選んでいないカードのうち、直前に選んだカードより大きい ID で、選んだカードと名前が違い、
/// そこから先で 3 枚に届くもの。同じ名前を 2 枚選ぶと Talishar は巻き戻す（SpecificLogic の RevertGamestate、
/// DTDCards.php:2541-2545）ので行き止まりとして出さない。
pub fn legal_multi(g: &Game, out: &mut ActionList) {
    let me = &g.p[g.current as usize];
    let opts = &g.opts[..g.n_opts as usize];
    let mut picked: [&str; 3] = [""; 3];
    let mut np = 0usize;
    let mut last = 0 as CardId;
    for o in opts {
        if o.zone() == ZM_PICKED {
            let c = me.banish.c[o.idx() as usize];
            if np < 3 {
                picked[np] = ci(c).name;
            }
            np += 1;
            last = last.max(c);
        }
    }
    let need = 3usize.saturating_sub(np);
    if need == 0 {
        return;
    }
    for o in opts {
        if o.zone() != Z_MYBANISH {
            continue;
        }
        let c = me.banish.c[o.idx() as usize];
        let nm = ci(c).name;
        if c <= last || picked[..np.min(3)].contains(&nm) {
            continue;
        }
        // c の後ろ（大きい ID）に、選んだ名前と c の名前以外の名前が need - 1 種あるか
        let mut seen: [&str; 8] = [""; 8];
        let mut ns = 0usize;
        for x in opts {
            if x.zone() != Z_MYBANISH {
                continue;
            }
            let d = me.banish.c[x.idx() as usize];
            let dn = ci(d).name;
            if d > c && dn != nm && !picked[..np.min(3)].contains(&dn) && ns < 8 && !seen[..ns].contains(&dn) {
                seen[ns] = dn;
                ns += 1;
            }
        }
        if ns + 1 >= need {
            out.push(Action::choose(Z_MYBANISH, c));
        }
    }
}

fn skull_layer(g: &Game, p: u8) -> Option<usize> {
    (0..g.n_layers as usize).rev().find(|&k| {
        let l = g.layers[k];
        l.kind == LK_CARD && l.card == SPOILED_SKULL && l.from == F_EQUIP && l.player == p && l.target == 0
    })
}

/// 追放領域からカードが取り除かれたとき（levia_k2::on_banish_remove から）: 層の Spoiled Skull の対象の位置を詰める。
pub fn on_banish_remove(g: &mut Game, player: u8, i: usize) {
    for k in 0..g.n_layers as usize {
        let l = g.layers[k];
        if l.kind != LK_CARD || l.card != SPOILED_SKULL || l.player != player || l.from != F_EQUIP || l.target & SKULL_SET == 0 {
            continue;
        }
        let mut s = skull_slots(&l);
        for v in s.iter_mut() {
            if *v == 0 || *v == SKULL_GONE {
                continue;
            }
            let t = (*v - 1) as usize;
            if t == i {
                *v = SKULL_GONE;
            } else if t > i {
                *v -= 1;
            }
        }
        set_skull_slots(&mut g.layers[k], s);
    }
}

/// PlayAbility（装備の起動の解決）。Spoiled Skull: 対象の 3 枚から無作為に 1 枚（GetRandom(0, 2)）、まだ追放領域にあれば
/// TT（このターンにプレイしてよい）の印を付ける（DTDCards.php:2500-2510）。replay は Talishar のログの「You may play <名前>
/// this turn」から選ばれたカードを rig.pick に入れる。
pub fn play_ability(g: &mut Game, l: Layer) {
    if l.from != F_EQUIP || l.card != SPOILED_SKULL {
        return;
    }
    let p = l.player;
    let pl = p as usize;
    if l.target & SKULL_SET == 0 {
        return;
    }
    let s = skull_slots(&l);
    let n = s.iter().filter(|&&v| v != 0).count();
    if n == 0 {
        return;
    }
    let mut pick = usize::MAX;
    if g.rig.pick != 0 {
        let want = ci(g.rig.pick).name;
        g.rig.pick = 0;
        pick = (0..3).find(|&k| s[k] != 0 && s[k] != SKULL_GONE && ci(g.p[pl].banish.c[(s[k] - 1) as usize]).name == want).unwrap_or(usize::MAX);
    }
    if pick == usize::MAX {
        pick = g.rng.below(n);
    }
    let v = s[pick];
    if v != 0 && v != SKULL_GONE {
        let pos = (v - 1) as usize;
        if pos < 128 {
            g.p[pl].ban_tt |= 1u128 << pos;
        }
    }
}

// ======================= 決定キューの操作 =======================
pub fn exec_op(g: &mut Game, f: Frame, last: Lr) -> Ret {
    let p = f.player;
    match f.op {
        OP_I_SKULL_FIND => {
            g.n_opts = 0;
            let mut seen = CardSet::default();
            let mut idx: [u8; 96] = [0; 96];
            let mut n = 0usize;
            for_banish_actions(g, p, |i, c| {
                if !seen.has(c) && n < 96 {
                    seen.insert(c);
                    idx[n] = i as u8;
                    n += 1;
                }
            });
            for &i in &idx[..n] {
                push_opt(g, Z_MYBANISH, i as usize);
            }
            match g.n_opts {
                // 起動の制限で 3 種以上あるので来ない
                0..=2 => Ret::Static(Lr::Pass),
                // 選択肢の数 == 最小の数なら自動で全部（AI/PlayerMacros.php:430-437）
                3 => {
                    for k in 0..3 {
                        let o = g.opts[k];
                        g.opts[k] = Opt::new(ZM_PICKED, o.idx());
                    }
                    Ret::Static(Lr::Num(3))
                }
                _ => prompt(g, PH_I_MULTIBAN, SPOILED_SKULL),
            }
        }
        OP_I_SKULL_PICK => {
            let Lr::Mz(Z_MYBANISH, i) = last else { return Ret::Static(last) };
            let n = g.n_opts as usize;
            if let Some(o) = g.opts[..n].iter_mut().find(|o| o.zone() == Z_MYBANISH && o.idx() == i) {
                *o = Opt::new(ZM_PICKED, o.idx());
            }
            if g.opts[..n].iter().filter(|o| o.zone() == ZM_PICKED).count() < 3 {
                g.prepend_dq(OP_I_SKULL_PICK, p, 0, true);
                return prompt(g, PH_I_MULTIBAN, SPOILED_SKULL);
            }
            Ret::Static(Lr::Num(3))
        }
        OP_I_SKULL_SET => {
            let mut s = [0u8; 3];
            let mut k = 0;
            for o in &g.opts[..g.n_opts as usize] {
                if o.zone() == ZM_PICKED && k < 3 {
                    s[k] = o.idx() as u8 + 1;
                    k += 1;
                }
            }
            g.n_opts = 0;
            if let Some(li) = skull_layer(g, p) {
                set_skull_slots(&mut g.layers[li], s);
            }
            Ret::Static(last)
        }
        _ => {
            debug_assert!(false, "unknown I op {}", f.op);
            Ret::Static(last)
        }
    }
}
