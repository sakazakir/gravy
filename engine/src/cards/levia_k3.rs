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

// ---- 決定キューの操作（OP_*、K3 の範囲 225〜245）----
/// CHARREADYORPASS（GameLogic.php:1579-1582。p = カード: その装備が使える状態でなければ PASS）
pub const OP_K3_CHARREADY: u8 = 225;
/// Hooves: DESTROYCHARACTER → GAINACTIONPOINTS 1（CardLogic.php:1938-1940）
pub const OP_K3_HOOVES_DO: u8 = 226;
/// Circlet: MULTIZONEINDICES THEIRBANISH → MAYCHOOSEMULTIZONE（IARCards.php:1522-1526）
pub const OP_K3_CIRCLET_OPTS: u8 = 227;
/// Circlet: 選んだ追放のカードを裏向きに（IARCards.php:1528-1537）
pub const OP_K3_CIRCLET_DO: u8 = 228;

// ---- 誘発の引数（TR_*、K3 の範囲 70〜89。Layer.ability）----
/// Exorcism の命中時の誘発（EFFECTHITEFFECT）
pub const TR_K3_EXOR_HIT: u8 = 70;

// ---- 選択のゾーン（Z_*、K3 は 15 の 1 つ）----
/// K3 の選択肢のゾーン。意味は聞いているカード（`Game.prompt_card`）で決まる: Circlet は相手の追放（THEIRBANISH-i、idx = 追放の添字）。
/// 行動番号は `Action::choose(Z_K3, カード)`（追放のカード・ヒーロー・オーラのカード ID は互いに重ならない）。
pub const Z_K3: u8 = 15;

// ---- リンクごとの状態（Game.cc_k3 のビット）----
/// 今の攻撃に付いた Exorcism の数（下位 2 ビット。層に当たる効果 = combatChain[10] のバフ: NetworkingLibraries.php:4971-4981）
const CC_EXOR_MASK: u8 = 0b11;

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
        _ => "?",
    }
}

pub fn effect_card(id: u8) -> u8 {
    match id {
        E_BCB => BATTLE_CLEARING_BELLOW_BLUE,
        E_EXOR => EXORCISM_RED,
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
        _ => "?",
    }
}

/// 照合用の Z_K3 の選択肢の MZ 文字列（Snapshot の options。添字は配列の要素数をかけた位置: BanishPieces 3）。
pub fn mz_string(g: &Game, o: Opt) -> String {
    match g.prompt_card {
        CIRCLET_OF_ETERNAL_END => format!("THEIRBANISH-{}", o.idx as usize * 3),
        _ => "?".to_string(),
    }
}

/// Z_K3 の選択肢が指すカード。
pub fn opt_card(g: &Game, o: Opt) -> u8 {
    let th = 1 - g.current as usize;
    match g.prompt_card {
        CIRCLET_OF_ETERNAL_END => g.p[th].banish.c[o.idx as usize] & 0x7f,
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
    if l.from == F_EQUIP || l.from == F_PLAY {
        return;
    }
    match l.card {
        // IARCards.php:2272-2275
        BATTLE_CLEARING_BELLOW_BLUE => g.add_effect(E_BCB, p, 0),
        // IARCards.php:4815-4818
        EXORCISM_RED => g.add_effect(E_EXOR, p, 0),
        _ => {}
    }
}

/// OnBlockResolveEffects: Boneseer Skullcap（IARCards.php:5202-5204）・Circlet of Eternal End（IARCards.php:1518-1520）は誘発を層に積む。
pub fn on_block_resolve(g: &mut Game, card: u8, player: u8, _i: usize) {
    if matches!(card, BONESEER_SKULLCAP | CIRCLET_OF_ETERNAL_END) {
        g.add_layer(Layer { kind: LK_TRIGGER, player, card, ..Default::default() });
    }
}

/// ProcessTrigger（誘発の層の解決）。
pub fn process_trigger(g: &mut Game, l: Layer) {
    let p = l.player;
    let pl = p as usize;
    match (l.card, l.ability) {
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
            // THEIRBANISH の全部（裏向きも選べる）。空なら PASS で後が飛ぶ
            let n = g.p[o as usize].banish.len();
            if n == 0 {
                return Ret::Static(Lr::Pass);
            }
            g.n_opts = 0;
            for i in 0..n {
                push_opt(g, Z_K3, i);
            }
            prompt(g, PH_MAYCHOOSEMZ, CIRCLET_OF_ETERNAL_END)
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
