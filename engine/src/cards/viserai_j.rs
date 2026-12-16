//! v3 担当 J（3 回目）: Viserai のカード（family は FAM_VISERAI_J）。
//!
//! カード: Sonata Fantasmia（X コスト = DYNPITCH の判断点。X/2 個の Runechant、X/2 が 6 以上なら相手の手札を無作為に 3 枚捨てる）、
//! Runeblood Barrier（オーラ。場に出たとき Runechant 4 個、行動フェイズの始めに壊れる、ダメージを防ぐ選択で Runechant を壊して防ぐ）。
//! 壊す選択の MAYCHOOSEMULTIZONE は 4 回目の担当 M が照合（Game.vkm_may、engine/TODO.md「v3 担当 M」）。
//! 未実装（implemented = false のまま）は engine/TODO.md の「v3 担当 J」。
//!
//! 根拠（Talishar、コミット b34ad12b）は各関数のコメントに ファイル:行 で書く。
//! 番号（/tmp/vk/COMMON3.md）: DQ の操作 OP 11..=15・63..=66、効果 E_ 226..=235、フェイズ PH 36..=37。

use super::*;
use super::levia_k2::Z_K2_MISC;

// ---- フェイズ ----
/// DYNPITCH（可変コストの宣言、NetworkingLibraries.php:2857-2862）。入力は mode 7 の数（記録の正規化入力 {"t":"number"}）。
pub const PH_J_DYNPITCH: u8 = 36;

// ---- 決定キューの操作 ----
/// DYNPITCH のプロンプト（選択肢 = DynamicCost の数のうち払えるもの）
pub const OP_J_DYN_PROMPT: u8 = 11;
/// SETCLASSSTATE CS_LastDynCost: 選んだ X を支払い中の層に書く
pub const OP_J_DYN_SET: u8 = 12;
/// Runeblood Barrier の PayDamagePreventionCost: RunechantIndices → ChooseMultiZone（CRUCards.php:1952-1958、IARShared.php:3-20）
pub const OP_J_RC_OPTS: u8 = 13;
/// MZDestroy（選んだ Runechant を壊す）
pub const OP_J_RC_DO: u8 = 14;

/// DYNPITCH の数の選択肢: Z_K2_MISC の番号（levia_k2 の許可のモードの後ろ）。番号 = DYN_BASE + X/2（X は 0,2,..,20）。
pub const DYN_BASE: u16 = super::levia_k2::MODE_NAMES.len() as u16;
/// X の選択肢の数（"0,2,4,...,20"、CardDictionary.php:780-785。Bloodsheath Skeleta はプールに無い）
pub const DYN_N: u16 = 11;

#[inline]
pub fn is_mine(c: CardId) -> bool {
    family(c) == FAM_VISERAI_J
}

#[inline]
pub fn is_my_op(op: u8) -> bool {
    (11..=15).contains(&op) || (63..=66).contains(&op)
}

#[inline]
pub fn is_my_phase(ph: u8) -> bool {
    ph == PH_J_DYNPITCH
}

/// Z_K2_MISC の番号が DYNPITCH の数か。
#[inline]
pub fn is_dyn_arg(card: CardId) -> bool {
    (DYN_BASE..DYN_BASE + DYN_N).contains(&(card as u16))
}

/// 可変コストのカードか（DynamicCost が "" でない。CardDictionary.php:780）。
#[inline]
pub fn has_dynamic_cost(card: CardId) -> bool {
    card == SONATA_FANTASMIA_BLUE
}

// ======================= Sonata Fantasmia =======================
/// 支払い中のカードの層（levia.rs の pending_layer と同じ探し方）。
fn pending_layer(g: &Game) -> Option<usize> {
    let (c, f, p) = (g.pend_card, g.pend_from, g.current);
    g.layers[..g.n_layers as usize].iter().position(|l| l.kind == LK_CARD && l.card == c && l.from == f && l.player == p)
}

/// AddPrePitchDecisionQueue の後の DYNPITCH（NetworkingLibraries.php:2857-2862）。相手のゾーン（THEIR…）からのプレイは無い。
pub fn add_prepitch_dq(g: &mut Game, card: CardId) {
    if has_dynamic_cost(card) {
        let p = g.current;
        g.add_dq(OP_J_DYN_PROMPT, p, 0, false);
        g.add_dq(OP_J_DYN_SET, p, 0, false);
    }
}

/// PlayCard の 2 回目のコスト（NetworkingLibraries.php:2846: $dynCostResolved > 0 なら X + SelfCostModifier、0 なら印刷のコスト 0）。
/// X は支払い中の層の target（OP_J_DYN_SET が書く。攻撃でないので攻撃対象には使われない）。
pub fn play_cost(g: &Game, card: CardId) -> Option<i8> {
    if !has_dynamic_cost(card) {
        return None;
    }
    Some(pending_layer(g).map_or(0, |i| g.layers[i].target as i8))
}

/// PH_J_DYNPITCH の合法手: 払える X だけ（払えない X は P で行き止まり。legal.php LegalStateAlive）。
pub fn legal_dyn(g: &Game, out: &mut ActionList) {
    let p = g.current;
    for o in &g.opts[..g.n_opts as usize] {
        let x = (o.idx() - DYN_BASE) as i8 * 2;
        if super::affordable(g, p, x, 0) {
            out.push(Action::choose(Z_K2_MISC, o.idx() as CardId));
        }
    }
}

/// 正規化入力: {"t":"number","value":X}（legal.php の DYNPITCH）
pub fn normalize_choose(zone: u8, card: CardId) -> Option<serde_json::Value> {
    (zone == Z_K2_MISC && is_dyn_arg(card)).then(|| serde_json::json!({"t": "number", "value": (card as u16 - DYN_BASE) * 2}))
}

/// PlayAbility（PlayAbilities.php:804-811）: $resourcesPaid = CS_DynCostResolved = X（:2903）。X/2 個の Runechant、
/// X/2 が 6 以上なら相手の手札を無作為に 3 枚捨てる。
pub fn play_ability(g: &mut Game, l: Layer) {
    let p = l.player;
    if l.card == SONATA_FANTASMIA_BLUE {
        let x = (l.target / 2) as u8;
        viserai::play_runechant(g, p, x);
        if x >= 6 {
            for _ in 0..3 {
                g.discard_random(1 - p);
            }
        }
    }
}

// ======================= Runeblood Barrier =======================
/// 「Runechant」として数えるオーラの数（SearchAurasForCard("runechant", …, false)、Search.php:1138-1153。IsRunechant: このプールで
/// Runechant of Lust は未実装なので Runechant のトークンだけ）。
#[inline]
fn n_runechants(g: &Game, p: u8) -> usize {
    viserai::num_runechants(g, p)
}

/// EntersArenaAbility（CRUCards.php:1919-1921）: Runechant を 4 個。
pub fn enters_arena(g: &mut Game, p: u8) {
    viserai::play_runechant(g, p, 4);
}

/// AuraBeginningActionPhaseAbilities（AuraAbilities.php:910-925）: 手番のオーラを後ろから見て、Runeblood Barrier ごとに
/// DESTROY の誘発（CRUCards.php:1923-1926）。
pub fn start_action_phase(g: &mut Game) {
    let m = g.main;
    let a = g.p[m as usize].auras;
    for i in (0..a.len()).rev() {
        if a.c[i] == RUNEBLOOD_BARRIER_YELLOW {
            g.add_layer(Layer { kind: LK_TRIGGER, player: m, card: RUNEBLOOD_BARRIER_YELLOW, ..Default::default() });
        }
    }
}

/// 誘発の解決（CRUCards.php:1960-1965）: Barrier を 1 つ壊して墓地へ（DestroyAura。uid の代わりに最初の Barrier。どれも同じ）。
pub fn process_trigger(g: &mut Game, l: Layer) {
    if l.card == RUNEBLOOD_BARRIER_YELLOW {
        let pl = l.player as usize;
        if let Some(k) = g.p[pl].auras.find(RUNEBLOOD_BARRIER_YELLOW) {
            g.p[pl].auras.remove(k);
            g.add_graveyard(RUNEBLOOD_BARRIER_YELLOW, l.player, false);
        }
    }
}

/// GetDamagePreventionIndices の MYAURAS（CoreLogic.php:3459-3464）: Status 2（このダメージで未使用）の Barrier で、Runechant が
/// 1 つ以上あるもの（PermDamagePreventionAmount の check、CRUCards.php:1937-1944）。選択肢の先頭に入れる。入れたら true。
pub fn dmgprev_auras(g: &mut Game, p: u8) -> bool {
    let a = g.p[p as usize].auras;
    if n_runechants(g, p) == 0 {
        return false;
    }
    let mut skip = g.p[p as usize].vkj_barrier_used as usize;
    let mut idx = [0u16; 8];
    let mut n = 0usize;
    for i in 0..a.len() {
        if a.c[i] == RUNEBLOOD_BARRIER_YELLOW {
            if skip > 0 {
                skip -= 1;
                continue;
            }
            if n < idx.len() {
                idx[n] = i as u16;
                n += 1;
            }
        }
    }
    if n == 0 {
        return false;
    }
    let m = g.n_opts as usize;
    g.opts.copy_within(0..m, n);
    for k in 0..n {
        g.opts[k] = Opt::new(super::levia_k3::Z_K3, idx[k]);
    }
    g.n_opts += n as u8;
    true
}

/// 選んだ Barrier で防ぐ量（AuraTakeDamageAbility → PermDamagePreventionAmount の active、CRUCards.php:1937-1944）:
/// min(Runechant の数, 残りのダメージ)。Status を 1 に（使った数を数える）。
pub fn barrier_prevent(g: &mut Game, p: u8, i: usize, dmg: i16) -> u8 {
    if i >= g.p[p as usize].auras.len() || g.p[p as usize].auras.c[i] != RUNEBLOOD_BARRIER_YELLOW || dmg <= 0 {
        return 0;
    }
    let n = (n_runechants(g, p) as i16).min(dmg).max(0) as u8;
    if n > 0 {
        let u = &mut g.p[p as usize].vkj_barrier_used;
        *u = u.saturating_add(1);
    }
    n
}

/// PayDamagePreventionCost（CRUCards.php:1952-1958）: 壊す Runechant を n 回選んで壊す。次の防ぐ選択より先（前に積む）。
pub fn barrier_pay(g: &mut Game, p: u8, n: u8) {
    for _ in 0..n {
        g.prepend_dq(OP_J_RC_DO, p, 0, true);
        g.prepend_dq(OP_J_RC_OPTS, p, 0, false);
    }
}

pub fn exec_op(g: &mut Game, f: Frame, last: Lr) -> Ret {
    let pl = f.player as usize;
    match f.op {
        OP_J_RC_OPTS => {
            // RunechantIndices（IARShared.php:3-20）: Runechant として数えるオーラを、同じカードは 1 つにまとめて。無ければ PASS
            g.n_opts = 0;
            let a = g.p[pl].auras;
            if let Some(k) = a.find(RUNECHANT) {
                g.opts[0] = Opt::new(super::levia_k3::Z_K3, k as u16);
                g.n_opts = 1;
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            // v4 担当 M: 同じリクエストで CheckShadowResist が may を立てていれば MAYCHOOSEMULTIZONE（パスあり。AwaitEffects.php:158-175）。
            // パスすると MZDestroy（subsequent）が飛び、壊す数が 1 つ減る（次の RunechantIndices は subsequent:false、CRUCards.php:1952-1958）。
            // 1 つ目の選択で入力が切れると dqVars のキーが消え、残りは CHOOSEMULTIZONE の 1 択で自動（rec_j2/g9274 #25）
            g.phase = if g.vkm_may { PH_MAYCHOOSEMZ } else { PH_CHOOSEMZ };
            g.prompt_card = RUNEBLOOD_BARRIER_YELLOW;
            Ret::Prompt
        }
        OP_J_RC_DO => {
            // MZDestroy → DestroyAura（トークンは消える）
            if let Lr::Mz(_, i) = last {
                let i = i as usize;
                if i < g.p[pl].auras.len() {
                    let c = g.p[pl].auras.remove(i);
                    if ci(c).ty != TY_TOKEN {
                        g.add_graveyard(c, f.player, false);
                    }
                }
            }
            Ret::Static(last)
        }
        OP_J_DYN_PROMPT => {
            g.n_opts = 0;
            for k in 0..DYN_N {
                g.opts[g.n_opts as usize] = Opt::new(Z_K2_MISC, DYN_BASE + k);
                g.n_opts += 1;
            }
            g.phase = PH_J_DYNPITCH;
            g.prompt_card = g.pend_card;
            Ret::Prompt
        }
        OP_J_DYN_SET => {
            if let Lr::Mz(Z_K2_MISC, m) = last {
                let x = (m - DYN_BASE) * 2;
                if let Some(i) = pending_layer(g) {
                    g.layers[i].target = x;
                }
            }
            Ret::Static(last)
        }
        _ => Ret::Static(last),
    }
}
