//! 既知情報の追跡（src/know.rs）と観測 v2 の既知情報の区間のテスト。
//! 公開か持ち主だけかの根拠は know.rs の先頭（Talishar b34ad12b の SEAShared.php・OUTShared.php）。

use gravy_engine::cards_gen::*;
use gravy_engine::config::SideConfig;
use gravy_engine::game::*;
use gravy_engine::obs::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};

const S_COMPASS: u8 = 5;

fn side(hand: &[CardId], deck: &[CardId]) -> SideConfig {
    let mut d = deck.to_vec();
    while d.len() < 20 {
        d.push(JITTERY_BONES_BLUE);
    }
    SideConfig {
        hero: GRAVY_BONES_SHIPWRECKED_LOOTER,
        equip: vec![CARRION_CROWN, DEAD_THREADS, GOLD_BAITED_HOOK, MAGE_MASTER_BOOTS, COMPASS_OF_SUNKEN_DEPTHS],
        hand: hand.to_vec(),
        deck: d,
        life: None,
        ..Default::default()
    }
}

fn setup(h1: &[CardId], d1: &[CardId]) -> Game {
    let c = Config { p: [side(h1, d1), side(&[], &[])], first: 0, turn: 1 };
    Game::new(&c, 7)
}

#[track_caller]
fn act(g: &mut Game, a: Action) {
    let mut l = ActionList::default();
    g.legal(&mut l);
    assert!(l.contains(a), "合法でない: kind {} arg {}（phase {}）", a.kind(), a.arg(), phase_name(g.phase));
    g.step(a);
    assert!(g.kn_check().is_ok(), "{:?}", g.kn_check());
}

/// パスを続けて、層・チェインの無い p1 の M（または相手の M）まで進める。
fn settle(g: &mut Game) {
    for _ in 0..50 {
        let window = matches!(g.phase, PH_INSTANT | PH_A | PH_D | PH_B);
        if !window && !(g.phase == PH_M && (g.n_layers > 0 || g.n_chain > 0)) {
            return;
        }
        act(g, Action::PASS);
    }
    panic!("落ち着かない");
}

fn pobs(g: &Game, v: u8) -> Vec<u8> {
    let mut o = vec![0u8; OBS_DIM];
    write_policy_obs(g, v, &mut o);
    o
}

/// 区間の名前 → (先頭, 長さ)
fn seg(name: &str) -> (usize, usize) {
    let mut at = 0;
    for (n, len, _) in obs_layout() {
        if n == name {
            return (at, len);
        }
        at += len;
    }
    panic!("区間 {name} が無い");
}

fn onehot(o: &[u8], name: &str) -> Option<usize> {
    let (a, n) = seg(name);
    o[a..a + n].iter().position(|&x| x != 0)
}

fn count(o: &[u8], name: &str, card: CardId) -> u8 {
    let (a, _) = seg(name);
    o[a + card as usize - 1]
}

#[test]
fn compass_is_seen_by_owner_only() {
    let mut g = setup(&[], &[RIGGERMORTIS_YELLOW]);
    act(&mut g, Action::new(A_EQUIP, S_COMPASS));
    settle(&mut g);
    assert_eq!(g.p[0].kn.top_own, 1);
    assert_eq!(g.p[0].kn.top_pub, 0);
    assert_eq!(g.p[0].kn.ktop[0], RIGGERMORTIS_YELLOW);
    // 持ち主の観測には上のカードが入り、相手の観測には「何枚見たか」だけが入る
    let o0 = pobs(&g, 0);
    assert_eq!(onehot(&o0, "me.known_deck_top0"), Some(RIGGERMORTIS_YELLOW as usize));
    let o1 = pobs(&g, 1);
    assert_eq!(onehot(&o1, "op.known_deck_top0"), None);
    let (a, _) = seg("op.kn.top_own");
    assert_eq!(o1[a], 1);
}

#[test]
fn murderous_rabble_reveal_is_public_and_followed_into_hand() {
    // 上が Riggermortis（黄）のまま残る → 全員が知る → 終わりに引く → 「手札にあると知られている」
    let mut g = setup(&[MURDEROUS_RABBLE_BLUE], &[RIGGERMORTIS_YELLOW]);
    act(&mut g, Action::with_card(A_HAND, MURDEROUS_RABBLE_BLUE));
    settle(&mut g);
    assert_eq!(g.p[0].kn.top_pub, 1, "Rabble の公開で上 1 枚を全員が知る");
    let o1 = pobs(&g, 1);
    assert_eq!(onehot(&o1, "op.known_deck_top0"), Some(RIGGERMORTIS_YELLOW as usize));
    assert_eq!(count(&o1, "op.known.deck", RIGGERMORTIS_YELLOW), 1);
    let o0 = pobs(&g, 0);
    assert_eq!(count(&o0, "me.known.deck", RIGGERMORTIS_YELLOW), 1, "相手が自分について知っていること");
    // 手番を終える（チェインを閉じ、パスで終わりまで進める。引く）
    for _ in 0..200 {
        if g.main == 1 {
            break;
        }
        let mut l = ActionList::default();
        g.legal(&mut l);
        let a = if l.contains(Action::PASS) { Action::PASS } else { l.a[0] };
        act(&mut g, a);
    }
    assert_eq!(g.main, 1);
    assert!(g.p[0].hand.find(RIGGERMORTIS_YELLOW).is_some());
    assert_eq!(g.p[0].kn.khand.as_slice(), &[RIGGERMORTIS_YELLOW]);
    assert_eq!(g.p[0].kn.top_pub, 0);
    let o1 = pobs(&g, 1);
    assert_eq!(count(&o1, "op.known.hand", RIGGERMORTIS_YELLOW), 1);
    // 公開ゾーンへ出たら減る（直接の呼び出しで確かめる: 捨てる経路と同じ関数）
    let mut h = g;
    h.kn_hand_public(0, RIGGERMORTIS_YELLOW);
    assert!(h.p[0].kn.khand.is_empty());
}

#[test]
fn saltwater_swell_reveal() {
    // 上が青ならピッチ置き場へ（デッキに残らない）、青でなければ公開されて上に残る
    let mut g = setup(&[SALTWATER_SWELL_BLUE, TIP_THE_BARKEEP_BLUE], &[RIGGERMORTIS_YELLOW]);
    act(&mut g, Action::with_card(A_HAND, SALTWATER_SWELL_BLUE));
    while g.phase == PH_P {
        let mut l = ActionList::default();
        g.legal(&mut l);
        act(&mut g, l.a[0]);
    }
    settle(&mut g);
    assert_eq!(g.p[0].deck.c[0], RIGGERMORTIS_YELLOW);
    assert_eq!(g.p[0].kn.top_pub, 1);

    let mut g = setup(&[SALTWATER_SWELL_BLUE, TIP_THE_BARKEEP_BLUE], &[AVAST_YE_BLUE, RIGGERMORTIS_YELLOW]);
    act(&mut g, Action::with_card(A_HAND, SALTWATER_SWELL_BLUE));
    while g.phase == PH_P {
        let mut l = ActionList::default();
        g.legal(&mut l);
        act(&mut g, l.a[0]);
    }
    settle(&mut g);
    assert!(g.p[0].pitch.as_slice().contains(&AVAST_YE_BLUE));
    assert_eq!(g.p[0].kn.top_pub, 0, "公開された青はピッチされたので、上の既知は残らない");
}

#[test]
fn deck_bottom_and_shuffle_tracking() {
    // 直接の呼び出しで経路ごとの更新を確かめる
    let mut g = setup(&[], &[AVAST_YE_BLUE, RIGGERMORTIS_YELLOW, SCOOBA_SALTY_SEA_DOG_YELLOW]);
    let n0 = g.p[0].deck.len();
    // 公開されたカードを下へ（ピッチの戻し・Scooba・Tip）
    g.p[0].deck.push(CHUM_FRIENDLY_FIRST_MATE_YELLOW);
    g.kn_put_bottom(0);
    g.p[0].deck.push(TIP_THE_BARKEEP_BLUE);
    g.kn_put_bottom(0);
    assert_eq!(g.p[0].kn.bot_pub, 2);
    assert!(g.kn_check().is_ok());
    // 上を公開 → 上から取り除く
    g.kn_reveal_top(0, 1);
    assert_eq!((g.p[0].kn.top_pub, g.p[0].kn.top_own), (1, 1));
    let c = g.p[0].deck.remove(0);
    g.kn_deck_removed(0, 0, c, false);
    assert_eq!((g.p[0].kn.top_pub, g.p[0].kn.top_own), (0, 0));
    assert!(g.kn_check().is_ok());
    // 切り混ぜ: 下の既知 2 枚は「デッキのどこかにある」へ
    g.kn_shuffle(0);
    assert_eq!(g.p[0].kn.bot_pub, 0);
    let mut kd: Vec<CardId> = g.p[0].kn.kdeck.as_slice().to_vec();
    kd.sort_unstable();
    assert_eq!(kd, vec![CHUM_FRIENDLY_FIRST_MATE_YELLOW, TIP_THE_BARKEEP_BLUE]);
    assert!(g.kn_check().is_ok());
    // 位置の分からないカードを引く → 引いたのが既知のどれかかもしれないので「どこかにある」へ
    g.draw(0, false);
    assert!(g.p[0].kn.kdeck.is_empty());
    assert_eq!(g.p[0].kn.khid.len(), 2);
    assert!(g.kn_check().is_ok());
    // デッキを下の既知の区間まで引くと、引いたカードは「手札にある」と知られる
    let mut g = setup(&[], &[]);
    while g.p[0].deck.len() > 0 {
        g.p[0].deck.remove(0);
    }
    g.p[0].deck.push(CHUM_FRIENDLY_FIRST_MATE_YELLOW);
    g.kn_put_bottom(0);
    g.p[0].deck.push(AVAST_YE_BLUE);
    g.kn_put_bottom(0);
    g.draw(0, false);
    assert_eq!(g.p[0].kn.khand.as_slice(), &[CHUM_FRIENDLY_FIRST_MATE_YELLOW]);
    assert_eq!(g.p[0].kn.bot_pub, 1);
    assert!(g.kn_check().is_ok());
    let _ = n0;
}

#[test]
fn determinize_keeps_public_top_and_known_hand() {
    // Rabble で公開した上と、それを引いた「手札にある」を、相手から見た determinize が保つ
    let mut g = setup(&[MURDEROUS_RABBLE_BLUE], &[RIGGERMORTIS_YELLOW, CHUM_FRIENDLY_FIRST_MATE_YELLOW]);
    act(&mut g, Action::with_card(A_HAND, MURDEROUS_RABBLE_BLUE));
    settle(&mut g);
    for s in 0..20 {
        let mut h = g;
        h.determinize(1, s);
        assert_eq!(h.p[0].deck.c[0], RIGGERMORTIS_YELLOW);
        assert_eq!(pobs(&g, 1), pobs(&h, 1));
        assert!(h.kn_check().is_ok());
    }
    // 持ち主（viewer 0）が Compass で見た上は自分の determinize で動かない、相手の determinize では動きうる
    let mut g = setup(&[], &[RIGGERMORTIS_YELLOW, CHUM_FRIENDLY_FIRST_MATE_YELLOW, SCOOBA_SALTY_SEA_DOG_YELLOW]);
    act(&mut g, Action::new(A_EQUIP, S_COMPASS));
    settle(&mut g);
    let mut moved = false;
    for s in 0..40 {
        let mut h = g;
        h.determinize(0, s);
        assert_eq!(h.p[0].deck.c[0], RIGGERMORTIS_YELLOW);
        let mut h = g;
        h.determinize(1, s);
        moved |= h.p[0].deck.c[0] != RIGGERMORTIS_YELLOW;
        assert!(h.kn_check().is_ok(), "ktop を付け直す");
        assert_eq!(pobs(&g, 1), pobs(&h, 1));
    }
    assert!(moved);
}

#[test]
fn determinize_redraws_game_rng() {
    // ゲームの中の乱数（Call to the Grave の後の切り混ぜ）も引き直す。本当の局の乱数のままだと先読みの中の切り混ぜが本当と同じになる
    let g = setup(&[], &[RIGGERMORTIS_YELLOW, CHUM_FRIENDLY_FIRST_MATE_YELLOW, SCOOBA_SALTY_SEA_DOG_YELLOW]);
    let mut seen = std::collections::HashSet::new();
    for s in 0..8 {
        let mut h = g;
        h.determinize(0, s);
        assert_ne!(h.rng.0, g.rng.0);
        seen.insert(h.rng.0);
        // 同じ種なら同じ（再現できる）
        let mut h2 = g;
        h2.determinize(0, s);
        assert_eq!(h2.rng.0, h.rng.0);
    }
    assert_eq!(seen.len(), 8);
}

#[test]
fn determinize_redeals_intimidated_hand() {
    // v2 K3（PR #22 レビュー 軽微6）: 威圧で裏向きに追放された相手の手札（ban_int）は viewer には何か分からないので、
    // 手札側の山に入れて配り直す。観測（obs.rs は威圧の札を数だけ出す）・既知情報の不変量・カードの総数は変わらない
    let mut g = setup(
        &[RIGGERMORTIS_YELLOW, CHUM_FRIENDLY_FIRST_MATE_YELLOW, SCOOBA_SALTY_SEA_DOG_YELLOW],
        &[MURDEROUS_RABBLE_BLUE, MURDEROUS_RABBLE_BLUE, MURDEROUS_RABBLE_BLUE],
    );
    // 威圧（levia_k3::intimidate と同じ手順）: 手札の 1 枚を取り除き、相手に分からない形で INT として追放する
    let c = g.p[0].hand.remove(0);
    g.kn_hand_private_left(0);
    g.banish_card(c, 0, F_HAND, BM_INT, 0, 0);
    assert!(g.kn_check().is_ok());
    let count = |h: &Game| {
        let mut v: Vec<CardId> = h.p[0].hand.as_slice().iter().chain(h.p[0].deck.as_slice()).copied().collect();
        v.extend(h.p[0].banish.as_slice().iter().copied());
        v.sort_unstable();
        v
    };
    let mut changed = false;
    for s in 0..40 {
        let mut h = g;
        h.determinize(1, s);
        assert_eq!(pobs(&g, 1), pobs(&h, 1));
        assert!(h.kn_check().is_ok(), "{:?}", h.kn_check());
        assert_eq!(count(&g), count(&h));
        assert_eq!(h.p[0].ban_int, g.p[0].ban_int);
        assert!(h.p[0].banish.is_down(0));
        changed |= h.p[0].banish.c[0] != g.p[0].banish.c[0];
        // 持ち主から見た決定化では動かない
        let mut h = g;
        h.determinize(0, s);
        assert_eq!(h.p[0].banish.c[0], g.p[0].banish.c[0]);
    }
    assert!(changed, "威圧で追放された札が配り直されていない");
}
