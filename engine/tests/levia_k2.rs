//! v2 担当 K2 のカード（Levia の大きい効果 9 枚とトークン）のテスト。根拠は Talishar（/tmp/Talishar、b34ad12b）の ファイル:行。
//! 局面: p1 = Levia（Hexagore、装備なし）が先手で M、p2 = Gravy。

use gravy_engine::cards::levia_k2::{self, *};
use gravy_engine::cards_gen::*;
use gravy_engine::config::SideConfig;
use gravy_engine::game::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};

const FILL: CardId = GRAVELING_GROWL_RED; // 赤・パワー 7・Blood Debt

fn levia(hand: &[CardId], deck: &[CardId], grave: &[CardId], banish: &[CardId]) -> SideConfig {
    let mut d = deck.to_vec();
    d.extend(std::iter::repeat(FILL).take(20));
    SideConfig {
        hero: LEVIA_SHADOWBORN_ABOMINATION,
        weapons: vec![HEXAGORE_THE_DEATH_HYDRA],
        hand: hand.to_vec(),
        deck: d,
        grave: grave.to_vec(),
        banish: banish.iter().map(|&c| (c, false)).collect(),
        ..Default::default()
    }
}

fn gravy() -> SideConfig {
    SideConfig {
        hero: GRAVY_BONES_SHIPWRECKED_LOOTER,
        equip: vec![CARRION_CROWN, DEAD_THREADS, GOLD_BAITED_HOOK, MAGE_MASTER_BOOTS, COMPASS_OF_SUNKEN_DEPTHS],
        deck: vec![MURDEROUS_RABBLE_BLUE; 20],
        ..Default::default()
    }
}

fn setup(s: SideConfig) -> Game {
    Game::new(&Config { p: [s, gravy()], first: 0, turn: 1 }, 7)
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

/// 層が無くなって p1 の M に戻るか、選択のプロンプトが出るまでパスする。
#[track_caller]
fn resolve(g: &mut Game) {
    for _ in 0..100 {
        pay(g);
        if matches!(g.phase, PH_OPT | PH_CHOOSEMZ | PH_MAYCHOOSEMZ | PH_BUTTON) || (g.phase == PH_M && g.n_layers == 0 && g.current == 0) {
            return;
        }
        let l = legal(g);
        g.step(if l.contains(&Action::PASS) { Action::PASS } else { l[0] });
    }
    panic!("解決が終わらない（{}）", phase_name(g.phase));
}

#[track_caller]
fn pass_until(g: &mut Game, phase: u8, player: u8) {
    for _ in 0..300 {
        if g.phase == phase && g.current == player {
            return;
        }
        let l = legal(g);
        g.step(if l.contains(&Action::PASS) { Action::PASS } else { l[0] });
    }
    panic!("{} p{} に届かない（今 {}）", phase_name(phase), player + 1, phase_name(g.phase));
}

fn play(g: &mut Game, c: CardId) {
    act(g, Action::with_card(A_HAND, c));
    pay(g);
}

// ======================= Pull from Beyond =======================
/// IARCards.php:1380-1390: Opt 2 の後にデッキの上を追放し、青なら Gate to i'Arathael を作る。
#[test]
fn pull_from_beyond_blue_top_makes_gate() {
    let mut g = setup(levia(&[PULL_FROM_BEYOND_BLUE], &[DREAD_SCREAMER_BLUE, FILL], &[], &[]));
    play(&mut g, PULL_FROM_BEYOND_BLUE);
    resolve(&mut g);
    assert_eq!(g.phase, PH_OPT);
    assert_eq!(g.prompt_card, PULL_FROM_BEYOND_BLUE);
    // 見た順のまま 2 枚とも上（perm 0・split 2）
    act(&mut g, Action::new(A_OPT, 2));
    resolve(&mut g);
    let me = &g.p[0];
    assert_eq!(me.banish.c[me.banish.len() - 1], DREAD_SCREAMER_BLUE);
    assert_eq!(me.auras.count(GATE_TO_IARATHAEL), 1);
}

#[test]
fn pull_from_beyond_red_top_no_gate() {
    let mut g = setup(levia(&[PULL_FROM_BEYOND_BLUE], &[DREAD_SCREAMER_BLUE, DREAD_SCREAMER_RED], &[], &[]));
    play(&mut g, PULL_FROM_BEYOND_BLUE);
    resolve(&mut g);
    // 2 枚とも下（split 0）: 上は FILL（赤）
    act(&mut g, Action::new(A_OPT, 0));
    resolve(&mut g);
    let me = &g.p[0];
    assert_eq!(me.banish.c[me.banish.len() - 1], FILL);
    assert_eq!(me.auras.count(GATE_TO_IARATHAEL), 0);
}

// ======================= Rites of Nightfall と Gate to i'Arathael =======================
/// IARCards.php:6873-6876（Gate を作る）、922-949（Gate: Instant・コスト 1・追放の Blood Debt の A/AA を対象に、
/// そのカードをこのターンにプレイしてよい）、NetworkingLibraries.php:2638-2647（使うと効果が消える）。
#[test]
fn rites_gate_lets_play_from_banish() {
    // Dread Screamer は墓地 3 枚以上でプレイできる（levia.rs play_restricted）
    let mut g = setup(levia(&[RITES_OF_NIGHTFALL_BLUE, DIABOLIC_OFFERING_BLUE, DIABOLIC_OFFERING_BLUE], &[], &[FILL; 3], &[DREAD_SCREAMER_RED]));
    let from_banish = Action::choose(Z_MYBANISH, DREAD_SCREAMER_RED);
    assert!(!legal(&g).contains(&from_banish));
    play(&mut g, RITES_OF_NIGHTFALL_BLUE);
    resolve(&mut g);
    assert_eq!(g.p[0].auras.count(GATE_TO_IARATHAEL), 1);
    // Gate の起動（対象が 1 つなら選択は自動）
    act(&mut g, Action::with_card(A_ITEM, GATE_TO_IARATHAEL));
    pay(&mut g);
    if g.phase == PH_CHOOSEMZ {
        act(&mut g, Action::choose(Z_MYBANISH, DREAD_SCREAMER_RED));
    }
    assert_eq!(g.p[0].auras.count(GATE_TO_IARATHAEL), 0, "支払いで Gate は壊れる");
    resolve(&mut g);
    assert!(g.has_effect(E_GATE, 0));
    assert_ne!(levia_k2::banish_modes(&g, 0, 0) & 1 << MODE_GATE, 0);
    act(&mut g, from_banish);
    pay(&mut g);
    assert!(!g.has_effect(E_GATE, 0), "使った許可は消える");
    assert!(!g.p[0].banish.as_slice().contains(&DREAD_SCREAMER_RED), "追放領域から出た（追放の 3 枚は墓地からの追加コスト）");
}

/// Gate は追放領域に Blood Debt の A/AA が無ければ起動できない（IsPlayRestricted、IARCards.php:946-949）。
#[test]
fn gate_needs_target() {
    let mut g = setup(levia(&[RITES_OF_NIGHTFALL_BLUE, DIABOLIC_OFFERING_BLUE], &[], &[], &[WRECKER_ROMP_BLUE]));
    play(&mut g, RITES_OF_NIGHTFALL_BLUE);
    resolve(&mut g);
    assert_eq!(g.p[0].auras.count(GATE_TO_IARATHAEL), 1);
    assert!(!legal(&g).contains(&Action::with_card(A_ITEM, GATE_TO_IARATHAEL)));
}

// ======================= Goremass Summoning と Blasmophet, the Insatiable Hunger =======================
/// IARCards.php:7274-7280: このターンに 6 以上のパワーのカードを追放していなければ何も起きない。
#[test]
fn goremass_without_banish6_does_nothing() {
    let mut g = setup(levia(&[GOREMASS_SUMMONING_BLUE, DIABOLIC_OFFERING_BLUE], &[], &[], &[]));
    play(&mut g, GOREMASS_SUMMONING_BLUE);
    resolve(&mut g);
    assert_eq!(g.p[0].n_allies, 0);
}

/// 追放していれば Hunger を出し、EntersArenaAbility の効果で追放の Blood Debt の A/AA をプレイできる
/// （IARCards.php:1486-1501、CardDictionary.php:4129、NetworkingLibraries.php:2627-2630）。
#[test]
fn goremass_makes_hunger() {
    let mut g = setup(levia(&[GOREMASS_SUMMONING_BLUE, DIABOLIC_OFFERING_BLUE], &[], &[], &[DREAD_SCREAMER_RED, WRECKER_ROMP_BLUE]));
    g.p[0].num6_ban = 1;
    play(&mut g, GOREMASS_SUMMONING_BLUE);
    resolve(&mut g);
    assert_eq!(g.p[0].n_allies, 1);
    assert_eq!(g.p[0].allies[0].card, BLASMOPHET_THE_INSATIABLE_HUNGER);
    assert!(g.has_effect(E_HUNGER, 0));
    assert_eq!(levia_k2::banish_modes(&g, 0, 0), 1 << MODE_HUNGER);
    assert_eq!(levia_k2::banish_modes(&g, 0, 1), 0, "Blood Debt でないカードは出せない");
    // Hunger は攻撃できない（AbilityType が無い。CardDictionary.php:1157-1180）
    assert!(!legal(&g).contains(&Action::new(A_ALLY, 0)));
}

/// Unique の規則（IARShared.php:84-127）: Blasmophet（Moniker が同じ）が 2 体なら 1 体を選んで取り除く。
#[test]
fn hunger_unique_rule() {
    let mut s = levia(&[GOREMASS_SUMMONING_BLUE, DIABOLIC_OFFERING_BLUE], &[], &[], &[]);
    s.allies = vec![BLASMOPHET_THE_SOUL_HARVESTER];
    let mut g = setup(s);
    g.p[0].num6_ban = 1;
    play(&mut g, GOREMASS_SUMMONING_BLUE);
    resolve(&mut g);
    assert_eq!(g.phase, PH_CHOOSEMZ);
    assert_eq!(g.n_opts, 2);
    act(&mut g, Action::new(A_ALLY, 0)); // Soul Harvester を取り除く
    assert_eq!(g.p[0].n_allies, 1);
    assert_eq!(g.p[0].allies[0].card, BLASMOPHET_THE_INSATIABLE_HUNGER);
}

/// 終了フェイズ（IARCards.php:1455-1484）: 手札を 1 枚追放してよい。このターンに Blood Debt を追放していなければ破壊。
#[test]
fn hunger_end_phase_starves() {
    let mut s = levia(&[WRECKER_ROMP_BLUE], &[], &[], &[]);
    s.allies = vec![BLASMOPHET_THE_INSATIABLE_HUNGER];
    let mut g = setup(s);
    pass_until(&mut g, PH_MAYCHOOSEMZ, 0);
    assert_eq!(g.prompt_card, BLASMOPHET_THE_INSATIABLE_HUNGER);
    act(&mut g, Action::PASS);
    assert_eq!(g.p[0].n_allies, 0);
}

#[test]
fn hunger_end_phase_fed_by_hand() {
    let mut s = levia(&[DREAD_SCREAMER_RED], &[], &[], &[]);
    s.allies = vec![BLASMOPHET_THE_INSATIABLE_HUNGER];
    let mut g = setup(s);
    pass_until(&mut g, PH_MAYCHOOSEMZ, 0);
    act(&mut g, Action::choose(Z_MYHAND, DREAD_SCREAMER_RED)); // Blood Debt を追放 → 残る
    assert_eq!(g.p[0].n_allies, 1);
    assert_eq!(g.p[0].banish.c[0], DREAD_SCREAMER_RED);
}

// ======================= Shadowrealm Horror =======================
/// MSTCards.php:2089-2097・MONBrute.php:82-96: 墓地 3 枚未満では出せない。3 枚とも 6 以上なら BUFF・GOAGAIN・PLAY。
#[test]
fn horror_needs_three_and_buffs() {
    let g = setup(levia(&[SHADOWREALM_HORROR_RED, DIABOLIC_OFFERING_BLUE], &[], &[FILL, FILL], &[]));
    assert!(!legal(&g).contains(&Action::with_card(A_HAND, SHADOWREALM_HORROR_RED)));
    let mut g = setup(levia(&[SHADOWREALM_HORROR_RED, DIABOLIC_OFFERING_BLUE], &[], &[FILL, FILL, FILL], &[]));
    play(&mut g, SHADOWREALM_HORROR_RED);
    assert_eq!(g.p[0].grave.len(), 0, "墓地の 3 枚は追放された");
    for e in [E_HORROR_BUFF, E_HORROR_GA, E_HORROR_PLAY] {
        assert!(g.has_effect(e, 0), "効果 {}", e);
    }
}

// ======================= Soul Harvest =======================
/// MONCards.php:3641-3684: 表向きの墓地 6 枚を追放、Blood Debt の枚数 n で +n。
/// ちょうど 6 枚でも選ぶ: Talishar の FINDINDICES（GameLogic.php:319-327）は墓地の配列の要素数（Discard.php:40-42、
/// 1 枚が複数の要素）で数えるので、MULTICHOOSEDISCARD の自動選択（PlayerMacros.php:430-437）にかからない
/// （記録 core0 g6000 #61 で確認）。
#[test]
fn soul_harvest_exact_six() {
    let grave = [FILL, FILL, FILL, WRECKER_ROMP_BLUE, WRECKER_ROMP_BLUE, WRECKER_ROMP_BLUE];
    let g = setup(levia(&[SOUL_HARVEST_BLUE, DIABOLIC_OFFERING_BLUE, DIABOLIC_OFFERING_BLUE], &[], &grave[..5], &[]));
    assert!(!legal(&g).contains(&Action::with_card(A_HAND, SOUL_HARVEST_BLUE)));
    let mut g = setup(levia(&[SOUL_HARVEST_BLUE, DIABOLIC_OFFERING_BLUE, DIABOLIC_OFFERING_BLUE], &[], &grave, &[]));
    act(&mut g, Action::with_card(A_HAND, SOUL_HARVEST_BLUE));
    let mut n = 0;
    while g.phase == PH_K2_MULTI || g.phase == PH_P {
        if g.phase == PH_P {
            pay(&mut g);
            continue;
        }
        let a = legal(&g)[0];
        g.step(a);
        n += 1;
    }
    assert_eq!(n, 6, "ちょうど 6 枚でも 6 回選ぶ");
    assert_eq!(g.p[0].grave.len(), 0);
    assert_eq!(g.p[0].banish.len(), 6);
    assert!(g.has_effect(E_SOUL1 + 2, 0), "Blood Debt 3 枚で +3");
}

/// 7 枚以上なら 1 枚ずつ 6 回選ぶ（PH_K2_MULTI。カード ID の昇順でだけ選べる）。
#[test]
fn soul_harvest_multi_choose() {
    let grave = [FILL, FILL, FILL, WRECKER_ROMP_BLUE, WRECKER_ROMP_BLUE, WRECKER_ROMP_BLUE, DREAD_SCREAMER_RED];
    let mut g = setup(levia(&[SOUL_HARVEST_BLUE, DIABOLIC_OFFERING_BLUE, DIABOLIC_OFFERING_BLUE], &[], &grave, &[]));
    act(&mut g, Action::with_card(A_HAND, SOUL_HARVEST_BLUE));
    let mut n = 0;
    while g.phase == PH_K2_MULTI || g.phase == PH_P {
        if g.phase == PH_P {
            pay(&mut g);
            continue;
        }
        let a = legal(&g)[0];
        g.step(a);
        n += 1;
    }
    assert_eq!(n, 6);
    assert_eq!(g.p[0].grave.len(), 1);
    assert_eq!(g.p[0].banish.len(), 6);
}

// ======================= Doomsday =======================
/// CardDictionary.php:2602-2603（表向きの Blood Debt が 6 枚未満なら出せない）、MONTalent.php:65-67（Soul Harvester を出す）。
#[test]
fn doomsday_needs_six_blood_debt() {
    let g = setup(levia(&[DOOMSDAY_BLUE], &[], &[], &[FILL; 5]));
    assert!(!legal(&g).contains(&Action::with_card(A_HAND, DOOMSDAY_BLUE)));
    let mut g = setup(levia(&[DOOMSDAY_BLUE], &[], &[], &[FILL; 6]));
    play(&mut g, DOOMSDAY_BLUE);
    resolve(&mut g);
    assert_eq!(g.p[0].n_allies, 1);
    assert_eq!(g.p[0].allies[0].card, BLASMOPHET_THE_SOUL_HARVESTER);
}

// ======================= Beast Within =======================
/// CardSetters.php:840-842（手札から墓地に置かれたら誘発）、DecisionQueueEffects.php:698-716（6 以上が出るまで追放して 1 ライフずつ失い、
/// 6 以上のカードを手札へ）。
#[test]
fn beast_within_digs_until_six() {
    let mut g = setup(levia(&[], &[WRECKER_ROMP_BLUE], &[], &[]));
    g.feat |= FT_LEVIA_K2; // 局面に無い Beast Within を墓地に置くので、その処理（K2）を立てる
    // Wrecker Romp（青）はパワー 6。デッキの上 2 枚目以降は FILL
    let life = g.p[0].life;
    g.add_graveyard_from(BEAST_WITHIN_YELLOW, 0, F_HAND, false);
    assert!(g.n_layers > 0);
    resolve(&mut g);
    assert_eq!(g.p[0].life, life - 1);
    assert_eq!(g.p[0].hand.as_slice(), &[WRECKER_ROMP_BLUE]);
}

// ======================= Deadwood Rumbler =======================
/// MONCards.php:965-980: 攻撃時に 1 枚引き、無作為に 1 枚捨てる。6 以上なら墓地の 1 枚を追放する選択。
#[test]
fn deadwood_rumbler_attack_trigger() {
    let mut g = setup(levia(&[DEADWOOD_RUMBLER_BLUE, DIABOLIC_OFFERING_BLUE, FILL], &[], &[WRECKER_ROMP_BLUE], &[]));
    play(&mut g, DEADWOOD_RUMBLER_BLUE);
    resolve(&mut g);
    // 手札は FILL と引いた FILL（どちらもパワー 7）→ 1 枚捨てて墓地から追放する選択
    assert_eq!(g.phase, PH_CHOOSEMZ);
    assert_eq!(g.prompt_card, DEADWOOD_RUMBLER_BLUE);
    assert_eq!(g.p[0].hand.len(), 1);
}

/// 層にある Gate の対象（追放の位置 + 1）は、追放から取り除きがあると詰める（PR #22 レビュー 軽微7。Talishar は対象を固有 ID で
/// 持つ: IARCards.php:922-930）。対象のカード自身が離れたら、足される効果はどのカードにも当たらない。
#[test]
fn gate_layer_target_follows_banish_removal() {
    let mut g = setup(levia(&[], &[], &[], &[FILL, DREAD_SCREAMER_RED, WRECKER_ROMP_BLUE]));
    g.feat |= FT_LEVIA_K2; // 局面に無い Gate の層を積むので、その処理（K2）を立てる
    let gate = Layer { kind: LK_CARD, player: 0, card: GATE_TO_IARATHAEL, target: 2, ..Default::default() }; // Dread Screamer（位置 1）
    g.add_layer(gate);
    let k = g.n_layers as usize - 1;
    g.banish_remove(0, 0); // 前のカードが抜ける → 位置 0
    assert_eq!(g.layers[k].target, 1);
    g.banish_remove(0, 1); // 後ろのカードが抜けても変わらない
    assert_eq!(g.layers[k].target, 1);
    let l = g.layers[k];
    levia_k2::play_ability(&mut g, Layer { from: F_PLAY, ..l });
    assert!(g.has_effect(E_GATE, 0));
    assert_ne!(levia_k2::banish_modes(&g, 0, 0) & 1 << MODE_GATE, 0, "詰めた位置の Dread Screamer に許可");
    // 対象自身が離れた
    let mut g = setup(levia(&[], &[], &[], &[FILL, DREAD_SCREAMER_RED, WRECKER_ROMP_BLUE]));
    g.feat |= FT_LEVIA_K2;
    g.add_layer(gate);
    g.banish_remove(0, 1);
    assert_eq!(g.layers[k].target, GATE_TARGET_GONE);
    let l = g.layers[k];
    levia_k2::play_ability(&mut g, Layer { from: F_PLAY, ..l });
    assert!(g.has_effect(E_GATE, 0));
    for i in 0..g.p[0].banish.len() {
        assert_eq!(levia_k2::banish_modes(&g, 0, i) & 1 << MODE_GATE, 0, "位置 {i} に許可が付かない");
    }
}
