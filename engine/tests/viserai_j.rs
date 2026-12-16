//! v3 担当 J のカード（cards/viserai_j.rs）のテスト。根拠は Talishar（b34ad12b）の ファイル:行。
//! 局面: p1 = Viserai が先手で M、p2 = Levia。

use gravy_engine::cards::viserai::num_runechants;
use gravy_engine::cards::viserai_j::{self, PH_J_DYNPITCH};
use gravy_engine::cards_gen::*;
use gravy_engine::config::SideConfig;
use gravy_engine::flow::OP_DEALDAMAGE;
use gravy_engine::game::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};

const VFILL: CardId = DREAD_SCREAMER_RED;
const BLUE: CardId = PULL_FROM_BEYOND_BLUE;

fn viserai_side(hand: &[CardId], auras: &[CardId]) -> SideConfig {
    SideConfig { hero: VISERAI_THE_FORSAKEN, weapons: vec![REAPING_BLADE], hand: hand.to_vec(), deck: vec![VFILL; 20], auras: auras.to_vec(), ..Default::default() }
}

fn levia_side(hand: &[CardId]) -> SideConfig {
    SideConfig {
        hero: LEVIA_SHADOWBORN_ABOMINATION,
        weapons: vec![HEXAGORE_THE_DEATH_HYDRA],
        hand: hand.to_vec(),
        deck: vec![GRAVELING_GROWL_RED; 20],
        ..Default::default()
    }
}

fn setup(s: SideConfig, o: SideConfig) -> Game {
    Game::new(&Config { p: [s, o], first: 0, turn: 1 }, 7)
}

fn legal(g: &Game) -> Vec<Action> {
    let mut l = ActionList::default();
    g.legal(&mut l);
    l.as_slice().to_vec()
}

/// DYNPITCH の数の行動の X（正規化入力 {"t":"number"}）。
fn dyn_values(g: &Game) -> Vec<u64> {
    legal(g).iter().filter_map(|&a| g.normalize(a)["value"].as_u64()).collect()
}

/// 解決まで、両者パスで進める（新しい判断点が出たら止まる）。
fn pass_until_resolved(g: &mut Game) {
    for _ in 0..20 {
        if g.n_layers == 0 || !matches!(g.phase, PH_M | PH_INSTANT) {
            return;
        }
        g.step(Action::PASS);
    }
}

/// Sonata Fantasmia: 可変コストの宣言（DYNPITCH、NetworkingLibraries.php:2857-2862）の選択肢は "0,2,…,20"（CardDictionary.php:780-785）の
/// うち払えるもの（払えない X は P で行き止まり: legal.php LegalStateAlive）。X = 4 で 4 を払い、X/2 = 2 個の Runechant（PlayAbilities.php:804-811）。
#[test]
fn sonata_dynpitch_and_runechants() {
    let mut g = setup(viserai_side(&[SONATA_FANTASMIA_BLUE, BLUE, BLUE], &[]), levia_side(&[]));
    g.step(Action::with_card(A_HAND, SONATA_FANTASMIA_BLUE));
    assert_eq!(g.phase, PH_J_DYNPITCH);
    assert_eq!(dyn_values(&g), vec![0, 2, 4, 6], "青 2 枚（6）まで");
    let a = *legal(&g).iter().find(|&&a| g.normalize(a)["value"] == 4).unwrap();
    g.step(a);
    // 4 を払う（P のピッチは自動: 青 2 枚しかない）。解決して AP が無いのでターンが終わる
    while g.phase == PH_P {
        g.step(Action::with_card(A_HAND, BLUE));
    }
    pass_until_resolved(&mut g);
    assert_eq!(num_runechants(&g, 0), 2);
    assert!(g.p[0].grave.as_slice().contains(&SONATA_FANTASMIA_BLUE));
}

/// X = 0: 払わずに解決し、Runechant は作らない（PlayAura の数 0 は何もしない、AuraAbilities.php:35）。
#[test]
fn sonata_zero() {
    let mut g = setup(viserai_side(&[SONATA_FANTASMIA_BLUE], &[]), levia_side(&[]));
    g.step(Action::with_card(A_HAND, SONATA_FANTASMIA_BLUE));
    assert_eq!(dyn_values(&g), vec![0]);
    let a = legal(&g)[0];
    g.step(a);
    pass_until_resolved(&mut g);
    assert_eq!(num_runechants(&g, 0), 0);
    assert_eq!(g.p[0].rc_created, 0);
}

/// X = 0 で Mordred Tide の効果があっても Runechant は作らない（PlayAura は数 0 なら Mordred Tide を足す前に戻る、AuraAbilities.php:34・93。
/// 記録 rec_j3/g9367 #3）。
#[test]
fn sonata_zero_with_mordred() {
    let mut g = setup(viserai_side(&[SONATA_FANTASMIA_BLUE], &[]), levia_side(&[]));
    g.add_effect(gravy_engine::effects::viserai_k1::E_MORDRED, 0, 0);
    g.step(Action::with_card(A_HAND, SONATA_FANTASMIA_BLUE));
    let a = legal(&g)[0];
    g.step(a);
    pass_until_resolved(&mut g);
    assert_eq!(num_runechants(&g, 0), 0);
}

/// X ≥ 12（X/2 ≥ 6）: Runechant 6 個と、相手の手札を無作為に 3 枚捨てる（PlayAbilities.php:806-810）。
#[test]
fn sonata_twelve_discards_three() {
    let mut g = setup(viserai_side(&[SONATA_FANTASMIA_BLUE, BLUE, BLUE, BLUE, BLUE], &[]), levia_side(&[VFILL, VFILL, VFILL, VFILL]));
    g.step(Action::with_card(A_HAND, SONATA_FANTASMIA_BLUE));
    assert_eq!(*dyn_values(&g).last().unwrap(), 12);
    let a = *legal(&g).iter().find(|&&a| g.normalize(a)["value"] == 12).unwrap();
    g.step(a);
    for _ in 0..4 {
        g.step(Action::with_card(A_HAND, BLUE));
    }
    pass_until_resolved(&mut g);
    assert_eq!(num_runechants(&g, 0), 6);
    assert_eq!(g.p[1].hand.len(), 1, "相手の手札は 4 − 3");
    assert_eq!(g.p[1].grave.len(), 3);
}

/// Runeblood Barrier: 場に出たとき Runechant 4 個（CRUCards.php:1919-1921）。
#[test]
fn barrier_enters_with_four_runechants() {
    let mut g = setup(viserai_side(&[RUNEBLOOD_BARRIER_YELLOW, BLUE], &[]), levia_side(&[]));
    g.step(Action::with_card(A_HAND, RUNEBLOOD_BARRIER_YELLOW));
    while g.phase == PH_P {
        g.step(Action::with_card(A_HAND, BLUE));
    }
    pass_until_resolved(&mut g);
    assert!(g.p[0].auras.as_slice().contains(&RUNEBLOOD_BARRIER_YELLOW));
    assert_eq!(num_runechants(&g, 0), 4);
}

/// ダメージを防ぐ選択（GetDamagePreventionIndices の MYAURAS、CoreLogic.php:3459-3464）: 選択肢が Barrier だけなら自動で選ばれ
/// （AutopassPhaseWithOneOption）、min(Runechant の数, ダメージ) を防いで同じ数の Runechant を壊す（CRUCards.php:1937-1958）。
/// 同じダメージでは 2 回使えない（Status 1、FINALIZEDAMAGE の ResetAuraStatus で戻る: GameLogic.php:2478）。
/// 壊す選択（PayDamagePreventionCost の ChooseMultiZone）は、Shadow のヒーロー（Levia）からのダメージでは同じリクエストの
/// CheckShadowResist（GameLogic.php:1679-1681、IARShared.php:204-211）が立てた dqVars["may"] が残っていて MAYCHOOSEMULTIZONE
/// （パスあり、1 択でも聞く）。選ぶと入力が切れて dqVars のキーが消え（WriteGamestate.php:67）、残りは CHOOSEMULTIZONE の 1 択で自動
/// （記録 rec_j2/g9274 #25: 1 回選ぶと 4 個とも壊れる）。
#[test]
fn barrier_prevents_by_destroying_runechants() {
    let mut g = setup(viserai_side(&[], &[RUNEBLOOD_BARRIER_YELLOW, RUNECHANT, RUNECHANT]), levia_side(&[]));
    let life = g.p[0].life;
    g.current = 0;
    g.prepend_dq(OP_DEALDAMAGE, 0, 5, false);
    g.process_dq();
    g.macros();
    assert_eq!(g.phase, PH_MAYCHOOSEMZ, "may が残る");
    assert_eq!(g.prompt_card, RUNEBLOOD_BARRIER_YELLOW);
    assert_eq!(g.p[0].life, life, "ダメージの確定は壊す選択の後");
    let l = legal(&g);
    assert_eq!(l.len(), 2, "Runechant 1 つとパス");
    let ch = *l.iter().find(|&&a| a != Action::PASS).unwrap();
    g.step(ch);
    assert_eq!(g.p[0].life, life - 3, "2 を防ぐ");
    assert_eq!(num_runechants(&g, 0), 0, "残りの 1 個は自動で壊れる");
    assert!(g.p[0].auras.as_slice().contains(&RUNEBLOOD_BARRIER_YELLOW), "Barrier は残る");
    assert_eq!(g.p[0].vkj_barrier_used, 0, "FINALIZEDAMAGE で戻る");
    // Runechant が無ければ選択肢に出ない（防がない）
    g.prepend_dq(OP_DEALDAMAGE, 0, 1, false);
    g.process_dq();
    g.macros();
    assert_eq!(g.p[0].life, life - 4);
}

/// MAYCHOOSEMULTIZONE でパスすると MZDestroy（subsequent）が飛び、次の RunechantIndices（subsequent:false、CRUCards.php:1952-1958）から
/// 続くので壊す数が 1 つ減る（防ぐ量は変わらない）。記録 rec_j2/g9286 #102（4 個を壊すところでパス → 3 個壊れる）。
#[test]
fn barrier_pass_destroys_one_fewer() {
    let mut g = setup(viserai_side(&[], &[RUNEBLOOD_BARRIER_YELLOW, RUNECHANT, RUNECHANT, RUNECHANT, RUNECHANT]), levia_side(&[]));
    let life = g.p[0].life;
    g.current = 0;
    g.prepend_dq(OP_DEALDAMAGE, 0, 3, false);
    g.process_dq();
    g.macros();
    assert_eq!(g.phase, PH_MAYCHOOSEMZ);
    g.step(Action::PASS);
    assert_eq!(g.p[0].life, life, "3 を防ぐ");
    assert_eq!(num_runechants(&g, 0), 2, "3 個のうち 2 個だけ壊れる");
}

/// 行動フェイズの始め（StartActionPhaseAbilities、CardLogic.php:693-694 → AuraAbilities.php:910-925）に DESTROY の誘発で壊れて墓地へ
/// （CRUCards.php:1923-1926,1960-1965）。
#[test]
fn barrier_destroyed_at_start_of_action_phase() {
    let mut g = setup(viserai_side(&[], &[RUNEBLOOD_BARRIER_YELLOW]), levia_side(&[]));
    // 開始の層（STARTTURN）を解決したときに誘発する
    viserai_j::start_action_phase(&mut g);
    assert!(g.layers().iter().any(|l| matches!(l.kind, LK_TRIGGER | LK_PRETRIGGER) && l.card == RUNEBLOOD_BARRIER_YELLOW));
    let l = *g.layers().iter().find(|l| l.card == RUNEBLOOD_BARRIER_YELLOW).unwrap();
    viserai_j::process_trigger(&mut g, l);
    assert!(!g.p[0].auras.as_slice().contains(&RUNEBLOOD_BARRIER_YELLOW));
    assert!(g.p[0].grave.as_slice().contains(&RUNEBLOOD_BARRIER_YELLOW));
}
