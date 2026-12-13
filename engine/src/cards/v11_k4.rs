//! v1.1 のカード（担当 K4: 頭の装備 4 種と、High Tide・Sunken Treasure 型・回数つきのコスト軽減。
//! カード: Crown of Dominion、Tricorn of Saltwater Death、Balance of Justice、Crown of Providence、Swiftwater Sloop、Sea Floor Salvage、Give No Quarter。
//! 仕様は docs/rules_cards_v11_a.md・docs/rules_cards_v11_b.md。根拠（Talishar の ファイル:行）は各関数のコメントに書く。
//!
//! この担当が決めた共通の仕組み:
//! - 回数つきのコスト軽減: 効果 `E_GNQ` の `uid` を「残り回数」に使う（Effect に項目を足さず、他の担当の構造体リテラルと衝突しないため）。
//!   消費はプレイ時のコスト計算（flow.rs play_card_second → `cost_modifier`）、払えるかの判定は `cost_reduction`（消費しない）。
//! - アーセナルを選択肢に入れる: ゾーン `Z_MYARS`（types.rs、14）。添字は 0（アーセナルは 1 枚）。
//! - 相手の今ターンのドロー数: `Player.drawn`（CS_NumCardsDrawn。Game::draw で増え、ターンの始めに 0）。
#![allow(unused_imports)]

use super::*;

/// Give No Quarter の効果（"give_no_quarter_blue"）。`uid` = 残り回数（CardLogic.php:251-252 で 2 から）。
pub const E_GNQ: u8 = 80;

/// Sea Floor Salvage の選択肢（Sunken Treasure と同じ探索。prompt_card だけ変える）
pub const OP_K4_SALVAGE_OPTS: u8 = 220;
/// Crown of Providence: MULTIZONEINDICES MYHAND&MYARS → MAYCHOOSEMULTIZONE（CardLogic.php:66-74）
pub const OP_K4_SINK_OPTS: u8 = 221;
/// Crown of Providence: MZREMOVE → ADDBOTDECK → DRAW（CardLogic.php:71-72、2604-2605）
pub const OP_K4_SINK_DO: u8 = 222;
/// Tricorn: 手札の watery grave → MAYCHOOSEMULTIZONE（AGBCards.php:104-115）
pub const OP_K4_TRICORN_OPTS: u8 = 223;
/// Tricorn: DiscardCard → Draw（AGBCards.php:117-127）
pub const OP_K4_TRICORN_DO: u8 = 224;

#[inline]
pub fn is_mine(c: u8) -> bool {
    matches!(
        c,
        SWIFTWATER_SLOOP_RED | SEA_FLOOR_SALVAGE_BLUE | GIVE_NO_QUARTER_BLUE | CROWN_OF_PROVIDENCE | BALANCE_OF_JUSTICE | TRICORN_OF_SALTWATER_DEATH | CROWN_OF_DOMINION
    )
}

#[inline]
pub fn is_my_op(op: u8) -> bool {
    (OP_K4_SALVAGE_OPTS..=OP_K4_TRICORN_DO).contains(&op)
}

#[inline]
pub fn is_my_effect(id: u8) -> bool {
    id == E_GNQ
}

pub fn effect_name(id: u8) -> &'static str {
    match id {
        E_GNQ => "give_no_quarter_blue",
        _ => "?",
    }
}

pub fn effect_card(id: u8) -> u8 {
    match id {
        E_GNQ => GIVE_NO_QUARTER_BLUE,
        _ => 0,
    }
}

/// 照合用の効果の鍵（snapshot.rs）: `名前/プレイヤー`。回数を持つ効果（Give No Quarter）だけ `/残り回数` を足して比べる
/// （Talishar の currentTurnEffects の 4 番目。他の効果は回数 1 で比べない）。
pub fn effect_key(name: &str, player: u8, id: u8, uid: u16) -> String {
    if id == E_GNQ {
        format!("{name}/{player}/{uid}")
    } else {
        format!("{name}/{player}")
    }
}

/// Talishar の `x.effects` の 1 項目（[名前, プレイヤー, uid, 回数]）から同じ鍵を作る。
pub fn talishar_effect_key(e: &serde_json::Value) -> String {
    let name = e[0].as_str().unwrap_or("");
    let pl = e[1].as_str().unwrap_or("");
    if name == "give_no_quarter_blue" {
        let n = match &e[3] {
            serde_json::Value::String(s) => s.clone(),
            v => v.to_string(),
        };
        format!("{name}/{pl}/{n}")
    } else {
        format!("{name}/{pl}")
    }
}

// ======================= 開始時 =======================
/// Crown of Dominion: ゲーム開始時に Gold 1 枚（StartEffects.php:153-161。PUTPLAY の mainPhase = False なので
/// CS_NumGoldCreated は増えない）。runner の開始局面にもある（仕様書 b の t10・t12）。
pub fn game_start(g: &mut Game) {
    for k in 0..2 {
        if g.p[k].chr_slot(CROWN_OF_DOMINION).is_some() {
            g.p[k].items.push(GOLD);
        }
    }
}

// ======================= Swiftwater Sloop =======================
/// DoesAttackHaveGoAgain の High Tide（CoreLogic.php:2553-2561、条件 SEAShared.php:1297-1300）。力の +1 は無い（CombatChain.php:86-93）。
#[inline]
pub fn attack_go_again(g: &Game, a: ChainCard) -> bool {
    a.card == SWIFTWATER_SLOOP_RED && high_tide(g, a.player)
}

// ======================= Give No Quarter（回数つきのコスト軽減） =======================
#[inline]
fn gnq_applies(card: u8, from: u8) -> bool {
    // SubtypeContains Ally && HasWateryGrave && $from != "PLAY"（CurrentEffectAbilities.php:965-971）
    let info = ci(card);
    info.sub == SUB_ALLY && info.watery_grave && from != F_PLAY && from != F_EQUIP
}

/// CurrentEffectCostModifiers の Give No Quarter 分（NetworkingLibraries.php:2846 のプレイ時のコスト計算でだけ呼ばれる）。
/// 効果を後ろから見て、当たる効果ごとに -3 と残り回数 -1（0 で消す）。軽減が捨てられる（コスト 0 の Ally）ときも消費する（実機 s13）。
pub fn cost_modifier(g: &mut Game, card: u8, from: u8) -> i8 {
    if !gnq_applies(card, from) {
        return 0;
    }
    let p = g.current;
    let mut m = 0i8;
    let mut i = g.n_eff as usize;
    while i > 0 {
        i -= 1;
        let e = g.eff[i];
        if e.id == E_GNQ && e.player == p {
            m -= 3;
            if e.uid <= 1 {
                g.remove_effect_at(i);
            } else {
                g.eff[i].uid -= 1;
            }
        }
    }
    m
}

/// 払えるかの判定用の軽減量（消費しない）。
#[inline]
pub fn cost_reduction(g: &Game, p: u8, card: u8, from: u8) -> i8 {
    if !gnq_applies(card, from) {
        return 0;
    }
    3 * g.eff[..g.n_eff as usize].iter().filter(|e| e.id == E_GNQ && e.player == p).count() as i8
}

// ======================= Balance of Justice =======================
/// IsPlayable（CHAR）: 能力の種類 I（ActivatedAbilities.php:40）、IsPlayRestricted（CardDictionary.php:2917-2918）は
/// 「$currentPlayer の相手」の CS_NumCardsDrawn < 2 なら出せない（`$otherPlayer = 3 - $currentPlayer`、CardDictionary.php:2392）。
pub fn equip_playable(g: &Game, _p: u8, i: usize, phase: u8, _main_ok: bool, _strict: bool) -> bool {
    let e = g.p[_p as usize].chr[i];
    match e.card {
        BALANCE_OF_JUSTICE => instant_phase(phase) && g.p[(1 - g.current) as usize].drawn >= 2,
        _ => false,
    }
}

/// 装備の能力の種類が I か。
#[inline]
pub fn equip_is_instant(card: u8) -> bool {
    card == BALANCE_OF_JUSTICE
}

/// EquipPayAdditionalCosts（CharacterAbilities.php:1246 → 1303）: 自分を破壊。
pub fn pay_zone_costs_equip(g: &mut Game, card: u8, p: u8, i: usize) {
    if card == BALANCE_OF_JUSTICE {
        g.destroy_character(p, i);
    }
}

/// DestroyCharacter の `$CombatChain->Remove(GetCombatChainIndex(...))`（CoreLogic.php:2880）: 今のリンクから取り除く。
/// 見つからなければ何もしない。
pub fn remove_from_chain(g: &mut Game, player: u8, card: u8) {
    let n = g.n_chain as usize;
    if let Some(k) = (1..n).find(|&k| g.chain[k].card == card && g.chain[k].player == player && g.chain[k].from == F_EQUIP) {
        g.chain.copy_within(k + 1..n, k);
        g.chain[n - 1] = ChainCard::default();
        g.n_chain -= 1;
    }
}

/// HasPlayableCard は今のリンクのカードも IsPlayable("CC") で見る（AI/PlayerMacros.php:565-570）。ブロックに出た
/// Balance of Justice は、持ち主でないプレイヤーから見ると IsPlayRestricted が「$currentPlayer の相手」（= 持ち主）のドロー数を読む。
/// 持ち主は CHAR の列挙で数えるので、ここでは持ち主でない側だけ（コードの読み。推測を含む）。
pub fn chain_equip_playable(g: &Game, p: u8, phase: u8) -> bool {
    if !instant_phase(phase) {
        return false;
    }
    for c in &g.chain[..g.n_chain as usize] {
        if c.from == F_EQUIP && c.card == BALANCE_OF_JUSTICE && c.player != p && g.p[(1 - g.current) as usize].drawn >= 2 {
            return true;
        }
    }
    false
}

/// Guardwell（CoreLogic.php:1734-1744）: チェインを離れるとき、その時の防御値（0 未満は 0）ぶんの -1 防御カウンター。破壊はしない。
/// 処理したら true。
pub fn equip_leaves_chain(g: &mut Game, c: ChainCard) -> bool {
    if c.card != BALANCE_OF_JUSTICE {
        return false;
    }
    let pl = c.player as usize;
    if let Some(k) = g.p[pl].chr_slot(c.card) {
        if g.p[pl].chr[k].status != 0 {
            let v = block_value(g, c);
            g.p[pl].chr[k].def_counters -= v as i8;
        }
    }
    true
}

// ======================= 解決 =======================
/// PlayAbility（手札・装備）。
pub fn play_ability(g: &mut Game, l: Layer) {
    let p = l.player;
    match l.from {
        F_EQUIP => {
            // Balance of Justice: 1 枚引く（PlayAbilities.php:274-276）
            if l.card == BALANCE_OF_JUSTICE {
                g.draw(p, true);
            }
        }
        F_PLAY => {}
        _ => match l.card {
            // SEAShared.php:370-376: THEIRDISCARD&MYDISCARD → MAYCHOOSEMULTIZONE → TURNDISCARDFACEDOWN → SUNKENTREASURE
            SEA_FLOOR_SALVAGE_BLUE => {
                g.add_dq(OP_K4_SALVAGE_OPTS, p, 0, false);
                g.add_dq(OP_C_SUNKEN_DO, p, 0, true);
            }
            // SEAShared.php:598-600: 効果、残り回数 2（CardLogic.php:251-252）
            GIVE_NO_QUARTER_BLUE => g.add_effect(E_GNQ, p, 2),
            _ => {}
        },
    }
}

/// OnBlockResolveEffects: Crown of Providence（CombatChain.php:969 → 1060）・Tricorn（AGBCards.php:100-102）は層に誘発を積む。
/// 選択が無くても層と優先権は出る。
pub fn on_block_resolve(g: &mut Game, card: u8, player: u8, _i: usize) {
    if card == CROWN_OF_PROVIDENCE || card == TRICORN_OF_SALTWATER_DEATH {
        g.add_layer(Layer { kind: LK_TRIGGER, player, card, ..Default::default() });
    }
}

pub fn process_trigger(g: &mut Game, l: Layer) {
    let p = l.player;
    match l.card {
        CROWN_OF_PROVIDENCE => {
            // CardLogic.php:2603-2606 → BottomDeckMultizone（66-74）＋ DRAW
            g.add_dq(OP_K4_SINK_OPTS, p, 0, false);
            g.add_dq(OP_K4_SINK_DO, p, 0, true);
        }
        TRICORN_OF_SALTWATER_DEATH => {
            g.add_dq(OP_K4_TRICORN_OPTS, p, 0, false);
            g.add_dq(OP_K4_TRICORN_DO, p, 0, true);
        }
        _ => {}
    }
}

// ======================= 手札・アーセナルをデッキの底へ（非公開） =======================
/// 隠れたカード（手札・裏向きのアーセナル）を非公開でデッキの底へ置いた**後**の既知情報。
/// 相手はどのカードが手札を離れたか分からないので「手札にあると知られている」は「どこかにある」へ移し、
/// 底の既知の区間は 1 枚目が分からなくなるので「デッキのどこかにある」へ移す。
fn kn_hidden_to_bottom(g: &mut Game, p: u8) {
    let pl = &mut g.p[p as usize];
    let len = pl.deck.len();
    let k = &mut pl.kn;
    // 置いたカード（一番下）を除く、既知だった下の区間
    let nb = (k.bot_pub as usize).min(len.saturating_sub(1));
    for j in 0..nb {
        let c = pl.deck.c[len - 2 - j];
        // 上の既知の区間と重なっている所は上として残るので重ねて数えない
        if len - 2 - j >= k.top_pub as usize && k.kdeck.len() < 16 {
            k.kdeck.push(c);
        }
    }
    k.bot_pub = 0;
    for j in 0..k.khand.len() {
        if k.khid.len() < 16 {
            k.khid.push(k.khand.c[j]);
        }
    }
    k.khand.clear();
}

/// 手札の i 枚目をデッキの底へ（非公開。ログ「A card was put on the bottom of the deck.」だけ）。K1 の Sink Below と同じ動き。
pub fn put_hand_card_on_bottom(g: &mut Game, p: u8, i: usize) -> u8 {
    let pl = p as usize;
    if i >= g.p[pl].hand.len() {
        return 0;
    }
    let c = g.p[pl].hand.remove(i);
    g.p[pl].deck.push(c);
    kn_hidden_to_bottom(g, p);
    c
}

/// アーセナルのカードをデッキの底へ。裏向きなら非公開、表向き（全員が見ている）なら公開の下として数える。
pub fn put_arsenal_card_on_bottom(g: &mut Game, p: u8) -> u8 {
    let pl = p as usize;
    let c = g.p[pl].arsenal;
    if c == 0 {
        return 0;
    }
    let up = g.p[pl].arsenal_up;
    g.p[pl].arsenal = 0;
    g.p[pl].arsenal_up = false;
    g.p[pl].deck.push(c);
    if up {
        g.kn_put_bottom(p);
    } else {
        kn_hidden_to_bottom(g, p);
    }
    c
}

// ======================= 決定キューの操作 =======================
pub fn exec_op(g: &mut Game, f: Frame, last: Lr) -> Ret {
    let p = f.player;
    let pl = p as usize;
    match f.op {
        OP_K4_SALVAGE_OPTS => {
            let r = super::exec_op(g, Frame { op: OP_C_SUNKEN_OPTS, ..f }, last);
            if let Ret::Prompt = r {
                g.prompt_card = SEA_FLOOR_SALVAGE_BLUE;
            }
            r
        }
        OP_K4_SINK_OPTS => {
            // MYHAND-0..n、MYARS-0 の順。空なら MULTIZONEINDICES が PASS（以降の依存するステップが飛ぶ）
            let n = g.p[pl].hand.len();
            g.n_opts = 0;
            for i in 0..n {
                push_opt(g, Z_MYHAND, i);
            }
            if g.p[pl].arsenal != 0 {
                push_opt(g, Z_MYARS, 0);
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            prompt(g, PH_MAYCHOOSEMZ, CROWN_OF_PROVIDENCE)
        }
        OP_K4_SINK_DO => {
            match last {
                Lr::Mz(Z_MYHAND, i) => {
                    put_hand_card_on_bottom(g, p, i as usize);
                }
                Lr::Mz(Z_MYARS, _) => {
                    put_arsenal_card_on_bottom(g, p);
                }
                _ => return Ret::Static(Lr::Pass),
            }
            g.draw(p, true);
            Ret::Static(last)
        }
        OP_K4_TRICORN_OPTS => {
            let h = g.p[pl].hand;
            g.n_opts = 0;
            for i in 0..h.len() {
                if ci(h.c[i]).watery_grave {
                    push_opt(g, Z_MYHAND, i);
                }
            }
            if g.n_opts == 0 {
                return Ret::Static(Lr::Pass);
            }
            prompt(g, PH_MAYCHOOSEMZ, TRICORN_OF_SALTWATER_DEATH)
        }
        OP_K4_TRICORN_DO => {
            let Lr::Mz(Z_MYHAND, i) = last else { return Ret::Static(Lr::Pass) };
            let i = i as usize;
            if i < g.p[pl].hand.len() {
                // DiscardCard（手札から墓地。$from = HAND）
                let c = g.p[pl].hand.remove(i);
                g.kn_hand_public(p, c);
                g.add_graveyard_from(c, p, F_HAND, false);
                g.draw(p, true);
            }
            Ret::Static(last)
        }
        _ => Ret::Static(last),
    }
}
