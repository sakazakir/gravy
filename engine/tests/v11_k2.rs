//! v1.1 担当 K2 のカードのテスト（色違い 6 種、Restless Bones、Fiddler's Green、Sea Legs、Eye of Ophidia）。
//! 期待値は Talishar（b34ad12b）で確かめた挙動: 仕様書（docs/rules_cards_v11_a.md・_b.md）の実機確認の番号か、
//! K2 の記録（/tmp/agentK2/tr*、seed 42000〜）・局面を作った並走（lock2.py、mods/eye.py・grave.py）で一致を見たもの。
//! 局面の作り方は tests/fixes.rs と同じ（両者 Gravy、装備 1 Carrion Crown、2 Dead Threads、3 Hook、4 Boots、5 Compass）。

use gravy_engine::cards::v11_k2::*;
use gravy_engine::cards_gen::*;
use gravy_engine::config::SideConfig;
use gravy_engine::game::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};

fn side(hand: &[CardId], deck: &[CardId]) -> SideConfig {
    SideConfig {
        hero: GRAVY_BONES_SHIPWRECKED_LOOTER,
        equip: vec![CARRION_CROWN, DEAD_THREADS, GOLD_BAITED_HOOK, MAGE_MASTER_BOOTS, COMPASS_OF_SUNKEN_DEPTHS],
        hand: hand.to_vec(),
        deck: deck.to_vec(),
        life: None,
        ..Default::default()
    }
}

fn fill(d: &[CardId]) -> Vec<CardId> {
    let mut v = d.to_vec();
    while v.len() < 20 {
        v.push(MURDEROUS_RABBLE_BLUE);
    }
    v
}

/// p1 が先手で M にいる局面。デッキは 20 枚まで Murderous Rabble で埋める。
fn setup(h1: &[CardId], h2: &[CardId], d1: &[CardId], d2: &[CardId]) -> Game {
    setup_raw(h1, h2, &fill(d1), &fill(d2))
}

/// デッキを埋めない版（デッキ 0・1 枚の局面用）。
fn setup_raw(h1: &[CardId], h2: &[CardId], d1: &[CardId], d2: &[CardId]) -> Game {
    let c = Config { p: [side(h1, d1), side(h2, d2)], first: 0, turn: 1 };
    Game::new(&c, 7)
}

fn legal(g: &Game) -> Vec<Action> {
    let mut l = ActionList::default();
    g.legal(&mut l);
    l.as_slice().to_vec()
}

#[track_caller]
fn act(g: &mut Game, a: Action) {
    let l = legal(g);
    assert!(l.contains(&a), "合法でない: kind {} arg {}（phase {} 合法手 {:?}）", a.kind(), a.arg(), phase_name(g.phase),
        l.iter().map(|x| (x.kind(), x.arg())).collect::<Vec<_>>());
    g.step(a);
}

fn hand(c: CardId) -> Action {
    Action::with_card(A_HAND, c)
}
const PASS: Action = Action::PASS;

/// 指定のフェイズ・プレイヤーに来るまでパス（パスが無ければ先頭の手）を続ける。
#[track_caller]
fn pass_until(g: &mut Game, phase: u8, player: u8) {
    for _ in 0..200 {
        if g.phase == phase && g.current == player {
            return;
        }
        if g.is_over() {
            break;
        }
        let l = legal(g);
        let a = if l.contains(&PASS) { PASS } else { l[0] };
        g.step(a);
    }
    panic!("{} p{} に届かない（今 {} p{}）", phase_name(phase), player + 1, phase_name(g.phase), g.current + 1);
}

/// 層が空になり p1 の M に戻るまでパスする。
fn settle(g: &mut Game) {
    for _ in 0..50 {
        if g.n_layers == 0 && g.phase == PH_M && g.current == 0 {
            return;
        }
        let l = legal(g);
        let a = if l.contains(&PASS) { PASS } else { l[0] };
        g.step(a);
    }
}

fn opt_args(g: &Game) -> Vec<u16> {
    legal(g).iter().filter(|a| a.kind() == A_OPT).map(|a| a.arg()).collect()
}

fn norm(g: &Game, a: Action) -> String {
    g.normalize(a).to_string()
}

// ======================= Eye of Ophidia（OPT） =======================

/// Eye をピッチ → 層に TRIGGER → 両者パス → OPT。聞いている間、見た 2 枚はデッキから除かれる（rules_cards_v11_a.md s5、
/// CardLogic.php:4429-4433・GameLogic.php:213-216）。合法手は 6 通り（パスは数えない）。上 [2 枚目]・下 [1 枚目] で並ぶ。
#[test]
fn eye_opt_two_cards() {
    let mut g = setup(&[SALTWATER_SWELL_RED, EYE_OF_OPHIDIA_BLUE], &[], &[CHART_THE_HIGH_SEAS_BLUE, PORTSIDE_EXCHANGE_BLUE], &[]);
    let n0 = g.p[0].deck.len();
    act(&mut g, hand(SALTWATER_SWELL_RED));
    // 手札が Eye だけなので強制ピッチ（自動）。Eye の誘発が Saltwater Swell の層の上に積まれる
    assert_eq!(g.p[0].pitch.as_slice(), &[EYE_OF_OPHIDIA_BLUE]);
    assert_eq!(g.layers[0].kind, LK_TRIGGER);
    assert_eq!(g.layers[0].card, EYE_OF_OPHIDIA_BLUE);
    pass_until(&mut g, PH_OPT, 0);
    assert_eq!(g.p[0].deck.len(), n0 - 2, "OPT の間は 2 枚がデッキから除かれる");
    let args = opt_args(&g);
    assert_eq!(args.len(), 6);
    assert!(!legal(&g).contains(&PASS), "OPT のパスは数えない（TALISHAR_PROTOCOL.md §5.3）");
    let a = Action::new(A_OPT, 4); // 並び 1（入れ替え）× 3 + 上 1 枚
    assert_eq!(norm(&g, a), r#"{"bottom":["chart_the_high_seas_blue"],"t":"opt","top":["portside_exchange_blue"]}"#);
    act(&mut g, a);
    let d = &g.p[0].deck;
    assert_eq!(d.len(), n0);
    assert_eq!(d.c[0], PORTSIDE_EXCHANGE_BLUE);
    assert_eq!(d.c[d.len() - 1], CHART_THE_HIGH_SEAS_BLUE);
    // 持ち主だけが上のカードを知る
    assert!(g.p[0].kn.top_own >= 1 && g.p[0].kn.ktop[0] == PORTSIDE_EXCHANGE_BLUE);
    assert_eq!(g.p[0].kn.top_pub, 0);
    assert!(g.kn_check().is_ok());
}

/// 同じカード 2 枚なら並べ替えは 1 通りだけ数える（上 2・上 1 下 1・下 2 の 3 通り）。
#[test]
fn eye_opt_same_cards_dedup() {
    let mut g = setup(&[SALTWATER_SWELL_RED, EYE_OF_OPHIDIA_BLUE], &[], &[], &[]);
    act(&mut g, hand(SALTWATER_SWELL_RED));
    pass_until(&mut g, PH_OPT, 0);
    assert_eq!(opt_args(&g), vec![0, 1, 2]);
}

/// デッキ 1 枚: 1 枚だけ見て、選択肢 1 つでも OPT を聞く（上か下の 2 通り）。lock2.py mods/eye.py の並走で Talishar も 2 通り。
#[test]
fn eye_opt_one_card() {
    let mut g = setup_raw(&[SALTWATER_SWELL_RED, EYE_OF_OPHIDIA_BLUE], &[], &[CHART_THE_HIGH_SEAS_BLUE], &fill(&[]));
    act(&mut g, hand(SALTWATER_SWELL_RED));
    pass_until(&mut g, PH_OPT, 0);
    assert_eq!(g.p[0].deck.len(), 0);
    assert_eq!(opt_args(&g), vec![0, 1]);
    act(&mut g, Action::new(A_OPT, 0)); // 下へ
    assert_eq!(g.p[0].deck.as_slice(), &[CHART_THE_HIGH_SEAS_BLUE]);
}

/// デッキ 0 枚: DECKTOPXREMOVE が空 → PASS で OPT は飛ぶ（GameLogic.php:213-216、Deck.php:72-79、FINDINDICES の "" → PASS）。
#[test]
fn eye_opt_empty_deck_skips() {
    let mut g = setup_raw(&[SALTWATER_SWELL_RED, EYE_OF_OPHIDIA_BLUE], &[], &[], &fill(&[]));
    act(&mut g, hand(SALTWATER_SWELL_RED));
    for _ in 0..20 {
        assert_ne!(g.phase, PH_OPT);
        if g.n_layers == 0 || g.layers.iter().take(g.n_layers as usize).all(|l| l.card != EYE_OF_OPHIDIA_BLUE) {
            break;
        }
        g.step(PASS);
    }
    assert!(g.layers.iter().take(g.n_layers as usize).all(|l| l.card != EYE_OF_OPHIDIA_BLUE));
}

/// OPT でのパスは今の並び（見た順のまま全部上）と同じ（NetworkingLibraries.php:1762-1778）。
#[test]
fn eye_opt_pass_keeps_order() {
    let mut g = setup(&[SALTWATER_SWELL_RED, EYE_OF_OPHIDIA_BLUE], &[], &[CHART_THE_HIGH_SEAS_BLUE, PORTSIDE_EXCHANGE_BLUE], &[]);
    let before: Vec<CardId> = g.p[0].deck.as_slice().to_vec();
    act(&mut g, hand(SALTWATER_SWELL_RED));
    pass_until(&mut g, PH_OPT, 0);
    g.step(PASS);
    assert_ne!(g.phase, PH_OPT);
    assert_eq!(&g.p[0].deck.as_slice()[..2], &before[..2]);
    // パスと同じ並びの合法手は「並び 0・上 2 枚」
    let mut h = setup(&[SALTWATER_SWELL_RED, EYE_OF_OPHIDIA_BLUE], &[], &[CHART_THE_HIGH_SEAS_BLUE, PORTSIDE_EXCHANGE_BLUE], &[]);
    act(&mut h, hand(SALTWATER_SWELL_RED));
    pass_until(&mut h, PH_OPT, 0);
    assert_eq!(norm(&h, Action::new(A_OPT, 2)), r#"{"bottom":[],"t":"opt","top":["chart_the_high_seas_blue","portside_exchange_blue"]}"#);
}

/// Saltwater Swell がデッキの上の Eye をピッチしても、Pitch → PitchAbility を通るので Eye の誘発が出る（CoreLogic.php:4768-4777、4047-4056）。
#[test]
fn eye_pitched_from_deck_by_saltwater() {
    let mut g = setup(&[SALTWATER_SWELL_YELLOW, CHART_THE_HIGH_SEAS_BLUE], &[], &[EYE_OF_OPHIDIA_BLUE], &[]);
    act(&mut g, hand(SALTWATER_SWELL_YELLOW)); // 手札が Chart だけなので強制ピッチ（自動）
    // Saltwater Swell の層を解決（攻撃）→ 上の Eye が青なのでピッチ置き場へ → 誘発
    for _ in 0..30 {
        if g.p[0].pitch.find(EYE_OF_OPHIDIA_BLUE).is_some() {
            break;
        }
        g.step(PASS);
    }
    assert!(g.p[0].pitch.find(EYE_OF_OPHIDIA_BLUE).is_some());
    assert!(g.layers.iter().take(g.n_layers as usize).any(|l| l.card == EYE_OF_OPHIDIA_BLUE));
    pass_until(&mut g, PH_OPT, 0);
    assert_eq!(opt_args(&g).len(), 3, "上 2 枚は Rabble 2 枚（同名）");
}

/// Eye は Resource（プレイできない・防御できない）。
#[test]
fn eye_cannot_play_or_block() {
    let mut g = setup(&[EYE_OF_OPHIDIA_BLUE, FIDDLERS_GREEN_RED], &[JITTERY_BONES_RED], &[], &[]);
    assert!(!legal(&g).contains(&hand(EYE_OF_OPHIDIA_BLUE)));
    assert!(!legal(&g).contains(&hand(FIDDLERS_GREEN_RED)), "Fiddler's Green は Block カード（プレイできない）");
    // p1 のターンを終えて p2 の Jittery の攻撃で p1 が防御
    pass_until(&mut g, PH_M, 1);
    act(&mut g, hand(JITTERY_BONES_RED));
    pass_until(&mut g, PH_B, 0);
    let l = legal(&g);
    assert!(!l.contains(&hand(EYE_OF_OPHIDIA_BLUE)));
    assert!(l.contains(&hand(FIDDLERS_GREEN_RED)));
}

// ======================= Fiddler's Green・Sea Legs（墓地に置かれたときの誘発） =======================

/// Portside で手札の Fiddler's Green を捨てる → 層に TRIGGER → 両者パスで 3 ライフ（CardSetters.php:851-854、CardLogic.php:3803-3810）。
#[test]
fn fiddler_discarded_gains_3() {
    let mut g = setup(&[PORTSIDE_EXCHANGE_BLUE, FIDDLERS_GREEN_RED, CHART_THE_HIGH_SEAS_BLUE], &[], &[], &[]);
    let life = g.p[0].life;
    act(&mut g, hand(PORTSIDE_EXCHANGE_BLUE));
    pass_until(&mut g, PH_CHOOSEHAND, 0); // 手札 2 枚から選ぶ（捨ててから引く: SEAShared.php:334-342）
    let a = Action::choose(Z_MYHAND, FIDDLERS_GREEN_RED);
    act(&mut g, a);
    assert!(g.layers.iter().take(g.n_layers as usize).any(|l| l.card == FIDDLERS_GREEN_RED));
    settle(&mut g);
    assert_eq!(g.p[0].life, life + 3);
}

/// ライフ回復に上限は無い（40 を超える。CoreLogic.php:1153-1190）。
#[test]
fn gain_life_no_cap() {
    let mut g = setup(&[], &[], &[], &[]);
    let l0 = g.p[0].life;
    g.gain_life(0, 3);
    assert_eq!(g.p[0].life, l0 + 3);
    assert!(g.p[0].life > 40 || l0 < 38);
}

/// Fiddler's Green で防御 → チェインが閉じたとき墓地へ → 誘発で回復（rules_cards_v11_a.md s7）。
#[test]
fn fiddler_block_triggers_on_chain_close() {
    // p1 が Jittery 赤（力 4）で攻撃、p2 が Fiddler's Green（防御 1）で防御
    let mut h = setup(&[JITTERY_BONES_RED], &[FIDDLERS_GREEN_RED], &[], &[]);
    act(&mut h, hand(JITTERY_BONES_RED));
    // 攻撃時の MAYCHOOSEMULTIZONE（手札 0 なのでデッキの上だけ）をパス
    for _ in 0..20 {
        if h.phase == PH_B {
            break;
        }
        h.step(PASS);
    }
    assert_eq!(h.phase, PH_B);
    let life = h.p[1].life;
    act(&mut h, hand(FIDDLERS_GREEN_RED));
    settle(&mut h);
    assert_eq!(h.p[1].grave.find_up(FIDDLERS_GREEN_RED).is_some(), true);
    assert_eq!(h.p[1].life, life - 3 + 3, "4 点 - 防御 1 = 3 点を受けて、Fiddler で 3 回復");
}

/// Sea Legs: 手札から捨てると Goldkiss Rum（CardSetters.php:856-859、CardLogic.php:3811-3813。s6）。
#[test]
fn sea_legs_discarded_makes_rum() {
    let mut g = setup(&[PORTSIDE_EXCHANGE_BLUE, SEA_LEGS_YELLOW, CHART_THE_HIGH_SEAS_BLUE], &[], &[], &[]);
    act(&mut g, hand(PORTSIDE_EXCHANGE_BLUE));
    pass_until(&mut g, PH_CHOOSEHAND, 0);
    act(&mut g, Action::choose(Z_MYHAND, SEA_LEGS_YELLOW));
    settle(&mut g);
    assert_eq!(g.p[0].items.count(GOLDKISS_RUM), 1);
    assert_eq!(g.p[0].items.count(GOLD), 1, "黄なので Portside の Gold も");
}

/// Sea Legs: デッキの上から墓地（Jittery の破壊）では誘発しない（$from が DECK）。
#[test]
fn sea_legs_from_deck_no_rum() {
    let mut g = setup(&[JITTERY_BONES_YELLOW], &[], &[SEA_LEGS_YELLOW], &[]);
    act(&mut g, hand(JITTERY_BONES_YELLOW));
    pass_until(&mut g, PH_MAYCHOOSEMZ, 0);
    act(&mut g, Action::choose(Z_MYDECK, 0));
    assert!(g.p[0].grave.find_up(SEA_LEGS_YELLOW).is_some());
    assert!(g.layers.iter().take(g.n_layers as usize).all(|l| l.card != SEA_LEGS_YELLOW));
    settle(&mut g);
    assert_eq!(g.p[0].items.count(GOLDKISS_RUM), 0);
}

/// Restless Bones（Jittery と同じコード）で手札の Fiddler's Green を捨てる → 3 ライフ、watery grave でないので go again なし（s6）。
#[test]
fn restless_discards_fiddler() {
    let mut g = setup(&[RESTLESS_BONES_BLUE, FIDDLERS_GREEN_RED, CHART_THE_HIGH_SEAS_BLUE, PORTSIDE_EXCHANGE_BLUE], &[], &[], &[]);
    let life = g.p[0].life;
    act(&mut g, hand(RESTLESS_BONES_BLUE));
    act(&mut g, hand(CHART_THE_HIGH_SEAS_BLUE));
    pass_until(&mut g, PH_MAYCHOOSEMZ, 0);
    act(&mut g, Action::choose(Z_MYHAND, FIDDLERS_GREEN_RED));
    assert!(g.layers.iter().take(g.n_layers as usize).any(|l| l.card == FIDDLERS_GREEN_RED));
    assert!(!g.has_effect(E_RESTLESS, 0));
    for _ in 0..10 {
        if g.p[0].life != life {
            break;
        }
        g.step(PASS);
    }
    assert_eq!(g.p[0].life, life + 3);
}

/// Jittery Bones 赤・黄・Restless で watery grave のカードを捨てると、そのカード自身の ID の効果（go again）が付く
/// （SEAShared.php:439-440、CurrentEffectAbilities.php:1823-1824）。
#[test]
fn jittery_variants_effect_names() {
    for (c, e, name) in [
        (JITTERY_BONES_RED, E_JITTERY_RED, "jittery_bones_red"),
        (JITTERY_BONES_YELLOW, E_JITTERY_YELLOW, "jittery_bones_yellow"),
        (RESTLESS_BONES_BLUE, E_RESTLESS, "restless_bones_blue"),
    ] {
        let mut g = setup(&[c, CHUM_FRIENDLY_FIRST_MATE_YELLOW, CHART_THE_HIGH_SEAS_BLUE], &[], &[], &[]);
        act(&mut g, hand(c));
        if g.phase == PH_P {
            act(&mut g, hand(CHART_THE_HIGH_SEAS_BLUE));
        }
        pass_until(&mut g, PH_MAYCHOOSEMZ, 0);
        act(&mut g, Action::choose(Z_MYHAND, CHUM_FRIENDLY_FIRST_MATE_YELLOW));
        assert!(g.has_effect(e, 0), "{name}");
        assert_eq!(gravy_engine::cards::effect_name(e), name);
        assert!(g.cc_ga);
    }
}

/// Jittery Bones 黄でデッキの上の Back Alley Breakline 赤を破壊 → 誘発の ID はそのカード（OBKCards.php:864-875）→ AP +1（3.3、t11）。
#[test]
fn back_alley_red_from_deck_by_jittery() {
    let mut g = setup(&[JITTERY_BONES_YELLOW], &[], &[BACK_ALLEY_BREAKLINE_RED], &[]);
    act(&mut g, hand(JITTERY_BONES_YELLOW));
    pass_until(&mut g, PH_MAYCHOOSEMZ, 0);
    let ap = g.ap;
    act(&mut g, Action::choose(Z_MYDECK, 0));
    assert!(g.layers.iter().take(g.n_layers as usize).any(|l| l.card == BACK_ALLEY_BREAKLINE_RED));
    for _ in 0..6 {
        if g.ap != ap {
            break;
        }
        g.step(PASS);
    }
    assert_eq!(g.ap, ap + 1);
}

/// Saltwater Swell 赤・黄: 上のカードが青のときだけピッチ（カード自身の色は見ない。SEAShared.php:860-869、t11）。
/// 上が黄の Back Alley なら公開だけでデッキに残る。
#[test]
fn saltwater_variants_reveal_only_non_blue() {
    let mut g = setup(&[SALTWATER_SWELL_RED, CHART_THE_HIGH_SEAS_BLUE], &[], &[BACK_ALLEY_BREAKLINE_YELLOW], &[]);
    act(&mut g, hand(SALTWATER_SWELL_RED)); // 強制ピッチ（自動）
    for _ in 0..10 {
        if g.n_chain > 0 {
            break;
        }
        g.step(PASS);
    }
    assert_eq!(g.p[0].deck.c[0], BACK_ALLEY_BREAKLINE_YELLOW);
    assert_eq!(g.p[0].kn.top_pub, 1);
    assert_eq!(g.p[0].pitch.as_slice(), &[CHART_THE_HIGH_SEAS_BLUE]);
}

/// 色違いの墓地行きは Gravy のフラグを立てない（青だけ。CardSetters.php:810-814）。赤の Jittery の攻撃で赤・黄を捨てる
/// （攻撃のカードはチェインの上なので墓地に行かない）。
#[test]
fn variants_do_not_set_gravy_flag() {
    let mut g = setup(&[JITTERY_BONES_RED, SALTWATER_SWELL_RED, BACK_ALLEY_BREAKLINE_YELLOW], &[], &[SALTWATER_SWELL_YELLOW], &[]);
    act(&mut g, hand(JITTERY_BONES_RED));
    pass_until(&mut g, PH_MAYCHOOSEMZ, 0);
    act(&mut g, Action::choose(Z_MYHAND, SALTWATER_SWELL_RED));
    assert!(g.p[0].grave.find_up(SALTWATER_SWELL_RED).is_some());
    assert!(!g.has_effect(E_GRAVY, 0));
    assert!(!g.has_effect(E_JITTERY_RED, 0), "watery grave でないので go again なし");
}
