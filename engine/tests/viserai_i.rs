//! v3 担当 I（cards/viserai_i.rs）のカードのテスト。根拠は Talishar（b34ad12b）の ファイル:行。
//! p1 = Gravy（添字 0）、p2 = Levia（添字 1）。

use gravy_engine::cards::viserai_i;
use gravy_engine::cards_gen::*;
use gravy_engine::config::SideConfig;
use gravy_engine::game::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};

const GRAVY_EQ: [CardId; 4] = [DEAD_THREADS, GOLD_BAITED_HOOK, MAGE_MASTER_BOOTS, COMPASS_OF_SUNKEN_DEPTHS];

fn gravy() -> SideConfig {
    SideConfig { hero: GRAVY_BONES_SHIPWRECKED_LOOTER, equip: GRAVY_EQ.to_vec(), deck: vec![MURDEROUS_RABBLE_BLUE; 20], ..Default::default() }
}

fn levia(banish: &[CardId]) -> SideConfig {
    SideConfig {
        hero: LEVIA_SHADOWBORN_ABOMINATION,
        weapons: vec![HEXAGORE_THE_DEATH_HYDRA],
        equip: vec![SPOILED_SKULL],
        hand: vec![WRECKER_ROMP_BLUE, WRECKER_ROMP_BLUE],
        deck: vec![WRECKER_ROMP_BLUE; 20],
        banish: banish.iter().map(|&c| (c, false)).collect(),
        ..Default::default()
    }
}

fn legal(g: &Game) -> Vec<Action> {
    let mut l = ActionList::default();
    g.legal(&mut l);
    l.as_slice().to_vec()
}

fn skull_action(g: &Game) -> Option<Action> {
    let i = g.p[1].chr_slot(SPOILED_SKULL)?;
    legal(g).into_iter().find(|a| a.kind() == A_EQUIP && a.arg() as usize == i)
}

/// IsPlayRestricted: 追放領域の表向きの A・AA の名前が 3 種未満なら起動できない（DTDCards.php:2512-2522。同じ名前の色違いは 1 種）。
#[test]
fn skull_needs_three_names() {
    let two = [CLEAVE_THE_HEAVENS_RED, CLEAVE_THE_HEAVENS_BLUE, BLOOD_HARVEST];
    let g = Game::new(&Config { p: [gravy(), levia(&two)], first: 1, turn: 1 }, 7);
    assert_eq!((g.phase, g.current), (PH_M, 1));
    assert!(skull_action(&g).is_none());
    let three = [CLEAVE_THE_HEAVENS_RED, CLEAVE_THE_HEAVENS_BLUE, BLOOD_HARVEST, FALLEN_HERALD_YELLOW];
    let g = Game::new(&Config { p: [gravy(), levia(&three)], first: 1, turn: 1 }, 7);
    assert!(skull_action(&g).is_some());
}

/// 自分を追放し、3 枚を選ぶ（MULTICHOOSEBANISH 3-…-3、DTDCards.php:2525-2532）。同じ名前は 2 枚選べない（SpecificLogic の巻き戻し、
/// :2541-2545）。解決で 3 枚のうち 1 枚が TT になる（:2500-2510）。
#[test]
fn skull_choose_three_and_tt() {
    let ban = [CLEAVE_THE_HEAVENS_RED, CLEAVE_THE_HEAVENS_BLUE, BLOOD_HARVEST, FALLEN_HERALD_YELLOW];
    let mut g = Game::new(&Config { p: [gravy(), levia(&ban)], first: 1, turn: 1 }, 7);
    let a = skull_action(&g).unwrap();
    g.step(a);
    // ピッチ（コスト 1）
    while g.phase == PH_P {
        let a = legal(&g)[0];
        g.step(a);
    }
    assert_eq!(g.phase, viserai_i::PH_I_MULTIBAN);
    assert!(g.p[1].chr_slot(SPOILED_SKULL).is_none(), "Skull は追放された");
    assert!(g.p[1].banish.as_slice().contains(&SPOILED_SKULL));
    // 1 枚目に Cleave（赤）を選ぶと、Cleave（青）は選べない
    let acts = legal(&g);
    let red = *acts.iter().find(|a| a.card() == CLEAVE_THE_HEAVENS_RED).expect("Cleave 赤");
    g.step(red);
    let acts = legal(&g);
    assert!(!acts.iter().any(|a| a.card() == CLEAVE_THE_HEAVENS_BLUE), "同じ名前は選べない");
    while g.phase == viserai_i::PH_I_MULTIBAN {
        let a = legal(&g)[0];
        g.step(a);
    }
    // 解決まで進める
    for _ in 0..6 {
        if g.p[1].ban_tt != 0 || g.n_layers == 0 && g.phase == PH_M && g.current == 1 {
            break;
        }
        g.step(Action::PASS);
    }
    let tt: Vec<CardId> = (0..g.p[1].banish.len()).filter(|&i| g.p[1].ban_tt >> i & 1 != 0).map(|i| g.p[1].banish.c[i]).collect();
    assert_eq!(tt.len(), 1, "1 枚だけ TT");
    assert_ne!(tt[0], CLEAVE_THE_HEAVENS_BLUE);
    assert_ne!(tt[0], SPOILED_SKULL);
}
