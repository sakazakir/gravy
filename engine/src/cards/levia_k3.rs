//! v2（Levia）のカード（担当 K3: 装備・汎用・Gravy 側の対 Levia のカード）。
//! カード: Hooves of the Shadowbeast、Boneseer Skullcap、Scowling Flesh Bag、Vigorous Smashup、Battle Clearing Bellow、
//! Circlet of Eternal End、Quickdodge Flexors、Exorcism、Base of the Mountain、Violent Gusto。
//! 根拠（Talishar、/tmp/Talishar のコミット b34ad12b の ファイル:行）は各関数のコメントに書く。
//!
//! 番号の割り当て（K3）: 効果 E_ 43〜63、DQ の操作 OP_ 225〜245、フェイズ PH_ 34〜39、誘発 TR_ 70〜89、選択のゾーン Z_ 15。
#![allow(unused_imports)]

use super::*;

// ---- 今ターンの効果（E_*、K3 の範囲 43〜63）----
/// Battle Clearing Bellow「次の元のパワー 6 以上の攻撃 +6」（IARCards.php:2272-2291）。`uid` = 0 はまだ付いていない
/// （AppliestoUniqueID が -1）、1 は付いた（EffectNeedsAttaching: 付くまで働かず、リンクの終わりにも消えない）
pub const E_BCB: u8 = 43;
/// Exorcism「次の攻撃 +3、ヒーローに命中したら相手の追放を全部裏向きに」（IARCards.php:4815-4845）
pub const E_EXOR: u8 = 44;
/// Quickdodge Flexors「元の防御値 2」（HNTShared.php:683-685、CardLogic.php:4614。チェインが閉じると消える:
/// RemoveThisLinkEffects、CurrentEffectAbilities.php:661）
pub const E_FLEX: u8 = 45;

// ---- 決定キューの操作（OP_*、K3 の範囲 225〜245）----
/// CHARREADYORPASS（GameLogic.php:1579-1582。p = カード: その装備が使える状態でなければ PASS）
pub const OP_K3_CHARREADY: u8 = 225;
/// Hooves: DESTROYCHARACTER → GAINACTIONPOINTS 1（CardLogic.php:1938-1940）
pub const OP_K3_HOOVES_DO: u8 = 226;
/// Circlet: MULTIZONEINDICES THEIRBANISH → MAYCHOOSEMULTIZONE（IARCards.php:1522-1526）
pub const OP_K3_CIRCLET_OPTS: u8 = 227;
/// Circlet: 選んだ追放のカードを裏向きに（IARCards.php:1528-1537）
pub const OP_K3_CIRCLET_DO: u8 = 228;
/// Scowling Flesh Bag: PASSPARAMETER "MYCHAR-0,THEIRCHAR-0" → CHOOSEMULTIZONE（CombatChain.php:1067-1074）
pub const OP_K3_FLESH_OPTS: u8 = 229;
/// Scowling Flesh Bag: ADDTRIGGER（選んだヒーローを対象に誘発を積む。GameLogic.php:3413-）
pub const OP_K3_FLESH_TRIG: u8 = 230;
/// Base of the Mountain: MULTIZONEINDICES MYHAND:type=AA&MYHAND:type=A → MAYCHOOSEMULTIZONE（CardLogic.php:4017-4019）
pub const OP_K3_BOTM_OPTS: u8 = 231;
/// Base of the Mountain: MZBANISH "HAND,MOUNTAIN" → MZREMOVE（CardLogic.php:4020-4021。p = この誘発で追放した枚数の印）
pub const OP_K3_BOTM_BANISH: u8 = 232;
/// Base of the Mountain: SPECIFICCARD MOUNTAINBASE（DecisionQueueEffects.php:1252-1273）
pub const OP_K3_BOTM_ADD: u8 = 233;
/// Violent Gusto: MULTIZONEINDICES THEIRAURAS → MAYCHOOSEMULTIZONE（IARCards.php:5012-5013）
pub const OP_K3_GUSTO_OPTS: u8 = 234;
/// Violent Gusto: 選んだオーラを手札に戻し（トークンは消える）、名前を攻撃に付ける（IARCards.php:5017-5027）
pub const OP_K3_GUSTO_DO: u8 = 235;
/// Vigorous Smashup: DECKCARDS 0 → YESNO「公開したカードを下に送るか」（SUPCards.php:3180-3183。デッキが空なら PASS）
pub const OP_K3_SINK_ASK: u8 = 236;
/// Vigorous Smashup: FINDINDICES TOPDECK → MULTIREMOVEDECK → ADDBOTDECK（SUPCards.php:3186-3188）
pub const OP_K3_SINK_DO: u8 = 237;

// ---- 誘発の引数（TR_*、K3 の範囲 70〜89。Layer.ability）----
/// Exorcism の命中時の誘発（EFFECTHITEFFECT）
pub const TR_K3_EXOR_HIT: u8 = 70;
/// 威圧で追放したカードを手札に戻す誘発（層のカードは "INTIMIDATE"。Layer.card = 0、Layer.idx = 追放の添字。
/// NetworkingLibraries.php:2378-2390、WTRCards.php:3456-3470）
pub const TR_K3_INTIMIDATE: u8 = 71;
/// ORDERTRIGGERS の並べ替えの鍵（"INTIMIDATE"）と $EffectContext
/// Violent Gusto の攻撃時の誘発（ATTACKTRIGGER）と命中時の誘発（ONHITEFFECT）
pub const TR_K3_GUSTO_ATTACK: u8 = 72;
pub const TR_K3_GUSTO_HIT: u8 = 73;
pub const ORDER_KEY_INT: u8 = 0xFC;
pub const CTX_INTIMIDATE: u8 = 0xFC;

// ---- 選択のゾーン（Z_*、K3 は 15 の 1 つ）----
/// K3 の選択肢のゾーン。意味は聞いているカード（`Game.prompt_card`）で決まる: Circlet は相手の追放（THEIRBANISH-i、idx = 追放の添字）。
/// 行動番号は `Action::choose(Z_K3, カード)`（追放のカード・ヒーロー・オーラのカード ID は互いに重ならない）。
pub const Z_K3: u8 = 15;

// ---- リンクごとの状態（Game.cc_k3 のビット）----
/// 今の攻撃に付いた Exorcism の数（下位 2 ビット。層に当たる効果 = combatChain[10] のバフ: NetworkingLibraries.php:4971-4981）
pub const CC_EXOR_MASK: u8 = 0b11;

#[inline]
pub fn is_mine(c: u8) -> bool {
    matches!(
        c,
        HOOVES_OF_THE_SHADOWBEAST
            | BONESEER_SKULLCAP
            | SCOWLING_FLESH_BAG
            | VIGOROUS_SMASHUP_YELLOW
            | BATTLE_CLEARING_BELLOW_BLUE
            | CIRCLET_OF_ETERNAL_END
            | QUICKDODGE_FLEXORS
            | EXORCISM_RED
            | BASE_OF_THE_MOUNTAIN
            | VIOLENT_GUSTO_RED
    )
}

#[inline]
pub fn is_my_effect(id: u8) -> bool {
    (43..=63).contains(&id)
}

#[inline]
pub fn is_my_op(op: u8) -> bool {
    (225..=245).contains(&op)
}

pub fn effect_name(id: u8) -> &'static str {
    match id {
        E_BCB => "battle_clearing_bellow_blue",
        E_EXOR => "exorcism_red",
        E_FLEX => "quickdodge_flexors",
        _ => "?",
    }
}

pub fn effect_card(id: u8) -> u8 {
    match id {
        E_BCB => BATTLE_CLEARING_BELLOW_BLUE,
        E_EXOR => EXORCISM_RED,
        E_FLEX => QUICKDODGE_FLEXORS,
        _ => 0,
    }
}

/// CleanUpCombatEffects で消えるか。Battle Clearing Bellow は付いた後だけ（NetworkingLibraries.php:2286-2287: 付いていない
/// 効果は飛ばす。CurrentEffectAbilities.php:2086-2087: 付いていれば IsCombatEffectActive）。
pub fn combat_effect_active(g: &Game, e: Effect) -> bool {
    let _ = g;
    match e.id {
        E_BCB => e.uid != 0,
        _ => false,
    }
}

/// 照合用の Z_K3 のゾーン名（legal.php の LEGAL_MZ_ZONES）。
pub fn zone_name(g: &Game) -> &'static str {
    match g.prompt_card {
        CIRCLET_OF_ETERNAL_END => "theirbanish",
        SCOWLING_FLESH_BAG => "mychar",
        VIOLENT_GUSTO_RED => "theirauras",
        _ => "?",
    }
}

/// 照合用の Z_K3 の選択肢の MZ 文字列（Snapshot の options。添字は配列の要素数をかけた位置: BanishPieces 3）。
pub fn mz_string(g: &Game, o: Opt) -> String {
    match g.prompt_card {
        CIRCLET_OF_ETERNAL_END => format!("THEIRBANISH-{}", o.idx as usize * 3),
        SCOWLING_FLESH_BAG => "MYCHAR-0".to_string(),
        VIOLENT_GUSTO_RED => format!("THEIRAURAS-{}", o.idx as usize * 15), // AuraPieces
        _ => "?".to_string(),
    }
}

/// Z_K3 の選択肢が指すカード。
pub fn opt_card(g: &Game, o: Opt) -> u8 {
    let th = 1 - g.current as usize;
    match g.prompt_card {
        CIRCLET_OF_ETERNAL_END => g.p[th].banish.c[o.idx as usize] & 0x7f,
        SCOWLING_FLESH_BAG => g.p[1 - th].hero(),
        VIOLENT_GUSTO_RED => g.p[th].auras.c[o.idx as usize],
        _ => 0,
    }
}

// ======================= 追放を裏向きに =======================
/// 追放の i 枚目を裏向き（mod "DOWN"）にする。「このターンにプレイしてよい」の印（mod "TT"）は mod ごと置き換わるので消える。
/// keep_int: 威圧（mod "INT"）のカードはそのまま（Exorcism は isFaceDownMod のカードを触らない: IARCards.php:4836-4838。
/// Circlet は SetModifier で必ず "DOWN" にする: IARCards.php:1535）。
fn banish_turn_down(g: &mut Game, player: u8, i: usize, keep_int: bool) {
    let p = &mut g.p[player as usize];
    if i >= p.banish.len() {
        return;
    }
    let bit = if i < 128 { 1u128 << i } else { 0 };
    if keep_int && p.banish.c[i] & FACE_DOWN != 0 {
        return;
    }
    p.banish.c[i] |= FACE_DOWN;
    p.ban_tt &= !bit;
    p.ban_int &= !bit;
}

// ======================= Battle Clearing Bellow =======================
/// LayerStepBasePower（CombatChain.php:2054-2067）: 層のステップなら一番下の層のカードの元のパワー。一番下が RESOLUTIONSTEP の
/// とき（解決ステップで次の攻撃を出した）は、そのカードでなく RESOLUTIONSTEP を PowerValue に渡すので 0 になる
/// （IsLayerStep は 1 つ上を見るが、こちらは見ない）。
fn layer_step_base_power(g: &Game) -> i16 {
    if !is_layer_step(g) {
        return 0;
    }
    let ls = g.layers();
    let l = ls[ls.len() - 1];
    if l.kind != LK_CARD {
        return 0;
    }
    levia::chain_base_power(g, ChainCard { card: l.card, player: l.player, from: l.from, ..Default::default() })
}

/// AssignEffectToCard（CardSetters.php:661-679。PlayCard の支払いの後、NetworkingLibraries.php:2936）: プレイヤーが何かを
/// プレイするたびに、まだ付いていない自分の Battle Clearing Bellow の効果を「層のステップで一番下の層の元のパワーが 6 以上」か
/// 「今のリンクの攻撃の元のパワーが 6 以上」なら付ける（IARCards.php:2277-2283。プレイしたカード自身は見ない）。
pub fn assign_effects(g: &mut Game, _card: u8, _from: u8) {
    if g.n_eff == 0 {
        return;
    }
    let p = g.current;
    if !g.eff[..g.n_eff as usize].iter().any(|e| e.id == E_BCB && e.player == p && e.uid == 0) {
        return;
    }
    let ok = if g.n_chain > 0 { levia::chain_base_power(g, g.chain[0]) >= 6 } else { layer_step_base_power(g) >= 6 };
    if !ok {
        return;
    }
    for k in 0..g.n_eff as usize {
        let e = &mut g.eff[k];
        if e.id == E_BCB && e.player == p && e.uid == 0 {
            e.uid = 1;
            // 今のリンクの攻撃があれば、手番の効果はすぐそのパワーに入る（CoreLogic.php:49-63 は付いた先を見ない）
            if g.n_chain > 0 && p == g.main {
                g.eff[k].active = true;
                g.chain[0].pow_mod += 6;
            }
        }
    }
}

// ======================= 攻撃 =======================
/// 攻撃が始まったとき（mod.rs on_attack の末尾から）。
pub fn on_attack(g: &mut Game, _card: u8, _from: u8) {
    let m = g.main;
    let mut k = g.n_eff as usize;
    while k > 0 {
        k -= 1;
        let e = g.eff[k];
        if e.player != m || e.active {
            continue;
        }
        match e.id {
            // 付いている Battle Clearing Bellow: +6（IARCards.php:2289-2291）。リンクの終わりに消える
            E_BCB if e.uid != 0 => {
                g.eff[k].active = true;
                g.chain[0].pow_mod += 6;
            }
            // Exorcism は層に当たる効果（IsLayerContinuousBuff、IARCards.php:4842-4844）: 攻撃がチェインに乗るときに効果から
            // 取り除かれ、攻撃のバフになる（NetworkingLibraries.php:4971-4981）。+3（IARCards.php:4820-4822）
            E_EXOR => {
                g.remove_effect_at(k);
                if g.cc_k3 & CC_EXOR_MASK < CC_EXOR_MASK {
                    g.cc_k3 += 1;
                }
                g.chain[0].pow_mod += 3;
            }
            _ => {}
        }
    }
}

/// ヒット時の誘発のうち、攻撃のカード自身の分（AddOnHitTrigger、NetworkingLibraries.php:2028-2037。効果の誘発より先）。
/// Violent Gusto は名前を付けていて、ヒーローに当たったときだけ（IARCards.php:5029-5032）。
pub fn attack_hit_triggers(g: &mut Game, hero: bool) {
    if hero && g.n_chain > 0 && g.chain[0].card == VIOLENT_GUSTO_RED && g.chain[0].from != F_PLAY && g.cc_k3_name != 0 {
        g.add_layer(Layer { kind: LK_TRIGGER, player: g.main, card: VIOLENT_GUSTO_RED, ability: TR_K3_GUSTO_HIT, ..Default::default() });
    }
}

/// オーラを「手札に戻す」（AuraCard::Bounce、Classes/Auras.php:183-191）: トークンは消え、カードは持ち主の手札へ。
fn bounce_aura(g: &mut Game, player: u8, i: usize) {
    let pl = player as usize;
    if i >= g.p[pl].auras.len() {
        return;
    }
    let c = g.p[pl].auras.remove(i);
    if ci(c).ty != TY_TOKEN {
        g.p[pl].hand.push(c);
        g.kn_hand_add(player, c);
    }
}

// ======================= Clash（Vigorous Smashup） =======================
/// clash で公開したデッキの上のカードのパワー（ClashLogic、Keywords.php:100-117）。None は「パワーを持たない」（デッキが空で
/// 公開できない、または攻撃アクションでなくパワー 0）。
fn clash_power(g: &mut Game, p: u8) -> Option<i16> {
    let pl = p as usize;
    if g.p[pl].deck.is_empty() {
        return None;
    }
    g.kn_reveal_top(p, 1);
    let c = g.p[pl].deck.c[0];
    let pow = levia::modified_power(g, c, p);
    if ci(c).ty != TY_ATTACK && pow == 0 {
        None
    } else {
        Some(pow)
    }
}

/// Clash（Keywords.php:93-172）: 両者がデッキの上を公開し、パワーの大きい方（片方だけパワーを持てばその方）が勝つ。
/// 同じ・両方持たないなら勝者なし。戻り値は勝者。
fn clash(g: &mut Game) -> Option<u8> {
    let a = clash_power(g, 0);
    let b = clash_power(g, 1);
    match (a, b) {
        (Some(x), Some(y)) if x > y => Some(0),
        (Some(x), Some(y)) if y > x => Some(1),
        (Some(_), None) => Some(0),
        (None, Some(_)) => Some(1),
        _ => None,
    }
}

/// ターンの始め（AuraStartTurnAbilities、AuraAbilities.php:654-,795-800）: 新しい手番の Vigor を後ろから壊し、1 つにつき {r} を 1 得る。
pub fn start_turn(g: &mut Game) {
    let m = g.main as usize;
    if g.p[m].auras.is_empty() {
        return;
    }
    let mut i = g.p[m].auras.len();
    while i > 0 {
        i -= 1;
        if g.p[m].auras.c[i] == VIGOR {
            g.p[m].auras.remove(i);
            g.p[m].res += 1;
        }
    }
}

/// ヒット時の誘発のうち、攻撃のバフ（combatChain[10]）の分（NetworkingLibraries.php:2071-2076。効果・装備の誘発の後）。
/// Exorcism はヒーローに当たったときだけ（HeroHitTrigger、IARCards.php:4828-4830）。
pub fn buff_hit_triggers(g: &mut Game, hero: bool) {
    if !hero {
        return;
    }
    let m = g.main;
    for _ in 0..(g.cc_k3 & CC_EXOR_MASK) {
        g.add_layer(Layer { kind: LK_TRIGGER, player: m, card: EXORCISM_RED, ability: TR_K3_EXOR_HIT, ..Default::default() });
    }
}

// ======================= 追放（Hooves of the Shadowbeast） =======================
/// 6 以上のパワーのカードが追放領域に置かれたとき（CardSetters.php:148-151）: 持ち主が手番で、Hooves が使える状態（status 2。
/// ジェムは既定で入: CardDictionary.php:3812）で、層に Hooves の誘発がまだ無ければ誘発を積む。
pub fn on_banish6(g: &mut Game, _card: u8, player: u8) {
    if player != g.main {
        return;
    }
    let Some(k) = g.p[player as usize].chr_slot(HOOVES_OF_THE_SHADOWBEAST) else { return };
    if g.p[player as usize].chr[k].status != 2 {
        return;
    }
    if g.layers().iter().any(|l| l.card == HOOVES_OF_THE_SHADOWBEAST && matches!(l.kind, LK_TRIGGER | LK_PRETRIGGER)) {
        return;
    }
    g.add_layer(Layer { kind: LK_TRIGGER, player, card: HOOVES_OF_THE_SHADOWBEAST, ..Default::default() });
}

// ======================= 解決 =======================
/// PlayAbility（手札・アーセナルから）。
pub fn play_ability(g: &mut Game, l: Layer) {
    let p = l.player;
    if l.from == F_EQUIP {
        // HNTShared.php:653-688: チェインに乗っていれば、効果（このリンクの間、元の防御値 2）と破壊予定の印
        if l.card == QUICKDODGE_FLEXORS && g.chain[..g.n_chain as usize].iter().any(|c| c.card == QUICKDODGE_FLEXORS) {
            if let Some(k) = g.p[p as usize].chr_slot(QUICKDODGE_FLEXORS) {
                if !g.has_effect(E_FLEX, p) {
                    g.add_effect(E_FLEX, p, 0);
                    g.p[p as usize].k3_flags |= PF_FLEX_DESTROY;
                }
                g.p[p as usize].chr[k].on_chain = true;
                // 前のリンクに残っている Flexors は「もうチェインに無い」にする（HNTShared.php:663-672）
                for c in g.past[..g.n_past as usize].iter_mut() {
                    if c.card == QUICKDODGE_FLEXORS && c.player == p && c.from == F_EQUIP {
                        c.still_on_chain = false;
                    }
                }
            }
        }
        return;
    }
    if l.from == F_PLAY {
        return;
    }
    match l.card {
        // IARCards.php:2272-2275
        BATTLE_CLEARING_BELLOW_BLUE => g.add_effect(E_BCB, p, 0),
        // IARCards.php:4815-4818
        EXORCISM_RED => g.add_effect(E_EXOR, p, 0),
        // IARCards.php:5003-5007: 攻撃対象がヒーローなら攻撃時の誘発
        VIOLENT_GUSTO_RED => {
            if g.is_hero_attack_target() {
                g.add_layer(Layer { kind: LK_TRIGGER, player: p, card: VIOLENT_GUSTO_RED, ability: TR_K3_GUSTO_ATTACK, ..Default::default() });
            }
        }
        _ => {}
    }
}

/// OnBlockResolveEffects: Boneseer Skullcap（IARCards.php:5202-5204）・Circlet of Eternal End（IARCards.php:1518-1520）は誘発を層に積む。
pub fn on_block_resolve(g: &mut Game, card: u8, player: u8, _i: usize) {
    match card {
        // Base of the Mountain も誘発（CombatChain.php:1053-1060）
        // Vigorous Smashup も誘発（SUPCards.php:3168-3170）
        BONESEER_SKULLCAP | CIRCLET_OF_ETERNAL_END | BASE_OF_THE_MOUNTAIN | VIGOROUS_SMASHUP_YELLOW => {
            g.add_layer(Layer { kind: LK_TRIGGER, player, card, ..Default::default() });
        }
        // CombatChain.php:1067-1074: 威圧するヒーローを選んでから誘発を積む（決定キュー。どれも「前が PASS なら飛ばす」）
        SCOWLING_FLESH_BAG => {
            g.add_dq(OP_K3_FLESH_OPTS, player, 0, true);
            g.add_dq(OP_K3_FLESH_TRIG, player, 0, true);
        }
        // CombatChain.php:1124-1130: 防御したら「破壊予定」の印（piece 7。ターンの終わりに破壊）
        QUICKDODGE_FLEXORS => g.p[player as usize].k3_flags |= PF_FLEX_DESTROY,
        _ => {}
    }
}

// ======================= 威圧（Intimidate） =======================
/// INTIMIDATE（GameLogic.php:3269-3282）: 対象の手札から無作為に 1 枚を裏向き（mod "INT"）で追放する。手札が無ければ何もしない。
/// 目は名前で並べた手札の添字で、同じカードは手札の最初の位置（RandomHandIndex）。`rig.hand` があればそのカード。
pub fn intimidate(g: &mut Game, target: u8) {
    let tl = target as usize;
    let n = g.p[tl].hand.len();
    if n == 0 {
        return;
    }
    let mut idx = usize::MAX;
    while g.rig.n_hand > 0 && idx == usize::MAX {
        let want = g.rig.hand[0];
        g.rig.hand.copy_within(1.., 0);
        g.rig.n_hand -= 1;
        if let Some(i) = g.p[tl].hand.find(want) {
            idx = i;
        }
    }
    if idx == usize::MAX {
        let r = if n > 1 { g.rng.below(n) } else { 0 };
        let c = g.p[tl].hand.c[r];
        idx = g.p[tl].hand.find(c).unwrap_or(r);
    }
    let c = g.p[tl].hand.remove(idx);
    // 相手はどのカードが手札を離れたか分からない（裏向き）
    g.kn_hand_private_left(target);
    g.banish_card(c, target, F_HAND, BM_INT, target, 0);
}

/// UndoIntimidate（NetworkingLibraries.php:2378-2390。EndStep で Blood Debt などの後、プレイヤー 1 → 2 の順）:
/// 威圧で追放したカードごとに、追放の後ろから誘発を積む。
pub fn begin_end_phase_triggers(g: &mut Game) {
    for p in 0..2u8 {
        let pl = p as usize;
        if g.p[pl].ban_int == 0 {
            continue;
        }
        let mut i = g.p[pl].banish.len();
        while i > 0 {
            i -= 1;
            if i < 128 && g.p[pl].ban_int >> i & 1 != 0 {
                g.add_layer(Layer { kind: LK_TRIGGER, player: p, card: 0, idx: i as u8, ability: TR_K3_INTIMIDATE, ..Default::default() });
            }
        }
    }
}

/// K3 の「カードでない」誘発（Layer.card = 0）か。
#[inline]
pub fn is_cardless_trigger(l: &Layer) -> bool {
    l.card == 0 && l.ability == TR_K3_INTIMIDATE
}

/// "INTIMIDATE" の解決（WTRCards.php:3462-3469）: その追放のカードを持ち主の手札に戻す。
fn process_intimidate(g: &mut Game, l: Layer) {
    g.ctx = CTX_INTIMIDATE;
    let p = l.player;
    let pl = p as usize;
    let mut i = l.idx as usize;
    let is_int = |g: &Game, i: usize| i < g.p[pl].banish.len() && i < 128 && g.p[pl].ban_int >> i & 1 != 0;
    if !is_int(g, i) {
        // 層を積んだ後に追放が動いた: 最初の威圧のカード（推測: Talishar は固有 ID で探す）
        match (0..g.p[pl].banish.len()).find(|&k| is_int(g, k)) {
            Some(k) => i = k,
            None => return,
        }
    }
    let c = g.banish_remove(p, i);
    g.p[pl].hand.push(c);
    // 残りの誘発の添字を詰める
    for k in 0..g.n_layers as usize {
        let x = &mut g.layers[k];
        if x.card == 0 && x.ability == TR_K3_INTIMIDATE && x.player == p && x.idx as usize > i {
            x.idx -= 1;
        }
    }
}

// ======================= 装備の起動（Quickdodge Flexors） =======================
/// Player.k3_flags: Quickdodge Flexors がこのターンに防御した（破壊予定の印、Talishar の piece 7）
pub const PF_FLEX_DESTROY: u8 = 1;

/// IsPlayable（CHAR）: 能力の種類 DR（HNTShared.php:28）。防御リアクションの窓で、攻撃対象がヒーロー
/// （IsPlayRestricted、CardDictionary.php:3149-3151）、{r} を払える（HNTShared.php:53）。B でブロックに出してチェインに乗って
/// いても起動できる（記録 /tmp/k3/r2/g32003 #19。そのときは防御値が 2 になるだけ）。
pub fn equip_playable(g: &Game, p: u8, i: usize, phase: u8, _main_ok: bool, strict: bool) -> bool {
    let e = g.p[p as usize].chr[i];
    match e.card {
        QUICKDODGE_FLEXORS => {
            p == g.def() && g.is_hero_attack_target() && dr_window(g, phase) && (!strict || super::affordable(g, p, 1, 0))
        }
        _ => false,
    }
}

/// 起動がインスタント扱い（AP を使わない・解決ステップで止めない）の装備。Flexors の種類は DR。
#[inline]
pub fn equip_is_instant(card: u8) -> bool {
    card == QUICKDODGE_FLEXORS
}

/// 起動するとチェインに防御として乗る装備（GoesOnCombatChain、CardDictionary.php:3369-3377, 3397-3398）。
#[inline]
pub fn equip_goes_on_chain(g: &Game, card: u8) -> bool {
    card == QUICKDODGE_FLEXORS && g.n_chain > 0 && !g.chain[1..g.n_chain as usize].iter().any(|c| c.card == QUICKDODGE_FLEXORS && c.from == F_EQUIP)
}

#[inline]
pub fn equip_cost(card: u8) -> Option<i8> {
    match card {
        QUICKDODGE_FLEXORS => Some(1),
        _ => None,
    }
}

/// EquipPayAdditionalCosts: Flexors は回数の制限が無い（CharacterNumUsesPerTurn、CardDictionary.php:3782）ので状態は変わらない
/// （記録 /tmp/k3/r2/g32002 #8-9: 層に乗っている間にもう 1 回起動できる）。
pub fn pay_zone_costs_equip(_g: &mut Game, _c: u8, _p: u8, _i: usize) {}

/// 防御の元の値の上書き（BlockValue / ModifiedBlockValue）。
/// Base of the Mountain: 今のリンクで防御しているアクションカード（A・AA）の枚数（CardDictionary.php:897-905）。
/// Quickdodge Flexors: 効果がある間 2（CardLogic.php:4614）。
#[inline]
pub fn base_block(g: &Game, c: ChainCard) -> Option<i16> {
    match c.card {
        BASE_OF_THE_MOUNTAIN => {
            let d = g.def();
            Some(g.chain[..g.n_chain as usize].iter().filter(|x| x.player == d && matches!(ci(x.card).ty, TY_ACTION | TY_ATTACK)).count() as i16)
        }
        QUICKDODGE_FLEXORS if c.from == F_EQUIP => Some(if g.has_effect(E_FLEX, c.player) { 2 } else { 0 }),
        _ => None,
    }
}

/// チェインが閉じたとき（ResetCombatChainState の RemoveThisLinkEffects、Constants.php:647）: Flexors の効果を消す。
/// リンクの終わりでは消えない（記録 /tmp/k3/r2/g32000 #105-107: 「The chain link was resolved.」の後も残り、チェインが閉じて消える）。
pub fn combat_chain_closed(g: &mut Game) {
    let mut k = g.n_eff as usize;
    while k > 0 {
        k -= 1;
        if g.eff[k].id == E_FLEX {
            g.remove_effect_at(k);
        }
    }
}

/// ターンの終わり（FinalizeTurn、NetworkingLibraries.php:2510-2526）: 破壊予定の印がある装備を破壊する。
pub fn end_turn(g: &mut Game) {
    for p in 0..2u8 {
        let pl = p as usize;
        if g.p[pl].k3_flags & PF_FLEX_DESTROY != 0 {
            g.p[pl].k3_flags &= !PF_FLEX_DESTROY;
            if let Some(k) = g.p[pl].chr_slot(QUICKDODGE_FLEXORS) {
                if g.p[pl].chr[k].status != 0 {
                    g.destroy_character(p, k);
                }
            }
        }
    }
}

/// ProcessTrigger（誘発の層の解決）。
pub fn process_trigger(g: &mut Game, l: Layer) {
    let p = l.player;
    let pl = p as usize;
    if is_cardless_trigger(&l) {
        return process_intimidate(g, l);
    }
    match (l.card, l.ability) {
        // CardLogic.php:3060-3064: Intimidate(対象)。Layer.idx = 対象のプレイヤー
        (SCOWLING_FLESH_BAG, _) => intimidate(g, l.idx & 1),
        // CardLogic.php:4010-4027: 手札のアクションカードの枚数だけ「1 枚追放してよい」を繰り返し、最後に追放したカードを防御に足す。
        // 手札に 1 枚も無ければ何もしない
        (BASE_OF_THE_MOUNTAIN, _) => {
            let n = g.p[pl].hand.as_slice().iter().filter(|&&c| matches!(ci(c).ty, TY_ACTION | TY_ATTACK)).count();
            if n > 0 {
                for _ in 0..n {
                    g.add_dq(OP_K3_BOTM_OPTS, p, 0, true);
                    g.add_dq(OP_K3_BOTM_BANISH, p, 0, true);
                }
                g.add_dq(OP_K3_BOTM_ADD, p, 0, true);
                g.add_dq(OP_C_ELSE, p, 0, false);
                g.add_dq(OP_K3_BOTM_ADD, p, 0, true);
            }
        }
        // IARCards.php:5009-5015: 相手のオーラを 1 つ選んでよい
        (VIOLENT_GUSTO_RED, TR_K3_GUSTO_ATTACK) => {
            g.add_dq(OP_K3_GUSTO_OPTS, p, 0, false);
            g.add_dq(OP_K3_GUSTO_DO, p, 0, true);
        }
        // IARCards.php:5045-5055: 付けた名前の相手のオーラを全部手札に戻す（後ろから）
        (VIOLENT_GUSTO_RED, TR_K3_GUSTO_HIT) => {
            let d = g.def();
            let name = g.cc_k3_name;
            if name != 0 {
                let mut i = g.p[d as usize].auras.len();
                while i > 0 {
                    i -= 1;
                    if ci(g.p[d as usize].auras.c[i]).name == ci(name).name {
                        bounce_aura(g, d, i);
                    }
                }
            }
        }
        // SUPCards.php:3172-3191: clash（すぐ行う）→ 勝者に Vigor（WONCLASH、Keywords.php:174-197、SUPCards.php:3193-3195）→
        // 自分の公開したカードをデッキの下に送ってよい
        (VIGOROUS_SMASHUP_YELLOW, _) => {
            if let Some(w) = clash(g) {
                g.p[w as usize].auras.push(VIGOR);
            }
            g.add_dq(OP_K3_SINK_ASK, p, 0, true);
            g.add_dq(OP_C_NOPASS, p, 0, true);
            g.add_dq(OP_K3_SINK_DO, p, 0, true);
        }
        // IARCards.php:5206-5212: デッキの上を公開し、パワーが 6 未満ならデッキの下へ（空なら何もしない）
        (BONESEER_SKULLCAP, _) => {
            if g.p[pl].deck.is_empty() {
                return;
            }
            g.kn_reveal_top(p, 1);
            let c = g.p[pl].deck.c[0];
            if levia::modified_power(g, c, p) < 6 {
                g.p[pl].deck.remove(0);
                g.kn_deck_removed(p, 0, c, false);
                g.p[pl].deck.push(c);
                g.kn_put_bottom(p);
            }
        }
        // IARCards.php:1522-1526
        (CIRCLET_OF_ETERNAL_END, _) => {
            g.add_dq(OP_K3_CIRCLET_OPTS, p, 0, false);
            g.add_dq(OP_K3_CIRCLET_DO, p, 0, true);
        }
        // CardLogic.php:2372-2375 → QueueDestroyCharacterForActionPoint（1932-1941）
        (HOOVES_OF_THE_SHADOWBEAST, _) => {
            g.add_dq(OP_K3_CHARREADY, p, HOOVES_OF_THE_SHADOWBEAST as u16, false);
            g.add_dq(OP_C_YESNO, p, 0, true);
            g.add_dq(OP_C_NOPASS, p, 0, true);
            g.add_dq(OP_K3_HOOVES_DO, p, 0, true);
        }
        // IARCards.php:4832-4840: 相手（効果の持ち主でない側）の追放の表向きのカードを全部裏向きに
        (EXORCISM_RED, TR_K3_EXOR_HIT) => {
            let d = 1 - p;
            for i in 0..g.p[d as usize].banish.len() {
                banish_turn_down(g, d, i, true);
            }
        }
        _ => {}
    }
}

// ======================= 決定キューの操作 =======================
pub fn exec_op(g: &mut Game, f: Frame, last: Lr) -> Ret {
    let p = f.player;
    let pl = p as usize;
    let o = 1 - p;
    match f.op {
        OP_K3_CHARREADY => match g.p[pl].chr_slot(f.p as u8) {
            Some(k) if g.p[pl].chr[k].status == 2 => Ret::Static(Lr::Num(1)),
            _ => Ret::Static(Lr::Pass),
        },
        OP_K3_HOOVES_DO => {
            if let Some(k) = g.p[pl].chr_slot(HOOVES_OF_THE_SHADOWBEAST) {
                g.destroy_character(p, k);
            }
            // GainActionPoints（CoreLogic.php:3017-3022）: 手番のプレイヤーだけ
            if p == g.main {
                g.ap += 1;
            }
            Ret::Static(last)
        }
        OP_K3_CIRCLET_OPTS => {
            // MultiZoneIndices "THEIRBANISH": 表向きのカードだけ（SearchMultizone は追放の isFaceDownMod（DOWN・INT など）を飛ばす:
            // Search.php:215。統合の記録 /tmp/integ/rec/levia_all_a_vs_gravy_k3_mountain/g80507 #100 で確認）。無ければ PASS で後が飛ぶ
            let ob = g.p[o as usize].banish;
            let int = g.p[o as usize].ban_int;
            g.n_opts = 0;
            for i in 0..ob.len() {
                if ob.c[i] & FACE_DOWN == 0 && !(i < 128 && int >> i & 1 != 0) {
                    push_opt(g, Z_K3, i);
                }
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            prompt(g, PH_MAYCHOOSEMZ, CIRCLET_OF_ETERNAL_END)
        }
        OP_K3_FLESH_OPTS => {
            // 自動対象の設定（ShouldAutotargetOpponent、PlayerSettings.php:589-594）が入なので相手だけ（CombatChain.php:1068-1069）。
            // 選択肢 1 つの CHOOSEMULTIZONE は自動で選ばれる（記録 /tmp/k3/r2/g32001 #7: 聞かれない）。
            // 設定が切なら自分（MYCHAR-0 = Z_K3）も選べる: そのときは push_opt(g, Z_K3, 0) を先に足す
            g.n_opts = 0;
            push_opt(g, Z_THEIRHERO, 0);
            prompt(g, PH_CHOOSEMZ, SCOWLING_FLESH_BAG)
        }
        OP_K3_FLESH_TRIG => {
            // 対象が THEIR なら手番（CardLogic.php:3062）、MY なら自分
            let t = match last {
                Lr::Mz(Z_K3, _) => p,
                Lr::Mz(_, _) => g.main,
                _ => return Ret::Static(Lr::Pass),
            };
            g.add_layer(Layer { kind: LK_TRIGGER, player: p, card: SCOWLING_FLESH_BAG, idx: t, ..Default::default() });
            Ret::Static(last)
        }
        OP_K3_BOTM_OPTS => {
            // SearchMultizone "MYHAND:type=AA&MYHAND:type=A": AA の添字、続けて A の添字。無ければ PASS
            let h = g.p[pl].hand;
            g.n_opts = 0;
            for ty in [TY_ATTACK, TY_ACTION] {
                for i in 0..h.len() {
                    if ci(h.c[i]).ty == ty {
                        push_opt(g, Z_MYHAND, i);
                    }
                }
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            prompt(g, PH_MAYCHOOSEMZ, BASE_OF_THE_MOUNTAIN)
        }
        OP_K3_BOTM_BANISH => {
            let Lr::Mz(Z_MYHAND, i) = last else { return Ret::Static(Lr::Pass) };
            let i = i as usize;
            if i >= g.p[pl].hand.len() {
                return Ret::Static(Lr::Pass);
            }
            // BanishCardForPlayer(…, "HAND", "MOUNTAIN")（表向き。6 以上のパワーの数え上げも走る）→ 手札から取り除く
            let c = g.p[pl].hand.remove(i);
            g.kn_hand_public(p, c);
            let pow = levia::modified_power(g, c, p);
            g.banish_card(c, p, F_HAND, BM_NONE, p, pow);
            g.p[pl].k3_mountain = g.p[pl].k3_mountain.saturating_add(1);
            Ret::Static(last)
        }
        OP_K3_BOTM_ADD => {
            // mod "MOUNTAIN" のカードを追放の並び順に防御として足し（OnBlockResolveEffects も）、足したものを追放から取り除く。
            // 推測: CanBlock（BANISH から）はこのプールでは常に真
            // （この誘発で追放したカードは追放の末尾の k3_mountain 枚: 聞いている間に他の追放は起きない）
            let m = (g.p[pl].k3_mountain as usize).min(g.p[pl].banish.len());
            g.p[pl].k3_mountain = 0;
            let i = g.p[pl].banish.len() - m;
            for _ in 0..m {
                let c = g.banish_remove(p, i);
                let n = g.n_chain as usize;
                if n < MAX_CHAIN {
                    g.chain[n] = ChainCard { card: c, player: p, from: F_HAND, idx: 0, pow_mod: 0, def_mod: 0, still_on_chain: true, link: g.links };
                    g.n_chain += 1;
                    super::on_block_resolve(g, c, p, n);
                }
            }
            Ret::Static(Lr::Num(1))
        }
        OP_K3_GUSTO_OPTS => {
            let n = g.p[o as usize].auras.len();
            if n == 0 {
                return Ret::Static(Lr::Pass);
            }
            g.n_opts = 0;
            for i in 0..n {
                push_opt(g, Z_K3, i);
            }
            prompt(g, PH_MAYCHOOSEMZ, VIOLENT_GUSTO_RED)
        }
        OP_K3_GUSTO_DO => {
            let Lr::Mz(Z_K3, i) = last else { return Ret::Static(Lr::Pass) };
            let i = i as usize;
            if i < g.p[o as usize].auras.len() {
                g.cc_k3_name = g.p[o as usize].auras.c[i];
                bounce_aura(g, o, i);
            }
            Ret::Static(last)
        }
        OP_K3_SINK_ASK => {
            if g.p[pl].deck.is_empty() {
                return Ret::Static(Lr::Pass);
            }
            g.n_opts = 0;
            prompt(g, PH_YESNO, VIGOROUS_SMASHUP_YELLOW)
        }
        OP_K3_SINK_DO => {
            if !g.p[pl].deck.is_empty() {
                let c = g.p[pl].deck.remove(0);
                g.kn_deck_removed(p, 0, c, false);
                g.p[pl].deck.push(c);
                g.kn_put_bottom(p);
            }
            Ret::Static(last)
        }
        OP_K3_CIRCLET_DO => {
            let Lr::Mz(Z_K3, i) = last else { return Ret::Static(Lr::Pass) };
            // SpecificLogic は $mainPlayer の追放を触る（IARCards.php:1533）。Circlet の誘発は防御側のものなので相手 = 手番
            let m = g.main;
            banish_turn_down(g, m, i as usize, false);
            Ret::Static(last)
        }
        _ => Ret::Static(last),
    }
}

/// 観測（obs.rs の v2k3 の区間）に出す効果。この並びが区間の並び。
pub const OBS_EFF_IDS: [u8; 3] = [E_BCB, E_EXOR, E_FLEX];
pub const OBS_EFF_NAMES: [&str; 3] = ["eff.battle_clearing_bellow", "eff.exorcism", "eff.quickdodge_flexors"];
