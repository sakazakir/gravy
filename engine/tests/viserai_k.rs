//! v3 担当 K のカードのテスト（cards/viserai_k.rs）。根拠は Talishar（b34ad12b）の ファイル:行。
//! 局面: p1 = Viserai が先手で M、p2 = Levia（装備なし）。

use gravy_engine::cards::viserai_k::*;
use gravy_engine::cards_gen::*;
use gravy_engine::config::SideConfig;
use gravy_engine::game::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};

const FILL: CardId = GRAVELING_GROWL_RED;
const VFILL: CardId = DREAD_SCREAMER_RED;

fn viserai(hand: &[CardId]) -> SideConfig {
    SideConfig { hero: VISERAI_THE_FORSAKEN, weapons: vec![REAPING_BLADE], hand: hand.to_vec(), deck: vec![VFILL; 20], ..Default::default() }
}

fn levia() -> SideConfig {
    SideConfig { hero: LEVIA_SHADOWBORN_ABOMINATION, weapons: vec![HEXAGORE_THE_DEATH_HYDRA], deck: vec![FILL; 20], ..Default::default() }
}

fn setup(hand: &[CardId]) -> Game {
    Game::new(&Config { p: [viserai(hand), levia()], first: 0, turn: 1 }, 7)
}

fn legal(g: &Game) -> Vec<Action> {
    let mut l = ActionList::default();
    g.legal(&mut l);
    l.as_slice().to_vec()
}

fn effect(g: &Game, id: u8) -> Option<Effect> {
    g.eff[..g.n_eff as usize].iter().copied().find(|e| e.id == id)
}

/// 手札から能力として使い、層を解決するまでパスする。
fn use_from_hand(g: &mut Game, c: CardId) {
    let a = Action::with_card(A_HAND, c);
    assert!(legal(g).contains(&a), "手札から Instant として使える（CoreLogic.php:2173-2176）");
    g.step(a);
    while g.n_layers > 0 && g.phase != PH_P {
        g.step(Action::PASS);
    }
}

/// Haunting Rendition: 手札から使うと自分を捨て（DISCARDCARD、NetworkingLibraries.php:3687-3692）、解決で
/// "haunting_rendition_red-2"（CardLogic.php:1852-1854）。軽減は残りの量まで、残り 2 のとき Runechant（CurrentEffectAbilities.php:1367-1375）。
#[test]
fn haunting_rendition_prevents_two_and_makes_runechant() {
    let mut g = setup(&[HAUNTING_RENDITION_RED, VFILL]);
    use_from_hand(&mut g, HAUNTING_RENDITION_RED);
    assert_eq!(g.p[0].grave.count_up(HAUNTING_RENDITION_RED), 1, "捨てて墓地へ");
    assert_eq!(g.p[0].hand.count(HAUNTING_RENDITION_RED), 0);
    let e = effect(&g, E_HAUNT).expect("効果が置かれる");
    assert_eq!(e.uid, 2);
    assert_eq!(e.player, 0);
    let i = g.eff[..g.n_eff as usize].iter().position(|e| e.id == E_HAUNT).unwrap();
    // 1 点だけ防ぐ: 使う前の残りが 2 なので Runechant、残り 1
    assert_eq!(prevent(&mut g, i, 1), 1);
    assert_eq!(g.p[0].auras.count(RUNECHANT), 1);
    assert_eq!(effect(&g, E_HAUNT).unwrap().uid, 1);
    assert_eq!(effect_name(E_HAUNT, 1).unwrap(), "haunting_rendition_red-1");
    // 3 点: 残り 1 だけ防いで消える。Runechant は増えない
    let i = g.eff[..g.n_eff as usize].iter().position(|e| e.id == E_HAUNT).unwrap();
    assert_eq!(prevent(&mut g, i, 3), 1);
    assert_eq!(g.p[0].auras.count(RUNECHANT), 1);
    assert!(effect(&g, E_HAUNT).is_none());
}

/// Shelter from the Storm: 防御側でないので名前は "Ability" だけ（ボタンなし、CardDictionary.php GetAbilityNames）。
/// "shelter_from_the_storm_red-3"（CardLogic.php:1864-1866）は 1 回のダメージで 1 だけ防ぎ（CurrentEffectAbilities.php:1109-1111,
/// 1387-1393）、FinalizeDamage で名前の数が NumUses に合う（CoreLogic.php:885-898）。3 回で消える。
#[test]
fn shelter_prevents_one_per_damage_three_times() {
    let mut g = setup(&[SHELTER_FROM_THE_STORM_RED, VFILL]);
    use_from_hand(&mut g, SHELTER_FROM_THE_STORM_RED);
    assert_eq!(g.p[0].grave.count_up(SHELTER_FROM_THE_STORM_RED), 1, "能力として使うと捨てる");
    assert_eq!(g.n_chain, 0, "チェインには乗らない");
    for k in (1..=3u16).rev() {
        let e = effect(&g, E_SHELTER).expect("効果が残る");
        assert!(usable(&e));
        assert_eq!(effect_name(e.id, e.uid).unwrap(), format!("shelter_from_the_storm_red-{k}"));
        let i = g.eff[..g.n_eff as usize].iter().position(|e| e.id == E_SHELTER).unwrap();
        assert_eq!(prevent(&mut g, i, 5), 1);
        if k > 1 {
            let e = effect(&g, E_SHELTER).unwrap();
            assert!(!usable(&e), "同じダメージではもう使えない");
            finalize_damage(&mut g, 0);
        }
    }
    assert!(effect(&g, E_SHELTER).is_none(), "3 回使うと消える");
}
