//! v3 担当 L（cards/viserai_l.rs）のカードのテスト。根拠は Talishar（b34ad12b）の ファイル:行。
//! p1 = Gravy（添字 0）、p2 = Levia（添字 1）。

use gravy_engine::cards::viserai_l;
use gravy_engine::cards_gen::*;
use gravy_engine::config::SideConfig;
use gravy_engine::game::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};

const GRAVY_EQ: [CardId; 4] = [DEAD_THREADS, GOLD_BAITED_HOOK, MAGE_MASTER_BOOTS, COMPASS_OF_SUNKEN_DEPTHS];

fn gravy(hand: &[CardId]) -> SideConfig {
    SideConfig { hero: GRAVY_BONES_SHIPWRECKED_LOOTER, equip: GRAVY_EQ.to_vec(), hand: hand.to_vec(), deck: vec![MURDEROUS_RABBLE_BLUE; 20], ..Default::default() }
}

fn levia(hand: &[CardId]) -> SideConfig {
    SideConfig {
        hero: LEVIA_SHADOWBORN_ABOMINATION,
        weapons: vec![HEXAGORE_THE_DEATH_HYDRA],
        hand: hand.to_vec(),
        deck: vec![WRECKER_ROMP_BLUE; 20],
        ..Default::default()
    }
}

fn legal(g: &Game) -> Vec<Action> {
    let mut l = ActionList::default();
    g.legal(&mut l);
    l.as_slice().to_vec()
}

/// Consuming Appetite の効果があるときだけ Blasmophet, the Insatiable Hunger は攻撃として起動できる（CardDictionary.php:1176-1178）。
/// 起動するとタップする（PayAllyAbilityAdditionalCosts、AllyAbilities.php:698-708）。
#[test]
fn appetite_lets_hunger_attack() {
    for eff in [false, true] {
        let mut l = levia(&[SWING_BIG_RED, WRECKER_ROMP_BLUE]);
        l.allies = vec![BLASMOPHET_THE_INSATIABLE_HUNGER];
        let mut g = Game::new(&Config { p: [gravy(&[]), l], first: 1, turn: 1 }, 7);
        assert_eq!((g.phase, g.current), (PH_M, 1));
        if eff {
            g.add_effect(viserai_l::E_APPETITE, 1, 0);
        }
        let a = Action::new(A_ALLY, 0);
        assert_eq!(legal(&g).contains(&a), eff, "効果 {eff}");
        if eff {
            g.step(a);
            assert!(g.p[1].allies[0].tapped, "タップする");
        }
    }
}

/// Consuming Appetite（windup）は Blasmophet がいなくても手札から能力として出せる（GetAbilityNames に ControlsBlasmo の絞り込みが無い。
/// IARCards.php:4654-4656）。能力のコストは 1（:4650-4653）。
#[test]
fn appetite_ability_without_blasmophet() {
    let g = Game::new(&Config { p: [gravy(&[]), levia(&[CONSUMING_APPETITE_YELLOW, WRECKER_ROMP_BLUE])], first: 1, turn: 1 }, 7);
    assert!(legal(&g).contains(&Action::with_card(A_HAND, CONSUMING_APPETITE_YELLOW)));
}

/// Quicken（WTRCards.php:2062-2089）: 攻撃アクションカードをプレイすると誘発し、Quicken を壊して攻撃に go again。
#[test]
fn quicken_gives_go_again() {
    let mut l = levia(&[NOURISHING_EMPTINESS_RED, WRECKER_ROMP_BLUE, WRECKER_ROMP_BLUE]);
    l.auras = vec![QUICKEN];
    let mut g = Game::new(&Config { p: [gravy(&[]), l], first: 1, turn: 1 }, 7);
    assert!(g.feat & viserai_l::FT_VISERAI_L != 0);
    g.step(Action::with_card(A_HAND, NOURISHING_EMPTINESS_RED));
    for _ in 0..30 {
        if g.n_chain > 0 || g.phase == PH_P {
            if g.phase == PH_P {
                let a = *legal(&g).first().unwrap();
                g.step(a);
                continue;
            }
            break;
        }
        g.step(Action::new(A_PASS, 0));
    }
    assert!(g.n_chain > 0, "攻撃がチェインに乗る");
    assert_eq!(g.p[1].auras.count(QUICKEN), 0, "Quicken は壊れる");
    assert!(gravy_engine::cards::attack_has_go_again(&g), "go again");
}
