//! 対局の状態（固定長の POD）と、ゾーン操作の小さな関数。
//! 並び・駒の意味は Talishar の配列（Constants.php の *Pieces のコメント）に合わせる。

use crate::cards_gen::*;
use crate::types::*;

// ゾーンの上限は v1.1（70 種類のプール、60〜80 枚のデッキ。CC はデッキ 60 枚以上・装備込み 80 枚以下）で足りる大きさ。
pub const MAX_HAND: usize = 24;
pub const MAX_DECK: usize = 80; // 開始時のデッキ（手札 4 枚を引いた後）は最大 76 枚
pub const MAX_GRAVE: usize = 96; // 自分のデッキ全部＋対象の無いブロックの重複（card_adj）
pub const MAX_ALLY: usize = 24; // v1.1 K3: 16 → 24（Ally を 16 枚以上入れたデッキが探索で出る）。行動番号の A_ALLY・A_TARGET の区間は 32
pub const MAX_LAYERS: usize = 16;
pub const MAX_DQ: usize = 48;
pub const MAX_EFF: usize = 24;
pub const MAX_CHAIN: usize = 12;
pub const MAX_PAST: usize = 40;
pub const MAX_OPTS: usize = 2 * MAX_GRAVE; // 両方の墓地（各 MAX_GRAVE）を並べても溢れない大きさ
/// v2（Levia）: 追放の上限。Levia は 1 局でデッキの大半（墓地から 3 枚ずつ、デッキの上から）を追放するので、
/// 自分のデッキ全部（MAX_DECK）＋装備（Carrion Husk など）＋余裕。並びの添字が bitset（u128）に収まること
pub const MAX_BANISH: usize = 96;
const _: () = assert!(MAX_BANISH <= 128);
/// v3（Viserai）: オーラの上限。Runechant は 1 ターンに何枚も作られて場に残る（v2 までは 6）。
/// 推測: 24 枚を超える Runechant はこのプールの無作為対局では出ない（超えたら `Zone::over` が立ち、Game::overflowed で分かる）
pub const MAX_AURAS: usize = 24;


/// どこからプレイ・ブロックしたか（Talishar の $from）。
pub const F_NONE: u8 = 0;
pub const F_HAND: u8 = 1;
pub const F_ARS: u8 = 2;
pub const F_GY: u8 = 3;
pub const F_EQUIP: u8 = 4; // ヒーロー・装備（idx = スロット）
pub const F_PLAY: u8 = 5; // 場の Ally・アイテム（idx = スロット）
pub const F_DECK: u8 = 6;
pub const F_BANISH: u8 = 7; // v2 K2: 追放領域からプレイ（idx = 追放領域の位置。支払いの後に取り除く）

/// 装備（ヒーロー含む）1 枠。Talishar の CharacterPieces の一部。
#[derive(Clone, Copy, Default)]
pub struct Equip {
    pub card: CardId,
    pub status: u8, // 2 使える、1 使用済み、0 破壊
    pub def_counters: i8,
    pub uses: u8,
    pub on_chain: bool,
    pub tapped: bool,
    /// v3: カウンター（char の piece 2。Fyendal's Spring Tunic のエネルギーカウンター）
    pub counters: u8,
}

/// Ally 1 体。Talishar の AllyPieces の一部。
#[derive(Clone, Copy, Default)]
pub struct Ally {
    pub card: CardId,
    pub status: u8, // 2 使える、1 使用済み
    pub life: i8,
    pub tapped: bool,
    pub uid: u16,
    /// v1.1 K3: +1 力カウンターの数（Talishar の AllyPieces の piece 9。Moray le Fay）。場を離れるまで残る
    pub power: i8,
}

/// 今ターンの効果（Talishar の currentTurnEffects）。
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Effect {
    pub id: u8,
    pub player: u8,
    pub uid: u16,
    /// 今の攻撃に当たっている（IsCombatEffectActive）。リンクの終わりの CleanUpCombatEffects で消える
    /// （NetworkingLibraries.php:2274-2297）。それまでは currentTurnEffects に残る
    pub active: bool,
}

// 今ターンの効果の ID（E_*）は宣言表 src/effects.rs に書く。
pub use crate::effects::base::*;

/// 層（Talishar の layers）。添字 0 が一番上（次に解決）。
#[derive(Clone, Copy, Default)]
pub struct Layer {
    pub kind: u8,
    pub player: u8,
    pub card: CardId,
    pub from: u8,
    pub idx: u8, // プレイ元の添字（装備スロット、Ally スロット、アイテム位置）
    pub ability: u8, // 能力の種類（BTN_*）や誘発の引数
    pub uid: u16,
    /// 攻撃対象（0 ならヒーロー、それ以外は相手 Ally の uid）。Talishar は層ごとに対象を持つ
    pub target: u16,
}

pub const LK_CARD: u8 = 1;
pub const LK_TRIGGER: u8 = 2;
pub const LK_PRETRIGGER: u8 = 3;
pub const LK_ENDTURN: u8 = 4;
pub const LK_RESUMETURN: u8 = 5;
pub const LK_FINALIZE: u8 = 6; // FINALIZECHAINLINK
pub const LK_RESOLUTION: u8 = 7; // RESOLUTIONSTEP
pub const LK_ATTACKSTEP: u8 = 8;
pub const LK_DEFENDSTEP: u8 = 9;
pub const LK_STARTTURN: u8 = 10;
pub const LK_ENDPHASE: u8 = 11;
pub const LK_ABILITY: u8 = 12; // CONVERTLAYERTOABILITY 後の層（Fearless Confrontation の能力）
pub const LK_CLOSESTEP: u8 = 13; // CLOSESTEP（CloseCombatChain が積む。解決は FinalizeChainLink(true)）

/// 能力の選択がない／まだ決まっていない（Layer.ability、pend_ability）。
pub const AB_NONE: u8 = 255;

/// コンバットチェインのカード（Talishar の combatChain / chainLinks の 1 枚）。
#[derive(Clone, Copy, Default)]
pub struct ChainCard {
    pub card: CardId,
    pub player: u8,
    pub from: u8,
    pub idx: u8,
    pub pow_mod: i8,
    pub def_mod: i8,
    pub still_on_chain: bool, // 解決済みのリンク: まだチェインに残っている（チェインが閉じると墓地へ）
    pub link: u8,
}

/// 決定キュー（Talishar の decisionQueue）の 1 項目 = 継続のフレーム。
#[derive(Clone, Copy, Default, Debug)]
pub struct Frame {
    pub op: u8,
    pub player: u8,
    /// 引数。カードを持つ項目は下 12 ビットがカード ID（`dq_card`。Jittery の元のカード・OP_GOESWHERE の解決したカードなど）。
    /// OP_GOESWHERE・OP_GOAGAIN は `dq_enc_dest` の形（カード | from<<12 | Instant<<15）
    pub p: u16,
    pub sub: bool,
}

/// OP_GOESWHERE・OP_GOAGAIN の Frame::p: カード(12 ビット = CARD_BITS) | from(3 ビット、F_*)<<12 | Instant/Ability<<15。
#[inline]
pub const fn dq_enc_dest(card: CardId, from: u8, instant: bool) -> u16 {
    debug_assert!(card as u32 <= CARD_MASK && from < 8);
    (card & CARD_MASK as u16) | ((from as u16 & 7) << CARD_BITS) | ((instant as u16) << 15)
}
/// Frame::p のカード（下 12 ビット）。
#[inline]
pub const fn dq_card(p: u16) -> CardId {
    p & CARD_MASK as u16
}
/// `dq_enc_dest` の from。
#[inline]
pub const fn dq_from(p: u16) -> u8 {
    ((p >> CARD_BITS) & 7) as u8
}
/// `dq_enc_dest` の Instant/Ability。
#[inline]
pub const fn dq_instant(p: u16) -> bool {
    p >> 15 != 0
}
const _: () = assert!(CARD_BITS + 3 + 1 == 16 && F_BANISH < 8);

/// 決定キューの「直前の結果」（Talishar の $lastResult）。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Lr {
    #[default]
    Empty,
    Pass,
    Yes,
    No,
    Invalid, // "-1"
    Mz(u8, u16), // ゾーン, 添字（Opt と同じ。カード ID・番号のこともある）
    Num(i16),
    Card(CardId),
}

/// 選択肢 1 つ（Talishar の MZ 文字列 "MYHAND-2" など）。ゾーン（Z_*。levia_k2 の選び終えた印 0xF0 も）と添字
/// （ゾーンの位置か、カード ID（Z_OPT・誘発の順番の鍵 ORDER_KEY_* も）か、番号そのもの（Z_K2_MISC））。
/// MAX_OPTS 個並ぶので、添字はバイト列で持って 3 バイト・境界 1 にする（u16 のままだと詰め物で 4 バイト）。
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Opt {
    zone: u8,
    idx: [u8; 2],
}

impl Opt {
    #[inline]
    pub const fn new(zone: u8, idx: u16) -> Opt {
        Opt { zone, idx: idx.to_le_bytes() }
    }
    /// ゾーン（Z_*）。
    #[inline]
    pub const fn zone(self) -> u8 {
        self.zone
    }
    /// 添字（位置・カード ID・番号）。
    #[inline]
    pub const fn idx(self) -> u16 {
        u16::from_le_bytes(self.idx)
    }
}

impl core::fmt::Debug for Opt {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Opt {{ zone: {}, idx: {} }}", self.zone(), self.idx())
    }
}

/// フェイズ（Talishar の $turn[0]）。
pub const PH_M: u8 = 0;
pub const PH_P: u8 = 1;
pub const PH_B: u8 = 2;
pub const PH_A: u8 = 3;
pub const PH_D: u8 = 4;
pub const PH_INSTANT: u8 = 5;
pub const PH_ARS: u8 = 6;
pub const PH_PDECK: u8 = 7;
pub const PH_OVER: u8 = 8;
pub const PH_ENDPHASE: u8 = 9;
pub const PH_YESNO: u8 = 10;
pub const PH_OK: u8 = 11;
pub const PH_CHOOSEMZ: u8 = 12; // CHOOSEMULTIZONE
pub const PH_MAYCHOOSEMZ: u8 = 13; // MAYCHOOSEMULTIZONE
pub const PH_CHOOSEHAND: u8 = 14;
pub const PH_MAYCHOOSEHAND: u8 = 15;
pub const PH_BUTTON: u8 = 16; // BUTTONINPUT
pub const PH_CHOOSEDECK: u8 = 17;
pub const PH_ORDERTRIG: u8 = 18;
pub const PH_STARTTURN: u8 = 19;
pub const PH_MAYCHOOSEDECK: u8 = 20;
pub const PH_OPT: u8 = 24; // v1.1 K2: OPT（Eye of Ophidia。cards/v11_k2.rs）

pub fn phase_name(p: u8) -> &'static str {
    match p {
        PH_M => "M",
        PH_P => "P",
        PH_B => "B",
        PH_A => "A",
        PH_D => "D",
        PH_INSTANT => "INSTANT",
        PH_ARS => "ARS",
        PH_PDECK => "PDECK",
        PH_OVER => "OVER",
        PH_ENDPHASE => "ENDPHASE",
        PH_YESNO => "YESNO",
        PH_OK => "OK",
        PH_CHOOSEMZ => "CHOOSEMULTIZONE",
        PH_MAYCHOOSEMZ => "MAYCHOOSEMULTIZONE",
        PH_CHOOSEHAND => "CHOOSEHAND",
        PH_MAYCHOOSEHAND => "MAYCHOOSEHAND",
        PH_BUTTON => "BUTTONINPUT",
        PH_CHOOSEDECK => "CHOOSEDECK",
        PH_ORDERTRIG => "ORDERTRIGGERS",
        PH_STARTTURN => "STARTTURN",
        PH_MAYCHOOSEDECK => "MAYCHOOSEDECK",
        crate::cards::v11_k1::PH_CHOOSETRIG => "CHOOSETRIGGERS", // v1.1 K1
        PH_OPT => "OPT",
        crate::cards::levia_k2::PH_K2_MULTI => "MULTICHOOSEDISCARD", // v2 K2
        crate::cards::viserai_h::PH_VH_MULTIDISC => "MULTICHOOSEDISCARD", // v3 担当 H
        crate::cards::viserai_h::PH_VH_MULTIBAN => "MULTICHOOSEBANISH", // v3 担当 H
        crate::cards::viserai::PH_CHOOSEARCANE => "CHOOSEARCANE", // v3
        crate::cards::viserai::PH_CHOOSEHANDCANCEL => "CHOOSEHANDCANCEL", // v3
        crate::cards::viserai_g::PH_VG_BOTTOM => "CHOOSEBOTTOM", // v3 担当 G
        crate::cards::viserai_g::PH_VG_MULTI => "MULTICHOOSETHEIRDISCARD", // v3 担当 G
        crate::cards::viserai_i::PH_I_MULTIBAN => "MULTICHOOSEBANISH", // v3 I: Spoiled Skull
        crate::cards::viserai_k::PH_VK_SHOWDECK => "MULTISHOWCARDSDECK", // v3 担当 K: Sinspeaker
        crate::cards::viserai_j::PH_J_DYNPITCH => "DYNPITCH", // v3 担当 J: Sonata Fantasmia
        _ => "?",
    }
}

/// 1 プレイヤーの状態。
#[derive(Clone, Copy, Default)]
pub struct Player {
    pub life: i16,
    pub hand: Zone<MAX_HAND>,
    pub deck: Zone<MAX_DECK>, // 添字 0 が一番上（Talishar と同じ）
    pub grave: DZone<MAX_GRAVE>, // 裏向きは DZone の bitset
    pub pitch: Zone<16>,
    /// 追放（Talishar の banish。並びは配列と同じ）。裏向き（mod "DOWN"・"INT"）は DZone の bitset
    pub banish: DZone<MAX_BANISH>,
    /// 追放の各位置の「このターンにプレイしてよい」印（mod "TT" など。ビット i = banish の添字 i）。v2 の後の担当
    /// （Shadowrealm Horror など）が使う。`banish_remove` が添字に合わせて詰める。ターンの終わりに消える
    pub ban_tt: u128,
    /// 追放の各位置の「威圧（mod "INT"）」の印。終了フェイズに手札に戻る（Scowling Flesh Bag の担当が使う。今は立たない）
    pub ban_int: u128,
    /// v2 K3: 印（cards/levia_k3.rs の PF_*。Quickdodge Flexors の破壊予定）と、Base of the Mountain の誘発で追放した枚数（解決の間だけ）
    pub k3_flags: u8,
    pub k3_mountain: u8,
    pub arsenal: CardId,
    pub arsenal_up: bool,
    pub chr: [Equip; 6],
    pub n_chr: u8,
    pub items: Zone<40>,
    pub auras: Zone<MAX_AURAS>,
    pub allies: [Ally; MAX_ALLY],
    pub n_allies: u8,
    pub res: i8,  // resources[0]（浮いている資源）
    pub need: i8, // resources[1]（支払い中のコスト）
    // ターンのカウンター（Talishar の class state のうち必要なもの）
    pub gold_created: u8,   // CS_NumGoldCreated
    pub allies_to_grave: u8, // CS_NumAllyPutInGraveyard
    pub wg_played: u8,      // CS_NumWateryGrave（墓地から watery grave をプレイした回数）
    pub next_naa_ga: bool,  // CS_NextNAACardGoAgain
    pub actions_played: u8, // CS_NumActionsPlayed
    pub cards_played: u8,
    pub drawn: u8, // v1.1 K4: CS_NumCardsDrawn（Balance of Justice が相手の値を読む）
    // v2（Levia）: 追放・無作為の class state（CardSetters.php BanishCard、CardLogic.php CardDiscarded、CoreLogic.php RollDie）
    pub num6_ban: u8,   // CS_Num6PowBan（追放した側 = banisher が 6 以上のパワーのカードを追放した数）
    pub num6_put: u8,   // CS_Num6PowPutIntoBanish（自分の追放領域に 6 以上のパワーのカードが置かれた数。Levia の能力が読む）
    pub banished_n: u8, // CS_CardsBanished
    pub num6_disc: u8,  // CS_Num6PowDisc（6 以上のパワーのカードを捨てた数）
    pub bd_banished: u8, // CS_NumBloodDebtBanished（Blood Debt のカードを追放した数。banisher 側）
    pub die_roll: u8,   // CS_DieRoll（最後のダイスの目）
    pub high_roll: u8,  // CS_HighestRoll
    // v3（Viserai）: class state（cards/viserai.rs）
    pub rc_created: u8, // CS_NumRunechantsCreated（このターンに作った Runechant の数。AuraAbilities.php:168-169）
    pub gates: u8,      // CS_IARGatesMadeorUsed（Gate to i'Arathael を作った・使った数。AuraAbilities.php:174、NetworkingLibraries.php:3103）
    pub health_lost: u8, // CS_HealthLost（このターンに失ったライフ。PlayerLoseHealth、CoreLogic.php:1224-1232）
    pub bd_attacks: u8, // CS_NumBloodDebtAttacksPlayed（NetworkingLibraries.php:3102）
    /// CS_AdditionalCosts = USURPED（Usurp した。プレイの解決で読む。cards/viserai_basic.rs）
    pub usurped: bool,
    /// CS_UsurpedThisTurn（このターンに Usurp した回数。UsurpAwait、IARShared.php:75。v3 担当 G: Usurp the Shadow Throne が読む）
    pub usurps: u8,
    pub arc_dealt: u8, // CS_ArcaneDamageDealt（このターンに与えた秘術ダメージ。ARCANEHITEFFECT、GameLogic.php:1867-1869。v3 K3: Sigil of Suffering が読む）
    /// CS_OriginalHero（変身する前のヒーロー。0 = "-"。ターンをまたいで残る: ResetMainClassState が戻さない）
    pub orig_hero: CardId,
    /// v3 担当 B（cards/viserai_k1.rs）: CS_NumAuras・CS_NumNonAttackCards・CS_NumAttackCards・CS_DamageDealtToOpponent と Malefic の状態
    pub vk1: crate::cards::viserai_k1::State,
    /// v3 担当 F（cards/viserai_f.rs）: CS_NextNAAInstant・CS_NumAttackCardsAttacked/Blocked・CS_NumPlayedFromBanish
    pub vkf: crate::cards::viserai_f::State,
    /// v3 担当 J（cards/viserai_j.rs）: このダメージで防ぐのに使った Runeblood Barrier の数（オーラの Status 1。FINALIZEDAMAGE の
    /// ResetAuraStatus で 0 に戻す。CoreLogic.php:797-809、GameLogic.php:2478）
    pub vkj_barrier_used: u8,
    /// Talishar の挙動で増えた（+）・消えた（-）カードの枚数（不変量の確認用。対象の無いブロックが両者の墓地に入る・
    /// Tip the Barkeep は行き先 "-" で消える: flow.rs play_card_effect）
    pub card_adj: i8,
    /// 既知情報（規則では読まない。観測と determinize 用。know.rs）
    pub kn: crate::know::Know,
    /// add_ally が MAX_ALLY を超えて捨てた印（release でも残す。Game::overflowed）
    pub ally_over: bool,
}

/// 対局全体。`Copy` の POD（ヒープなし）。
#[derive(Clone, Copy)]
pub struct Game {
    pub p: [Player; 2],
    pub phase: u8,
    pub turn2: u8, // $turn[2] の意味のある値（A/D の交互、P の前のフェイズ）
    pub current: u8,
    pub main: u8,
    pub first: u8,
    pub ap: i8,
    pub turn_no: u16,
    pub winner: u8, // 0 なし、1/2 勝者（Talishar と同じ番号）
    pub uid_ctr: u16,
    // 層
    pub layers: [Layer; MAX_LAYERS],
    pub n_layers: u8,
    pub layer_prio: [bool; 2],
    pub layer_resolved: bool, // CS_LayerResolved（main）
    // 決定キュー
    pub dq: [Frame; MAX_DQ],
    pub n_dq: u8,
    pub dq_active: bool,
    pub dq_saved_phase: u8,
    pub dq_saved_turn2: u8,
    pub dqvar: [Lr; 2],
    /// v4 担当 M: Talishar の $dqVars["may"] が今の入力（リクエスト）の中で真か。CheckShadowResist（IARShared.php:204-211）が
    /// Shadow のヒーローからのダメージで may を立て、同じリクエストの次の ChooseMultiZone（Runeblood Barrier の Runechant を壊す選択）が
    /// MAYCHOOSEMULTIZONE になる（AwaitEffects.php:158-175）。dqVars はキー無しで保存される（WriteGamestate.php:67、ParseGamestate.php:138）ので
    /// 次の入力では消える（apply の頭で戻す）。
    pub vkm_may: bool,
    pub opts: [Opt; MAX_OPTS],
    pub n_opts: u8,
    pub prompt_card: CardId, // 選択の文脈になっているカード（自動選択の判定と照合用）
    // 支払い中のプレイ（Talishar の turn[3..7] と RESUMEPAYING/RESUMEPLAY の引数）
    pub pend_card: CardId,
    pub pend_from: u8,
    pub pend_idx: u8,
    pub pend_ability: u8,
    /// v2 K2: 追放からプレイする許可（CS_BanishPlayMode。cards/levia_k2.rs の MODE_*、未定は 0xff）
    pub k2_ban_mode: u8,
    pub pend_target: u8, // 攻撃対象: 0 ヒーロー、1+uid 下位 8 ビット…ではなく Ally の uid を別に持つ
    pub pend_target_uid: u16,
    pub pend_paid: i8,
    // コンバットチェイン
    pub chain: [ChainCard; MAX_CHAIN],
    pub n_chain: u8,
    pub past: [ChainCard; MAX_PAST],
    pub n_past: u8,
    pub links: u8,
    pub attack_target_ally: u16, // 0 ならヒーロー、それ以外は相手の Ally の uid
    pub chain_target_set: bool,
    /// CCS_AttackTarget の Ally の添字（対象を決めた時点。後で Ally が減っても変えない）。照合用
    pub cc_target_idx: u8,
    pub cc_go_again: bool, // CCS_CurrentAttackGainedGoAgain
    pub cc_damage: i16,    // CCS_DamageDealt
    pub cc_pow: i8,        // 攻撃自体へのパワー修整（Murderous Rabble など）
    pub cc_attack_from: u8,
    pub cc_hit_gold: u8,    // Avast Ye! の「ヒット時 Gold」の数
    pub cc_ga: bool,        // 攻撃時に効果で go again を得た（Avast、Goldkiss、Jittery）
    pub cc_hook: bool,      // Hook の「ヒット時 Gold を奪う」を持つ
    /// Avast（0）・Hook（1）のヒット時の効果を今ターンの効果の並び順に記録したビット列（LSB が先頭）と長さ。
    /// ヒット時の誘発は効果を後ろから見て積む（NetworkingLibraries.php:2044-2050）ので、その順を再現する
    pub cc_hit_seq: u8,
    pub cc_hit_n: u8,
    pub cc_leyline: i8,     // Leyline のパワー
    pub cc_fearless: i8,    // Fearless のパワー減
    /// v2 K3: 今のリンクの攻撃に付いたバフなど（cards/levia_k3.rs の CC_*。リンクの終わりに 0）
    pub cc_k3: u8,
    /// v2 K3: Violent Gusto が名前を付けたオーラ（カード ID。0 = なし。リンクの終わりに 0）
    pub cc_k3_name: CardId,
    // 今ターンの効果
    pub eff: [Effect; MAX_EFF],
    pub n_eff: u8,
    /// currentTurnEffectsFromCombat: 層のステップ・チェイン中に「次の攻撃」の効果を足すと、今のリンクが終わる
    /// （FinalizeChainLink の CopyCurrentTurnEffectsFromCombat）まで効果に入らない（CardLogic.php:76-81,203-219）
    pub eff_cc: [Effect; 4],
    pub n_eff_cc: u8,
    /// CS_AbilityIndex（能力の種類 "I,AA" の添字。AB_NONE が "-"）。ボタンの選択と層の解決で書かれ、ターンの終わりに戻る
    pub ab_idx: [u8; 2],
    pub pending_naa: [CardId; 2], // 解決ステップ中に出そうとした手札のアクション（StorePendingNAA）
    /// $EffectContext（効果の元）。値は CTX_EFFECT の説明を見よ（0 = "-"、カード ID、CTX_EFFECT|効果 ID、CTX_SPECIAL|n）。
    /// 自動選択の判定（AI/PlayerMacros.php:351-380 の「Gravy Bones が元で選択肢が全部同じカード」）に使う
    pub ctx: u16,
    pub rng: Rng,
    /// v2: 無作為の結果の上書き（再生で Talishar の結果に合わせる入口。`Rig`）。空なら状態の中の rng で選ぶ
    pub rig: Rig,
    pub steps: u32,
    /// この局で働きうる処理（FT_* のビット）。局のカード（両者のデッキ・装備・シナリオのゾーン）の family から
    /// `cards::feat_of_card` で決める（`Config::feat`）。ビットの無い処理は飛ばす（ミラーは 0。PR #22 レビュー 重大5: 速さ）。
    pub feat: u32,
}

// ---- 局ごとに働きうる処理（Game.feat のビット）。どのモジュールのカードがどのビットを立てるかは cards::FAM_FEAT ----
/// levia.rs の処理: Savage Sash のコスト軽減、追加コスト（無作為に捨てる・墓地から追放）、攻撃に当てる効果（Maw・Gauntlets・Screamer・
/// Bellow）と非アタックアクションの go again、Diabolic Offering・Rockyard Rodeo の値、Carrion Husk
pub const FT_LEVIA: u32 = 1 << 0;
/// 墓地に置かれる代わりに追放（Engulfing Shadows（levia）・Mark of the Beast（levia_k1））
pub const FT_GRAVE_BANISH: u32 = 1 << 1;
/// 終了フェイズの Blood Debt の誘発（Blood Debt のカードがある局）
pub const FT_BLOOD_DEBT: u32 = 1 << 2;
/// levia_k1.rs の処理: Consuming Lash の効果、Feasting Shadowbeast の力、Feeding Frenzy の go again、ヒット時の誘発
pub const FT_LEVIA_K1: u32 = 1 << 3;
/// levia_k2.rs の処理: 追放からのプレイ（Horror・Gate・Hunger の許可）、Gate の起動、Hunger（Blasmophet）の開始・終了フェイズ、
/// 追加コスト（Soul Harvest・Horror）、攻撃の効果、Soul Harvest のヒット、Beast Within の誘発。K1 のカードも Gate・Hunger を作る
pub const FT_LEVIA_K2: u32 = 1 << 4;
/// levia_k3.rs の処理: Battle Clearing Bellow・Exorcism の効果、防御したときの誘発、Base of the Mountain・Flexors の防御、
/// Violent Gusto のヒット、威圧を戻す誘発、Flexors の破壊、Vigor
pub const FT_LEVIA_K3: u32 = 1 << 5;
/// viserai.rs の処理（v3: Viserai の土台）: Runechant の誘発と秘術ダメージ（Arcane Barrier の支払い）、ヒーローの誘発と変身、
/// Usurper の終了フェイズ・go again、Reaping Blade のライフ回復の禁止、Grasp of the Arknight
pub const FT_VISERAI: u32 = 1 << 6;

/// 無作為の処理の結果を外から決める入口（replay.rs が記録の次の行から読んで入れる。シャッフルの `set_deck_order` と同じ考え方）。
/// 入れた値は先頭から使い、使わなかった値は次の `step` の終わりに捨てる（`Game::step`）。値が使えない（そのカードが手札に無い、
/// 添字が範囲外・裏向き）ときは rng で選ぶので、記録と違えば照合の不一致として出る。
/// - `hand`: 無作為に捨てる（DiscardRandom、CardLogic.php:4450-4465）カードの候補。手札にある最初の候補の、手札の最初の同じカードを捨てる（RandomHandIndex は
///   名前で並べた手札の目のカードを、手札の最初の位置から探す: CoreLibraries.php:58-63）
/// - `grave`: 墓地から無作為に追放する（RandomBanish3GY、MONBrute.php:47-100）1 枚ごとの墓地の添字（その時点の並び）
/// - `die`: ダイスの目（RollDie、CoreLogic.php:1878-1908）
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Rig {
    pub hand: [CardId; 4],
    pub n_hand: u8,
    pub grave: [u8; 8],
    pub n_grave: u8,
    pub die: [u8; 2],
    pub n_die: u8,
    /// v3 I: Spoiled Skull の無作為の 1 枚（その名前のカードのどれか。0 なら無し。rig::rig_from がログから読む）
    pub pick: CardId,
    /// 切り混ぜの直後にデッキの上から追放された（BanishTop）カード（上から順）。`top_player` のデッキを切り混ぜたとき、
    /// その結果の上にこの順で置く（Call to the Grave で Beast Within を探して切り混ぜ → Beast Within の誘発が上を追放。fuzz で見つけた）
    pub top: [CardId; 4],
    pub n_top: u8,
    pub top_player: u8,
}

impl Rig {
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.n_hand == 0 && self.n_grave == 0 && self.n_die == 0 && self.pick == 0 && self.n_top == 0
    }
}

/// 追放の mod（Talishar の BanishPieces の piece 1）。`Game::banish_card` の引数。
pub const BM_NONE: u8 = 0; // "-"（や "NA" など、表向きで印なし）
pub const BM_DOWN: u8 = 1; // "DOWN"（裏向き）
pub const BM_TT: u8 = 2; // "TT"（このターンにプレイしてよい）
pub const BM_INT: u8 = 3; // "INT"（威圧。裏向き扱い、終了フェイズに手札へ）

/// u128 の bitset から位置 i を取り除き、上の位置を 1 つ下へ詰める（追放の印を banish の添字に合わせる）。
#[inline]
pub fn bits_remove(x: u128, i: usize) -> u128 {
    if i >= 128 {
        return x;
    }
    let low = x & ((1u128 << i) - 1);
    let high = if i + 1 >= 128 { 0 } else { (x >> (i + 1)) << i };
    low | high
}

/// `Game::ctx` の値: 0 = "-"、1..=MAX_CARD_ID = カード、CTX_EFFECT | 効果 ID = 今ターンの効果の名前、CTX_SPECIAL | n = 名前のある元
/// （CTX_WATERYGRAVE・levia::CTX_BLOODDEBT・levia_k3::CTX_INTIMIDATE）。どれもカード ID（12 ビット）と重ならない。
pub const CTX_EFFECT: u16 = 0x1000;
pub const CTX_SPECIAL: u16 = 0x2000;
pub const CTX_WATERYGRAVE: u16 = CTX_SPECIAL | 1;
const _: () = assert!(MAX_CARD_ID < CTX_EFFECT as usize && (CTX_EFFECT & CTX_SPECIAL) == 0);

#[inline]
pub fn ci(c: CardId) -> &'static CardInfo {
    &CARDS[(c) as usize]
}

/// カードの処理のモジュール（FAM_*。data/card_family.txt から生成した FAMILY の表）。cards/mod.rs の入口はこれで 1 回 match して振り分ける。
#[inline]
pub fn family(c: CardId) -> u8 {
    FAMILY[tix(c)]
}

/// 色（1 赤、2 黄、3 青、0 なし）。Talishar の ColorContains はピッチ値で決まる。
#[inline]
pub fn color(c: CardId) -> i8 {
    let p = ci(c).pitch;
    if (1..=3).contains(&p) {
        p
    } else {
        0
    }
}

impl Player {
    #[inline]
    pub fn allies(&self) -> &[Ally] {
        &self.allies[..self.n_allies as usize]
    }
    pub fn ally_index_uid(&self, uid: u16) -> Option<usize> {
        self.allies().iter().position(|a| a.uid == uid)
    }
    pub fn remove_ally(&mut self, i: usize) -> Ally {
        let a = self.allies[i];
        let n = self.n_allies as usize;
        self.allies.copy_within(i + 1..n, i);
        self.allies[n - 1] = Ally::default();
        self.n_allies -= 1;
        a
    }
    pub fn add_ally(&mut self, a: Ally) {
        let n = self.n_allies as usize;
        if n < MAX_ALLY {
            self.allies[n] = a;
            self.n_allies += 1;
        } else {
            self.ally_over = true;
        }
    }
    /// どれかのゾーン・Ally が上限を超えて捨てた（Talishar と別の局面になっている）か。
    pub fn overflowed(&self) -> bool {
        self.ally_over || self.hand.over || self.deck.over || self.grave.over || self.pitch.over || self.banish.over || self.items.over || self.auras.over
    }
    pub fn count_gold(&self) -> usize {
        self.items.count(GOLD)
    }
    pub fn chr_slot(&self, card: CardId) -> Option<usize> {
        self.chr[..self.n_chr as usize].iter().position(|e| e.card == card)
    }
    pub fn hero(&self) -> CardId {
        self.chr[0].card
    }
}

impl Game {
    #[inline]
    pub fn opp(p: u8) -> u8 {
        1 - p
    }
    #[inline]
    pub fn def(&self) -> u8 {
        1 - self.main
    }
    pub fn new_uid(&mut self) -> u16 {
        self.uid_ctr = self.uid_ctr.wrapping_add(1);
        if self.uid_ctr == 0 {
            self.uid_ctr = 1;
        }
        self.uid_ctr
    }

    // ---------------- 今ターンの効果 ----------------
    pub fn add_effect(&mut self, id: u8, player: u8, uid: u16) {
        let n = self.n_eff as usize;
        if n < MAX_EFF {
            self.eff[n] = Effect { id, player, uid, active: false };
            self.n_eff += 1;
        }
    }
    #[inline]
    pub fn has_effect(&self, id: u8, player: u8) -> bool {
        self.eff[..self.n_eff as usize].iter().any(|e| e.id == id && e.player == player)
    }
    pub fn find_effect(&self, id: u8, player: u8) -> Option<usize> {
        self.eff[..self.n_eff as usize].iter().position(|e| e.id == id && e.player == player)
    }
    pub fn remove_effect_at(&mut self, i: usize) {
        let n = self.n_eff as usize;
        self.eff.copy_within(i + 1..n, i);
        self.n_eff -= 1;
    }
    pub fn remove_effect(&mut self, id: u8, player: u8) -> bool {
        if let Some(i) = self.find_effect(id, player) {
            self.remove_effect_at(i);
            true
        } else {
            false
        }
    }
    /// 並びの後ろから探して 1 つ消す（Talishar が後ろから走査して消す箇所用。残る効果の並び順が変わる）。
    pub fn remove_last_effect(&mut self, id: u8, player: u8) -> bool {
        if let Some(i) = self.eff[..self.n_eff as usize].iter().rposition(|e| e.id == id && e.player == player) {
            self.remove_effect_at(i);
            true
        } else {
            false
        }
    }

    // ---------------- ゾーン ----------------
    /// 墓地に置く（Talishar の AddGraveyard）。どこから来たか（`$from`）が分からない・関係ない経路用。
    /// 手札から（捨てる・コストなど）は `add_graveyard_from(card, player, F_HAND, …)` を呼ぶ（Sea Legs のように `$from` を見る誘発がある）。
    pub fn add_graveyard(&mut self, card: CardId, player: u8, from_deck_by_effect: bool) {
        self.add_graveyard_from(card, player, F_NONE, from_deck_by_effect)
    }

    /// 墓地に置く（Talishar の AddGraveyard、`$from` つき）。Gravy の「青が墓地に置かれた」と Back Alley の誘発もここ。
    /// `from` は F_*（F_HAND・F_DECK・F_ARS など。分からなければ F_NONE）。
    /// v1.1: 「墓地に置かれたとき」の誘発（Fiddler's Green・Sea Legs）の入口は担当 K2 がこの関数に足す。
    pub fn add_graveyard_from(&mut self, card: CardId, player: u8, from: u8, from_deck_by_effect: bool) {
        let pl = player as usize;
        let hero = self.p[pl].hero();
        if hero == GRAVY_BONES_SHIPWRECKED_LOOTER && color(card) == 3 && !self.has_effect(E_GRAVY, player) {
            self.add_effect(E_GRAVY, player, 0);
        }
        if from_deck_by_effect && crate::cards::v11_k2::is_back_alley(card) {
            // OBKCards: back_alley_breakline の BackAlleyTrigger（効果でデッキから表向きでゾーンへ置かれた）
            self.add_layer(Layer { kind: LK_TRIGGER, player, card, ..Default::default() });
        }
        let info = ci(card);
        if info.ty == TY_TOKEN {
            return;
        }
        if info.sub == SUB_ALLY {
            self.p[pl].allies_to_grave += 1;
        }
        // v2: 墓地に置かれる代わりに追放（Engulfing Shadows。AddGraveyardEffect、CardSetters.php:832-835）
        if self.feat & FT_GRAVE_BANISH != 0 && crate::cards::levia::grave_replaced(self, card, player, from) {
            return;
        }
        // v1.1 K2: 「墓地に置かれたとき」の誘発（Fiddler's Green・Sea Legs。CardSetters.php:851-859）
        crate::cards::v11_k2::grave_trigger(self, card, player, from);
        if self.feat & FT_LEVIA_K2 != 0 {
            crate::cards::levia_k2::grave_trigger(self, card, player, from, from_deck_by_effect); // v2 K2: Beast Within
        }
        self.p[pl].grave.push(card, false);
    }

    // ---------------- 追放（v2: Levia） ----------------
    /// 追放する（Talishar の BanishCardForPlayer → BanishCard、CardSetters.php:3-196）。`player` は持ち主（その追放領域へ）、
    /// `banisher` は追放した側（CS_Num6PowBan・CS_NumBloodDebtBanished が増える側。Talishar の既定は持ち主）。
    /// `pow` は追放するときのパワー（ModifiedPowerValue。CC からはリンクの今のパワー: CardSetters.php:128-139。
    /// 呼ぶ側が `cards::levia::banish_power` などで求める）。`from` は F_*（効果の判定用）。
    /// トークンは追放領域に入らない（:59）。裏向き（DOWN・INT）なら CS_CardsBanished だけ増えて後の効果は起きない（:111-114）。
    /// 表向きで 6 以上なら CS_Num6PowBan（banisher）と CS_Num6PowPutIntoBanish（持ち主）が増え、Hooves などの誘発（:140-149）は
    /// `cards::levia::on_banish6` が積む。装備を追放するときの破壊（:160-166）は呼ぶ側が先に `destroy_character_banished` で行う。
    pub fn banish_card(&mut self, card: CardId, player: u8, from: u8, mode: u8, banisher: u8, pow: i16) {
        let pl = player as usize;
        let c = card;
        let info = ci(c);
        if info.ty != TY_TOKEN {
            let i = self.p[pl].banish.len();
            let down = mode == BM_DOWN || mode == BM_INT;
            self.p[pl].banish.push(c, down);
            if i < 128 {
                if mode == BM_TT {
                    self.p[pl].ban_tt |= 1u128 << i;
                }
                if mode == BM_INT {
                    self.p[pl].ban_int |= 1u128 << i;
                }
            }
        }
        self.p[pl].banished_n = self.p[pl].banished_n.saturating_add(1);
        if mode == BM_DOWN || mode == BM_INT {
            return;
        }
        if self.feat & FT_VISERAI != 0 {
            crate::cards::viserai_k2::on_banished(self, c, player, from); // v3 C: GetBanishedEffect（CardSetters.php:116-117）
        }
        let bl = banisher as usize & 1;
        if pow >= 6 {
            self.p[bl].num6_ban = self.p[bl].num6_ban.saturating_add(1);
            self.p[pl].num6_put = self.p[pl].num6_put.saturating_add(1);
            crate::cards::levia::on_banish6(self, c, player);
        }
        if info.blood_debt {
            self.p[bl].bd_banished = self.p[bl].bd_banished.saturating_add(1);
        }
    }

    /// 追放領域の添字 i のカードを取り除く（印の bitset も詰める）。戻り値はカード（裏向きの印は DZone の bitset と一緒に詰める）。
    pub fn banish_remove(&mut self, player: u8, i: usize) -> CardId {
        if self.feat & FT_LEVIA_K2 != 0 {
            crate::cards::levia_k2::on_banish_remove(self, player, i); // v2 K2: 追放からプレイする許可の位置を直す
        }
        let p = &mut self.p[player as usize];
        let c = p.banish.remove(i);
        p.ban_tt = bits_remove(p.ban_tt, i);
        p.ban_int = bits_remove(p.ban_int, i);
        c
    }

    /// 追放領域の表向きの Blood Debt のカードの数（SearchBanish(bloodDebtOnly)。裏向きは数えない: Search.php:212）。
    pub fn blood_debt_count(&self, player: u8) -> usize {
        self.p[player as usize].banish.iter_down().filter(|&(c, d)| !d && ci(c).blood_debt).count()
    }

    // ---------------- 無作為（v2: Levia） ----------------
    /// 手札から無作為に 1 枚捨てる（DiscardRandom、CardLogic.php:4450-4465）。捨てたカード（無ければ 0）。
    /// 目は名前で並べた手札の添字で、同じカードは手札の最初の位置のものを捨てる（RandomHandIndex）ので、
    /// 「手札の無作為な位置のカードの、最初の同じカード」と同じ分布。`rig.hand` があればそのカードを捨てる。
    /// CardDiscarded（6 以上のパワーなら CS_Num6PowDisc、:4520-4535）と墓地へ（手札から）。
    pub fn discard_random(&mut self, player: u8) -> CardId {
        let pl = player as usize;
        let n = self.p[pl].hand.len();
        if n == 0 {
            return 0;
        }
        let mut idx = usize::MAX;
        // 上書きの候補を先頭から見て、手札にある最初のカードを使う（それまでの候補は捨てる）
        while self.rig.n_hand > 0 && idx == usize::MAX {
            let want = self.rig.hand[0];
            self.rig.hand.copy_within(1.., 0);
            self.rig.n_hand -= 1;
            if let Some(i) = self.p[pl].hand.find(want) {
                idx = i;
            }
        }
        if idx == usize::MAX {
            let r = if n > 1 { self.rng.below(n) } else { 0 };
            let c = self.p[pl].hand.c[r];
            idx = self.p[pl].hand.find(c).unwrap_or(r);
        }
        let c = self.p[pl].hand.remove(idx);
        self.kn_hand_public(player, c);
        crate::cards::levia::card_discarded(self, player, c); // 捨てた数（CS_Num6PowDisc）はどの局でも数える
        self.add_graveyard_from(c, player, F_HAND, false);
        c
    }

    /// 墓地の添字を 1 つ無作為に選ぶ（GetRandom(0, n-1)）。`rig.grave` があればその添字。
    pub fn random_grave_index(&mut self, player: u8) -> usize {
        let n = self.p[player as usize].grave.len();
        if self.rig.n_grave > 0 {
            let want = self.rig.grave[0] as usize;
            self.rig.grave.copy_within(1.., 0);
            self.rig.n_grave -= 1;
            if want < n && !self.p[player as usize].grave.is_down(want) {
                return want;
            }
        }
        self.rng.below(n)
    }

    /// ダイスを振る（RollDie、CoreLogic.php:1878-1908）。CS_DieRoll・CS_HighestRoll。`rig.die` があればその目。
    pub fn roll_die(&mut self, player: u8) -> u8 {
        let r = if self.rig.n_die > 0 {
            let v = self.rig.die[0];
            self.rig.die.copy_within(1.., 0);
            self.rig.n_die -= 1;
            if (1..=6).contains(&v) {
                v
            } else {
                1 + self.rng.below(6) as u8
            }
        } else {
            1 + self.rng.below(6) as u8
        };
        let p = &mut self.p[player as usize];
        p.die_roll = r;
        p.high_roll = p.high_roll.max(r);
        r
    }

    /// ライフ回復（Talishar の GainHealth、CoreLogic.php:1153-1190）。v1.1（Fiddler's Green・Chowder）用の共通の入口。
    /// 上限なし（40 を超えてよい）。回復を止める効果（dread_scythe など）はプールに無い。class state の HealthGained は
    /// 規則で読まない（照合もしない）ので持たない（K2 が確認。K3 はこの関数を呼ぶだけにする）。
    pub fn gain_life(&mut self, player: u8, n: i16) {
        // v3: Reaping Blade（CoreLogic.php:1168）: どちらかが持っていて、得る側のライフが相手より多ければ得ない
        if self.feat & FT_VISERAI != 0 && crate::cards::viserai::life_gain_prevented(self, player) {
            return;
        }
        self.p[player as usize].life += n;
    }

    /// Gate to i'Arathael を作る（PlayAura、AuraAbilities.php:174-175: CS_IARGatesMadeorUsed も数える。Viserai, Usurper が読む）。
    #[inline]
    pub fn create_gate(&mut self, player: u8) {
        let p = &mut self.p[player as usize];
        p.auras.push(GATE_TO_IARATHAEL);
        p.gates = p.gates.saturating_add(1);
        p.vk1.num_auras = p.vk1.num_auras.saturating_add(1); // v3 担当 B: CS_NumAuras（AuraAbilities.php:164）
    }

    /// ライフを失う（PlayerLoseHealth、CoreLogic.php:1224-1232）: CS_HealthLost も数える。ダメージ（FINALIZEDAMAGE）もこれを通る。
    #[inline]
    pub fn lose_life(&mut self, player: u8, n: i16) {
        let p = &mut self.p[player as usize];
        p.life -= n;
        p.health_lost = p.health_lost.saturating_add(n.clamp(0, 255) as u8);
    }

    /// デッキの上から 1 枚引く（Talishar の Draw）。引けなければ何もしない。
    pub fn draw(&mut self, player: u8, main_phase: bool) -> CardId {
        let pl = player as usize;
        if self.p[pl].deck.is_empty() {
            return 0;
        }
        let c = self.p[pl].deck.remove(0);
        self.p[pl].hand.push(c);
        self.p[pl].drawn = self.p[pl].drawn.saturating_add(1); // v1.1 K4: CS_NumCardsDrawn（CoreLogic.php:4171）
        self.kn_deck_removed(player, 0, c, true);
        if main_phase {
            // Anka: 相手が次に引いたとき 1 枚捨てる（CoreLogic.php:4189-4197）
            // 効果は後ろから全部見る（1 つごとに誘発を 1 つ積んで効果を消す）
            let mut i = self.n_eff as usize;
            while i > 0 {
                i -= 1;
                if self.eff[i].id == E_ANKA && self.eff[i].player == player {
                    self.add_layer(Layer { kind: LK_TRIGGER, player, card: ANKA_DRAG_UNDER_YELLOW, ..Default::default() });
                    self.remove_effect_at(i);
                }
            }
        }
        c
    }

    /// コントロールを得る（MZOP GAINCONTROL → StealItem、ItemAbilities.php:292-298）。Gold なら受け取った側の
    /// CS_NumGoldCreated が増える（Tip the Barkeep で渡された Gold も。trace g1003 #49）。
    /// 受け取った側のアイテムの先頭に入る（`array_splice($destItems, 0, 0, $block)`、ItemAbilities.php:324-325）。
    /// 新しく作るアイテム（put_item）は末尾なので、Goldkiss Rum を持つ側が Gold を奪うと並びが変わる。
    /// StealItem が書き換える from（MY と THEIR の入れ替え）と mod（Temporary）は追っていない: このプールで奪える・渡せるのは
    /// Gold だけで、mod は 0 で呼ばれる。Gold 以外のアイテムを動かす札を足すときはここを見直す。
    pub fn steal_item(&mut self, card: CardId, dest: u8) {
        let dl = dest as usize;
        self.p[dl].items.insert(0, card);
        if card == GOLD {
            self.p[dl].gold_created = self.p[dl].gold_created.saturating_add(1);
            self.undestroy_hook(dest);
        }
    }

    /// アイテムを場に出す（PutItemIntoPlayForPlayer）。
    pub fn put_item(&mut self, card: CardId, player: u8, n: u8) {
        let pl = player as usize;
        for _ in 0..n {
            self.p[pl].items.push(card);
        }
        if card == GOLD {
            self.p[pl].gold_created = self.p[pl].gold_created.saturating_add(n);
            self.undestroy_hook(player);
        }
    }

    /// Hook が破壊予定でも Gold を作れば戻す（UndestroyHook）。このエンジンでは終了時の判定でカウンタを見るので何もしない。
    fn undestroy_hook(&mut self, _player: u8) {}

    // ---------------- 層 ----------------
    /// どちらかのプレイヤーのゾーン・Ally が上限を超えて捨てたか（Player::overflowed。selfplay・lockstep の不変量）。
    pub fn overflowed(&self) -> bool {
        self.p[0].overflowed() || self.p[1].overflowed()
    }

    pub fn add_layer(&mut self, mut l: Layer) {
        // Talishar の AddLayer: TRIGGER は PRETRIGGER として一番上に入る
        if l.kind == LK_TRIGGER {
            l.kind = LK_PRETRIGGER;
        }
        if l.uid == 0 {
            l.uid = self.new_uid();
        }
        let n = self.n_layers as usize;
        if n >= MAX_LAYERS {
            debug_assert!(false, "layers overflow");
            return;
        }
        self.layers.copy_within(0..n, 1);
        self.layers[0] = l;
        self.n_layers += 1;
    }
    /// 一番下に入れる（PrependLayer）。
    pub fn prepend_layer(&mut self, l: Layer) {
        let n = self.n_layers as usize;
        if n < MAX_LAYERS {
            self.layers[n] = l;
            self.n_layers += 1;
        }
    }
    pub fn pop_layer(&mut self) -> Layer {
        let l = self.layers[0];
        let n = self.n_layers as usize;
        self.layers.copy_within(1..n, 0);
        self.n_layers -= 1;
        l
    }
    pub fn layers(&self) -> &[Layer] {
        &self.layers[..self.n_layers as usize]
    }
    pub fn search_layer(&self, kind: u8) -> Option<usize> {
        self.layers().iter().position(|l| l.kind == kind)
    }
    pub fn is_resolution_step(&self) -> bool {
        self.search_layer(LK_RESOLUTION).is_some()
    }
}
