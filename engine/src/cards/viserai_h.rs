//! v3（Viserai 対 Levia）2 回目の担当 H: Call for Backup（赤）、Deep Recesses of Existence（青）、Permanent Interment（青）。
//! 未実装（implemented = false のまま）: Shelter from the Storm、Painful Passage、Sinspeaker Gloomblade の MaySearchDeck（engine/TODO.md）。
//!
//! 根拠（Talishar、コミット b34ad12b）は各関数のコメントに ファイル:行 で書く。
//! 番号の割り当て: DQ の操作 OP_ 90..=99（割り当ては 88..=99 だが 88・89 は levia_k2 の範囲 70..=89 と重なる）、
//! 効果 E_ 221..=225（割り当ては 210..=225 だが viserai_k5 が 201..=220 を自分の範囲にしている）、フェイズ PH 33・34。
//!
//! 複数選択（MULTICHOOSEDISCARD・MULTICHOOSEBANISH）は levia_k2 の Soul Harvest と同じ考え方で 1 枚ずつ選ぶ（同じフェイズのまま、
//! カード ID の昇順でだけ選べるので、選び方は名前の多重集合と 1 対 1）。選ぶ枚数と「名前が全部違う」の印は次のフレーム
//! （OP_VH_PICK の p）に置き、合法手はそこを読む。
#![allow(unused_imports)]

use super::*;
use super::levia_k2::Z_MYBANISH;

pub use crate::effects::viserai_h::*; // 今ターンの効果の ID（E_*）は宣言表 src/effects.rs

// ---- フェイズ（33・34）----
/// MULTICHOOSEDISCARD（Call for Backup）。1 枚ずつ選ぶ
pub const PH_VH_MULTIDISC: u8 = 33;
/// MULTICHOOSEBANISH（Permanent Interment）。1 枚ずつ選ぶ
pub const PH_VH_MULTIBAN: u8 = 34;
/// 選び終えた選択肢の印（Opt.zone。選択のゾーン 0..15 の外。levia_k2 の ZM_PICKED と同じ値で、観測の multi_picked が数える）
const ZM_PICKED: u8 = 0xF0;

// ---- 決定キューの操作（90..=99）----
/// Call for Backup の誘発: FINDINDICES MYDISCARDATTACKS → MULTICHOOSEDISCARD（CardLogic.php:4066-4086）
pub const OP_VH_CFB_FIND: u8 = 90;
/// 複数選択の 1 枚（p = 選ぶ枚数 | 名前が全部違う << 8 | ゾーン << 9）。選び終えたら選んだ添字を返す（Lr::Num、7 ビットずつ +1）
pub const OP_VH_PICK: u8 = 91;
/// 相手が追放するカードを選ぶ（CHOOSEMULTIZONE THEIRDISCARD-…。CardLogic.php:4087-4091）
pub const OP_VH_CFB_OPP: u8 = 92;
/// BACKUP（GameLogic.php:4166-4189。p = 選んだ添字）
pub const OP_VH_CFB_DO: u8 = 93;
/// Deep Recesses の Await（PENCards.php:4209-4229。p = 解決済みのリンクの位置）
pub const OP_VH_DR_DO: u8 = 94;
/// MultiZoneIndices MYDISCARD / THEIRDISCARD → ChooseMultiZone（p = 0 自分 / 1 相手）
pub const OP_VH_DR_OPTS: u8 = 95;
/// MZRemoveAndBanish（banisher はこのカードのコントローラー）
pub const OP_VH_DR_BAN: u8 = 96;
/// Permanent Interment の攻撃時の誘発: BUTTONINPUT 0..max（AddPayPrompt。IARCards.php:8200-8207）
pub const OP_VH_PI_PROMPT: u8 = 97;
/// SpecificLogic（amount）: MULTICHOOSEBANISH を積む（IARCards.php:8230-8237）
pub const OP_VH_PI_FIND: u8 = 98;
/// SpecificLogic（FACEDOWN）: 選んだカードを裏向きにして、1 枚ごとに効果（IARCards.php:8210-8228）
pub const OP_VH_PI_DO: u8 = 99;

#[inline]
pub fn is_my_op(op: u8) -> bool {
    (90..=99).contains(&op)
}

#[inline]
pub fn is_my_effect(id: u8) -> bool {
    (221..=225).contains(&id)
}

/// 誘発の引数（Layer.ability）: Permanent Interment の ATTACKTRIGGER
pub const TR_VH_PI: u8 = 221;

#[inline]
pub fn is_mine(c: CardId) -> bool {
    family(c) == FAM_VISERAI_H
}

/// CombatEffectActive（Permanent Interment: IARCards.php:8240-8242）。
#[inline]
pub fn combat_effect_active(id: u8) -> bool {
    id == E_PERM_INTERMENT
}

// ======================= 複数選択 =======================
/// このフェイズの複数選択の (選ぶ枚数, 名前が全部違う, ゾーン)。次のフレームが OP_VH_PICK でなければ None。
pub fn multi_spec(g: &Game) -> Option<(usize, bool, u8)> {
    if !matches!(g.phase, PH_VH_MULTIDISC | PH_VH_MULTIBAN) || g.n_dq == 0 || g.dq[0].op != OP_VH_PICK {
        return None;
    }
    let p = g.dq[0].p;
    Some(((p & 0xFF) as usize, p >> 8 & 1 != 0, (p >> 9) as u8))
}

#[inline]
fn pick_param(n: usize, distinct: bool, zone: u8) -> u16 {
    n as u16 | (distinct as u16) << 8 | (zone as u16) << 9
}

/// 複数選択の全体の枚数（replay 用。levia_k2 の Soul Harvest は 6）。
pub fn multi_total(g: &Game) -> Option<usize> {
    if g.phase == levia_k2::PH_K2_MULTI {
        return Some(6);
    }
    multi_spec(g).map(|(n, _, _)| n)
}

/// 合法手: まだ選んでいないカードのうち、直前に選んだカード以上の ID（名前が全部違うときは選んだ名前と違うもの）で、
/// そこから先の残りで枚数に届くもの。
pub fn legal_multi(g: &Game, out: &mut ActionList) {
    let Some((total, distinct, zone)) = multi_spec(g) else { return };
    let opts = &g.opts[..g.n_opts as usize];
    let mut picked = 0usize;
    let mut last = 0 as CardId;
    let mut names = [""; 8];
    for o in opts {
        if o.zone() == ZM_PICKED {
            let c = picked_card(g, zone, o.idx());
            if picked < names.len() {
                names[picked] = ci(c).name;
            }
            picked += 1;
            last = last.max(c);
        }
    }
    let names = &names[..picked.min(8)];
    let need = total.saturating_sub(picked);
    if need == 0 {
        return;
    }
    let mut seen = CardSet::default();
    for o in opts {
        if o.zone() != zone {
            continue;
        }
        let c = g.opt_card(*o);
        if c < last || seen.has(c) || (distinct && names.contains(&ci(c).name)) {
            continue;
        }
        seen.insert(c);
        let avail = if distinct {
            // 選べる名前（c 以上の ID で、まだ選んでいない名前）の種類の数
            let mut nm = [""; 16];
            let mut k = 0;
            for x in opts {
                if x.zone() != zone {
                    continue;
                }
                let d = g.opt_card(*x);
                let n = ci(d).name;
                if d >= c && !names.contains(&n) && !nm[..k].contains(&n) && k < nm.len() {
                    nm[k] = n;
                    k += 1;
                }
            }
            k
        } else {
            opts.iter().filter(|x| x.zone() == zone && g.opt_card(**x) >= c).count()
        };
        if avail >= need {
            out.push(Action::choose(zone, c));
        }
    }
}

fn picked_card(g: &Game, zone: u8, i: u16) -> CardId {
    let me = &g.p[g.current as usize];
    match zone {
        Z_MYGRAVE => me.grave.c[i as usize],
        _ => me.banish.c[i as usize],
    }
}

/// 選び終えた選択肢の添字（選んだ順ではなく選択肢の順 = ゾーンの添字の昇順）。
fn picked_indices(g: &Game) -> ([u16; 8], usize) {
    let mut r = [0u16; 8];
    let mut n = 0;
    for o in &g.opts[..g.n_opts as usize] {
        if o.zone() == ZM_PICKED && n < 8 {
            r[n] = o.idx();
            n += 1;
        }
    }
    (r, n)
}

/// 添字の組を 7 ビットずつ（+1）詰める（2 つまで。Call for Backup 用）。
fn pack2(ix: &[u16]) -> i16 {
    let a = ix.first().map_or(0, |&x| x + 1);
    let b = ix.get(1).map_or(0, |&x| x + 1);
    (a | b << 7) as i16
}

/// Permanent Interment の支払いのボタン（BUTTONINPUT 0..max）か。
#[inline]
pub fn is_pi_prompt(g: &Game) -> bool {
    g.phase == PH_BUTTON && g.prompt_card == PERMANENT_INTERMENT_BLUE
}

/// Permanent Interment のボタンのうち払えない量（資源＋手札のピッチ値の合計を超える。巻き戻しになるので合法手に出さない）。
pub fn pi_unaffordable(g: &Game, btn: u16) -> bool {
    if !is_pi_prompt(g) {
        return false;
    }
    let me = &g.p[g.current as usize];
    let pitch: i32 = me.hand.as_slice().iter().map(|&c| ci(c).pitch as i32).sum();
    btn as i32 - viserai::BTN_ARC0 as i32 > me.res.max(0) as i32 + pitch
}

// ======================= 解決 =======================
/// PlayAbility（この担当のカード）。
pub fn play_ability(g: &mut Game, l: Layer) {
    if l.from == F_EQUIP || l.from == F_PLAY {
        return;
    }
    // IARCards.php:8195-8197: ATTACKTRIGGER
    if l.card == PERMANENT_INTERMENT_BLUE {
        g.add_layer(Layer { kind: LK_TRIGGER, player: l.player, card: l.card, ability: TR_VH_PI, ..Default::default() });
    }
}

/// OnBlockResolveEffects: Call for Backup（CombatChain.php:1059-1060）は防御側の誘発。
pub fn on_block_resolve(g: &mut Game, card: CardId, player: u8, i: usize) {
    if card == CALL_FOR_BACKUP_RED {
        g.add_layer(Layer { kind: LK_TRIGGER, player, card, idx: i as u8, ..Default::default() });
    }
}

/// 誘発の解決（ProcessTrigger）。
pub fn process_trigger(g: &mut Game, l: Layer) {
    let p = l.player;
    match l.card {
        CALL_FOR_BACKUP_RED => {
            g.add_dq(OP_VH_CFB_FIND, p, 0, false);
            // p は OP_VH_CFB_FIND が書き直す
            g.add_dq(OP_VH_PICK, p, 0, true);
            g.add_dq(OP_VH_CFB_OPP, 1 - p, 0, true);
        }
        PERMANENT_INTERMENT_BLUE if l.ability == TR_VH_PI => {
            // ProcessAttackTrigger（IARCards.php:8199-8207）
            let n = shadow_banish(g, p).1.min(3);
            if n == 0 {
                return;
            }
            g.add_dq(OP_VH_PI_PROMPT, p, n as u16, false);
            g.add_dq(viserai::OP_V_PAYRES, p, viserai::P_LAST, true);
            g.add_dq(OP_VH_PI_FIND, p, 0, true);
        }
        _ => {}
    }
}

/// 自分の追放領域の表向きの Shadow のカード（SearchBanish talent=SHADOW、Search.php:216 の裏向きは除く）。(bitset, 枚数)
fn shadow_banish(g: &Game, p: u8) -> (u128, usize) {
    let b = &g.p[p as usize].banish;
    let mut m = 0u128;
    for i in 0..b.len().min(128) {
        if !b.is_down(i) && ci(b.c[i]).talent & TL_SHADOW != 0 {
            m |= 1 << i;
        }
    }
    (m, m.count_ones() as usize)
}

// ======================= チェインが閉じたとき =======================
/// CombatChainClosedTriggers（CombatChain.php:1717-1723）の Deep Recesses of Existence: 手番が YESNO で答え、はいなら Await。
/// viserai_basic::chain_closed_triggers のリンクの順の走査から呼ぶ。決定キューを積んだら true。
pub fn chain_closed_trigger(g: &mut Game, i: usize) -> bool {
    let c = g.past[i];
    if c.card != DEEP_RECESSES_OF_EXISTENCE_BLUE {
        return false;
    }
    let m = g.main;
    g.add_dq(OP_C_YESNO, m, 0, false);
    g.add_dq(OP_C_NOPASS, m, 0, true);
    g.add_dq(OP_VH_DR_DO, m, i as u16, true);
    true
}

pub fn exec_op(g: &mut Game, f: Frame, last: Lr) -> Ret {
    let p = f.player;
    let pl = p as usize;
    match f.op {
        OP_VH_CFB_FIND => {
            // 表向きの攻撃アクション（SearchDiscard "AA"）。名前が 2 種類以上なら 2 枚（名前は全部違う）、そうでなければ 1 枚
            let gr = g.p[pl].grave;
            g.n_opts = 0;
            let mut names = [""; 2];
            let mut k = 0;
            for (i, (c, down)) in gr.iter_down().enumerate() {
                if !down && ci(c).ty == TY_ATTACK {
                    push_opt(g, Z_MYGRAVE, i);
                    let n = ci(c).name;
                    if k < 2 && !names[..k].contains(&n) {
                        names[k] = n;
                        k += 1;
                    }
                }
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            let need = if k >= 2 { 2 } else { 1 };
            if g.n_dq > 0 && g.dq[0].op == OP_VH_PICK {
                g.dq[0].p = pick_param(need, need == 2, Z_MYGRAVE);
            }
            // 選択肢の数 == 最小の数なら全部を選ぶ（AI/PlayerMacros.php:430-437）
            if g.n_opts as usize == need {
                for k in 0..g.n_opts as usize {
                    g.opts[k] = Opt::new(ZM_PICKED, g.opts[k].idx());
                }
                g.dq[0].p = pick_param(0, false, Z_MYGRAVE); // OP_VH_PICK はそのまま組を返す
                return Ret::Static(Lr::Num(-1));
            }
            prompt(g, PH_VH_MULTIDISC, CALL_FOR_BACKUP_RED)
        }
        OP_VH_PICK => {
            let total = (f.p & 0xFF) as usize;
            let zone = (f.p >> 9) as u8;
            if total > 0 {
                let Lr::Mz(z, i) = last else { return Ret::Static(last) };
                let n = g.n_opts as usize;
                if let Some(o) = g.opts[..n].iter_mut().find(|o| o.zone() == z && o.idx() == i) {
                    *o = Opt::new(ZM_PICKED, o.idx());
                }
                let picked = g.opts[..n].iter().filter(|o| o.zone() == ZM_PICKED).count();
                if picked < total {
                    g.prepend_dq(OP_VH_PICK, p, f.p, true);
                    let ph = if zone == Z_MYGRAVE { PH_VH_MULTIDISC } else { PH_VH_MULTIBAN };
                    let card = g.prompt_card;
                    return prompt(g, ph, card);
                }
            }
            let (ix, n) = picked_indices(g);
            if zone == Z_MYGRAVE {
                Ret::Static(Lr::Num(pack2(&ix[..n])))
            } else {
                // MULTICHOOSEBANISH: 添字のビット集合は opts に残っている（OP_VH_PI_DO が読む）
                Ret::Static(Lr::Num(n as i16))
            }
        }
        OP_VH_CFB_OPP => {
            // 相手（f.player）が THEIRDISCARD-i から追放するカードを選ぶ（1 つなら自動、AI/PlayerMacros.php:109）
            let Lr::Num(x) = last else { return Ret::Static(Lr::Pass) };
            let x = x as u16;
            let (a, b) = (x & 0x7F, x >> 7 & 0x7F);
            g.n_opts = 0;
            for v in [a, b] {
                if v > 0 {
                    push_opt(g, Z_THEIRGRAVE, (v - 1) as usize);
                }
            }
            g.prepend_dq(OP_VH_CFB_DO, 1 - p, x, true);
            prompt(g, PH_CHOOSEMZ, CALL_FOR_BACKUP_RED)
        }
        OP_VH_CFB_DO => {
            // BACKUP（GameLogic.php:4166-4189）: 2 枚なら選ばれなかった方をデッキの上へ、選ばれた方を追放。1 枚なら追放
            let Lr::Mz(_, ban) = last else { return Ret::Static(last) };
            let (a, b) = (f.p & 0x7F, f.p >> 7 & 0x7F);
            let mut ix = [0usize; 2];
            let mut n = 0;
            for v in [a, b] {
                if v > 0 {
                    ix[n] = (v - 1) as usize;
                    n += 1;
                }
            }
            let gr = g.p[pl].grave;
            if ix[..n].iter().any(|&i| i >= gr.len()) {
                return Ret::Static(last);
            }
            let ban = ban as usize;
            if n == 2 {
                let top = if ix[0] == ban { ix[1] } else { ix[0] };
                let tc = gr.c[top];
                let bc = gr.c[ban];
                // AddTopDeck → BanishCardForPlayer → RemoveDiscard（添字の大きい方から）
                g.p[pl].deck.insert(0, tc);
                g.kn_put_top(p, true, true);
                let pow = levia::modified_power(g, bc, p);
                let (hi, lo) = (ix[0].max(ix[1]), ix[0].min(ix[1]));
                g.p[pl].grave.remove(hi);
                g.p[pl].grave.remove(lo);
                g.banish_card(bc, p, F_GY, BM_NONE, p, pow);
            } else {
                let c = g.p[pl].grave.remove(ix[0]);
                let pow = levia::modified_power(g, c, p);
                g.banish_card(c, p, F_GY, BM_NONE, p, pow);
            }
            Ret::Static(last)
        }
        OP_VH_DR_DO => {
            // SpecificLogic（PENCards.php:4209-4229）: このカードを裏向きで追放してリンクから外し、ライフを失った側の墓地から 1 枚ずつ
            let i = f.p as usize;
            if i < g.n_past as usize && g.past[i].still_on_chain {
                let c = g.past[i];
                g.past[i].still_on_chain = false;
                g.banish_card(c.card, p, F_NONE, BM_DOWN, p, 0);
            }
            let d = 1 - g.main;
            // 前へ積むので逆の順: 自分の墓地 → 相手の墓地
            if g.p[d as usize].health_lost > 0 {
                g.prepend_dq(OP_VH_DR_BAN, p, 1, true);
                g.prepend_dq(OP_VH_DR_OPTS, p, 1, false);
            }
            if g.p[g.main as usize].health_lost > 0 {
                g.prepend_dq(OP_VH_DR_BAN, p, 0, true);
                g.prepend_dq(OP_VH_DR_OPTS, p, 0, false);
            }
            Ret::Static(last)
        }
        OP_VH_DR_OPTS => {
            // MultiZoneIndices（裏向きは出ない）→ ChooseMultiZone（空なら PASS: AwaitEffects.php:163）
            let (q, z) = if f.p == 0 { (p, Z_MYGRAVE) } else { (1 - p, Z_THEIRGRAVE) };
            let gr = g.p[q as usize].grave;
            g.n_opts = 0;
            for i in 0..gr.len() {
                if !gr.is_down(i) {
                    push_opt(g, z, i);
                }
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            prompt(g, PH_CHOOSEMZ, DEEP_RECESSES_OF_EXISTENCE_BLUE)
        }
        OP_VH_DR_BAN => {
            // MZRemoveAndBanish（AwaitEffects.php:233-243）: 持ち主の追放領域へ表向き、banisher はこのカードのコントローラー
            let (owner, i) = match last {
                Lr::Mz(Z_MYGRAVE, i) => (p, i as usize),
                Lr::Mz(Z_THEIRGRAVE, i) => (1 - p, i as usize),
                _ => return Ret::Static(Lr::Pass),
            };
            let ol = owner as usize;
            if i < g.p[ol].grave.len() {
                let c = g.p[ol].grave.remove(i);
                let pow = levia::modified_power(g, c, owner);
                g.banish_card(c, owner, F_GY, BM_NONE, p, pow);
            }
            Ret::Static(last)
        }
        OP_VH_PI_PROMPT => {
            // AddPayPrompt（CoreLogic.php:4264-4268）: 払えるもの（資源かピッチ値のある手札）が無ければ 0
            let max = f.p as u8;
            let me = &g.p[pl];
            let pitch: i32 = me.hand.as_slice().iter().map(|&c| ci(c).pitch as i32).sum();
            if me.res <= 0 && pitch == 0 {
                return Ret::Static(Lr::Num(viserai::BTN_ARC0 as i16));
            }
            // 選択肢は 0..=max 全部。払えない量は Talishar では巻き戻し（PayResourcesFromPool、GameLogic.php:136-139）なので
            // 合法手から外す（pi_unaffordable）
            g.n_opts = 0;
            for a in 0..=max {
                g.opts[g.n_opts as usize] = Opt::new(0, (viserai::BTN_ARC0 + a) as u16);
                g.n_opts += 1;
            }
            prompt(g, PH_BUTTON, PERMANENT_INTERMENT_BLUE)
        }
        OP_VH_PI_FIND => {
            // SpecificLogic（amount、IARCards.php:8230-8237）
            let amount = match last {
                Lr::Num(x) => x as usize,
                _ => 0,
            };
            if amount == 0 {
                return Ret::Static(last);
            }
            let (m, cnt) = shadow_banish(g, p);
            if cnt == 0 {
                return Ret::Static(last);
            }
            let amount = amount.min(cnt);
            g.n_opts = 0;
            for i in 0..128 {
                if m >> i & 1 != 0 {
                    push_opt(g, Z_MYBANISH, i);
                }
            }
            g.prepend_dq(OP_VH_PI_DO, p, 0, true);
            if cnt == amount {
                // 選択肢の数 == 最小の数（AI/PlayerMacros.php:430-437）
                for k in 0..g.n_opts as usize {
                    g.opts[k] = Opt::new(ZM_PICKED, g.opts[k].idx());
                }
                return Ret::Static(Lr::Num(amount as i16));
            }
            g.prepend_dq(OP_VH_PICK, p, pick_param(amount, false, Z_MYBANISH), true);
            prompt(g, PH_VH_MULTIBAN, PERMANENT_INTERMENT_BLUE)
        }
        OP_VH_PI_DO => {
            // 選んだカードを裏向きに（SetModifier "DOWN"。今ターンにプレイしてよい・威圧の印も消える）、1 枚ごとに効果
            let (ix, n) = picked_indices(g);
            for &i in &ix[..n] {
                let i = i as usize;
                if i >= g.p[pl].banish.len() {
                    continue;
                }
                g.p[pl].banish.set_down(i, true);
                if i < 128 {
                    g.p[pl].ban_tt &= !(1u128 << i);
                    g.p[pl].ban_int &= !(1u128 << i);
                }
                add_active_effect(g, E_PERM_INTERMENT, p);
                g.cc_pow += 1;
            }
            Ret::Static(last)
        }
        _ => {
            debug_assert!(false, "unknown viserai_h op {}", f.op);
            Ret::Static(last)
        }
    }
}

/// AddCurrentTurnEffect を今の攻撃に当たる形で（viserai_k3 と同じ）。
fn add_active_effect(g: &mut Game, id: u8, p: u8) {
    g.add_effect(id, p, 0);
    let n = g.n_eff as usize;
    if n > 0 && g.eff[n - 1].id == id {
        g.eff[n - 1].active = true;
    }
}
