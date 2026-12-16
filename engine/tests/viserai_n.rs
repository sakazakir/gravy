//! v3 担当 N（cards/viserai_n.rs）: Runechant of Lust のテスト。根拠は Talishar（/tmp/Talishar_n、b34ad12b）の ファイル:行。
//! 局面: p1 = Viserai が先手で M、p2 = Levia。

use gravy_engine::cards::viserai::{num_runechant_tokens, num_runechants};
use gravy_engine::cards::viserai_n::{self, *};
use gravy_engine::cards_gen::*;
use gravy_engine::config::SideConfig;
use gravy_engine::game::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};

const VFILL: CardId = DREAD_SCREAMER_RED;
const LUST: CardId = RUNECHANT_OF_LUST_YELLOW;

fn viserai_side(hand: &[CardId], auras: &[CardId]) -> SideConfig {
    SideConfig { hero: VISERAI_THE_FORSAKEN, weapons: vec![REAPING_BLADE], hand: hand.to_vec(), deck: vec![VFILL; 20], auras: auras.to_vec(), ..Default::default() }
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

fn lust_layers(g: &Game, ab: u8) -> usize {
    g.layers().iter().filter(|l| l.card == LUST && l.ability == ab).count()
}

/// IsRunechant（AuraAbilities.php:1935-1940）: NumRunechants は Lust も数えるが、AuraPlayAbilities の秘術ダメージの誘発
/// （case "runechant"、AuraAbilities.php:1527-1531）はトークンだけ。Grasp のコスト（ARCShared.php:17）も Lust を数える。
#[test]
fn lust_counts_as_runechant() {
    let g = setup(viserai_side(&[VFILL], &[RUNECHANT, LUST]));
    assert_eq!(num_runechants(&g, 0), 2);
    assert_eq!(num_runechant_tokens(&g, 0), 1);
    assert_eq!(gravy_engine::cards::viserai::equip_cost(&g, 0, GRASP_OF_THE_ARKNIGHT), 4);
}

/// 手札から Instant として出せる（M でも相手のターンの INSTANT でも。コスト 0）。解決で場に出る。
#[test]
fn lust_playable_as_instant() {
    let mut g = setup(viserai_side(&[LUST, VFILL], &[]));
    assert!(legal(&g).contains(&Action::with_card(A_HAND, LUST)));
    g.step(Action::with_card(A_HAND, LUST));
    for _ in 0..10 {
        if g.n_layers == 0 {
            break;
        }
        g.step(Action::PASS);
    }
    assert_eq!(g.p[0].auras.as_slice(), &[LUST]);
}

/// 攻撃アクションのプレイ（PermanentPlayAbility、IARCards.php:551-555）で DESTROY の誘発。Runechant の誘発より先に積む
/// （AuraPlayAbilities の最初のループ）。解決で Lust を壊し（墓地へ）、DESTROYED で Runechant を 1 つ（IARCards.php:560-569）。
#[test]
fn lust_destroy_on_attack_play_makes_runechant() {
    let mut g = setup(viserai_side(&[VFILL], &[LUST]));
    viserai_n::card_play_triggers(&mut g, VFILL, F_HAND);
    assert_eq!(lust_layers(&g, TR_N_DESTROY), 1);
    // 起動（場から）・非攻撃では積まない
    let mut g2 = setup(viserai_side(&[VFILL], &[LUST]));
    viserai_n::card_play_triggers(&mut g2, PULL_FROM_BEYOND_BLUE, F_HAND);
    assert_eq!(g2.n_layers, 0);
    // 解決
    let l = Layer { kind: LK_TRIGGER, player: 0, card: LUST, ability: TR_N_DESTROY, ..Default::default() };
    viserai_n::process_trigger(&mut g, l);
    assert!(g.p[0].auras.find(LUST).is_none());
    assert!(g.p[0].grave.as_slice().contains(&LUST));
    assert_eq!(lust_layers(&g, TR_N_DESTROYED), 1);
    let l = Layer { kind: LK_TRIGGER, player: 0, card: LUST, ability: TR_N_DESTROYED, ..Default::default() };
    viserai_n::process_trigger(&mut g, l);
    assert_eq!(num_runechant_tokens(&g, 0), 1);
}

/// Usurp（IARShared.php:22-76）: トークンと Lust があれば選択肢が 2 つ（カード ID ごとに最初の位置）。Lust を奪うと、その DESTROY の
/// 誘発を打ち消し、壊して DESTROYED、UsurpedEffect で "USURPED" の誘発（誘発の順番の鍵も別）。
#[test]
fn usurp_lust() {
    let mut g = setup(viserai_side(&[VFILL], &[RUNECHANT, LUST, RUNECHANT]));
    viserai_n::card_play_triggers(&mut g, VFILL, F_HAND);
    assert_eq!(lust_layers(&g, TR_N_DESTROY), 1);
    // 選択肢（MYAURAS-0・MYAURAS-15）
    let r = viserai_n::exec_op(&mut g, gravy_engine::game::Frame { op: OP_N_USURP_OPTS, player: 0, ..Default::default() }, Lr::Empty);
    assert!(matches!(r, gravy_engine::flow::Ret::Prompt));
    assert_eq!(g.n_opts, 2);
    assert_eq!(g.opts[1].idx(), 1);
    assert!(viserai_n::usurp_do(&mut g, 0, Lr::Mz(gravy_engine::cards::levia_k3::Z_K3, 1)));
    assert_eq!(lust_layers(&g, TR_N_DESTROY), 0, "奪った Lust の誘発は打ち消し");
    assert_eq!(lust_layers(&g, TR_N_DESTROYED), 1);
    assert_eq!(lust_layers(&g, TR_N_USURPED), 1);
    let u = *g.layers().iter().find(|l| viserai_n::is_usurped_layer(l)).unwrap();
    assert_eq!(gravy_engine::cards::v11_k3::order_key(&u), ORDER_KEY_USURPED);
    assert_eq!(gravy_engine::cards::v11_k3::order_key_name(ORDER_KEY_USURPED), "runechant_of_lust_yellow-USURPED");
    assert_eq!(num_runechants(&g, 0), 2);
}

/// Revel in Runeblood の終了フェイズ（DestroyAllThisAura("runechant")、AuraAbilities.php:1755-1766）は Lust も壊す（DESTROYED の誘発）。
#[test]
fn revel_destroys_lust() {
    let mut g = setup(viserai_side(&[VFILL], &[RUNECHANT, LUST]));
    g.add_effect(gravy_engine::cards::viserai_k1::E_REVEL, 0, 0);
    gravy_engine::cards::viserai_k1::begin_end_phase_effects(&mut g);
    assert_eq!(num_runechants(&g, 0), 0);
    assert_eq!(lust_layers(&g, TR_N_DESTROYED), 1);
}
