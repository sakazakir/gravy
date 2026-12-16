//! v3 担当 G のカードのテスト（cards/viserai_g.rs）。根拠は Talishar（b34ad12b）の ファイル:行。
//! 局面: p1 = Viserai が先手で M、p2 = Levia（装備なし）。

use gravy_engine::cards::viserai_g::*;
use gravy_engine::cards_gen::*;
use gravy_engine::config::SideConfig;
use gravy_engine::game::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};

const FILL: CardId = GRAVELING_GROWL_RED;
const VFILL: CardId = DREAD_SCREAMER_RED;
const BLUE: CardId = DEMONBOUND_GLOOMBLADE_BLUE; // ピッチ 3

fn viserai(hand: &[CardId], banish: &[CardId]) -> SideConfig {
    SideConfig {
        hero: VISERAI_THE_FORSAKEN,
        weapons: vec![REAPING_BLADE],
        hand: hand.to_vec(),
        deck: vec![VFILL; 20],
        banish: banish.iter().map(|&c| (c, false)).collect(),
        ..Default::default()
    }
}

fn levia(hand: &[CardId], grave: &[CardId]) -> SideConfig {
    SideConfig { hero: LEVIA_SHADOWBORN_ABOMINATION, weapons: vec![HEXAGORE_THE_DEATH_HYDRA], hand: hand.to_vec(), grave: grave.to_vec(), deck: vec![FILL; 20], ..Default::default() }
}

fn setup(a: SideConfig, b: SideConfig) -> Game {
    Game::new(&Config { p: [a, b], first: 0, turn: 1 }, 7)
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

fn pay(g: &mut Game) {
    while g.phase == PH_P {
        let a = legal(g)[0];
        g.step(a);
    }
}

/// Usurp the Shadow Throne: コスト 13、このターンに Usurp していれば 6 少ない（IARCards.php:2234-2237）。
#[test]
fn usurp_cost_drops_after_usurp() {
    let usurp = Action::with_card(A_HAND, USURP_THE_SHADOW_THRONE_BLUE);
    let mut g = setup(viserai(&[USURP_THE_SHADOW_THRONE_BLUE, BLUE, BLUE], &[]), levia(&[], &[]));
    assert!(!legal(&g).contains(&usurp), "6 の資源ではコスト 13 を払えない");
    g.p[0].usurps = 1;
    assert!(!legal(&g).contains(&usurp), "6 の資源ではコスト 7 も払えない");
    let mut g = setup(viserai(&[USURP_THE_SHADOW_THRONE_BLUE, BLUE, BLUE, BLUE], &[]), levia(&[], &[]));
    assert!(!legal(&g).contains(&usurp));
    g.p[0].usurps = 1;
    act(&mut g, usurp);
    pay(&mut g);
    assert_eq!(g.p[0].res, 2, "9 を出して 7 を払う");
}

/// Usurp the Shadow Throne のヒット（IARCards.php:2248-2262）: 相手の追放の表向きを裏にし、その数だけ失わせて得る。
#[test]
fn usurp_hit_turns_banish_down() {
    let mut cfg_l = levia(&[], &[]);
    cfg_l.banish = vec![(FILL, false), (FILL, true), (FILL, false)];
    let mut cfg_v = viserai(&[USURP_THE_SHADOW_THRONE_BLUE], &[]);
    cfg_v.life = Some(20); // Reaping Blade: ライフが相手より多いと得られない（CoreLogic.php:1168）
    let mut g = setup(cfg_v, cfg_l);
    g.n_chain = 1;
    g.chain[0] = ChainCard { card: USURP_THE_SHADOW_THRONE_BLUE, player: 0, from: F_HAND, ..Default::default() };
    let (l0, l1) = (g.p[0].life, g.p[1].life);
    gravy_engine::cards::hit_effects(&mut g, true);
    let l = g.pop_layer();
    assert_eq!(l.card, USURP_THE_SHADOW_THRONE_BLUE);
    gravy_engine::cards::viserai_g::process_trigger(&mut g, l);
    assert_eq!((0..3).filter(|&i| g.p[1].banish.is_down(i)).count(), 3);
    assert_eq!(g.p[1].life, l1 - 2);
    assert_eq!(g.p[0].life, l0 + 2);
}

/// Dimenxxional Ferryman（IARCards.php:4094-4116）: 追放の Blood Debt の A・AA を選び（1 つなら自動）、go again の後で
/// CHOOSEBOTTOM（選んだ順にデッキの下へ）。
#[test]
fn ferryman_puts_both_on_bottom() {
    let mut g = setup(viserai(&[DIMENXXIONAL_FERRYMAN_BLUE, BLUE], &[USURP_THE_SHADOW_THRONE_BLUE, READ_THE_RUNES_RED]), levia(&[], &[]));
    act(&mut g, Action::with_card(A_HAND, DIMENXXIONAL_FERRYMAN_BLUE));
    pay(&mut g);
    assert_eq!(g.phase, PH_VG_BOTTOM);
    assert_eq!(g.ap, 1, "go again は CHOOSEBOTTOM の前（記録 rec_g g7036 #49）");
    assert_eq!(g.p[0].banish.as_slice(), &[READ_THE_RUNES_RED]);
    act(&mut g, Action::choose(gravy_engine::cards::v11_k2::Z_OPT, USURP_THE_SHADOW_THRONE_BLUE));
    let d = g.p[0].deck.as_slice();
    assert_eq!(&d[d.len() - 2..], &[USURP_THE_SHADOW_THRONE_BLUE, DIMENXXIONAL_FERRYMAN_BLUE]);
    assert!(!g.p[0].grave.as_slice().contains(&DIMENXXIONAL_FERRYMAN_BLUE), "行き先は \"-\"");
}

/// 選べるものが無ければ Ferryman だけデッキの下（IARCards.php:4100-4101、4113-4114）。
#[test]
fn ferryman_alone_goes_bottom() {
    let mut g = setup(viserai(&[DIMENXXIONAL_FERRYMAN_BLUE, BLUE], &[]), levia(&[], &[]));
    act(&mut g, Action::with_card(A_HAND, DIMENXXIONAL_FERRYMAN_BLUE));
    pay(&mut g);
    assert_eq!(*g.p[0].deck.as_slice().last().unwrap(), DIMENXXIONAL_FERRYMAN_BLUE);
    assert_eq!(g.phase, PH_M);
}

/// Invert Existence（MONRuneblade.php:9-15、GameLogic.php:2024-2043）: 相手の墓地から 0〜2 枚を追放し、攻撃アクション 1 枚と
/// 非攻撃アクション 1 枚なら秘術ダメージ 2。
#[test]
fn invert_existence_banishes_and_deals_arcane() {
    let mut g = setup(viserai(&[INVERT_EXISTENCE_BLUE, BLUE], &[]), levia(&[], &[FILL, BLOODRUSH_BELLOW_YELLOW, FILL]));
    act(&mut g, Action::with_card(A_HAND, INVERT_EXISTENCE_BLUE));
    pay(&mut g);
    assert_eq!(g.phase, PH_VG_MULTI);
    // 選ぶのはカード ID の昇順（名前の多重集合と 1 対 1）
    let (a, b) = if FILL < BLOODRUSH_BELLOW_YELLOW { (FILL, BLOODRUSH_BELLOW_YELLOW) } else { (BLOODRUSH_BELLOW_YELLOW, FILL) };
    act(&mut g, Action::choose(Z_THEIRGRAVE, a));
    assert_eq!(g.phase, PH_VG_MULTI);
    assert!(!legal(&g).contains(&Action::choose(Z_THEIRGRAVE, b.min(a))) || a == b);
    act(&mut g, Action::choose(Z_THEIRGRAVE, b));
    assert_eq!(g.p[1].banish.as_slice(), &[FILL, BLOODRUSH_BELLOW_YELLOW], "墓地の添字の順に追放");
    assert_eq!(g.p[1].grave.as_slice(), &[FILL]);
    // 対象はヒーローに決まっていて、Levia に Arcane Barrier は無いので選択なしで当たる
    assert_eq!(g.p[1].life, 40 - 2);
}

/// パスで 0 枚（MULTIREMOVEDISCARD が空。GameLogic.php:2024-2027）。
#[test]
fn invert_existence_zero() {
    let mut g = setup(viserai(&[INVERT_EXISTENCE_BLUE, BLUE], &[]), levia(&[], &[FILL]));
    act(&mut g, Action::with_card(A_HAND, INVERT_EXISTENCE_BLUE));
    pay(&mut g);
    assert_eq!(g.phase, PH_VG_MULTI);
    act(&mut g, Action::PASS);
    assert_eq!(g.p[1].grave.as_slice(), &[FILL]);
    assert!(g.p[1].banish.is_empty());
}

/// Succumb to Temptation（ROSShared.php:226-229、CurrentEffectAbilities.php:50-55,1367-1372）: 効果はリンクを越えて残り、
/// Runeblade の攻撃アクションがヒーローに当たると相手の手札を選んで捨てさせ、効果は消える。
#[test]
fn succumb_discards_on_runeblade_hit() {
    let mut g = setup(viserai(&[SUCCUMB_TO_TEMPTATION_YELLOW, DEMONBOUND_GLOOMBLADE_RED], &[]), levia(&[FILL, BLOODRUSH_BELLOW_YELLOW], &[]));
    act(&mut g, Action::with_card(A_HAND, SUCCUMB_TO_TEMPTATION_YELLOW));
    pay(&mut g);
    assert!(g.has_effect(E_SUCCUMB, 0));
    act(&mut g, Action::with_card(A_HAND, DEMONBOUND_GLOOMBLADE_RED));
    pay(&mut g);
    for _ in 0..30 {
        if g.phase == PH_CHOOSEMZ && g.current == 0 {
            break;
        }
        let l = legal(&g);
        g.step(if l.contains(&Action::PASS) { Action::PASS } else { l[0] });
    }
    assert_eq!(g.phase, PH_CHOOSEMZ, "相手の手札から選ぶ");
    act(&mut g, Action::choose(gravy_engine::cards::levia_k3::Z_K3, BLOODRUSH_BELLOW_YELLOW));
    assert_eq!(g.p[1].hand.as_slice(), &[FILL]);
    assert!(g.p[1].grave.as_slice().contains(&BLOODRUSH_BELLOW_YELLOW));
    assert!(!g.has_effect(E_SUCCUMB, 0));
}
