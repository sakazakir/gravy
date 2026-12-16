//! v3 担当 B（cards/viserai_k1.rs）のテスト。根拠は Talishar（/tmp/Talishar_b、b34ad12b）の ファイル:行。
//! 局面: p1 = Viserai が先手で M、p2 = Levia（装備なし）。

use gravy_engine::cards::viserai::{self, num_runechants};
use gravy_engine::cards::viserai_k1::{self, *};
use gravy_engine::cards_gen::*;
use gravy_engine::config::SideConfig;
use gravy_engine::game::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};

const FILL: CardId = GRAVELING_GROWL_RED;
const VFILL: CardId = DREAD_SCREAMER_RED;

fn viserai_side(hand: &[CardId], auras: &[CardId]) -> SideConfig {
    SideConfig {
        hero: VISERAI_THE_FORSAKEN,
        weapons: vec![REAPING_BLADE],
        hand: hand.to_vec(),
        deck: vec![VFILL; 20],
        auras: auras.to_vec(),
        ..Default::default()
    }
}

fn levia_side(hand: &[CardId]) -> SideConfig {
    SideConfig { hero: LEVIA_SHADOWBORN_ABOMINATION, weapons: vec![HEXAGORE_THE_DEATH_HYDRA], hand: hand.to_vec(), deck: vec![FILL; 20], ..Default::default() }
}

fn setup(s: SideConfig) -> Game {
    setup2(s, levia_side(&[]))
}

fn setup2(s: SideConfig, o: SideConfig) -> Game {
    Game::new(&Config { p: [s, o], first: 0, turn: 1 }, 7)
}

fn legal(g: &Game) -> Vec<Action> {
    let mut l = ActionList::default();
    g.legal(&mut l);
    l.as_slice().to_vec()
}

#[track_caller]
fn act(g: &mut Game, a: Action) {
    let l = legal(g);
    assert!(l.contains(&a), "合法でない: kind {} arg {}（phase {}）", a.kind(), a.arg(), phase_name(g.phase));
    g.step(a);
}

fn pay(g: &mut Game) {
    while g.phase == PH_P {
        let a = legal(g)[0];
        g.step(a);
    }
}

/// 防御のステップまで（誘発は自動で解決する）。
#[track_caller]
fn to_block(g: &mut Game) {
    for _ in 0..50 {
        pay(g);
        if g.phase == PH_B {
            return;
        }
        let l = legal(g);
        g.step(if l.contains(&Action::PASS) { Action::PASS } else { l[0] });
    }
    panic!("B に届かない（{}）", phase_name(g.phase));
}

/// Usurp（IARShared.php:22-76）: Runechant が 2 つあるとき Gloomblade を出すと 1 つを奪い（誘発 1 つが打ち消される）、
/// usurp した Demonbound は +2（IARCards.php:1110-1124）。残りの 1 つは誘発して 1 点。
#[test]
fn usurp_takes_one_runechant_and_buffs() {
    let mut g = setup(viserai_side(&[DEMONBOUND_GLOOMBLADE_RED, VFILL, VFILL], &[RUNECHANT, RUNECHANT]));
    let life = g.p[1].life;
    act(&mut g, Action::with_card(A_HAND, DEMONBOUND_GLOOMBLADE_RED));
    to_block(&mut g);
    assert_eq!(num_runechants(&g, 0), 0);
    assert_eq!(g.p[1].life, life - 1, "誘発は 1 つだけ（奪った分は打ち消し）");
    assert!(g.has_effect(E_DEMON_R, 0), "demonbound_gloomblade_red の効果");
    assert_eq!(gravy_engine::cards::attack_power(&g), 3 + 2);
}

/// Runechant が無ければ usurp しない（+2 なし）。
#[test]
fn no_runechant_no_usurp() {
    let mut g = setup(viserai_side(&[DEMONBOUND_GLOOMBLADE_RED, VFILL, VFILL], &[]));
    act(&mut g, Action::with_card(A_HAND, DEMONBOUND_GLOOMBLADE_RED));
    to_block(&mut g);
    assert!(!g.has_effect(E_DEMON_R, 0));
    assert_eq!(gravy_engine::cards::attack_power(&g), 3);
}

/// Gloomblade は表向きの追放から出せる（PlayableFromBanish 真、NetworkingLibraries.php:2615-2636 の Pay_resources）。
#[test]
fn gloomblade_playable_from_banish() {
    // 局にこのモジュールのカードがあると追放からのプレイの仕組み（FT_LEVIA_K2）が立つ
    let mut g = setup(viserai_side(&[VFILL, VFILL, CULLINGSONG_GLOOMBLADE_RED], &[]));
    assert_ne!(g.feat & FT_LEVIA_K2, 0);
    g.banish_card(DEMONBOUND_GLOOMBLADE_BLUE, 0, F_DECK, BM_NONE, 0, 1);
    let a = Action::choose(gravy_engine::cards::levia_k2::Z_MYBANISH, DEMONBOUND_GLOOMBLADE_BLUE);
    assert!(legal(&g).contains(&a));
    act(&mut g, a);
    to_block(&mut g);
    assert_eq!(g.chain[0].card, DEMONBOUND_GLOOMBLADE_BLUE);
    assert_eq!(g.chain[0].from, F_BANISH);
}

/// Read the Runes（ARCRuneblade.php:54）は 3 枚、Mordred Tide の効果があると +1（AuraAbilities.php:93）。CS_NumAuras も数える。
#[test]
fn read_the_runes_with_mordred() {
    let mut g = setup(viserai_side(&[VFILL], &[]));
    g.add_effect(E_MORDRED, 0, 0);
    viserai::play_runechant(&mut g, 0, 3);
    assert_eq!(num_runechants(&g, 0), 4);
    assert_eq!(g.p[0].vk1.num_auras, 4);
}

/// Revel in Runeblood（EVRShared.php:338-341）: 非アタックアクション 2 枚以上と攻撃 1 枚以上で 4 枚。
/// 終了フェイズに Runechant を全部壊す（CurrentEffectAbilities.php:2295-2300）。
#[test]
fn revel_condition_and_end_phase() {
    let mut g = setup(viserai_side(&[VFILL], &[]));
    g.p[0].vk1.naa = 2;
    g.p[0].vk1.aa = 1;
    let l = Layer { kind: LK_CARD, player: 0, card: REVEL_IN_RUNEBLOOD_RED, from: F_HAND, ..Default::default() };
    viserai_k1::play_ability(&mut g, l);
    assert_eq!(num_runechants(&g, 0), 4);
    assert!(g.has_effect(E_REVEL, 0));
    viserai_k1::begin_end_phase_effects(&mut g);
    assert_eq!(num_runechants(&g, 0), 0);
    let mut g = setup(viserai_side(&[VFILL], &[]));
    g.p[0].vk1.naa = 1;
    g.p[0].vk1.aa = 1;
    viserai_k1::play_ability(&mut g, l);
    assert_eq!(num_runechants(&g, 0), 0, "Revel 自身だけでは足りない");
}

/// Malefic Incantation（AuraAbilities.php:415-437・1556-1571、CardLogic.php:3538-3547）: 攻撃を出すと（1 ターンに 1 回）
/// カウンターを 1 つ取り除いて Runechant を作り、0 で墓地へ。
#[test]
fn malefic_counts_down() {
    let mut g = setup(viserai_side(&[DEMONBOUND_GLOOMBLADE_BLUE, DEMONBOUND_GLOOMBLADE_BLUE, VFILL, VFILL], &[]));
    g.p[0].auras.push(MALEFIC_INCANTATION_YELLOW);
    g.p[0].vk1.mal[0] = 2;
    act(&mut g, Action::with_card(A_HAND, DEMONBOUND_GLOOMBLADE_BLUE));
    to_block(&mut g);
    assert_eq!(g.p[0].vk1.mal[0] & 0x0F, 1);
    assert_ne!(g.p[0].vk1.mal[0] & MAL_USED, 0);
    assert_eq!(num_runechants(&g, 0), 1, "Malefic の Runechant（この攻撃の後に作られる）");
    // 次のターン（使える回数が戻る）に 0 になって墓地へ
    viserai_k1::reset_turn(&mut g.p[0]);
    g.current = 0;
    viserai_k1::card_play_triggers(&mut g, DEMONBOUND_GLOOMBLADE_BLUE, F_HAND);
    let l = g.layers[..g.n_layers as usize].iter().copied().find(|l| l.card == MALEFIC_INCANTATION_YELLOW).unwrap();
    viserai_k1::process_trigger(&mut g, l);
    assert_eq!(g.p[0].auras.count(MALEFIC_INCANTATION_YELLOW), 0);
    assert_eq!(g.p[0].grave.count_up(MALEFIC_INCANTATION_YELLOW), 1);
}

/// Swarming Gloomveil（CombatChain.php:241-242、CoreLogic.php:2665-2669）: オーラ 1 つで go again、2 つで +1。
#[test]
fn swarming_power_and_go_again() {
    let mut g = setup(viserai_side(&[SWARMING_GLOOMVEIL_RED, VFILL, VFILL], &[]));
    g.p[0].vk1.num_auras = 2;
    act(&mut g, Action::with_card(A_HAND, SWARMING_GLOOMVEIL_RED));
    to_block(&mut g);
    assert_eq!(gravy_engine::cards::attack_power(&g), 4);
    assert!(gravy_engine::cards::attack_has_go_again(&g));
}

/// Bloodfrenzy（IARCards.php:6544-6547）: このターンに相手にダメージを与えていれば go again。
#[test]
fn bloodfrenzy_go_again_after_damage() {
    let mut g = setup(viserai_side(&[BLOODFRENZY_GLOOMBLADE_RED, VFILL, VFILL], &[RUNECHANT]));
    act(&mut g, Action::with_card(A_HAND, BLOODFRENZY_GLOOMBLADE_RED));
    to_block(&mut g);
    assert_eq!(g.p[0].vk1.dealt_opp, 0, "Runechant は奪われて誘発しない");
    assert!(!gravy_engine::cards::attack_has_go_again(&g));
    g.p[0].vk1.dealt_opp = 1;
    assert!(gravy_engine::cards::attack_has_go_again(&g));
}

/// Cullingsong（IARCards.php:3602-3605）: ヒーローに当たると相手が手札を 1 枚追放する（1 枚なら自動）。
#[test]
fn cullingsong_hit_banishes_from_hand() {
    let mut g = setup2(viserai_side(&[CULLINGSONG_GLOOMBLADE_RED, VFILL, VFILL], &[]), levia_side(&[FILL]));
    act(&mut g, Action::with_card(A_HAND, CULLINGSONG_GLOOMBLADE_RED));
    to_block(&mut g);
    for _ in 0..30 {
        if g.p[1].hand.is_empty() {
            break;
        }
        pay(&mut g);
        let l = legal(&g);
        g.step(if l.contains(&Action::PASS) { Action::PASS } else { l[0] });
    }
    assert!(g.p[1].hand.is_empty());
    assert_eq!(g.p[1].banish.count_up(FILL), 1);
}
