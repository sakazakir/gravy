//! v1.1 のカード（担当 K3: Ally 6 種。
//! カード: Oysten, Heart of Gold、Wailer Humperdinck、Swabbie、Chowder, Hearty Cook、Moray le Fay、Limpit, Hop-a-long。
//! 仕様は docs/rules_cards_v11_a.md・docs/rules_cards_v11_b.md。根拠（Talishar の ファイル:行）は各関数のコメントに書く。
//!
//! 共通の仕組み（この担当が決めたもの）:
//! - Ally の破壊の順: `Game::destroy_ally`（flow.rs）が、取り除いた直後・墓地に置く前に `ally_destroyed` を呼ぶ
//!   （Talishar の DestroyAlly は AllyDestroyedAbility → RemoveAllyEffects → AllyAddGraveyard（WATERYGRAVE の誘発）の順。AllyAbilities.php:87-107）。
//!   ほかの担当は `destroy_ally(player, i)` を呼ぶだけでよい（名前と引数は v1 のまま）。
//! - Ally の +1 力カウンター: `Ally.power`（Talishar の AllyPieces の piece 9）。攻撃力に足すのは `attack_power_mod` の 1 か所
//!   （cards/mod.rs の attack_power から呼ぶ。CoreLogic.php:106-114）。照合は snapshot_x の allies の 5 番目。
//! - 誘発の順番（ORDERTRIGGERS）の選択肢の鍵: `order_key`。WATERYGRAVE の誘発はカードではなく文字列 "WATERYGRAVE" が鍵
//!   （CardSetters.php:876-878 の AddLayer の第 3 引数）なので、層のカードが Oysten でも Oysten の死亡時誘発と別の鍵になる。
#![allow(unused_imports)]

use super::*;

// ---- 定数（K3 の範囲: OP 195〜219、TR 30〜39）----
pub const OP_C_MORAY_OPTS: u8 = 195; // MULTIZONEINDICES MYALLY&THEIRALLY → CHOOSEMULTIZONE
pub const OP_C_MORAY_SET: u8 = 196; // SETLAYERTARGET（Moray の層の対象に選んだ Ally の uid）
/// 誘発の層の ability: Oysten の死亡時の誘発（AllyAbilities.php:211-213）
pub const TR_OYSTEN: u8 = 30;
/// ORDERTRIGGERS の選択肢で WATERYGRAVE の誘発を表す鍵（カード ID の範囲の外。types::MAX_CARD_ID より大きく、選択肢の添字の 12 ビットに収まる）
pub const ORDER_KEY_WG: CardId = 0xFFE;

#[inline]
pub fn is_mine(c: CardId) -> bool {
    family(c) == FAM_V11_K3 // data/card_family.txt の [v11_k3]
}

/// 攻撃だけの Ally（能力の種類 AA。Riggermortis・Scooba と同じ扱い）。
/// IsPlayRestricted の同じ case（CardDictionary.php:3186-3197）、能力の種類 AA（SEAShared.php:24,26,27、AGBShared.php:8）。
#[inline]
pub fn attack_only(c: CardId) -> bool {
    matches!(c, OYSTEN_HEART_OF_GOLD_YELLOW | WAILER_HUMPERDINCK_YELLOW | SWABBIE_YELLOW | LIMPIT_HOP_A_LONG_YELLOW) || super::levia_k2::ally_attack_only(c) // v2 K2: Blasmophet（トークン）
}

/// Instant と Attack を選ぶ Ally（Sawbones と同じ組。GetAbilityTypes "I,AA" CardDictionary.php:1259,1262、
/// 名前 :1501-1514、可否 :1917-1922）。
#[inline]
pub fn modal(c: CardId) -> bool {
    matches!(c, CHOWDER_HEARTY_COOK_YELLOW | MORAY_LE_FAY_YELLOW)
}

/// 攻撃のコスト（SEAAbilityCost、SEAShared.php:63-80。Oysten は AGBAbilityCost に無いので 0）。
pub fn attack_cost(c: CardId) -> i8 {
    match c {
        WAILER_HUMPERDINCK_YELLOW => 6,
        SWABBIE_YELLOW => 2,
        LIMPIT_HOP_A_LONG_YELLOW => 1,
        _ => 0,
    }
}

/// Instant のコスト（Moray は {r}: SEAShared.php:77。Chowder は 0）。
#[inline]
pub fn instant_cost(c: CardId) -> i8 {
    if c == MORAY_LE_FAY_YELLOW {
        1
    } else {
        0
    }
}

/// BUTTONINPUT で Instant を選んだ後に払えるか（Moray の {r}。払えない Instant は P で詰むので合法手から外す。TALISHAR_PROTOCOL.md §5.2）。
pub fn button_instant_affordable(g: &Game) -> bool {
    g.pend_from != F_PLAY || affordable(g, g.current, instant_cost(g.pend_card), 0)
}

/// Limpit の攻撃は go again（SEAAbilityHasGoAgain SEAShared.php:89、HasGoAgain CardDictionary.php:1137 は $from == "ATTACK" のときだけ。
/// 手札・墓地から Ally として出すときは go again なし（実機 t18））。
#[inline]
pub fn attack_go_again(a: ChainCard) -> bool {
    a.from == F_PLAY && a.card == LIMPIT_HOP_A_LONG_YELLOW
}

/// 攻撃している Ally の +1 力カウンター（CoreLogic.php:106-114: 攻撃が Ally なら AttackUniqueID の Ally の piece 9 を足す）。
/// v1 の Ally も含めてここで足す（力カウンターを置けるのは Moray だけだが、置く先はどの Ally でもよい）。
#[inline]
pub fn attack_power_mod(g: &Game) -> i16 {
    let a = g.chain[0];
    if a.from != F_PLAY {
        return 0;
    }
    let me = &g.p[a.player as usize];
    let i = a.idx as usize;
    if i < me.n_allies as usize && me.allies[i].card == a.card {
        me.allies[i].power as i16
    } else {
        0
    }
}

/// PlayAbility（SEAShared.php:447-450 Chowder、:468-478 Moray）。層の能力が Instant のときだけ。
pub fn play_ability(g: &mut Game, l: Layer) {
    if l.ability != BTN_INSTANT {
        return;
    }
    match l.card {
        // GainHealth(1, $currentPlayer)
        CHOWDER_HEARTY_COOK_YELLOW => g.gain_life(l.player, 1),
        // 対象の Ally（uid で探す。場を離れていたら何もしない: Classes/Allies.php:104-107）に +1 力カウンター。
        // uid は両者で通し番号なので、どちらの Ally かは uid だけで決まる（MYALLY/THEIRALLY の区別は不要）
        MORAY_LE_FAY_YELLOW => {
            if l.target != 0 {
                for pl in 0..2 {
                    if let Some(i) = g.p[pl].ally_index_uid(l.target) {
                        g.p[pl].allies[i].power = g.p[pl].allies[i].power.saturating_add(1);
                        break;
                    }
                }
            }
        }
        _ => {}
    }
}

/// PayAbilityAdditionalCosts（NetworkingLibraries.php:3963-3971）: Moray の Instant は支払いの後に対象の Ally を選ぶ。
pub fn pay_ability_costs(g: &mut Game, card: CardId, from: u8, idx: u8) {
    if from == F_PLAY && card == MORAY_LE_FAY_YELLOW && resolved_ability_type(g, card, from, idx) == AT_I {
        let p = g.current;
        g.add_dq(OP_C_MORAY_OPTS, p, 0, false);
        g.add_dq(OP_C_MORAY_SET, p, 0, true);
    }
}

/// AllyDestroyedAbility（AllyAbilities.php:195-217）: Oysten は持ち主の誘発を積む（解決で Gold）。
/// destroy_ally（flow.rs）が Ally を取り除いた直後、墓地に置く（WATERYGRAVE を積む）前に呼ぶ。
#[inline]
pub fn ally_destroyed(g: &mut Game, player: u8, a: Ally) {
    if a.card == OYSTEN_HEART_OF_GOLD_YELLOW {
        g.add_layer(Layer { kind: LK_TRIGGER, player, card: a.card, ability: TR_OYSTEN, ..Default::default() });
    }
}

/// ProcessTrigger（CardLogic.php:3975-3977）: Oysten の誘発は持ち主に Gold（PutItemIntoPlayForPlayer、NumGoldCreated も増える）。
pub fn process_trigger(g: &mut Game, l: Layer) {
    if l.card == OYSTEN_HEART_OF_GOLD_YELLOW && l.ability == TR_OYSTEN {
        g.put_item(GOLD, l.player, 1);
    }
}

/// ORDERTRIGGERS の選択肢の鍵（DefaultTriggerOrderCardIDs は層のカード = AddLayer の第 3 引数。WATERYGRAVE は文字列）。
#[inline]
pub fn order_key(l: &Layer) -> crate::types::CardId {
    if l.ability == TRIG_WATERY_GRAVE {
        ORDER_KEY_WG
    } else if l.ability == super::levia::TRIG_BLOOD_DEBT && l.card == 0 {
        super::levia::ORDER_KEY_BD // v2: "BLOODDEBT"
    } else if super::levia_k3::is_cardless_trigger(l) {
        super::levia_k3::ORDER_KEY_INT // v2 K3: "INTIMIDATE"
    } else if super::viserai_n::is_usurped_layer(l) {
        super::viserai_n::ORDER_KEY_USURPED // v3 担当 N: "USURPED"
    } else {
        l.card
    }
}

/// 鍵 → 正規化入力の文字列。
pub fn order_key_name(k: CardId) -> &'static str {
    if k == ORDER_KEY_WG {
        "WATERYGRAVE"
    } else if k == super::levia::ORDER_KEY_BD {
        "BLOODDEBT" // v2
    } else if k == super::levia_k3::ORDER_KEY_INT {
        "INTIMIDATE" // v2 K3
    } else if k == super::viserai_n::ORDER_KEY_USURPED {
        "runechant_of_lust_yellow-USURPED" // v3 担当 N（DefaultTriggerOrderCardIDs の USURPED の層の名前）
    } else {
        ci(k).id
    }
}

/// Moray の対象の選択か（選択肢を Ally のスロットで区別する: 自分の Ally は A_ALLY、相手の Ally は A_TARGET の 1+スロット）。
/// 同じカードの Ally が 2 体いても別の入力になる（Talishar の正規化入力は slot つき）。
#[inline]
pub fn is_ally_slot_prompt(g: &Game) -> bool {
    (g.phase == PH_CHOOSEMZ && g.n_dq > 0 && g.dq[0].op == OP_C_MORAY_SET) || super::levia_k2::is_unique_prompt(g) // v2 K2: Unique の規則
}

/// Moray の選択の合法手。
pub fn ally_slot_moves(g: &Game, out: &mut ActionList) {
    for o in &g.opts[..g.n_opts as usize] {
        if o.zone() == Z_MYALLY {
            out.push(Action::new(A_ALLY, o.idx() as u8));
        } else {
            out.push(Action::new(A_TARGET, 1 + o.idx() as u8));
        }
    }
}

pub fn exec_op(g: &mut Game, f: Frame, last: Lr) -> Ret {
    let p = f.player;
    let pl = p as usize;
    let o = (1 - p) as usize;
    match f.op {
        OP_C_MORAY_OPTS => {
            // MULTIZONEINDICES "MYALLY&THEIRALLY": 自分の全部の Ally（タップ済み・Moray 自身を含む）→ 相手の全部の Ally
            g.n_opts = 0;
            for i in 0..g.p[pl].n_allies as usize {
                push_opt(g, Z_MYALLY, i);
            }
            for i in 0..g.p[o].n_allies as usize {
                push_opt(g, Z_THEIRALLY, i);
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            prompt(g, PH_CHOOSEMZ, MORAY_LE_FAY_YELLOW)
        }
        OP_C_MORAY_SET => {
            let uid = match last {
                Lr::Mz(Z_MYALLY, i) if (i as usize) < g.p[pl].n_allies as usize => g.p[pl].allies[i as usize].uid,
                Lr::Mz(Z_THEIRALLY, i) if (i as usize) < g.p[o].n_allies as usize => g.p[o].allies[i as usize].uid,
                _ => return Ret::Static(last),
            };
            // SETLAYERTARGET: 一番上の Moray の層（GameLogic.php の SETLAYERTARGET は層を上から探す）
            for k in 0..g.n_layers as usize {
                let l = g.layers[k];
                if l.kind == LK_CARD && l.card == MORAY_LE_FAY_YELLOW && l.player == p && l.from == F_PLAY {
                    g.layers[k].target = uid;
                    break;
                }
            }
            Ret::Static(last)
        }
        _ => {
            debug_assert!(false, "unknown K3 op {}", f.op);
            Ret::Static(last)
        }
    }
}

#[inline]
pub fn is_my_op(op: u8) -> bool {
    // v3 K3（担当 D）: 使っているのは 195・196 だけ。214..=219 は viserai_k3 が使う（前は 195..=219 を取っていた）
    (OP_C_MORAY_OPTS..=OP_C_MORAY_SET).contains(&op)
}
