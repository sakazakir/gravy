//! v1.1 のカード（担当 K2: OPT・墓地に置かれたときの誘発・ライフ回復・Jittery 系・色違い。
//! カード: 色違い 6 種（Saltwater Swell・Jittery Bones・Back Alley Breakline の赤・黄）、Restless Bones、Fiddler's Green、Sea Legs、Eye of Ophidia。
//! 仕様は docs/rules_cards_v11_a.md・docs/rules_cards_v11_b.md。根拠（Talishar の ファイル:行）は各関数のコメントに書く。
#![allow(unused_imports)]

use super::*;

// ---- 定数（K2 の範囲: E 40〜59、OP 170〜194、PH 24〜26、Z 12・13、A 16）----
/// Jittery Bones（赤）の go again（効果の名前はカード ID: SEAShared.php:439-440）
pub const E_JITTERY_RED: u8 = 40;
/// Jittery Bones（黄）の go again
pub const E_JITTERY_YELLOW: u8 = 41;
/// Restless Bones（青）の go again
pub const E_RESTLESS: u8 = 42;

/// FINDINDICES DECKTOPXREMOVE,2（デッキの上 2 枚を取り除いて選択肢にする。GameLogic.php:213-216、Deck.php:72-86）
pub const OP_C_OPT_FIND: u8 = 170;
/// OPT プロンプト（CardLogic.php:4433）
pub const OP_C_OPT_PROMPT: u8 = 171;
/// OPT の答えを置く（OptAndLog、NetworkingLibraries.php:1577-1591。パスは今の並びのまま全部上: :1762-1778）
pub const OP_C_OPT_DO: u8 = 172;

/// 選択肢のゾーン: OPT で見ているカード（デッキから取り除かれている）。Opt.idx はカード ID そのもの。
pub const Z_OPT: u8 = 12;

/// Opt で見る枚数の上限（このプールでは Eye of Ophidia の 2 だけ）。
const OPT_MAX: usize = 2;

// ---- 同じ名前のカード（色違い）----
/// Jittery Bones（3 色）と Restless Bones（SEAShared.php:410-441 の同じ case）。
#[inline]
pub fn is_jittery(c: u8) -> bool {
    matches!(c, JITTERY_BONES_BLUE | JITTERY_BONES_RED | JITTERY_BONES_YELLOW | RESTLESS_BONES_BLUE)
}

/// Back Alley Breakline（3 色。OBKCards.php:864-875,899-921）。
#[inline]
pub fn is_back_alley(c: u8) -> bool {
    matches!(c, BACK_ALLEY_BREAKLINE_BLUE | BACK_ALLEY_BREAKLINE_RED | BACK_ALLEY_BREAKLINE_YELLOW)
}

/// Saltwater Swell（3 色。SEAShared.php:860-869）。
#[inline]
pub fn is_saltwater(c: u8) -> bool {
    matches!(c, SALTWATER_SWELL_BLUE | SALTWATER_SWELL_RED | SALTWATER_SWELL_YELLOW)
}

/// Jittery 系の go again の効果 ID（効果の名前は攻撃したカードの ID: SEAShared.php:439-440）。
#[inline]
pub fn jittery_effect(c: u8) -> u8 {
    match c {
        JITTERY_BONES_RED => E_JITTERY_RED,
        JITTERY_BONES_YELLOW => E_JITTERY_YELLOW,
        RESTLESS_BONES_BLUE => E_RESTLESS,
        _ => E_JITTERY,
    }
}

#[inline]
pub fn is_my_effect(id: u8) -> bool {
    (E_JITTERY_RED..=E_RESTLESS).contains(&id)
}

pub fn effect_name(id: u8) -> &'static str {
    match id {
        E_JITTERY_RED => "jittery_bones_red",
        E_JITTERY_YELLOW => "jittery_bones_yellow",
        E_RESTLESS => "restless_bones_blue",
        _ => "?",
    }
}

pub fn effect_card(id: u8) -> u8 {
    match id {
        E_JITTERY_RED => JITTERY_BONES_RED,
        E_JITTERY_YELLOW => JITTERY_BONES_YELLOW,
        E_RESTLESS => RESTLESS_BONES_BLUE,
        _ => 0,
    }
}

// ---- プレイ時の効果（PlayAbility）----
/// play_ability の手札などからの分岐でこのファイルが受け持つカード（青の Jittery・Saltwater は v1 の分岐のまま）。
#[inline]
pub fn is_mine_play(c: u8) -> bool {
    matches!(c, JITTERY_BONES_RED | JITTERY_BONES_YELLOW | RESTLESS_BONES_BLUE | SALTWATER_SWELL_RED | SALTWATER_SWELL_YELLOW)
}

/// 色違いの Jittery / Restless と Saltwater Swell のプレイ時の効果。処理は 3 色で共通（rules_cards_v11_b.md 3.1）。
pub fn play_ability(g: &mut Game, l: Layer) {
    let p = l.player;
    let pl = p as usize;
    match l.card {
        // SEAShared.php:410-441: 手札＋MYDECK-0 → MAYCHOOSEMULTIZONE → 墓地へ → watery grave なら効果（go again）
        c if is_jittery(c) => {
            let pl_ = &g.p[pl];
            if !(pl_.hand.is_empty() && pl_.deck.is_empty()) {
                g.add_dq(OP_C_JITTERY_OPTS, p, c as u16, true);
                g.add_dq(OP_C_JITTERY_DO, p, c as u16, true);
            }
        }
        // SEAShared.php:860-869: 上を公開、上のカードが青ならピッチ（カード自身の色は見ない）
        c if is_saltwater(c) => {
            if !g.p[pl].deck.is_empty() {
                g.kn_reveal_top(p, 1);
            }
            if !g.p[pl].deck.is_empty() && color(g.p[pl].deck.c[0]) == 3 {
                g.pitch_from_deck(p, 0);
            }
        }
        _ => {}
    }
}

// ---- ピッチしたときの誘発（PitchAbility、CoreLogic.php:4047-4056）----
/// Eye of Ophidia をピッチした（手札から・デッキから（Saltwater Swell・Chart）のどちらでも Pitch → PitchAbility を通る:
/// CoreLogic.php:4768-4777）。誘発の持ち主は PitchAbility の $currentPlayer（ピッチした本人）。
#[inline]
pub fn on_pitch(g: &mut Game, player: u8, card: u8) {
    if card == EYE_OF_OPHIDIA_BLUE {
        g.add_layer(Layer { kind: LK_TRIGGER, player, card, ..Default::default() });
    }
}

// ---- 墓地に置かれたときの誘発（AddGraveyard の中、CardSetters.php:851-859）----
/// Game::add_graveyard_from から、カードを墓地に積む直前（Gravy のフラグ・Ally の数の後）に呼ばれる。
/// - Fiddler's Green: 自分の墓地に置かれたら（どこからでも）誘発（`$cardController` が空か持ち主。このエンジンの経路はすべて持ち主の墓地）。
/// - Sea Legs: `$from` に HAND を含む（手札から墓地: 捨てる・MZADDZONE MYHAND・ADDDISCARD HAND）ときだけ誘発。
#[inline]
pub fn grave_trigger(g: &mut Game, card: u8, player: u8, from: u8) {
    match card {
        FIDDLERS_GREEN_RED => g.add_layer(Layer { kind: LK_TRIGGER, player, card, ..Default::default() }),
        SEA_LEGS_YELLOW if from == F_HAND => g.add_layer(Layer { kind: LK_TRIGGER, player, card, ..Default::default() }),
        _ => {}
    }
}

// ---- 誘発の解決（ProcessTrigger）----
#[inline]
pub fn is_mine_trigger(c: u8) -> bool {
    matches!(c, BACK_ALLEY_BREAKLINE_RED | BACK_ALLEY_BREAKLINE_YELLOW | FIDDLERS_GREEN_RED | SEA_LEGS_YELLOW | EYE_OF_OPHIDIA_BLUE)
}

pub fn process_trigger(g: &mut Game, l: Layer) {
    let p = l.player;
    match l.card {
        // OBKCards.php:869-873: GainActionPoints(1, 持ち主)。青と同じ（v1 の分岐）
        BACK_ALLEY_BREAKLINE_RED | BACK_ALLEY_BREAKLINE_YELLOW => {
            if p == g.main {
                g.ap += 1;
            }
        }
        // CardLogic.php:3803-3810: 赤は 3 ライフ
        FIDDLERS_GREEN_RED => g.gain_life(p, 3),
        // CardLogic.php:3811-3813: Goldkiss Rum（トークン）を持ち主に
        SEA_LEGS_YELLOW => g.put_item(GOLDKISS_RUM, p, 1),
        // CardLogic.php:2181-2183 → Opt（CardLogic.php:4416-4435）: Opt 2
        EYE_OF_OPHIDIA_BLUE => {
            g.add_dq(OP_C_OPT_FIND, p, 2, false);
            g.add_dq(OP_C_OPT_PROMPT, p, 0, true);
            // パス（今の並びのまま）は結果が PASS なので subsequent にしない。FIND が PASS（デッキ 0 枚）なら DO は何もしない
            g.add_dq(OP_C_OPT_DO, p, 0, false);
        }
        _ => {}
    }
}

// ---- OPT ----
/// OPT の見たカード（見た順。添字 0 がデッキの一番上だったカード）。
fn opt_seen(g: &Game) -> ([u8; OPT_MAX], usize) {
    let mut c = [0u8; OPT_MAX];
    let mut n = 0;
    for o in &g.opts[..g.n_opts as usize] {
        if o.zone == Z_OPT && n < OPT_MAX {
            c[n] = o.idx;
            n += 1;
        }
    }
    (c, n)
}

/// 見たカードの並べ替え（perm 番目、同じ並びは数えない）。n ≤ 2。
fn opt_perm(seen: &[u8; OPT_MAX], n: usize, perm: usize) -> Option<[u8; OPT_MAX]> {
    match (n, perm) {
        (0 | 1, 0) => Some(*seen),
        (2, 0) => Some(*seen),
        (2, 1) if seen[0] != seen[1] => Some([seen[1], seen[0]]),
        _ => None,
    }
}

/// 行動の引数 → (並び, 上に置く枚数)。引数 = 並びの番号 × 3 + 上の枚数。
fn opt_decode(g: &Game, arg: u8) -> Option<([u8; OPT_MAX], usize, usize)> {
    let (seen, n) = opt_seen(g);
    let perm = (arg / 3) as usize;
    let split = (arg % 3) as usize;
    if split > n {
        return None;
    }
    opt_perm(&seen, n, perm).map(|c| (c, n, split))
}

/// OPT の合法手: 全部の分け方×並べ方（2 枚なら 6 通り、同名は 1 つ。パスは数えない: TALISHAR_PROTOCOL.md §5.3）。
pub fn legal_opt(g: &Game, out: &mut ActionList) {
    let (seen, n) = opt_seen(g);
    for perm in 0..2usize {
        if opt_perm(&seen, n, perm).is_none() {
            continue;
        }
        for split in 0..=n {
            out.push(Action::new(A_OPT, (perm * 3 + split) as u8));
        }
    }
}

/// 正規化入力 `{"t":"opt","top":[…],"bottom":[…]}`（top の先頭がデッキの一番上、bottom は先頭から順に下へ）。
pub fn normalize_opt(g: &Game, arg: u8) -> serde_json::Value {
    let Some((c, n, split)) = opt_decode(g, arg) else {
        return serde_json::json!({"t": "unknown"});
    };
    let top: Vec<&str> = c[..split].iter().map(|&x| ci(x).id).collect();
    let bottom: Vec<&str> = c[split..n].iter().map(|&x| ci(x).id).collect();
    serde_json::json!({"t": "opt", "top": top, "bottom": bottom})
}

/// 不変量の確認用: OPT のプロンプトの間、デッキから取り除かれて選択肢にあるカードの枚数。
pub fn in_transit(g: &Game, p: u8) -> usize {
    if g.phase == PH_OPT && g.current == p {
        opt_seen(g).1
    } else {
        0
    }
}

pub fn exec_op(g: &mut Game, f: Frame, last: Lr) -> Ret {
    let p = f.player;
    let pl = p as usize;
    match f.op {
        OP_C_OPT_FIND => {
            // Deck::Top(true, n): 上から n 枚（足りなければある分）を取り除く。0 枚なら "" → PASS
            let n = (f.p as usize).min(OPT_MAX).min(g.p[pl].deck.len());
            g.n_opts = 0;
            for _ in 0..n {
                let c = g.p[pl].deck.remove(0);
                // 既知情報: デッキの上から出たものとして扱う（デッキに戻すまで隠れたまま。下限としては正しい）
                g.kn_deck_removed(p, 0, c, false);
                push_opt(g, Z_OPT, c as usize);
            }
            if n == 0 {
                return Ret::Static(Lr::Pass);
            }
            Ret::Static(Lr::Num(n as i16))
        }
        OP_C_OPT_PROMPT => prompt(g, PH_OPT, EYE_OF_OPHIDIA_BLUE),
        OP_C_OPT_DO => {
            let (seen, n) = opt_seen(g);
            if n == 0 {
                return Ret::Static(last);
            }
            // パス = 見た順のまま全部上（NetworkingLibraries.php:1762-1778）
            let (c, split) = match last {
                Lr::Num(a) => match opt_decode(g, a as u8) {
                    Some((c, _, s)) => (c, s),
                    None => (seen, n),
                },
                _ => (seen, n),
            };
            g.n_opts = 0;
            // Deck::Opt: 上の列を上に（先頭が一番上）、下の列を順に下へ
            for i in (0..split).rev() {
                g.p[pl].deck.insert(0, c[i]);
                g.kn_put_top(p, false, true); // 持ち主だけが知る
            }
            if split < n {
                // 下に置いたものは非公開。下の既知の区間は 1 枚以上ずれて「デッキにある」だけが分かる
                let k = g.p[pl].kn.bot_pub as usize;
                let len = g.p[pl].deck.len();
                for j in len - k.min(len)..len {
                    let x = g.p[pl].deck.c[j];
                    if g.p[pl].kn.kdeck.len() < 16 {
                        g.p[pl].kn.kdeck.push(x);
                    }
                }
                g.p[pl].kn.bot_pub = 0;
                for &x in &c[split..n] {
                    g.p[pl].deck.push(x);
                }
            }
            Ret::Static(last)
        }
        _ => {
            debug_assert!(false, "unknown op {}", f.op);
            Ret::Static(last)
        }
    }
}

/// exec_op がこのファイルの操作か。
#[inline]
pub fn is_my_op(op: u8) -> bool {
    (OP_C_OPT_FIND..=OP_C_OPT_DO).contains(&op)
}
