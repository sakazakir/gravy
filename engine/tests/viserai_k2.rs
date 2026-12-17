//! v3 担当 C（cards/viserai_k2.rs: Viserai・Arknight・Ursur・Gate の系）のテスト。
//! 根拠は Talishar（/tmp/Talishar、b34ad12b）の ファイル:行。局面: p1 = Viserai が先手で M、p2 = Levia（装備なし）。

use gravy_engine::cards::levia_k2;
use gravy_engine::cards::levia_k3::Z_K3;
use gravy_engine::cards::viserai::{self, num_runechants, BTN_ARC0};
use gravy_engine::cards::viserai_k2::*;
use gravy_engine::cards_gen::*;
use gravy_engine::config::SideConfig;
use gravy_engine::game::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};

const FILL: CardId = GRAVELING_GROWL_RED;
const VFILL: CardId = DREAD_SCREAMER_RED; // Shadow・Blood Debt・Runeblade でない攻撃

fn viserai_side(hand: &[CardId], banish: &[CardId], auras: &[CardId]) -> SideConfig {
    SideConfig {
        hero: VISERAI_THE_FORSAKEN,
        weapons: vec![REAPING_BLADE],
        hand: hand.to_vec(),
        deck: vec![VFILL; 20],
        banish: banish.iter().map(|&c| (c, false)).collect(),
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

/// 層が無くなって M に戻るか、選択のプロンプトが出るまで進める（支払いは先頭の手）。
#[track_caller]
fn resolve(g: &mut Game) {
    for _ in 0..200 {
        if matches!(g.phase, PH_CHOOSEMZ | PH_MAYCHOOSEMZ | PH_BUTTON | PH_OPT) || (g.phase == PH_M && g.n_layers == 0) {
            return;
        }
        let l = legal(g);
        g.step(if l.contains(&Action::PASS) { Action::PASS } else { l[0] });
    }
    panic!("解決が終わらない（{}）", phase_name(g.phase));
}

/// CoreLogic.php:4049・CardLogic.php:2222-2224: Arknight Shard をピッチすると誘発、解決で Runechant。
/// Otherworldly Sins（IARCards.php:2148-2151）の Runechant と合わせて 2 枚、効果が 1 つ。
#[test]
fn arknight_shard_pitch_and_otherworldly_sins() {
    let mut g = setup(viserai_side(&[OTHERWORLDLY_SINS_RED, ARKNIGHT_SHARD_BLUE], &[], &[]));
    act(&mut g, Action::with_card(A_HAND, OTHERWORLDLY_SINS_RED));
    resolve(&mut g); // ピッチできるカードが 1 枚なので支払いは自動
    assert_eq!(g.p[0].pitch.as_slice(), &[ARKNIGHT_SHARD_BLUE]);
    assert_eq!(num_runechants(&g, 0), 2);
    assert!(g.has_effect(E_OTHERWORLDLY, 0));
}

/// IARCards.php:1012-1014: Soul of Existence をピッチすると 1 ライフを失う。
#[test]
fn soul_of_existence_loses_life() {
    let mut g = setup(viserai_side(&[OTHERWORLDLY_SINS_RED, SOUL_OF_EXISTENCE_PURPLE], &[], &[]));
    let life = g.p[0].life;
    act(&mut g, Action::with_card(A_HAND, OTHERWORLDLY_SINS_RED));
    resolve(&mut g);
    assert_eq!(g.p[0].pitch.as_slice(), &[SOUL_OF_EXISTENCE_PURPLE]);
    assert_eq!(g.p[0].life, life - 1);
}

/// IARCards.php:1680-1705: 手札を 1 枚追放（選ばないは無し）。Runeblade なら Runechant、Shadow なら Gate（両方なら両方）。
#[test]
fn become_the_shadow_lord_banishes_and_makes_both() {
    let mut g = setup(viserai_side(&[BECOME_THE_SHADOW_LORD_BLUE, EMBRACE_URSUR_RED, VFILL], &[], &[]));
    act(&mut g, Action::with_card(A_HAND, BECOME_THE_SHADOW_LORD_BLUE));
    resolve(&mut g);
    assert_eq!(g.phase, PH_CHOOSEMZ);
    assert!(!legal(&g).contains(&Action::PASS));
    act(&mut g, Action::choose(Z_MYHAND, EMBRACE_URSUR_RED));
    resolve(&mut g);
    assert_eq!(g.p[0].banish.find_up(EMBRACE_URSUR_RED).is_some(), true);
    assert_eq!(num_runechants(&g, 0), 1, "Embrace Ursur は Runeblade");
    assert_eq!(g.p[0].auras.count(GATE_TO_IARATHAEL), 1, "Embrace Ursur は Shadow");
    assert_eq!(g.p[0].gates, 1);
}

/// IARCards.php:4510-4529、AwaitEffects.php:158-176: Embrace Ursur の攻撃時の誘発は CHOOSEMULTIZONE に CARDID-SKIP を足す。
/// Shadow のカードを追放すると、この攻撃に go again。
#[test]
fn embrace_ursur_skip_and_go_again() {
    let mut g = setup(viserai_side(&[EMBRACE_URSUR_BLUE, VFILL, VFILL, VFILL], &[], &[]));
    act(&mut g, Action::with_card(A_HAND, EMBRACE_URSUR_BLUE));
    resolve(&mut g);
    assert_eq!(g.phase, PH_CHOOSEMZ);
    assert_eq!(g.options_string(), "MYHAND-0,MYHAND-1,CARDID-SKIP");
    let l = legal(&g);
    assert!(l.contains(&Action::choose(Z_K3, EMBRACE_URSUR_BLUE)), "選ばない");
    act(&mut g, Action::choose(Z_MYHAND, VFILL));
    assert!(g.has_effect(E_EMBRACE_BLUE, 0));
    assert!(gravy_engine::cards::attack_has_go_again(&g));
}

/// IARCards.php:5586-5606: Arknight Descendancy は Runechant の数だけ安い。追放されると 0〜3 を選び、その数のライフを失って Runechant。
#[test]
fn arknight_descendancy_cost_and_banished() {
    let mut g = setup(viserai_side(&[VFILL], &[], &[RUNECHANT, RUNECHANT]));
    assert_eq!(gravy_engine::cards::play_cost(&g, ARKNIGHT_DESCENDANCY_BLUE, F_HAND, 0), 3);
    let life = g.p[0].life;
    g.banish_card(ARKNIGHT_DESCENDANCY_BLUE, 0, F_HAND, BM_NONE, 0, 6);
    resolve(&mut g);
    assert_eq!(g.phase, PH_BUTTON);
    assert_eq!(g.options_string(), "0,1,2,3");
    act(&mut g, Action::new(A_BUTTON, BTN_ARC0 + 2));
    resolve(&mut g);
    assert_eq!(g.p[0].life, life - 2);
    assert_eq!(num_runechants(&g, 0), 4);
}

/// IARCards.php:1264-1267: Open the Gate は手札・デッキから追放されたときだけ Gate を作る。
#[test]
fn open_the_gate_banished_from_hand() {
    let mut g = setup(viserai_side(&[VFILL], &[], &[]));
    g.banish_card(OPEN_THE_GATE_TO_IARATHAEL_RED, 0, F_GY, BM_NONE, 0, 4);
    assert_eq!(g.n_layers, 0, "墓地からは誘発しない");
    g.banish_card(OPEN_THE_GATE_TO_IARATHAEL_RED, 0, F_HAND, BM_NONE, 0, 4);
    resolve(&mut g);
    assert_eq!(g.p[0].auras.count(GATE_TO_IARATHAEL), 1);
}

/// MONCards.php:3468-3470・IARCards.php:8281-8297: Shadow of Ursur・Enshrine Sin は追放からプレイできる（Pay_resources）。
/// Enshrine Sin は Gate 以外なら +1。
#[test]
fn playable_from_banish() {
    let g = setup(viserai_side(&[VFILL, VFILL], &[SHADOW_OF_URSUR_BLUE, ENSHRINE_SIN_RED], &[]));
    assert_eq!(levia_k2::banish_modes(&g, 0, 0), 1 << levia_k2::MODE_PAY);
    assert_eq!(levia_k2::banish_modes(&g, 0, 1), 1 << levia_k2::MODE_PAY);
    let l = legal(&g);
    assert!(l.contains(&Action::choose(levia_k2::Z_MYBANISH, SHADOW_OF_URSUR_BLUE)));
    assert!(l.contains(&Action::choose(levia_k2::Z_MYBANISH, ENSHRINE_SIN_RED)));
    assert_eq!(gravy_engine::cards::play_cost(&g, ENSHRINE_SIN_RED, F_BANISH, 0), 1);
    let _ = viserai::num_runechants;
}

/// 合法手 0 の回帰（学習 vast-66275029、PR 33）: 追放に Enshrine Sin が 2 枚、Gate の窓（E_GATE、uid = 位置 | 長さ << 8）に入るのは 1 枚だけ。
/// 資源も手札も無いので Gate の方（コスト 0）だけ出せる（Pay_resources は +1、IARCards.php:8285-8297）。並びは両方を見る（レビュー 重大1・2）。
fn enshrine_gate_one(gate_pos: usize) {
    let mut g = setup(viserai_side(&[], &[ENSHRINE_SIN_RED, ENSHRINE_SIN_RED], &[]));
    g.add_effect(levia_k2::E_GATE, 0, gate_pos as u16 | 1 << 8);
    for pos in 0..2 {
        assert_eq!(levia_k2::banish_pos_ok(&g, 0, pos), pos == gate_pos, "位置 {pos}");
    }
    let plays: Vec<Action> = legal(&g).into_iter().filter(|a| a.card() == ENSHRINE_SIN_RED && matches!(a.kind(), A_CHOOSE | A_ALT)).collect();
    assert_eq!(plays.len(), 1, "Gate の窓の 1 枚だけ: {:?}", plays.iter().map(|a| (a.kind(), a.arg())).collect::<Vec<_>>());
    act(&mut g, plays[0]);
    for _ in 0..4 {
        resolve(&mut g);
        let l = legal(&g);
        assert!(!l.is_empty(), "行き止まりにならない（phase {}）", phase_name(g.phase));
        if g.phase != PH_BUTTON {
            break;
        }
        g.step(l[0]); // 許可のボタン（払える Gate だけ）
    }
    assert!(!g.has_effect(levia_k2::E_GATE, 0), "Gate の許可で出た");
    assert_eq!(g.p[0].banish.len(), 1);
}

#[test]
fn enshrine_two_copies_gate_first() {
    enshrine_gate_one(0);
}

#[test]
fn enshrine_two_copies_gate_second() {
    enshrine_gate_one(1);
}

/// 合法手 0 の回帰（PR 33）: このターンに Usurp していれば Usurp the Shadow Throne は追放から Pay_resources で出せて、コストは 13 - 6 = 7
/// （IARCards.php:2234-2242）。許可のボタンも 7 で払えるかを見る（印刷の 13 で見てボタンが全部消えていた）。
#[test]
fn usurp_from_banish_after_usurp_has_buttons() {
    let mut g = setup(viserai_side(&[SHADOW_OF_URSUR_BLUE; 3], &[USURP_THE_SHADOW_THRONE_BLUE], &[]));
    g.p[0].usurps = 1;
    g.add_effect(levia_k2::E_GATE, 0, 1 << 8); // Gate の窓にも入れて、許可のボタン（Gate・Pay_resources）を出す
    assert!(levia_k2::banish_pos_ok(&g, 0, 0));
    act(&mut g, Action::choose(levia_k2::Z_MYBANISH, USURP_THE_SHADOW_THRONE_BLUE));
    assert!(!legal(&g).is_empty(), "行き止まりにならない（phase {}）", phase_name(g.phase));
}

/// 決定化（探索用）: デッキを検索している途中（Become the Arknight の MYDECK の選択。選択肢はデッキの添字）に自分のデッキの
/// 知らない部分を混ぜても、選択肢は同じカードを指したまま（付け直さないと本物の局面で合法な「このカードを選ぶ」が決定化した
/// 世界で合法でなくなり、先読みが「候補が世界で合法でない」で止まった。12-17 の Viserai の先読み）。
#[test]
fn determinize_keeps_deck_search_choices() {
    let mut s = viserai_side(&[], &[], &[]);
    s.deck = (0..20).map(|i| if i % 5 == 2 { VANTOM_WRAITH_RED } else { VFILL }).collect();
    let mut g0 = setup(s);
    let n = g0.p[0].deck.len();
    let pos: Vec<usize> = (0..n).filter(|&i| g0.p[0].deck.c[i] == VANTOM_WRAITH_RED).collect();
    assert_eq!(pos.len(), 4);
    g0.current = 0;
    g0.phase = PH_MAYCHOOSEMZ;
    g0.prompt_card = BECOME_THE_ARKNIGHT_BLUE;
    g0.n_opts = 0;
    for &i in &pos {
        g0.opts[g0.n_opts as usize] = Opt::new(Z_MYDECK, i as u16);
        g0.n_opts += 1;
    }
    let mut moved = 0;
    for seed in 0..64u64 {
        let mut g = g0.clone();
        g.determinize(0, seed);
        assert_eq!(g.n_opts as usize, pos.len());
        let mut seen = std::collections::HashSet::new();
        for o in &g.opts[..g.n_opts as usize] {
            assert_eq!(o.zone(), Z_MYDECK);
            assert!(seen.insert(o.idx()), "seed {seed}: 選択肢が同じ位置を 2 回指す");
            assert_eq!(g.p[0].deck.c[o.idx() as usize], VANTOM_WRAITH_RED, "seed {seed}: 選択肢が別のカードを指す");
        }
        moved += (g.p[0].deck.as_slice() != g0.p[0].deck.as_slice()) as usize;
    }
    assert!(moved > 0, "決定化でデッキが一度も混ざらない（テストの前提）");
}

/// 位置そのものに意味がある選択肢（Jittery Bones の MYDECK-0 =「デッキの上を破壊」）は決定化で付け直さない
/// （付け直すと本当の上のカードを追いかけて、viewer の知らない上のカードが先読みに漏れる。PR #35 レビュー）。
#[test]
fn determinize_keeps_deck_top_choice() {
    let mut s = viserai_side(&[], &[], &[]);
    s.deck = (0..20).map(|i| if i % 5 == 2 { VANTOM_WRAITH_RED } else { VFILL }).collect();
    let mut g0 = setup(s);
    g0.current = 0;
    g0.phase = PH_MAYCHOOSEMZ;
    g0.prompt_card = JITTERY_BONES_RED;
    g0.n_opts = 1;
    g0.opts[0] = Opt::new(Z_MYDECK, 0);
    for seed in 0..64u64 {
        let mut g = g0.clone();
        g.determinize(0, seed);
        assert_eq!((g.n_opts, g.opts[0].zone(), g.opts[0].idx()), (1, Z_MYDECK, 0), "seed {seed}: デッキの上の選択肢が動いた");
    }
}
