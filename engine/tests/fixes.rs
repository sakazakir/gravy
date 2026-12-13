//! Talishar の記録（traces/）との照合で見つかったずれの回帰テスト。1 つのずれに 1 つ。
//! 根拠は Talishar（b34ad12b）の `ファイル:行` と、ずれが出た trace（g<seed>.jsonl #判断点）。
//! 局面の作り方は tests/rules.rs と同じ（両者 Gravy、装備 1 Carrion Crown、2 Dead Threads、3 Hook、4 Boots、5 Compass）。

use gravy_engine::cards_gen::*;
use gravy_engine::config::SideConfig;
use gravy_engine::game::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};

fn side(hand: &[u8], deck: &[u8]) -> SideConfig {
    SideConfig {
        hero: GRAVY_BONES_SHIPWRECKED_LOOTER,
        equip: vec![CARRION_CROWN, DEAD_THREADS, GOLD_BAITED_HOOK, MAGE_MASTER_BOOTS, COMPASS_OF_SUNKEN_DEPTHS],
        hand: hand.to_vec(),
        deck: deck.to_vec(),
        life: None,
    }
}

/// p1 が先手で M にいる局面。デッキを省くと Murderous Rabble で 20 枚まで埋める。
fn setup(h1: &[u8], h2: &[u8], d1: &[u8], d2: &[u8]) -> Game {
    let fill = |d: &[u8]| {
        let mut v = d.to_vec();
        while v.len() < 20 {
            v.push(MURDEROUS_RABBLE_BLUE);
        }
        v
    };
    let c = Config { p: [side(h1, &fill(d1)), side(h2, &fill(d2))], first: 0, turn: 1 };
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

fn hand(c: u8) -> Action {
    Action::new(A_HAND, c)
}
const PASS: Action = Action::PASS;

fn pay(g: &mut Game) {
    while g.phase == PH_P {
        let a = legal(g)[0];
        g.step(a);
    }
}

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

/// Jittery Bones: デッキが空なら選択肢に MYDECK-0 を足さない（SEAShared.php:425-428）。
/// Blood in the Water は空でも足す（CardLogic.php:3891）。trace g1022 #540 など 5 局。
#[test]
fn jittery_bones_no_deck_option_when_deck_empty() {
    let mut g = setup(&[JITTERY_BONES_BLUE, TIP_THE_BARKEEP_BLUE], &[], &[], &[]);
    g.p[0].deck.clear();
    act(&mut g, hand(JITTERY_BONES_BLUE));
    pay(&mut g);
    pass_until(&mut g, PH_MAYCHOOSEMZ, 0);
    assert_eq!(g.options_string(), "MYHAND-0");
}
