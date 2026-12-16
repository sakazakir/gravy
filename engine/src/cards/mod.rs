//! カード固有の処理（プールの 30 枚）。flow.rs / legal.rs から呼ばれるフック関数をここに集める。
//! 効果は match で直接書く（テーブルや仮想関数を使わない）。選択を伴う効果は決定キューの操作（OP_C_*）を積む。
//!
//! 根拠（Talishar、/tmp/Talishar のコミット b34ad12b）:
//! - CardDictionaries/HighSeas/SEAShared.php（SEAPlayAbility 320-1070 付近、Tap/UndestroyHook 1223/1309）
//! - CardDictionaries/ArmoryDecks/AGBShared.php（Anka・Sawbones 7-65）
//! - Classes/CardObjects/SEACards.php:1220（Gold-Baited Hook）、PENCards.php:4988（Carrion Crown）、
//!   MSTCards.php:1791（Prismatic Leyline）、OBKCards.php:871-917（Back Alley Breakline）
//! - CardDictionaries/Rosetta/ROSShared.php:378（Call to the Grave）
//! - CardLogic.php ProcessTrigger（3741 Riches、3764 Sunken Treasure、3847 Loan Shark、3884 Blood in the Water、3949 Anka）、
//!   AddEffectHitTrigger 1549（Avast Ye!）、ProcessAbility 1904（Fearless Confrontation）
//! - CardDictionary.php IsPlayable 1735-1962、GetAbilityNames 1486-1552、CoreLogic.php ResolveGoAgain 3262-3330、
//!   DoesAttackHaveGoAgain 2533-2560、Libraries/NetworkingLibraries.php AddPrePitchDecisionQueue 3481-3592、
//!   PayAbilityAdditionalCosts 3950、DecisionQueue/DecisionQueueEffects.php:1039（CHARTTHEHIGHSEAS）・1117（SUNKENTREASURE）

use crate::cards_gen::*;
use crate::flow::*;
use crate::game::*;
use crate::types::*;

// v1.1 のカード（追加 39 枚）。担当ごとのファイルに分ける（並行して書くため）。
// このファイル・flow.rs・legal.rs の共有の match からは、1 行で各ファイルの関数へ渡す。
pub mod v11_k1; // 「次の攻撃」効果・命中時の誘発・wager・代替コスト・MAYCHOOSEHAND（Last Ditch、Loot ×2、Sink Below、Puppetry、Scoundrel）
pub mod v11_k2; // OPT・墓地に置かれたときの誘発・ライフ回復・Jittery 系・色違い（色違い 6、Restless、Fiddler's、Sea Legs、Eye）
pub mod v11_k3; // Ally 6 種（Oysten、Wailer、Swabbie、Chowder、Moray、Limpit）
pub mod levia_k1; // v2 K1: IAR の Shadow Brute の攻撃 12 枚＋トークン（Blasmophet, the Insatiable Hunger・Gate to i'Arathael）
pub mod levia_k2; // v2 K2: 大きい効果（Horror・Soul Harvest・Doomsday＋Blasmophet・Deadwood・Beast Within・Pull・Rites・Goremass）
pub mod levia; // v2: Levia の土台（武器・追放・Blood Debt・無作為）と基本のカード
pub mod levia_k3; // v2 K3: 装備・汎用・Gravy 側の対 Levia のカード（Hooves、Skullcap、Flesh Bag、Smashup、Bellow、Circlet、Flexors、Exorcism、Base of the Mountain、Gusto）
pub mod viserai_basic; // v3 担当 A: Viserai の基本のカード（viserai.rs から振り分け）
pub mod viserai_k1; // v3 担当 B: Runeblade の攻撃（Gloomblade の Usurp）と Runechant を作るカード
pub mod viserai_k2; // v3 担当 C: Viserai・Arknight・Ursur・Gate の系のカード
pub mod viserai_k3; // v3 K3: 汎用・Runeblade の汎用・Shadow のカード（Fate Foreseen、Scrap、Pull 赤、Dam、Pummel、Sigil、C&C、Overcrowded）
pub mod viserai; // v3: Viserai の土台（Runechant・秘術ダメージ・Arcane Barrier・ヒーローの変身・Reaping Blade・Grasp）
pub mod viserai_g; // v3 担当 G: Usurp the Shadow Throne、Dimenxxional Ferryman、Invert Existence、Succumb to Temptation
pub mod viserai_k5; // v3 K5: Levia 側の残りのカードと Viserai 側の装備
pub mod viserai_f; // v3 担当 F: Spellbound Creepers・Machinations・Seven Sin Nebula
pub mod viserai_h; // v3 担当 H: Call for Backup・Deep Recesses・Permanent Interment
pub mod viserai_i; // v3 担当 I（2 回目）: Spoiled Skull など Levia 側
pub mod viserai_o; // v3 担当 O（4 回目）: Painful Passage
pub mod viserai_l; // v3 担当 L（3 回目）: Consuming Appetite・Nourishing Emptiness・Swing Big・Quicken
pub mod viserai_k; // v3 担当 K（3 回目）: Haunting Rendition・Shelter from the Storm
pub mod viserai_j; // v3 担当 J（3 回目）: Sonata Fantasmia（X コスト）
pub mod viserai_n; // v3 担当 N（4 回目）: Runechant of Lust（IsRunechant のオーラ）
pub mod v11_k4; // 頭の装備（Dominion、Tricorn、Balance of Justice、Providence）と Sloop、Salvage、Give No Quarter（回数つきのコスト軽減）

// ---- カード固有の決定キュー操作（100 以上）----
pub const OP_C_CHOOSEHAND: u8 = 100; // FINDINDICES HAND → CHOOSEHAND（空なら PASS）
pub const OP_C_DISCARD_HAND: u8 = 101; // 選んだ手札を捨てる（MULTIREMOVEHAND + DISCARDCARD）→ Card
pub const OP_C_IF_YELLOW: u8 = 102; // ALLCARDCOLORORPASS 2
pub const OP_C_GOLD: u8 = 103; // PLAYITEM gold（p = 枚数）
pub const OP_C_DRAW: u8 = 104; // DRAW
pub const OP_C_TIPPLE_OPTS: u8 = 105; // MYHAND の黄 → MAYCHOOSEMULTIZONE
pub const OP_C_MZ_DISCARD: u8 = 106; // MZREMOVE（手札）+ DISCARDCARD → Card
pub const OP_C_JITTERY_OPTS: u8 = 107; // MYHAND + MYDECK-0 → MAYCHOOSEMULTIZONE（p = カード）
/// 誘発の層の ability に入れる印: watery grave の「墓地で裏向きにする」誘発（WATERYGRAVE）
pub const TRIG_WATERY_GRAVE: u8 = 254;
pub const OP_C_JITTERY_DO: u8 = 108; // MZADDZONE MYDISCARD + MZREMOVE + watery grave なら効果（p = カード）
pub const OP_C_OK: u8 = 109; // OK
pub const OP_C_YESNO: u8 = 110; // YESNO
pub const OP_C_NOPASS: u8 = 111; // NOPASS
pub const OP_C_ELSE: u8 = 112; // ELSE
pub const OP_C_CHART_OPTS: u8 = 113; // 上 2 枚の青 → CHOOSEMULTIZONE
pub const OP_C_CHART_DO: u8 = 114; // SPECIFICCARD CHARTTHEHIGHSEAS
pub const OP_C_TIP_OPTS: u8 = 115; // MYITEMS の Gold → CHOOSEMULTIZONE
pub const OP_C_TIP_GIVE: u8 = 116; // MZOP GAINCONTROL（相手が得る）
pub const OP_C_TIP_GOES: u8 = 117; // GOESWHERE（PASS なら墓地、それ以外はデッキの下）
pub const OP_C_SCOOBA_OPTS: u8 = 118; // 両方の墓地の黄 → MAYCHOOSEMULTIZONE
pub const OP_C_SCOOBA_DO: u8 = 119; // MZBOTTOM + Gold
pub const OP_C_SUNKEN_OPTS: u8 = 120; // 両方の墓地 → MAYCHOOSEMULTIZONE
pub const OP_C_SUNKEN_DO: u8 = 121; // TURNDISCARDFACEDOWN + 黄なら Gold
pub const OP_C_LOAN_OPTS: u8 = 122; // MYHAND → MAYCHOOSEMULTIZONE
pub const OP_C_LOAN_DISCARD: u8 = 123; // MZREMOVE + ADDDISCARD
pub const OP_C_LOAN_NOTEQ: u8 = 124; // NOTEQUALPASS PASS
pub const OP_C_LOSE2: u8 = 125; // PLAYERLOSEHEALTH 2
pub const OP_C_HOOK_OPTS: u8 = 126; // THEIRITEMS の Gold → CHOOSEMULTIZONE（なければ PASS）
pub const OP_C_HOOK_STEAL: u8 = 127; // MZOP GAINCONTROL
pub const OP_C_WG_OPTS: u8 = 128; // FINDINDICES HANDWATERYGRAVE → CHOOSEHAND
pub const OP_C_CALL_OPTS: u8 = 130; // FINDINDICES DECK → MAYCHOOSEDECK
pub const OP_C_CALL_DO: u8 = 131; // ADDDISCARD DECK + SHUFFLEDECK
pub const OP_C_CARRION_OPTS: u8 = 132; // FINDINDICES HANDSUBTYPE Ally → CHOOSEHAND
pub const OP_C_FEARLESS_NOTEQ: u8 = 133; // NOTEQUALPASS Ability
pub const OP_C_FEARLESS_DISCARD: u8 = 134; // DISCARDCARD + CONVERTLAYERTOABILITY

// ---- 誘発の種類（Layer.ability）----
pub const TR_DEFAULT: u8 = 0;
pub const TR_HIT: u8 = 1; // ヒット時（Avast、Hook、Conqueror）

// ---- モジュール（cards_gen::FAMILY）→ 局で働きうる処理（Game.feat の FT_*）----
/// そのモジュールのカードが局に 1 枚でもあれば立てるビット。トークンや効果を作るカードは、それを処理するモジュールのビットも立てる
/// （Levia K1 の Cleave・Rumbling・Beckoning は Gate・Hunger（K2 の処理）を作る）。迷ったら広く立てる（立てすぎても結果は同じで、
/// 遅くなるだけ）。新しいモジュールは FAM_* の番号の位置に足す。
pub const FAM_FEAT: [u32; N_FAM] = {
    let mut t = [0u32; N_FAM];
    t[FAM_LEVIA as usize] = FT_LEVIA | FT_GRAVE_BANISH | FT_BLOOD_DEBT;
    t[FAM_LEVIA_K1 as usize] = FT_LEVIA_K1 | FT_LEVIA_K2 | FT_GRAVE_BANISH | FT_BLOOD_DEBT;
    t[FAM_LEVIA_K2 as usize] = FT_LEVIA_K2 | FT_BLOOD_DEBT;
    t[FAM_LEVIA_K3 as usize] = FT_LEVIA_K3;
    // v3（Viserai）: 担当 K1..K4 のカードも Runechant を作る・秘術ダメージを与えるので土台のビットを立てる
    // 担当 A: 追放からのプレイ（Rune Gate・Gloomblade・Cull）は K2 の許可の仕組みを使う
    t[FAM_VISERAI as usize] = FT_VISERAI | FT_LEVIA_K2;
    t[FAM_VISERAI_K1 as usize] = FT_VISERAI | FT_LEVIA_K2; // 担当 B: Gloomblade の追放からのプレイ（levia_k2 の許可の仕組み）
    t[FAM_VISERAI_K2 as usize] = FT_VISERAI | FT_LEVIA_K2; // v3 C: 追放からのプレイ（levia_k2 の許可の仕組み）を使う
    t[FAM_VISERAI_K3 as usize] = FT_VISERAI;
    t[FAM_VISERAI_K4 as usize] = FT_VISERAI;
    // v3 K5: Levia 側の残りのカード。Consuming Strength は K1 の windup、Beckoning は Blasmophet（K2）、Depths は墓地の置き換え
    t[FAM_VISERAI_F as usize] = FT_VISERAI | FT_LEVIA_K2; // v3 担当 F
    t[FAM_VISERAI_G as usize] = FT_VISERAI | FT_LEVIA_K2; // v3 担当 G: 追放からのプレイ（Usurp・Invert Existence）
    t[FAM_VISERAI_H as usize] = FT_VISERAI | FT_LEVIA_K2; // v3 担当 H: Deep Recesses の Rune Gate（追放からのプレイ）
    t[FAM_VISERAI_K5 as usize] = FT_VISERAI | viserai_k5::FT_VISERAI_K5 | FT_LEVIA | FT_LEVIA_K1 | FT_LEVIA_K2 | FT_GRAVE_BANISH | FT_BLOOD_DEBT;
    // v3 担当 I: Spoiled Skull は追放の TT の印（levia_k2 の追放からのプレイ）
    t[FAM_VISERAI_I as usize] = FT_VISERAI | viserai_i::FT_VISERAI_I | FT_LEVIA | FT_LEVIA_K2 | FT_BLOOD_DEBT;
    // v3 担当 L: Consuming Appetite は K1 の windup・Hunger（K2）の攻撃、Swing Big は相手に Quicken を作らせる
    t[FAM_VISERAI_L as usize] = FT_VISERAI | viserai_l::FT_VISERAI_L | FT_LEVIA | FT_LEVIA_K1 | FT_LEVIA_K2 | FT_GRAVE_BANISH | FT_BLOOD_DEBT;
    t[FAM_VISERAI_K as usize] = FT_VISERAI; // v3 担当 K
    t[FAM_VISERAI_J as usize] = FT_VISERAI | FT_LEVIA_K2; // v3 担当 J（Runechant・追放からのプレイ）
    t[FAM_VISERAI_N as usize] = FT_VISERAI; // v3 担当 N
    t[FAM_VISERAI_O as usize] = FT_VISERAI | viserai_o::FT_VISERAI_O | FT_LEVIA_K2; // v3 担当 O: Painful Passage（追放からのプレイ）
    t
};

/// カード 1 枚が立てる Game.feat のビット。Blood Debt のカードは FT_BLOOD_DEBT も（追放領域の Blood Debt を数える）。
#[inline]
pub fn feat_of_card(c: CardId) -> u32 {
    FAM_FEAT[family(c) as usize] | if ci(c).blood_debt { FT_BLOOD_DEBT } else { 0 }
}

#[inline]
fn is_ally_card(c: CardId) -> bool {
    ci(c).sub == SUB_ALLY
}

#[inline]
/// 防御リアクションを出せる窓。D ステップ（CardDictionary.php:1950 付近の switch）か、
/// CanPlayInstant の段階で IsReactionPhase（CardLogic.php:4369。dqState[1] は閉じても消えない）のとき
/// CanPlayAsInstant が真になる（CoreLogic.php:2149）。
pub fn dr_window(g: &Game, phase: u8) -> bool {
    phase == PH_D || (instant_phase(phase) && g.is_reaction_phase())
}

fn instant_phase(phase: u8) -> bool {
    matches!(phase, PH_M | PH_A | PH_D | PH_INSTANT)
}

/// affordable の「手札に keep 枚を残して払えるか」版（v2: 追加コストで手札を無作為に 1 枚捨てるカード。払った後に捨てる手札が無いと
/// Talishar は状態を巻き戻す = 行き止まり。NetworkingLibraries.php:4035-4041、TALISHAR_PROTOCOL.md §5.2）。
/// 残すカードはピッチ値 0 でもよい。ピッチは大きい順に使うのが枚数最少。
pub fn affordable_keep(g: &Game, p: u8, cost: i8, exclude_hand_card: CardId, keep: usize) -> bool {
    let me = &g.p[p as usize];
    let mut n = me.hand.len();
    let mut cnt = [0usize; 4]; // ピッチ値 1..3 の枚数
    let mut skipped = exclude_hand_card == 0;
    for &c in me.hand.as_slice() {
        if !skipped && c == exclude_hand_card {
            skipped = true;
            n -= 1;
            continue;
        }
        let pv = ci(c).pitch;
        if (1..=3).contains(&pv) {
            cnt[pv as usize] += 1;
        }
    }
    let mut need = cost as i32 - me.res as i32;
    let mut used = 0usize;
    let mut pv = 3;
    while need > 0 && pv >= 1 {
        if cnt[pv] > 0 {
            cnt[pv] -= 1;
            need -= pv as i32;
            used += 1;
        } else {
            pv -= 1;
        }
    }
    need <= 0 && used + keep <= n
}

/// 払える資源の最大（浮いている資源 + 手札のピッチ値の合計。手札からプレイするカード自身は除く）。
/// Talishar の IsPlayable は資源を見ない。このエンジンは払えない手を合法手から外す（TODO.md「意図した違い」）。
fn affordable(g: &Game, p: u8, cost: i8, exclude_hand_card: CardId) -> bool {
    if cost <= 0 {
        return true;
    }
    let me = &g.p[p as usize];
    let mut total = me.res as i32;
    let mut skipped = exclude_hand_card == 0;
    for &c in me.hand.as_slice() {
        if !skipped && c == exclude_hand_card {
            skipped = true;
            continue;
        }
        let pv = ci(c).pitch;
        if pv > 0 {
            total += pv as i32;
        }
        if total >= cost as i32 {
            return true;
        }
    }
    total >= cost as i32
}

fn hand_has_wg(g: &Game, p: u8) -> bool {
    g.p[p as usize].hand.as_slice().iter().any(|&c| ci(c).watery_grave)
}

fn hand_has_ally(g: &Game, p: u8) -> bool {
    g.p[p as usize].hand.as_slice().iter().any(|&c| is_ally_card(c))
}

/// IsLayerStep: 攻撃ステップ・防御ステップの層がある。
/// IsLayerStep / IsAttackLayer（CombatChain.php:1983-2005）: 今のリンクがなく、一番下の層
/// （一番下が RESOLUTIONSTEP ならその 1 つ上）がターンプレイヤーの戦闘連鎖に乗るカードのとき。
pub fn is_layer_step(g: &Game) -> bool {
    if g.n_chain > 0 {
        return false;
    }
    let ls = g.layers();
    let n = ls.len();
    if n == 0 {
        return false;
    }
    let mut b = n - 1;
    if ls[b].kind == LK_RESOLUTION && b > 0 {
        b -= 1;
    }
    let l = ls[b];
    if l.kind != LK_CARD || l.player != g.main {
        return false;
    }
    // GoesOnCombatChain は能力を選ぶカードを GetResolvedAbilityType で見るが、それは「今の手番側」の
    // CS_AbilityIndex を読む（CardDictionary.php:1710-1716、3359-3366）。層の持ち主の選択ではない。
    // 種類が "I,AA" になるのは Fearless（どこからでも）と Ally（場からだけ。CardDictionary.php:1246,1257）。手札から出した Ally は
    // 種類が "" なので添字を見ない
    if is_modal(l.card) && (l.card == FEARLESS_CONFRONTATION_BLUE || l.from == F_PLAY || levia_k1::modal(l.card)) {
        return g.ab_idx[g.current as usize] == BTN_ATTACK;
    }
    // v3 担当 K: Shelter（"I,DR"）は添字 1 が DR（GoesOnCombatChain、CardDictionary.php:3367-3368）
    if l.card == SHELTER_FROM_THE_STORM_RED && l.from == F_HAND {
        return g.ab_idx[g.current as usize] == BTN_ATTACK;
    }
    goes_on_chain(g, l.card, l.from, l.ability, false)
}

/// Fearless Confrontation を能力（Instant）として使えるか（CoreLogic.php:2162、CardDictionary.php:1539-1545）。
fn fearless_ability_ok(g: &Game) -> bool {
    if !(g.n_chain > 0 || is_layer_step(g) || g.is_resolution_step()) {
        return false;
    }
    // 「一番下の層が自分自身なら Ability にしない」（CardDictionary.php:1543）。M で層が空のときに出すと
    // 自分の層で IsLayerStep が真になるので、この判定で Attack だけになる（lockstep seed 5 で確認）。
    // ただし防御中の D で層が自分だけのときは Ability が選ばれた（runner で確認）。
    // 推測: D では HasCurrentLink で通るので、ターンプレイヤーの層のときだけ判定する。
    if g.n_chain == 0 {
        if let Some(b) = g.layers().last() {
            if b.kind == LK_CARD && b.card == FEARLESS_CONFRONTATION_BLUE && b.player == g.main {
                return false;
            }
        }
    }
    true
}

/// CanAttack（CardDictionary.php:1598）: Ally の攻撃。
fn ally_can_attack(g: &Game, p: u8) -> bool {
    if p != g.main || g.n_chain > 0 || g.ap <= 0 {
        return false;
    }
    let mut n = g.n_layers as usize;
    if g.is_resolution_step() {
        n -= 1;
    }
    n <= 1
}

fn ally_attack_cost(c: CardId) -> i8 {
    match c {
        ANKA_DRAG_UNDER_YELLOW | RIGGERMORTIS_YELLOW | SAWBONES_DOCK_HAND_YELLOW => 1,
        SCOOBA_SALTY_SEA_DOG_YELLOW => 3,
        c if v11_k3::is_mine(c) => v11_k3::attack_cost(c),
        _ => 0,
    }
}

/// Ally の能力の名前（GetAbilityNames）: bit0 Instant、bit1 Attack。
/// afford = true のときは払えない Attack を外す（合法手の判定用。ボタンの選択肢そのものは Talishar どおり外さない）。
fn ally_ability_names(g: &Game, p: u8, c: CardId, afford: bool) -> u16 {
    let mut b = 0;
    match c {
        CHUM_FRIENDLY_FIRST_MATE_YELLOW | ANKA_DRAG_UNDER_YELLOW => {
            if hand_has_wg(g, p) {
                b |= 1;
            }
        }
        SAWBONES_DOCK_HAND_YELLOW => b |= 1,
        c if v11_k3::modal(c) => b |= (!afford || affordable(g, p, v11_k3::instant_cost(c), 0)) as u16,
        _ => {}
    }
    if ally_can_attack(g, p) && (!afford || affordable(g, p, ally_attack_cost(c), 0)) {
        b |= 2;
    }
    b
}

// ======================= 合法手（IsPlayable）=======================
/// 手札・アーセナル・墓地のカードをプレイできるか。
pub fn hand_playable(g: &Game, p: u8, c: CardId, phase: u8, main_ok: bool, from: u8, strict: bool) -> bool {
    if let Some(r) = v11_k1::hand_playable(g, p, c, phase, main_ok, from, strict) { return r; } // v1.1 K1
    // v2 の判定は v2 の処理のある局だけ（Game.feat）。ミラーの道は v2 の分を一切含まない形にする（合法手の列挙で最も
    // 呼ばれる関数なので、v2 の分が混ざるとレジスタの退避が増える。PR #22 レビュー 重大5）
    if g.feat != 0 {
        return hand_playable_v2(g, p, c, phase, main_ok, from, strict);
    }
    hand_playable_base::<false>(g, p, c, phase, main_ok, from, strict)
}

/// hand_playable の v2 の局の分（カードのモジュールの判定の後に共通の判定）。
#[inline(never)]
fn hand_playable_v2(g: &Game, p: u8, c: CardId, phase: u8, main_ok: bool, from: u8, strict: bool) -> bool {
    if g.feat & FT_VISERAI != 0 && viserai_k2::dr_blocked(g, c) {
        return false; // v3 C: Corrupt and Conquer
    }
    if g.feat & viserai_l::FT_VISERAI_L != 0 && viserai_l::dr_dominated(g, c, from) {
        return false; // v3 担当 L: Dominate（Nourishing Emptiness。CardDictionary.php:1831-1833）
    }
    if g.feat & FT_VISERAI != 0 && ci(c).ty == TY_DR && viserai_k3::dr_blocked(g) {
        return false; // v3 K3: Command and Conquer（IsDefenseReactionPlayable、CardDictionary.php:3283-3295）
    }
    // v3 担当 F: CS_NextNAAInstant（Spellbound Creepers）。Instant を出せるフェイズならメインフェイズと同じ判定（CardDictionary.php:1924）
    let main_ok = main_ok || (g.feat & FT_VISERAI != 0 && viserai_f::naa_instant_ok(g, p, c, phase, from));
    let r = match family(c) {
        FAM_VISERAI_K2 => viserai_k2::hand_playable(g, p, c, phase, main_ok, from, strict), // v3 C
        FAM_LEVIA => levia::hand_playable(g, p, c, phase, main_ok, from, strict), // v2
        FAM_LEVIA_K1 => levia_k1::hand_playable(g, p, c, phase, main_ok, from, strict), // v2 K1: 能力か攻撃かを選ぶカード
        FAM_LEVIA_K2 => levia_k2::hand_playable(g, p, c, phase, main_ok, from, strict), // v2 K2
        FAM_VISERAI => viserai_basic::hand_playable(g, p, c, phase, main_ok, from, strict), // v3 担当 A
        FAM_VISERAI_K3 => viserai_k3::hand_playable(g, p, c, phase, main_ok, from, strict), // v3 K3: Pummel（AR）
        FAM_VISERAI_K5 => viserai_k5::hand_playable(g, p, c, phase, main_ok, from, strict), // v3 K5
        FAM_VISERAI_L => viserai_l::hand_playable(g, p, c, phase, main_ok, from, strict), // v3 担当 L
        FAM_VISERAI_G => viserai_g::hand_playable(g, p, c, phase, main_ok, from, strict), // v3 担当 G
        FAM_VISERAI_H => viserai_basic::hand_playable(g, p, c, phase, main_ok, from, strict), // v3 担当 H: Deep Recesses の Rune Gate
        FAM_VISERAI_K => viserai_k::hand_playable(g, p, c, phase, main_ok, from, strict), // v3 担当 K
        FAM_VISERAI_N => viserai_n::hand_playable(g, p, c, phase, from, strict), // v3 担当 N: Runechant of Lust（Instant）
        _ => None,
    };
    if let Some(r) = r {
        return r;
    }
    if g.feat & FT_LEVIA != 0 {
        hand_playable_base::<true>(g, p, c, phase, main_ok, from, strict)
    } else {
        hand_playable_base::<false>(g, p, c, phase, main_ok, from, strict)
    }
}

/// hand_playable の共通の判定。V2 = true なら攻撃のコストの v2 の減額（levia::cost_reduction）も見る。
#[inline(always)]
fn hand_playable_base<const V2: bool>(g: &Game, p: u8, c: CardId, phase: u8, main_ok: bool, from: u8, strict: bool) -> bool {
    let info = ci(c);
    let excl = if from == F_HAND { c } else { 0 };
    let affordable = |g: &Game, p: u8, cost: i8, e: CardId| !strict || affordable(g, p, cost, e);
    match info.ty {
        TY_ACTION => main_ok && affordable(g, p, info.cost - v11_k4::cost_reduction(g, p, c, from), excl),
        TY_ATTACK => {
            if c == FEARLESS_CONFRONTATION_BLUE && from == F_HAND && instant_phase(phase) && fearless_ability_ok(g) {
                return true;
            }
            main_ok && affordable(g, p, info.cost - if V2 { levia::cost_reduction(g, p, c, from) } else { 0 }, excl)
        }
        // 防御リアクション: D ステップ、または反応フェイズ中の INSTANT（CanPlayAsInstant の DR 分岐、CoreLogic.php:2149）
        TY_DR => p == g.def() && g.is_hero_attack_target() && dr_window(g, phase) && affordable(g, p, info.cost, excl),
        _ => false,
    }
}

pub fn equip_playable(g: &Game, p: u8, i: usize, phase: u8, main_ok: bool, strict: bool) -> bool {
    let affordable = |g: &Game, p: u8, cost: i8, e: CardId| !strict || affordable(g, p, cost, e);
    let me = &g.p[p as usize];
    let e = me.chr[i];
    if e.status != 2 {
        return false;
    }
    match e.card {
        GRAVY_BONES_SHIPWRECKED_LOOTER => instant_phase(phase) && !e.tapped && me.count_gold() > 0,
        COMPASS_OF_SUNKEN_DEPTHS => instant_phase(phase) && !e.tapped,
        DEAD_THREADS => instant_phase(phase) && !e.tapped && me.allies_to_grave > 0,
        GOLD_BAITED_HOOK => main_ok && !e.tapped,
        // 解決ステップでは種類 A の起動は払わずにパス扱い（NetworkingLibraries.php:2741-2758）なので、払えなくても行き止まりにならない
        MAGE_MASTER_BOOTS => main_ok && (g.is_resolution_step() || affordable(g, p, 1, 0)),
        CARRION_CROWN => main_ok && hand_has_ally(g, p),
        c if v11_k4::is_mine(c) => v11_k4::equip_playable(g, p, i, phase, main_ok, strict),
        _ if g.feat != 0 => equip_playable_v2(g, p, i, phase, main_ok, strict),
        _ => false,
    }
}

/// equip_playable の v2 の分（展開すると合法手の列挙の装備のループが重くなるので分ける。PR #22 レビュー 重大5）。
#[inline(never)]
fn equip_playable_v2(g: &Game, p: u8, i: usize, phase: u8, main_ok: bool, strict: bool) -> bool {
    match family(g.p[p as usize].chr[i].card) {
        FAM_LEVIA => levia::equip_playable(g, p, i, phase, main_ok, strict), // v2
        FAM_LEVIA_K3 => levia_k3::equip_playable(g, p, i, phase, main_ok, strict), // v2 K3
        FAM_VISERAI => viserai::equip_playable(g, p, i, phase, main_ok, strict), // v3
        FAM_VISERAI_K5 => viserai_k5::equip_playable(g, p, i, phase, main_ok, strict), // v3 K5
        FAM_VISERAI_F => viserai_f::equip_playable(g, p, i, phase, main_ok, strict), // v3 担当 F
        FAM_VISERAI_I => viserai_i::equip_playable(g, p, i, phase, main_ok, strict), // v3 I
        _ => false,
    }
}

pub fn item_playable(g: &Game, p: u8, c: CardId, phase: u8, main_ok: bool, strict: bool) -> bool {
    let affordable = |g: &Game, p: u8, cost: i8, e: CardId| !strict || affordable(g, p, cost, e);
    match c {
        GOLD => main_ok && affordable(g, p, 2, 0),
        GOLDKISS_RUM => instant_phase(phase) && !g.p[p as usize].chr[0].tapped,
        _ => false,
    }
}

pub fn ally_playable(g: &Game, p: u8, i: usize, phase: u8, _main_ok: bool, strict: bool) -> bool {
    let a = g.p[p as usize].allies[i];
    if a.status != 2 || a.tapped {
        return false;
    }
    // v3 担当 L: Hunger は Consuming Appetite の効果があるときだけ能力の種類が AA（CardDictionary.php:1176-1178）
    if a.card == BLASMOPHET_THE_INSATIABLE_HUNGER && !viserai_l::hunger_can_attack(g, p) {
        return false;
    }
    if !strict {
        // IsPlayable（CardDictionary.php:1912-1923 の Ally の特例と、最後の switch）。資源は見ない。
        return match a.card {
            CHUM_FRIENDLY_FIRST_MATE_YELLOW | ANKA_DRAG_UNDER_YELLOW => {
                (p == g.main && g.ap > 0 && ally_can_attack(g, p)) || (instant_phase(phase) && hand_has_wg(g, p))
            }
            SAWBONES_DOCK_HAND_YELLOW => (p == g.main && g.ap > 0 && ally_can_attack(g, p)) || instant_phase(phase),
            RIGGERMORTIS_YELLOW | SCOOBA_SALTY_SEA_DOG_YELLOW => phase == PH_M && g.ap > 0,
            c if v11_k3::modal(c) => (p == g.main && g.ap > 0 && ally_can_attack(g, p)) || instant_phase(phase),
            c if v11_k3::attack_only(c) => phase == PH_M && g.ap > 0,
            _ => false,
        };
    }
    match a.card {
        c if c == CHUM_FRIENDLY_FIRST_MATE_YELLOW || c == ANKA_DRAG_UNDER_YELLOW || c == SAWBONES_DOCK_HAND_YELLOW || v11_k3::modal(c) => {
            // 選べる能力が 1 つ以上あること（行き止まりの除外、TALISHAR_PROTOCOL.md §5.2）
            if !(instant_phase(phase) || (p == g.main && g.ap > 0)) {
                return false;
            }
            let mut names = ally_ability_names(g, p, a.card, true);
            if !instant_phase(phase) {
                names &= 2;
            }
            // ボタンは Ally 自身の層を積んだ後に出る（runner で確認: 層 [anka, RESUMETURN]）。CanAttack は層が
            // 2 つ以上だと偽（CardDictionary.php:1606-1610）なので、今すでに層があれば Attack は残らない。
            let mut n = g.n_layers as usize;
            if g.is_resolution_step() {
                n -= 1;
            }
            if n >= 1 {
                names &= 1;
            }
            names != 0
        }
        // 攻撃だけの Ally（能力の種類 AA。IsPlayable の最後の switch で phase == M）
        c if c == RIGGERMORTIS_YELLOW || c == SCOOBA_SALTY_SEA_DOG_YELLOW || v11_k3::attack_only(c) => {
            phase == PH_M && p == g.main && g.ap > 0 && affordable(g, p, ally_attack_cost(a.card), 0)
        }
        _ => false,
    }
}

/// BUTTONINPUT の Attack を選んだ後に払えるか（払えない Attack は行き止まりなので合法手から外す。§5.2）。
pub fn button_attack_affordable(g: &Game) -> bool {
    let p = g.current;
    let cost = if g.pend_from == F_PLAY { ally_attack_cost(g.pend_card) } else { ci(g.pend_card).cost - if g.feat & FT_LEVIA != 0 { levia::cost_reduction(g, p, g.pend_card, g.pend_from) } else { 0 } };
    affordable(g, p, cost, 0)
}

/// is_shortcut_action に CanPlayAsInstant を足したもの（legal.php LegalIsResolutionShortcut :156-157。v3: Cull）。
#[inline]
pub fn is_shortcut_action_g(g: &Game, card: CardId, from: u8) -> bool {
    is_shortcut_action(card, from) && !(g.feat & FT_VISERAI != 0 && (viserai_basic::can_play_as_instant(g, card, from) || viserai_f::can_play_as_instant(g, card, from)))
}

/// 解決ステップの近道に当たるアクション（インスタントとして出せないアクションカードと、種類 A の起動）。
pub fn is_shortcut_action(card: CardId, from: u8) -> bool {
    match from {
        F_EQUIP => false,
        F_PLAY => card == GOLD,
        _ => ci(card).ty == TY_ACTION,
    }
}

// ======================= プレイの種類 =======================
/// CanPlayAsInstant（プレイを始める前）。
pub fn can_play_as_instant(g: &Game, card: CardId, from: u8, _idx: u8) -> bool {
    match from {
        F_EQUIP => matches!(card, GRAVY_BONES_SHIPWRECKED_LOOTER | COMPASS_OF_SUNKEN_DEPTHS | DEAD_THREADS) || v11_k4::equip_is_instant(card) || levia_k3::equip_is_instant(card) || viserai_basic::equip_is_instant(card) || viserai_k5::equip_is_instant(card) || viserai_f::equip_is_instant(card),
        F_PLAY => match card {
            GOLDKISS_RUM | GATE_TO_IARATHAEL => true, // v2 K2: Gate の起動は Instant
            SAWBONES_DOCK_HAND_YELLOW => true,
            c if v11_k3::modal(c) => true,
            CHUM_FRIENDLY_FIRST_MATE_YELLOW | ANKA_DRAG_UNDER_YELLOW => hand_has_wg(g, g.current),
            _ => false,
        },
        F_HAND => (card == FEARLESS_CONFRONTATION_BLUE && fearless_ability_ok(g)) || levia_k1::modal(card) || viserai_k::modal(card) || levia_k2::is_instant_card(card) || viserai_basic::can_play_as_instant(g, card, from) || viserai_f::can_play_as_instant(g, card, from), // v2 K1: CanActivateAsInstant、K2: Instant のカード
        _ => levia_k2::is_instant_card(card) || viserai_basic::can_play_as_instant(g, card, from) || viserai_f::can_play_as_instant(g, card, from),
    }
}

/// 支払い後の CanPlayAsInstant（アクションポイントを使うかの判定）。
pub fn can_play_as_instant_paid(g: &Game, card: CardId, from: u8, idx: u8) -> bool {
    resolved_ability_type(g, card, from, idx) == AT_I || viserai_basic::can_play_as_instant(g, card, from) || viserai_f::can_play_as_instant(g, card, from) // v3: Cull（CanPlayAsInstant なら AP を使わない、NetworkingLibraries.php:3084）
}

/// GetResolvedAbilityType（手札のカードはカードの種類から A / AA）。
pub fn resolved_ability_type(g: &Game, card: CardId, from: u8, _idx: u8) -> u8 {
    let pend = g.pend_card == card && g.pend_from == from;
    match from {
        F_EQUIP => match card {
            GRAVY_BONES_SHIPWRECKED_LOOTER | COMPASS_OF_SUNKEN_DEPTHS | DEAD_THREADS => AT_I,
            c if v11_k4::equip_is_instant(c) || levia_k3::equip_is_instant(c) || viserai_basic::equip_is_instant(c) || viserai_k5::equip_is_instant(c) || viserai_f::equip_is_instant(c) => AT_I, // v2 K3: Flexors（種類 DR）、v3: Tunic、v3 K5: Snapdragon（AR）
            c if levia::is_mine(c) => levia::equip_ability_type(c), // v2: 武器は AA
            c if levia::is_weapon(c) => AT_AA, // v3: Reaping Blade
            _ => AT_A,
        },
        F_PLAY => match card {
            GOLD => AT_A,
            GOLDKISS_RUM => AT_I,
            RIGGERMORTIS_YELLOW | SCOOBA_SALTY_SEA_DOG_YELLOW => AT_AA,
            c if v11_k3::attack_only(c) => AT_AA,
            _ => {
                if pend && g.pend_ability == BTN_INSTANT {
                    AT_I
                } else if pend && g.pend_ability == BTN_ATTACK {
                    AT_AA
                } else if can_play_as_instant(g, card, from, 0) {
                    AT_I
                } else {
                    AT_AA
                }
            }
        },
        _ => {
            if (card == FEARLESS_CONFRONTATION_BLUE || levia_k1::modal(card) || viserai_k::modal(card)) && pend && g.pend_ability == BTN_INSTANT {
                return AT_I;
            }
            match ci(card).ty {
                TY_ACTION => AT_A,
                TY_ATTACK => AT_AA,
                _ => AT_NONE,
            }
        }
    }
}

pub fn default_ability(card: CardId, from: u8) -> u8 {
    if from == F_PLAY && (matches!(card, RIGGERMORTIS_YELLOW | SCOOBA_SALTY_SEA_DOG_YELLOW) || v11_k3::attack_only(card)) {
        BTN_ATTACK
    } else {
        AB_NONE
    }
}

/// このプレイは攻撃か（ability が AB_NONE なら選択前）。
pub fn is_attack_play(g: &Game, card: CardId, from: u8, ability: u8) -> bool {
    match from {
        F_PLAY => {
            if !is_ally_card(card) {
                return false;
            }
            match ability {
                BTN_ATTACK => true,
                BTN_INSTANT => false,
                _ => (matches!(card, RIGGERMORTIS_YELLOW | SCOOBA_SALTY_SEA_DOG_YELLOW) || v11_k3::attack_only(card)) || !can_play_as_instant(g, card, from, 0),
            }
        }
        F_EQUIP => levia::is_weapon(card), // v2: 武器の攻撃
        _ => {
            if ci(card).ty != TY_ATTACK {
                return false;
            }
            if card == FEARLESS_CONFRONTATION_BLUE || levia_k1::modal(card) {
                // Ability になれるのは手札からだけ（CardDictionary.php:1542）。アーセナルからは攻撃だけ
                if from != F_HAND {
                    return true;
                }
                return match ability {
                    BTN_INSTANT => false,
                    BTN_ATTACK => true,
                    // 選択前: 能力を選ぶカードは 1 回目の PlayCard では解決ステップを終えない（NetworkingLibraries.php:2772-2775）
                    _ => false,
                };
            }
            true
        }
    }
}

pub fn goes_on_chain(g: &Game, card: CardId, from: u8, ability: u8, is_block: bool) -> bool {
    if card == SHELTER_FROM_THE_STORM_RED && from == F_HAND && ability == BTN_INSTANT && !is_block {
        return false; // v3 担当 K: Shelter を能力として使った
    }
    if is_block || ci(card).ty == TY_DR {
        return true;
    }
    match from {
        F_EQUIP => levia::is_weapon(card) || levia_k3::equip_goes_on_chain(g, card), // v2: 武器の攻撃はチェインに乗る。K3: Flexors は防御として乗る
        F_PLAY => is_ally_card(card) && (ability == BTN_ATTACK || (matches!(card, RIGGERMORTIS_YELLOW | SCOOBA_SALTY_SEA_DOG_YELLOW) || v11_k3::attack_only(card))),
        _ => {
            let _ = g;
            ci(card).ty == TY_ATTACK && !((card == FEARLESS_CONFRONTATION_BLUE || levia_k1::modal(card)) && ability == BTN_INSTANT)
        }
    }
}

/// 支払う資源（CardCost / AbilityCost）。
pub fn play_cost(_g: &Game, card: CardId, from: u8, ability: u8) -> i8 {
    match from {
        F_EQUIP => {
            if card == MAGE_MASTER_BOOTS {
                1
            } else if let Some(c) = levia_k3::equip_cost(card) {
                c // v2 K3
            } else if let Some(c) = viserai_i::equip_cost(card) {
                c // v3 I: Spoiled Skull
            } else {
                if viserai::is_mine(card) { viserai::equip_cost(_g, _g.current, card) } else if family(card) == FAM_VISERAI_F { viserai_f::equip_cost(card) } else { levia::equip_cost(card) } // v2・v3
            }
        }
        F_PLAY => match card {
            GOLD => 2,
            GOLDKISS_RUM => 0,
            GATE_TO_IARATHAEL => 1, // v2 K2: AbilityCost（IARCards.php:936-938）
            _ => {
                if ability == BTN_ATTACK || (matches!(card, RIGGERMORTIS_YELLOW | SCOOBA_SALTY_SEA_DOG_YELLOW) || v11_k3::attack_only(card)) {
                    ally_attack_cost(card)
                } else {
                    v11_k3::instant_cost(card)
                }
            }
        },
        _ => {
            if card == FEARLESS_CONFRONTATION_BLUE && ability == BTN_INSTANT {
                return 0;
            }
            if let Some(c) = v11_k1::play_cost(_g, card, from) { return c; } // v1.1 K1
            if let Some(c) = levia_k1::play_cost(card, from, ability) { return c; } // v2 K1
            if let Some(c) = viserai_k2::play_cost(_g, card, from) { return c; } // v3 C: SelfCostModifier
            if let Some(c) = viserai_g::play_cost(_g, card, from) { return c; } // v3 担当 G: Usurp the Shadow Throne
            if let Some(c) = viserai_j::play_cost(_g, card) { return c; } // v3 担当 J: Sonata Fantasmia（X）
            ci(card).cost.max(0)
        }
    }
}

// ======================= 支払いの前の決定キュー =======================
/// AddPrePitchDecisionQueue: 能力の選択（BUTTONINPUT）。
pub fn add_prepitch_dq(g: &mut Game, card: CardId, from: u8, _idx: u8) {
    let p = g.current;
    if g.feat & FT_LEVIA_K2 != 0 {
        levia_k2::add_prepitch_dq(g, from, _idx); // v2 K2: 追放からプレイする許可
    }
    match from {
        F_PLAY if matches!(card, CHUM_FRIENDLY_FIRST_MATE_YELLOW | ANKA_DRAG_UNDER_YELLOW | SAWBONES_DOCK_HAND_YELLOW) || v11_k3::modal(card) => {
            let names = ally_ability_names(g, p, card, false);
            if names != 0 {
                g.add_dq(OP_ABILITYCHOICE, p, names, false);
                g.add_dq(OP_SETABILITY, p, 0, false);
            }
        }
        F_HAND if card == FEARLESS_CONFRONTATION_BLUE => {
            // GetAbilityNames: Ability（チェインに攻撃がある等）、Attack（自分のターンでチェインが空、層がこれだけ、AP あり）。
            // 層の数は RESOLUTIONSTEP の層を数えない（CardDictionary.php:1362-1364、CanAttack :1605-1609 と同じ条件）ので、
            // go again の攻撃が解決した後の解決ステップでは Ability と Attack の両方が出る（trace v11b g5232 #146）
            let mut names = 0u16;
            if fearless_ability_ok(g) {
                names |= 1;
            }
            if ally_can_attack(g, p) {
                names |= 2;
            }
            // どちらも出せないときも名前は "-" の 1 つでボタンが出て（自動で選ばれる）、SETABILITYTYPE が "-" を "Ability" と読む
            // （NetworkingLibraries.php:3576-3583、GameLogic.php:2705-2714）。CS_AbilityIndex が手札の位置に変わった後に
            // 名前を決めるので、一番下の層の Ally の攻撃が「能力」と読まれてこうなる（runner で確認、trace g1008 #198）
            if names == 0 {
                names = 1;
            }
            if names != 0 {
                g.add_dq(OP_ABILITYCHOICE, p, names, false);
                g.add_dq(OP_SETABILITY, p, 0, false);
            }
            g.add_dq(OP_C_FEARLESS_NOTEQ, p, 0, false);
            g.add_dq(OP_C_FEARLESS_DISCARD, p, 0, true);
        }
        _ if card == SKELETAL_PUPPETRY_BLUE => v11_k1::add_prepitch_dq(g, card), // v1.1 K1
        _ if viserai_k::modal(card) => viserai_k::add_prepitch_dq(g, card, from), // v3 担当 K
        F_HAND | F_ARS | F_BANISH if levia_k1::modal(card) => levia_k1::add_prepitch_dq(g, card, from), // v2 K1
        _ => {}
    }
    if g.feat & FT_VISERAI != 0 {
        viserai_j::add_prepitch_dq(g, card); // v3 担当 J: DYNPITCH（AddPrePitchDecisionQueue の後、NetworkingLibraries.php:2858-2860）
    }
}

// ======================= 支払い =======================
/// EquipPayAdditionalCosts / ItemPayAdditionalCosts / AllyPayAdditionalCosts（タップ・破壊）。
pub fn pay_zone_costs(g: &mut Game, card: CardId, from: u8, idx: u8) {
    let p = g.current;
    let pl = p as usize;
    match from {
        F_EQUIP => {
            let i = idx as usize;
            match card {
                GRAVY_BONES_SHIPWRECKED_LOOTER => {
                    g.p[pl].chr[i].tapped = true;
                    // QueueDestroyGold（Gold はどれも同じなので自動で選ばれる）
                    if let Some(k) = g.p[pl].items.find(GOLD) {
                        g.p[pl].items.remove(k);
                    }
                }
                COMPASS_OF_SUNKEN_DEPTHS | DEAD_THREADS | GOLD_BAITED_HOOK => g.p[pl].chr[i].tapped = true,
                MAGE_MASTER_BOOTS => g.destroy_character(p, i),
                CARRION_CROWN => {
                    g.destroy_character(p, i);
                    g.add_dq(OP_C_CARRION_OPTS, p, 0, false);
                    g.add_dq(OP_C_DISCARD_HAND, p, 0, true);
                }
                c => match family(c) {
                    FAM_V11_K4 => v11_k4::pay_zone_costs_equip(g, c, p, i),
                    FAM_LEVIA => levia::pay_zone_costs_equip(g, c, p, i), // v2
                    FAM_VISERAI => viserai::pay_zone_costs_equip(g, c, p, i), // v3
                    FAM_VISERAI_K5 => viserai_k5::pay_zone_costs_equip(g, c, p, i), // v3 K5
                    FAM_VISERAI_F => viserai_f::pay_zone_costs_equip(g, c, p, i), // v3 担当 F
                    FAM_VISERAI_I => viserai_i::pay_zone_costs_equip(g, c, p, i), // v3 I
                    FAM_LEVIA_K3 => levia_k3::pay_zone_costs_equip(g, c, p, i), // v2 K3
                    _ => {}
                },
            }
        }
        F_PLAY => {
            if is_ally_card(card) {
                let i = idx as usize;
                // v2 K2: Blasmophet はタップしない（AllyPayAdditionalCosts の一覧に無い。status は mode 24 で 1 のまま）
                if i < g.p[pl].n_allies as usize && !levia_k2::ally_attack_only(card) {
                    g.p[pl].allies[i].tapped = true;
                    g.p[pl].allies[i].status = 2;
                } else if card == BLASMOPHET_THE_INSATIABLE_HUNGER {
                    viserai_l::pay_hunger(g, p, i); // v3 担当 L: Consuming Appetite（TapForCost、status は 1 のまま）
                }
            } else if card == GOLD || card == GOLDKISS_RUM {
                if card == GOLDKISS_RUM {
                    g.p[pl].chr[0].tapped = true;
                }
                if let Some(k) = g.p[pl].items.find(card) {
                    g.p[pl].items.remove(k);
                }
            }
        }
        _ => {}
    }
}

/// PayAbilityAdditionalCosts: Chum・Anka の Instant は watery grave のカードを捨てる。
pub fn pay_ability_costs(g: &mut Game, card: CardId, from: u8, idx: u8) {
    if from == F_PLAY && matches!(card, CHUM_FRIENDLY_FIRST_MATE_YELLOW | ANKA_DRAG_UNDER_YELLOW) && resolved_ability_type(g, card, from, idx) == AT_I {
        let p = g.current;
        g.add_dq(OP_C_WG_OPTS, p, 0, false);
        g.add_dq(OP_C_DISCARD_HAND, p, 0, true);
    }
    v11_k3::pay_ability_costs(g, card, from, idx);
}

pub fn pay_additional_costs(_g: &mut Game, _card: CardId, _from: u8, _idx: u8) {
    v11_k1::pay_additional_costs(_g, _card); // v1.1 K1
    if _g.feat & FT_LEVIA != 0 {
        levia::pay_additional_costs(_g, _card, _from); // v2: 無作為に捨てる・墓地から 3 枚追放
    }
    if _g.feat & FT_LEVIA_K2 != 0 {
        levia_k2::pay_additional_costs(_g, _card, _from, _idx); // v2 K2
    }
    if _g.feat & FT_VISERAI != 0 {
        viserai_basic::pay_additional_costs(_g, _card, _from); // v3: Usurp
        viserai_k1::pay_additional_costs(_g, _card, _from); // v3 担当 B: Usurp
        viserai_k2::pay_additional_costs(_g, _card, _from); // v3 C: Shadow of Ursur
        viserai_k3::pay_additional_costs(_g, _card, _from); // v3 K3: Looking for a Scrap
    }
    if _g.feat & viserai_k5::FT_VISERAI_K5 != 0 {
        viserai_k5::pay_additional_costs(_g, _card, _from); // v3 K5: Reckless Swing
    }
    if _g.feat & viserai_i::FT_VISERAI_I != 0 {
        viserai_i::pay_additional_costs(_g, _card, _from, _idx); // v3 I: Spoiled Skull
    }
}

/// PlayCard の支払いの後（ブロック以外）の誘発（MainCharacterPlayCardAbilities・AuraPlayAbilities・CardPlayTrigger…、
/// NetworkingLibraries.php:3155-3165）。
pub fn card_play_triggers(g: &mut Game, card: CardId, from: u8) {
    // CS_IARGatesMadeorUsed（NetworkingLibraries.php:3103。Gate の起動）。数は snapshot_x で照合するので局の種類によらず数える
    if card == GATE_TO_IARATHAEL {
        let pl = g.current as usize;
        g.p[pl].gates = g.p[pl].gates.saturating_add(1);
    }
    if g.feat & viserai_l::FT_VISERAI_L != 0 {
        viserai_l::card_play_triggers(g, card, from); // v3 担当 L: Quicken（AuraPlayAbilities の最初のループ。Runechant より先に積む）
    }
    if g.feat & FT_VISERAI != 0 {
        viserai::on_play_counted(g, card, from); // v3: CS_NumBloodDebtAttacksPlayed（NetworkingLibraries.php:3102）
        viserai_n::card_play_triggers(g, card, from); // v3 担当 N: Runechant of Lust（AuraPlayAbilities の最初のループ。Runechant より先）
        viserai::card_play_triggers(g, card, from); // v3: Runechant（AuraPlayAbilities）
        viserai_k1::card_play_triggers(g, card, from); // v3 担当 B: Malefic（Runechant の後）と class state
        viserai_f::card_play_triggers(g, card, from); // v3 担当 F: CS_NumPlayedFromBanish・CS_NextNAAInstant を戻す
    }
}

// ======================= 解決 =======================
/// 攻撃が始まったとき（チェインの最初のカード）に「次の攻撃」系の効果を当てる。
pub fn on_attack(g: &mut Game, card: CardId, from: u8, _idx: u8) {
    let m = g.main;
    let pirate = ci(card).pirate;
    let ally_attack = from == F_PLAY && is_ally_card(card);
    let col = color(card);
    let mut k = 0;
    while k < g.n_eff as usize {
        let e = g.eff[k];
        let mut used = false;
        if e.player == m && !e.active {
            match e.id {
                E_HOOK if pirate => {
                    g.cc_hook = true;
                    if g.cc_hit_n < 8 {
                        g.cc_hit_seq |= 1 << g.cc_hit_n;
                        g.cc_hit_n += 1;
                    }
                    used = true;
                }
                E_AVAST if pirate && ally_attack => {
                    g.cc_hit_gold += 1;
                    g.cc_ga = true;
                    if g.cc_hit_n < 8 {
                        g.cc_hit_n += 1;
                    }
                    used = true;
                }
                E_LEYLINE if col == 1 => {
                    g.cc_leyline += 1;
                    used = true;
                }
                E_LEY_Y if col == 2 => {
                    g.cc_leyline += 2;
                    used = true;
                }
                E_LEY_B if col == 3 => {
                    g.cc_leyline += 3;
                    used = true;
                }
                E_GOLDKISS => {
                    g.cc_ga = true;
                    used = true;
                }
                _ => {}
            }
        }
        if used && matches!(e.id, E_LEYLINE | E_LEY_Y | E_LEY_B) {
            // Leyline は層に当たる効果（IsLayerContinuousBuff、MSTCards.php:1825）で、攻撃が始まるときに消える
            g.remove_effect_at(k);
        } else {
            if used {
                // 使った効果はリンクの終わりまで残る（CleanUpCombatEffects で消える）
                g.eff[k].active = true;
            }
            k += 1;
        }
    }
    v11_k1::on_attack(g, card, from); // v1.1 K1
    if g.feat != 0 {
        if g.feat & FT_LEVIA != 0 {
            levia::on_attack(g, card, from); // v2
        }
        if g.feat & FT_LEVIA_K1 != 0 {
            levia_k1::on_attack(g); // v2 K1: Consuming Lash
        }
        if g.feat & FT_LEVIA_K2 != 0 {
            levia_k2::on_attack(g); // v2 K2
        }
        if g.feat & FT_LEVIA_K3 != 0 {
            levia_k3::on_attack(g, card, from); // v2 K3
        }
        if g.feat & FT_VISERAI != 0 {
            viserai_k2::on_attack(g, card); // v3 C
            viserai_f::on_attack(g, card, from); // v3 担当 F: CS_NumAttackCardsAttacked・Machinations
        }
        if g.feat & viserai_k5::FT_VISERAI_K5 != 0 {
            viserai_k5::on_attack(g); // v3 K5: Consuming Strength
        }
        if g.feat & viserai_o::FT_VISERAI_O != 0 {
            viserai_o::on_attack(g, card, from); // v3 担当 O: Painful Passage
        }
    }
}

pub fn on_defense_reaction_resolve(_g: &mut Game, _card: CardId, _player: u8) {}

/// 場に出るカード（Ally、オーラ）。
pub fn resolve_permanent(g: &mut Game, card: CardId, from: u8, player: u8) {
    if from == F_PLAY || from == F_EQUIP {
        return;
    }
    let info = ci(card);
    let pl = player as usize;
    if info.sub == SUB_ALLY {
        let uid = g.new_uid();
        g.p[pl].add_ally(Ally { card, status: 2, life: info.ally_health, tapped: false, uid, power: 0 });
    } else if info.sub == SUB_AURA {
        g.p[pl].auras.push(card);
        if card == RUNEBLOOD_BARRIER_YELLOW {
            viserai_j::enters_arena(g, player); // v3 担当 J: EntersArenaAbility（CRUCards.php:1919-1921）
        }
    }
}

pub fn ally_attack_abilities(_g: &mut Game, _card: CardId, _idx: u8) {}

/// PlayAbility（カード・能力の効果）。
pub fn play_ability(g: &mut Game, l: Layer) {
    let p = l.player;
    let pl = p as usize;
    let o = 1 - p;
    match l.from {
        F_EQUIP => match l.card {
            GRAVY_BONES_SHIPWRECKED_LOOTER => {
                g.draw(p, true);
                g.add_dq(OP_C_CHOOSEHAND, p, 0, false);
                g.add_dq(OP_C_DISCARD_HAND, p, 0, true);
            }
            DEAD_THREADS => g.p[pl].res += 1,
            GOLD_BAITED_HOOK => g.add_effect(E_HOOK, p, 0),
            MAGE_MASTER_BOOTS => {
                g.p[pl].next_naa_ga = true;
                g.add_effect(E_BOOTS, p, 0);
            }
            CARRION_CROWN => {
                g.draw(p, true);
            }
            // LookAtTopCard（PEEKTOPCARD、持ち主だけ）。規則の状態は変わらない
            COMPASS_OF_SUNKEN_DEPTHS => g.kn_peek_top(p, 1),
            c => match family(c) {
                FAM_V11_K4 => v11_k4::play_ability(g, l),
                FAM_LEVIA => levia::play_ability(g, l), // v2
                FAM_LEVIA_K3 => levia_k3::play_ability(g, l), // v2 K3
                FAM_VISERAI => viserai::play_ability(g, l), // v3
                FAM_VISERAI_K5 => viserai_k5::play_ability(g, l), // v3 K5
                FAM_VISERAI_F => viserai_f::play_ability(g, l), // v3 担当 F
                FAM_VISERAI_H => viserai_h::play_ability(g, l), // v3 担当 H
                FAM_VISERAI_I => viserai_i::play_ability(g, l), // v3 I
                _ => {}
            },
        },
        F_PLAY => match l.card {
            GOLD => {
                g.draw(p, true);
            }
            GOLDKISS_RUM => {
                // SEAShared.php:954-958: AddCurrentTurnEffectNextAttack（層のステップ・チェイン中は今のリンクの後で効果になる）と
                // "goldkiss_rum-PREVENTION"（Pirate でないヒーローはアンタップできない。Gravy は Pirate なので働かない）
                if is_layer_step(g) || g.n_chain > 0 {
                    let n = g.n_eff_cc as usize;
                    if n < 4 {
                        g.eff_cc[n] = Effect { id: E_GOLDKISS, player: p, uid: 0, active: false };
                        g.n_eff_cc += 1;
                    }
                } else {
                    g.add_effect(E_GOLDKISS, p, 0);
                }
                g.add_effect(E_GOLDKISS_PREV, p, 0);
            }
            CHUM_FRIENDLY_FIRST_MATE_YELLOW if l.ability == BTN_INSTANT => {
                let i = l.idx as usize;
                let uid = if i < g.p[pl].n_allies as usize { g.p[pl].allies[i].uid } else { 0 };
                g.add_effect(E_CHUM, o, uid);
            }
            ANKA_DRAG_UNDER_YELLOW if l.ability == BTN_INSTANT => g.add_effect(E_ANKA, o, 0),
            SAWBONES_DOCK_HAND_YELLOW if l.ability == BTN_INSTANT => g.add_effect(E_SAWBONES, p, 0),
            SCOOBA_SALTY_SEA_DOG_YELLOW => {
                g.add_dq(OP_C_SCOOBA_OPTS, p, 0, true);
                g.add_dq(OP_C_SCOOBA_DO, p, 0, true);
            }
            c => match family(c) {
                FAM_V11_K3 => v11_k3::play_ability(g, l),
                FAM_LEVIA_K2 => levia_k2::play_ability(g, l), // v2 K2
                _ => {}
            },
        },
        _ => match l.card {
            AVAST_YE_BLUE => g.add_effect(E_AVAST, p, 0),
            CALL_TO_THE_GRAVE_BLUE => {
                g.add_dq(OP_C_CALL_OPTS, p, 0, false);
                g.add_dq(OP_C_CALL_DO, p, 0, true);
            }
            CHART_THE_HIGH_SEAS_BLUE => {
                g.kn_peek_top(p, 2); // 上 2 枚は本人の SETDQCONTEXT だけ（持ち主だけが見る）
                let d = &g.p[pl].deck;
                let n = d.len().min(2);
                let blue = (0..n).any(|i| color(d.c[i]) == 3);
                g.add_dq(OP_C_OK, p, 0, true);
                if blue {
                    g.add_dq(OP_C_YESNO, p, 0, false);
                    g.add_dq(OP_C_NOPASS, p, 0, true);
                    g.add_dq(OP_C_CHART_OPTS, p, 0, true);
                    g.add_dq(OP_C_CHART_DO, p, 0, true);
                    g.add_dq(OP_C_ELSE, p, 0, false);
                    g.add_dq(OP_C_CHART_DO, p, 0, true);
                } else {
                    g.add_dq(OP_C_CHART_DO, p, 0, false);
                }
            }
            GOLDEN_TIPPLE_BLUE => {
                g.add_dq(OP_C_TIPPLE_OPTS, p, 0, false);
                g.add_dq(OP_C_MZ_DISCARD, p, 0, true);
                g.add_dq(OP_C_IF_YELLOW, p, 0, true);
                g.add_dq(OP_C_DRAW, p, 0, true);
                g.add_dq(OP_C_GOLD, p, 1, true);
            }
            JITTERY_BONES_BLUE => {
                let pl_ = &g.p[pl];
                if !(pl_.hand.is_empty() && pl_.deck.is_empty()) {
                    g.add_dq(OP_C_JITTERY_OPTS, p, JITTERY_BONES_BLUE, true);
                    g.add_dq(OP_C_JITTERY_DO, p, JITTERY_BONES_BLUE, true);
                }
            }
            MURDEROUS_RABBLE_BLUE => {
                if !g.p[pl].deck.is_empty() {
                    g.kn_reveal_top(p, 1); // Deck::Reveal（公開）
                    let top = g.p[pl].deck.c[0];
                    let pv = ci(top).pitch.max(0);
                    if g.n_chain > 0 {
                        g.chain[0].pow_mod += pv;
                    }
                }
            }
            PORTSIDE_EXCHANGE_BLUE => {
                // SEAShared.php:334-342: 捨てる → 黄なら Gold → 引く（DRAW は subsequent なしで必ず）
                g.add_dq(OP_C_CHOOSEHAND, p, 0, false);
                g.add_dq(OP_C_DISCARD_HAND, p, 0, true);
                g.add_dq(OP_C_IF_YELLOW, p, 0, true);
                g.add_dq(OP_C_GOLD, p, 1, true);
                g.add_dq(OP_C_DRAW, p, 0, false);
            }
            PRISMATIC_LEYLINE_YELLOW => {
                g.add_effect(E_LEYLINE, p, 0);
                g.add_effect(E_LEY_Y, p, 0);
                g.add_effect(E_LEY_B, p, 0);
            }
            SALTWATER_SWELL_BLUE => {
                if !g.p[pl].deck.is_empty() {
                    g.kn_reveal_top(p, 1); // Deck::Reveal（公開）。青ならそのままピッチ置き場へ
                }
                if !g.p[pl].deck.is_empty() && color(g.p[pl].deck.c[0]) == 3 {
                    g.pitch_from_deck(p, 0);
                }
            }
            TIP_THE_BARKEEP_BLUE => {
                g.put_item(GOLDKISS_RUM, p, 1);
                if g.p[pl].count_gold() > 0 {
                    g.add_dq(OP_C_YESNO, p, 0, false);
                    g.add_dq(OP_C_NOPASS, p, 0, true);
                    g.add_dq(OP_C_TIP_OPTS, p, 0, true);
                    g.add_dq(OP_C_TIP_GIVE, p, 0, true);
                    g.add_dq(OP_C_TIP_GOES, p, 1, false);
                } else {
                    g.add_dq(OP_C_TIP_GOES, p, 0, false);
                }
            }
            LOAN_SHARK_YELLOW => g.put_item(GOLD, p, 2),
            BLOOD_IN_THE_WATER_RED => {
                g.add_layer(Layer { kind: LK_TRIGGER, player: p, card: BLOOD_IN_THE_WATER_RED, ..Default::default() });
            }
            // 手札・アーセナル・墓地・追放から（v11_k3 の Ally は場に出るだけで、ここでは何もしない）
            c => match family(c) {
                FAM_V11_K1 => v11_k1::play_ability(g, l), // v1.1 K1
                FAM_V11_K2 => v11_k2::play_ability(g, l), // 誘発だけのカード（is_mine_trigger）は何もしない
                FAM_V11_K4 => v11_k4::play_ability(g, l),
                FAM_LEVIA => levia::play_ability(g, l), // v2
                FAM_LEVIA_K1 => levia_k1::play_ability(g, l), // v2 K1
                FAM_LEVIA_K2 => levia_k2::play_ability(g, l), // v2 K2
                FAM_LEVIA_K3 => levia_k3::play_ability(g, l), // v2 K3
                FAM_VISERAI => viserai::play_ability(g, l), // v3
                FAM_VISERAI_K1 => viserai_k1::play_ability(g, l), // v3 担当 B
                FAM_VISERAI_K2 => viserai_k2::play_ability(g, l), // v3 C
                FAM_VISERAI_K3 => viserai_k3::play_ability(g, l), // v3 K3
                FAM_VISERAI_K5 => viserai_k5::play_ability(g, l), // v3 K5
                FAM_VISERAI_F => viserai_f::play_ability(g, l), // v3 担当 F
                FAM_VISERAI_G => viserai_g::play_ability(g, l), // v3 担当 G
                FAM_VISERAI_H => viserai_h::play_ability(g, l), // v3 担当 H
                FAM_VISERAI_L => viserai_l::play_ability(g, l), // v3 担当 L: Swing Big
                FAM_VISERAI_J => viserai_j::play_ability(g, l), // v3 担当 J
                FAM_VISERAI_O => viserai_o::play_ability(g, l), // v3 担当 O: Painful Passage
                _ => {}
            },
        },
    }
}

/// CONVERTLAYERTOABILITY 後の層の解決（ProcessAbility）。
pub fn process_ability(g: &mut Game, l: Layer) {
    g.ctx = l.card as u16; // ProcessAbility（CardLogic.php:1810）
    if levia_k1::modal(l.card) {
        return levia_k1::process_ability(g, l); // v2 K1
    }
    if viserai_k::modal(l.card) {
        return viserai_k::process_ability(g, l); // v3 担当 K
    }
    if l.card == FEARLESS_CONFRONTATION_BLUE && !g.is_resolution_step() {
        // CardLogic.php:1904: 攻撃側に -1 の効果（解決ステップ中は前の攻撃が対象なので何もしない）
        g.add_effect(E_FEARLESS, g.main, 0);
        // どの攻撃にも当たる（MPGShared.php:44）ので、今か次のリンクの終わりで消える
        let n = g.n_eff as usize;
        if n > 0 && g.eff[n - 1].id == E_FEARLESS {
            g.eff[n - 1].active = true;
        }
        g.cc_fearless += 1;
    }
}

/// 非アタックアクションを解決したとき・使ったときに go again を得るか（ResolveGoAgain）。
fn take_goldkiss(g: &mut Game, p: u8) -> bool {
    match g.eff[..g.n_eff as usize].iter().position(|e| e.id == E_GOLDKISS && e.player == p && !e.active) {
        Some(i) => {
            g.remove_effect_at(i);
            true
        }
        None => false,
    }
}

pub fn resolve_go_again(g: &mut Game, l: Layer) {
    let p = l.player;
    let pl = p as usize;
    let mut ga = false;
    if l.from == F_EQUIP || l.from == F_PLAY {
        let at = resolved_ability_type_layer(l);
        if at == AT_A {
            ga = matches!(l.card, GOLD | GOLD_BAITED_HOOK | MAGE_MASTER_BOOTS | CARRION_CROWN) || (l.from == F_EQUIP && (levia::equip_go_again(l.card) || viserai::equip_go_again(l.card) || viserai_i::equip_go_again(l.card)));
            ga = take_goldkiss(g, p) || ga;
            ga = (g.feat & FT_LEVIA != 0 && levia::take_naa_go_again(g, p)) || ga; // v2: Bloodrush Bellow の -GOAGAIN
        }
    } else {
        let info = ci(l.card);
        if info.ty == TY_ACTION || info.ty == TY_ATTACK {
            ga = info.go_again;
            if info.ty == TY_ACTION && g.p[pl].next_naa_ga {
                ga = true;
                g.p[pl].next_naa_ga = false;
                g.remove_effect(E_BOOTS, p);
            }
            if let Some(ci_) = g.p[pl].chr_slot(COMPASS_OF_SUNKEN_DEPTHS) {
                if g.p[pl].chr[ci_].status == 2 && g.p[pl].wg_played == 1 && info.watery_grave && l.from == F_GY {
                    ga = true;
                }
            }
            if info.ty == TY_ACTION {
                ga = take_goldkiss(g, p) || ga;
                ga = (g.feat & FT_LEVIA != 0 && levia::take_naa_go_again(g, p)) || ga; // v2
            }
        }
    }
    if ga && p == g.main {
        g.ap += 1;
    }
}

fn resolved_ability_type_layer(l: Layer) -> u8 {
    match l.from {
        F_EQUIP => match l.card {
            GRAVY_BONES_SHIPWRECKED_LOOTER | COMPASS_OF_SUNKEN_DEPTHS | DEAD_THREADS => AT_I,
            c if v11_k4::equip_is_instant(c) || levia_k3::equip_is_instant(c) || viserai_k5::equip_is_instant(c) => AT_I, // v2 K3: Flexors（種類 DR）、v3 K5: Snapdragon（AR）
            c if levia::is_weapon(c) => AT_AA, // v2
            _ => AT_A,
        },
        F_PLAY => match l.card {
            GOLD => AT_A,
            GOLDKISS_RUM => AT_I,
            _ => {
                if l.ability == BTN_INSTANT {
                    AT_I
                } else {
                    AT_AA
                }
            }
        },
        _ => AT_NONE,
    }
}

/// ResolveCard の行き先（チェインに乗らないカード）。
pub fn resolve_card_destination(g: &mut Game, l: Layer) {
    if l.from == F_EQUIP || l.from == F_PLAY {
        return;
    }
    let info = ci(l.card);
    if info.sub == SUB_ALLY || info.sub == SUB_AURA {
        return;
    }
    if l.card == TIP_THE_BARKEEP_BLUE || viserai_g::no_destination(l.card) {
        return; // GoesWhereAfterResolving "-"（GOESWHERE が置く。v3 担当 G: Ferryman は SpecificLogic が置く）
    }
    g.add_graveyard(l.card, l.player, false);
}

/// 防御が確定したとき（OnBlockResolveEffects）。
pub fn on_block_resolve(g: &mut Game, card: CardId, player: u8, _i: usize) {
    if card == SUNKEN_TREASURE_BLUE {
        g.add_layer(Layer { kind: LK_TRIGGER, player, card, ..Default::default() });
    }
    v11_k4::on_block_resolve(g, card, player, _i);
    if g.feat & FT_LEVIA_K3 != 0 {
        levia_k3::on_block_resolve(g, card, player, _i); // v2 K3
    }
    if g.feat & FT_VISERAI != 0 {
        viserai_basic::on_block_resolve(g, card, player); // v3: Face Purgatory
        viserai_k3::on_block_resolve(g, card, player, _i); // v3 K3: Dam the Shadowake・Overcrowded
        viserai_f::on_block_resolve(g, card, player); // v3 担当 F: CS_NumAttackCardsBlocked
        viserai_h::on_block_resolve(g, card, player, _i); // v3 担当 H: Call for Backup
    }
}

// ======================= コンバットの値 =======================
fn high_tide(g: &Game, p: u8) -> bool {
    g.p[p as usize].pitch.as_slice().iter().filter(|&&c| color(c) == 3).count() >= 2
}

pub fn attack_power(g: &Game) -> i16 {
    if g.n_chain == 0 {
        return 0;
    }
    let a = g.chain[0];
    let base = if g.feat & FT_LEVIA != 0 { levia::chain_base_power(g, a) } else { ci(a.card).power as i16 };
    let mut pow = base + a.pow_mod as i16 + g.cc_pow as i16 + g.cc_leyline as i16 - g.cc_fearless as i16;
    if a.card == CONQUEROR_OF_THE_HIGH_SEAS_RED && high_tide(g, a.player) {
        pow += 1;
    }
    pow += v11_k3::attack_power_mod(g); // v1.1 K3: Ally の +1 力カウンター
    if g.feat & FT_LEVIA_K1 != 0 {
        pow += levia_k1::attack_power_mod(g); // v2 K1: Feasting Shadowbeast
    }
    if g.feat & FT_VISERAI != 0 {
        pow += viserai_k1::attack_power_mod(g); // v3 担当 B: Swarming Gloomveil
    }
    pow
}

pub fn block_value(g: &Game, c: ChainCard) -> i16 {
    // v2: Diabolic Offering の * は levia.rs。K3: Base of the Mountain・Flexors（どれも当たらなければ印刷の値）
    let k3 = if g.feat & FT_LEVIA_K3 != 0 { levia_k3::base_block(g, c) } else { None };
    let base = match k3 {
        Some(v) => v,
        None if g.feat & FT_LEVIA != 0 => levia::base_block(g, c),
        None => ci(c.card).block.max(0) as i16,
    } + c.def_mod as i16;
    let v = if c.from == F_EQUIP {
        base + g.p[c.player as usize].chr_slot(c.card).map_or(0, |k| g.p[c.player as usize].chr[k].def_counters as i16)
    } else {
        base
    };
    // 1 枚の防御は 0 未満にならない（CoreLogic.php:258）。-2 カウンターの Gold-Baited Hook は 0（trace g2089 #518）
    v.max(0)
}

pub fn ally_damage_prevention(g: &mut Game, player: u8, i: usize, dmg: i16) -> i16 {
    // Ally へのダメージ: Sawbones の効果を後ろから順に、防いだ量がダメージに届くまで 1 つずつ使う
    // （AllyAbilities.php:289-297。ヒーローと違い選ばせない）
    let mut d = dmg;
    if ci(g.p[player as usize].allies[i].card).pirate {
        // 後ろから消す: 前から消すと残りの並び順が Talishar と変わり、後の「どの軽減を使うか」の番号がずれる
        // （policy fuzz g7247 #413、g7638 #341）
        while d > 0 && g.remove_last_effect(E_SAWBONES, player) {
            d -= 1;
        }
    }
    d
}

/// IsCombatEffectActive（今の攻撃に当たるか）を CleanUpCombatEffects のために。層に当たる効果（Leyline）は数えない。
pub fn combat_effect_active(g: &Game, e: Effect) -> bool {
    if g.n_chain == 0 {
        return false;
    }
    let a = g.chain[0];
    match e.id {
        // SEACards.php gold_baited_hook::CombatEffectActive（効果の持ち主から見た Pirate）
        E_HOOK => ci(a.card).pirate,
        // SEAShared.php:184
        E_AVAST => ci(a.card).pirate && a.from == F_PLAY && is_ally_card(a.card),
        // SEAShared.php:168,196、MPGShared.php:44
        E_GOLDKISS | E_JITTERY | E_FEARLESS => true,
        id if v11_k1::is_my_effect(id) => v11_k1::combat_effect_active(g, id), // v1.1 K1
        id if v11_k2::is_my_effect(id) => true,
        id if levia::is_my_effect(id) => levia::combat_effect_active(g, id), // v2
        id if levia_k1::is_my_effect(id) => levia_k1::combat_effect_active(g, id), // v2 K1
        id if levia_k2::is_my_effect(id) => levia_k2::combat_effect_active(id), // v2 K2
        id if levia_k3::is_my_effect(id) => levia_k3::combat_effect_active(g, e), // v2 K3
        id if viserai_basic::is_my_effect(id) => true, // v3: Gloomblade（IARCards.php:6481-6483）
        id if viserai_k1::is_my_effect(id) => viserai_k1::combat_effect_active(id), // v3 担当 B
        id if viserai_k2::is_my_effect(id) => viserai_k2::combat_effect_active(g, id), // v3 C
        id if viserai_k3::is_my_effect(id) => viserai_k3::combat_effect_active(id), // v3 K3
        id if viserai_k5::is_my_effect(id) => viserai_k5::combat_effect_active(g, id), // v3 K5
        id if viserai_f::is_my_effect(id) => viserai_f::combat_effect_active(g, id), // v3 担当 F
        id if viserai_h::is_my_effect(id) => viserai_h::combat_effect_active(id), // v3 担当 H
        id if viserai_l::is_my_effect(id) => viserai_l::combat_effect_active(g, id), // v3 担当 L
        _ => false,
    }
}

/// 効果 ID → Talishar の効果の名前（currentTurnEffects の ID）。宣言表 src/effects.rs から。
#[inline]
pub fn effect_name(id: u8) -> &'static str {
    crate::effects::NAME[id as usize]
}

/// $EffectContext の値を Talishar の文字列に（照合用）。
pub fn ctx_name(c: u16) -> &'static str {
    match c {
        0 => "-",
        CTX_WATERYGRAVE => "WATERYGRAVE",
        levia::CTX_BLOODDEBT => "BLOODDEBT", // v2
        levia_k3::CTX_INTIMIDATE => "INTIMIDATE", // v2 K3
        c if c & CTX_EFFECT != 0 => effect_name((c & 0xff) as u8), // 効果 ID は 8 ビット
        c => ci(c).id,
    }
}

/// 効果 ID → 効果の元のカード（CURRENTTURNEFFECTS の選択肢の表示・正規化入力用）。宣言表 src/effects.rs から。
#[inline]
pub fn effect_card(id: u8) -> crate::types::CardId {
    crate::effects::CARD[id as usize]
}

pub fn attack_has_go_again(g: &Game) -> bool {
    if g.n_chain == 0 {
        return false;
    }
    let a = g.chain[0];
    if g.cc_ga || g.cc_go_again {
        return true;
    }
    if a.from != F_PLAY && ci(a.card).go_again {
        return true;
    }
    if v11_k1::attack_go_again(g, a) { return true; } // v1.1 K1
    if g.feat & FT_LEVIA_K1 != 0 && levia_k1::attack_go_again(g, a) { return true; } // v2 K1: Feeding Frenzy
    if v11_k3::attack_go_again(a) {
        return true;
    }
    if g.feat & FT_VISERAI != 0 && viserai::attack_go_again(g, a) { return true; } // v3: Viserai, Usurper
    if g.feat & FT_VISERAI != 0 && viserai_k1::attack_go_again(g, a) { return true; } // v3 担当 B: Swarming・Bloodfrenzy
    if g.feat & viserai_k5::FT_VISERAI_K5 != 0 && viserai_k5::attack_go_again(g) { return true; } // v3 K5: Snapdragon
    if g.feat & FT_VISERAI != 0 && viserai_f::attack_go_again(g) { return true; } // v3 担当 F: Machinations
    if g.feat & viserai_l::FT_VISERAI_L != 0 && viserai_l::attack_go_again(g) { return true; } // v3 担当 L: Quicken・Consuming Appetite
    a.card == CONQUEROR_OF_THE_HIGH_SEAS_RED && high_tide(g, a.player) || v11_k4::attack_go_again(g, a)
}

/// ヒット時の誘発（hero = ヒーローに当たった）。
pub fn hit_effects(g: &mut Game, hero: bool) {
    if g.feat & FT_LEVIA_K1 != 0 {
        levia_k1::hit_effects(g); // v2 K1: ヒーローでも Ally でも誘発する（AnyHitTrigger）
    }
    if g.feat & viserai_l::FT_VISERAI_L != 0 {
        viserai_l::hit_effects(g); // v3 担当 L: Nourishing Emptiness（AnyHitTrigger）
    }
    if g.feat & FT_VISERAI != 0 {
        viserai_basic::hit_effects(g); // v3: Murmuring Gloomblade（AnyHitTrigger）
        viserai_k2::hit_effects(g, hero); // v3 C: 攻撃のカード自身（Open the Gate は Ally でも）
        viserai_f::hit_effects(g, hero); // v3 担当 F: Seven Sin Nebula
        viserai_g::hit_effects(g, hero); // v3 担当 G: Usurp the Shadow Throne（HeroHitTrigger）
    }
    if !hero || g.n_chain == 0 {
        return;
    }
    let m = g.main;
    let a = g.chain[0];
    if a.card == CONQUEROR_OF_THE_HIGH_SEAS_RED {
        g.add_layer(Layer { kind: LK_TRIGGER, player: m, card: a.card, ability: TR_HIT, ..Default::default() });
    }
    if g.feat & FT_VISERAI != 0 {
        viserai_k3::hit_effects(g, hero); // v3 K3: Command and Conquer（攻撃のカード自身）
    }
    // 攻撃に付いた効果のヒット時の誘発は、今ターンの効果を後ろから見て積む（NetworkingLibraries.php:2044-2050）
    // v1.1 K1: Loot the Hold / Arsenal と並びを混ぜるため、cc_hit_seq ではなく今ターンの効果（active）を後ろから見る
    if g.feat & FT_LEVIA_K2 != 0 {
        levia_k2::hit_effects(g, a); // v2 K2: Soul Harvest
    }
    if g.feat & FT_LEVIA_K3 != 0 {
        levia_k3::attack_hit_triggers(g, hero); // v2 K3: 攻撃のカード自身の命中時（Violent Gusto）
    }
    if g.feat & FT_VISERAI != 0 {
        viserai_k1::hit_effects(g, hero); // v3 担当 B: Gloomblade・Swarming の命中時
    }
    v11_k1::effect_hit_triggers(g, m);
    if g.feat & FT_VISERAI != 0 {
        viserai_k3::effect_hit_triggers(g, hero); // v3 K3: Pummel の効果
    }
    if g.feat & FT_LEVIA_K3 != 0 {
        levia_k3::buff_hit_triggers(g, hero); // v2 K3: 攻撃のバフ（Exorcism）の命中時
    }
    if g.feat & FT_VISERAI != 0 {
        viserai_g::effect_hit_triggers(g, hero); // v3 担当 G: Succumb（AddCardEffectHitTrigger、NetworkingLibraries.php:2078-2087）
    }
}

pub fn resolution_step_triggers(_g: &mut Game) {}
pub fn chain_link_resolved(_g: &mut Game) {
    if _g.feat & viserai_l::FT_VISERAI_L != 0 {
        viserai_l::chain_link_resolved(_g); // v3 担当 L: Swing Big のリンクのダメージ
    }
}

/// チェインが閉じて装備がチェインから離れるとき: Blade Break は破壊、Battleworn は -1 カウンター。
pub fn equip_leaves_chain(g: &mut Game, c: ChainCard) {
    if v11_k4::equip_leaves_chain(g, c) || (g.feat & FT_LEVIA != 0 && levia::equip_leaves_chain(g, c)) {
        return;
    }
    let info = ci(c.card);
    let Some(k) = g.p[c.player as usize].chr_slot(c.card) else { return };
    if info.blade_break {
        g.destroy_character(c.player, k);
    } else if info.battleworn {
        g.p[c.player as usize].chr[k].def_counters -= 1;
    } else if info.temper && g.p[c.player as usize].chr[k].status != 0 {
        // v2: Temper（Gauntlets of Tyrannical Rex・Savage Sash）: -1 カウンター、防御が 0 以下なら破壊（CoreLogic.php:1721-1727）
        g.p[c.player as usize].chr[k].def_counters -= 1;
        if info.block as i16 + g.p[c.player as usize].chr[k].def_counters as i16 + c.def_mod as i16 <= 0 {
            g.destroy_character(c.player, k);
        }
    }
}

/// チェインが閉じる直前（ResetCombatChainState の CombatChainCloseAbilities、Constants.php:625-637。墓地へ置く前）。
pub fn combat_chain_closing(g: &mut Game) {
    if g.feat & viserai_k5::FT_VISERAI_K5 != 0 {
        viserai_k5::combat_chain_closing(g); // v3 K5: Reach of the Abyss
    }
    if g.feat & viserai_l::FT_VISERAI_L != 0 {
        viserai_l::combat_chain_closing(g); // v3 担当 L: Swing Big（Quicken）
    }
}

pub fn combat_chain_closed(g: &mut Game) {
    if g.feat & FT_LEVIA_K3 != 0 {
        levia_k3::combat_chain_closed(g); // v2 K3: チェインが閉じると消える効果（Flexors）
    }
}

/// 終了フェイズの始まりの誘発（AuraAbilities.php:1052 Loan Shark）。
pub fn begin_end_phase_triggers(g: &mut Game) {
    let m = g.main;
    let ml = m as usize;
    if g.feat & FT_VISERAI != 0 {
        viserai::end_step(g); // v3: Usurper（MainCharacterBeginEndPhaseTriggers。オーラより先）
    }
    if g.p[ml].gold_created == 0 {
        let n = g.p[ml].auras.count(LOAN_SHARK_YELLOW);
        for _ in 0..n {
            g.add_layer(Layer { kind: LK_TRIGGER, player: m, card: LOAN_SHARK_YELLOW, ..Default::default() });
        }
    }
    if g.feat & FT_LEVIA_K2 != 0 {
        levia_k2::end_step(g); // v2 K2: Hunger の終了フェイズ（AllyBeginEndPhaseTriggers。決定キューに積む）
    }
    if g.feat & FT_BLOOD_DEBT != 0 {
        levia::begin_end_phase_triggers(g); // v2: Blood Debt（BeginEndPhaseEffectTriggers の末尾）
    }
    if g.feat & FT_LEVIA_K3 != 0 {
        levia_k3::begin_end_phase_triggers(g); // v2 K3: UndoIntimidate（EndStep でその後）
    }
}

pub fn begin_end_phase_abilities(g: &mut Game) {
    if g.feat & FT_VISERAI != 0 && g.n_eff > 0 {
        viserai_k1::begin_end_phase_effects(g); // v3 担当 B: Revel in Runeblood（BeginEndPhaseEffects）
    }
}
pub fn end_turn_abilities(g: &mut Game) {
    if g.feat & FT_LEVIA_K3 != 0 {
        levia_k3::end_turn(g); // v2 K3: 破壊予定の装備（Flexors）
    }
    if g.feat & FT_VISERAI != 0 {
        viserai_f::end_turn(g); // v3 担当 F: Spellbound Creepers（MainCharacterEndTurnAbilities）
    }
}

// ======================= 誘発の解決 =======================
pub fn process_trigger(g: &mut Game, l: Layer) {
    let p = l.player;
    let pl = p as usize;
    if l.ability == levia::TRIG_BLOOD_DEBT && l.card == 0 {
        levia::process_blood_debt(g, l); // v2
        return;
    }
    if levia_k3::is_cardless_trigger(&l) {
        levia_k3::process_trigger(g, l); // v2 K3: INTIMIDATE
        return;
    }
    // ProcessTrigger（CardLogic.php:1953）: $EffectContext = 誘発のパラメータ
    g.ctx = if l.ability == TRIG_WATERY_GRAVE { CTX_WATERYGRAVE } else { l.card as u16 };
    if l.ability == TRIG_WATERY_GRAVE {
        let gi = l.idx as usize;
        let gr = &mut g.p[pl].grave;
        if gi < gr.len() && gr.c[gi] == l.card {
            gr.set_down(gi, true);
        }
        return;
    }
    match l.card {
        RICHES_OF_TROPAL_DHANI_YELLOW => g.put_item(GOLD, p, 1),
        BACK_ALLEY_BREAKLINE_BLUE => {
            if p == g.main {
                g.ap += 1;
            }
        }
        ANKA_DRAG_UNDER_YELLOW => {
            g.add_dq(OP_C_CHOOSEHAND, p, 0, false);
            g.add_dq(OP_C_DISCARD_HAND, p, 0, true);
        }
        BLOOD_IN_THE_WATER_RED => {
            g.add_dq(OP_C_JITTERY_OPTS, p, BLOOD_IN_THE_WATER_RED, true);
            g.add_dq(OP_C_JITTERY_DO, p, BLOOD_IN_THE_WATER_RED, true);
        }
        SUNKEN_TREASURE_BLUE => {
            g.add_dq(OP_C_SUNKEN_OPTS, p, 0, false);
            g.add_dq(OP_C_SUNKEN_DO, p, 0, true);
        }
        LOAN_SHARK_YELLOW => {
            if let Some(k) = g.p[pl].auras.find(LOAN_SHARK_YELLOW) {
                g.p[pl].auras.remove(k);
                g.add_graveyard(LOAN_SHARK_YELLOW, p, false);
            }
            g.add_dq(OP_C_LOAN_OPTS, p, 0, false);
            g.add_dq(OP_C_LOAN_DISCARD, p, 0, true);
            g.add_dq(OP_C_LOAN_NOTEQ, p, 0, false);
            g.add_dq(OP_C_LOSE2, g.main, 0, true);
        }
        AVAST_YE_BLUE => g.put_item(GOLD, g.main, 1),
        GOLD_BAITED_HOOK => {
            g.add_dq(OP_C_HOOK_OPTS, p, 0, false);
            g.add_dq(OP_C_HOOK_STEAL, p, 0, true);
            g.add_dq(OP_C_ELSE, p, 0, false);
            g.add_dq(OP_C_GOLD, p, 1, true);
        }
        CONQUEROR_OF_THE_HIGH_SEAS_RED => {
            let d = g.def();
            let dl = d as usize;
            let mut n = 0;
            if g.p[dl].arsenal != 0 {
                let c = g.p[dl].arsenal;
                g.p[dl].arsenal = 0;
                g.p[dl].arsenal_up = false;
                g.kn_hand_public(d, c);
                g.add_graveyard_from(c, d, F_ARS, false); // DestroyArsenal は from "ARS"（CardSetters.php:552。v2 K2: Beast Within の誘発）
                n = 1;
            }
            if n > 0 {
                g.put_item(GOLD, g.main, n);
            }
        }
        c => match family(c) {
            FAM_V11_K1 => v11_k1::process_trigger(g, l), // v1.1 K1
            FAM_V11_K2 => v11_k2::process_trigger(g, l), // プレイだけのカード（is_mine_play）は何もしない
            FAM_V11_K3 => v11_k3::process_trigger(g, l),
            FAM_V11_K4 => v11_k4::process_trigger(g, l),
            FAM_LEVIA_K1 => levia_k1::process_trigger(g, l), // v2 K1
            FAM_LEVIA_K2 => levia_k2::process_trigger(g, l), // v2 K2
            FAM_LEVIA_K3 => levia_k3::process_trigger(g, l), // v2 K3（トークンの Vigor は誘発にならない）
            FAM_VISERAI => viserai::process_trigger(g, l), // v3: Runechant・ヒーロー
            FAM_VISERAI_K1 => viserai_k1::process_trigger(g, l), // v3 担当 B
            FAM_VISERAI_K2 => viserai_k2::process_trigger(g, l), // v3 C
            FAM_VISERAI_K3 => viserai_k3::process_trigger(g, l), // v3 K3
            FAM_VISERAI_K5 => viserai_k5::process_trigger(g, l), // v3 K5
            FAM_VISERAI_F => viserai_f::process_trigger(g, l), // v3 担当 F
            FAM_VISERAI_J => viserai_j::process_trigger(g, l), // v3 担当 J
            FAM_VISERAI_N => viserai_n::process_trigger(g, l), // v3 担当 N: Runechant of Lust
            FAM_VISERAI_G => viserai_g::process_trigger(g, l), // v3 担当 G
            FAM_VISERAI_H => viserai_h::process_trigger(g, l), // v3 担当 H
            FAM_VISERAI_L => viserai_l::process_trigger(g, l), // v3 担当 L: Nourishing Emptiness・Quicken
            _ => {}
        },
    }
}

// ======================= 決定キューの操作 =======================
fn set_opts(g: &mut Game, it: impl Iterator<Item = Opt>) {
    g.n_opts = 0;
    for o in it {
        if (g.n_opts as usize) < MAX_OPTS {
            g.opts[g.n_opts as usize] = o;
            g.n_opts += 1;
        }
    }
}

#[inline]
fn push_opt(g: &mut Game, zone: u8, idx: usize) {
    if (g.n_opts as usize) < MAX_OPTS {
        g.opts[g.n_opts as usize] = Opt::new(zone, idx as u16);
        g.n_opts += 1;
    }
}

fn prompt(g: &mut Game, phase: u8, card: CardId) -> Ret {
    g.phase = phase;
    g.prompt_card = card;
    Ret::Prompt
}

/// 選んだ MZ の手札を取り除いて捨てる。
fn discard_from_hand(g: &mut Game, p: u8, i: usize) -> CardId {
    let pl = p as usize;
    if i >= g.p[pl].hand.len() {
        return 0;
    }
    let c = g.p[pl].hand.remove(i);
    g.kn_hand_public(p, c);
    g.add_graveyard_from(c, p, F_HAND, false); // v1.1 K2: 手札から（Sea Legs が $from を見る）
    c
}

pub fn exec_op(g: &mut Game, f: Frame, last: Lr) -> Ret {
    let p = f.player;
    let pl = p as usize;
    let o = 1 - p;
    match f.op {
        OP_C_CHOOSEHAND => {
            let n = g.p[pl].hand.len();
            if n == 0 {
                return Ret::Static(Lr::Pass);
            }
            set_opts(g, (0..n).map(|i| Opt::new(Z_MYHAND, i as u16)));
            prompt(g, PH_CHOOSEHAND, 0)
        }
        OP_C_WG_OPTS | OP_C_CARRION_OPTS => {
            let wg = f.op == OP_C_WG_OPTS;
            let h = g.p[pl].hand;
            g.n_opts = 0;
            for i in 0..h.len() {
                if if wg { ci(h.c[i]).watery_grave } else { is_ally_card(h.c[i]) } {
                    push_opt(g, Z_MYHAND, i);
                }
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            prompt(g, PH_CHOOSEHAND, 0)
        }
        OP_C_DISCARD_HAND | OP_C_MZ_DISCARD | OP_C_LOAN_DISCARD => match last {
            Lr::Mz(Z_MYHAND, i) => {
                let c = discard_from_hand(g, p, i as usize);
                if f.op != OP_C_LOAN_DISCARD {
                    levia::card_discarded(g, p, c); // v2（どの局でも数える）: DISCARDCARD の CardDiscarded（Loan Shark は ADDDISCARD なので数えない）
                }
                Ret::Static(Lr::Card(c))
            }
            _ => Ret::Static(Lr::Pass),
        },
        OP_C_IF_YELLOW => match last {
            Lr::Card(c) if color(c) == 2 => Ret::Static(last),
            _ => Ret::Static(Lr::Pass),
        },
        OP_C_GOLD => {
            g.put_item(GOLD, p, f.p.max(1) as u8);
            Ret::Static(last)
        }
        OP_C_DRAW => {
            g.draw(p, true);
            Ret::Static(last)
        }
        OP_C_TIPPLE_OPTS => {
            let h = g.p[pl].hand;
            g.n_opts = 0;
            for i in 0..h.len() {
                if color(h.c[i]) == 2 {
                    push_opt(g, Z_MYHAND, i);
                }
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            prompt(g, PH_MAYCHOOSEMZ, GOLDEN_TIPPLE_BLUE)
        }
        OP_C_JITTERY_OPTS => {
            // 手札の全部と MYDECK-0。Blood in the Water はデッキが空でも MYDECK-0 を足す（CardLogic.php:3884-3895）。
            // Jittery Bones はデッキが空なら足さない（SEAShared.php:425-428）。手札もデッキも空なら何もしない（play_ability 側で判定）。
            let nh = g.p[pl].hand.len();
            let deck = dq_card(f.p) == BLOOD_IN_THE_WATER_RED || !g.p[pl].deck.is_empty();
            set_opts(g, (0..nh).map(|i| Opt::new(Z_MYHAND, i as u16)).chain(deck.then_some(Opt::new(Z_MYDECK, 0))));
            prompt(g, PH_MAYCHOOSEMZ, dq_card(f.p))
        }
        OP_C_JITTERY_DO => {
            let c = match last {
                Lr::Mz(Z_MYHAND, i) => discard_from_hand(g, p, i as usize),
                Lr::Mz(Z_MYDECK, i) => {
                    if (i as usize) < g.p[pl].deck.len() {
                        let c = g.p[pl].deck.remove(i as usize);
                        g.kn_deck_removed(p, i as usize, c, false);
                        // Back Alley Breakline の誘発は効果の元（EffectContext）が A・AA・E のときだけ（CardSetters.php:803-806）。
                        // Blood in the Water は防御リアクション（DR）なので誘発しない（trace g1002 #60）。
                        g.add_graveyard(c, p, v11_k2::is_jittery(dq_card(f.p)));
                        c
                    } else {
                        0
                    }
                }
                _ => return Ret::Static(Lr::Pass),
            };
            if c != 0 && ci(c).watery_grave {
                if v11_k2::is_jittery(dq_card(f.p)) {
                    let eid = v11_k2::jittery_effect(dq_card(f.p)); // v1.1 K2: 色違い・Restless は自分の ID の効果
                    g.add_effect(eid, p, 0);
                    // 今の攻撃に当たる（SEAShared.php:168）。リンクの終わりで消える
                    let n = g.n_eff as usize;
                    if n > 0 && g.eff[n - 1].id == eid {
                        g.eff[n - 1].active = true;
                    }
                    g.cc_ga = true;
                } else if dq_card(f.p) == BLOOD_IN_THE_WATER_RED {
                    for k in 0..g.n_chain as usize {
                        if g.chain[k].card == BLOOD_IN_THE_WATER_RED && g.chain[k].player == p {
                            g.chain[k].def_mod += 2;
                            break;
                        }
                    }
                }
            }
            Ret::Static(Lr::Card(c))
        }
        OP_C_OK => {
            g.n_opts = 0;
            prompt(g, PH_OK, CHART_THE_HIGH_SEAS_BLUE)
        }
        OP_C_YESNO => {
            g.n_opts = 0;
            prompt(g, PH_YESNO, 0)
        }
        OP_C_NOPASS => {
            if last == Lr::No {
                Ret::Static(Lr::Pass)
            } else {
                Ret::Static(Lr::Num(1))
            }
        }
        OP_C_ELSE => match last {
            Lr::Pass => Ret::Static(Lr::Num(0)),
            Lr::No => Ret::Static(Lr::No),
            _ => Ret::Static(Lr::Pass),
        },
        OP_C_CHART_OPTS => {
            let d = g.p[pl].deck;
            let n = d.len().min(2);
            g.n_opts = 0;
            for i in 0..n {
                if color(d.c[i]) == 3 {
                    push_opt(g, Z_MYDECK, i);
                }
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            prompt(g, PH_CHOOSEMZ, CHART_THE_HIGH_SEAS_BLUE)
        }
        OP_C_CHART_DO => {
            let mut rem = 2;
            if let Lr::Mz(Z_MYDECK, i) = last {
                if (i as usize) < g.p[pl].deck.len() {
                    g.pitch_from_deck(p, i as usize);
                }
                rem = 1;
            }
            let rem = rem.min(g.p[pl].deck.len());
            for _ in 0..rem {
                let c = g.p[pl].deck.remove(0);
                g.kn_deck_removed(p, 0, c, false);
                g.add_graveyard(c, p, true);
                if color(c) == 2 {
                    g.put_item(GOLD, p, 1);
                }
            }
            Ret::Static(last)
        }
        OP_C_TIP_OPTS => {
            let it = g.p[pl].items;
            g.n_opts = 0;
            for i in 0..it.len() {
                if it.c[i] == GOLD {
                    push_opt(g, Z_MYITEMS, i);
                }
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            prompt(g, PH_CHOOSEMZ, TIP_THE_BARKEEP_BLUE)
        }
        OP_C_TIP_GIVE => {
            if let Lr::Mz(Z_MYITEMS, i) = last {
                if (i as usize) < g.p[pl].items.len() {
                    let c = g.p[pl].items.remove(i as usize);
                    g.steal_item(c, o);
                }
            }
            Ret::Static(Lr::Num(1))
        }
        OP_C_TIP_GOES => {
            if last == Lr::Pass || f.p == 0 {
                g.add_graveyard(TIP_THE_BARKEEP_BLUE, p, false);
            } else {
                g.p[pl].deck.push(TIP_THE_BARKEEP_BLUE);
                g.kn_put_bottom(p);
            }
            Ret::Static(last)
        }
        OP_C_SCOOBA_OPTS => {
            let tg = g.p[o as usize].grave;
            let mg = g.p[pl].grave;
            g.n_opts = 0;
            for i in 0..tg.len() {
                if !tg.is_down(i) && color(tg.c[i]) == 2 {
                    push_opt(g, Z_THEIRGRAVE, i);
                }
            }
            for i in 0..mg.len() {
                if !mg.is_down(i) && color(mg.c[i]) == 2 {
                    push_opt(g, Z_MYGRAVE, i);
                }
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            prompt(g, PH_MAYCHOOSEMZ, SCOOBA_SALTY_SEA_DOG_YELLOW)
        }
        OP_C_SCOOBA_DO => {
            let (owner, i) = match last {
                Lr::Mz(Z_THEIRGRAVE, i) => (o, i as usize),
                Lr::Mz(Z_MYGRAVE, i) => (p, i as usize),
                _ => return Ret::Static(Lr::Pass),
            };
            let ol = owner as usize;
            if i < g.p[ol].grave.len() {
                let c = g.p[ol].grave.remove(i);
                g.p[ol].deck.push(c);
                g.kn_put_bottom(owner);
            }
            g.put_item(GOLD, p, 1);
            Ret::Static(last)
        }
        OP_C_SUNKEN_OPTS => {
            let tg = g.p[o as usize].grave;
            let mg = g.p[pl].grave;
            g.n_opts = 0;
            for i in 0..tg.len() {
                if !tg.is_down(i) {
                    push_opt(g, Z_THEIRGRAVE, i);
                }
            }
            for i in 0..mg.len() {
                if !mg.is_down(i) {
                    push_opt(g, Z_MYGRAVE, i);
                }
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            prompt(g, PH_MAYCHOOSEMZ, SUNKEN_TREASURE_BLUE)
        }
        OP_C_SUNKEN_DO => {
            let (owner, i) = match last {
                Lr::Mz(Z_THEIRGRAVE, i) => (o, i as usize),
                Lr::Mz(Z_MYGRAVE, i) => (p, i as usize),
                _ => return Ret::Static(Lr::Pass),
            };
            let ol = owner as usize;
            if i < g.p[ol].grave.len() {
                let c = g.p[ol].grave.c[i];
                g.p[ol].grave.set_down(i, true);
                if color(c) == 2 {
                    g.put_item(GOLD, p, 1);
                }
            }
            Ret::Static(last)
        }
        OP_C_LOAN_OPTS => {
            let n = g.p[pl].hand.len();
            if n == 0 {
                return Ret::Static(Lr::Pass);
            }
            set_opts(g, (0..n).map(|i| Opt::new(Z_MYHAND, i as u16)));
            prompt(g, PH_MAYCHOOSEMZ, LOAN_SHARK_YELLOW)
        }
        OP_C_LOAN_NOTEQ => {
            if last != Lr::Pass {
                Ret::Static(Lr::Pass)
            } else {
                Ret::Static(Lr::Num(1))
            }
        }
        OP_C_LOSE2 => {
            g.lose_life(p, 2);
            Ret::Static(last)
        }
        OP_C_HOOK_OPTS => {
            let it = g.p[o as usize].items;
            g.n_opts = 0;
            for i in 0..it.len() {
                if it.c[i] == GOLD {
                    push_opt(g, Z_THEIRITEMS, i);
                }
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            prompt(g, PH_CHOOSEMZ, GOLD_BAITED_HOOK)
        }
        OP_C_HOOK_STEAL => {
            if let Lr::Mz(Z_THEIRITEMS, i) = last {
                let ol = o as usize;
                if (i as usize) < g.p[ol].items.len() {
                    let c = g.p[ol].items.remove(i as usize);
                    g.steal_item(c, p);
                }
            }
            Ret::Static(Lr::Num(1))
        }
        OP_C_CALL_OPTS => {
            let n = g.p[pl].deck.len();
            if n == 0 {
                return Ret::Static(Lr::Pass);
            }
            set_opts(g, (0..n).map(|i| Opt::new(Z_MYDECK, i as u16)));
            prompt(g, PH_MAYCHOOSEDECK, CALL_TO_THE_GRAVE_BLUE)
        }
        OP_C_CALL_DO => {
            if let Lr::Mz(Z_MYDECK, i) = last {
                if (i as usize) < g.p[pl].deck.len() {
                    // 既知情報: 名前で探して取り、すぐ切り混ぜる。相手に分かるのは取ったカードの名前だけで、同じ名前のどの 1 枚
                    // （位置を知られていた方か、そうでない方か）を取ったかは分からない。先に上・下の既知の区間を
                    // 「デッキのどこかにある」へ崩してから取る（取った名前の既知を 1 つ減らす）。崩さずに取ると、エンジンが
                    // たまたま取った位置（同じ名前の先頭）が既知の区間かどうかで結果が変わり、隠れた並びが相手の観測に漏れる
                    // （tests/know_leak.rs の無作為の対局で見つけた）
                    g.kn_shuffle(p);
                    let c = g.p[pl].deck.remove(i as usize);
                    g.kn_deck_removed(p, i as usize, c, false);
                    g.add_graveyard(c, p, true);
                }
                g.shuffle_deck(p);
            }
            Ret::Static(last)
        }
        OP_C_FEARLESS_NOTEQ => {
            if last != Lr::Num(BTN_INSTANT as i16) {
                Ret::Static(Lr::Pass)
            } else {
                Ret::Static(Lr::Num(1))
            }
        }
        OP_C_FEARLESS_DISCARD => {
            g.add_graveyard(FEARLESS_CONFRONTATION_BLUE, p, false);
            for k in (0..g.n_layers as usize).rev() {
                if g.layers[k].kind == LK_CARD && g.layers[k].card == FEARLESS_CONFRONTATION_BLUE {
                    g.layers[k].kind = LK_ABILITY;
                    // 最後に見つかったもの（一番上）を書き換える（GameLogic.php:4154-4165）
                    if k == 0 || !g.layers[..k].iter().any(|l| l.kind == LK_CARD && l.card == FEARLESS_CONFRONTATION_BLUE) {
                        break;
                    } else {
                        g.layers[k].kind = LK_CARD;
                    }
                }
            }
            Ret::Static(last)
        }
        op if v11_k1::is_my_op(op) => v11_k1::exec_op(g, f, last), // v1.1 K1
        op if levia_k1::is_my_op(op) => levia_k1::exec_op(g, f, last), // v2 K1
        op if v11_k2::is_my_op(op) => v11_k2::exec_op(g, f, last),
        op if v11_k3::is_my_op(op) => v11_k3::exec_op(g, f, last),
        op if v11_k4::is_my_op(op) => v11_k4::exec_op(g, f, last),
        op if levia_k2::is_my_op(op) => levia_k2::exec_op(g, f, last), // v2 K2
        op if levia_k3::is_my_op(op) => levia_k3::exec_op(g, f, last), // v2 K3
        150..=169 => viserai::exec_op(g, f, last), // v3: Viserai の土台
        173..=181 => viserai_basic::exec_op(g, f, last), // v3 担当 A（170..=172 は v11_k2）
        op if viserai_k1::is_my_op(op) => viserai_k1::exec_op(g, f, last), // v3 担当 B
        op if viserai_k2::is_my_op(op) => viserai_k2::exec_op(g, f, last), // v3 C
        op if viserai_k3::is_my_op(op) => viserai_k3::exec_op(g, f, last), // v3 K3
        op if viserai_k5::is_my_op(op) => viserai_k5::exec_op(g, f, last), // v3 K5
        op if viserai_f::is_my_op(op) => viserai_f::exec_op(g, f, last), // v3 担当 F
        op if viserai_g::is_my_op(op) => viserai_g::exec_op(g, f, last), // v3 担当 G
        op if viserai_h::is_my_op(op) => viserai_h::exec_op(g, f, last), // v3 担当 H
        op if viserai_i::is_my_op(op) => viserai_i::exec_op(g, f, last), // v3 I
        op if viserai_k::is_my_op(op) => viserai_k::exec_op(g, f, last), // v3 担当 K
        op if viserai_j::is_my_op(op) => viserai_j::exec_op(g, f, last), // v3 担当 J
        op if viserai_n::is_my_op(op) => viserai_n::exec_op(g, f, last), // v3 担当 N
        op if viserai_o::is_my_op(op) => viserai_o::exec_op(g, f, last), // v3 担当 O
        _ => {
            debug_assert!(false, "unknown op {}", f.op);
            Ret::Static(last)
        }
    }
}

/// 不変量の確認用: どのゾーンにも無い途中のカードの枚数（Tip the Barkeep の GOESWHERE 待ち）と、
/// 墓地と層の両方に数えるカード（墓地からプレイして支払い中）の差し引き。
pub fn in_transit(g: &Game, p: u8) -> (usize, usize) {
    // 解決したカードの行き先は決定キューの後ろ（OP_GOESWHERE・Tip の OP_C_TIP_GOES）で決まるので、その間はどこにも無い
    let tip = g.dq[..g.n_dq as usize]
        .iter()
        .filter(|f| {
            f.player == p
                && (f.op == OP_C_TIP_GOES
                    || (f.op == crate::flow::OP_GOESWHERE
                        && matches!(dq_from(f.p), F_HAND | F_ARS | F_GY | F_BANISH)
                        && dq_card(f.p) != TIP_THE_BARKEEP_BLUE
                        && !viserai_g::no_destination(dq_card(f.p))))
        })
        .count();
    let gy = ((g.pend_from == F_GY || g.pend_from == F_BANISH) && g.current == p) as usize;
    let tip = tip + v11_k2::in_transit(g, p); // v1.1 K2: OPT で見ている間はデッキから取り除かれている
    let tip = tip + viserai_g::in_transit(g, p); // v3 担当 G: Ferryman
    (tip, gy)
}

/// 能力の種類を選ぶカード（GetAbilityTypes が空でない）。
pub fn is_modal(card: CardId) -> bool {
    matches!(card, CHUM_FRIENDLY_FIRST_MATE_YELLOW | ANKA_DRAG_UNDER_YELLOW | SAWBONES_DOCK_HAND_YELLOW | FEARLESS_CONFRONTATION_BLUE) || v11_k3::modal(card) || levia_k1::modal(card)
}
