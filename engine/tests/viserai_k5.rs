//! v3 K5（cards/viserai_k5.rs）のカードのテスト。根拠は Talishar（b34ad12b）の ファイル:行。
//! p1 = Gravy（添字 0）、p2 = Levia（添字 1）。

use gravy_engine::cards::viserai_k5;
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

/// Consuming Strength は Consuming Lash と同じく、名前が 2 つあって Blasmophet がいなければ先頭（Ability）だけ
/// （IARCards.php:2378-2382）。アーセナルからは Blasmophet がいるときだけ攻撃として出せる。
#[test]
fn consuming_strength_from_arsenal_needs_blasmophet() {
    for blasmo in [false, true] {
        let mut l = levia(&[WRECKER_ROMP_BLUE, WRECKER_ROMP_BLUE]);
        l.arsenal = vec![CONSUMING_STRENGTH_YELLOW];
        if blasmo {
            l.allies = vec![BLASMOPHET_THE_SOUL_HARVESTER];
        }
        let g = Game::new(&Config { p: [gravy(&[]), l], first: 1, turn: 1 }, 7);
        assert_eq!((g.phase, g.current), (PH_M, 1));
        assert_eq!(legal(&g).contains(&Action::new(A_ARS_PLAY, 0)), blasmo, "Blasmophet {blasmo}");
    }
}

/// Pound of Flesh（PENCards.php:3326-3340）: 相手の手札が空なら相手はすぐ 1 点失い、自分は手札から 1 枚選んで追放する。
/// 追放したカードが 6 未満のパワーなら 1 点失う（POUNDOFFLESHCHOICE、GameLogic.php:4213-4216）。
#[test]
fn pound_of_flesh_banish_and_lose() {
    let mut g = Game::new(&Config { p: [gravy(&[]), levia(&[POUND_OF_FLESH_BLUE, WRECKER_ROMP_BLUE, PULL_FROM_BEYOND_BLUE])], first: 1, turn: 1 }, 7);
    assert_eq!((g.phase, g.current), (PH_M, 1));
    let (l0, l1) = (g.p[0].life, g.p[1].life);
    g.step(Action::with_card(A_HAND, POUND_OF_FLESH_BLUE));
    // 解決まで進める（パスだけ）
    for _ in 0..10 {
        if g.phase == PH_CHOOSEMZ {
            break;
        }
        g.step(Action::new(A_PASS, 0));
    }
    assert_eq!(g.phase, PH_CHOOSEMZ);
    assert_eq!(g.current, 1);
    assert_eq!(g.p[0].hand.len(), 0, "{:?}", g.p[0].hand.as_slice());
    assert_eq!(g.p[0].life, l0 - 1, "手札の無い相手はすぐ 1 点失う");
    let acts = legal(&g);
    assert_eq!(acts.len(), 2);
    let a = *acts.iter().find(|a| a.card() == PULL_FROM_BEYOND_BLUE).unwrap();
    g.step(a);
    assert!(g.p[1].banish.as_slice().contains(&PULL_FROM_BEYOND_BLUE));
    assert_eq!(g.p[1].life, l1 - 1, "パワー 6 未満を追放したので 1 点失う");
}

/// Depths of Despair（PENCards.php:2551-2558）: 防御側のものがチェインから墓地へ行くときは代わりに表向きで追放。
/// 攻撃側（手番側）のものは墓地へ。
#[test]
fn depths_of_despair_banished_only_when_defending() {
    let mut g = Game::new(&Config { p: [gravy(&[]), levia(&[])], first: 1, turn: 1 }, 7);
    g.feat |= viserai_k5::FT_VISERAI_K5 | FT_GRAVE_BANISH; // 局に K5 のカードがある印
    let def = g.def();
    let main = g.main;
    g.add_graveyard(DEPTHS_OF_DESPAIR_BLUE, main, false);
    g.add_graveyard(DEPTHS_OF_DESPAIR_BLUE, def, false);
    assert!(g.p[main as usize].grave.as_slice().contains(&DEPTHS_OF_DESPAIR_BLUE));
    assert!(!g.p[def as usize].grave.as_slice().contains(&DEPTHS_OF_DESPAIR_BLUE));
    assert!(g.p[def as usize].banish.as_slice().contains(&DEPTHS_OF_DESPAIR_BLUE));
}

/// Snapdragon Scalers（IsPlayRestricted CardDictionary.php:2488-2492）: 今の攻撃がコスト 1 以下の攻撃アクションカードのときだけ。
#[test]
fn snapdragon_needs_cheap_attack_action() {
    let mut l = levia(&[]);
    l.equip = vec![SNAPDRAGON_SCALERS];
    let mut g = Game::new(&Config { p: [gravy(&[]), l], first: 1, turn: 1 }, 7);
    let i = g.p[1].chr_slot(SNAPDRAGON_SCALERS).unwrap();
    assert!(!viserai_k5::equip_playable(&g, 1, i, PH_A, false, true), "攻撃が無い");
    for (card, ok) in [(BACK_ALLEY_BREAKLINE_RED, true), (WRECKER_ROMP_BLUE, false)] {
        g.chain[0] = ChainCard { card, player: 1, from: F_HAND, ..Default::default() };
        g.n_chain = 1;
        assert_eq!(viserai_k5::equip_playable(&g, 1, i, PH_A, false, true), ok, "{}", ci(card).id);
        assert!(!viserai_k5::equip_playable(&g, 1, i, PH_D, false, true), "D ステップは防御側の窓");
    }
}
