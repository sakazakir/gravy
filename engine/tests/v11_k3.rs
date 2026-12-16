//! v1.1 担当 K3 のカード（Ally 6 種）と Ally の上限のテスト。期待値は Talishar（b34ad12b）の実機確認
//! （docs/rules_cards_v11_b.md の t 番号）と、K3 の記録（/tmp/agentK3/tr*/、seed 43000 番台）で一致を確かめた挙動。
//! 局面の作り方は tests/rules.rs と同じ（両者 Gravy、装備 1 Carrion Crown、2 Dead Threads、3 Hook、4 Boots、5 Compass）。

use gravy_engine::cards::v11_k3;
use gravy_engine::cards_gen::*;
use gravy_engine::config::SideConfig;
use gravy_engine::game::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};

fn side(hand: &[CardId], deck: &[CardId]) -> SideConfig {
    SideConfig {
        hero: GRAVY_BONES_SHIPWRECKED_LOOTER,
        equip: vec![CARRION_CROWN, DEAD_THREADS, GOLD_BAITED_HOOK, MAGE_MASTER_BOOTS, COMPASS_OF_SUNKEN_DEPTHS],
        hand: hand.to_vec(),
        deck: deck.to_vec(),
        life: None,
        ..Default::default()
    }
}

/// p1 が先手で M にいる局面。デッキを省くと Murderous Rabble で 20 枚まで埋める。
fn setup(h1: &[CardId], h2: &[CardId]) -> Game {
    let fill = || vec![MURDEROUS_RABBLE_BLUE; 20];
    let c = Config { p: [side(h1, &fill()), side(h2, &fill())], first: 0, turn: 1 };
    Game::new(&c, 7)
}

fn put_ally(g: &mut Game, p: usize, card: CardId) -> u16 {
    let uid = g.new_uid();
    g.p[p].add_ally(Ally { card, status: 2, life: ci(card).ally_health, tapped: false, uid, power: 0 });
    uid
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

fn ally(slot: u8) -> Action {
    Action::new(A_ALLY, slot)
}

// ======================= Ally の上限（MAX_ALLY = 24） =======================

/// 攻撃対象（A_TARGET: 0 ヒーロー、1+スロット）と Ally（A_ALLY: スロット）の行動番号が 24 体で重ならない。
#[test]
fn max_ally_action_indices_do_not_overlap() {
    assert_eq!(MAX_ALLY, 24);
    let mut seen = std::collections::BTreeSet::new();
    for i in 0..MAX_ALLY as u8 {
        assert!(seen.insert(Action::new(A_ALLY, i).index()));
    }
    for i in 0..=MAX_ALLY as u8 {
        assert!(seen.insert(Action::new(A_TARGET, i).index()));
    }
    // 区間の外に出ていない（A_ALLY の 24 番目は A_GRAVE の先頭と違う、A_TARGET の 25 番目は A_BUTTON の先頭と違う）
    assert!(!seen.contains(&Action::with_card(A_GRAVE, 1).index()));
    assert!(!seen.contains(&Action::new(A_BUTTON, 0).index()));
    assert!(Action::new(A_ALLY, MAX_ALLY as u8 - 1).index() < ACTION_START[A_ALLY as usize + 1]);
    assert!(Action::new(A_TARGET, MAX_ALLY as u8).index() < ACTION_START[A_TARGET as usize + 1]);
}

/// 25 体目の Ally は入らず、溢れの印が立つ（release でも）。
#[test]
fn ally_overflow_flag() {
    let mut g = setup(&[], &[]);
    for _ in 0..MAX_ALLY {
        put_ally(&mut g, 0, LIMPIT_HOP_A_LONG_YELLOW);
    }
    assert!(!g.p[0].ally_over);
    assert_eq!(g.p[0].n_allies as usize, MAX_ALLY);
    put_ally(&mut g, 0, LIMPIT_HOP_A_LONG_YELLOW);
    assert!(g.p[0].ally_over);
    assert_eq!(g.p[0].n_allies as usize, MAX_ALLY);
}

/// 24 体を並べても攻撃対象の選択肢は 25 個（ヒーロー + 24）で、全部別の行動番号。
#[test]
fn attack_target_with_24_allies() {
    let mut g = setup(&[], &[]);
    put_ally(&mut g, 0, OYSTEN_HEART_OF_GOLD_YELLOW);
    for _ in 0..MAX_ALLY {
        put_ally(&mut g, 1, LIMPIT_HOP_A_LONG_YELLOW);
    }
    act(&mut g, ally(0));
    assert_eq!(g.phase, PH_CHOOSEMZ);
    let l = legal(&g);
    assert_eq!(l.len(), 1 + MAX_ALLY);
    let set: std::collections::BTreeSet<usize> = l.iter().map(|a| a.index()).collect();
    assert_eq!(set.len(), 1 + MAX_ALLY);
    act(&mut g, Action::new(A_TARGET, MAX_ALLY as u8)); // 最後の Ally
    assert_eq!(g.layers()[0].target, g.p[1].allies[MAX_ALLY - 1].uid);
}

/// Config: Ally のカードが MAX_ALLY を超えるデッキ・シナリオはエラー。
#[test]
fn config_rejects_too_many_allies() {
    let mut deck = serde_json::Map::new();
    deck.insert("riggermortis_yellow".into(), 3.into());
    deck.insert("sawbones_dock_hand_yellow".into(), 3.into());
    deck.insert("chum_friendly_first_mate_yellow".into(), 3.into());
    deck.insert("anka_drag_under_yellow".into(), 3.into());
    deck.insert("scooba_salty_sea_dog_yellow".into(), 3.into());
    deck.insert("tip_the_barkeep_blue".into(), 45.into());
    let mk = |d: &serde_json::Map<String, serde_json::Value>| {
        serde_json::json!({"hero": "gravy_bones_shipwrecked_looter", "equip": ["carrion_crown"], "deck": d}).to_string()
    };
    assert!(Config::from_deck_json(&mk(&deck), 1).is_ok()); // 15 体
    deck.insert("tip_the_barkeep_blue".into(), 35.into());
    deck.insert("riches_of_tropal_dhani_yellow".into(), 0.into());
    // v1 のカードだけで 25 体を作るため同名を 5 枚にする（Config はデッキの規則を見ない）
    deck.insert("riggermortis_yellow".into(), 13.into());
    assert!(Config::from_deck_json(&mk(&deck), 1).unwrap_err().contains("MAX_ALLY"));
    // シナリオ: 場 20 体 + 手札 5 枚 = 25
    let p = |allies: usize, hand: usize| {
        serde_json::json!({"hero": "gravy_bones_shipwrecked_looter", "equip": [], "deck": ["tip_the_barkeep_blue"],
            "hand": vec!["riggermortis_yellow"; hand], "allies": vec!["riggermortis_yellow"; allies]})
    };
    let sc = |a: usize, h: usize| serde_json::json!({"p1": p(a, h), "p2": p(0, 0), "first": 1}).to_string();
    assert!(Config::from_scenario_json(&sc(20, 4)).is_ok());
    assert!(Config::from_scenario_json(&sc(20, 5)).unwrap_err().contains("MAX_ALLY"));
}

// ======================= カード =======================

/// Oysten: 相手の Ally がいなければ対象は自動、攻撃コスト 0 で即座に層、AP 1→0、3 点（実機 t14）。
#[test]
fn oysten_attack() {
    let mut g = setup(&[], &[]);
    put_ally(&mut g, 0, OYSTEN_HEART_OF_GOLD_YELLOW);
    put_ally(&mut g, 0, SWABBIE_YELLOW);
    act(&mut g, ally(0));
    assert_eq!(g.ap, 0);
    let life = g.p[1].life;
    pass_until(&mut g, PH_M, 0);
    assert_eq!(g.p[1].life, life - 3);
}

/// Wailer: 攻撃コスト 6（払えなければ合法手に無い）、11 点で体力 1 の Oysten が死ぬ → Oysten の誘発と WATERYGRAVE を
/// 持ち主に ORDERTRIGGERS で聞く。パス（既定）は WATERYGRAVE が先に解決し、どちらの順でも最後は Gold 1 枚・Oysten は裏向き
/// （実機 t3、docs/rules_cards_v11_b.md 0.3。K3 の記録 tr2 で両方の順 14 回が一致）。
#[test]
fn wailer_kills_oysten_order_triggers() {
    for order in [None, Some(0u8), Some(1u8)] {
        let mut g = setup(&[SALTWATER_SWELL_BLUE, SALTWATER_SWELL_BLUE], &[]);
        put_ally(&mut g, 0, WAILER_HUMPERDINCK_YELLOW);
        put_ally(&mut g, 1, OYSTEN_HEART_OF_GOLD_YELLOW);
        assert!(legal(&g).contains(&ally(0)), "青 2 枚で 6 を払える");
        act(&mut g, ally(0));
        act(&mut g, Action::new(A_TARGET, 1));
        pay(&mut g);
        pass_until(&mut g, PH_ORDERTRIG, 1);
        assert_eq!(g.n_opts, 2);
        assert_eq!(v11_k3::order_key_name(g.opts[0].idx() as CardId), "oysten_heart_of_gold_yellow");
        assert_eq!(v11_k3::order_key_name(g.opts[1].idx() as CardId), "WATERYGRAVE");
        let l = legal(&g);
        assert_eq!(l.len(), 2);
        let json: Vec<String> = l.iter().map(|&a| g.normalize(a).to_string()).collect();
        assert!(json.iter().any(|s| s.contains("\"WATERYGRAVE\",\"oysten_heart_of_gold_yellow\"")));
        match order {
            None => g.step(PASS), // ORDERTRIGGERS のパス（既定の順）は合法手に数えない（TALISHAR_PROTOCOL.md §5.3）が入力としては受け付ける
            Some(k) => act(&mut g, Action::new(A_ORDER, k)),
        }
        // パス・k=0（[Oysten, WATERYGRAVE]、後ろほど先に解決）は WATERYGRAVE が上
        let top = g.layers()[0];
        if order == Some(1) {
            assert_eq!(top.ability, v11_k3::TR_OYSTEN);
        } else {
            assert_eq!(top.ability, gravy_engine::cards::TRIG_WATERY_GRAVE);
        }
        pass_until(&mut g, PH_M, 0);
        assert_eq!(g.p[1].count_gold(), 1);
        assert_eq!(g.p[1].gold_created, 1);
        assert_eq!(g.p[1].n_allies, 0);
        assert_eq!(g.p[1].grave.as_slice().last().copied(), Some(OYSTEN_HEART_OF_GOLD_YELLOW));
        assert!(g.p[1].grave.is_down(g.p[1].grave.len() - 1));
    }
}

/// Wailer は 6 を払えないと合法手に無い（Talishar は受け付けて P で詰む: TALISHAR_PROTOCOL.md §5.2）。
#[test]
fn wailer_unaffordable() {
    let mut g = setup(&[SALTWATER_SWELL_BLUE], &[]);
    put_ally(&mut g, 0, WAILER_HUMPERDINCK_YELLOW);
    assert!(!legal(&g).contains(&ally(0)));
}

/// Swabbie: 攻撃コスト 2、7 点（実機 t19）。
#[test]
fn swabbie_attack() {
    let mut g = setup(&[RIGGERMORTIS_YELLOW, SALTWATER_SWELL_BLUE], &[]);
    put_ally(&mut g, 0, SWABBIE_YELLOW);
    act(&mut g, ally(0));
    assert_eq!(g.phase, PH_P);
    assert_eq!(g.p[0].need, 2);
    pay(&mut g);
    let life = g.p[1].life;
    pass_until(&mut g, PH_M, 0);
    assert_eq!(g.p[1].life, life - 7);
    assert_eq!(g.ap, 0);
}

/// Limpit: 攻撃に go again（チェインが閉じた後 AP 0→1。実機 t1）。手札から出すときは go again なし（実機 t18）。
#[test]
fn limpit_go_again_only_when_attacking() {
    let mut g = setup(&[SALTWATER_SWELL_BLUE], &[]);
    put_ally(&mut g, 0, LIMPIT_HOP_A_LONG_YELLOW);
    act(&mut g, ally(0));
    pay(&mut g);
    let life = g.p[1].life;
    pass_until(&mut g, PH_M, 0);
    assert_eq!(g.p[1].life, life - 2);
    assert_eq!(g.ap, 1);

    let mut g = setup(&[LIMPIT_HOP_A_LONG_YELLOW], &[]);
    act(&mut g, Action::with_card(A_HAND, LIMPIT_HOP_A_LONG_YELLOW));
    pass_until(&mut g, PH_M, 0);
    assert_eq!(g.p[0].n_allies, 1);
    assert_eq!(g.ap, 0);
}

/// Chowder: 自分の手番は BUTTONINPUT「Instant,Attack」→ Instant で 1 ライフ回復（実機 t2）。
/// 相手の手番（Wailer の攻撃の層の上）では自動で Instant（実機 t3）。
#[test]
fn chowder_instant_gains_life() {
    let mut g = setup(&[], &[]);
    put_ally(&mut g, 0, CHOWDER_HEARTY_COOK_YELLOW);
    act(&mut g, ally(0));
    assert_eq!(g.phase, PH_BUTTON);
    assert_eq!(g.options_string(), "Instant,Attack");
    act(&mut g, Action::new(A_BUTTON, BTN_INSTANT));
    let life = g.p[0].life;
    pass_until(&mut g, PH_M, 0);
    assert_eq!(g.p[0].life, life + 1);
    assert!(g.p[0].allies[0].tapped);
    assert_eq!(g.ap, 1, "Instant は AP を使わない");

    // 相手の手番
    let mut g = setup(&[SALTWATER_SWELL_BLUE, SALTWATER_SWELL_BLUE], &[]);
    put_ally(&mut g, 0, WAILER_HUMPERDINCK_YELLOW);
    put_ally(&mut g, 1, CHOWDER_HEARTY_COOK_YELLOW);
    act(&mut g, ally(0));
    act(&mut g, Action::new(A_TARGET, 0));
    pay(&mut g);
    pass_until(&mut g, PH_INSTANT, 1);
    let life = g.p[1].life;
    act(&mut g, ally(0));
    assert_ne!(g.phase, PH_BUTTON);
    pass_until(&mut g, PH_M, 0);
    assert_eq!(g.p[1].life, life + 1 - 11);
}

/// Moray: Instant → P（{r}）→ 自分と相手の全部の Ally から選ぶ（同じカードの Ally もスロットで区別: 自分 A_ALLY、相手 A_TARGET）。
/// 力カウンターは攻撃力に足される（実機 t2・t16）。
#[test]
fn moray_power_counter() {
    let mut g = setup(&[SALTWATER_SWELL_BLUE, SALTWATER_SWELL_BLUE], &[]);
    put_ally(&mut g, 0, MORAY_LE_FAY_YELLOW);
    put_ally(&mut g, 0, LIMPIT_HOP_A_LONG_YELLOW);
    put_ally(&mut g, 0, LIMPIT_HOP_A_LONG_YELLOW);
    put_ally(&mut g, 1, WAILER_HUMPERDINCK_YELLOW);
    act(&mut g, ally(0));
    assert_eq!(g.options_string(), "Instant,Attack");
    act(&mut g, Action::new(A_BUTTON, BTN_INSTANT));
    assert_eq!(g.phase, PH_P);
    pay(&mut g);
    assert_eq!(g.phase, PH_CHOOSEMZ);
    assert_eq!(g.options_string(), "MYALLY-0,MYALLY-15,MYALLY-30,THEIRALLY-0");
    let l = legal(&g);
    assert_eq!(l, vec![ally(0), ally(1), ally(2), Action::new(A_TARGET, 1)]);
    assert_eq!(g.normalize(ally(2)).to_string(), r#"{"card":"limpit_hop_a_long_yellow","slot":2,"t":"choose","zone":"myally"}"#);
    act(&mut g, ally(2));
    pass_until(&mut g, PH_M, 0);
    assert_eq!(g.p[0].allies[1].power, 0);
    assert_eq!(g.p[0].allies[2].power, 1);
    assert_eq!(g.snapshot_x()["p1"]["allies"][2][4], "1");
    // 2 体目の Limpit で攻撃（Wailer ではなくヒーローに）→ 3 点
    g.p[0].res = 1;
    act(&mut g, ally(2));
    act(&mut g, Action::new(A_TARGET, 0));
    let life = g.p[1].life;
    pass_until(&mut g, PH_M, 0);
    assert_eq!(g.p[1].life, life - 3);
}

/// Moray: 相手の手番は自動で Instant、Ally が Moray だけなら対象も自動（実機 t13: p1 の攻撃の層で p2 が Moray）。
#[test]
fn moray_auto_target_self() {
    let mut g = setup(&[SALTWATER_SWELL_BLUE, SALTWATER_SWELL_BLUE], &[RIGGERMORTIS_YELLOW, SALTWATER_SWELL_BLUE]);
    put_ally(&mut g, 1, MORAY_LE_FAY_YELLOW);
    act(&mut g, Action::with_card(A_HAND, SALTWATER_SWELL_BLUE));
    pay(&mut g);
    pass_until(&mut g, PH_INSTANT, 1);
    act(&mut g, ally(0));
    assert_eq!(g.phase, PH_P);
    pay(&mut g);
    assert_ne!(g.phase, PH_CHOOSEMZ);
    pass_until(&mut g, PH_M, 0);
    assert_eq!(g.p[1].allies[0].power, 1);
}

/// Moray の Instant は {r} を払えないと出せない（攻撃が出せれば Attack だけ、ボタンの Instant は合法手に無い）。
#[test]
fn moray_instant_unaffordable() {
    let mut g = setup(&[], &[]);
    put_ally(&mut g, 0, MORAY_LE_FAY_YELLOW);
    act(&mut g, ally(0));
    assert_eq!(g.phase, PH_BUTTON);
    assert_eq!(legal(&g), vec![Action::new(A_BUTTON, BTN_ATTACK)]);
}

