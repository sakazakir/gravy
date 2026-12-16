//! v3 担当 K3（担当 D）のカードのテスト（cards/viserai_k3.rs）。根拠は Talishar（b34ad12b）の ファイル:行。
//! 局面: p1 = Viserai が先手で M、p2 = Levia（装備なし）。

use gravy_engine::cards::viserai_k3::*;
use gravy_engine::cards_gen::*;
use gravy_engine::config::SideConfig;
use gravy_engine::game::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};

const FILL: CardId = GRAVELING_GROWL_RED;
const VFILL: CardId = DREAD_SCREAMER_RED; // 赤（ピッチ 1）

fn viserai(hand: &[CardId], auras: &[CardId]) -> SideConfig {
    SideConfig { hero: VISERAI_THE_FORSAKEN, weapons: vec![REAPING_BLADE], hand: hand.to_vec(), deck: vec![VFILL; 20], auras: auras.to_vec(), ..Default::default() }
}

fn levia(hand: &[CardId], arsenal: &[CardId], auras: &[CardId]) -> SideConfig {
    SideConfig {
        hero: LEVIA_SHADOWBORN_ABOMINATION,
        weapons: vec![HEXAGORE_THE_DEATH_HYDRA],
        hand: hand.to_vec(),
        arsenal: arsenal.to_vec(),
        deck: vec![FILL; 20],
        auras: auras.to_vec(),
        ..Default::default()
    }
}

fn setup(a: SideConfig, b: SideConfig) -> Game {
    Game::new(&Config { p: [a, b], first: 0, turn: 1 }, 7)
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

fn pay(g: &mut Game) {
    while g.phase == PH_P {
        let a = legal(g)[0];
        g.step(a);
    }
}

#[track_caller]
fn pass_until(g: &mut Game, phase: u8, player: u8) {
    for _ in 0..400 {
        if g.phase == phase && g.current == player {
            return;
        }
        pay(g);
        let l = legal(g);
        g.step(if l.contains(&Action::PASS) { Action::PASS } else { l[0] });
    }
    panic!("{} p{} に届かない（今 {}）", phase_name(phase), player + 1, phase_name(g.phase));
}

/// Command and Conquer: 防御リアクションを出せない（CardDictionary.php:3283-3295）。ヒーローに当たると相手のアーセナルを破壊
/// （ARCGeneric.php:77-82、HeroHitTrigger CardLogic.php:983-984）。
#[test]
fn command_and_conquer_blocks_dr_and_destroys_arsenal() {
    let mut g = setup(viserai(&[COMMAND_AND_CONQUER_RED, VFILL, VFILL], &[]), levia(&[FATE_FORESEEN_RED], &[FILL], &[]));
    act(&mut g, Action::with_card(A_HAND, COMMAND_AND_CONQUER_RED));
    pay(&mut g);
    assert_eq!(g.phase, PH_B);
    g.step(Action::PASS); // ブロックしない
    // 防御側の D は Fate Foreseen を出せない（出せるものが無いので自動でパスされる）
    for _ in 0..20 {
        if g.phase == PH_D && g.current == 1 {
            assert!(!legal(&g).contains(&Action::with_card(A_HAND, FATE_FORESEEN_RED)), "C&C には DR を出せない");
        }
        if g.p[1].arsenal == 0 || g.phase == PH_M {
            break;
        }
        let l = legal(&g);
        g.step(if l.contains(&Action::PASS) { Action::PASS } else { l[0] });
    }
    assert_eq!(g.p[1].arsenal, 0, "アーセナルは破壊される");
    assert!(g.p[1].grave.as_slice().contains(&FILL));
}

/// Pummel: 今の攻撃がコスト 2 以上の攻撃アクションのとき A ステップで出せる（CardDictionary.php:2497-2505）。+4（WTRShared.php:93）。
#[test]
fn pummel_needs_cost_two_attack() {
    // コスト 2 の C&C には出せる
    let mut g = setup(viserai(&[COMMAND_AND_CONQUER_RED, VFILL, VFILL, VFILL, VFILL, PUMMEL_RED], &[]), levia(&[], &[], &[]));
    act(&mut g, Action::with_card(A_HAND, COMMAND_AND_CONQUER_RED));
    pay(&mut g);
    g.step(Action::PASS);
    pass_until(&mut g, PH_A, 0);
    let life = g.p[1].life;
    act(&mut g, Action::with_card(A_HAND, PUMMEL_RED));
    pay(&mut g);
    assert!(g.eff[..g.n_eff as usize].iter().any(|e| e.id == E_PUMMEL && e.active));
    pass_until(&mut g, PH_M, 0);
    assert_eq!(g.p[1].life, life - 10, "6 + 4");

    // コスト 0 の攻撃（Overcrowded）には出せない
    let mut g = setup(viserai(&[OVERCROWDED_BLUE, PUMMEL_RED, VFILL, VFILL], &[]), levia(&[], &[], &[]));
    act(&mut g, Action::with_card(A_HAND, OVERCROWDED_BLUE));
    pay(&mut g);
    for _ in 0..20 {
        if g.current == 0 && g.phase != PH_M {
            assert!(!legal(&g).contains(&Action::with_card(A_HAND, PUMMEL_RED)));
        }
        if g.phase == PH_M && g.n_chain == 0 {
            break;
        }
        let l = legal(&g);
        g.step(if l.contains(&Action::PASS) { Action::PASS } else { l[0] });
    }
}

/// Overcrowded: 攻撃時の誘発で、両者のトークンのオーラの名前の種類の数だけ +N（CardLogic.php:4267-4303）。
/// Runechant 2 枚（1 種）と相手の Gate（1 種）で +2。
#[test]
fn overcrowded_counts_unique_token_auras() {
    let mut g = setup(viserai(&[OVERCROWDED_BLUE, VFILL], &[RUNECHANT, RUNECHANT]), levia(&[], &[], &[GATE_TO_IARATHAEL]));
    act(&mut g, Action::with_card(A_HAND, OVERCROWDED_BLUE));
    pay(&mut g);
    pass_until(&mut g, PH_B, 1);
    // Runechant 2 つの誘発で Runechant は無くなる。残りのトークンは相手の Gate だけ → +1
    assert_eq!(g.chain[0].card, OVERCROWDED_BLUE);
    assert_eq!(g.chain[0].pow_mod, 1);
}

/// Dam the Shadowake: 攻撃側のヒーローが Shadow のとき、防御すると Gate to i'Arathael（IARCards.php:6658-6670）。
#[test]
fn dam_the_shadowake_makes_gate_against_shadow() {
    let mut g = setup(levia(&[FILL, FILL, FILL, FILL], &[], &[]), viserai(&[DAM_THE_SHADOWAKE_RED], &[]));
    act(&mut g, Action::new(A_EQUIP, 1)); // Hexagore で攻撃
    pay(&mut g);
    pass_until(&mut g, PH_B, 1);
    act(&mut g, Action::with_card(A_HAND, DAM_THE_SHADOWAKE_RED));
    g.step(Action::PASS);
    pass_until(&mut g, PH_M, 0);
    assert!(g.p[1].auras.as_slice().contains(&GATE_TO_IARATHAEL));
}
