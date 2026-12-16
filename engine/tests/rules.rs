//! ルールのテスト。基本の流れと、カードごとに 1 つ以上。根拠は Talishar（b34ad12b）の `ファイル:行`。
//! 局面は Config を手で組む（両者 Gravy、装備はデッキ JSON と同じ順: 1 Carrion Crown、2 Dead Threads、
//! 3 Gold-Baited Hook、4 Mage Master Boots、5 Compass of Sunken Depths）。

use gravy_engine::cards_gen::*;
use gravy_engine::config::SideConfig;
use gravy_engine::game::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};

const S_CARRION: u8 = 1;
const S_DEAD: u8 = 2;
const S_HOOK: u8 = 3;
const S_BOOTS: u8 = 4;
const S_COMPASS: u8 = 5;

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

/// p1 が先手で M にいる局面。デッキを省くと Jittery Bones（青・攻撃 0 コスト）で埋める。
fn setup(h1: &[CardId], h2: &[CardId], d1: &[CardId], d2: &[CardId]) -> Game {
    let fill = |d: &[CardId]| {
        let mut v = d.to_vec();
        while v.len() < 20 {
            v.push(MURDEROUS_RABBLE_BLUE);
        }
        v
    };
    let c = Config { p: [side(h1, &fill(d1)), side(h2, &fill(d2))], first: 0, turn: 1 };
    Game::new(&c, 7)
}

fn legal(g: &Game) -> Vec<Action> {
    let mut l = ActionList::default();
    g.legal(&mut l);
    l.as_slice().to_vec()
}

fn is_legal(g: &Game, a: Action) -> bool {
    legal(g).contains(&a)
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
fn equip(slot: u8) -> Action {
    Action::new(A_EQUIP, slot)
}
fn choose(zone: u8, c: CardId) -> Action {
    Action::choose(zone, c)
}
const PASS: Action = Action::PASS;

/// ピッチを求められている間、手札のピッチできるカードを順に出す。
fn pay(g: &mut Game) {
    while g.phase == PH_P {
        let a = legal(g)[0];
        g.step(a);
    }
}

/// 自分の手番 p で INSTANT / A / D / B のパスを続け、M（または指定のフェイズ）に戻るまで進める。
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

/// 優先権の窓（INSTANT・A・D・B）のパスを続け、プロンプト（選択など）か、層の無い M で止まる。
fn settle(g: &mut Game) {
    for _ in 0..50 {
        let window = matches!(g.phase, PH_INSTANT | PH_A | PH_D | PH_B);
        if !window && !(g.phase == PH_M && g.n_layers > 0) {
            return;
        }
        act(g, PASS);
    }
    panic!("落ち着かない");
}

fn grave(g: &Game, p: usize) -> Vec<CardId> {
    g.p[p].grave.as_slice().to_vec()
}

// ======================= 基本の流れ =======================

/// 先手 M → パス → ARS（手札があってアーセナルが空）→ パス → 後手の M。終わりに先手は知力 4 まで引く
/// （PassTurn: Libraries/NetworkingLibraries.php:2440-2462、FinalizeTurn の Draw: 2552-2555）。
#[test]
fn basic_turn_flow() {
    let mut g = setup(&[JITTERY_BONES_BLUE], &[], &[], &[]);
    assert_eq!((g.phase, g.current), (PH_M, 0));
    act(&mut g, PASS);
    pass_until(&mut g, PH_ARS, 0);
    act(&mut g, Action::with_card(A_TO_ARS, JITTERY_BONES_BLUE));
    assert_eq!(g.p[0].arsenal, JITTERY_BONES_BLUE);
    assert_eq!((g.phase, g.current, g.main), (PH_M, 1, 1));
    assert_eq!(g.p[0].hand.len(), 4);
    assert_eq!(g.ap, 1);
}

/// 攻撃 → 防御側がブロックしない → 解決でダメージ（Back Alley Breakline は攻撃 3）。
#[test]
fn basic_attack_and_block() {
    let mut g = setup(&[BACK_ALLEY_BREAKLINE_BLUE, TIP_THE_BARKEEP_BLUE], &[SUNKEN_TREASURE_BLUE], &[], &[]);
    let life = g.p[1].life;
    act(&mut g, hand(BACK_ALLEY_BREAKLINE_BLUE));
    pay(&mut g);
    pass_until(&mut g, PH_B, 1);
    act(&mut g, PASS); // ブロックしない
    pass_until(&mut g, PH_M, 0);
    let pow = ci(BACK_ALLEY_BREAKLINE_BLUE).power as i16;
    assert_eq!(g.p[1].life, life - pow);
}

// ======================= ヒーロー・装備 =======================

/// Gravy: タップされていなくて Gold があるときだけ（CardDictionary.php:3152-3160）。使うと Gold を 1 つ壊してタップ
/// （CharacterAbilities.php:1379-1388）、1 枚引いて 1 枚捨てる。
#[test]
fn gravy_needs_gold_and_loots() {
    let mut g = setup(&[LOAN_SHARK_YELLOW], &[], &[AVAST_YE_BLUE], &[]);
    assert!(!is_legal(&g, equip(0)));
    g.put_item(GOLD, 0, 1);
    act(&mut g, equip(0));
    assert_eq!(g.p[0].count_gold(), 0);
    assert!(g.p[0].chr[0].tapped);
    settle(&mut g);
    assert_eq!(g.phase, PH_CHOOSEHAND);
    act(&mut g, choose(Z_MYHAND, AVAST_YE_BLUE));
    assert!(grave(&g, 0).contains(&AVAST_YE_BLUE));
}

/// 青が墓地に置かれると Gravy の効果が付き、watery grave のカードを墓地からプレイできる
/// （CardSetters.php:812-814、CardDictionary.php:4243-4246）。
#[test]
fn gravy_watery_grave_from_graveyard() {
    let mut g = setup(&[SAWBONES_DOCK_HAND_YELLOW, AVAST_YE_BLUE], &[], &[], &[]);
    g.p[0].grave.push(SAWBONES_DOCK_HAND_YELLOW, false);
    assert!(!is_legal(&g, Action::with_card(A_GRAVE, SAWBONES_DOCK_HAND_YELLOW)));
    g.add_graveyard(AVAST_YE_BLUE, 0, false);
    assert!(g.has_effect(E_GRAVY, 0));
    assert!(is_legal(&g, Action::with_card(A_GRAVE, SAWBONES_DOCK_HAND_YELLOW)));
}

/// Carrion Crown: 手札に Ally がいるときだけ（コストで Ally を捨てて 1 枚引く）。
#[test]
fn carrion_crown_needs_ally_in_hand() {
    let g = setup(&[AVAST_YE_BLUE], &[], &[], &[]);
    assert!(!is_legal(&g, equip(S_CARRION)));
    let mut g = setup(&[SAWBONES_DOCK_HAND_YELLOW], &[], &[TIP_THE_BARKEEP_BLUE], &[]);
    act(&mut g, equip(S_CARRION));
    while g.phase == PH_CHOOSEHAND {
        act(&mut g, choose(Z_MYHAND, SAWBONES_DOCK_HAND_YELLOW));
    }
    pass_until(&mut g, PH_M, 0);
    assert!(grave(&g, 0).contains(&SAWBONES_DOCK_HAND_YELLOW));
    assert!(g.p[0].hand.as_slice().contains(&TIP_THE_BARKEEP_BLUE));
}

/// Dead Threads: このターンに Ally が墓地に置かれていなければ使えない（CardDictionary.php:3184-3185）。使うと資源 +1。
#[test]
fn dead_threads_needs_ally_died() {
    let mut g = setup(&[], &[], &[], &[]);
    assert!(!is_legal(&g, equip(S_DEAD)));
    g.p[0].allies_to_grave = 1;
    act(&mut g, equip(S_DEAD));
    pass_until(&mut g, PH_M, 0);
    assert!(g.p[0].chr[S_DEAD as usize].tapped);
    assert_eq!(g.p[0].res, 1);
}

/// Compass of Sunken Depths: タップされていなければインスタントで使える（CardDictionary.php:3161-3171）。
#[test]
fn compass_instant_and_tap() {
    let mut g = setup(&[], &[], &[], &[]);
    act(&mut g, equip(S_COMPASS));
    pass_until(&mut g, PH_M, 0);
    assert!(g.p[0].chr[S_COMPASS as usize].tapped);
    assert!(!is_legal(&g, equip(S_COMPASS)));
}

/// Gold-Baited Hook: 起動はアクション（M・AP あり）。効果が付く。
#[test]
fn gold_baited_hook_action() {
    let mut g = setup(&[], &[], &[], &[]);
    act(&mut g, equip(S_HOOK));
    pass_until(&mut g, PH_M, 0);
    assert!(g.has_effect(E_HOOK, 0));
}

/// Mage Master Boots: 資源 1。払えないときは合法手に入れない（TALISHAR_PROTOCOL.md §5.2）。
#[test]
fn mage_master_boots_cost() {
    let g = setup(&[], &[], &[], &[]);
    assert!(!is_legal(&g, equip(S_BOOTS)));
    let mut g = setup(&[TIP_THE_BARKEEP_BLUE], &[], &[], &[]);
    act(&mut g, equip(S_BOOTS));
    pay(&mut g);
    pass_until(&mut g, PH_M, 0);
    assert!(g.p[0].next_naa_ga);
}

// ======================= アイテム =======================

/// Gold: 起動はアクション、資源 2 で 1 枚引く。
#[test]
fn gold_draws() {
    let mut g = setup(&[TIP_THE_BARKEEP_BLUE, TIP_THE_BARKEEP_BLUE], &[], &[AVAST_YE_BLUE], &[]);
    g.put_item(GOLD, 0, 1);
    act(&mut g, Action::with_card(A_ITEM, GOLD));
    pay(&mut g);
    pass_until(&mut g, PH_M, 0);
    assert!(g.p[0].hand.as_slice().contains(&AVAST_YE_BLUE));
    assert_eq!(g.p[0].count_gold(), 0);
}

/// Goldkiss Rum: ヒーローがタップされていれば使えない（CardDictionary.php:3231-3232）。
/// HasPlayableCard では数えない（ItemActiveStateTracked、AI/PlayerMacros.php:540-544）。
#[test]
fn goldkiss_rum_restricted_by_tapped_hero() {
    let mut g = setup(&[], &[], &[], &[]);
    g.p[0].chr[S_COMPASS as usize].tapped = true; // ほかに使えるものを無くす
    assert!(!g.has_playable(0, PH_INSTANT));
    g.put_item(GOLDKISS_RUM, 0, 1);
    assert!(is_legal(&g, Action::with_card(A_ITEM, GOLDKISS_RUM)));
    assert!(!g.has_playable(0, PH_INSTANT));
    g.p[0].chr[0].tapped = true;
    assert!(!is_legal(&g, Action::with_card(A_ITEM, GOLDKISS_RUM)));
}

// ======================= カード =======================

/// Loan Shark: Gold を 2 つ作る。
#[test]
fn loan_shark_makes_two_gold() {
    let mut g = setup(&[LOAN_SHARK_YELLOW, TIP_THE_BARKEEP_BLUE], &[], &[], &[]);
    act(&mut g, hand(LOAN_SHARK_YELLOW));
    pay(&mut g);
    pass_until(&mut g, PH_M, 0);
    assert_eq!(g.p[0].count_gold(), 2);
}

/// Tip the Barkeep: Goldkiss Rum を作る。
#[test]
fn tip_the_barkeep_makes_goldkiss() {
    let mut g = setup(&[TIP_THE_BARKEEP_BLUE], &[], &[], &[]);
    act(&mut g, hand(TIP_THE_BARKEEP_BLUE));
    pay(&mut g);
    pass_until(&mut g, PH_M, 0);
    assert!(g.p[0].items.as_slice().contains(&GOLDKISS_RUM));
}

/// Portside Exchange: 捨てる → 黄なら Gold → 引く（DRAW は必ず。SEAShared.php:334-342）。
#[test]
fn portside_exchange_discard_yellow_gold_draw() {
    let mut g = setup(&[PORTSIDE_EXCHANGE_BLUE, LOAN_SHARK_YELLOW, AVAST_YE_BLUE], &[], &[CALL_TO_THE_GRAVE_BLUE], &[]);
    act(&mut g, hand(PORTSIDE_EXCHANGE_BLUE));
    settle(&mut g);
    assert_eq!(g.phase, PH_CHOOSEHAND);
    act(&mut g, choose(Z_MYHAND, LOAN_SHARK_YELLOW));
    pass_until(&mut g, PH_M, 0);
    assert_eq!(g.p[0].count_gold(), 1);
    assert!(g.p[0].hand.as_slice().contains(&CALL_TO_THE_GRAVE_BLUE));
}

/// Prismatic Leyline: 効果が 3 つ付く（赤・黄・青）。
#[test]
fn prismatic_leyline_effects() {
    let mut g = setup(&[PRISMATIC_LEYLINE_YELLOW, TIP_THE_BARKEEP_BLUE], &[], &[], &[]);
    act(&mut g, hand(PRISMATIC_LEYLINE_YELLOW));
    pay(&mut g);
    pass_until(&mut g, PH_M, 0);
    assert!(g.has_effect(E_LEYLINE, 0) && g.has_effect(E_LEY_Y, 0) && g.has_effect(E_LEY_B, 0));
}

/// Avast Ye!: 効果が付く。
#[test]
fn avast_ye_effect() {
    let mut g = setup(&[AVAST_YE_BLUE], &[], &[], &[]);
    act(&mut g, hand(AVAST_YE_BLUE));
    pay(&mut g);
    pass_until(&mut g, PH_M, 0);
    assert!(g.has_effect(E_AVAST, 0));
}

/// Saltwater Swell: デッキの上が青ならピッチゾーンへ。Back Alley Breakline なら誘発（CoreLogic.php:4044、
/// SEAShared.php:860-869、1325-1333）。
#[test]
fn saltwater_swell_pitches_blue_and_back_alley_triggers() {
    let mut g = setup(&[SALTWATER_SWELL_BLUE, TIP_THE_BARKEEP_BLUE], &[], &[BACK_ALLEY_BREAKLINE_BLUE], &[]);
    act(&mut g, hand(SALTWATER_SWELL_BLUE));
    pay(&mut g);
    // 攻撃の層を解決させる
    for _ in 0..4 {
        if g.layers().iter().any(|l| l.kind == LK_TRIGGER) {
            break;
        }
        act(&mut g, PASS);
    }
    assert!(g.p[0].pitch.as_slice().contains(&BACK_ALLEY_BREAKLINE_BLUE));
    assert!(g.layers().iter().any(|l| l.kind == LK_TRIGGER && l.card == BACK_ALLEY_BREAKLINE_BLUE));
}

/// Riches of Tropal-Dhani: ピッチすると誘発で Gold（CoreLogic.php:4053）。
#[test]
fn riches_pitch_makes_gold() {
    let mut g = setup(&[RICHES_OF_TROPAL_DHANI_YELLOW], &[], &[], &[]);
    act(&mut g, equip(S_BOOTS)); // ピッチできるのが 1 枚だけなので自動でピッチされる（AutoPitchForced、AI/PlayerMacros.php:76-88）
    settle(&mut g);
    assert_eq!(g.p[0].count_gold(), 1);
}

/// Blood in the Water: 防御リアクション。出すと誘発の層。連鎖に乗っている間は防御側の HasPlayableCard が真
/// （CanPlayAsInstant の DR、CoreLogic.php:2149。AI/PlayerMacros.php:556-561）。
#[test]
fn blood_in_the_water_trigger_and_priority() {
    let mut g = setup(&[BACK_ALLEY_BREAKLINE_BLUE, TIP_THE_BARKEEP_BLUE], &[BLOOD_IN_THE_WATER_RED, TIP_THE_BARKEEP_BLUE], &[], &[]);
    act(&mut g, hand(BACK_ALLEY_BREAKLINE_BLUE));
    pay(&mut g);
    pass_until(&mut g, PH_B, 1);
    act(&mut g, PASS);
    pass_until(&mut g, PH_D, 1);
    act(&mut g, hand(BLOOD_IN_THE_WATER_RED));
    pay(&mut g);
    // 防御側に INSTANT（層は誘発）で優先権が来る（合法手はパスと、使えるもの）
    assert_eq!((g.phase, g.current), (PH_INSTANT, 1));
    assert!(g.layers().iter().any(|l| l.card == BLOOD_IN_THE_WATER_RED));
}

/// Sunken Treasure: ブロックすると誘発、墓地のカードを裏向きに（SEAShared.php:1060-1065、CardLogic.php:3765-3769）。
#[test]
fn sunken_treasure_turns_face_down() {
    let mut g = setup(&[BACK_ALLEY_BREAKLINE_BLUE, TIP_THE_BARKEEP_BLUE], &[SUNKEN_TREASURE_BLUE], &[], &[]);
    g.p[0].grave.push(RICHES_OF_TROPAL_DHANI_YELLOW, false);
    act(&mut g, hand(BACK_ALLEY_BREAKLINE_BLUE));
    pay(&mut g);
    pass_until(&mut g, PH_B, 1);
    act(&mut g, hand(SUNKEN_TREASURE_BLUE));
    act(&mut g, PASS);
    pass_until(&mut g, PH_MAYCHOOSEMZ, 1);
    act(&mut g, choose(Z_THEIRGRAVE, RICHES_OF_TROPAL_DHANI_YELLOW));
    assert!(g.p[0].grave.is_down(0));
    // 黄なら Gold
    assert_eq!(g.p[1].count_gold(), 1);
}

/// Ally を出す（Sawbones）→ 場に出る。watery grave の Ally が場から墓地へ行くと「裏向き」の誘発（CardSetters.php:876-878）。
#[test]
fn ally_enters_and_watery_grave_trigger_on_death() {
    let mut g = setup(&[SAWBONES_DOCK_HAND_YELLOW, TIP_THE_BARKEEP_BLUE], &[], &[], &[]);
    act(&mut g, hand(SAWBONES_DOCK_HAND_YELLOW));
    pay(&mut g);
    pass_until(&mut g, PH_M, 0);
    assert_eq!(g.p[0].n_allies, 1);
    g.destroy_ally(0, 0);
    assert!(g.layers().iter().any(|l| l.card == SAWBONES_DOCK_HAND_YELLOW && l.ability == gravy_engine::cards::TRIG_WATERY_GRAVE));
}

/// Sawbones の Instant: 次のダメージを 1 防ぐ効果（Ally へは防げるだけ全部使う: AllyAbilities.php:289-297）。
#[test]
fn sawbones_instant_prevention() {
    let mut g = setup(&[], &[], &[], &[]);
    g.p[0].allies[0] = Ally { card: SAWBONES_DOCK_HAND_YELLOW, status: 2, life: 2, uid: 1, ..Default::default() };
    g.p[0].n_allies = 1;
    act(&mut g, Action::new(A_ALLY, 0));
    if g.phase == PH_BUTTON {
        act(&mut g, Action::new(A_BUTTON, BTN_INSTANT));
    }
    pass_until(&mut g, PH_M, 0);
    assert!(g.has_effect(E_SAWBONES, 0));
}

/// Fearless Confrontation: M で層が空なら一番下の層が自分自身なので Ability にならない（CardDictionary.php:1539-1545）。
#[test]
fn fearless_attack_only_when_alone() {
    let mut g = setup(&[FEARLESS_CONFRONTATION_BLUE, TIP_THE_BARKEEP_BLUE], &[], &[], &[]);
    act(&mut g, hand(FEARLESS_CONFRONTATION_BLUE));
    assert_ne!(g.phase, PH_BUTTON);
}

/// Murderous Rabble: デッキの上のピッチ値だけ攻撃に +（攻撃中に出す攻撃リアクションではなくアクション、ここでは連鎖なし）。
/// Jittery Bones / Conqueror / Riggermortis / Scooba / Chum / Anka / Chart / Call to the Grave / Golden Tipple は
/// lockstep（tools/lockstep.py）で Talishar と照合している。ここでは出せること（合法手に入る）だけ確かめる。
#[test]
fn other_cards_are_playable() {
    for c in [
        JITTERY_BONES_BLUE,
        RIGGERMORTIS_YELLOW,
        SCOOBA_SALTY_SEA_DOG_YELLOW,
        CHUM_FRIENDLY_FIRST_MATE_YELLOW,
        ANKA_DRAG_UNDER_YELLOW,
        CHART_THE_HIGH_SEAS_BLUE,
        CALL_TO_THE_GRAVE_BLUE,
        GOLDEN_TIPPLE_BLUE,
        MURDEROUS_RABBLE_BLUE,
        BACK_ALLEY_BREAKLINE_BLUE,
    ] {
        let g = setup(&[c, TIP_THE_BARKEEP_BLUE, TIP_THE_BARKEEP_BLUE, TIP_THE_BARKEEP_BLUE], &[], &[], &[]);
        assert!(is_legal(&g, hand(c)), "{}", ci(c).id);
    }
}

/// Chart the High Seas: 上 2 枚を見せ（OK）、青があればピッチするか聞く（YESNO）。
#[test]
fn chart_the_high_seas_flow() {
    let mut g = setup(&[CHART_THE_HIGH_SEAS_BLUE, TIP_THE_BARKEEP_BLUE], &[], &[AVAST_YE_BLUE, LOAN_SHARK_YELLOW], &[]);
    act(&mut g, hand(CHART_THE_HIGH_SEAS_BLUE));
    pay(&mut g);
    pass_until(&mut g, PH_OK, 0);
    act(&mut g, PASS);
    assert_eq!(g.phase, PH_YESNO);
    act(&mut g, Action::new(A_NO, 0));
    pass_until(&mut g, PH_M, 0);
    // ピッチしなければ 2 枚とも墓地、黄なら Gold（DecisionQueueEffects.php:1039-1055）
    let gr = grave(&g, 0);
    assert!(gr.contains(&AVAST_YE_BLUE) && gr.contains(&LOAN_SHARK_YELLOW));
    assert_eq!(g.p[0].count_gold(), 1);
}

/// Anka の Instant の効果が 2 つあれば、相手が引いたとき誘発が 2 つ（CoreLogic.php:4188-4197）。
#[test]
fn anka_effects_all_trigger() {
    let mut g = setup(&[], &[], &[], &[AVAST_YE_BLUE]);
    g.add_effect(E_ANKA, 1, 0);
    g.add_effect(E_ANKA, 1, 0);
    g.draw(1, true);
    assert_eq!(g.layers().iter().filter(|l| l.card == ANKA_DRAG_UNDER_YELLOW).count(), 2);
}

/// 速い不変量の確認（無作為 200 局）。大量は selfplay（10,000 局）で。
#[test]
fn random_games_smoke() {
    let deck = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../data/decks/gravy_best_1207.json")).unwrap();
    for s in 1..=200u64 {
        let mut g = Game::new(&Config::from_deck_json(&deck, s).unwrap(), s);
        let mut rng = Rng::new(s);
        let mut l = ActionList::default();
        let mut k = 0;
        while !g.is_over() && k < 3000 {
            g.legal(&mut l);
            assert!(!l.is_empty(), "seed {s}: 合法手が空");
            g.step(l.a[rng.below(l.len())]);
            k += 1;
        }
    }
}

/// 重い: 10,000 局（`cargo test --release -- --ignored`）。
#[test]
#[ignore]
fn random_games_10k() {
    let deck = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../data/decks/gravy_best_1207.json")).unwrap();
    for s in 1..=10_000u64 {
        let mut g = Game::new(&Config::from_deck_json(&deck, s).unwrap(), s);
        let mut rng = Rng::new(s);
        let mut l = ActionList::default();
        let mut k = 0;
        while !g.is_over() && k < 6000 {
            g.legal(&mut l);
            assert!(!l.is_empty());
            g.step(l.a[rng.below(l.len())]);
            k += 1;
        }
    }
}
