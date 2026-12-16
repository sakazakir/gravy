//! v3（Viserai 対 Levia）3 回目の担当 K: Haunting Rendition（赤）、Shelter from the Storm（赤）。
//! Sinspeaker Gloomblade（赤）の追放からの攻撃時の誘発 MaySearchDeck（カードの他の処理は viserai_k1）。
//! 未実装（implemented = false のまま）: Painful Passage（engine/TODO.md）。
//!
//! 根拠（Talishar、コミット b34ad12b）は各関数のコメントに ファイル:行 で書く。
//! 番号の割り当て（/tmp/vk/COMMON3.md）: DQ の操作 OP_ 16..=19・6..=9、効果 E_ 236..=245、フェイズ PH 38・39（使っていない）。
//!
//! どちらも手札から「能力（Instant）」として使えるカード（Fearless Confrontation・levia_k1::modal と同じ形）:
//! AddPrePitchDecisionQueue で能力の種類を決め（SETABILITYTYPE…）、能力なら DISCARDCARD HAND → CONVERTLAYERTOABILITY で
//! 自分を墓地に置き、層を "ABILITY" にする（NetworkingLibraries.php:3687-3692、3706-3722）。解決（ProcessAbility）で今ターンの
//! 「ダメージを防ぐ効果」を置く（CardLogic.php:1852-1854、1864-1866）。効果は PROCESSDAMAGEPREVENTION の選択肢（A_EFFECT）。
#![allow(unused_imports)]

use super::*;

pub use crate::effects::viserai_k::*; // 今ターンの効果の ID（E_*）は宣言表 src/effects.rs

// ---- 決定キューの操作（16..=19）----
/// SETABILITYTYPEABILITY / SETABILITYTYPEDEFENSEREACTION の前半: 能力の添字（p）をそのまま結果にする
pub const OP_VK_STATIC: u8 = 16;
/// DISCARDCARD HAND-<card> → CONVERTLAYERTOABILITY（p = カード。GameLogic.php:1160-1164、4154-4165）
pub const OP_VK_DISCARD: u8 = 17;
/// MaySearchDeck の BUTTONINPUT "Search,No_search"（CardSetters.php:1036-1043）
pub const OP_VK_SEARCH_PROMPT: u8 = 18;
/// MAYSEARCHDECK（GameLogic.php:3663-3684）: Runechant はデッキに無いので一致なし → デッキを見せて（MULTISHOWCARDSDECK）切り直す
pub const OP_VK_SEARCH_DO: u8 = 19;
/// SHUFFLEDECK
pub const OP_VK_SHUFFLE: u8 = 6;

/// MULTISHOWCARDSDECK（デッキを見せる。入力は OK = パスだけ。NetworkingLibraries.php:1721）
pub const PH_VK_SHOWDECK: u8 = 38;
/// 誘発の引数（Layer.ability）: Sinspeaker の ATTACKTRIGGER
pub const TR_VK_SINSPEAK: u8 = 236;
/// Search / No_search のボタン（BTN_MINE・BTN_THEIRS と同じ値。プロンプトのカードで区別する）
pub const BTN_SEARCH: u8 = 2;
pub const BTN_NO_SEARCH: u8 = 3;

#[inline]
pub fn is_my_op(op: u8) -> bool {
    (16..=19).contains(&op) || op == OP_VK_SHUFFLE
}

#[inline]
pub fn is_my_effect(id: u8) -> bool {
    id == E_HAUNT || id == E_SHELTER
}

/// 手札から能力として使うカード（種類 "B,I"・"I,DR"。CardDictionary.php:1253-1254）。
#[inline]
pub fn modal(c: CardId) -> bool {
    matches!(c, HAUNTING_RENDITION_RED | SHELTER_FROM_THE_STORM_RED)
}

// ======================= 合法手 =======================
/// CanPlayAsInstant（CoreLogic.php:2173-2176）: 手札からなら Instant として使える。
#[inline]
pub fn can_play_as_instant(card: CardId, from: u8) -> bool {
    from == F_HAND && modal(card)
}

/// IsPlayable のこのモジュールの分。手札からは Instant を出せるフェイズならいつでも（コスト 0: CardDictionary.php:674-676、
/// Shelter の能力は AbilityCost の既定 0）。手札以外: Haunting Rendition（"B"）は出せない、Shelter は普通の防御リアクション（None）。
pub fn hand_playable(_g: &Game, _p: u8, c: CardId, phase: u8, _main_ok: bool, from: u8, _strict: bool) -> Option<bool> {
    if !modal(c) {
        return None;
    }
    if from == F_HAND {
        return Some(super::instant_phase(phase));
    }
    if c == HAUNTING_RENDITION_RED {
        return Some(false);
    }
    None
}

/// GetAbilityNames の Shelter の "Defense Reaction"（CardDictionary.php:1444-1457 の 90 行目付近）: 防御側で、連鎖があり、
/// IsReactionPhase、攻撃の対象がヒーロー、防御リアクションの制限（Corrupt / Command and Conquer）が無いとき。
fn shelter_dr_ok(g: &Game, p: u8) -> bool {
    p == g.def()
        && g.n_chain > 0
        && g.is_reaction_phase()
        && g.is_hero_attack_target()
        && !viserai_k2::dr_blocked(g, SHELTER_FROM_THE_STORM_RED)
        && !viserai_k3::dr_blocked(g)
}

/// AddPrePitchDecisionQueue（NetworkingLibraries.php:3687-3692、3706-3722）。
pub fn add_prepitch_dq(g: &mut Game, card: CardId, from: u8) {
    let p = g.current;
    match card {
        HAUNTING_RENDITION_RED => {
            // SETABILITYTYPEABILITY → PASSPARAMETER → DISCARDCARD → CONVERTLAYERTOABILITY
            g.add_dq(OP_VK_STATIC, p, BTN_INSTANT as u16, false);
            g.add_dq(OP_SETABILITY, p, 0, false);
            g.add_dq(OP_VK_DISCARD, p, card as u16, true);
        }
        SHELTER_FROM_THE_STORM_RED => {
            if from == F_HAND {
                if shelter_dr_ok(g, p) {
                    // "Ability,Defense Reaction" の BUTTONINPUT → SETABILITYTYPE（Defense Reaction は添字 1 = BTN_ATTACK の位置）
                    g.add_dq(OP_ABILITYCHOICE, p, 3, false);
                } else {
                    g.add_dq(OP_VK_STATIC, p, BTN_INSTANT as u16, false); // SETABILITYTYPEABILITY
                }
            } else {
                g.add_dq(OP_VK_STATIC, p, BTN_ATTACK as u16, false); // SETABILITYTYPEDEFENSEREACTION
            }
            g.add_dq(OP_SETABILITY, p, 0, false);
            g.add_dq(OP_C_FEARLESS_NOTEQ, p, 0, false); // NOTEQUALPASS "Ability"
            g.add_dq(OP_VK_DISCARD, p, card as u16, true);
        }
        _ => {}
    }
}

/// ボタンの名前（Shelter の 2 つ目は "Defense_Reaction"、Sinspeaker の "Search"・"No_search"）。
#[inline]
pub fn button_label(g: &Game, b: u16) -> Option<&'static str> {
    if let Some(l) = super::viserai_o::button_label(g, b) {
        return Some(l); // v3 担当 O: Painful Passage の "buff"・"go_again"
    }
    if g.prompt_card == SINSPEAKER_GLOOMBLADE_RED && (b == BTN_SEARCH as u16 || b == BTN_NO_SEARCH as u16) {
        return Some(if b == BTN_SEARCH as u16 { "Search" } else { "No_search" });
    }
    (g.pend_card == SHELTER_FROM_THE_STORM_RED && b == BTN_ATTACK as u16).then_some("Defense_Reaction")
}

// ======================= Sinspeaker Gloomblade =======================
/// PlayAbility（IARCards.php:1079-1082）: 追放からプレイしたら ATTACKTRIGGER。
pub fn sinspeaker_play(g: &mut Game, l: Layer) {
    if l.card == SINSPEAKER_GLOOMBLADE_RED && l.from == F_BANISH {
        g.add_layer(Layer { kind: LK_TRIGGER, player: l.player, card: l.card, ability: TR_VK_SINSPEAK, ..Default::default() });
    }
}

/// ProcessAttackTrigger（IARCards.php:1088-1090）: MaySearchDeck（Runechant を探す。CanRevealCards を妨げる効果はこのプールに無い）。
pub fn sinspeaker_trigger(g: &mut Game, l: Layer) {
    g.add_dq(OP_VK_SEARCH_PROMPT, l.player, 0, false);
    g.add_dq(OP_VK_SEARCH_DO, l.player, 0, true);
}

/// GetResolvedAbilityType: 能力を選んだら "I"。
#[inline]
pub fn is_instant_play(g: &Game, card: CardId) -> bool {
    modal(card) && g.pend_card == card && g.pend_ability == BTN_INSTANT
}

pub fn exec_op(g: &mut Game, f: Frame, last: Lr) -> Ret {
    let p = f.player;
    match f.op {
        OP_VK_STATIC => Ret::Static(Lr::Num(f.p as i16)),
        OP_VK_SEARCH_PROMPT => {
            g.n_opts = 0;
            for b in [BTN_SEARCH, BTN_NO_SEARCH] {
                g.opts[g.n_opts as usize] = Opt::new(0, b as u16);
                g.n_opts += 1;
            }
            g.prompt_card = SINSPEAKER_GLOOMBLADE_RED;
            g.phase = PH_BUTTON;
            Ret::Prompt
        }
        OP_VK_SEARCH_DO => {
            if last == Lr::Num(BTN_SEARCH as i16) {
                // 一致なし: FINDINDICES DECKTOPXINDICES → DECKCARDS → MULTISHOWCARDSDECK（デッキが空なら PASS で飛ぶ）→ SHUFFLEDECK（sub なし）
                g.prepend_dq(OP_VK_SHUFFLE, p, 0, false);
                if !g.p[p as usize].deck.is_empty() {
                    g.n_opts = 0;
                    g.prompt_card = SINSPEAKER_GLOOMBLADE_RED;
                    g.phase = PH_VK_SHOWDECK;
                    return Ret::Prompt;
                }
            }
            Ret::Static(last)
        }
        OP_VK_SHUFFLE => {
            g.shuffle_deck(p);
            Ret::Static(last)
        }
        OP_VK_DISCARD => {
            let card = f.p as CardId;
            g.add_graveyard_from(card, p, F_HAND, false);
            // CONVERTLAYERTOABILITY（GameLogic.php:4154-4165）: そのカードの層のうち一番上のものを能力にする
            if let Some(k) = (0..g.n_layers as usize).find(|&k| g.layers[k].kind == LK_CARD && g.layers[k].card == card) {
                g.layers[k].kind = LK_ABILITY;
            }
            Ret::Static(last)
        }
        _ => Ret::Static(last),
    }
}

// ======================= 解決 =======================
/// ProcessAbility（CardLogic.php:1852-1854: "haunting_rendition_red-2"、1864-1866: "shelter_from_the_storm_red-3"）。
/// Haunting の uid = 残りの軽減量。Shelter の uid = 名前の数（下位 8 ビット）| 残りの回数 NumUses << 8
/// （CurrentTurnEffectUses、CardDictionary.php:1444 で 3）。
pub fn process_ability(g: &mut Game, l: Layer) {
    match l.card {
        HAUNTING_RENDITION_RED => g.add_effect(E_HAUNT, l.player, 2),
        SHELTER_FROM_THE_STORM_RED => g.add_effect(E_SHELTER, l.player, 3 | 3 << 8),
        _ => {}
    }
}

// ======================= ダメージを防ぐ =======================
/// GetDamagePreventionIndices の量 > 0 か（CurrentEffectAbilities.php:1098-1100: Haunting は残りの量、:1109-1111: Shelter は
/// NumUses が名前の数と等しい = このダメージでまだ使っていないとき 1）。
#[inline]
pub fn usable(e: &Effect) -> bool {
    match e.id {
        E_SHELTER => (e.uid & 0xff) == (e.uid >> 8),
        _ => true,
    }
}

/// PROCESSDAMAGEPREVENTION で効果 i を使う（CurrentEffectDamagePrevention）。防いだ量を返す。
/// - Haunting（CurrentEffectAbilities.php:1367-1375）: 残りの量まで防ぐ。使う前の残りが 2 なら Runechant を作る。尽きたら消える
/// - Shelter（:1387-1393）: 1 防いで NumUses を 1 減らす。0 になったら消える
pub fn prevent(g: &mut Game, i: usize, dmg: i16) -> i16 {
    let e = g.eff[i];
    match e.id {
        E_HAUNT => {
            let left = e.uid as i16;
            let d = dmg.min(left);
            if left == 2 {
                viserai::play_runechant(g, e.player, 1);
            }
            if left - d <= 0 {
                g.remove_effect_at(i);
            } else {
                g.eff[i].uid = (left - d) as u16;
            }
            d
        }
        _ => {
            let uses = (e.uid >> 8) - 1;
            if uses == 0 {
                g.remove_effect_at(i);
            } else {
                g.eff[i].uid = (e.uid & 0xff) | uses << 8;
            }
            1
        }
    }
}

/// FinalizeDamage の終わり（CoreLogic.php:885-898）: ダメージを受けた人の Shelter の名前の数を NumUses に合わせる（次のダメージでまた使える）。
pub fn finalize_damage(g: &mut Game, p: u8) {
    for e in g.eff[..g.n_eff as usize].iter_mut() {
        if e.id == E_SHELTER && e.player == p && (e.uid & 0xff) == (e.uid >> 8) + 1 {
            e.uid = (e.uid >> 8) | (e.uid & 0xff00);
        }
    }
}

/// 照合用の効果の名前（"haunting_rendition_red-2"・"shelter_from_the_storm_red-3"）。
pub fn effect_name(id: u8, uid: u16) -> Option<String> {
    match id {
        E_HAUNT => Some(format!("haunting_rendition_red-{uid}")),
        E_SHELTER => Some(format!("shelter_from_the_storm_red-{}", uid & 0xff)),
        _ => None,
    }
}

/// 選び分けの鍵（Game::opt_class_key）: 名前（量・名前の数）で分ける。
#[inline]
pub fn class_key(e: &Effect) -> u32 {
    let n = if e.id == E_SHELTER { e.uid & 0xff } else { e.uid };
    e.id as u32 | (n as u32) << 8
}
