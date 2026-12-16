//! v3 2 回目の担当 H のカードのテスト（cards/viserai_h.rs）。根拠は Talishar（b34ad12b）の ファイル:行。
//! 局面: p1 = Viserai が先手で M、p2 = Levia。

use gravy_engine::cards::viserai_h::*;
use gravy_engine::cards_gen::*;
use gravy_engine::config::SideConfig;
use gravy_engine::game::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};

const FILL: CardId = GRAVELING_GROWL_RED;
const VFILL: CardId = DREAD_SCREAMER_RED;

fn viserai(hand: &[CardId], grave: &[CardId], banish: &[(CardId, bool)]) -> SideConfig {
    SideConfig { hero: VISERAI_THE_FORSAKEN, weapons: vec![REAPING_BLADE], hand: hand.to_vec(), deck: vec![VFILL; 20], grave: grave.to_vec(), banish: banish.to_vec(), ..Default::default() }
}

fn levia(hand: &[CardId], grave: &[CardId]) -> SideConfig {
    SideConfig { hero: LEVIA_SHADOWBORN_ABOMINATION, weapons: vec![HEXAGORE_THE_DEATH_HYDRA], hand: hand.to_vec(), deck: vec![FILL; 20], grave: grave.to_vec(), ..Default::default() }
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

/// Call for Backup（CardLogic.php:4066-4092）: 防御すると誘発。墓地の攻撃の名前が 2 種類以上なら名前の違う 2 枚を選び
/// （VALIDATEALLDIFFERENTNAME、GameLogic.php:2350-2366）、相手が 1 枚を選んで追放、残りはデッキの上（BACKUP、GameLogic.php:4166-4189）。
#[test]
fn call_for_backup_two_different_names() {
    let mg_r = MURMURING_GLOOMBLADE_RED;
    let mg_b = MURMURING_GLOOMBLADE_BLUE;
    let mut g = setup(
        viserai(&[VANTOM_WRAITH_RED, DOOMSDAY_BLUE, DOOMSDAY_BLUE], &[], &[]),
        levia(&[CALL_FOR_BACKUP_RED], &[mg_r, FATE_FORESEEN_RED, mg_b, ENDLESS_MAW_RED]),
    );
    act(&mut g, Action::with_card(A_HAND, VANTOM_WRAITH_RED));
    pay(&mut g);
    pass_until(&mut g, PH_B, 1);
    act(&mut g, Action::with_card(A_HAND, CALL_FOR_BACKUP_RED));
    g.step(Action::PASS);
    pass_until(&mut g, PH_VH_MULTIDISC, 1);
    assert_eq!(phase_name(g.phase), "MULTICHOOSEDISCARD");
    // Fate Foreseen（攻撃でない）は選択肢に無い
    let l = legal(&g);
    assert!(!l.iter().any(|a| a.card() == FATE_FORESEEN_RED));
    // Murmuring Gloomblade を 1 枚選ぶと、もう 1 枚の Murmuring Gloomblade（同じ名前）は選べない
    let first = if mg_r < mg_b { mg_r } else { mg_b };
    let other = if mg_r < mg_b { mg_b } else { mg_r };
    if l.contains(&Action::choose(Z_MYGRAVE, first)) {
        act(&mut g, Action::choose(Z_MYGRAVE, first));
        let l2 = legal(&g);
        assert!(!l2.contains(&Action::choose(Z_MYGRAVE, other)), "同じ名前の 2 枚目は選べない");
        assert!(l2.contains(&Action::choose(Z_MYGRAVE, ENDLESS_MAW_RED)) || ENDLESS_MAW_RED < first);
    }
    while g.phase == PH_VH_MULTIDISC {
        let a = legal(&g)[0];
        g.step(a);
    }
    // 相手（p1）が追放する方を選ぶ
    assert_eq!(g.phase, PH_CHOOSEMZ);
    assert_eq!(g.current, 0);
    assert_eq!(g.n_opts, 2);
    let a = legal(&g)[0];
    let banned = a.card();
    g.step(a);
    assert!(g.p[1].banish.c[..g.p[1].banish.len()].contains(&banned));
    let top = g.p[1].deck.c[0];
    assert_ne!(top, FILL, "選ばれなかった方がデッキの上");
    assert_eq!(g.p[1].grave.len(), 2); // Fate Foreseen と残りの Murmuring Gloomblade（Call for Backup はまだチェイン）
}

/// 名前が 1 種類なら 1 枚、選択肢が 1 つなら自動（AI/PlayerMacros.php:430-437）で、相手の選択も 1 つなので自動。追放されるだけ。
#[test]
fn call_for_backup_single_card_auto() {
    let mut g = setup(viserai(&[VANTOM_WRAITH_RED, DOOMSDAY_BLUE, DOOMSDAY_BLUE], &[], &[]), levia(&[CALL_FOR_BACKUP_RED], &[ENDLESS_MAW_RED]));
    act(&mut g, Action::with_card(A_HAND, VANTOM_WRAITH_RED));
    pay(&mut g);
    pass_until(&mut g, PH_B, 1);
    act(&mut g, Action::with_card(A_HAND, CALL_FOR_BACKUP_RED));
    g.step(Action::PASS);
    for _ in 0..50 {
        if g.p[1].grave.is_empty() {
            break;
        }
        assert_ne!(g.phase, PH_VH_MULTIDISC);
        pay(&mut g);
        let l = legal(&g);
        g.step(if l.contains(&Action::PASS) { Action::PASS } else { l[0] });
    }
    assert_eq!(g.p[1].banish.c[0], ENDLESS_MAW_RED);
    assert_eq!(g.p[1].deck.c[0], FILL);
}

/// Deep Recesses of Existence（CombatChain.php:1717-1723、PENCards.php:4209-4229）: チェインが閉じたとき YESNO。はいなら
/// このカードを裏向きで追放し、ライフを失った側の墓地から 1 枚ずつ追放（相手の墓地は 2 枚なので選ぶ）。
#[test]
fn deep_recesses_banishes_on_close() {
    let mut g = setup(
        viserai(&[DEEP_RECESSES_OF_EXISTENCE_BLUE, DOOMSDAY_BLUE, DOOMSDAY_BLUE], &[VFILL], &[]),
        levia(&[], &[FILL, ENDLESS_MAW_RED]),
    );
    act(&mut g, Action::with_card(A_HAND, DEEP_RECESSES_OF_EXISTENCE_BLUE));
    pay(&mut g);
    pass_until(&mut g, PH_YESNO, 0);
    assert!(g.p[1].health_lost > 0 && g.p[0].health_lost == 0);
    act(&mut g, Action::new(A_YES, 0));
    // 自分はライフを失っていないので相手の墓地だけ。2 枚なので選ぶ
    assert_eq!(g.phase, PH_CHOOSEMZ);
    assert_eq!(g.n_opts, 2);
    act(&mut g, Action::choose(Z_THEIRGRAVE, ENDLESS_MAW_RED));
    assert_eq!(g.p[0].banish.c[0], DEEP_RECESSES_OF_EXISTENCE_BLUE);
    assert!(g.p[0].banish.is_down(0));
    assert_eq!(g.p[1].banish.c[0], ENDLESS_MAW_RED);
    assert!(!g.p[0].grave.c[..g.p[0].grave.len()].contains(&DEEP_RECESSES_OF_EXISTENCE_BLUE));
}

/// いいえなら何もせず、カードは墓地へ。
#[test]
fn deep_recesses_no() {
    let mut g = setup(viserai(&[DEEP_RECESSES_OF_EXISTENCE_BLUE, DOOMSDAY_BLUE, DOOMSDAY_BLUE], &[], &[]), levia(&[], &[FILL]));
    act(&mut g, Action::with_card(A_HAND, DEEP_RECESSES_OF_EXISTENCE_BLUE));
    pay(&mut g);
    pass_until(&mut g, PH_YESNO, 0);
    act(&mut g, Action::new(A_NO, 0));
    assert!(g.p[0].grave.c[..g.p[0].grave.len()].contains(&DEEP_RECESSES_OF_EXISTENCE_BLUE));
    assert!(g.p[1].banish.is_empty());
}

/// Permanent Interment（IARCards.php:8195-8243）: 攻撃時に 0..min(3, 追放の表向きの Shadow) を払い、その枚数を裏向きにして 1 枚ごとに +1。
/// 払えない量（資源＋手札のピッチ値を超える）は合法手に出ない。
#[test]
fn permanent_interment_pay_and_turn_down() {
    let ban = [(ENDLESS_MAW_RED, false), (DOOMSDAY_BLUE, false), (FATE_FORESEEN_RED, false), (DREAD_SCREAMER_RED, false)];
    let mut g = setup(viserai(&[PERMANENT_INTERMENT_BLUE, VFILL, VFILL], &[], &ban), levia(&[], &[]));
    act(&mut g, Action::with_card(A_HAND, PERMANENT_INTERMENT_BLUE));
    pay(&mut g);
    pass_until(&mut g, PH_BUTTON, 0);
    assert!(is_pi_prompt(&g));
    assert_eq!(g.n_opts, 4); // 0..=3（Shadow は 3 枚）
    let l = legal(&g);
    // 手札は赤 2 枚 = ピッチ値 2 まで
    assert_eq!(l.len(), 3);
    act(&mut g, Action::new(A_BUTTON, gravy_engine::cards::viserai::BTN_ARC0 + 2));
    while g.phase == PH_CHOOSEHAND || g.phase == gravy_engine::cards::viserai::PH_CHOOSEHANDCANCEL {
        let a = legal(&g)[0];
        g.step(a);
    }
    assert_eq!(g.phase, PH_VH_MULTIBAN);
    assert_eq!(phase_name(g.phase), "MULTICHOOSEBANISH");
    while g.phase == PH_VH_MULTIBAN {
        let a = legal(&g)[0];
        assert_ne!(a.card(), FATE_FORESEEN_RED, "Shadow でないカードは選べない");
        g.step(a);
    }
    let b = &g.p[0].banish;
    assert_eq!((0..b.len()).filter(|&i| b.is_down(i)).count(), 2);
    assert_eq!(g.eff[..g.n_eff as usize].iter().filter(|e| e.id == E_PERM_INTERMENT).count(), 2);
    assert_eq!(g.cc_pow, 2);
}
