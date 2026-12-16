//! v1.1 担当 K4 のカードのテスト（Swiftwater Sloop、Sea Floor Salvage、Give No Quarter、Balance of Justice、
//! Crown of Providence、Tricorn of Saltwater Death、Crown of Dominion）。
//! 期待値は Talishar（b34ad12b）を runner.php で動かして確かめた値。入力列は /tmp/agentK4/s/*.py（NOTES_K4.md に要約）と
//! 仕様書の実機確認（docs/rules_cards_v11_a.md s5・s13、docs/rules_cards_v11_b.md t4・t5・t9・t10）。

use gravy_engine::cards::v11_k4::E_GNQ;
use gravy_engine::cards_gen::*;
use gravy_engine::config::SideConfig;
use gravy_engine::game::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};

fn side(head: CardId, hand: &[CardId], deck: &[CardId]) -> SideConfig {
    let mut d = deck.to_vec();
    while d.len() < 20 {
        d.push(MURDEROUS_RABBLE_BLUE);
    }
    SideConfig {
        hero: GRAVY_BONES_SHIPWRECKED_LOOTER,
        equip: vec![head, DEAD_THREADS, GOLD_BAITED_HOOK, MAGE_MASTER_BOOTS, COMPASS_OF_SUNKEN_DEPTHS],
        hand: hand.to_vec(),
        deck: d,
        life: None,
        ..Default::default()
    }
}

fn game(s1: SideConfig, s2: SideConfig) -> Game {
    Game::new(&Config { p: [s1, s2], first: 0, turn: 1 }, 7)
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
const S_HEAD: u8 = 1;

/// 優先権の窓のパスを続け、プロンプトか、層の無い M で止まる。
fn settle(g: &mut Game) {
    for _ in 0..50 {
        let window = matches!(g.phase, PH_INSTANT | PH_A | PH_D);
        if !window && !(g.phase == PH_M && g.n_layers > 0) {
            return;
        }
        act(g, PASS);
    }
    panic!("落ち着かない");
}

fn grave(g: &Game, p: usize) -> Vec<CardId> {
    g.p[p].grave.as_slice().to_vec()
}

/// p1 が Saltwater Swell で攻撃し、p2 の B まで進める（p1 の手札の Sunken Treasure でピッチ）。
fn attack_to_block(g: &mut Game) {
    act(g, hand(SALTWATER_SWELL_BLUE)); // デッキの上の Murderous Rabble（青）がピッチされて払える
    settle(g);
    assert_eq!((g.phase, g.current), (PH_B, 1));
}

// ======================= Give No Quarter =======================
/// GNQ → Scooba（コスト 0 でも 1 回分を使う）→ Chum（4-3=1）→ 効果が消える（仕様書 a s13、/tmp/agentK4/s/gnq.py で一致）。
#[test]
fn gnq_counts_and_reduces() {
    let mut g = game(
        side(CARRION_CROWN, &[GIVE_NO_QUARTER_BLUE, SCOOBA_SALTY_SEA_DOG_YELLOW, CHUM_FRIENDLY_FIRST_MATE_YELLOW, RICHES_OF_TROPAL_DHANI_YELLOW, RIGGERMORTIS_YELLOW], &[]),
        side(CARRION_CROWN, &[], &[]),
    );
    act(&mut g, hand(GIVE_NO_QUARTER_BLUE));
    settle(&mut g);
    let k = g.eff[..g.n_eff as usize].iter().position(|e| e.id == E_GNQ).expect("GNQ の効果");
    assert_eq!(g.eff[k].uid, 2, "残り回数 2");
    assert_eq!(g.ap, 1, "go again");
    // Boots（次の非攻撃アクションに go again）を Riches でピッチ（資源 1 が浮く）
    act(&mut g, Action::new(A_EQUIP, 4));
    act(&mut g, hand(RICHES_OF_TROPAL_DHANI_YELLOW));
    settle(&mut g);
    act(&mut g, hand(SCOOBA_SALTY_SEA_DOG_YELLOW));
    settle(&mut g);
    let k = g.eff[..g.n_eff as usize].iter().position(|e| e.id == E_GNQ).expect("GNQ の効果");
    assert_eq!(g.eff[k].uid, 1, "コスト 0 でも 1 回分を使う");
    // Chum（コスト 4）は 1 で出せる（浮いている資源 1 で払える）
    assert_eq!(g.p[0].res, 1);
    act(&mut g, hand(CHUM_FRIENDLY_FIRST_MATE_YELLOW));
    assert_eq!(g.phase, PH_INSTANT);
    assert_eq!(g.p[0].res, 0);
    assert!(!g.has_effect(E_GNQ, 0), "2 回で消える");
}

// ======================= Swiftwater Sloop =======================
/// ピッチ置き場に青が 2 枚あれば go again、1 枚なら無し（CoreLogic.php:2553-2561。/tmp/agentK4/s/sal.py で一致）。
#[test]
fn sloop_high_tide() {
    for (pitch2, ap_after) in [(true, 1), (false, 0)] {
        let h = [SWIFTWATER_SLOOP_RED, SUNKEN_TREASURE_BLUE, if pitch2 { PORTSIDE_EXCHANGE_BLUE } else { RIGGERMORTIS_YELLOW }];
        let mut g = game(side(CROWN_OF_DOMINION, &h, &[]), side(CARRION_CROWN, &[], &[]));
        // 開始時の Gold（コスト 2）を青でピッチして起動（1 浮く）してから Sloop（コスト 2、もう 1 枚ピッチ）
        act(&mut g, Action::with_card(A_ITEM, GOLD));
        act(&mut g, hand(SUNKEN_TREASURE_BLUE));
        settle(&mut g);
        act(&mut g, hand(SWIFTWATER_SLOOP_RED));
        let p2 = if pitch2 { PORTSIDE_EXCHANGE_BLUE } else { RIGGERMORTIS_YELLOW };
        act(&mut g, hand(p2));
        // B（p2 は手札が無い）→ 解決まで
        for _ in 0..40 {
            if g.phase == PH_M && g.current == 0 && g.n_chain == 0 && g.n_layers <= 1 {
                break;
            }
            let l = legal(&g);
            g.step(if l.contains(&PASS) { PASS } else { l[0] });
        }
        assert_eq!(g.ap, ap_after, "pitch2={pitch2}");
    }
}

// ======================= Sea Floor Salvage =======================
/// 相手の墓地の黄を裏向きにして Gold（SEAShared.php:370-376、仕様書 a s5、/tmp/agentK4/s/sal.py）。
#[test]
fn salvage_face_down_gold() {
    let mut s2 = side(CARRION_CROWN, &[], &[]);
    s2.grave = vec![AVAST_YE_BLUE, CHUM_FRIENDLY_FIRST_MATE_YELLOW];
    let mut g = game(side(CARRION_CROWN, &[SEA_FLOOR_SALVAGE_BLUE], &[]), s2);
    act(&mut g, hand(SEA_FLOOR_SALVAGE_BLUE));
    settle(&mut g);
    assert_eq!(g.phase, PH_MAYCHOOSEMZ);
    assert_eq!(g.prompt_card, SEA_FLOOR_SALVAGE_BLUE);
    act(&mut g, Action::choose(Z_THEIRGRAVE, CHUM_FRIENDLY_FIRST_MATE_YELLOW));
    assert_eq!(g.p[1].grave.c[1], CHUM_FRIENDLY_FIRST_MATE_YELLOW);
    assert!(g.p[1].grave.is_down(1));
    assert_eq!(g.p[0].count_gold(), 1);
    assert_eq!(g.p[0].gold_created, 1);
}

// ======================= Crown of Dominion =======================
/// 開始時に Gold 1 枚、作成カウントは増えない、ブロックの候補に出ない（StartEffects.php:153-161、仕様書 b t10、sal.py）。
#[test]
fn dominion_start_gold_and_no_block() {
    let mut g = game(side(CARRION_CROWN, &[SALTWATER_SWELL_BLUE, SUNKEN_TREASURE_BLUE], &[]), side(CROWN_OF_DOMINION, &[JITTERY_BONES_BLUE], &[]));
    assert_eq!(g.p[1].count_gold(), 1);
    assert_eq!(g.p[1].gold_created, 0);
    assert_eq!(g.p[0].count_gold(), 0);
    attack_to_block(&mut g);
    assert!(!legal(&g).contains(&Action::new(A_EQUIP, S_HEAD)));
}

// ======================= Balance of Justice =======================
/// 相手が今ターン 2 枚引くまで起動できない。起動で自分を破壊して 1 枚引く。ターンの頭で数は 0 に戻る
/// （CardDictionary.php:2917-2918・2392、PlayAbilities.php:274-276、仕様書 b t9・t15、/tmp/agentK4/s/boj.py）。
#[test]
fn balance_of_justice_after_two_draws() {
    let mut g = game(
        side(CARRION_CROWN, &[PORTSIDE_EXCHANGE_BLUE, PORTSIDE_EXCHANGE_BLUE, SUNKEN_TREASURE_BLUE, RICHES_OF_TROPAL_DHANI_YELLOW], &[]),
        side(BALANCE_OF_JUSTICE, &[], &[]),
    );
    let boj = Action::new(A_EQUIP, S_HEAD);
    act(&mut g, hand(PORTSIDE_EXCHANGE_BLUE));
    // 1 枚目の層: p2 は起動できない
    act(&mut g, PASS);
    assert_eq!(g.current, 1);
    assert!(!legal(&g).contains(&boj));
    act(&mut g, PASS);
    act(&mut g, Action::choose(Z_MYHAND, RICHES_OF_TROPAL_DHANI_YELLOW));
    assert_eq!(g.p[0].drawn, 1);
    act(&mut g, hand(PORTSIDE_EXCHANGE_BLUE));
    act(&mut g, PASS);
    act(&mut g, PASS);
    act(&mut g, Action::choose(Z_MYHAND, SUNKEN_TREASURE_BLUE));
    assert_eq!(g.p[0].drawn, 2);
    // 次の層（Murderous Rabble を出す）で p2 が起動できる
    act(&mut g, hand(MURDEROUS_RABBLE_BLUE));
    while g.phase == PH_P {
        let a = legal(&g)[0];
        g.step(a);
    }
    act(&mut g, PASS);
    assert_eq!(g.current, 1);
    assert!(legal(&g).contains(&boj));
    let n = g.p[1].hand.len();
    act(&mut g, boj);
    assert!(g.p[1].chr_slot(BALANCE_OF_JUSTICE).is_none(), "コストで破壊");
    assert!(grave(&g, 1).contains(&BALANCE_OF_JUSTICE));
    act(&mut g, PASS);
    act(&mut g, PASS);
    assert_eq!(g.p[1].hand.len(), n + 1);
}

/// Guardwell: ブロックしたらチェインが閉じるときに防御値ぶんの -1 カウンター（CoreLogic.php:1734-1744、/tmp/agentK4/s/grd.py）。
#[test]
fn balance_of_justice_guardwell() {
    let mut g = game(side(CARRION_CROWN, &[SALTWATER_SWELL_BLUE, SUNKEN_TREASURE_BLUE], &[]), side(BALANCE_OF_JUSTICE, &[], &[]));
    attack_to_block(&mut g);
    act(&mut g, Action::new(A_EQUIP, S_HEAD));
    act(&mut g, PASS);
    for _ in 0..20 {
        if g.phase == PH_M && g.n_layers == 0 {
            break;
        }
        act(&mut g, PASS);
    }
    let k = g.p[1].chr_slot(BALANCE_OF_JUSTICE).expect("破壊されない");
    assert_eq!(g.p[1].chr[k].def_counters, -2);
}

// ======================= Crown of Providence =======================
/// 防御したら誘発: アーセナルのカードをデッキの底へ → 1 枚引く（CardLogic.php:2603-2606・66-74、仕様書 b t4、/tmp/agentK4/s/cop.py）。
#[test]
fn providence_arsenal_to_bottom() {
    let mut s2 = side(CROWN_OF_PROVIDENCE, &[JITTERY_BONES_BLUE], &[]);
    s2.arsenal = vec![CHUM_FRIENDLY_FIRST_MATE_YELLOW];
    let mut g = game(side(CARRION_CROWN, &[SALTWATER_SWELL_BLUE, SUNKEN_TREASURE_BLUE], &[]), s2);
    attack_to_block(&mut g);
    act(&mut g, Action::new(A_EQUIP, S_HEAD));
    act(&mut g, PASS);
    // 誘発の層と両者の優先権
    assert_eq!(g.n_layers, 2);
    act(&mut g, PASS);
    act(&mut g, PASS);
    assert_eq!(g.phase, PH_MAYCHOOSEMZ);
    assert!(legal(&g).contains(&Action::choose(Z_MYARS, CHUM_FRIENDLY_FIRST_MATE_YELLOW)));
    let deck = g.p[1].deck.len();
    act(&mut g, Action::choose(Z_MYARS, CHUM_FRIENDLY_FIRST_MATE_YELLOW));
    assert_eq!(g.p[1].arsenal, 0);
    assert_eq!(g.p[1].deck.len(), deck); // 底へ 1 枚、上から 1 枚
    assert_eq!(*g.p[1].deck.as_slice().last().unwrap(), CHUM_FRIENDLY_FIRST_MATE_YELLOW);
    assert_eq!(g.p[1].hand.len(), 2);
    assert!(g.kn_check().is_ok());
}

/// 手札もアーセナルも空なら質問なし（層と優先権だけ）。Talishar で確認（/tmp/agentK4/s/cop0.py、仕様書 b の未確認 5）。
#[test]
fn providence_empty_no_prompt() {
    let mut g = game(side(CARRION_CROWN, &[SALTWATER_SWELL_BLUE, SUNKEN_TREASURE_BLUE], &[]), side(CROWN_OF_PROVIDENCE, &[], &[]));
    attack_to_block(&mut g);
    act(&mut g, Action::new(A_EQUIP, S_HEAD));
    act(&mut g, PASS);
    assert_eq!(g.n_layers, 2);
    act(&mut g, PASS);
    act(&mut g, PASS);
    assert_eq!(g.phase, PH_A);
}

// ======================= Tricorn of Saltwater Death =======================
/// 防御したら誘発: 手札の watery grave を捨てて 1 枚引く。無ければ層と優先権だけ（AGBCards.php:100-127、仕様書 b t5、/tmp/agentK4/s/tri*.py）。
#[test]
fn tricorn_discard_wg_draw() {
    for wg in [true, false] {
        let h: &[CardId] = if wg { &[RIGGERMORTIS_YELLOW, PORTSIDE_EXCHANGE_BLUE] } else { &[PORTSIDE_EXCHANGE_BLUE] };
        let mut g = game(side(CARRION_CROWN, &[SALTWATER_SWELL_BLUE, SUNKEN_TREASURE_BLUE], &[]), side(TRICORN_OF_SALTWATER_DEATH, h, &[]));
        attack_to_block(&mut g);
        act(&mut g, Action::new(A_EQUIP, S_HEAD));
        act(&mut g, PASS);
        assert_eq!(g.n_layers, 2);
        act(&mut g, PASS);
        act(&mut g, PASS);
        if wg {
            assert_eq!(g.phase, PH_MAYCHOOSEMZ);
            assert_eq!(legal(&g), vec![Action::choose(Z_MYHAND, RIGGERMORTIS_YELLOW), PASS]);
            act(&mut g, Action::choose(Z_MYHAND, RIGGERMORTIS_YELLOW));
            assert_eq!(grave(&g, 1), vec![RIGGERMORTIS_YELLOW]);
            assert_eq!(g.p[1].hand.len(), 2);
            assert_eq!(g.p[1].allies_to_grave, 1);
        } else {
            assert_eq!(g.phase, PH_A);
        }
    }
}

/// ブロックに出た Balance of Justice を起動すると、破壊で今のリンクから取り除かれる（DestroyCharacter、CoreLogic.php:2880）。
/// 自分の記録 tr3 g44236 #371 で見つけたずれ（Talishar の chain が攻撃だけになる）。相手の引いた枚数はテストでは直接置く。
#[test]
fn balance_of_justice_on_chain_activation_leaves_chain() {
    let mut g = game(side(CARRION_CROWN, &[SALTWATER_SWELL_BLUE, SUNKEN_TREASURE_BLUE], &[]), side(BALANCE_OF_JUSTICE, &[], &[]));
    attack_to_block(&mut g);
    act(&mut g, Action::new(A_EQUIP, S_HEAD));
    act(&mut g, PASS);
    assert_eq!(g.n_chain, 2);
    g.p[0].drawn = 2;
    // A（攻撃側）→ D（防御側）で起動
    act(&mut g, PASS);
    assert_eq!((g.phase, g.current), (PH_D, 1));
    act(&mut g, Action::new(A_EQUIP, S_HEAD));
    assert_eq!(g.n_chain, 1, "チェインから取り除かれる");
    assert!(grave(&g, 1).contains(&BALANCE_OF_JUSTICE));
}
