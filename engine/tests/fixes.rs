//! Talishar の記録（traces/）との照合で見つかったずれの回帰テスト。1 つのずれに 1 つ。
//! 根拠は Talishar（b34ad12b）の `ファイル:行` と、ずれが出た trace（g<seed>.jsonl #判断点）。
//! 局面の作り方は tests/rules.rs と同じ（両者 Gravy、装備 1 Carrion Crown、2 Dead Threads、3 Hook、4 Boots、5 Compass）。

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

/// Jittery Bones: デッキが空なら選択肢に MYDECK-0 を足さない（SEAShared.php:425-428）。
/// Blood in the Water は空でも足す（CardLogic.php:3891）。trace g1022 #540 など 5 局。
#[test]
fn jittery_bones_no_deck_option_when_deck_empty() {
    let mut g = setup(&[JITTERY_BONES_BLUE, TIP_THE_BARKEEP_BLUE], &[], &[], &[]);
    g.p[0].deck.clear();
    act(&mut g, hand(JITTERY_BONES_BLUE));
    pay(&mut g);
    pass_until(&mut g, PH_MAYCHOOSEMZ, 0);
    assert_eq!(g.options_string(), "MYHAND-0");
}

/// Blood in the Water でデッキの上の Back Alley Breakline を壊しても誘発しない（AddGraveyard の BackAlleyTrigger は
/// EffectContext が A・AA・E のときだけ: CardSetters.php:803-806。Blood in the Water は DR）。trace g1002 #60。
#[test]
fn blood_in_the_water_deck_destroy_no_back_alley_trigger() {
    let mut g = setup(&[BACK_ALLEY_BREAKLINE_BLUE, TIP_THE_BARKEEP_BLUE], &[BLOOD_IN_THE_WATER_RED, TIP_THE_BARKEEP_BLUE], &[], &[BACK_ALLEY_BREAKLINE_BLUE]);
    act(&mut g, hand(BACK_ALLEY_BREAKLINE_BLUE));
    pay(&mut g);
    pass_until(&mut g, PH_B, 1);
    act(&mut g, PASS);
    pass_until(&mut g, PH_D, 1);
    act(&mut g, hand(BLOOD_IN_THE_WATER_RED));
    pay(&mut g);
    pass_until(&mut g, PH_MAYCHOOSEMZ, 1);
    act(&mut g, Action::choose(Z_MYDECK, 0));
    assert_eq!(g.p[1].grave.as_slice().last().copied(), Some(BACK_ALLEY_BREAKLINE_BLUE));
    assert!(!g.layers().iter().any(|l| l.card == BACK_ALLEY_BREAKLINE_BLUE), "誘発が積まれた");
}

/// 対象が Ally の攻撃に、自動処理の上限で止まった B でブロックすると、PlayCardEffect は攻撃対象 "THEIRALLY-i" を
/// 防御側から見て引く（Libraries/NetworkingLibraries.php:4904-4913,4936-4937）。攻撃側に i 番目の Ally が無ければ
/// MISSINGTARGET でカードはチェインに入らず墓地へ、チェインが閉じる。AA 以外は ResolveCard が手番側の墓地にも置く
/// （CoreLogic.php:4688-4702）。trace g1003 #296（AA）、g1014 #555（Sunken Treasure が両方の墓地に）。
#[test]
fn block_with_missing_target_closes_chain() {
    let mut g = setup(&[], &[SUNKEN_TREASURE_BLUE, TIP_THE_BARKEEP_BLUE], &[], &[]);
    g.p[0].allies[0] = Ally { card: RIGGERMORTIS_YELLOW, status: 2, life: 4, uid: 101, ..Default::default() };
    g.p[0].n_allies = 1;
    for (i, uid) in [(0usize, 201u16), (1, 202)] {
        g.p[1].allies[i] = Ally { card: SAWBONES_DOCK_HAND_YELLOW, status: 2, life: 2, uid, ..Default::default() };
    }
    g.p[1].n_allies = 2;
    g.p[0].res = 3;
    act(&mut g, Action::new(A_ALLY, 0));
    assert_eq!(g.phase, PH_CHOOSEMZ);
    // 相手の 2 体目（添字 1）を対象に。攻撃側の Ally は 1 体なので防御側から見た THEIRALLY-15 は無い
    g.apply(Action::new(A_TARGET, 2));
    for _ in 0..20 {
        if g.phase == PH_B {
            break;
        }
        g.apply(PASS);
    }
    assert_eq!(g.phase, PH_B);
    assert_eq!(g.current, 1);
    let (g0, g1) = (g.p[0].grave.len(), g.p[1].grave.len());
    g.apply(hand(SUNKEN_TREASURE_BLUE));
    g.macros();
    // 一番下が CLOSESTEP の層は誰も優先権を持たずにすぐ解決する（CardLogic.php:468-470。trace g2036 #185）
    assert!(!g.layers().iter().any(|l| l.kind == LK_CLOSESTEP));
    assert_eq!(g.n_chain, 0, "チェインが閉じていない");
    assert_eq!(g.p[1].grave.len(), g1 + 1);
    assert_eq!(g.p[0].grave.len(), g0 + 1, "手番側の墓地にも置かれる");
    assert_eq!(g.p[1].allies[1].life, 2);
}

/// ヒーローへのダメージに Sawbones の効果が 2 つ以上あると、どれで防ぐかを CHOOSEMULTIZONE（CURRENTTURNEFFECTS-i）で聞き、
/// 防いだ後もダメージが残っていればまた選ばせる（AddDamagePreventionSelection CoreLogic.php:807-813、
/// PROCESSDAMAGEPREVENTION GameLogic.php:3164-3200）。同じ効果どうしでも聞く。trace g1027 #239 など。
#[test]
fn sawbones_prevention_choice_repeats() {
    let mut g = setup(&[BACK_ALLEY_BREAKLINE_BLUE, TIP_THE_BARKEEP_BLUE], &[], &[], &[]);
    g.add_effect(E_SAWBONES, 1, 0);
    g.add_effect(E_SAWBONES, 1, 0);
    let life = g.p[1].life;
    act(&mut g, hand(BACK_ALLEY_BREAKLINE_BLUE));
    pay(&mut g);
    pass_until(&mut g, PH_CHOOSEMZ, 1);
    assert_eq!(g.options_string(), "CURRENTTURNEFFECTS-0,CURRENTTURNEFFECTS-4");
    assert_eq!(legal(&g), vec![Action::new(A_EFFECT, E_SAWBONES)]);
    act(&mut g, Action::new(A_EFFECT, E_SAWBONES));
    // 残りの 1 つは自動で選ばれ、攻撃 3 のうち 2 を防ぐ
    assert!(!g.has_effect(E_SAWBONES, 1));
    assert_eq!(g.p[1].life, life - 1);
}

/// Fearless Confrontation を能力（ABILITY の層）で出すと、優先権は出した人に残る。CountPlayedLayers は優先権のステップと
/// TRIGGER 以外（ABILITY を含む）を数え（Classes/Stack.php:111-119）、ABILITY はキーワードの層なので解決しても
/// CS_LayerResolved を立てない（CardLogic.php:613-623）。trace g1066 #127、g1048 #215。
#[test]
fn fearless_ability_layer_priority_stays() {
    let mut g = setup(&[BACK_ALLEY_BREAKLINE_BLUE, TIP_THE_BARKEEP_BLUE], &[FEARLESS_CONFRONTATION_BLUE, TIP_THE_BARKEEP_BLUE], &[], &[]);
    act(&mut g, hand(BACK_ALLEY_BREAKLINE_BLUE));
    pay(&mut g);
    pass_until(&mut g, PH_B, 1);
    act(&mut g, PASS);
    pass_until(&mut g, PH_D, 1);
    act(&mut g, hand(FEARLESS_CONFRONTATION_BLUE));
    if g.phase == PH_BUTTON {
        act(&mut g, Action::new(A_BUTTON, BTN_INSTANT));
    }
    assert!(g.layers().iter().any(|l| l.kind == LK_ABILITY));
    assert_eq!((g.phase, g.current), (PH_INSTANT, 1));
}

/// 同時に誘発した自分の誘発が 2 種類以上なら ORDERTRIGGERS で順を聞く（GameLogic.php:3590-3608）。ヒット時の効果の誘発は
/// 今ターンの効果を後ろから見て積む（NetworkingLibraries.php:2044-2050）ので、既定の順（下から上）は [Hook, Avast]。
/// 入力の列の後ろほど先に解決（ApplyTriggerOrder、NetworkingLibraries.php:1655-1680）。trace g1041 #81。
#[test]
fn order_triggers_prompt_for_hit_effects() {
    let mut g = setup(&[], &[], &[], &[]);
    g.p[0].allies[0] = Ally { card: RIGGERMORTIS_YELLOW, status: 2, life: 4, uid: 101, ..Default::default() };
    g.p[0].n_allies = 1;
    g.p[0].res = 3;
    g.add_effect(E_AVAST, 0, 0);
    g.add_effect(E_HOOK, 0, 0);
    act(&mut g, Action::new(A_ALLY, 0));
    pass_until(&mut g, PH_ORDERTRIG, 0);
    let l = legal(&g);
    assert_eq!(l.len(), 2);
    let names: Vec<String> = l.iter().map(|&a| g.normalize(a).to_string()).collect();
    assert_eq!(names[0], r#"{"cards":["gold_baited_hook","avast_ye_blue"],"t":"order"}"#);
    // Hook を先に解決する順を選ぶ → 一番上の層が Hook
    act(&mut g, l[1]);
    assert_eq!(g.layers()[0].card, GOLD_BAITED_HOOK);
}

/// Goldkiss Rum を攻撃の層の上（層のステップ）で使うと「次の攻撃」の効果は currentTurnEffectsFromCombat に入り、
/// 今のリンクが終わるまで効果にならない（CardLogic.php:76-81、NetworkingLibraries.php:2226）。その攻撃は go again を得ない。
/// trace g1017 #493。
#[test]
fn goldkiss_on_attack_layer_is_deferred() {
    let mut g = setup(&[], &[], &[], &[]);
    g.p[0].allies[0] = Ally { card: RIGGERMORTIS_YELLOW, status: 2, life: 4, uid: 101, ..Default::default() };
    g.p[0].n_allies = 1;
    g.p[0].res = 1;
    g.p[0].items.push(GOLDKISS_RUM);
    act(&mut g, Action::new(A_ALLY, 0));
    // 攻撃の層の上で優先権（手番）。Goldkiss Rum を使う
    assert_eq!((g.phase, g.current), (PH_INSTANT, 0));
    act(&mut g, Action::with_card(A_ITEM, GOLDKISS_RUM));
    // Goldkiss の層を解決する（攻撃の層はまだ残る）
    while g.layers().len() > 1 {
        act(&mut g, PASS);
    }
    assert!(!g.has_effect(E_GOLDKISS, 0));
    assert_eq!(g.n_eff_cc, 1);
    pass_until(&mut g, PH_M, 0);
    // go again を得ていない。リンクが終わると効果に入る
    assert_eq!(g.ap, 0);
    assert!(g.has_effect(E_GOLDKISS, 0));
}

/// $EffectContext が Gravy Bones のまま（ヒーローの能力の後）だと、Sawbones の防止の選択（全部同じカード）は自動で先頭が
/// 選ばれる（AI/PlayerMacros.php:351-380）。trace g1030 #485。
#[test]
fn gravy_context_auto_chooses_same_cards() {
    let mut g = setup(&[BACK_ALLEY_BREAKLINE_BLUE, TIP_THE_BARKEEP_BLUE], &[], &[], &[]);
    g.add_effect(E_SAWBONES, 1, 0);
    g.add_effect(E_SAWBONES, 1, 0);
    let life = g.p[1].life;
    act(&mut g, hand(BACK_ALLEY_BREAKLINE_BLUE));
    pay(&mut g);
    pass_until(&mut g, PH_D, 1);
    g.ctx = GRAVY_BONES_SHIPWRECKED_LOOTER as u16;
    act(&mut g, PASS);
    pass_until(&mut g, PH_M, 0);
    assert_eq!(g.p[1].life, life - 1);
    assert!(!g.has_effect(E_SAWBONES, 1));
}

/// PlayCard の 1 回目は CS_AbilityIndex をプレイ元の添字にする（NetworkingLibraries.php:2776）。手札の 2 枚目（位置 1）を出すと 1、
/// アイテム・アーセナルは 1 にならない。trace g2014 #264（Goldkiss Rum の後、一番下の Chum の攻撃が「能力」と読まれて
/// Fearless が出せなくなり、自動でパスされる）。
#[test]
fn play_sets_ability_index_to_play_position() {
    let mut g = setup(&[TIP_THE_BARKEEP_BLUE, BACK_ALLEY_BREAKLINE_BLUE, MURDEROUS_RABBLE_BLUE], &[], &[], &[]);
    act(&mut g, hand(BACK_ALLEY_BREAKLINE_BLUE));
    assert_eq!(g.ab_idx[0], 1);
    pay(&mut g);
    assert_eq!(g.ab_idx[0], 1);
}

/// Fearless の名前がどちらも出せない（"-"）ときも、ボタン "-" が自動で選ばれ "Ability" と読まれて能力になる
/// （NetworkingLibraries.php:3576-3583、GameLogic.php:2705-2714、CardDictionary.php:1699-1708）。手札の位置 0 から出すと
/// CS_AbilityIndex が 0 になり、一番下の Chum の攻撃の層が「Instant」と読まれて IsLayerStep が偽になる。trace g1008 #198。
#[test]
fn fearless_with_no_ability_name_becomes_ability() {
    let mut g = setup(&[FEARLESS_CONFRONTATION_BLUE, TIP_THE_BARKEEP_BLUE], &[], &[], &[]);
    g.p[0].allies[0] = Ally { card: CHUM_FRIENDLY_FIRST_MATE_YELLOW, status: 2, life: 6, uid: 101, ..Default::default() };
    g.p[0].n_allies = 1;
    g.p[0].res = 3;
    act(&mut g, Action::new(A_ALLY, 0));
    if g.phase == PH_BUTTON {
        act(&mut g, Action::new(A_BUTTON, BTN_ATTACK));
    }
    if g.phase == PH_CHOOSEMZ {
        act(&mut g, Action::new(A_TARGET, 0));
    }
    pay(&mut g);
    assert_eq!((g.phase, g.current), (PH_INSTANT, 0));
    assert_eq!(g.ab_idx[0], BTN_ATTACK);
    act(&mut g, hand(FEARLESS_CONFRONTATION_BLUE));
    // ボタンは出ず、Fearless は捨てられて能力の層になる
    assert_ne!(g.phase, PH_BUTTON);
    assert!(g.p[0].grave.as_slice().contains(&FEARLESS_CONFRONTATION_BLUE));
    assert!(g.layers().iter().any(|l| l.kind == LK_ABILITY));
}

/// 手札から出した Ally の種類は ""（場からだけ "I,AA"。CardDictionary.php:1257）なので、その層で CS_AbilityIndex が 1 でも
/// 攻撃の層にならない（IsLayerStep が偽）。trace g2067 #31（手札の位置 1 の Sawbones）。
#[test]
fn ally_played_from_hand_is_not_attack_layer() {
    let mut g = setup(&[TIP_THE_BARKEEP_BLUE, SAWBONES_DOCK_HAND_YELLOW, MURDEROUS_RABBLE_BLUE], &[], &[], &[]);
    act(&mut g, hand(SAWBONES_DOCK_HAND_YELLOW));
    assert_eq!(g.ab_idx[0], 1);
    assert!(!gravy_engine::cards::is_layer_step(&g));
}

/// 1 枚の防御は 0 未満にならない（CoreLogic.php:258）。-2 カウンターの Gold-Baited Hook（防御 1）は 0 で、他の防御を減らさない。
/// trace g2089 #518。
#[test]
fn block_value_is_not_negative() {
    let mut g = setup(&[], &[], &[], &[]);
    let k = g.p[1].chr_slot(GOLD_BAITED_HOOK).unwrap();
    g.p[1].chr[k].def_counters = -2;
    let c = ChainCard { card: GOLD_BAITED_HOOK, player: 1, from: F_EQUIP, idx: k as u8, pow_mod: 0, def_mod: 0, still_on_chain: true, link: 0 };
    assert_eq!(gravy_engine::cards::block_value(&g, c), 0);
}

// ---------------- 厳しい照合（state.x）で見つかったずれ ----------------

/// CS_NumActionsPlayed は解決した能力の種類が "I" でないときだけ増える（NetworkingLibraries.php:3097）。手札・墓地から出した
/// Chum・Anka・Sawbones の種類は "I" と読まれるので増えない（runner で確認）。trace g1002 #36、g1001 #7。
#[test]
fn ally_from_hand_does_not_count_as_action_played() {
    let mut g = setup(&[SAWBONES_DOCK_HAND_YELLOW, BACK_ALLEY_BREAKLINE_BLUE, TIP_THE_BARKEEP_BLUE, MURDEROUS_RABBLE_BLUE], &[], &[], &[]);
    g.p[0].res = 6;
    act(&mut g, hand(SAWBONES_DOCK_HAND_YELLOW));
    pay(&mut g);
    assert_eq!(g.p[0].actions_played, 0);
    let mut g = setup(&[TIP_THE_BARKEEP_BLUE, BACK_ALLEY_BREAKLINE_BLUE, MURDEROUS_RABBLE_BLUE], &[], &[], &[]);
    g.p[0].res = 6;
    act(&mut g, hand(TIP_THE_BARKEEP_BLUE));
    pay(&mut g);
    assert_eq!(g.p[0].actions_played, 1);
}

/// CleanUpCombatEffects（NetworkingLibraries.php:2274-2297）: 今の攻撃に当たる効果はリンクの終わりまで残り、そこで持ち主を問わず
/// 消える（防御側の Goldkiss Rum も。trace g1005 #18）。Hook の効果は Pirate の攻撃に当たる（SEACards.php gold_baited_hook）。
#[test]
fn combat_effects_stay_until_link_cleanup() {
    let mut g = setup(&[], &[], &[], &[]);
    g.p[0].allies[0] = Ally { card: RIGGERMORTIS_YELLOW, status: 2, life: 4, uid: 101, ..Default::default() };
    g.p[0].n_allies = 1;
    g.p[0].res = 3;
    g.add_effect(E_HOOK, 0, 0);
    g.add_effect(E_GOLDKISS, 1, 0);
    act(&mut g, Action::new(A_ALLY, 0));
    pay(&mut g);
    while g.n_chain == 0 {
        act(&mut g, PASS);
    }
    // 攻撃が始まっても効果は残る
    assert!(g.has_effect(E_HOOK, 0));
    assert!(g.has_effect(E_GOLDKISS, 1));
    pass_until(&mut g, PH_M, 0);
    assert!(!g.has_effect(E_HOOK, 0));
    assert!(!g.has_effect(E_GOLDKISS, 1));
}

/// StealItem（ItemAbilities.php:292-298）: コントロールを得た Gold は受け取った側の CS_NumGoldCreated を増やす
/// （Tip the Barkeep で渡した Gold。trace g1003 #49）。Hook の終了時の破壊の判定に効く。
#[test]
fn stolen_gold_counts_as_created() {
    let mut g = setup(&[], &[], &[], &[]);
    g.steal_item(GOLD, 1);
    assert_eq!(g.p[1].gold_created, 1);
    assert_eq!(g.p[1].items.as_slice(), &[GOLD]);
}

/// StealItem（ItemAbilities.php:324-325）: コントロールを得たアイテムは、受け取った側のアイテムの先頭に入る
/// （`array_splice($destItems, 0, 0, $block)`）。Gold だけなら並びは見えないが、受け取る側が Goldkiss Rum を持っていると見える。
/// 方策の fuzz（反復 23577 のチェックポイント、seed 24009 #173 ほか 5 局）。
#[test]
fn stolen_item_goes_to_front() {
    let mut g = setup(&[], &[], &[], &[]);
    g.p[1].items.push(GOLDKISS_RUM);
    g.p[1].items.push(GOLD);
    g.steal_item(GOLD, 1);
    assert_eq!(g.p[1].items.as_slice(), &[GOLD, GOLDKISS_RUM, GOLD]);
    assert_eq!(g.p[1].gold_created, 1);
}

/// 同じことを Gold-Baited Hook のヒット時の効果で通す: Goldkiss Rum を持つ側が相手の Gold を奪うと、Gold は Rum の前に入る。
#[test]
fn hook_steal_puts_gold_before_rum() {
    let mut g = setup(&[], &[], &[], &[]);
    g.p[0].allies[0] = Ally { card: RIGGERMORTIS_YELLOW, status: 2, life: 4, uid: 101, ..Default::default() };
    g.p[0].n_allies = 1;
    g.p[0].res = 3;
    g.p[0].items.push(GOLDKISS_RUM);
    g.p[1].items.push(GOLD);
    g.add_effect(E_HOOK, 0, 0);
    act(&mut g, Action::new(A_ALLY, 0));
    // 奪える Gold が 1 つだけなので選択は出ない。ヒットして Hook の効果が解決するまでパスで進める
    for _ in 0..40 {
        if g.p[1].items.is_empty() {
            break;
        }
        let l = legal(&g);
        g.step(if l.contains(&PASS) { PASS } else { l[0] });
    }
    assert!(g.p[1].items.is_empty(), "Hook の効果で Gold を奪っていない");
    assert_eq!(g.p[0].items.as_slice(), &[GOLD, GOLDKISS_RUM]);
    assert_eq!(g.p[0].gold_created, 1);
}

/// RemoveAllyEffects（AllyAbilities.php:118）: 相手の最初の Chum の効果の対象が死んだ Ally のときだけ消す。2 つ目の効果の対象が
/// 死んでも残る。trace g2008 #482。
#[test]
fn chum_effect_removed_only_if_first() {
    let mut g = setup(&[], &[], &[], &[]);
    for (i, uid) in [(0usize, 201u16), (1, 202)] {
        g.p[1].allies[i] = Ally { card: CHUM_FRIENDLY_FIRST_MATE_YELLOW, status: 2, life: 6, uid, ..Default::default() };
    }
    g.p[1].n_allies = 2;
    g.add_effect(E_CHUM, 0, 201);
    g.add_effect(E_CHUM, 0, 202);
    g.destroy_ally(1, 1);
    assert_eq!(g.eff[..g.n_eff as usize].iter().filter(|e| e.id == E_CHUM).count(), 2);
    g.destroy_ally(1, 0);
    assert_eq!(g.eff[..g.n_eff as usize].iter().filter(|e| e.id == E_CHUM).count(), 1);
}

/// CCS_AttackTarget の文字列は対象を決めた時点の添字（THEIRALLY-15 など）のまま、前の Ally が死んでも変わらない（照合用の値）。
#[test]
fn attack_target_string_keeps_index() {
    let mut g = setup(&[], &[], &[], &[]);
    g.p[0].allies[0] = Ally { card: RIGGERMORTIS_YELLOW, status: 2, life: 4, uid: 101, ..Default::default() };
    g.p[0].n_allies = 1;
    for (i, uid) in [(0usize, 201u16), (1, 202)] {
        g.p[1].allies[i] = Ally { card: SAWBONES_DOCK_HAND_YELLOW, status: 2, life: 2, uid, ..Default::default() };
    }
    g.p[1].n_allies = 2;
    g.p[0].res = 3;
    act(&mut g, Action::new(A_ALLY, 0));
    act(&mut g, Action::new(A_TARGET, 2));
    pay(&mut g);
    while g.n_chain == 0 {
        act(&mut g, PASS);
    }
    assert_eq!(g.snapshot_x()["ccs"]["AttackTarget"], "THEIRALLY-15");
    g.destroy_ally(1, 0);
    assert_eq!(g.snapshot_x()["ccs"]["AttackTarget"], "THEIRALLY-15");
}

/// シナリオの `grave`・`arsenal`・`allies` を読んで局面を作る（runner.php の「Rig the zones」と同じ意味）。
/// 置けないゾーン（banish など）は黙って無視せずエラーにする（PR #1 のレビュー 軽微4）。
#[test]
fn scenario_zones_are_read_or_rejected() {
    let side = |extra: &str| {
        format!(
            r#"{{"hero":"gravy_bones_shipwrecked_looter","equip":["carrion_crown"],"hand":["avast_ye_blue"],"deck":["jittery_bones_blue","jittery_bones_blue"]{extra}}}"#
        )
    };
    let sc = format!(
        r#"{{"p1":{},"p2":{},"first":1,"turn":1}}"#,
        side(r#","grave":["chum_friendly_first_mate_yellow","avast_ye_blue"],"arsenal":["sunken_treasure_blue"],"allies":["riggermortis_yellow","scooba_salty_sea_dog_yellow"]"#),
        side("")
    );
    let g = Game::new(&gravy_engine::Config::from_scenario_json(&sc).unwrap(), 1);
    assert_eq!(g.p[0].grave.as_slice(), &[CHUM_FRIENDLY_FIRST_MATE_YELLOW, AVAST_YE_BLUE]);
    assert_eq!(g.p[0].allies_to_grave, 0, "置いた分は今ターンの数に入れない（runner はクラス状態を戻す）");
    assert!(g.has_effect(E_GRAVY, 0), "青を墓地に置いたので Gravy の効果は付く（runner は効果を戻さない）");
    assert_eq!((g.p[0].arsenal, g.p[0].arsenal_up), (SUNKEN_TREASURE_BLUE, true));
    assert_eq!(g.p[0].n_allies, 2);
    assert_eq!(g.p[0].allies[0].card, RIGGERMORTIS_YELLOW);
    assert_eq!(g.p[0].allies[1].card, SCOOBA_SALTY_SEA_DOG_YELLOW);
    assert_ne!(g.p[0].allies[0].uid, g.p[0].allies[1].uid);
    assert_eq!(g.p[1].n_allies, 0);
    assert_eq!(g.n_layers, 0);
    // v2: 追放は置ける（":down" は裏向き）。置いた分は今ターンの数に入れない
    let ban = format!(r#"{{"p1":{},"p2":{},"first":1,"turn":1}}"#, side(r#","banish":["avast_ye_blue","jittery_bones_blue:down"]"#), side(""));
    let g = Game::new(&gravy_engine::Config::from_scenario_json(&ban).unwrap(), 1);
    assert_eq!(g.p[0].banish.as_slice(), &[AVAST_YE_BLUE, JITTERY_BONES_BLUE]);
    assert_eq!(g.p[0].banish.down_bits(), 0b10);
    assert_eq!(g.p[0].banished_n, 0);
    // v3: オーラは置ける（runner は PlayAura の誘発（Viserai の Runechant）と今ターンの数を捨てる）
    let au = format!(r#"{{"p1":{},"p2":{},"first":1,"turn":1}}"#, side(r#","auras":["loan_shark_yellow"]"#), side(""));
    let g = Game::new(&gravy_engine::Config::from_scenario_json(&au).unwrap(), 1);
    assert_eq!(g.p[0].auras.as_slice(), &[LOAN_SHARK_YELLOW]);
    assert_eq!(g.n_layers, 0);
    // まだ置けないゾーン（アイテム）とインベントリは拒否する
    let bad = format!(r#"{{"p1":{},"p2":{},"first":1,"turn":1}}"#, side(r#","items":["gold"]"#), side(""));
    assert!(gravy_engine::Config::from_scenario_json(&bad).is_err());
    let bad = format!(r#"{{"p1":{},"p2":{},"first":1,"turn":1}}"#, side(r#","inventory":["levia_redeemed"]"#), side(""));
    assert!(gravy_engine::Config::from_scenario_json(&bad).is_err());
}

/// 連鎖の今のリンクに p1 のブロックを並べ、`k` 枚目（攻撃が 0）に p1 の装備 `eq`（スロット `slot`）を置いた INSTANT の局面。
/// p1 はほかに出せるものが無い（手札なし・Gold なし・Dead Threads / Compass はタップ済み）。
fn chain_equip_state(k: usize, eq: CardId, slot: u8) -> Game {
    let mut g = setup(&[], &[], &[], &[]);
    g.main = 1;
    g.current = 0;
    g.phase = PH_INSTANT;
    g.ap = 0;
    for e in g.p[0].chr.iter_mut() {
        if e.card == DEAD_THREADS || e.card == COMPASS_OF_SUNKEN_DEPTHS {
            e.tapped = true;
        }
    }
    g.chain[0] = ChainCard { card: SALTWATER_SWELL_BLUE, player: 1, from: F_HAND, ..Default::default() };
    for i in 1..k {
        g.chain[i] = ChainCard { card: MURDEROUS_RABBLE_BLUE, player: 0, from: F_HAND, ..Default::default() };
    }
    g.chain[k] = ChainCard { card: eq, player: 0, from: F_EQUIP, idx: slot, ..Default::default() };
    g.n_chain = k as u8 + 1;
    g.p[0].chr[slot as usize].on_chain = true;
    g.p[0].allies_to_grave = 1;
    g
}

/// 連鎖上の Dead Threads / Compass が「出せる」か（自動パスの判定）。Talishar の HasPlayableCard は今のリンクの k 枚目を
/// IsPlayable(…, "CC", k) で見て（AI/PlayerMacros.php:565-570）、制限の CheckTapped("MYCHAR-k") は判断するプレイヤーの
/// キャラクター配列の平らな添字 k+14 を読む（SEAShared.php:1238-1249、1 枚 16 piece）。k=7 は char[1]（Carrion Crown）の
/// 使用回数 = 1 なので出せない（seed 807・811 の lockstep で Talishar が自動でパスすることを確認。PR #1 レビュー 重大1）。
/// k=6 は char[1] の防御カウンター 0、k=8 は char[1] の「連鎖の上」、k=1 は char[0] の slot（文字列）を読む（runner で配列を出力して確認）。
#[test]
fn chain_equipment_playable_reads_raw_character_index() {
    // 添字 7: Crown の使用回数 1 → タップ扱い → 出せない（自動パス）
    let g = chain_equip_state(7, DEAD_THREADS, 2);
    assert!(g.char_flat_is_one(0, 7 + 14));
    assert!(!g.has_playable(0, PH_INSTANT), "Dead Threads が連鎖の 8 枚目なら Talishar は自動でパスする（seed 807）");
    let g = chain_equip_state(7, COMPASS_OF_SUNKEN_DEPTHS, 5);
    assert!(!g.has_playable(0, PH_INSTANT));
    // 添字 6: Crown の防御カウンター 0 → 出せる（Dead Threads は Ally が墓地に置かれたときだけ）
    let mut g = chain_equip_state(6, DEAD_THREADS, 2);
    assert!(g.has_playable(0, PH_INSTANT));
    g.p[0].allies_to_grave = 0;
    assert!(!g.has_playable(0, PH_INSTANT), "Dead Threads は NumAllyPutInGraveyard が 0 なら出せない");
    // 添字 8: char[1] の「連鎖の上」。Crown が連鎖に無ければ出せる、あればタップ扱い
    let mut g = chain_equip_state(8, COMPASS_OF_SUNKEN_DEPTHS, 5);
    assert!(g.has_playable(0, PH_INSTANT));
    g.p[0].chr[1].on_chain = true;
    assert!(!g.has_playable(0, PH_INSTANT));
    // 添字 1: char[0] の piece 15（slot の文字列）は 1 にならない → 出せる
    let g = chain_equip_state(1, COMPASS_OF_SUNKEN_DEPTHS, 5);
    assert!(g.has_playable(0, PH_INSTANT));
}

/// 対象の無いブロック（MISSINGTARGET）で、IsActivated が真のカードは行き先へ送られない（NetworkingLibraries.php:4911-4912）。
/// Fearless Confrontation（種類 "I,AA"）は防御側の CS_AbilityIndex が 1（"AA"）以外なら IsActivated が真になり、防御側の墓地には置かれない
/// （CardDictionary.php:1710-1721,3422-3427。runner で CS_AbilityIndex を "-",0,1,2,3 にして IsActivated を確かめた: 1 だけ偽）。
/// seed 801（defend の lockstep、161 手目。手番は Chum の Attack = 添字 1）で Talishar のどちらの墓地にも Fearless が無いことを確認（PR #1 レビュー 重大2）。
/// 手番側の墓地へ置かれるかは手番側の添字で決まる（下のテスト）: 手番が Riggermortis（能力が 1 つ、場の 0 番 → 添字 0）で攻撃していれば置かれ、
/// Chum（Attack = 添字 1）なら置かれない。B の自動パスだけを止めた Talishar で両方を確かめた（PR #1 再レビュー 指摘 1）。
#[test]
fn fearless_block_with_missing_target_vanishes_unless_ability_index_is_attack() {
    for (attacker, to_main) in [(RIGGERMORTIS_YELLOW, true), (CHUM_FRIENDLY_FIRST_MATE_YELLOW, false)] {
        for (ab, vanishes) in [(AB_NONE, true), (0u8, true), (BTN_ATTACK, false)] {
            let mut g = setup(&[], &[FEARLESS_CONFRONTATION_BLUE, TIP_THE_BARKEEP_BLUE], &[], &[]);
            g.p[0].allies[0] = Ally { card: attacker, status: 2, life: 4, uid: 101, ..Default::default() };
            g.p[0].n_allies = 1;
            for (i, uid) in [(0usize, 201u16), (1, 202)] {
                g.p[1].allies[i] = Ally { card: SAWBONES_DOCK_HAND_YELLOW, status: 2, life: 2, uid, ..Default::default() };
            }
            g.p[1].n_allies = 2;
            g.p[0].res = 3;
            act(&mut g, Action::new(A_ALLY, 0));
            if g.phase == PH_BUTTON {
                act(&mut g, Action::new(A_BUTTON, BTN_ATTACK));
            }
            g.apply(Action::new(A_TARGET, 2));
            for _ in 0..20 {
                if g.phase == PH_B {
                    break;
                }
                g.apply(PASS);
            }
            assert_eq!((g.phase, g.current), (PH_B, 1));
            assert_eq!(g.ab_idx[0] == BTN_ATTACK, !to_main, "手番側の CS_AbilityIndex（Riggermortis は 0、Chum の Attack は 1）");
            g.ab_idx[1] = ab;
            let (g0, g1) = (g.p[0].grave.len(), g.p[1].grave.len());
            let base = [g.card_count(0), g.card_count(1)];
            g.apply(hand(FEARLESS_CONFRONTATION_BLUE));
            g.macros();
            assert_eq!(g.n_chain, 0, "チェインが閉じていない");
            assert_eq!(g.p[0].grave.len(), g0 + to_main as usize, "手番側の墓地は手番側の添字で決まる（1 なら置かれない）");
            assert_eq!(g.p[0].grave.as_slice().contains(&FEARLESS_CONFRONTATION_BLUE), to_main);
            assert_eq!(g.p[1].grave.len(), g1 + (!vanishes) as usize, "CS_AbilityIndex {ab}");
            assert!(!g.p[1].hand.as_slice().contains(&FEARLESS_CONFRONTATION_BLUE));
            // カードの総数の不変量（selfplay と同じ数え方）は card_adj で合う
            let (tip, _) = gravy_engine::cards::in_transit(&g, 1);
            assert_eq!(g.card_count(1) + tip, base[1], "p2 のカード総数（消えた分は card_adj で数え直す）");
            assert_eq!(g.card_count(0), base[0]);
        }
    }
}

/// 対象の無いブロック（MISSINGTARGET）の Fearless Confrontation は、手番側の CS_AbilityIndex が 1（"AA"）以外なら**手番側の墓地**へ置かれる。
/// 末尾の ResolveCard（CoreLogic.php:4688-4702）は CloseCombatChain の後（フェイズ M・$currentPlayer = 手番）に GoesOnCombatChain を見て、
/// Fearless の特例（CardDictionary.php:3359-3360）は手番側の CS_AbilityIndex で種類 "I,AA" を引く（GetResolvedAbilityType、:1710-1721）。
/// 手番が手札の 0 枚目・2 枚目から攻撃カードを出していれば添字は 0・2 で "AA" にならず、GoesWhere が手番側へ積まれる。1 枚目なら置かれない。
/// 防御側の 1 回目の送り先（防御側の添字 "-" → IsActivated が真）は無いので、防御側の墓地には入らない。
/// B の自動パスだけを止めた Talishar（b34ad12b）で、Murderous Rabble を手札の 0・1・2 枚目から Ally へ攻撃 → Fearless でブロックして確かめた
/// （墓地は順に [Fearless, Rabble]・[Rabble]・[Fearless, Rabble]。PR #1 再レビュー 指摘 1）。
#[test]
fn fearless_block_with_missing_target_goes_to_turn_players_graveyard_unless_attack_index() {
    for (idx, to_main) in [(0usize, true), (1, false), (2, true)] {
        let mut h = [JITTERY_BONES_BLUE; 4];
        h[idx] = MURDEROUS_RABBLE_BLUE;
        let mut g = setup(&h, &[FEARLESS_CONFRONTATION_BLUE, JITTERY_BONES_BLUE], &[JITTERY_BONES_BLUE; 20], &[]);
        for (i, uid) in [(0usize, 201u16), (1, 202)] {
            g.p[1].allies[i] = Ally { card: SAWBONES_DOCK_HAND_YELLOW, status: 2, life: 2, uid, ..Default::default() };
        }
        g.p[1].n_allies = 2;
        act(&mut g, hand(MURDEROUS_RABBLE_BLUE));
        pay(&mut g);
        g.apply(Action::new(A_TARGET, 1));
        for _ in 0..20 {
            if g.phase == PH_B {
                break;
            }
            g.apply(PASS);
        }
        assert_eq!((g.phase, g.current), (PH_B, 1));
        assert_eq!(g.ab_idx[0], idx as u8, "手番側の CS_AbilityIndex は手札の添字");
        assert_eq!(g.ab_idx[1], AB_NONE);
        let base = [g.card_count(0), g.card_count(1)];
        g.apply(hand(FEARLESS_CONFRONTATION_BLUE));
        g.macros();
        assert_eq!(g.n_chain, 0, "チェインが閉じていない");
        let want: &[CardId] = if to_main { &[FEARLESS_CONFRONTATION_BLUE, MURDEROUS_RABBLE_BLUE] } else { &[MURDEROUS_RABBLE_BLUE] };
        assert_eq!(g.p[0].grave.as_slice(), want, "手番側の墓地（手札の {idx} 枚目から攻撃）");
        assert!(g.p[1].grave.as_slice().is_empty(), "防御側の墓地には入らない");
        assert!(!g.p[1].hand.as_slice().contains(&FEARLESS_CONFRONTATION_BLUE));
        // カードの総数の不変量（selfplay と同じ数え方）は card_adj で合う
        assert_eq!(g.card_count(1), base[1], "p2 のカード総数（消えた分は card_adj で数え直す）");
        assert_eq!(g.card_count(0), base[0], "p1 のカード総数（増えた分は card_adj で数え直す）");
    }
}

/// Fearless Confrontation の Attack の名前は CanAttack と同じ条件で、層の数に RESOLUTIONSTEP の層を数えない
/// （CardDictionary.php:1362-1364・1545-1549、CanAttack :1605-1609）。go again の攻撃が解決した後の解決ステップ（M、AP 1、
/// チェインのリンクは過去のリンクへ移って空）で手札から出すと Ability と Attack の両方のボタンが出る。trace v11b g5232 #146。
#[test]
fn fearless_in_resolution_step_offers_ability_and_attack() {
    let mut g = setup(&[GOLDEN_TIPPLE_BLUE, TIP_THE_BARKEEP_BLUE, FEARLESS_CONFRONTATION_BLUE, TIP_THE_BARKEEP_BLUE], &[], &[], &[]);
    act(&mut g, hand(GOLDEN_TIPPLE_BLUE));
    pay(&mut g);
    for _ in 0..50 {
        if g.phase == PH_M && g.current == 0 && g.is_resolution_step() {
            break;
        }
        let l = legal(&g);
        let a = if l.contains(&PASS) { PASS } else { l[0] };
        g.step(a);
    }
    assert!(g.phase == PH_M && g.current == 0 && g.is_resolution_step(), "解決ステップに届かない（{} p{}）", phase_name(g.phase), g.current + 1);
    assert_eq!((g.ap, g.n_chain), (1, 0), "go again で AP 1、今のリンクは空");
    assert!(g.p[0].hand.as_slice().contains(&FEARLESS_CONFRONTATION_BLUE));
    act(&mut g, hand(FEARLESS_CONFRONTATION_BLUE));
    assert_eq!(g.phase, PH_BUTTON);
    let l = legal(&g);
    assert!(l.contains(&Action::new(A_BUTTON, BTN_INSTANT)) && l.contains(&Action::new(A_BUTTON, BTN_ATTACK)), "Ability と Attack の両方");
    act(&mut g, Action::new(A_BUTTON, BTN_ATTACK));
    assert!(!g.p[0].grave.as_slice().contains(&FEARLESS_CONFRONTATION_BLUE), "攻撃として出したので捨てられない");
}

/// Ally のカード（場・手札・デッキ・墓地・アーセナルの合計）が MAX_ALLY を超えるデッキ・シナリオは設定の時点でエラーにする
/// （PR #1 レビュー 重大3。v1 は 1+スロットの下 4 ビットで 16 体目がヒーローと重なったので 15 枚までだった。v1.1 は A_TARGET の
/// 区間が 32・MAX_ALLY が 24 で、全部が場に出ても攻撃対象の行動番号は重ならない）。溢れ（MAX_ALLY+1 体目）は release でも
/// Game::overflowed で分かる。
#[test]
fn too_many_allies_are_rejected_and_overflow_is_flagged() {
    let deck = |n: usize| {
        format!(
            r#"{{"hero":"gravy_bones_shipwrecked_looter","equip":["carrion_crown"],"deck":{{"riggermortis_yellow":{n},"murderous_rabble_blue":{}}}}}"#,
            40 - n
        )
    };
    assert!(Config::from_deck_json(&deck(MAX_ALLY), 1).is_ok());
    assert!(Config::from_deck_json(&deck(MAX_ALLY + 1), 1).is_err());
    let side = |n: usize| {
        let a = vec![r#""riggermortis_yellow""#; n].join(",");
        format!(r#"{{"hero":"gravy_bones_shipwrecked_looter","equip":["carrion_crown"],"hand":[],"deck":["avast_ye_blue"],"allies":[{a}]}}"#)
    };
    let sc = |n: usize| format!(r#"{{"p1":{},"p2":{},"first":1,"turn":1}}"#, side(0), side(n));
    assert!(Config::from_scenario_json(&sc(MAX_ALLY)).is_ok());
    assert!(Config::from_scenario_json(&sc(MAX_ALLY + 1)).is_err());
    let mut g = Game::new(&Config::from_scenario_json(&sc(MAX_ALLY - 1)).unwrap(), 1);
    assert!(!g.overflowed());
    // 攻撃対象の行動番号はヒーロー（0）とも互いにも重ならない
    assert!(Action::new(A_TARGET, MAX_ALLY as u8).index() < ACTION_START[A_TARGET as usize + 1]);
    assert_ne!(Action::new(A_TARGET, MAX_ALLY as u8).index(), Action::new(A_TARGET, 0).index());
    for _ in 0..2 {
        let a = g.p[1].allies[0];
        g.p[1].add_ally(a);
    }
    assert_eq!(g.p[1].n_allies as usize, MAX_ALLY);
    assert!(g.overflowed(), "MAX_ALLY+1 体目は捨てられ、印が残る");
    let mut h = Game::new(&Config::from_scenario_json(&sc(0)).unwrap(), 1);
    for _ in 0..MAX_HAND + 1 {
        h.p[0].hand.push(AVAST_YE_BLUE);
    }
    assert!(h.overflowed(), "ゾーンの溢れも印が残る");
}

/// Ally へのダメージを Sawbones の効果で防ぐとき、Talishar は今ターンの効果の並びを後ろから走査して消す
/// （AllyAbilities.php AllyDamagePrevention）。前から消すと残る効果の中身は同じでも並び順が変わり、後でヒーローが
/// ダメージを受けたときの「どの軽減を使うか」の選択肢の番号（CURRENTTURNEFFECTS-i）がずれる（policy fuzz g7247 #413、g7638 #341）。
#[test]
fn ally_damage_prevention_consumes_last_sawbones_effect() {
    let mut g = setup(&[], &[], &[], &[]);
    let card = SAWBONES_DOCK_HAND_YELLOW;
    g.p[1].add_ally(Ally { card, status: 2, life: ci(card).ally_health, tapped: false, uid: 900, power: 0 });
    g.add_effect(E_SAWBONES, 1, 0);
    g.add_effect(E_ANKA, 0, 0);
    g.add_effect(E_SAWBONES, 1, 0);
    g.add_effect(E_SAWBONES, 1, 0);
    g.add_effect(E_SAWBONES, 0, 0); // 相手の効果は使わない
    let i = g.p[1].n_allies as usize - 1;
    assert_eq!(gravy_engine::cards::ally_damage_prevention(&mut g, 1, i, 1), 0);
    let ids: Vec<(u8, u8)> = g.eff[..g.n_eff as usize].iter().map(|e| (e.id, e.player)).collect();
    assert_eq!(ids, vec![(E_SAWBONES, 1), (E_ANKA, 0), (E_SAWBONES, 1), (E_SAWBONES, 0)]);
    // 2 点なら後ろから 2 つ。足りなければ残りのダメージが返る
    assert_eq!(gravy_engine::cards::ally_damage_prevention(&mut g, 1, i, 3), 1);
    let ids: Vec<(u8, u8)> = g.eff[..g.n_eff as usize].iter().map(|e| (e.id, e.player)).collect();
    assert_eq!(ids, vec![(E_ANKA, 0), (E_SAWBONES, 0)]);
}
