//! v3 担当 A の基本のカード（cards/viserai_basic.rs）のテスト。根拠は Talishar（b34ad12b）の ファイル:行。
//! 局面: p1 = Viserai が先手で M、p2 = Levia。

use gravy_engine::cards::levia_k2::Z_MYBANISH;
use gravy_engine::cards::viserai::num_runechants;
use gravy_engine::cards::viserai_basic::{self, E_GLOOM_R};
use gravy_engine::cards_gen::*;
use gravy_engine::config::SideConfig;
use gravy_engine::game::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};

const VFILL: CardId = DREAD_SCREAMER_RED;

fn viserai_side(hand: &[CardId], equip: &[CardId], auras: &[CardId], banish: &[CardId]) -> SideConfig {
    SideConfig {
        hero: VISERAI_THE_FORSAKEN,
        weapons: vec![REAPING_BLADE],
        equip: equip.to_vec(),
        hand: hand.to_vec(),
        deck: vec![VFILL; 20],
        auras: auras.to_vec(),
        banish: banish.iter().map(|&c| (c, false)).collect(),
        ..Default::default()
    }
}

fn levia_side() -> SideConfig {
    SideConfig { hero: LEVIA_SHADOWBORN_ABOMINATION, weapons: vec![HEXAGORE_THE_DEATH_HYDRA], deck: vec![GRAVELING_GROWL_RED; 20], ..Default::default() }
}

fn setup(s: SideConfig) -> Game {
    Game::new(&Config { p: [s, levia_side()], first: 0, turn: 1 }, 7)
}

fn legal(g: &Game) -> Vec<Action> {
    let mut l = ActionList::default();
    g.legal(&mut l);
    l.as_slice().to_vec()
}

fn pay(g: &mut Game) {
    while g.phase == PH_P {
        let a = legal(g)[0];
        g.step(a);
    }
}

/// Usurp（IARShared.php:22-76）: 攻撃を出すと Runechant 2 枚分の誘発が積まれ、Usurp がその 1 枚と誘発を消す。
/// Usurp したので +2（IARCards.php:6477-6487）。残りの誘発 1 つが秘術ダメージ 1 点（記録 g1001 #63）。
#[test]
fn gloomblade_usurp_removes_runechant_and_trigger() {
    let mut g = setup(viserai_side(&[MURMURING_GLOOMBLADE_RED, VFILL, VFILL], &[], &[RUNECHANT, RUNECHANT], &[]));
    let life = g.p[1].life;
    g.step(Action::with_card(A_HAND, MURMURING_GLOOMBLADE_RED));
    pay(&mut g);
    // 誘発 1 つ（秘術 1）と攻撃の解決（攻撃時の誘発で Runechant 1）の後、防御のステップ
    assert_eq!(g.phase, PH_B);
    assert_eq!(g.p[1].life, life - 1, "誘発は 1 つだけ残る");
    assert!(g.has_effect(E_GLOOM_R, 0));
    assert_eq!(g.chain[0].pow_mod, 2);
    assert_eq!(num_runechants(&g, 0), 1, "攻撃時の誘発で 1 枚作る");
}

/// Rune Gate（NetworkingLibraries.php:2631、CoreLogic.php:3688-3693）: Runechant の数 ≥ コストなら追放から無料でプレイできる。
#[test]
fn runegate_plays_from_banish_free() {
    let mut g = setup(viserai_side(&[], &[], &[RUNECHANT, RUNECHANT], &[VANTOM_WRAITH_RED]));
    let a = Action::choose(Z_MYBANISH, VANTOM_WRAITH_RED);
    assert!(legal(&g).contains(&a), "手札が無くても Rune Gate で出せる");
    g.step(a);
    assert_ne!(g.phase, PH_P, "コスト 0");
    assert!(g.p[0].banish.is_empty());
    // Runechant が 1 枚になると（コスト 2 に足りない）出せない
    let g2 = setup(viserai_side(&[], &[], &[RUNECHANT], &[VANTOM_WRAITH_RED]));
    assert!(!legal(&g2).contains(&a));
}

/// Cull（CoreLogic.php:2062-2064）: どちらかがこのターンにライフを失っていれば Instant で出せる。
#[test]
fn cull_instant_when_health_lost() {
    let mut g = setup(viserai_side(&[CULL_RED, VFILL], &[], &[], &[]));
    assert!(!viserai_basic::can_play_as_instant(&g, CULL_RED, F_HAND));
    g.p[1].health_lost = 1;
    assert!(viserai_basic::can_play_as_instant(&g, CULL_RED, F_HAND));
}

/// Fyendal's Spring Tunic（CharacterAbilities.php:45-51、CardDictionary.php:2481-2487）: 先手は最初のターンにカウンター 1、
/// 3 になると起動できる（記録 g1001 #23）。
#[test]
fn tunic_counters() {
    let g = setup(viserai_side(&[], &[FYENDALS_SPRING_TUNIC], &[], &[]));
    let k = g.p[0].chr_slot(FYENDALS_SPRING_TUNIC).unwrap();
    assert_eq!(g.p[0].chr[k].counters, 1);
    assert!(!legal(&g).contains(&Action::new(A_EQUIP, k as u8)));
    let mut g3 = g;
    g3.p[0].chr[k].counters = 3;
    assert!(legal(&g3).contains(&Action::new(A_EQUIP, k as u8)));
}
