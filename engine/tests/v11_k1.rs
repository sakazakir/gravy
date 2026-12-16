//! v1.1 のカード（担当 K1）のテスト: Last Ditch Effort、Loot the Hold、Loot the Arsenal、Sink Below、Skeletal Puppetry、
//! Cheating Scoundrel と、MAYCHOOSEHAND・CHOOSETRIGGERS・wager。
//! 期待値は Talishar（b34ad12b）で確かめた挙動: docs/rules_cards_v11_a.md の実機確認 s1〜s15 と、
//! K1 の記録（/tmp/agentK1/tr*、record.py --swap-from の 6 枚、64 局が最後まで一致）・lock2.py の照合。

use gravy_engine::cards::v11_k1::*;
use gravy_engine::cards_gen::*;
use gravy_engine::config::SideConfig;
use gravy_engine::game::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};

fn side(hand: &[CardId], deck: &[CardId], allies: &[CardId], arsenal: &[CardId]) -> SideConfig {
    SideConfig {
        hero: GRAVY_BONES_SHIPWRECKED_LOOTER,
        equip: vec![CARRION_CROWN, DEAD_THREADS, GOLD_BAITED_HOOK, MAGE_MASTER_BOOTS, COMPASS_OF_SUNKEN_DEPTHS],
        hand: hand.to_vec(),
        deck: deck.to_vec(),
        life: None,
        allies: allies.to_vec(),
        arsenal: arsenal.to_vec(),
        ..Default::default()
    }
}

fn filled(d: &[CardId]) -> Vec<CardId> {
    let mut v = d.to_vec();
    while v.len() < 20 {
        v.push(MURDEROUS_RABBLE_BLUE);
    }
    v
}

fn game(p1: SideConfig, p2: SideConfig) -> Game {
    let c = Config { p: [p1, p2], first: 0, turn: 1 };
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

fn hand(c: CardId) -> Action {
    Action::with_card(A_HAND, c)
}
const PASS: Action = Action::PASS;

fn pay(g: &mut Game) {
    while g.phase == PH_P {
        let a = legal(g)[0];
        g.step(a);
    }
}

/// 優先権の窓のパスを続け、プロンプトか、層の無い M で止まる。B は「ブロックしない」。
fn settle(g: &mut Game) {
    for _ in 0..80 {
        let window = matches!(g.phase, PH_INSTANT | PH_A | PH_D | PH_B);
        if !window && !(g.phase == PH_M && g.n_layers > 0) {
            return;
        }
        act(g, PASS);
    }
    panic!("落ち着かない（{}）", phase_name(g.phase));
}

fn effects(g: &Game) -> Vec<u8> {
    g.eff[..g.n_eff as usize].iter().map(|e| e.id).collect()
}

fn grave(g: &Game, p: usize) -> Vec<CardId> {
    g.p[p].grave.as_slice().to_vec()
}

/// Riggermortis（場の Ally）で攻撃する。対象は相手のヒーロー（相手に Ally がいなければ聞かれない）。
fn ally_attack(g: &mut Game, slot: u8) {
    act(g, Action::new(A_ALLY, slot));
    if g.phase == PH_CHOOSEMZ {
        act(g, Action::new(A_TARGET, 0));
    }
    pay(g);
}

// ======================= Last Ditch Effort =======================

/// s4: デッキ 0 枚で出すと +4 と go again（WTRShared.php:327-333）。効果はリンクの解決で消える（0.1）。
#[test]
fn last_ditch_effort_empty_deck() {
    let mut g = game(side(&[LAST_DITCH_EFFORT_BLUE, SUNKEN_TREASURE_BLUE], &[], &[], &[]), side(&[], &filled(&[]), &[], &[]));
    let life = g.p[1].life;
    act(&mut g, hand(LAST_DITCH_EFFORT_BLUE));
    pay(&mut g);
    settle(&mut g);
    settle(&mut g);
    assert_eq!(g.p[1].life, life - 8);
    assert_eq!(g.ap, 1, "go again");
    assert!(!effects(&g).contains(&E_LDE), "リンクの解決で消える");
}

/// デッキがあれば何も付かない（4 点、go again なし）。
#[test]
fn last_ditch_effort_with_deck() {
    let mut g = game(side(&[LAST_DITCH_EFFORT_BLUE, SUNKEN_TREASURE_BLUE], &filled(&[]), &[], &[]), side(&[], &filled(&[]), &[], &[]));
    let life = g.p[1].life;
    act(&mut g, hand(LAST_DITCH_EFFORT_BLUE));
    pay(&mut g);
    settle(&mut g);
    settle(&mut g);
    assert_eq!(g.p[1].life, life - 4);
    assert_eq!(g.ap, 0);
}

// ======================= Loot the Hold / Loot the Arsenal =======================

/// s1: Loot the Hold → Riggermortis が命中 → 相手の手札があれば先に Gold、続けて相手が 1 枚捨てる（CHOOSEHAND）。
/// go again は付かない（CurrentEffectAbilities.php:482-486）。
#[test]
fn loot_the_hold_hit() {
    let mut g = game(
        side(&[LOOT_THE_HOLD_BLUE, SUNKEN_TREASURE_BLUE], &filled(&[]), &[RIGGERMORTIS_YELLOW], &[]),
        side(&[CHART_THE_HIGH_SEAS_BLUE, RIGGERMORTIS_YELLOW], &filled(&[]), &[], &[]),
    );
    act(&mut g, hand(LOOT_THE_HOLD_BLUE));
    settle(&mut g);
    assert!(effects(&g).contains(&E_LOOT_H));
    assert_eq!(g.ap, 1); // カード自身の go again
    ally_attack(&mut g, 0);
    settle(&mut g);
    // 命中の誘発の層 → 解決すると Gold → 相手の CHOOSEHAND
    assert_eq!(g.phase, PH_CHOOSEHAND);
    assert_eq!(g.current, 1);
    assert_eq!(g.p[0].count_gold(), 1);
    act(&mut g, Action::choose(Z_MYHAND, RIGGERMORTIS_YELLOW));
    assert_eq!(grave(&g, 1), vec![RIGGERMORTIS_YELLOW]);
    settle(&mut g);
    assert!(!effects(&g).contains(&E_LOOT_H), "リンクの解決で消える");
    assert_eq!(g.ap, 0, "Loot は go again を付けない");
}

/// s2: 相手の手札もアーセナルも 0 → 命中しても Gold なし・プロンプトなし。Ally でない攻撃では効果は残る。
#[test]
fn loot_empty_and_non_ally_attack() {
    let mut g = game(
        side(&[LOOT_THE_HOLD_BLUE, GOLDEN_TIPPLE_BLUE, SUNKEN_TREASURE_BLUE], &filled(&[]), &[RIGGERMORTIS_YELLOW], &[]),
        side(&[], &filled(&[]), &[], &[]),
    );
    act(&mut g, hand(LOOT_THE_HOLD_BLUE));
    settle(&mut g);
    act(&mut g, hand(GOLDEN_TIPPLE_BLUE));
    pay(&mut g);
    settle(&mut g);
    if g.phase == PH_MAYCHOOSEMZ {
        act(&mut g, PASS);
    }
    settle(&mut g);
    settle(&mut g);
    assert!(effects(&g).contains(&E_LOOT_H), "Golden Tipple の攻撃では使われない");
}

/// s1: Loot the Hold と Loot the Arsenal が同じ攻撃に乗る → ORDERTRIGGERS（2 通り）。s3: 裏向きのアーセナルも破壊して Gold。
#[test]
fn loot_both_order_and_arsenal() {
    let mut g = game(
        side(&[LOOT_THE_HOLD_BLUE, LOOT_THE_ARSENAL_BLUE, SUNKEN_TREASURE_BLUE], &filled(&[]), &[RIGGERMORTIS_YELLOW], &[]),
        side(&[CHART_THE_HIGH_SEAS_BLUE], &filled(&[]), &[], &[ANKA_DRAG_UNDER_YELLOW]),
    );
    act(&mut g, hand(LOOT_THE_HOLD_BLUE));
    settle(&mut g);
    act(&mut g, hand(LOOT_THE_ARSENAL_BLUE));
    settle(&mut g);
    ally_attack(&mut g, 0);
    settle(&mut g);
    assert_eq!(g.phase, PH_ORDERTRIG);
    assert_eq!(legal(&g).len(), 2);
    // 既定の並び（パス）= 選択肢の最後が先に解決。Hold が先になる並びを選ぶ
    let mut chosen = None;
    for a in legal(&g) {
        let v = g.normalize(a);
        if v["cards"][1] == "loot_the_hold_blue" {
            chosen = Some(a);
        }
    }
    act(&mut g, chosen.expect("Hold が先の並び"));
    settle(&mut g);
    // Hold: Gold → 相手の手札 1 枚は自動で捨てられる。Arsenal: アーセナル（1 枚）は自動で選ばれて破壊 → Gold
    settle(&mut g);
    assert_eq!(g.p[0].count_gold(), 2);
    assert_eq!(g.p[1].arsenal, 0);
    assert!(grave(&g, 1).contains(&ANKA_DRAG_UNDER_YELLOW));
    assert!(grave(&g, 1).contains(&CHART_THE_HIGH_SEAS_BLUE));
}

// ======================= Sink Below（MAYCHOOSEHAND）=======================

/// s7: 防御リアクションで出す → MAYCHOOSEHAND（1 枚でも聞く。パス可）→ 選んだカードをデッキの底へ、1 枚引く。
#[test]
fn sink_below_choose_and_pass() {
    for choose_card in [true, false] {
        let mut g = game(
            side(&[GOLDEN_TIPPLE_BLUE, SUNKEN_TREASURE_BLUE], &filled(&[]), &[], &[]),
            side(&[SINK_BELOW_RED, CHART_THE_HIGH_SEAS_BLUE], &filled(&[FEARLESS_CONFRONTATION_BLUE]), &[], &[]),
        );
        act(&mut g, hand(GOLDEN_TIPPLE_BLUE));
        pay(&mut g);
        for _ in 0..20 {
            if g.phase == PH_D {
                break;
            }
            act(&mut g, PASS);
        }
        assert_eq!((g.phase, g.current), (PH_D, 1));
        act(&mut g, hand(SINK_BELOW_RED));
        settle(&mut g);
        assert_eq!(g.phase, PH_MAYCHOOSEHAND);
        assert_eq!(g.n_opts, 1);
        assert!(legal(&g).contains(&PASS));
        let deck_n = g.p[1].deck.len();
        if choose_card {
            act(&mut g, Action::choose(Z_MYHAND, CHART_THE_HIGH_SEAS_BLUE));
            assert_eq!(*g.p[1].deck.as_slice().last().unwrap(), CHART_THE_HIGH_SEAS_BLUE);
            assert_eq!(g.p[1].hand.as_slice(), &[FEARLESS_CONFRONTATION_BLUE]);
            assert_eq!(g.p[1].deck.len(), deck_n);
        } else {
            act(&mut g, PASS);
            assert_eq!(g.p[1].hand.as_slice(), &[CHART_THE_HIGH_SEAS_BLUE]);
            assert_eq!(g.p[1].deck.len(), deck_n);
        }
        g.kn_check().unwrap();
    }
}

/// s8: Sink Below を出した後に手札が無ければ聞かない。
#[test]
fn sink_below_empty_hand() {
    let mut g = game(side(&[GOLDEN_TIPPLE_BLUE, SUNKEN_TREASURE_BLUE], &filled(&[]), &[], &[]), side(&[SINK_BELOW_RED], &filled(&[]), &[], &[]));
    act(&mut g, hand(GOLDEN_TIPPLE_BLUE));
    pay(&mut g);
    for _ in 0..20 {
        if g.phase == PH_D {
            break;
        }
        act(&mut g, PASS);
    }
    act(&mut g, hand(SINK_BELOW_RED));
    settle(&mut g);
    assert_ne!(g.phase, PH_MAYCHOOSEHAND);
    assert!(g.p[1].hand.is_empty());
}

// ======================= Skeletal Puppetry（代替コスト）=======================

/// s12: 手札の Ally を捨ててコストを払わずに出す（ピッチの前に MAYCHOOSEMULTIZONE）。-PAID はその場で消える。
/// 次の Ally の攻撃に +1 と go again。
#[test]
fn skeletal_puppetry_alt_cost() {
    let mut g = game(
        side(&[SKELETAL_PUPPETRY_BLUE, ANKA_DRAG_UNDER_YELLOW, SUNKEN_TREASURE_BLUE], &filled(&[]), &[RIGGERMORTIS_YELLOW], &[]),
        side(&[], &filled(&[]), &[], &[]),
    );
    let life = g.p[1].life;
    act(&mut g, hand(SKELETAL_PUPPETRY_BLUE));
    assert_eq!(g.phase, PH_MAYCHOOSEMZ);
    assert!(legal(&g).contains(&PASS));
    act(&mut g, Action::choose(Z_MYHAND, ANKA_DRAG_UNDER_YELLOW));
    assert_ne!(g.phase, PH_P, "ピッチは無い");
    assert_eq!(grave(&g, 0), vec![ANKA_DRAG_UNDER_YELLOW]);
    assert_eq!(g.p[0].allies_to_grave, 1);
    assert!(!effects(&g).contains(&E_PUP_PAID));
    settle(&mut g);
    assert!(effects(&g).contains(&E_PUPPETRY));
    ally_attack(&mut g, 0);
    settle(&mut g);
    settle(&mut g);
    let pow = ci(RIGGERMORTIS_YELLOW).power as i16 + 1;
    assert_eq!(g.p[1].life, life - pow);
    assert_eq!(g.ap, 1, "go again");
}

/// パス → 普通に 2 を払う。手札に Ally が無ければ聞かない。
#[test]
fn skeletal_puppetry_pass_pays() {
    let mut g = game(side(&[SKELETAL_PUPPETRY_BLUE, ANKA_DRAG_UNDER_YELLOW, SUNKEN_TREASURE_BLUE], &filled(&[]), &[], &[]), side(&[], &filled(&[]), &[], &[]));
    act(&mut g, hand(SKELETAL_PUPPETRY_BLUE));
    act(&mut g, PASS);
    assert_eq!(g.phase, PH_P);
    let mut g = game(side(&[SKELETAL_PUPPETRY_BLUE, SUNKEN_TREASURE_BLUE, AVAST_YE_BLUE], &filled(&[]), &[], &[]), side(&[], &filled(&[]), &[], &[]));
    act(&mut g, hand(SKELETAL_PUPPETRY_BLUE));
    assert_eq!(g.phase, PH_P, "Ally が無ければ聞かずにピッチへ");
    // 払えず Ally も無いなら出せない（このエンジンの行き止まりの除外）
    let g = game(side(&[SKELETAL_PUPPETRY_BLUE], &filled(&[]), &[], &[]), side(&[], &filled(&[]), &[], &[]));
    assert!(!legal(&g).contains(&hand(SKELETAL_PUPPETRY_BLUE)));
    // 払えなくても手札に Ally があれば出せる
    let g = game(side(&[SKELETAL_PUPPETRY_BLUE, SCOOBA_SALTY_SEA_DOG_YELLOW], &filled(&[]), &[], &[]), side(&[], &filled(&[]), &[], &[]));
    assert!(legal(&g).contains(&hand(SKELETAL_PUPPETRY_BLUE)));
}

// ======================= Cheating Scoundrel（wager）=======================

fn scoundrel_tipple(p2_hand: &[CardId], p1_extra: &[CardId]) -> Game {
    let mut h = vec![CHEATING_SCOUNDREL_RED, GOLDEN_TIPPLE_BLUE, AVAST_YE_BLUE];
    h.extend_from_slice(p1_extra);
    let mut g = game(side(&h, &filled(&[]), &[], &[]), side(p2_hand, &filled(&[]), &[], &[]));
    act(&mut g, hand(CHEATING_SCOUNDREL_RED));
    settle(&mut g);
    assert_eq!(effects(&g), vec![E_CS_BUFF, E_CS_WAGER]);
    act(&mut g, hand(GOLDEN_TIPPLE_BLUE));
    pay(&mut g);
    g
}

/// s9: Scoundrel → Golden Tipple: 攻撃時に wager の誘発、+3 → 4 点 → リンクの解決で wager の勝敗 → 攻撃側に Gold。
/// -BUFF はリンクの解決で消え、-WAGER は残る。
#[test]
fn scoundrel_wager_win() {
    let mut g = scoundrel_tipple(&[], &[]);
    let life = g.p[1].life;
    for _ in 0..40 {
        if g.phase == PH_MAYCHOOSEMZ {
            act(&mut g, PASS);
        } else if matches!(g.phase, PH_INSTANT | PH_A | PH_D | PH_B) || (g.phase == PH_M && g.n_layers > 0) {
            act(&mut g, PASS);
        } else {
            break;
        }
    }
    assert_eq!(g.p[1].life, life - 4);
    assert_eq!(g.p[0].count_gold(), 1);
    assert_eq!(effects(&g).iter().filter(|&&e| e == E_CS_WAGER).count(), 1);
    assert!(!effects(&g).contains(&E_CS_BUFF));
    assert!(!effects(&g).contains(&E_CS_MARK));
}

/// s10: 0 点に防がれる → YESNO（攻撃側）→ YES＋捨てる: 攻撃側に Gold ／ NO: 防御側に Gold。YESNO の時点で -WAGER は消えている。
#[test]
fn scoundrel_wager_lose() {
    for yes in [true, false] {
        let mut g = scoundrel_tipple(&[MURDEROUS_RABBLE_BLUE, JITTERY_BONES_BLUE], &[RIGGERMORTIS_YELLOW]);
        for _ in 0..60 {
            match g.phase {
                PH_MAYCHOOSEMZ => act(&mut g, PASS),
                PH_B if g.current == 1 && !g.p[1].hand.is_empty() => {
                    let c = g.p[1].hand.c[0];
                    act(&mut g, hand(c));
                }
                PH_INSTANT | PH_A | PH_D | PH_B => act(&mut g, PASS),
                PH_M if g.n_layers > 0 => act(&mut g, PASS),
                _ => break,
            }
        }
        assert_eq!(g.phase, PH_YESNO);
        assert_eq!(g.current, 0);
        assert!(!effects(&g).contains(&E_CS_WAGER));
        if yes {
            act(&mut g, Action::new(A_YES, 0));
            assert_eq!(g.phase, PH_MAYCHOOSEHAND);
            act(&mut g, Action::choose(Z_MYHAND, RIGGERMORTIS_YELLOW));
            assert_eq!(g.p[0].count_gold(), 1);
            assert_eq!(g.p[1].count_gold(), 0);
            assert!(grave(&g, 0).contains(&RIGGERMORTIS_YELLOW));
        } else {
            act(&mut g, Action::new(A_NO, 0));
            assert_eq!(g.p[0].count_gold(), 0);
            assert_eq!(g.p[1].count_gold(), 1);
        }
    }
}

/// s15: Ally の攻撃には当たらない（wager の誘発なし、-BUFF は残る、+3 なし）。
#[test]
fn scoundrel_ally_attack_untouched() {
    let mut g = game(side(&[CHEATING_SCOUNDREL_RED, SUNKEN_TREASURE_BLUE], &filled(&[]), &[RIGGERMORTIS_YELLOW], &[]), side(&[], &filled(&[]), &[], &[]));
    let life = g.p[1].life;
    act(&mut g, hand(CHEATING_SCOUNDREL_RED));
    settle(&mut g);
    ally_attack(&mut g, 0);
    settle(&mut g);
    settle(&mut g);
    assert_eq!(g.p[1].life, life - ci(RIGGERMORTIS_YELLOW).power as i16);
    assert!(effects(&g).contains(&E_CS_BUFF));
    assert_eq!(g.p[0].count_gold() + g.p[1].count_gold(), 0);
}

// ======================= CHOOSETRIGGERS =======================

/// 両者の誘発が同時に積まれると、手番に CHOOSETRIGGERS（Mine / Theirs）を聞く（CardLogic.php:488-507）。
/// 例: wager の勝敗（攻撃側）と、攻撃で倒れた防御側の watery grave の Ally の「裏向きにする」誘発（防御側）。
/// "Mine" なら手番の誘発が先に解決する（GameLogic.php:3556）。v1.1 の記録 tr2 で 6 回出て一致。
#[test]
fn choose_triggers_mine_theirs() {
    for mine in [true, false] {
        let mut g = game(
            side(&[CHEATING_SCOUNDREL_RED, GOLDEN_TIPPLE_BLUE, AVAST_YE_BLUE], &filled(&[]), &[], &[]),
            side(&[], &filled(&[]), &[ANKA_DRAG_UNDER_YELLOW], &[]),
        );
        act(&mut g, hand(CHEATING_SCOUNDREL_RED));
        settle(&mut g);
        act(&mut g, hand(GOLDEN_TIPPLE_BLUE));
        if g.phase == PH_CHOOSEMZ {
            act(&mut g, Action::new(A_TARGET, 1)); // Anka を攻撃
        }
        pay(&mut g);
        for _ in 0..60 {
            match g.phase {
                PH_MAYCHOOSEMZ => act(&mut g, PASS),
                PH_INSTANT | PH_A | PH_D | PH_B => act(&mut g, PASS),
                PH_M if g.n_layers > 0 => act(&mut g, PASS),
                _ => break,
            }
        }
        assert_eq!(phase_name(g.phase), "CHOOSETRIGGERS");
        assert_eq!(g.current, 0);
        let l = legal(&g);
        assert_eq!(l, vec![Action::new(A_BUTTON, BTN_MINE), Action::new(A_BUTTON, BTN_THEIRS)]);
        assert_eq!(g.normalize(l[0])["label"], "Mine");
        act(&mut g, l[if mine { 0 } else { 1 }]);
        // 一番上（次に解決）の誘発の持ち主
        let top = g.layers()[0];
        assert_eq!(top.player, if mine { 0 } else { 1 });
    }
}

