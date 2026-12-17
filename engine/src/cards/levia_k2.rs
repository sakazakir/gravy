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

/// Soul Harvest の追加コスト: FINDINDICES "GY"（表向きの墓地。MONCards.php:3646-3647）
pub const OP_K2_SH_FIND: u8 = 75;
/// MULTICHOOSEDISCARD（6 枚ちょうど）を 1 枚ずつ選ぶ（下の「複数選択の分け方」）
pub const OP_K2_SH_PICK: u8 = 76;
/// VALIDATECOUNT 6 → SpecificLogic（MONCards.php:3665-3677）
pub const OP_K2_SH_DO: u8 = 77;

/// 追放からのプレイで、使える許可が 2 つ以上のときの BUTTONINPUT（NetworkingLibraries.php:3488-3496）
pub const OP_K2_MODE_PROMPT: u8 = 78;
/// SETCLASSSTATE CS_BanishPlayMode（:3495）
pub const OP_K2_MODE_SET: u8 = 79;

/// Pull from Beyond: Opt 2 の後の AWAIT（デッキの上を追放し、青なら Gate to i'Arathael。IARCards.php:1385-1390）
pub const OP_K2_PULL: u8 = 80;
/// Pull from Beyond の OPT のプロンプト（v11_k2 の OP_C_OPT_FIND・OP_C_OPT_DO と組む。プロンプトのカードだけ違う）
pub const OP_K2_OPT_PROMPT: u8 = 81;
/// Gate to i'Arathael の対象: MYBANISH の Blood Debt の A・AA → CHOOSEMULTIZONE（SetTargets、IARCards.php:940-944）
pub const OP_K2_GATE_OPTS: u8 = 82;
/// 選んだ追放のカードを Gate の層の target に（追放領域の位置 + 1。追放から取り除かれると on_banish_remove が詰める）
pub const OP_K2_GATE_SET: u8 = 83;
/// Gate の層の target: 対象のカードが追放領域を離れた
pub const GATE_TARGET_GONE: u16 = 0xFFFF;
/// Unique の規則（CheckUnique、IARShared.php:84-127）: 同じ Moniker の Ally から 1 体を選ぶ（may:false）
pub const OP_K2_UNIQUE_OPTS: u8 = 84;
/// ProcessUniqueAwait（IARShared.php:129-138）: 選んだ Ally を取り除き、もう一度確かめる
pub const OP_K2_UNIQUE_DO: u8 = 85;
/// Blasmophet, the Insatiable Hunger の終了フェイズ: MYHAND → MAYCHOOSEMULTIZONE（IARCards.php:1455-1462）。続きは OP_K2_BLAS_DO
pub const OP_K2_HUNGER_OPTS: u8 = 86;
/// このターンに Blood Debt を追放していなければ Ally を破壊（SpecificLogic、IARCards.php:1476-1484）。p = Ally の位置
pub const OP_K2_HUNGER_CHECK: u8 = 87;

// ---- 選択のゾーン（11・13）----
/// 追放領域のカード（優先権のある判断点では「追放からプレイ」= mode 14。正規化入力 {"t":"play","from":"banish"}）
pub const Z_MYBANISH: u8 = 11;
/// K2 の小さい選択（行動の種類を増やさないため、カードの欄を番号に使う）: 0..3 = 追放からのプレイの許可（MODE_*）
pub const Z_K2_MISC: u8 = 13;
/// 追放からプレイする許可（GetBanishPlayModes の並び、NetworkingLibraries.php:2615-2636）
pub const MODE_GATE: u8 = 0;
pub const MODE_HORROR: u8 = 1;
pub const MODE_HUNGER: u8 = 2;
pub const MODE_PAY: u8 = 3;
/// v3: Rune Gate（Runechant の数 ≥ コストなら無料。NetworkingLibraries.php:2631）。ボタンの並びは Hunger と Pay の間（MODE_ORDER）
pub const MODE_RUNEGATE: u8 = 4;
pub const MODE_NAMES: [&str; 5] = ["Gate_to_iArathael", "Shadowrealm_Horror", "Blasmophet_the_Insatiable_Hunger", "Pay_resources", "Runegate"];
/// GetBanishPlayModes の並び（ボタンの順）
pub const MODE_ORDER: [u8; 5] = [MODE_GATE, MODE_HORROR, MODE_HUNGER, MODE_RUNEGATE, MODE_PAY];

// ---- フェイズ（28〜33）----
/// MULTICHOOSEDISCARD（Soul Harvest）。Talishar は 6 枚の組を 1 回の入力（mode 19）で選ぶ。エンジンは行動の表を
/// 増やさないよう、同じフェイズのまま 1 枚ずつ 6 回選ぶ（カード ID の昇順でだけ選べるので、選び方は名前の多重集合と 1 対 1）。
/// 意図した 1:1 からの違い（engine/TODO.md）。replay は "multi" の入力を 6 手に分けて与える。
pub const PH_K2_MULTI: u8 = 28;
/// 選び終えた選択肢の印（Opt.zone。選択のゾーン 0..15 の外）。
const ZM_PICKED: u8 = 0xF0;

// ---- 今ターンの効果（110〜125）----
pub use crate::effects::levia_k2::*; // 今ターンの効果の ID（E_*）は宣言表 src/effects.rs

#[inline]
pub fn is_my_effect(id: u8) -> bool {
    (110..=125).contains(&id)
}

/// CombatEffectActive（攻撃に当たり、CleanUpCombatEffects で消える）: Horror の BUFF・GOAGAIN（MSTCards.php:2099-2101）と
/// Soul Harvest（MONCards.php:3679-3681）。-PLAY はターンの終わりまで残る。
#[inline]
pub fn combat_effect_active(id: u8) -> bool {
    matches!(id, E_HORROR_BUFF | E_HORROR_GA | E_SOUL1..=E_SOUL6)
}

/// 攻撃が始まったとき、今ターンの効果をこの攻撃に当てる（levia::on_attack と同じ形）。
pub fn on_attack(g: &mut Game) {
    let m = g.main;
    for k in 0..g.n_eff as usize {
        let e = g.eff[k];
        if e.player != m || e.active {
            continue;
        }
        match e.id {
            E_HORROR_BUFF => g.chain[0].pow_mod += 1,
            E_HORROR_GA => g.cc_ga = true,
            E_SOUL1..=E_SOUL6 => g.chain[0].pow_mod += (e.id - E_SOUL1 + 1) as i8,
            _ => continue,
        }
        g.eff[k].active = true;
    }
}

/// ヒーローに当たったときの誘発（HeroHitTrigger。Soul Harvest、MONCards.php:3687-3689）。解決では相手の soul の枚数だけ
/// ライフを失わせるが、このプールの相手は soul を持たないので何も起きない（:3691-3694）。層だけ積む。
#[inline]
pub fn hit_effects(g: &mut Game, a: ChainCard) {
    if a.card == SOUL_HARVEST_BLUE {
        g.add_layer(Layer { kind: LK_TRIGGER, player: g.main, card: a.card, ability: TR_HIT, ..Default::default() });
    }
}

// ---- 誘発の種類（Layer.ability、50〜69）----
/// 攻撃時の誘発（AddLayer("TRIGGER", …, "ATTACKTRIGGER")。Deadwood Rumbler、MONCards.php:966）
pub const TR_K2_ATTACK: u8 = 50;
/// 墓地に置かれたときの誘発（Beast Within、CardSetters.php:840-842）
pub const TR_K2_GRAVE: u8 = 51;

/// この担当が実装したカード。
#[inline]
pub fn is_mine(c: CardId) -> bool {
    family(c) == FAM_LEVIA_K2 // data/card_family.txt の [levia_k2]
}

#[inline]
pub fn is_my_op(op: u8) -> bool {
    (70..=89).contains(&op)
}

/// 攻撃だけの Ally（能力の種類 AA、コスト 0。MONShared.php:18,45）。v11_k3::attack_only から呼ぶ。
#[inline]
pub fn ally_attack_only(c: CardId) -> bool {
    // v3 担当 L: Hunger も（Consuming Appetite の効果があるときだけ起動できる。ally_playable が見る）
    c == BLASMOPHET_THE_SOUL_HARVESTER || c == BLASMOPHET_THE_INSATIABLE_HUNGER
}

/// カードの種類が Instant（"I"）。CanPlayInstant の段階ならいつでも出せ、アクションポイントを使わない（CardDictionary.php:1936）。
#[inline]
pub fn is_instant_card(c: CardId) -> bool {
    ci(c).ty == TY_INSTANT
}

// ======================= 合法手 =======================
/// IsPlayRestricted（Doomsday: 追放領域の表向きの Blood Debt が 6 枚未満なら出せない。CardDictionary.php:2602-2603）。
pub fn play_restricted(g: &Game, p: u8, c: CardId) -> bool {
    match c {
        DOOMSDAY_BLUE => g.blood_debt_count(p) < 6,
        // MONCards.php:3641-3644（Discard::NumCards は表向きだけ数える。Classes/Discard.php:26-34）
        SOUL_HARVEST_BLUE => grave_face_up(g, p) < 6,
        // MSTCards.php:2089-2091（Discard::NumCards は表向きだけ数える）
        SHADOWREALM_HORROR_RED => grave_face_up(g, p) < 3,
        _ => false,
    }
}

/// 手札・アーセナルのカード（この担当のカード）をプレイできるか。他のカードは None。
pub fn hand_playable(g: &Game, p: u8, c: CardId, phase: u8, main_ok: bool, from: u8, strict: bool) -> Option<bool> {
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

#[inline]
fn grave_face_up(g: &Game, p: u8) -> usize {
    g.p[p as usize].grave.len() - g.p[p as usize].grave.n_down()
}

/// PH_K2_MULTI の合法手: まだ選んでいないカードのうち、直前に選んだカード以上の ID で、そこから先の残りで 6 枚に届くもの。
pub fn legal_multi(g: &Game, out: &mut ActionList) {
    let opts = &g.opts[..g.n_opts as usize];
    let mut picked = 0usize;
    let mut last = 0 as CardId;
    for o in opts {
        if o.zone() == ZM_PICKED {
            picked += 1;
            last = last.max(g.p[g.current as usize].grave.c[o.idx() as usize]);
        }
    }
    let need = 6usize.saturating_sub(picked);
    let mut seen = CardSet::default();
    for o in opts {
        if o.zone() != Z_MYGRAVE {
            continue;
        }
        let c = g.opt_card(*o);
        if c < last || seen.has(c) {
            continue;
        }
        seen.insert(c);
        let avail = opts.iter().filter(|x| x.zone() == Z_MYGRAVE && g.opt_card(**x) >= c).count();
        if avail >= need {
            out.push(Action::choose(Z_MYGRAVE, c));
        }
    }
}

/// PayAdditionalCosts（この担当のカード。手札・アーセナル・追放からのプレイ）。
pub fn pay_additional_costs(g: &mut Game, card: CardId, from: u8, idx: u8) {
    if from == F_PLAY && card == GATE_TO_IARATHAEL {
        return gate_pay(g, idx);
    }
    if from == F_EQUIP || from == F_PLAY {
        return;
    }
    let p = g.current;
    match card {
        // MONCards.php:3646-3653
        SOUL_HARVEST_BLUE => {
            g.add_dq(OP_K2_SH_FIND, p, 0, false);
            g.add_dq(OP_K2_SH_PICK, p, 0, true);
            g.add_dq(OP_K2_SH_DO, p, 0, true);
        }
        // MSTCards.php:2093-2097
        SHADOWREALM_HORROR_RED => {
            let n = levia::random_banish3_gy(g, p);
            if n > 0 {
                g.add_effect(E_HORROR_BUFF, p, 0);
            }
            if n > 1 {
                g.add_effect(E_HORROR_GA, p, 0);
            }
            // 3 枚とも 6 以上（Diabolic Offering の数え方を含む）なら、その 3 枚のうち 1 枚をこのターンにプレイできる
            // （MONBrute.php:82-96。追放した 3 枚は追放領域の末尾に並ぶ）
            if n >= 3 {
                let len = g.p[p as usize].banish.len();
                g.add_effect(E_HORROR_PLAY, p, ((len - 3) as u16) | 3 << 8);
            }
        }
        _ => {}
    }
}

// ======================= 追放からのプレイ =======================
// 許可の印は今ターンの効果の uid に「追放領域の位置 | 枚数<<8」で持つ（Talishar は追放カードの uniqueID の一覧）。追放領域は
// 末尾にだけ足されるので、印の付いたカードは並んだままで、取り除きのたびに on_banish_remove で位置と枚数を直す。

#[inline]
fn window(uid: u16) -> (usize, usize) {
    ((uid & 0xff) as usize, (uid >> 8) as usize)
}

/// 追放領域からカードが取り除かれたとき（game.rs banish_remove から）。層を全部なめるので、呼ぶ側（continue_dq など）に
/// 展開されると前置きが重くなる。展開しない。
#[inline(never)]
pub fn on_banish_remove(g: &mut Game, player: u8, i: usize) {
    if g.feat & super::viserai_i::FT_VISERAI_I != 0 {
        super::viserai_i::on_banish_remove(g, player, i); // v3 I: Spoiled Skull の対象の位置
    }
    if g.feat & super::viserai_o::FT_VISERAI_O != 0 {
        super::viserai_o::on_banish_remove(g, player, i); // v3 担当 O: Painful Passage の効果の位置
    }
    // 層にある Gate to i'Arathael の対象（追放の位置 + 1）も詰める（PR #22 レビュー 軽微7）。Talishar は対象を固有 ID で持つ
    // （IARCards.php:922-930 の PlayAbility は target の uid で効果を足す）ので、位置がずれても同じカードを指す。対象のカード自身が
    // 追放から離れたら、効果は足すがどのカードにも当たらない（GATE_TARGET_GONE。推測: Talishar は消えた uid のまま効果を足す）
    for k in 0..g.n_layers as usize {
        let l = g.layers[k];
        if l.kind == LK_CARD && l.card == GATE_TO_IARATHAEL && l.player == player && l.target > 0 && l.target != GATE_TARGET_GONE {
            let t = (l.target - 1) as usize;
            if t == i {
                g.layers[k].target = GATE_TARGET_GONE;
            } else if t > i {
                g.layers[k].target -= 1;
            }
        }
    }
    for k in 0..g.n_eff as usize {
        let e = g.eff[k];
        if e.player == player && matches!(e.id, E_HORROR_PLAY | E_GATE) {
            let (base, len) = window(e.uid);
            if i < base {
                g.eff[k].uid -= 1;
            } else if i < base + len {
                g.eff[k].uid -= 1 << 8;
            }
        }
    }
}

fn window_effect(g: &Game, p: u8, id: u8, pos: usize) -> Option<usize> {
    (0..g.n_eff as usize).find(|&k| {
        let e = g.eff[k];
        let (base, len) = window(e.uid);
        e.id == id && e.player == p && pos >= base && pos < base + len
    })
}

/// GetBanishPlayModes（NetworkingLibraries.php:2615-2636）: 追放領域の位置 pos のカードをプレイできる許可（MODE_* のビット）。
/// 0 なら PlayableFromBanish が偽（CardDictionary.php:4107-4135。このプールで当たる分: TT の印、Horror、Gate、Hunger）。
pub fn banish_modes(g: &Game, p: u8, pos: usize) -> u8 {
    let me = &g.p[p as usize];
    let c = me.banish.c[pos];
    if me.banish.is_down(pos) {
        return 0;
    }
    let info = ci(c);
    let mut m = 0u8;
    if g.n_eff > 0 {
        if window_effect(g, p, E_GATE, pos).is_some() {
            m |= 1 << MODE_GATE;
        }
        if info.ty != TY_EQUIP && window_effect(g, p, E_HORROR_PLAY, pos).is_some() {
            m |= 1 << MODE_HORROR;
        }
        if info.blood_debt && matches!(info.ty, TY_ACTION | TY_ATTACK) && g.has_effect(E_HUNGER, p) {
            m |= 1 << MODE_HUNGER;
        }
    }
    if (pos < 128 && me.ban_tt >> pos & 1 != 0)
        || (g.feat & FT_VISERAI != 0 && (super::viserai_k1::playable_from_banish(c) || super::viserai_k2::playable_from_banish(c) || super::viserai_g::playable_from_banish(g, p, c)))
    {
        m |= 1 << MODE_PAY; // v3 担当 B: Gloomblade の PlayableFromBanish（常に真）。担当 C: Shadow of Ursur・Enshrine Sin
    }
    if g.feat & FT_VISERAI != 0 {
        m |= super::viserai_basic::banish_modes(g, p, c); // v3: Rune Gate・追放からプレイできるカード
    }
    m
}

/// 追放領域（持ち主 owner）の位置 pos のカードの状態の鍵（PR #22 レビュー 重大3）。同じ名前で鍵が同じカードは 1 つの手にまとめ、
/// 違えば別の手（A_ALT）にする。鍵: カード（裏向きは選択肢に出ないので鍵に入れない）・TT の印・威圧の印・Gate の許可があるか・どの Horror の許可の窓に
/// 入っているか（効果の添字 + 1。Talishar の FindSpecificEffect("shadowrealm_horror_red-PLAY", uid) の添字に当たる）。
/// Hunger（Blood Debt の A・AA ならどれでも）はカードで決まるので鍵に入れない。legal.php の LegalBanishClass と同じ分け方。
pub fn banish_class(g: &Game, owner: u8, pos: usize) -> u32 {
    let me = &g.p[owner as usize];
    let c = me.banish.c[pos] as u32;
    let bit = |m: u128| (pos < 128 && m >> pos & 1 != 0) as u32;
    let (gate, horror) = if g.n_eff == 0 {
        (0, 0)
    } else {
        (window_effect(g, owner, E_GATE, pos).is_some() as u32, window_effect(g, owner, E_HORROR_PLAY, pos).map_or(0, |k| k as u32 + 1))
    };
    // v3 担当 O: Painful Passage の効果（legal.php の LegalBanishClass の $pp）。horror は効果の添字 + 1 で 7 ビットまで
    let pp = if g.feat & super::viserai_o::FT_VISERAI_O != 0 && g.n_eff > 0 { super::viserai_o::banish_class_bits(g, owner, pos) } else { 0 };
    // カード ID は 16 ビットまで、印はその上
    c | bit(me.ban_tt) << 16 | bit(me.ban_int) << 17 | gate << 18 | horror << 19 | pp << 27
}

/// 優先権のある判断点（M・A・D・INSTANT）で、追放領域からプレイできるカードを足す（mode 14。NetworkingLibraries.php:213-226）。
/// 同じ名前のカードは状態の鍵（banish_class）ごとに 1 手: 1 組目は A_CHOOSE(Z_MYBANISH)、2 組目以降は A_ALT（PR #22 レビュー 重大3）。
pub fn banish_moves(g: &Game, p: u8, phase: u8, main_ok: bool, strict: bool, shortcut: bool, out: &mut ActionList) {
    let me = &g.p[p as usize];
    if g.n_eff == 0 && me.ban_tt == 0 && g.feat & FT_VISERAI == 0 {
        return;
    }
    let mut checked = CardSet::default(); // カードごとにプレイできるかを 1 回だけ調べる
    let mut ok = CardSet::default();
    let mut vs = VariantSet::default();
    for pos in 0..me.banish.len() {
        let c = me.banish.c[pos];
        if me.banish.is_down(pos) || banish_modes(g, p, pos) == 0 {
            continue;
        }
        if !checked.has(c) {
            checked.insert(c);
            // 解決ステップの近道（§3.3）は legal.php が追放の分には当てない（手札・アーセナルだけ）。Talishar の PlayCard は追放からの
            // アクションを出さずにパスする（NetworkingLibraries.php:2731-2747 の switch は HAND・ARS だけ戻し、追放のカードはそのまま残る）。
            // エンジンの play_card も同じ（v3 C: Enshrine Sin の記録 g3006 #137）
            // そのときは支払わないので、払えるかは見ない（行き止まりにならない。記録 g3046 #91: 資源も手札も無い）
            let sc = shortcut && super::is_shortcut_action_g(g, c, F_BANISH);
            if super::hand_playable(g, p, c, phase, main_ok, F_BANISH, strict && !sc) {
                ok.insert(c);
            }
        }
        if !ok.has(c) {
            continue;
        }
        // 組の番号は banish_play_pos と同じく全部の位置で振る（払えない位置を飛ばすと、手の番号と出る位置がずれる。PR 33 レビュー 重大1）。
        // 組の鍵に Gate・Horror の窓が入るので、同じ組なら払えるかも同じ
        let (v, new) = vs.add(c, banish_class(g, p, pos));
        if new && (!strict || (shortcut && super::is_shortcut_action_g(g, c, F_BANISH)) || banish_pos_ok(g, p, pos)) {
            if let Some(a) = variant_action(v, c, Action::choose(Z_MYBANISH, c)) {
                out.push(a);
            }
        }
    }
}

/// 追放からのプレイの手（組の番号 v、カード）が指す追放の位置（その組の最初の位置）。
pub fn banish_play_pos(g: &Game, v: u8, card: CardId) -> Option<usize> {
    let p = g.current;
    let me = &g.p[p as usize];
    let mut vs = VariantSet::default();
    for pos in 0..me.banish.len() {
        if me.banish.c[pos] != card || me.banish.is_down(pos) || banish_modes(g, p, pos) == 0 {
            continue;
        }
        let (k, new) = vs.add(card, banish_class(g, p, pos));
        if new && k == v {
            return Some(pos);
        }
    }
    None
}

/// 優先権のある判断点か（追放の手が「追放からのプレイ」を意味する）。
#[inline]
pub fn is_banish_play_phase(g: &Game) -> bool {
    matches!(g.phase, PH_M | PH_A | PH_D | PH_INSTANT)
}

/// A_CHOOSE・A_ALT のうち、決定キューの選択肢でないもの（追放からのプレイ）。v = 組の番号（A_CHOOSE は 0）。処理したら true。
pub fn apply_choose(g: &mut Game, zone: u8, v: u8, card: CardId) -> bool {
    if zone != Z_MYBANISH || !is_banish_play_phase(g) {
        return false;
    }
    if let Some(pos) = banish_play_pos(g, v, card) {
        g.play_card(card, F_BANISH, pos as u8);
    }
    true
}

/// 正規化入力（照合用）: 追放からのプレイと、許可のボタン。
pub fn normalize_choose(g: &Game, zone: u8, card: CardId) -> Option<serde_json::Value> {
    match zone {
        // 決定キューの選択（Gate の対象）
        // v3: 複数選択（Spoiled Skull の MULTICHOOSEBANISH、Permanent Interment の追放）の 1 枚ずつの選択も choose
        Z_MYBANISH if matches!(g.phase, PH_CHOOSEMZ | PH_MAYCHOOSEMZ) || crate::cards::viserai_i::is_my_phase(g.phase) || g.phase == crate::cards::viserai_h::PH_VH_MULTIBAN => Some(serde_json::json!({"t": "choose", "zone": "mybanish", "card": ci(card).id})),
        Z_MYBANISH => Some(serde_json::json!({"t": "play", "from": "banish", "card": ci(card).id})),
        Z_K2_MISC if (card as usize) < MODE_NAMES.len() => Some(serde_json::json!({"t": "button", "label": MODE_NAMES[card as usize]})),
        _ => None,
    }
}

/// 許可のボタンの名前（snapshot の options_string）。
pub fn button_label(o: Opt) -> Option<&'static str> {
    (o.zone() == Z_K2_MISC && (o.idx() as usize) < MODE_NAMES.len()).then(|| MODE_NAMES[o.idx() as usize])
}

/// AddPrePitchDecisionQueue の追放の分（NetworkingLibraries.php:3487-3497）: 許可が 1 つならそれに決め、2 つ以上ならボタンで選ぶ。
pub fn add_prepitch_dq(g: &mut Game, from: u8, idx: u8) {
    if from != F_BANISH {
        return;
    }
    let p = g.current;
    let m = banish_modes(g, p, idx as usize);
    g.k2_ban_mode = 0xff;
    if m.count_ones() == 1 {
        g.k2_ban_mode = m.trailing_zeros() as u8;
    } else if m != 0 {
        g.add_dq(OP_K2_MODE_PROMPT, p, m as u16, false);
        g.add_dq(OP_K2_MODE_SET, p, 0, true);
    }
}

/// ApplyBanishPlayMode（NetworkingLibraries.php:2638-2660。PlayCard の 2 回目、コストを決める前 :2827）: 使った許可の効果を消す。
pub fn apply_banish_mode(g: &mut Game) {
    let p = g.current;
    let pos = g.pend_idx as usize;
    let k = match g.k2_ban_mode {
        MODE_GATE => window_effect(g, p, E_GATE, pos),
        MODE_HORROR => window_effect(g, p, E_HORROR_PLAY, pos),
        MODE_HUNGER => g.find_effect(E_HUNGER, p),
        _ => None,
    };
    if let Some(k) = k {
        g.remove_effect_at(k);
    }
    // v3 C: Gate でプレイしたかを残す（Enshrine Sin の SelfCostModifier が CS_PlayedFromGateUID を読む。次の追放からのプレイで戻る）
    g.k2_ban_mode = if g.k2_ban_mode == MODE_GATE { super::viserai_k2::BAN_MODE_GATE_USED } else { 0xff };
}

/// 支払いの後、追放領域からプレイしたカードを取り除く（NetworkingLibraries.php:3139-3141）。
pub fn remove_played_from_banish(g: &mut Game, card: CardId, idx: u8) {
    let p = g.current;
    let me = &g.p[p as usize];
    let i = idx as usize;
    let pos = if i < me.banish.len() && me.banish.c[i] == card && !me.banish.is_down(i) { Some(i) } else { me.banish.find_up(card) };
    if let Some(i) = pos {
        if g.feat & super::viserai_o::FT_VISERAI_O != 0 {
            super::viserai_o::on_play_from_banish(g, p, i, card); // v3 担当 O: Painful Passage の効果を攻撃へ
        }
        g.banish_remove(p, i);
    }
}

/// 追放のカード c を許可 mode でプレイしたとき払えるか（PH_BUTTON の合法手と、追放からのプレイの手の両方で使う）。
/// 払えない許可は行き止まり（Rune Gate 以外は印刷のコストを払う。v3: Rune Gate があると払えなくても追放から出せる。記録 g1311 #158）
pub fn banish_mode_ok(g: &Game, p: u8, c: CardId, mode: u8) -> bool {
    if mode == MODE_RUNEGATE {
        return true;
    }
    // v3 G: Usurp the Shadow Throne はこのターンに Usurp していればコスト -6（SelfCostModifier、IARCards.php:2234-2237）。
    // 印刷のコストで見ると、プレイの手では払えるのに許可が全部消えて合法手が 0 になる（学習 vast-66275029 の 336 反復目で停止）
    // 他のカードも SelfCostModifier 込み（Arknight Descendancy は Runechant の数だけ安い。記録 rec_c2 g3107 #94）。Enshrine Sin だけは
    // play_cost が前のプレイの許可（k2_ban_mode）を読むので印刷のコストから
    let mut cost = if c == ENSHRINE_SIN_RED { ci(c).cost } else { super::play_cost(g, c, F_BANISH, 0) };
    // v3 C: Enshrine Sin は Gate でなければコスト +1（IARCards.php:8285-8297。記録 g3200 #78）。前からの判定どおり Pay_resources の許可だけで見る
    // （Horror の許可でも +1 にすると記録 rec_c2・rec_c3 の 1 局ずつがずれた）
    if c == ENSHRINE_SIN_RED && mode == MODE_PAY && g.feat & FT_VISERAI != 0 {
        cost += 1;
    }
    cost -= if g.feat & FT_LEVIA != 0 { levia::cost_reduction(g, p, c, F_BANISH) } else { 0 };
    super::affordable(g, p, cost, 0)
}

/// 追放の位置 pos のカードを、どれかの許可で払ってプレイできるか（許可は位置ごとに違う。同じ名前の Enshrine Sin の一方だけ Gate の窓に
/// 入っているとき、カードごとの判定では払えない方も出てしまい、支払いで合法手が 0 になった。無作為対局で再現）。
pub fn banish_pos_ok(g: &Game, p: u8, pos: usize) -> bool {
    let m = banish_modes(g, p, pos);
    let c = g.p[p as usize].banish.c[pos];
    (0..MODE_NAMES.len() as u8).any(|k| m & 1 << k != 0 && banish_mode_ok(g, p, c, k))
}

/// PH_BUTTON の合法手（許可のボタン）。K2 の選択肢でなければ false。
pub fn legal_modes(g: &Game, out: &mut ActionList) -> bool {
    if g.n_opts == 0 || g.opts[0].zone() != Z_K2_MISC {
        return false;
    }
    let (p, c) = (g.current, g.pend_card);
    for o in &g.opts[..g.n_opts as usize] {
        if !banish_mode_ok(g, p, c, o.idx() as u8) {
            continue;
        }
        out.push(Action::choose(Z_K2_MISC, o.idx() as CardId));
    }
    true
}

// ======================= 追放の小道具 =======================
/// デッキの一番上を追放する（Deck::BanishTop、Classes/Deck.php:88-101。mod "-"、from "DECK"）。追放したカード（無ければ 0）。
/// 効果の元（$EffectContext）が A・AA・能力なら、追放されたカードの BackAlleyTrigger が呼ばれる（CardSetters.php:119-123）。
/// 呼び出しはどれも元が A か AA（Beast Within・Pull from Beyond、K1 の攻撃時の誘発）なので、Back Alley Breakline なら誘発を積む。
pub fn banish_top(g: &mut Game, p: u8) -> crate::types::CardId {
    let pl = p as usize;
    if g.p[pl].deck.is_empty() {
        return 0;
    }
    let c = g.p[pl].deck.remove(0);
    g.kn_deck_removed(p, 0, c, false);
    // BackAlleyTrigger は BanishCard の中で 6 以上のパワーの処理（Hooves の誘発、CardSetters.php:140-149）より先（:119-123）
    if v11_k2::is_back_alley(c) {
        g.add_layer(Layer { kind: LK_TRIGGER, player: p, card: c, ..Default::default() });
    }
    let pow = levia::modified_power(g, c, p);
    g.banish_card(c, p, F_DECK, BM_NONE, p, pow);
    c
}

// ======================= 墓地に置かれたとき =======================
/// AddGraveyard の中（CardSetters.php:840-842）: Beast Within は「チェイン以外から」墓地に置かれたら誘発。
/// エンジンでチェインから墓地へ行く経路（リンクの終わり・チェインが閉じる）は from が F_NONE で来るので、
/// 手札（捨てる）・アーセナル・デッキから来たときだけ誘発する。
#[inline]
pub fn grave_trigger(g: &mut Game, card: CardId, player: u8, from: u8, from_deck: bool) {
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
        // IARCards.php:922-930: 対象の追放のカードに「このターンにプレイしてよい」
        (F_PLAY, GATE_TO_IARATHAEL) => {
            if l.target == GATE_TARGET_GONE {
                g.add_effect(E_GATE, p, 0); // 窓の長さ 0: どの位置にも当たらない
            } else if l.target > 0 {
                g.add_effect(E_GATE, p, (l.target - 1) | 1 << 8);
            }
        }
        (F_PLAY, _) | (F_EQUIP, _) => {}
        // MONCards.php:965-968: 攻撃時の誘発を層に積む
        (_, DEADWOOD_RUMBLER_BLUE) => {
            g.add_layer(Layer { kind: LK_TRIGGER, player: p, card: l.card, ability: TR_K2_ATTACK, ..Default::default() });
        }
        // MONTalent.php:65-67: PlayAlly（トークン。status 2・体力 6: AllyAbilities.php:36-38）。PlayAlly の最後に CheckUnique
        // （AllyAbilities.php:73。Moniker は "blasmophet" なので Hunger と同じ組）
        (_, DOOMSDAY_BLUE) => play_ally(g, p, BLASMOPHET_THE_SOUL_HARVESTER),
        // IARCards.php:1426-1441 → 1380-1383: Opt 2 → デッキの上を追放（OPT の FIND が PASS なら続きは飛ぶ: subsequent）
        (_, PULL_FROM_BEYOND_BLUE) => {
            g.add_dq(v11_k2::OP_C_OPT_FIND, p, 2, false);
            g.add_dq(OP_K2_OPT_PROMPT, p, 0, true);
            g.add_dq(v11_k2::OP_C_OPT_DO, p, 0, false);
            g.add_dq(OP_K2_PULL, p, 0, true);
        }
        // IARCards.php:6873-6876
        (_, RITES_OF_NIGHTFALL_BLUE) => g.create_gate(p),
        // IARCards.php:7274-7280: このターンに 6 以上のパワーのカードを追放していれば Blasmophet, the Insatiable Hunger
        (_, GOREMASS_SUMMONING_BLUE) => {
            if g.p[p as usize].num6_ban > 0 {
                play_ally(g, p, BLASMOPHET_THE_INSATIABLE_HUNGER);
            }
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

// ======================= トークン: Ally（Blasmophet）=======================
/// 名前に Blasmophet を含む Ally（Moniker "blasmophet"、CardDictionary.php:4879-4884）。
#[inline]
fn is_blasmo(c: CardId) -> bool {
    matches!(c, BLASMOPHET_THE_INSATIABLE_HUNGER | BLASMOPHET_THE_SOUL_HARVESTER)
}

/// PlayAlly（AllyAbilities.php:3-75）: トークンの Ally を出し、EntersArenaAbility（Hunger は自分の uid つきの効果。
/// IARCards.php:1499-1501 → 1486-1489）、最後に CheckUnique。K1 の Rumbling Hunger・Beckoning Hunger もこれで作る。
pub fn play_ally(g: &mut Game, p: u8, card: CardId) {
    let pl = p as usize;
    let uid = g.new_uid();
    let n0 = g.p[pl].n_allies;
    g.p[pl].add_ally(Ally { card, status: 2, life: ci(card).ally_health, tapped: false, uid, power: 0 });
    if g.p[pl].n_allies == n0 {
        return; // 溢れ
    }
    if card == BLASMOPHET_THE_INSATIABLE_HUNGER {
        g.add_effect(E_HUNGER, p, uid);
    }
    check_unique(g, p);
}

/// CheckUnique（IARShared.php:84-127）: Unique の Ally（Hunger）があり、同じ Moniker の Ally が 2 体以上なら 1 体を選んで取り除く。
fn check_unique(g: &mut Game, p: u8) {
    let al = g.p[p as usize].allies();
    if al.iter().any(|a| a.card == BLASMOPHET_THE_INSATIABLE_HUNGER) && al.iter().filter(|a| is_blasmo(a.card)).count() > 1 {
        g.add_dq(OP_K2_UNIQUE_OPTS, p, 0, false);
        g.add_dq(OP_K2_UNIQUE_DO, p, 0, true);
    }
}

/// Unique の規則の選択か（Ally をスロットで区別する。v11_k3::is_ally_slot_prompt から）。
#[inline]
pub fn is_unique_prompt(g: &Game) -> bool {
    g.phase == PH_CHOOSEMZ && g.n_dq > 0 && g.dq[0].op == OP_K2_UNIQUE_DO
}

/// InterchangeableChoices（AI/PlayerMacros.php:264-294）の K2 の分。None なら既定の判定。
/// Unique: どれかの Ally の uid を今ターンの効果（Hunger）が指していれば入れ替えられない。
/// 追放領域（Gate の対象）: 同じカード・同じ状態（TT の印）で、どの位置も Gate・Horror の効果・層から指されていないこと。
pub fn interchangeable(g: &Game) -> Option<bool> {
    let p = g.current;
    let me = &g.p[p as usize];
    let opts = &g.opts[..g.n_opts as usize];
    if is_unique_prompt(g) {
        let pointed = opts.iter().any(|o| {
            let uid = me.allies[o.idx() as usize].uid;
            g.eff[..g.n_eff as usize].iter().any(|e| e.id == E_HUNGER && e.uid == uid)
        });
        return if pointed { Some(false) } else { None };
    }
    if opts[0].zone() != Z_MYBANISH {
        return None;
    }
    let f = opts[0].idx() as usize;
    let tt = |i: usize| i < 128 && me.ban_tt >> i & 1 != 0;
    for o in opts {
        let i = o.idx() as usize;
        // Horror の許可（効果の uid の並びに追放のカードの uid が入る: MONBrute.php:96）も「指されている」（PR #22 レビュー 重大3 の
        // シナリオ tools/talishar/test_record.py test_banish_classes_match_engine で確認）
        if o.zone() != Z_MYBANISH
            || me.banish.c[i] != me.banish.c[f]
            || me.banish.is_down(i) != me.banish.is_down(f)
            || tt(i) != tt(f)
            || window_effect(g, p, E_GATE, i).is_some()
            || window_effect(g, p, E_HORROR_PLAY, i).is_some()
        {
            return Some(false);
        }
        if g.layers().iter().any(|l| l.kind == LK_CARD && l.card == GATE_TO_IARATHAEL && l.player == p && l.target == i as u16 + 1) {
            return Some(false);
        }
    }
    Some(true)
}

/// 手番の始め（AllyStartTurnAbilities、AllyAbilities.php:220-245）: 手番 → 非手番の順に、Hunger ごとに効果を足す
/// （StartTurnAbility / OppStartTurnAbility、IARCards.php:1491-1497）。
pub fn start_turn(g: &mut Game) {
    for p in [g.main, 1 - g.main] {
        for i in 0..g.p[p as usize].n_allies as usize {
            let a = g.p[p as usize].allies[i];
            if a.card == BLASMOPHET_THE_INSATIABLE_HUNGER {
                g.add_effect(E_HUNGER, p, a.uid);
            }
        }
    }
}

/// 終了フェイズの始まり（AllyBeginEndPhaseTriggers、AllyAbilities.php:485-518）: 手番 → 非手番の順に、Hunger ごとに
/// 「手札があれば 1 枚追放してよい → このターンに Blood Debt を追放していなければ破壊」を決定キューに積む（IARCards.php:1455-1474）。
pub fn end_step(g: &mut Game) {
    for p in [g.main, 1 - g.main] {
        for i in 0..g.p[p as usize].n_allies as usize {
            if g.p[p as usize].allies[i].card != BLASMOPHET_THE_INSATIABLE_HUNGER {
                continue;
            }
            if !g.p[p as usize].hand.is_empty() {
                g.add_dq(OP_K2_HUNGER_OPTS, p, 0, false);
                g.add_dq(OP_K2_BLAS_DO, p, 0, true);
            }
            g.add_dq(OP_K2_HUNGER_CHECK, p, i as u16, false);
        }
    }
}

/// Ally が場を離れたとき（RemoveAllyEffects、AllyAbilities.php:110-116）: Hunger の uid の効果を消す。
pub fn ally_removed(g: &mut Game, a: Ally) {
    if a.card == BLASMOPHET_THE_INSATIABLE_HUNGER {
        if let Some(k) = (0..g.n_eff as usize).find(|&k| g.eff[k].id == E_HUNGER && g.eff[k].uid == a.uid) {
            g.remove_effect_at(k);
        }
    }
}

// ======================= トークン: オーラ（Gate to i'Arathael）=======================
/// Gate の対象（MYBANISH:bloodDebtOnly=true;type=A / AA、IARCards.php:914-920。裏向きは出ない）。
#[inline]
fn gate_target_ok(c: CardId, down: bool) -> bool {
    !down && ci(c).blood_debt && matches!(ci(c).ty, TY_ACTION | TY_ATTACK)
}

/// オーラの起動（mode 22。行動は A_ITEM(GATE_TO_IARATHAEL)、正規化入力 {"t":"aura"}）。Instant（AbilityType "I"）・コスト 1・
/// 対象が無ければ IsPlayRestricted（IARCards.php:932-949）。
pub fn aura_moves(g: &Game, p: u8, phase: u8, strict: bool, out: &mut ActionList) {
    let me = &g.p[p as usize];
    if me.auras.find(GATE_TO_IARATHAEL).is_none() || !matches!(phase, PH_M | PH_A | PH_D | PH_INSTANT) {
        return;
    }
    if !me.banish.iter_down().any(|(c, d)| gate_target_ok(c, d)) || (strict && !super::affordable(g, p, 1, 0)) {
        return;
    }
    out.push(Action::with_card(A_ITEM, GATE_TO_IARATHAEL));
}

/// A_ITEM(GATE) の適用。処理したら true。
pub fn apply_aura(g: &mut Game, card: CardId) -> bool {
    if card != GATE_TO_IARATHAEL {
        return false;
    }
    let p = g.current as usize;
    if let Some(i) = g.p[p].auras.find(card) {
        g.play_card(card, F_PLAY, i as u8);
    }
    true
}

/// PayAdditionalCosts（IARCards.php:940-944）: 対象を選ぶ（SetTargets）決定キューを積み、Gate を破壊する（トークンは消える）。
fn gate_pay(g: &mut Game, idx: u8) {
    let p = g.current;
    g.add_dq(OP_K2_GATE_OPTS, p, 0, false);
    g.add_dq(OP_K2_GATE_SET, p, 0, true);
    let au = &mut g.p[p as usize].auras;
    let i = idx as usize;
    if i < au.len() && au.c[i] == GATE_TO_IARATHAEL {
        au.remove(i);
    } else if let Some(k) = au.find(GATE_TO_IARATHAEL) {
        au.remove(k);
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
                if !mg.is_down(i) {
                    push_opt(g, Z_MYGRAVE, i);
                }
            }
            for i in 0..tg.len() {
                if !tg.is_down(i) {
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
                let c = g.p[ol].grave.remove(i);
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
                    g.lose_life(p, 1);
                    break;
                }
                let c = banish_top(g, p);
                g.lose_life(p, 1);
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
        OP_K2_MODE_PROMPT => {
            g.n_opts = 0;
            for m in MODE_ORDER {
                if f.p >> m & 1 != 0 {
                    g.opts[g.n_opts as usize] = Opt::new(Z_K2_MISC, m as u16);
                    g.n_opts += 1;
                }
            }
            prompt(g, PH_BUTTON, g.pend_card)
        }
        OP_K2_MODE_SET => {
            if let Lr::Mz(Z_K2_MISC, m) = last {
                g.k2_ban_mode = m as u8; // 番号そのもの（0..N_MODE_ARGS）
            }
            Ret::Static(last)
        }
        OP_K2_SH_FIND => {
            let mg = g.p[pl].grave;
            g.n_opts = 0;
            for i in 0..mg.len() {
                if !mg.is_down(i) {
                    push_opt(g, Z_MYGRAVE, i);
                }
            }
            match g.n_opts {
                // 6 枚に足りない: Talishar は VALIDATECOUNT で巻き戻す。合法手で外してあるので来ない
                0..=5 => Ret::Static(Lr::Pass),
                // ちょうど 6 枚でも聞く（v3 で記録 core0 g6000 #61 に判断点が出た）。FINDINDICES GY は Discard::TotalCards（配列の要素数 =
                // 枚数 × DiscardPieces）まで回すので、選択肢の数が枚数の 3 倍になり（GameLogic.php:319-327、Classes/Discard.php:40-42）、
                // 複数選択の近道（選択肢の数 == 最小の数、AI/PlayerMacros.php:430-437）が働かない
                _ => prompt(g, PH_K2_MULTI, SOUL_HARVEST_BLUE),
            }
        }
        OP_K2_SH_PICK => {
            let Lr::Mz(Z_MYGRAVE, i) = last else { return Ret::Static(last) };
            let n = g.n_opts as usize;
            if let Some(o) = g.opts[..n].iter_mut().find(|o| o.zone() == Z_MYGRAVE && o.idx() == i) {
                *o = Opt::new(ZM_PICKED, o.idx());
            }
            if g.opts[..n].iter().filter(|o| o.zone() == ZM_PICKED).count() < 6 {
                g.prepend_dq(OP_K2_SH_PICK, p, 0, true);
                return prompt(g, PH_K2_MULTI, SOUL_HARVEST_BLUE);
            }
            Ret::Static(Lr::Num(6))
        }
        OP_K2_SH_DO => {
            // 選んだ添字の大きい方から墓地を取り除いて追放する（Discard→Banish。from "DISCARD"、mod "-"）。
            // Blood Debt の枚数 n が 1 以上なら "soul_harvest_blue-n"
            let mut bd = 0u8;
            let mut k = g.n_opts as usize;
            while k > 0 {
                k -= 1;
                let o = g.opts[k];
                if o.zone() != ZM_PICKED || o.idx() as usize >= g.p[pl].grave.len() {
                    continue;
                }
                let c = g.p[pl].grave.remove(o.idx() as usize);
                bd += ci(c).blood_debt as u8;
                let pow = levia::modified_power(g, c, p);
                g.banish_card(c, p, F_GY, BM_NONE, p, pow);
            }
            g.n_opts = 0;
            if bd > 0 {
                g.add_effect(E_SOUL1 + bd.min(6) - 1, p, 0);
            }
            Ret::Static(Lr::Num(bd as i16))
        }
        OP_K2_PULL => {
            let c = banish_top(g, p);
            if c != 0 && ci(c).pitch == 3 {
                g.create_gate(p);
            }
            Ret::Static(Lr::Card(c))
        }
        OP_K2_OPT_PROMPT => prompt(g, PH_OPT, PULL_FROM_BEYOND_BLUE),
        OP_K2_GATE_OPTS => {
            g.n_opts = 0;
            // TargetSearch（IARCards.php:914-915）は "type=A" の検索、続けて "type=AA" の検索の順（v3 の Cull が A。記録 g1516 #120）
            for ty in [TY_ACTION, TY_ATTACK] {
                for i in 0..g.p[pl].banish.len() {
                    let c = g.p[pl].banish.c[i];
                    if ci(c).ty == ty && gate_target_ok(c, g.p[pl].banish.is_down(i)) {
                        push_opt(g, Z_MYBANISH, i);
                    }
                }
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            prompt(g, PH_CHOOSEMZ, GATE_TO_IARATHAEL)
        }
        OP_K2_GATE_SET => {
            if let Lr::Mz(Z_MYBANISH, i) = last {
                if let Some(k) = (0..g.n_layers as usize).find(|&k| g.layers[k].kind == LK_CARD && g.layers[k].card == GATE_TO_IARATHAEL && g.layers[k].player == p) {
                    g.layers[k].target = i as u16 + 1;
                }
            }
            Ret::Static(last)
        }
        OP_K2_UNIQUE_OPTS => {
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
        OP_K2_UNIQUE_DO => {
            if let Lr::Mz(Z_MYALLY, i) = last {
                if (i as usize) < g.p[pl].n_allies as usize {
                    // Destroy(skipDestroy: true)。このプールの Blasmophet に破壊時の能力は無い
                    g.destroy_ally(p, i as usize);
                }
            }
            check_unique(g, p);
            Ret::Static(Lr::Num(0))
        }
        OP_K2_HUNGER_OPTS => {
            let n = g.p[pl].hand.len();
            g.n_opts = 0;
            for i in 0..n {
                push_opt(g, Z_MYHAND, i);
            }
            if n == 0 {
                return Ret::Static(Lr::Pass);
            }
            g.ctx = BLASMOPHET_THE_INSATIABLE_HUNGER as u16;
            prompt(g, PH_MAYCHOOSEMZ, BLASMOPHET_THE_INSATIABLE_HUNGER)
        }
        OP_K2_HUNGER_CHECK => {
            let i = f.p as usize;
            if i < g.p[pl].n_allies as usize && g.p[pl].allies[i].card == BLASMOPHET_THE_INSATIABLE_HUNGER && g.p[pl].bd_banished == 0 {
                g.destroy_ally(p, i);
            }
            Ret::Static(Lr::Num(0))
        }
        _ => {
            debug_assert!(false, "unknown K2 op {}", f.op);
            Ret::Static(last)
        }
    }
}
