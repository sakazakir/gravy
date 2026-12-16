//! v3: 自分のヒーロー Viserai, the Forsaken（IAR の Runeblade / Shadow）の土台。
//!
//! 土台（後の担当もここの関数を使う）:
//! - Runechant（トークンのオーラ）を作る: `play_runechant`（PlayAura、AuraAbilities.php:31-198 の Runechant の分）。
//!   CS_NumRunechantsCreated を数え、ヒーローが Viserai, the Forsaken なら誘発を積む（:168-173）。
//! - Runechant の誘発: 攻撃のカードを出す・武器で攻撃するとき（AuraPlayAbilities、AuraAbilities.php:1485-1573）に 1 枚ごと 1 つ。
//!   解決で 1 点の秘術ダメージ（相手のヒーローだけ）を与えて自分を壊す（ProcessTrigger、CardLogic.php:2211-2214）。
//! - 秘術ダメージ: `deal_arcane`（DealArcane の決定キューの経路、ARCWizard.php:197-260）→ OP_V_DEALARCANE（GameLogic.php:1744-1862）
//!   → Arcane Barrier の選択（CHOOSEARCANE、`barrier_choices` = ArcaneBarrierChoices、ARCWizard.php:813-887）→ 支払い
//!   （PAYRESOURCES、PayResourcesFromPool GameLogic.php:116-144。足りなければ手札をピッチする CHOOSEHANDCANCEL）
//!   → TAKEARCANE（GameLogic.php:1891-1924）→ 既存の DEALDAMAGE（DealDamageAsync: 防ぐ効果の選択と FINALIZEDAMAGE）。
//! - ヒーローの誘発（IARCards.php:359-384）: デッキの上を追放し、このターンに Runechant を 3 枚以上作っていれば Viserai, Usurper に変身
//!   （`become_hero`。CS_OriginalHero に元のヒーローを残す）。Usurper は終了フェイズに「玉座を捨てる」か聞く（YESNO、IARCards.php:402-454）。
//! - Reaping Blade（武器、CRUShared.php:14,36）: ライフ回復の禁止は `life_gain_prevented`（CoreLogic.php:1168、Game::gain_life から）。
//! - Grasp of the Arknight（腕、ARCShared.php:17,43,67、ARCRuneblade.php:9）。
//! - Gate to i'Arathael を作った・使った数（CS_IARGatesMadeorUsed）は Player.gates（作る所・使う所で数える）。
//!
//! Runechant の uid は持たない: 誘発は解決のときに「Runechant を 1 枚」壊す。Talishar は誘発の uid のオーラを壊す
//! （DestroyAuraUniqueID）が、どの Runechant も同じカードなので、壊した後のオーラの並びは同じ。違いが出るのは誘発の解決の前に
//! その Runechant が別の効果で場を離れたときだけ（推測: このプールの無作為対局では起きない。起きたら照合で分かる）。
//!
//! 根拠（Talishar、/tmp/Talishar のコミット b34ad12b）は各関数のコメントに書く。

use super::*;

// ---- 決定キューの操作（150-169: Viserai の土台。後の担当の番号は報告の提案を見よ）----
/// FINDINDICES ARCANETARGET,p → CHOOSEMULTIZONE（p = 対象の種類。1 = 相手のヒーローだけ）
pub const OP_V_ARC_TARGET: u8 = 150;
/// DEALARCANE（GameLogic.php:1744）: last = 対象。p = ダメージ
pub const OP_V_DEALARCANE: u8 = 151;
/// CHOOSEARCANE（防ぐ量を選ぶ。p = 選べる量のビット集合）
pub const OP_V_CHOOSEARCANE: u8 = 152;
/// PAYRESOURCES（p = 支払う量。P_LAST なら last が量）
pub const OP_V_PAYRES: u8 = 153;
/// MZOP GETCARDINDICES → CHOOSEHANDCANCEL（ピッチするカード。自動で決まるときは選ばない）。p = 残りの量
pub const OP_V_PITCHSEL: u8 = 154;
/// REMOVEMYHAND + ADDMYPITCH + PITCHABILITY（資源は得ない）
pub const OP_V_PITCHDO: u8 = 155;
/// SUBPITCHVALUE（p = 残りの量）
pub const OP_V_SUBPITCH: u8 = 156;
/// TAKEARCANE（p = ダメージ、last = 防いだ量）
pub const OP_V_TAKEARCANE: u8 = 157;
/// Await ArcaneHitEffect（ArcaneHitEffectAwait、DecisionQueue/AwaitEffects.php:599-605）: 与えたダメージ（FINALIZEDAMAGE の後の
/// $dqVars[0] = 防いだ後の量。last）が 1 以上なら CS_ArcaneDamageDealt に足す。このプールに秘術のヒット時の効果は無い。
/// v3 K3（担当 D）: Sigil of Suffering が読む（記録 d b/g4122: Fallen Herald で 0 になったら数えない）
pub const OP_V_ARCHIT: u8 = 159;
/// Await viserai_usurper（final）: SpecificLogic = 元のヒーローに戻る（IARCards.php:431-434）
pub const OP_V_FORSAKE: u8 = 158;

/// OP_V_PAYRES の p: 量は last（"<-"）
pub const P_LAST: u16 = 0xFFFF; // v3 担当 H: Permanent Interment の支払いが使う

/// CHOOSEARCANE（Arcane Barrier の量を選ぶ）。PH 22・23 は観測の one-hot（N_PHASES = 25）の空き
pub const PH_CHOOSEARCANE: u8 = 22;
/// CHOOSEHANDCANCEL（支払いのためにピッチするカード。PitchCard、DecisionQueueEffects.php:1479-1520）
pub const PH_CHOOSEHANDCANCEL: u8 = 23;

/// CHOOSEARCANE のボタン（A_BUTTON の引数）。量 a は BTN_ARC0 + a（a = 0..=3）。0..=3 は他の BTN_*
pub const BTN_ARC0: u8 = 4;
/// 選べる量の上限（A_BUTTON の 8 枠に収まる分）。このプールの Arcane Barrier の合計は最大 4（Dyadic Carapace 2 + 1 + 1）だが、
/// 4 が選択肢に出るのは 4 点以上の秘術ダメージのときだけで、このプールの秘術ダメージは Runechant の 1 点だけ
pub const MAX_ARC_CHOICE: u8 = 3;

#[inline]
pub fn is_mine(c: CardId) -> bool {
    family(c) == FAM_VISERAI
}

/// ターンの始め（ResetMainClassState、両者）に戻す class state。CS_OriginalHero は戻さない（ClassState.php:1054）。
pub fn reset_turn(p: &mut Player) {
    p.rc_created = 0;
    p.gates = 0;
    p.health_lost = 0;
    p.bd_attacks = 0;
    p.usurped = false;
    p.usurps = 0; // v3 担当 G: CS_UsurpedThisTurn
    viserai_k1::reset_turn(p); // v3 担当 B
    viserai_f::reset_turn(p); // v3 担当 F
    p.arc_dealt = 0;
}

// ======================= Runechant =======================
/// PlayAura("runechant", player, n)（AuraAbilities.php:31-198）。このプールで数を変える効果（Mordred Tide・Verdant Tide・Ripple Away・
/// Peaceful Sanctuary など）は無い。CS_NumRunechantsCreated を増やし、ヒーローが使える Viserai, the Forsaken なら誘発を積む（:168-173）。
pub fn play_runechant(g: &mut Game, p: u8, n: u8) {
    if n == 0 {
        return; // v4 担当 M: PlayAura は数 0 なら Mordred Tide を足す前に戻る（AuraAbilities.php:34。Sonata Fantasmia の X = 0）
    }
    let n = n + viserai_k1::runechant_bonus(g, p); // v3 担当 B: Mordred Tide（AuraAbilities.php:93）
    if n == 0 {
        return;
    }
    let pl = p as usize;
    for _ in 0..n {
        g.p[pl].auras.push(RUNECHANT);
    }
    g.p[pl].rc_created = g.p[pl].rc_created.saturating_add(n);
    g.p[pl].vk1.num_auras = g.p[pl].vk1.num_auras.saturating_add(n); // v3 担当 B: CS_NumAuras（AuraAbilities.php:164）
    let h = g.p[pl].chr[0];
    if h.status == 2 && h.card == VISERAI_THE_FORSAKEN {
        g.add_layer(Layer { kind: LK_TRIGGER, player: p, card: h.card, ..Default::default() });
    }
}

/// NumRunechants（ARCRuneblade.php:74-77）= SearchAurasForCard("runechant", p, false)（Search.php:1138-1153）: IsRunechant のオーラ
/// （AuraAbilities.php:1935-1940: トークンの Runechant と、IsRunechant が真のカード = このプールでは Runechant of Lust。v3 担当 N）。
#[inline]
pub fn num_runechants(g: &Game, p: u8) -> usize {
    g.p[p as usize].auras.as_slice().iter().filter(|&&c| viserai_n::is_runechant(c)).count()
}

/// トークンの Runechant だけの数（AuraPlayAbilities の case "runechant"、AuraAbilities.php:1527-1531 はカード ID で見る）。
#[inline]
pub fn num_runechant_tokens(g: &Game, p: u8) -> usize {
    g.p[p as usize].auras.count(RUNECHANT)
}

/// AuraPlayAbilities の Runechant（AuraAbilities.php:1527-1531、1554-1559）: 攻撃のカード（AA、場から以外）か、武器の AA の起動で、
/// 能力の種類が I でないとき、Runechant 1 枚ごとに誘発を積む。PlayCard の支払いの後（NetworkingLibraries.php:3156-3159。ブロック以外）。
pub fn card_play_triggers(g: &mut Game, card: CardId, from: u8) {
    let p = g.current;
    let n = num_runechant_tokens(g, p);
    if n == 0 {
        return;
    }
    let at = resolved_ability_type(g, card, from, 0);
    if at == AT_I {
        return;
    }
    let ok = (ci(card).ty == TY_ATTACK && from != F_PLAY) || (levia::is_weapon(card) && from == F_EQUIP && at == AT_AA);
    if !ok {
        return;
    }
    for _ in 0..n {
        g.add_layer(Layer { kind: LK_TRIGGER, player: p, card: RUNECHANT, ..Default::default() });
    }
}

// ======================= 秘術ダメージ =======================
/// DealArcane（ARCWizard.php:197-260）の決定キューに積む経路（$fromQueue = false）。対象の種類 1（相手のヒーローだけ）。
/// PASSPARAMETER・SETDQVAR・SETDQCONTEXT・ArcaneTargetsSelected は状態を変えないので積まない
/// （このプールに秘術のヒット時の効果は無い）。
pub fn deal_arcane(g: &mut Game, p: u8, dmg: u8) {
    if dmg == 0 {
        return;
    }
    g.add_dq(OP_V_ARC_TARGET, p, 1, false);
    g.add_dq(OP_V_DEALARCANE, p, dmg as u16, true);
    g.add_dq(OP_V_ARCHIT, p, 0, true);
}

/// Arcane Barrier の量（GeneratedArcaneBarrierAmount）。このプールの 3 枚。
#[inline]
pub fn barrier_amount(c: CardId) -> u8 {
    match c {
        DYADIC_CARAPACE => 2,
        SPOILED_SKULL | NULLRUNE_GLOVES => 1,
        _ => 0,
    }
}

/// ArcaneBarrierChoices（ARCWizard.php:813-887）: 選べる量のビット集合（ビット a = 量 a）。装備の Arcane Barrier（壊れていない:
/// status != 0）を数え、払える量（ArcaneBarrierPayableAmount: 浮いている資源 + 手札のピッチ値の合計）以下だけ残す。
pub fn barrier_choices(g: &Game, p: u8, max: u8) -> u16 {
    let me = &g.p[p as usize];
    let mut cnt = [0u8; 4];
    let mut total = 0u8;
    for e in &me.chr[..me.n_chr as usize] {
        if e.status == 0 {
            continue;
        }
        let a = barrier_amount(e.card);
        if a > 0 {
            cnt[a as usize] += 1;
            total += a;
        }
    }
    let mut ch: u16 = 1;
    if cnt[1] > 0 {
        ch |= 1 << 1;
    }
    if cnt[2] > 0 || (cnt[1] > 1 && max > 1 && total >= 2) {
        ch |= 1 << 2;
    }
    if cnt[3] > 0 || (max > 2 && total >= 3) {
        ch |= 1 << 3;
    }
    let mut i = 4;
    while i <= max && i <= 15 {
        if i <= total {
            ch |= 1 << i;
        }
        i += 1;
    }
    let mut payable = me.res as i32;
    for &c in me.hand.as_slice() {
        let pv = ci(c).pitch as i32;
        if pv > 0 {
            payable += pv;
        }
    }
    let mut out = 0u16;
    for a in 0..16 {
        if ch >> a & 1 != 0 && a as i32 <= payable {
            out |= 1 << a;
        }
    }
    debug_assert!(out >> (MAX_ARC_CHOICE + 1) == 0, "CHOOSEARCANE: 量 {} 以上の選択肢", MAX_ARC_CHOICE + 1);
    out
}

/// 手札のピッチできるカードの位置（PitchCard の $indices）。
fn pitch_indices(g: &Game, p: u8) -> (u32, i32, i32, usize) {
    let me = &g.p[p as usize];
    let mut mask = 0u32;
    let (mut total, mut minp, mut n) = (0i32, i32::MAX, 0usize);
    for (i, &c) in me.hand.as_slice().iter().enumerate() {
        let pv = ci(c).pitch as i32;
        if pv > 0 {
            mask |= 1 << i;
            total += pv;
            minp = minp.min(pv);
            n += 1;
        }
    }
    (mask, total, minp, n)
}

pub fn exec_op(g: &mut Game, f: Frame, last: Lr) -> Ret {
    let p = f.player;
    let pl = p as usize;
    match f.op {
        OP_V_ARC_TARGET => {
            // GetArcaneTargetIndices の種類 1: 相手のヒーロー（THEIRCHAR-0）だけ。1 つなので ProcessMacros が選ぶ
            g.n_opts = 0;
            push_opt(g, Z_THEIRHERO, 0);
            prompt(g, PH_CHOOSEMZ, 0)
        }
        OP_V_DEALARCANE => {
            let dmg = f.p as u8;
            let t = match last {
                Lr::Mz(Z_THEIRHERO, _) => 1 - p,
                _ => return Ret::Static(Lr::Pass), // "The arcane target is gone!"
            };
            // GameLogic.php:1840-1859 を前に積む（実行の順）: CHOOSEARCANE → ARCANECHOSEN → PAYRESOURCES → INCR … → TAKEARCANE。
            // Quell・Spellvoid・Shadow Resist（Viserai は Shadow なので CheckShadowResist）の選択はこのプールに対象が無く、聞かずに進む
            let ch = barrier_choices(g, t, dmg);
            g.prepend_dq(OP_V_TAKEARCANE, t, dmg as u16, false);
            g.prepend_dq(OP_V_PAYRES, t, P_LAST, true);
            g.prepend_dq(OP_V_CHOOSEARCANE, t, ch, true);
            Ret::Static(last)
        }
        OP_V_CHOOSEARCANE => {
            g.n_opts = 0;
            for a in 0..=MAX_ARC_CHOICE {
                if f.p >> a & 1 != 0 {
                    g.opts[g.n_opts as usize] = Opt::new(0, (BTN_ARC0 + a) as u16);
                    g.n_opts += 1;
                }
            }
            prompt(g, PH_CHOOSEARCANE, 0)
        }
        OP_V_PAYRES => {
            // PayResourcesFromPool（GameLogic.php:116-144）。戻り値は PAYRESOURCES の引数（最初の量）
            // CHOOSEARCANE の答えは A_BUTTON（BTN_ARC0 + 量）
            let num = |l: Lr| match l {
                Lr::Num(x) => x as i32,
                _ => 0,
            };
            let (amount, mut rem) = if f.p == P_LAST {
                let a = (num(last) - BTN_ARC0 as i32).max(0);
                (a, a)
            } else {
                (f.p as i32, num(last))
            };
            let me = &mut g.p[pl];
            if rem < 0 {
                me.res += (-rem) as i8;
            } else if me.res > 0 {
                let r = me.res as i32;
                me.res = (r - rem).max(0) as i8;
                rem -= r;
            }
            if rem > 0 {
                // 手札にピッチできるカードが無ければ Talishar は巻き戻す（行き止まり）。barrier_choices が払える量だけを出すので起きない
                g.prepend_dq(OP_V_PAYRES, p, amount as u16, true);
                g.prepend_dq(OP_V_SUBPITCH, p, rem as u16, true);
                g.prepend_dq(OP_V_PITCHDO, p, 0, true);
                g.prepend_dq(OP_V_PITCHSEL, p, rem as u16, true);
            }
            Ret::Static(Lr::Num(amount as i16))
        }
        OP_V_PITCHSEL => {
            // PitchCard（DecisionQueueEffects.php:1479-1503）: ピッチできるカードが 1 枚だけか、全部使わないと足りない（ピッチ値の
            // 合計から最小を引くと足りない）なら先頭を自動で選ぶ（AutoPitchForcedSetting の既定は 1。PitchOrderMatters はこのプールで偽）
            let rem = f.p as i32;
            let (mask, total, minp, n) = pitch_indices(g, p);
            if n == 1 || (n > 1 && rem > 0 && total >= rem && total - minp < rem) {
                return Ret::Static(Lr::Mz(Z_MYHAND, mask.trailing_zeros() as u16));
            }
            // 選択肢は MZOP GETCARDINDICES の "MYHAND:realPitch=1&…=2&…=3&…=4" の順（ピッチ値ごと、同じ値は手札の順。記録 core0 g6005 #128）
            g.n_opts = 0;
            for pv in 1..=4 {
                for i in 0..g.p[pl].hand.len() {
                    if mask >> i & 1 != 0 && ci(g.p[pl].hand.c[i]).pitch == pv {
                        push_opt(g, Z_MYHAND, i);
                    }
                }
            }
            prompt(g, PH_CHOOSEHANDCANCEL, 0)
        }
        OP_V_PITCHDO => {
            let Lr::Mz(Z_MYHAND, i) = last else { return Ret::Static(Lr::Pass) };
            let i = i as usize;
            if i >= g.p[pl].hand.len() {
                return Ret::Static(Lr::Pass);
            }
            let c = g.p[pl].hand.remove(i);
            g.kn_hand_public(p, c);
            g.p[pl].pitch.push(c);
            // PitchAbility（CoreLogic.php:4053 付近）: Riches・Eye of Ophidia の誘発
            if c == RICHES_OF_TROPAL_DHANI_YELLOW {
                g.add_layer(Layer { kind: LK_TRIGGER, player: p, card: c, ..Default::default() });
            }
            v11_k2::on_pitch(g, p, c);
            Ret::Static(Lr::Card(c))
        }
        OP_V_SUBPITCH => {
            let c = match last {
                Lr::Card(c) => c,
                _ => 0,
            };
            Ret::Static(Lr::Num(f.p as i16 - ci(c).pitch as i16))
        }
        OP_V_TAKEARCANE => {
            // TAKEARCANE（GameLogic.php:1891-1924）: 防いだ量（CS_PreventionCache = 選んだ Arcane Barrier の量）を引いて DealDamageAsync
            let prevented = match last {
                Lr::Num(x) => x,
                _ => 0,
            };
            // v3 担当 B: Swarming Gloomveil の効果を受けていれば防げない（GameLogic.php:1901）
            let prevented = if viserai_k1::arcane_unpreventable(g, p) { 0 } else { prevented };
            let dmg = (f.p as i16 - prevented).max(0);
            g.prepend_dq(OP_DEALDAMAGE, p, dmg as u16, false);
            Ret::Static(last)
        }
        OP_V_ARCHIT => {
            if let Lr::Num(d) = last {
                if d > 0 {
                    g.p[pl].arc_dealt = g.p[pl].arc_dealt.saturating_add(d.min(255) as u8);
                }
            }
            Ret::Static(last)
        }
        OP_V_FORSAKE => {
            // viserai_usurper::SpecificLogic → Character::Become(CS_OriginalHero)（Character.php:88-102: カードだけ替わる）
            let o = g.p[pl].orig_hero;
            if o != 0 {
                g.p[pl].chr[0].card = o;
            }
            Ret::Static(last)
        }
        _ => Ret::Static(last),
    }
}

// ======================= ヒーロー =======================
/// ヒーローの誘発（viserai_base::ProcessTrigger、IARCards.php:360-375）と Runechant の誘発（CardLogic.php:2211-2214）。
pub fn process_trigger(g: &mut Game, l: Layer) {
    let p = l.player;
    let pl = p as usize;
    match l.card {
        RUNECHANT => {
            // DealArcane(1, 1, "RUNECHANT", "runechant") を積んでから、すぐに Runechant を壊す（DestroyAuraUniqueID）
            deal_arcane(g, p, 1);
            if let Some(k) = g.p[pl].auras.find(RUNECHANT) {
                g.p[pl].auras.remove(k);
            }
        }
        VISERAI_THE_FORSAKEN => {
            banish_top_plain(g, p);
            if g.p[pl].rc_created >= 3 && g.p[pl].chr[0].card != VISERAI_USURPER {
                g.p[pl].orig_hero = l.card;
                become_hero(g, p, VISERAI_USURPER);
            }
        }
        _ => viserai_basic::process_trigger(g, l),
    }
}

/// Character::Become（Character.php:88-102）: ヒーローのカードだけを替える（状態・カウンターはそのまま）。CS_OriginalHero が "-" なら
/// 今のヒーローを残す。
pub fn become_hero(g: &mut Game, p: u8, card: CardId) {
    let pl = p as usize;
    if g.p[pl].orig_hero == 0 {
        g.p[pl].orig_hero = g.p[pl].chr[0].card;
    }
    g.p[pl].chr[0].card = card;
}

/// Deck::BanishTop（Classes/Deck.php:88-101。mod "-"、from "DECK"、banisher = 持ち主）。効果の元がヒーロー（種類 C）なので
/// BackAlleyTrigger は呼ばれない（CardSetters.php:119-123）。
fn banish_top_plain(g: &mut Game, p: u8) -> CardId {
    let pl = p as usize;
    if g.p[pl].deck.is_empty() {
        return 0;
    }
    let c = g.p[pl].deck.remove(0);
    g.kn_deck_removed(p, 0, c, false);
    let pow = levia::modified_power(g, c, p);
    g.banish_card(c, p, F_DECK, BM_NONE, p, pow);
    c
}

/// MainCharacterBeginEndPhaseTriggers（CharacterAbilities.php:265-310）の Usurper: 手番側は状態によらず、非手番側は使える
/// （status 2）ときだけ EndPhaseAbility。Gate を作った・使った（CS_IARGatesMadeorUsed ≥ 1）かつヒーローが使えるなら
/// 「玉座を捨てるか」（YesNo の Await: SETDQCONTEXT・YESNO・NOPASS、AwaitEffects.php:289-296）→ final の Await で元に戻る。
/// EndStep（NetworkingLibraries.php:2340-2364）でオーラ・Ally・効果より先。
pub fn end_step(g: &mut Game) {
    for p in [g.main, 1 - g.main] {
        let h = g.p[p as usize].chr[0];
        if h.card != VISERAI_USURPER || (p != g.main && h.status != 2) {
            continue;
        }
        if g.p[p as usize].gates >= 1 && h.status == 2 {
            g.add_dq(OP_C_YESNO, p, 0, false);
            g.add_dq(OP_C_NOPASS, p, 0, true);
            g.add_dq(OP_V_FORSAKE, p, 0, true);
            g.add_dq(OP_C_ELSE, p, 0, false);
        }
    }
}

/// viserai_usurper::PermanentGivesAttackGoAgain（IARCards.php:437-441）: このターン最初の Blood Debt の攻撃アクションは go again
/// （DoesAttackHaveGoAgain、CoreLogic.php:2536-2545: 手番側の使えるキャラクター）。
pub fn attack_go_again(g: &Game, a: ChainCard) -> bool {
    let h = g.p[g.main as usize].chr[0];
    h.card == VISERAI_USURPER && h.status == 2 && ci(a.card).blood_debt && ci(a.card).ty == TY_ATTACK && a.from != F_PLAY
        && g.p[g.main as usize].bd_attacks == 1
}

/// PlayCard の数（NetworkingLibraries.php:3100-3103）: Blood Debt の攻撃アクション（起動でない）と Gate の起動。
pub fn on_play_counted(g: &mut Game, card: CardId, from: u8) {
    let pl = g.current as usize;
    let info = ci(card);
    // !IsActivated（CardDictionary.php:3422-3427）: 場・装備からでなく、能力の種類を選ぶカードは攻撃を選んだとき（Fallen Herald の
    // Ability は数えない。記録 core1 g6111 #2）
    if info.blood_debt && info.ty == TY_ATTACK && from != F_EQUIP && from != F_PLAY && resolved_ability_type(g, card, from, 0) != AT_I {
        g.p[pl].bd_attacks = g.p[pl].bd_attacks.saturating_add(1);
    }
}

/// Reaping Blade（CoreLogic.php:1168）: どちらかのキャラクターに（壊れていない）Reaping Blade があり、得る側のライフが相手より多い。
pub fn life_gain_prevented(g: &Game, p: u8) -> bool {
    let has = |q: usize| g.p[q].chr[..g.p[q].n_chr as usize].iter().any(|e| e.card == REAPING_BLADE && e.status != 0);
    (has(0) || has(1)) && g.p[p as usize].life > g.p[1 - p as usize].life
}

// ======================= 装備・武器 =======================
pub fn equip_playable(g: &Game, p: u8, i: usize, phase: u8, main_ok: bool, strict: bool) -> bool {
    let _ = phase;
    let afford = |cost: i8| !strict || super::affordable(g, p, cost, 0);
    let e = g.p[p as usize].chr[i];
    if e.status != 2 {
        return false;
    }
    if let Some(r) = viserai_basic::equip_playable(g, p, i, phase) {
        return r;
    }
    match e.card {
        // 種類 AA の起動（1 ターンに 1 回は status）
        REAPING_BLADE => main_ok && afford(1),
        // 種類 A の起動。コストは 2 + Runechant の数
        GRASP_OF_THE_ARKNIGHT => main_ok && (g.is_resolution_step() || afford(equip_cost(g, p, e.card))),
        _ => false,
    }
}

/// 起動のコスト（AbilityCost）。
pub fn equip_cost(g: &Game, p: u8, c: CardId) -> i8 {
    match c {
        REAPING_BLADE => 1,
        GRASP_OF_THE_ARKNIGHT => 2 + num_runechants(g, p) as i8,
        _ => 0,
    }
}

/// 起動の go again（AbilityHasGoAgain、ARCShared.php:67）。
#[inline]
pub fn equip_go_again(c: CardId) -> bool {
    c == GRASP_OF_THE_ARKNIGHT
}

/// EquipPayAdditionalCosts の既定: 回数を 1 減らし、0 なら status 1。
pub fn pay_zone_costs_equip(g: &mut Game, _c: CardId, p: u8, i: usize) {
    if viserai_basic::pay_zone_costs_equip(g, _c, p, i) {
        return;
    }
    let e = &mut g.p[p as usize].chr[i];
    e.uses = e.uses.saturating_sub(1);
    if e.uses == 0 {
        e.status = 1;
    }
}

/// PlayAbility（この担当のカード・起動）。
pub fn play_ability(g: &mut Game, l: Layer) {
    let p = l.player;
    match (l.from, l.card) {
        (F_EQUIP, GRASP_OF_THE_ARKNIGHT) => play_runechant(g, p, 1),
        (F_EQUIP, _) => viserai_basic::play_ability_equip(g, l),
        _ => viserai_basic::play_ability(g, l),
    }
}
