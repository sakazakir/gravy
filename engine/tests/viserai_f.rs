//! v3 担当 F のカード（cards/viserai_f.rs）のテスト。根拠は Talishar（b34ad12b）の ファイル:行。
//! 局面: p1 = Viserai が先手で M、p2 = Levia。

use gravy_engine::cards::viserai::num_runechants;
use gravy_engine::cards::viserai_f::{self, E_MACH};
use gravy_engine::cards_gen::*;
use gravy_engine::config::SideConfig;
use gravy_engine::game::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};

const VFILL: CardId = DREAD_SCREAMER_RED;

fn viserai_side(weapon: CardId, hand: &[CardId], equip: &[CardId], auras: &[CardId]) -> SideConfig {
    SideConfig {
        hero: VISERAI_THE_FORSAKEN,
        weapons: vec![weapon],
        equip: equip.to_vec(),
        hand: hand.to_vec(),
        deck: vec![VFILL; 20],
        auras: auras.to_vec(),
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

/// Spellbound Creepers（CardDictionary.php:2672-2673）: 攻撃アクションカードで攻撃もブロックもしていなければ起動できない。
/// 起動（CharacterAbilities.php:1139-1143）でカウンター 1・使用済み、解決（ELERuneblade.php:44-46）で次のアクションカードが Instant。
#[test]
fn creepers_restriction_and_naa_instant() {
    let mut g = setup(viserai_side(REAPING_BLADE, &[VFILL, VFILL, VFILL], &[SPELLBOUND_CREEPERS], &[]));
    let k = g.p[0].chr_slot(SPELLBOUND_CREEPERS).unwrap();
    let a = Action::new(A_EQUIP, k as u8);
    assert!(!legal(&g).contains(&a), "攻撃していなければ出せない");
    g.p[0].vkf.aa_attacked = 1;
    assert!(legal(&g).contains(&a));
    // 種類 A のカードは CS_NextNAAInstant で Instant（CoreLogic.php:2085）
    g.p[0].vkf.naa_instant = true;
    assert!(viserai_f::can_play_as_instant(&g, MACHINATIONS_OF_DOMINION_BLUE, F_HAND));
    assert!(!viserai_f::can_play_as_instant(&g, VFILL, F_HAND), "攻撃のカードは対象外");
}

/// Creepers の終了時（CharacterAbilities.php:337-339）: このターンの秘術ダメージがカウンターより少なければ壊れる。
#[test]
fn creepers_destroyed_without_arcane() {
    let mut g = setup(viserai_side(REAPING_BLADE, &[], &[SPELLBOUND_CREEPERS], &[]));
    let k = g.p[0].chr_slot(SPELLBOUND_CREEPERS).unwrap();
    g.p[0].chr[k].counters = 1;
    g.p[0].arc_dealt = 1;
    viserai_f::end_turn(&mut g);
    assert_ne!(g.p[0].chr[k].status, 0, "秘術ダメージ 1 ≥ カウンター 1 なら残る");
    g.p[0].arc_dealt = 0;
    viserai_f::end_turn(&mut g);
    assert!(g.p[0].chr_slot(SPELLBOUND_CREEPERS).map_or(true, |k| g.p[0].chr[k].status == 0), "足りなければ壊れる");
}

/// Seven Sin Nebula（IARCards.php:1641-1670）: このターンに追放からプレイしていなければ起動できない。起動でタップ（TapForCost）。
#[test]
fn nebula_needs_play_from_banish() {
    let mut g = setup(viserai_side(SEVEN_SIN_NEBULA, &[VFILL, VFILL], &[], &[]));
    let k = g.p[0].chr_slot(SEVEN_SIN_NEBULA).unwrap();
    let a = Action::new(A_EQUIP, k as u8);
    assert!(!legal(&g).contains(&a));
    g.p[0].vkf.from_banish = 1;
    assert!(legal(&g).contains(&a));
    g.p[0].chr[k].tapped = true;
    assert!(!legal(&g).contains(&a), "タップしていれば出せない");
}

/// Nebula のヒット時（IARCards.php:1658-1664）: Runechant を 1 枚作る。
#[test]
fn nebula_hit_makes_runechant() {
    let mut g = setup(viserai_side(SEVEN_SIN_NEBULA, &[], &[], &[]));
    let l = Layer { kind: LK_TRIGGER, player: 0, card: SEVEN_SIN_NEBULA, ability: viserai_f::TR_VF_HIT, ..Default::default() };
    viserai_f::process_trigger(&mut g, l);
    assert_eq!(num_runechants(&g, 0), 1);
}

/// Machinations of Dominion（CurrentEffectAbilities.php:1842-1844）: 効果が攻撃に当たっていて、CS_NumAuras ≥ 1 なら go again。
#[test]
fn machinations_go_again_needs_aura() {
    let mut g = setup(viserai_side(REAPING_BLADE, &[], &[], &[]));
    g.add_effect(E_MACH, 0, 0);
    let n = g.n_eff as usize - 1;
    g.eff[n].active = true;
    assert!(!viserai_f::attack_go_again(&g));
    g.p[0].vk1.num_auras = 1;
    assert!(viserai_f::attack_go_again(&g));
}
