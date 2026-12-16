//! v3 担当 N（4 回目）: Runechant of Lust 黄（family は FAM_VISERAI_N）。
//!
//! Runechant of Lust（IARCards.php:732-766、共通部分は runechant_of の 533-578）は Instant の Aura（コスト 0）で、IsRunechant が真
//! （AuraAbilities.php:1935-1940）。そのため Talishar の「Runechant」を数える・選ぶ・壊す所（SearchAurasForCard("runechant")・
//! CountAura("runechant")・DestroyAllThisAura("runechant")）は全部このカードも含む。一方 AuraPlayAbilities の Runechant の
//! 秘術ダメージの誘発（case "runechant"、AuraAbilities.php:1527-1531）と CS_NumRunechantsCreated（PlayAura の NameOverride と
//! isToken、AuraAbilities.php:145-149）はトークンだけ。
//!
//! 影響する所（このプール）:
//! - 数（viserai::num_runechants = NumRunechants）: Rune Gate（NetworkingLibraries.php:2631、CoreLogic.php:3688-3693）・
//!   Grasp of the Arknight のコスト（ARCShared.php:17）・Arknight Descendancy（IARCards.php:5586-5588）・Usurp の有無
//!   （IARShared.php:25-26）・Revel in Runeblood（CurrentEffectAbilities.php:2296-2298）・Runeblood Barrier（CRUCards.php:1929）。
//!   AuraPlayAbilities の Runechant の誘発はトークンだけ（viserai::num_runechant_tokens）。
//! - Usurp の選択肢（IARShared.php:22-59）: (持ち主, カード ID) ごとに 1 つ（最初の位置）。トークンと Lust があれば 2 つで
//!   ChooseMultiZone を聞く（`OP_N_USURP_OPTS`）。UsurpAwait（:61-76）は選んだオーラの誘発の層を打ち消し（Lust なら DESTROY の層）、
//!   オーラを壊し（Lust なら DESTROYED の誘発）、UsurpedEffect（Lust: "USURPED" の誘発 = Runechant を 1 つ作る）。
//! - 自分の誘発（runechant_of、IARCards.php:542-573）: 行動フェイズの始め（AuraBeginningActionPhaseAbilities、AuraAbilities.php:910-925。
//!   手番のオーラを後ろから）と、攻撃アクションを（起動でなく）プレイしたとき（PermanentPlayAbility。AuraPlayAbilities の最初のループで
//!   後ろから = Runechant の誘発より先に積む）に DESTROY の誘発。解決でこのオーラを壊す。壊れたとき（DestroyEffect、どの理由でも）
//!   DESTROYED の誘発で Runechant を 1 つ作る。
//! - 誘発の層のカードは "runechant_of_lust_yellow"（DESTROY・DESTROYED）と "USURPED"（UsurpedEffect の層は parameter と
//!   additionalCosts を入れ替えて積む。CardLogic.php:1956-1960。誘発の順番の鍵も "USURPED" = `ORDER_KEY_USURPED`）。
//!
//! 層の uid は持たない: DESTROY の解決は「最初の Lust」を壊す（どれも同じカードなので、並びは同じ。Talishar は uid で引く）。
//!
//! 根拠（Talishar、/tmp/Talishar_n のコミット b34ad12b）は各関数のコメントに ファイル:行 で書く。
//! 番号（/tmp/vk/COMMON4.md）: OP 135..=139・129。

use super::*;
use super::levia_k3::Z_K3;

/// Usurp の選択肢（IARShared.php:25-55）: 1 つなら選ばずに（PASSPARAMETER）、2 つ以上なら ChooseMultiZone。
pub const OP_N_USURP_OPTS: u8 = 135;

/// 誘発の層の Layer.ability（card = Runechant of Lust）
pub const TR_N_DESTROY: u8 = 1;
pub const TR_N_DESTROYED: u8 = 2;
/// UsurpedEffect の層（Talishar の層のカードは "USURPED"）
pub const TR_N_USURPED: u8 = 3;

/// 誘発の順番（ORDERTRIGGERS）の鍵 "USURPED"（types::MAX_CARD_ID より大きく 12 ビットに収まる）
pub const ORDER_KEY_USURPED: CardId = 0xFFB;

#[inline]
pub fn is_my_op(op: u8) -> bool {
    op == OP_N_USURP_OPTS
}

/// IsRunechant（AuraAbilities.php:1935-1940）: トークンの Runechant か、IsRunechant が真のカード（このプールは Lust だけ）。
#[inline]
pub fn is_runechant(c: CardId) -> bool {
    c == RUNECHANT || c == RUNECHANT_OF_LUST_YELLOW
}

/// 層が "USURPED" の誘発か（順番の鍵・照合の層の名前）。
#[inline]
pub fn is_usurped_layer(l: &Layer) -> bool {
    l.card == RUNECHANT_OF_LUST_YELLOW && l.ability == TR_N_USURPED
}

#[inline]
fn add_trig(g: &mut Game, p: u8, ab: u8) {
    g.add_layer(Layer { kind: LK_TRIGGER, player: p, card: RUNECHANT_OF_LUST_YELLOW, ability: ab, ..Default::default() });
}

/// IsPlayable: 手札・アーセナルから Instant（CanPlayInstant の M・A・D・INSTANT、CardDictionary.php:1936）。コスト 0。
/// 追放からは共通の判定（許可が要る）。
pub fn hand_playable(g: &Game, p: u8, c: CardId, phase: u8, from: u8, strict: bool) -> Option<bool> {
    let _ = (g, p, strict);
    match c {
        RUNECHANT_OF_LUST_YELLOW if from == F_HAND || from == F_ARS => Some(matches!(phase, PH_M | PH_A | PH_D | PH_INSTANT)),
        _ => None,
    }
}

/// PermanentPlayAbility（IARCards.php:551-555）: 起動でない（IsActivated、CardDictionary.php:3422-3427）攻撃アクションのプレイで、
/// 手番の Lust を後ろから見て DESTROY の誘発。AuraPlayAbilities の最初のループ（AuraAbilities.php:1495-1504）なので
/// Runechant の誘発（ループの後に積む）より先。
pub fn card_play_triggers(g: &mut Game, card: CardId, from: u8) {
    let p = g.current;
    if g.p[p as usize].auras.find(RUNECHANT_OF_LUST_YELLOW).is_none() {
        return;
    }
    if ci(card).ty != TY_ATTACK || from == F_PLAY || from == F_EQUIP || resolved_ability_type(g, card, from, 0) != AT_AA {
        return;
    }
    let a = g.p[p as usize].auras;
    for i in (0..a.len()).rev() {
        if a.c[i] == RUNECHANT_OF_LUST_YELLOW {
            add_trig(g, p, TR_N_DESTROY);
        }
    }
}

/// BeginningActionPhaseAbility（IARCards.php:546-549）: DESTROY の誘発（viserai_j::start_action_phase のオーラのループから）。
#[inline]
pub fn begin_action_phase(g: &mut Game, p: u8) {
    add_trig(g, p, TR_N_DESTROY);
}

/// DestroyEffect（AuraDestroyAbility、AuraAbilities.php:544-550 → IARCards.php:542-544）: オーラを壊したときに呼ぶ。
#[inline]
pub fn on_destroyed(g: &mut Game, p: u8, c: CardId) {
    if c == RUNECHANT_OF_LUST_YELLOW {
        add_trig(g, p, TR_N_DESTROYED);
    }
}

/// DestroyAura（AuraAbilities.php:494-540）: 位置 i のオーラを壊す（トークンは消え、カードは墓地へ）。
pub fn destroy_at(g: &mut Game, p: u8, i: usize) -> CardId {
    let pl = p as usize;
    if i >= g.p[pl].auras.len() {
        return 0;
    }
    super::viserai_k1::on_aura_removed(g, p, i);
    let c = g.p[pl].auras.remove(i);
    if ci(c).ty != TY_TOKEN {
        g.add_graveyard(c, p, false);
    }
    on_destroyed(g, p, c);
    c
}

/// ProcessTrigger（IARCards.php:560-573・760-765）。
pub fn process_trigger(g: &mut Game, l: Layer) {
    let p = l.player;
    match l.ability {
        // DESTROY: FindCardUID のオーラを壊す（uid の代わりに最初の Lust）
        TR_N_DESTROY => {
            if let Some(k) = g.p[p as usize].auras.find(RUNECHANT_OF_LUST_YELLOW) {
                destroy_at(g, p, k);
            }
        }
        // DESTROYED: PlayAura("runechant")。USURPED（IARCards.php:760-761）: PlayAura("runechant")
        TR_N_DESTROYED | TR_N_USURPED => viserai::play_runechant(g, p, 1),
        _ => {}
    }
}

/// Usurp の選択肢（IARShared.php:25-47）: 自分の IsRunechant のオーラを位置の順に、カード ID ごとに最初の 1 つ。
/// このプールの相手（Levia）は Runechant を持たない（THEIRAURAS の分は無い）。
fn runechant_choices(g: &Game, p: u8) -> (usize, [u16; 2]) {
    let a = &g.p[p as usize].auras;
    let mut idx = [0u16; 2];
    let mut n = 0usize;
    let (mut tok, mut lust) = (false, false);
    for i in 0..a.len() {
        let c = a.c[i];
        let seen = if c == RUNECHANT { &mut tok } else if c == RUNECHANT_OF_LUST_YELLOW { &mut lust } else { continue };
        if !*seen {
            *seen = true;
            idx[n] = i as u16;
            n += 1;
        }
    }
    (n, idx)
}

/// RunechantIndicesAwait（IARShared.php:3-20）の選択肢を opts に入れる（Runeblood Barrier の支払い）。数を返す。
pub fn push_runechant_opts(g: &mut Game, p: u8) -> usize {
    let (n, idx) = runechant_choices(g, p);
    g.n_opts = 0;
    for &i in &idx[..n] {
        push_opt(g, Z_K3, i as usize);
    }
    n
}

/// UsurpAwait（IARShared.php:61-76）の前半: 選んだ IsRunechant のオーラ（last = Lr::Mz(Z_K3, 位置)）の誘発の層を打ち消し
/// （Stack::FindCardSourceUID → Negate）、壊し（DestroyEffect）、UsurpedEffect。奪ったら true。
pub fn usurp_do(g: &mut Game, p: u8, last: Lr) -> bool {
    let Lr::Mz(Z_K3, i) = last else { return false };
    let i = i as usize;
    let pl = p as usize;
    if i >= g.p[pl].auras.len() {
        return false;
    }
    let c = g.p[pl].auras.c[i];
    if !is_runechant(c) {
        return false;
    }
    // 誘発は後ろのオーラから積むので、最初の位置のオーラの誘発は層の上の方にある
    let n = g.n_layers as usize;
    if let Some(j) = (0..n).find(|&j| {
        let l = g.layers[j];
        matches!(l.kind, LK_TRIGGER | LK_PRETRIGGER) && l.player == p && l.card == c && (c == RUNECHANT || l.ability == TR_N_DESTROY)
    }) {
        g.layers.copy_within(j + 1..n, j);
        g.n_layers -= 1;
    }
    destroy_at(g, p, i);
    if c == RUNECHANT_OF_LUST_YELLOW {
        // UsurpedEffect（IARCards.php:557-559）: AddLayer("TRIGGER", 持ち主, "USURPED", "-", カード)
        add_trig(g, p, TR_N_USURPED);
    }
    true
}

pub fn exec_op(g: &mut Game, f: Frame, last: Lr) -> Ret {
    let p = f.player;
    match f.op {
        OP_N_USURP_OPTS => {
            let (n, idx) = runechant_choices(g, p);
            match n {
                0 => Ret::Static(Lr::Pass),
                1 => Ret::Static(Lr::Mz(Z_K3, idx[0])),
                _ => {
                    g.n_opts = 0;
                    for &i in &idx[..n] {
                        push_opt(g, Z_K3, i as usize);
                    }
                    prompt(g, PH_CHOOSEMZ, RUNECHANT_OF_LUST_YELLOW)
                }
            }
        }
        _ => Ret::Static(last),
    }
}
