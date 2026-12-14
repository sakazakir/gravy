//! v2（Levia）K1 のカードのうち、統合（2026-12-14）で記録との違いから直した点のテスト。
//! p1 = Gravy（添字 0）、p2 = Levia（添字 1）。

use gravy_engine::cards_gen::*;
use gravy_engine::config::SideConfig;
use gravy_engine::game::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};

const GRAVY_EQ: [u8; 4] = [DEAD_THREADS, GOLD_BAITED_HOOK, MAGE_MASTER_BOOTS, COMPASS_OF_SUNKEN_DEPTHS];

fn gravy(equip: &[u8], hand: &[u8], deck: &[u8]) -> SideConfig {
    SideConfig { hero: GRAVY_BONES_SHIPWRECKED_LOOTER, equip: equip.to_vec(), hand: hand.to_vec(), deck: deck.to_vec(), ..Default::default() }
}

fn levia(hand: &[u8], deck: &[u8]) -> SideConfig {
    SideConfig {
        hero: LEVIA_SHADOWBORN_ABOMINATION,
        weapons: vec![HEXAGORE_THE_DEATH_HYDRA],
        hand: hand.to_vec(),
        deck: deck.to_vec(),
        ..Default::default()
    }
}

fn legal(g: &Game) -> Vec<Action> {
    let mut l = ActionList::default();
    g.legal(&mut l);
    l.as_slice().to_vec()
}

/// Consuming Lash（"I,AA"）の名前は GetEasyAbilityNames が必ず 2 つ返し、Blasmophet がいなければ先頭だけになる
/// （IARCards.php:2431-2435、CardDictionary.php:1306-1330）。手札以外（アーセナル）からは先頭が "-" なので出せない。
/// 統合の記録 /tmp/integ/rec/gravy_k3_flexors_vs_levia_all_a/g80206 #82（追放から）で見つかった。
#[test]
fn consuming_lash_from_arsenal_needs_blasmophet() {
    for blasmo in [false, true] {
        let mut l = levia(&[WRECKER_ROMP_BLUE, WRECKER_ROMP_BLUE], &vec![WRECKER_ROMP_BLUE; 20]);
        l.arsenal = vec![CONSUMING_LASH_YELLOW];
        if blasmo {
            l.allies = vec![BLASMOPHET_THE_SOUL_HARVESTER];
        }
        let g = Game::new(&Config { p: [gravy(&GRAVY_EQ, &[], &vec![MURDEROUS_RABBLE_BLUE; 20]), l], first: 1, turn: 1 }, 7);
        assert_eq!((g.phase, g.current), (PH_M, 1));
        assert_eq!(legal(&g).contains(&Action::new(A_ARS_PLAY, 0)), blasmo, "Blasmophet {blasmo}");
    }
}
