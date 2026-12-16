//! v3 担当 V0 の土台（Viserai のヒーロー・Runechant・秘術ダメージ・Reaping Blade・Grasp of the Arknight）のテスト。
//! 根拠は Talishar（/tmp/Talishar、b34ad12b）の ファイル:行。局面: p1 = Viserai が先手で M、p2 = Levia（装備なし）。

use gravy_engine::cards::viserai::{self, *};
use gravy_engine::cards_gen::*;
use gravy_engine::config::SideConfig;
use gravy_engine::game::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};

const FILL: CardId = GRAVELING_GROWL_RED; // 赤・パワー 7・Blood Debt（相手の山札）
const VFILL: CardId = DREAD_SCREAMER_RED; // Viserai の山札の詰め物

fn viserai_side(hand: &[CardId], equip: &[CardId], auras: &[CardId]) -> SideConfig {
    SideConfig {
        hero: VISERAI_THE_FORSAKEN,
        weapons: vec![REAPING_BLADE],
        equip: equip.to_vec(),
        hand: hand.to_vec(),
        deck: vec![VFILL; 20],
        auras: auras.to_vec(),
        ..Default::default()
    }
}

fn levia_side() -> SideConfig {
    SideConfig { hero: LEVIA_SHADOWBORN_ABOMINATION, weapons: vec![HEXAGORE_THE_DEATH_HYDRA], deck: vec![FILL; 20], ..Default::default() }
}

fn setup(s: SideConfig) -> Game {
    Game::new(&Config { p: [s, levia_side()], first: 0, turn: 1 }, 7)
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

/// 支払い（PH_P）は先頭の手でピッチする。
fn pay(g: &mut Game) {
    while g.phase == PH_P {
        let a = legal(g)[0];
        g.step(a);
    }
}

/// 層が無くなるまでパスする（防御・プロンプトでは先頭の手）。
#[track_caller]
fn resolve_layers(g: &mut Game) {
    for _ in 0..200 {
        pay(g);
        if g.n_layers == 0 && g.phase == PH_M {
            return;
        }
        let l = legal(g);
        g.step(if l.contains(&Action::PASS) { Action::PASS } else { l[0] });
    }
    panic!("層が無くならない（{}）", phase_name(g.phase));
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

// ======================= Runechant =======================
/// AuraAbilities.php:1527-1531（攻撃のカードを出すと Runechant 1 枚ごとに誘発）、CardLogic.php:2211-2214（1 点の秘術ダメージ、
/// 自分を壊す）。相手に Arcane Barrier が無ければ選択は出ない。
#[test]
fn runechant_attack_deals_arcane() {
    let mut g = setup(viserai_side(&[BACK_ALLEY_BREAKLINE_RED, VFILL, VFILL], &[], &[RUNECHANT, RUNECHANT]));
    assert_ne!(g.feat & FT_VISERAI, 0);
    assert_eq!(num_runechants(&g, 0), 2);
    let life = g.p[1].life;
    act(&mut g, Action::with_card(A_HAND, BACK_ALLEY_BREAKLINE_RED));
    pay(&mut g);
    // 誘発 2 つは両者に出せるものが無いので自動のパスで解決し、攻撃は防御のステップへ（ProcessMacros）
    assert_eq!(g.phase, PH_B);
    assert_eq!(num_runechants(&g, 0), 0, "誘発の解決で Runechant は壊れる");
    assert_eq!(g.p[1].life, life - 2, "秘術ダメージ 1 点 × 2");
    assert_eq!(g.p[1].health_lost, 2, "CS_HealthLost（CoreLogic.php:1224-1232）");
}

// ======================= Grasp of the Arknight =======================
/// ARCShared.php:17,43,67・ARCRuneblade.php:9: 起動（コスト 2 + Runechant の数、go again）で Runechant を 1 つ作る。
/// 作ると Viserai の誘発（IARCards.php:359-384）でデッキの上を追放する。
#[test]
fn grasp_creates_runechant_and_hero_banishes_top() {
    let mut g = setup(viserai_side(&[VFILL, VFILL], &[GRASP_OF_THE_ARKNIGHT], &[]));
    let slot = (0..g.p[0].n_chr as usize).find(|&i| g.p[0].chr[i].card == GRASP_OF_THE_ARKNIGHT).unwrap();
    assert_eq!(equip_cost(&g, 0, GRASP_OF_THE_ARKNIGHT), 2);
    let deck = g.p[0].deck.len();
    act(&mut g, Action::new(A_EQUIP, slot as u8));
    pay(&mut g);
    resolve_layers(&mut g);
    assert_eq!(num_runechants(&g, 0), 1);
    assert_eq!(g.p[0].rc_created, 1);
    assert_eq!(g.p[0].banish.len(), 1, "Viserai の誘発でデッキの上を追放");
    assert_eq!(g.p[0].deck.len(), deck - 1);
    assert_eq!(g.p[0].chr[0].card, VISERAI_THE_FORSAKEN, "作ったのは 1 枚なので変身しない");
    assert_eq!(g.p[0].chr[slot].status, 1, "1 ターンに 1 回");
    assert_eq!(equip_cost(&g, 0, GRASP_OF_THE_ARKNIGHT), 3, "コストは Runechant の数だけ増える");
}

// ======================= 変身（Usurper）=======================
/// IARCards.php:366-374: 誘発の解決で、このターンに Runechant を 3 枚以上作っていれば Viserai, Usurper になり、
/// CS_OriginalHero に元のカードを残す。Usurper になった後の誘発もデッキの上は追放する。
#[test]
fn three_runechants_transform_to_usurper() {
    let mut g = setup(viserai_side(&[VFILL, VFILL], &[], &[]));
    for _ in 0..3 {
        viserai::play_runechant(&mut g, 0, 1);
    }
    assert_eq!(g.n_layers, 3, "作るたびに誘発");
    resolve_layers(&mut g);
    assert_eq!(g.p[0].chr[0].card, VISERAI_USURPER);
    assert_eq!(g.p[0].orig_hero, VISERAI_THE_FORSAKEN);
    assert_eq!(g.p[0].banish.len(), 3);
    assert_eq!(num_runechants(&g, 0), 3);
}

/// 2 枚では変身しない。
#[test]
fn two_runechants_no_transform() {
    let mut g = setup(viserai_side(&[VFILL, VFILL], &[], &[]));
    viserai::play_runechant(&mut g, 0, 2);
    resolve_layers(&mut g);
    assert_eq!(g.p[0].chr[0].card, VISERAI_THE_FORSAKEN);
    assert_eq!(g.p[0].banish.len(), 1, "1 回の PlayAura で誘発は 1 つ");
}

/// IARCards.php:409-418: Usurper は終了フェイズに、Gate を作った・使った（CS_IARGatesMadeorUsed ≥ 1）なら「玉座を捨てるか」を聞き、
/// はいなら元のヒーロー（CS_OriginalHero）に戻る。
#[test]
fn usurper_forsake_yes_returns_to_original() {
    let mut g = setup(viserai_side(&[VFILL, VFILL], &[], &[]));
    viserai::play_runechant(&mut g, 0, 3);
    resolve_layers(&mut g);
    // 1 回の PlayAura（3 枚）で誘発は 1 つ、CS_NumRunechantsCreated は 3
    assert_eq!(g.p[0].chr[0].card, VISERAI_USURPER);
    g.create_gate(0);
    pass_until(&mut g, PH_YESNO, 0);
    act(&mut g, Action::new(A_YES, 0));
    assert_eq!(g.p[0].chr[0].card, VISERAI_THE_FORSAKEN);
}

#[test]
fn usurper_forsake_no_keeps_usurper() {
    let mut g = setup(viserai_side(&[VFILL, VFILL], &[], &[]));
    viserai::play_runechant(&mut g, 0, 3);
    resolve_layers(&mut g);
    g.create_gate(0);
    pass_until(&mut g, PH_YESNO, 0);
    act(&mut g, Action::new(A_NO, 0));
    assert_eq!(g.p[0].chr[0].card, VISERAI_USURPER);
}

/// Gate を作っていなければ聞かない（ターンが相手に移る）。
#[test]
fn usurper_without_gate_no_prompt() {
    let mut g = setup(viserai_side(&[VFILL, VFILL], &[], &[]));
    viserai::play_runechant(&mut g, 0, 3);
    resolve_layers(&mut g);
    for _ in 0..400 {
        assert_ne!(g.phase, PH_YESNO, "Gate なしで YESNO が出た");
        if g.main == 1 {
            break;
        }
        pay(&mut g);
        let l = legal(&g);
        g.step(if l.contains(&Action::PASS) { Action::PASS } else { l[0] });
    }
    assert_eq!(g.main, 1);
    assert_eq!(g.p[0].chr[0].card, VISERAI_USURPER);
}

// ======================= Reaping Blade =======================
/// CoreLogic.php:1168: どちらかに Reaping Blade があり、得る側のライフが相手より多ければライフを得ない。
#[test]
fn reaping_blade_prevents_life_gain_when_ahead() {
    let mut g = setup(viserai_side(&[VFILL], &[], &[]));
    g.p[0].life = 20;
    g.p[1].life = 15;
    g.gain_life(0, 2);
    assert_eq!(g.p[0].life, 20, "多い側は得ない");
    g.gain_life(1, 2);
    assert_eq!(g.p[1].life, 17, "少ない側は得る");
    g.p[1].life = 20;
    g.gain_life(1, 1);
    assert_eq!(g.p[1].life, 21, "同じなら得る");
}

// ======================= 秘術ダメージと Arcane Barrier =======================
/// ArcaneBarrierChoices（ARCWizard.php:813-887）: 防げる量の選択肢は 0..=min(barrier, ダメージ, 払える量)。
#[test]
fn barrier_amounts_of_pool_cards() {
    assert_eq!(barrier_amount(NULLRUNE_GLOVES), 1);
    assert_eq!(barrier_amount(SPOILED_SKULL), 1);
    assert_eq!(barrier_amount(VFILL), 0);
}
