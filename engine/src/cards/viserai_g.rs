//! v3（Viserai 対 Levia）2 回目の担当 G のカード。
//!
//! 実装したカード: Usurp the Shadow Throne（青）、Dimenxxional Ferryman（青）、Invert Existence（青）、Succumb to Temptation（黄）。
//! 未実装（implemented = false のまま）: Haunting Rendition（赤。種類 "B,I" の能力と、ダメージを防ぐ効果の Runechant。engine/TODO.md）。
//!
//! 根拠（Talishar、コミット b34ad12b）は各関数のコメントに ファイル:行 で書く。
//! 番号の割り当て: DQ の操作 OP_ 50〜62、効果 E_ 185〜195（src/effects.rs の viserai_g）、フェイズ PH_ 31〜32。
#![allow(unused_imports)]

use super::*;

pub use crate::effects::viserai_g::*; // 今ターンの効果の ID（E_*）は宣言表 src/effects.rs

// ---- フェイズ（31〜32）----
/// CHOOSEBOTTOM（Dimenxxional Ferryman: 2 枚を 1 枚ずつデッキの下へ。選択肢はカード ID、ゾーン Z_OPT）
pub const PH_VG_BOTTOM: u8 = 31;
/// MULTICHOOSETHEIRDISCARD（Invert Existence: 相手の墓地の表向きのカードを 0〜2 枚）。Talishar は組を 1 回の入力（mode 19）で
/// 選ぶ。エンジンは levia_k2 の PH_K2_MULTI と同じく 1 枚ずつ選び（カード ID の昇順でだけ選べる）、パスで終える。
/// replay は "multi" の入力を分けて与える。
pub const PH_VG_MULTI: u8 = 32;
/// 選び終えた選択肢の印（Opt.zone。選択のゾーン 0..15 の外）。
const ZM_PICKED: u8 = 0xF1;

// ---- 決定キューの操作（50〜62）----
/// Ferryman: MULTIZONEINDICES "MYBANISH:type=A;bloodDebtOnly=true&MYBANISH:type=AA;bloodDebtOnly=true" → CHOOSEMULTIZONE
pub const OP_VG_FERRY_OPTS: u8 = 50;
/// Ferryman の SpecificLogic（IARCards.php:4105-4116）
pub const OP_VG_FERRY_DO: u8 = 51;
/// CHOOSEBOTTOM の入力（ProcessInput mode 9、NetworkingLibraries.php:136-154）
pub const OP_VG_BOTTOM: u8 = 52;
/// CHOOSEBOTTOM "<Ferryman>,<選んだカード>" を聞く（p = 選んだカード）
pub const OP_VG_BOTTOM_ASK: u8 = 58;
/// Invert Existence: FINDINDICES（UpTo2FromOpposingGraveyardIndices）→ MULTICHOOSETHEIRDISCARD
pub const OP_VG_INV_FIND: u8 = 53;
/// MULTICHOOSETHEIRDISCARD の 1 枚
pub const OP_VG_INV_PICK: u8 = 54;
/// MULTIREMOVEDISCARD → MULTIBANISH → INVERTEXISTENCE
pub const OP_VG_INV_DO: u8 = 55;
/// Succumb のヒット: MULTIZONEINDICES THEIRHAND → CHOOSEMULTIZONE
pub const OP_VG_SUCC_OPTS: u8 = 56;
/// MZDISCARD "HAND,<攻撃側>" → MZREMOVE
pub const OP_VG_SUCC_DO: u8 = 57;

#[inline]
pub fn is_my_op(op: u8) -> bool {
    (50..=62).contains(&op)
}

#[inline]
pub fn is_my_effect(id: u8) -> bool {
    (185..=195).contains(&id)
}

#[inline]
pub fn is_mine(c: CardId) -> bool {
    family(c) == FAM_VISERAI_G
}

// ======================= 合法手・コスト =======================
/// usurp_the_shadow_throne_blue::SelfCostModifier（IARCards.php:2234-2237）: このターンに Usurp していれば -6。
#[inline]
fn usurp_cost(g: &Game, p: u8) -> i8 {
    ci(USURP_THE_SHADOW_THRONE_BLUE).cost - if g.p[p as usize].usurps > 0 { 6 } else { 0 }
}

/// 支払う資源（CardCost + SelfCostModifier）。このモジュールでコストの変わるカードだけ Some。
pub fn play_cost(g: &Game, card: CardId, from: u8) -> Option<i8> {
    if card != USURP_THE_SHADOW_THRONE_BLUE || from == F_EQUIP || from == F_PLAY {
        return None;
    }
    Some(usurp_cost(g, g.current).max(0))
}

/// PlayableFromBanish（"Pay_resources" の許可）: Usurp はこのターンに Usurp していれば（IARCards.php:2239-2242）、
/// Invert Existence は常に（CardDictionary.php:4140-4182）。
#[inline]
pub fn playable_from_banish(g: &Game, p: u8, c: CardId) -> bool {
    match c {
        USURP_THE_SHADOW_THRONE_BLUE => g.p[p as usize].usurps > 0,
        INVERT_EXISTENCE_BLUE => true,
        _ => false,
    }
}

/// CanPlayAsInstant（CoreLogic.php:2071-2073）: Succumb はこのターンに秘術ダメージを与えていれば Instant として出せる。
#[inline]
pub fn can_play_as_instant(g: &Game, card: CardId) -> bool {
    card == SUCCUMB_TO_TEMPTATION_YELLOW && g.p[g.current as usize].arc_dealt > 0
}

/// IsPlayable（この担当のカード）。None なら共通の判定。
pub fn hand_playable(g: &Game, p: u8, c: CardId, phase: u8, main_ok: bool, from: u8, strict: bool) -> Option<bool> {
    let excl = if from == F_HAND { c } else { 0 };
    let afford = |cost: i8| !strict || super::affordable(g, p, cost, excl);
    match c {
        USURP_THE_SHADOW_THRONE_BLUE => {
            let red = if g.feat & FT_LEVIA != 0 { levia::cost_reduction(g, p, c, from) } else { 0 };
            Some(main_ok && afford(usurp_cost(g, p).max(0) - red))
        }
        // Instant: CanPlayInstant（M・A・D・INSTANT）で、種類が I なら出せる（CardDictionary.php:1936）
        INVERT_EXISTENCE_BLUE => Some(matches!(phase, PH_M | PH_A | PH_D | PH_INSTANT) && afford(ci(c).cost)),
        SUCCUMB_TO_TEMPTATION_YELLOW => {
            let inst = matches!(phase, PH_M | PH_A | PH_D | PH_INSTANT) && g.p[p as usize].arc_dealt > 0;
            Some((main_ok || inst) && afford(ci(c).cost))
        }
        _ => None,
    }
}

// ======================= 解決 =======================
/// PlayAbility（この担当のカード）。
pub fn play_ability(g: &mut Game, l: Layer) {
    let p = l.player;
    if l.from == F_EQUIP || l.from == F_PLAY {
        return;
    }
    match l.card {
        // IARCards.php:4094-4103: 自分の追放の Blood Debt の A・AA を 1 枚選ぶ（CHOOSEMULTIZONE、選べなければ選ばない）→ SpecificLogic
        DIMENXXIONAL_FERRYMAN_BLUE => {
            g.add_dq(OP_VG_FERRY_OPTS, p, 0, false);
            g.add_dq(OP_VG_FERRY_DO, p, 0, false);
        }
        // MONRuneblade.php:9-15
        INVERT_EXISTENCE_BLUE => {
            g.add_dq(OP_VG_INV_FIND, p, 0, false);
            g.add_dq(OP_VG_INV_PICK, p, 0, true);
            g.add_dq(OP_VG_INV_DO, p, 0, false);
        }
        // ROSShared.php:226-229: AddCurrentTurnEffect（IsCombatEffectPersistent: CurrentEffectAbilities.php:2253 なので
        // チェインの上でもそのまま currentTurnEffects に入り、リンクの終わりに消えない: CardLogic.php:94）
        SUCCUMB_TO_TEMPTATION_YELLOW => g.add_effect(E_SUCCUMB, p, 0),
        _ => {}
    }
}

/// ヒット時の誘発（攻撃のカード自身）: Usurp the Shadow Throne は HeroHitTrigger（IARCards.php:2244-2246）。
pub fn hit_effects(g: &mut Game, hero: bool) {
    if !hero || g.n_chain == 0 {
        return;
    }
    let a = g.chain[0];
    if a.card == USURP_THE_SHADOW_THRONE_BLUE {
        g.add_layer(Layer { kind: LK_TRIGGER, player: g.main, card: a.card, ability: TR_HIT, ..Default::default() });
    }
}

/// AddCardEffectHitTrigger の Succumb（NetworkingLibraries.php:2078-2087 の後ろからの走査、CurrentEffectAbilities.php:1367-1372）:
/// 攻撃側の効果で、今の攻撃が Runeblade の攻撃アクションでヒーローに当たったら誘発を積んで効果を消す。
pub fn effect_hit_triggers(g: &mut Game, hero: bool) {
    if !hero || g.n_chain == 0 {
        return;
    }
    let a = ci(g.chain[0].card);
    if a.ty != TY_ATTACK || a.class != CL_RUNEBLADE || g.chain[0].from == F_PLAY || g.chain[0].from == F_EQUIP {
        return;
    }
    let m = g.main;
    let mut k = g.n_eff as usize;
    while k > 0 {
        k -= 1;
        let e = g.eff[k];
        if e.player == m && e.id == E_SUCCUMB {
            g.add_layer(Layer { kind: LK_TRIGGER, player: m, card: SUCCUMB_TO_TEMPTATION_YELLOW, ..Default::default() });
            g.remove_effect_at(k);
        }
    }
}

/// 誘発の解決（ProcessTrigger）。
pub fn process_trigger(g: &mut Game, l: Layer) {
    let p = l.player;
    match l.card {
        // usurp_the_shadow_throne_blue::HitEffect（IARCards.php:2248-2262）: 相手の追放の表向きのカードを全部裏向きにし、
        // その枚数だけ相手はライフを失い、自分は得る
        USURP_THE_SHADOW_THRONE_BLUE => {
            let o = 1 - p;
            let mut n = 0i16;
            for i in 0..g.p[o as usize].banish.len() {
                if !g.p[o as usize].banish.is_down(i) {
                    levia_k3::banish_turn_down(g, o, i, false);
                    n += 1;
                }
            }
            g.lose_life(o, n);
            g.gain_life(p, n);
        }
        // EffectHitEffect（CurrentEffectAbilities.php:50-55）
        SUCCUMB_TO_TEMPTATION_YELLOW => {
            g.add_dq(OP_VG_SUCC_OPTS, p, 0, false);
            g.add_dq(OP_VG_SUCC_DO, p, 0, true);
        }
        _ => {}
    }
}

/// ResolveCard の行き先: Ferryman は "-"（IARCards.php:4118-4120。SpecificLogic がデッキの下へ置く）。
#[inline]
pub fn no_destination(c: CardId) -> bool {
    c == DIMENXXIONAL_FERRYMAN_BLUE
}

/// 不変量の確認用: どのゾーンにも無い途中のカード（Ferryman の SpecificLogic 待ち、CHOOSEBOTTOM の選択肢）。
pub fn in_transit(g: &Game, p: u8) -> usize {
    let mut n = 0;
    for f in &g.dq[..g.n_dq as usize] {
        if f.player == p {
            n += match f.op {
                OP_VG_FERRY_DO => 1,
                OP_VG_BOTTOM_ASK => 2,
                _ => 0,
            };
        }
    }
    if g.phase == PH_VG_BOTTOM && g.current == p {
        n += g.n_opts as usize;
    }
    n
}

// ======================= 合法手・正規化（フェイズ PH_VG_*）=======================
/// PH_VG_MULTI の合法手: まだ選んでいないカードのうち、直前に選んだカード以上の ID のもの（名前ごとに 1 手）と、パス（選び終える）。
pub fn legal_multi(g: &Game, out: &mut ActionList) {
    let opts = &g.opts[..g.n_opts as usize];
    let th = 1 - g.current as usize;
    let mut last = 0 as CardId;
    for o in opts {
        if o.zone() == ZM_PICKED {
            last = last.max(g.p[th].grave.c[o.idx() as usize]);
        }
    }
    let mut seen = CardSet::default();
    for o in opts {
        if o.zone() != Z_THEIRGRAVE {
            continue;
        }
        let c = g.p[th].grave.c[o.idx() as usize];
        if c < last || seen.has(c) {
            continue;
        }
        seen.insert(c);
        out.push(Action::choose(Z_THEIRGRAVE, c));
    }
    out.push(Action::PASS);
}

/// 正規化入力（legal.php の CHOOSEBOTTOM: {"t":"choosebottom","card":..}）。
pub fn normalize_choose(g: &Game, c: CardId) -> Option<serde_json::Value> {
    (g.phase == PH_VG_BOTTOM).then(|| serde_json::json!({"t": "choosebottom", "card": ci(c).id}))
}

/// replay 用: 複数選択の一覧（選べるカードの名前）と枚数の上限（legal.php の multi_pool）。PH_VG_MULTI でなければ None。
pub fn multi_pool(g: &Game) -> Option<(Vec<CardId>, usize)> {
    if g.phase != PH_VG_MULTI {
        return None;
    }
    let th = 1 - g.current as usize;
    let v: Vec<CardId> = g.opts[..g.n_opts as usize].iter().filter(|o| o.zone() == Z_THEIRGRAVE).map(|o| g.p[th].grave.c[o.idx() as usize]).collect();
    let max = v.len().min(2);
    Some((v, max))
}

// ======================= 決定キューの操作 =======================
pub fn exec_op(g: &mut Game, f: Frame, last: Lr) -> Ret {
    let p = f.player;
    let pl = p as usize;
    match f.op {
        OP_VG_FERRY_OPTS => {
            // MultiZoneIndices（MZLogic.php:911-941）: "type=A" の後に "type=AA"。裏向きは除く（Search.php:212）
            g.n_opts = 0;
            for want in [TY_ACTION, TY_ATTACK] {
                for i in 0..g.p[pl].banish.len() {
                    let c = g.p[pl].banish.c[i];
                    let info = ci(c);
                    if !g.p[pl].banish.is_down(i) && info.blood_debt && info.ty == want {
                        push_opt(g, levia_k2::Z_MYBANISH, i);
                    }
                }
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            prompt(g, PH_CHOOSEMZ, DIMENXXIONAL_FERRYMAN_BLUE)
        }
        OP_VG_FERRY_DO => {
            // SpecificLogic: 選んだカードを追放から取り除き、Ferryman と一緒に CHOOSEBOTTOM。選んでいなければ Ferryman をデッキの下へ
            if let Lr::Mz(z, i) = last {
                if z == levia_k2::Z_MYBANISH && (i as usize) < g.p[pl].banish.len() {
                    // CHOOSEBOTTOM は AddDecisionQueue（後ろへ）なので、ResolveGoAgain・行き先の後に聞く（記録 rec_g g7036 #49）
                    let c = g.banish_remove(p, i as usize);
                    g.add_dq(OP_VG_BOTTOM_ASK, p, c, false);
                    return Ret::Static(last);
                }
            }
            g.p[pl].deck.push(DIMENXXIONAL_FERRYMAN_BLUE);
            g.kn_put_bottom(p);
            Ret::Static(last)
        }
        OP_VG_BOTTOM_ASK => {
            g.n_opts = 0;
            push_opt(g, v11_k2::Z_OPT, DIMENXXIONAL_FERRYMAN_BLUE as usize);
            push_opt(g, v11_k2::Z_OPT, f.p as usize);
            g.prepend_dq(OP_VG_BOTTOM, p, 0, false);
            prompt(g, PH_VG_BOTTOM, DIMENXXIONAL_FERRYMAN_BLUE)
        }
        OP_VG_BOTTOM => {
            // Deck::AddBottom（選んだカード）→ 残りが 1 枚なら AutopassPhaseWithOneOption の CHOOSEBOTTOM（AI/PlayerMacros.php:52-58）で続けて置く
            let Lr::Mz(_, c) = last else { return Ret::Static(last) };
            let n = g.n_opts as usize;
            let rest = g.opts[..n].iter().find(|o| o.idx() != c).map_or(0, |o| o.idx() as CardId);
            g.n_opts = 0;
            for x in [c as CardId, rest] {
                if x != 0 {
                    g.p[pl].deck.push(x);
                    g.kn_put_bottom(p);
                }
            }
            Ret::Static(Lr::Card(rest))
        }
        OP_VG_INV_FIND => {
            // UpTo2FromOpposingGraveyardIndices（MONRuneblade.php:70-82）: 墓地が空なら PASS（GameLogic.php:544）。
            // 表向きのカードが無くても墓地があればプロンプトは出る（選択肢 0、最小 0: AI/PlayerMacros.php:430-437 は働かない）
            g.n_opts = 0;
            let th = 1 - pl;
            if g.p[th].grave.is_empty() {
                return Ret::Static(Lr::Pass);
            }
            for i in 0..g.p[th].grave.len() {
                if !g.p[th].grave.is_down(i) {
                    push_opt(g, Z_THEIRGRAVE, i);
                }
            }
            prompt(g, PH_VG_MULTI, INVERT_EXISTENCE_BLUE)
        }
        OP_VG_INV_PICK => {
            let Lr::Mz(Z_THEIRGRAVE, i) = last else { return Ret::Static(last) };
            let n = g.n_opts as usize;
            if let Some(o) = g.opts[..n].iter_mut().find(|o| o.zone() == Z_THEIRGRAVE && o.idx() == i) {
                *o = Opt::new(ZM_PICKED, o.idx());
            }
            let picked = g.opts[..n].iter().filter(|o| o.zone() == ZM_PICKED).count();
            if picked < 2.min(n) {
                g.prepend_dq(OP_VG_INV_PICK, p, 0, true);
                return prompt(g, PH_VG_MULTI, INVERT_EXISTENCE_BLUE);
            }
            Ret::Static(Lr::Num(picked as i16))
        }
        OP_VG_INV_DO => {
            // MULTIREMOVEDISCARD（GameLogic.php:740-753: 選んだ順 = 墓地の添字の昇順）→ MULTIBANISH "DISCARD"（:661-672、banisher は持ち主）
            // → INVERTEXISTENCE（GameLogic.php:2024-2043）: 攻撃アクション 1 枚と非攻撃アクション 1 枚なら秘術ダメージ 2
            let th = 1 - p;
            let tl = th as usize;
            let mut idx = [0usize; 2];
            let mut k = 0;
            for o in &g.opts[..g.n_opts as usize] {
                if o.zone() == ZM_PICKED && k < 2 {
                    idx[k] = o.idx() as usize;
                    k += 1;
                }
            }
            g.n_opts = 0;
            if k == 0 {
                return Ret::Static(last);
            }
            idx[..k].sort_unstable();
            let mut cards = [0 as CardId; 2];
            for j in (0..k).rev() {
                cards[j] = g.p[tl].grave.remove(idx[j]);
            }
            let (mut aa, mut naa) = (0, 0);
            for &c in &cards[..k] {
                let pow = levia::modified_power(g, c, th);
                g.banish_card(c, th, F_GY, BM_NONE, th, pow);
                match ci(c).ty {
                    TY_ATTACK => aa += 1,
                    TY_ACTION => naa += 1,
                    _ => {}
                }
            }
            if aa == 1 && naa == 1 {
                viserai::deal_arcane(g, p, 2);
            }
            Ret::Static(last)
        }
        OP_VG_SUCC_OPTS => {
            // MULTIZONEINDICES THEIRHAND（空なら PASS: MZLogic.php:940）→ CHOOSEMULTIZONE
            g.n_opts = 0;
            let th = 1 - pl;
            if g.p[th].hand.is_empty() {
                return Ret::Static(Lr::Pass);
            }
            for i in 0..g.p[th].hand.len() {
                push_opt(g, levia_k3::Z_K3, i);
            }
            prompt(g, PH_CHOOSEMZ, SUCCUMB_TO_TEMPTATION_YELLOW)
        }
        OP_VG_SUCC_DO => {
            // MZDiscard（MZLogic.php:181-201）: 持ち主の墓地へ（from "HAND"）。持ち主でない側が捨てさせるので CardDiscarded は呼ばない → MZREMOVE
            let Lr::Mz(_, i) = last else { return Ret::Static(last) };
            let th = 1 - p;
            let i = i as usize;
            if i >= g.p[th as usize].hand.len() {
                return Ret::Static(last);
            }
            let c = g.p[th as usize].hand.remove(i);
            g.kn_hand_public(th, c);
            g.add_graveyard_from(c, th, F_HAND, false);
            Ret::Static(Lr::Card(c))
        }
        _ => {
            debug_assert!(false, "unknown viserai_g op {}", f.op);
            Ret::Static(last)
        }
    }
}
