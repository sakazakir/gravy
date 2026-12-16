//! v2（Levia）担当 K3 のカードのテスト。期待値は Talishar（b34ad12b）のコードの読みと、K3 の記録
//! （/tmp/k3/r1〜r3・b1〜b3、seed 31000〜36000 番台。replay で全判断点一致）で確かめた挙動。
//! p1 = Gravy（添字 0）、p2 = Levia（添字 1）。

use gravy_engine::cards;
use gravy_engine::cards::levia_k3::*;
use gravy_engine::cards_gen::*;
use gravy_engine::config::SideConfig;
use gravy_engine::game::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};

fn gravy(equip: &[CardId], hand: &[CardId], deck: &[CardId]) -> SideConfig {
    SideConfig { hero: GRAVY_BONES_SHIPWRECKED_LOOTER, equip: equip.to_vec(), hand: hand.to_vec(), deck: deck.to_vec(), ..Default::default() }
}

fn levia(equip: &[CardId], hand: &[CardId], deck: &[CardId]) -> SideConfig {
    SideConfig {
        hero: LEVIA_SHADOWBORN_ABOMINATION,
        weapons: vec![HEXAGORE_THE_DEATH_HYDRA],
        equip: equip.to_vec(),
        hand: hand.to_vec(),
        deck: deck.to_vec(),
        ..Default::default()
    }
}

fn pobs(g: &Game, v: u8) -> Vec<u8> {
    let mut o = vec![0u8; gravy_engine::obs::OBS_DIM];
    gravy_engine::obs::write_policy_obs(g, v, &mut o);
    o
}

fn fill(c: CardId) -> Vec<CardId> {
    vec![c; 20]
}

fn game(p1: SideConfig, p2: SideConfig, first: u8) -> Game {
    Game::new(&Config { p: [p1, p2], first, turn: 1 }, 7)
}

fn legal(g: &Game) -> Vec<Action> {
    let mut l = ActionList::default();
    g.legal(&mut l);
    l.as_slice().to_vec()
}

fn where_(g: &Game) -> String {
    format!("phase {} p{} 合法手 {:?}", phase_name(g.phase), g.current + 1, legal(g).iter().map(|x| (x.kind(), x.arg())).collect::<Vec<_>>())
}

#[track_caller]
fn act(g: &mut Game, a: Action) {
    assert!(legal(g).contains(&a), "合法でない: kind {} arg {}（{}）", a.kind(), a.arg(), where_(g));
    g.step(a);
}

const PASS: Action = Action::PASS;

fn hand(c: CardId) -> Action {
    Action::with_card(A_HAND, c)
}

/// 手札のカードをプレイして、コストを先頭の合法手（ピッチ）で払う。
#[track_caller]
fn play(g: &mut Game, c: CardId) {
    act(g, hand(c));
    while g.phase == PH_P {
        let a = legal(g)[0];
        g.step(a);
    }
}

/// 指定のフェイズ・プレイヤーに来るまでパス（無ければ先頭の手）を続ける。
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
        g.step(if l.contains(&PASS) { PASS } else { l[0] });
    }
    panic!("{} p{} に届かない（{}）", phase_name(phase), player + 1, where_(g));
}

fn slot(g: &Game, p: usize, card: CardId) -> u8 {
    g.p[p].chr_slot(card).expect("装備が無い") as u8
}

/// 装備でブロックする（B で A_EQUIP、続けてパスでブロックを確定）。
#[track_caller]
fn block_equip(g: &mut Game, p: usize, card: CardId) {
    pass_until(g, PH_B, p as u8);
    let s = slot(g, p, card);
    act(g, Action::new(A_EQUIP, s));
    act(g, PASS);
}

/// PASS 以外のただ 1 つの合法手を選ぶ。
#[track_caller]
fn only_choice(g: &mut Game) {
    let l: Vec<Action> = legal(g).into_iter().filter(|&a| a != PASS).collect();
    assert_eq!(l.len(), 1, "選択肢が 1 つでない（{}）", where_(g));
    g.step(l[0]);
}

const GRAVY_EQ: [CardId; 4] = [DEAD_THREADS, GOLD_BAITED_HOOK, MAGE_MASTER_BOOTS, COMPASS_OF_SUNKEN_DEPTHS];

// ======================= Hooves of the Shadowbeast =======================

/// 6 以上のパワーのカードを追放したら、Hooves を破壊して AP を得てよい（CardSetters.php:148-151 → CardLogic.php:2372-2375,
/// 1932-1941。記録 /tmp/k3/b3/g36000 #69-70）。Endless Maw の追加コスト（墓地から 3 枚追放）で確かめる。
#[test]
fn hooves_destroy_for_action_point() {
    for yes in [true, false] {
        let mut l = levia(&[BONESEER_SKULLCAP, HOOVES_OF_THE_SHADOWBEAST], &[ENDLESS_MAW_RED, WRECKER_ROMP_BLUE], &fill(WRECKER_ROMP_BLUE));
        l.grave = vec![DREAD_SCREAMER_RED; 3];
        let mut g = game(gravy(&GRAVY_EQ, &[], &fill(MURDEROUS_RABBLE_BLUE)), l, 1);
        assert_eq!((g.phase, g.current, g.ap), (PH_M, 1, 1));
        play(&mut g, ENDLESS_MAW_RED);
        // 誘発の層の前に Gravy（Compass を起動できる）にも優先権が回る
        pass_until(&mut g, PH_YESNO, 1);
        assert_eq!((g.phase, g.current), (PH_YESNO, 1), "{}", where_(&g));
        assert_eq!(g.p[1].banish.len(), 3);
        act(&mut g, Action::new(if yes { A_YES } else { A_NO }, 0));
        if yes {
            // 破壊した装備は chr から取り除かれて墓地へ（flow.rs destroy_character）
            assert!(g.p[1].chr_slot(HOOVES_OF_THE_SHADOWBEAST).is_none(), "破壊される");
            assert!(g.p[1].grave.as_slice().contains(&HOOVES_OF_THE_SHADOWBEAST));
            assert_eq!(g.ap, 1, "攻撃で 1 使い、Hooves で 1 得る");
        } else {
            let s = slot(&g, 1, HOOVES_OF_THE_SHADOWBEAST) as usize;
            assert_eq!(g.p[1].chr[s].status, 2);
            assert_eq!(g.ap, 0);
        }
    }
}

/// 手番でないプレイヤーの追放では誘発しない（CardSetters.php:148 は $mainPlayer だけ）。
#[test]
fn hooves_only_on_own_turn() {
    let mut g = game(gravy(&GRAVY_EQ, &[], &fill(MURDEROUS_RABBLE_BLUE)), levia(&[HOOVES_OF_THE_SHADOWBEAST], &[], &fill(WRECKER_ROMP_BLUE)), 0);
    let n = g.layers().len();
    g.banish_card(DREAD_SCREAMER_RED, 1, F_HAND, BM_NONE, 1, 6);
    assert_eq!(g.layers().len(), n);
}

// ======================= Boneseer Skullcap =======================

/// ブロックしたらデッキの上を公開し、パワーが 6 未満なら下へ（IARCards.php:5202-5212）。
#[test]
fn boneseer_skullcap_sinks_small_card() {
    for (top, moved) in [(BATTLE_CLEARING_BELLOW_BLUE, true), (DREAD_SCREAMER_BLUE, true), (DREAD_SCREAMER_RED, false)] {
        let mut deck = vec![top];
        deck.extend(fill(WRECKER_ROMP_BLUE));
        let mut g = game(gravy(&GRAVY_EQ, &[JITTERY_BONES_RED], &fill(MURDEROUS_RABBLE_BLUE)), levia(&[BONESEER_SKULLCAP], &[], &deck), 0);
        play(&mut g, JITTERY_BONES_RED);
        block_equip(&mut g, 1, BONESEER_SKULLCAP);
        pass_until(&mut g, PH_A, 0);
        let d = g.p[1].deck.as_slice();
        assert_eq!(d.len(), 21);
        if moved {
            assert_eq!((d[0], d[20]), (WRECKER_ROMP_BLUE, top));
            assert_eq!(g.p[1].kn.bot_pub, 1, "下に置いたカードは全員が知っている");
        } else {
            assert_eq!(d[0], top);
            assert_eq!(g.p[1].kn.top_pub, 1, "公開した上のカードは全員が知っている");
        }
    }
}

// ======================= Scowling Flesh Bag（威圧） =======================

/// ブロックしたら攻撃側のヒーローを威圧する: 手札 1 枚を裏向きで追放し、終了フェイズに手札へ戻す
/// （CombatChain.php:1067-1074、CardLogic.php:3060-3064、GameLogic.php:3269-3282、NetworkingLibraries.php:2378-2390、
/// WTRCards.php:3462-3469）。自動対象の設定が入なので対象は聞かれない（記録 /tmp/k3/r2/g32001 #7）。
#[test]
fn scowling_flesh_bag_intimidates_attacker() {
    let mut g = game(
        gravy(&GRAVY_EQ, &[JITTERY_BONES_RED, SALTWATER_SWELL_BLUE], &fill(MURDEROUS_RABBLE_BLUE)),
        levia(&[SCOWLING_FLESH_BAG], &[], &fill(WRECKER_ROMP_BLUE)),
        0,
    );
    play(&mut g, JITTERY_BONES_RED);
    block_equip(&mut g, 1, SCOWLING_FLESH_BAG);
    pass_until(&mut g, PH_A, 0);
    assert!(g.p[0].hand.is_empty(), "手札の 1 枚が追放される");
    assert_eq!(g.p[0].banish.len(), 1);
    assert_eq!(g.p[0].banish.c[0], SALTWATER_SWELL_BLUE);
    assert!(g.p[0].banish.is_down(0), "裏向き");
    assert_eq!(g.p[0].ban_int, 1);
    // 相手（Levia）の観測には威圧で追放したカードが出ない
    let mut at = 0;
    let mut seg = None;
    for (name, len, _) in gravy_engine::obs::obs_layout() {
        if name == "op.cards.banish" {
            seg = Some((at, len));
        }
        at += len;
    }
    let (start, len) = seg.expect("op.cards.banish");
    let o = pobs(&g, 1);
    assert!(o[start..start + len].iter().all(|&x| x == 0));
    // 終了フェイズに戻る
    for _ in 0..200 {
        if g.main == 1 || g.is_over() {
            break;
        }
        let l = legal(&g);
        g.step(if l.contains(&PASS) { PASS } else { l[0] });
    }
    assert_eq!(g.main, 1);
    assert!(g.p[0].banish.is_empty());
    assert_eq!(g.p[0].ban_int, 0);
    assert!(g.p[0].hand.find(SALTWATER_SWELL_BLUE).is_some());
    assert!(g.kn_check().is_ok());
}

/// 手札が無ければ威圧は何もしない（GameLogic.php:3271）。
#[test]
fn intimidate_with_empty_hand() {
    let mut g = game(gravy(&GRAVY_EQ, &[JITTERY_BONES_RED], &fill(MURDEROUS_RABBLE_BLUE)), levia(&[SCOWLING_FLESH_BAG], &[], &fill(WRECKER_ROMP_BLUE)), 0);
    play(&mut g, JITTERY_BONES_RED);
    block_equip(&mut g, 1, SCOWLING_FLESH_BAG);
    pass_until(&mut g, PH_A, 0);
    assert!(g.p[0].banish.is_empty());
}

// ======================= Vigorous Smashup・Vigor =======================

/// ブロックしたら clash: 勝者は Vigor を得る。その後、自分の公開したカードを下に送ってよい（SUPCards.php:3168-3195、
/// Keywords.php:93-197）。Vigor は持ち主のターンの始めに壊れて {r} を 1 得る（AuraAbilities.php:795-800）。
#[test]
fn vigorous_smashup_clash_and_vigor() {
    let mut deck = vec![DREAD_SCREAMER_RED];
    deck.extend(fill(WRECKER_ROMP_BLUE));
    let mut g = game(
        gravy(&GRAVY_EQ, &[JITTERY_BONES_RED], &fill(MURDEROUS_RABBLE_BLUE)),
        levia(&[BONESEER_SKULLCAP], &[VIGOROUS_SMASHUP_YELLOW], &deck),
        0,
    );
    play(&mut g, JITTERY_BONES_RED);
    pass_until(&mut g, PH_B, 1);
    act(&mut g, hand(VIGOROUS_SMASHUP_YELLOW));
    act(&mut g, PASS);
    pass_until(&mut g, PH_YESNO, 1); // 誘発の層の前に Gravy（Compass）にも優先権が回る
    // 6（Dread Screamer）対 0（Murderous Rabble）: Levia の勝ち
    assert_eq!((g.phase, g.current), (PH_YESNO, 1), "{}", where_(&g));
    assert_eq!(g.p[1].auras.as_slice(), &[VIGOR]);
    assert!(g.p[0].auras.is_empty());
    assert_eq!((g.p[0].kn.top_pub, g.p[1].kn.top_pub), (1, 1), "両者の上が公開される");
    act(&mut g, Action::new(A_YES, 0));
    assert_eq!(g.p[1].deck.c[g.p[1].deck.len() - 1], DREAD_SCREAMER_RED);
    assert_eq!(g.p[1].deck.c[0], WRECKER_ROMP_BLUE);
    // Levia のターンの始め
    for _ in 0..200 {
        if (g.main == 1 && g.phase == PH_M) || g.is_over() {
            break;
        }
        let l = legal(&g);
        g.step(if l.contains(&PASS) { PASS } else { l[0] });
    }
    assert_eq!((g.main, g.phase), (1, PH_M));
    assert!(g.p[1].auras.is_empty(), "Vigor は壊れる");
    assert_eq!(g.p[1].res, 1);
}

/// 同じパワーなら勝者なし（Keywords.php:139-147）。No ならカードは上に残る。
#[test]
fn vigorous_smashup_clash_tie() {
    let mut g = game(
        gravy(&GRAVY_EQ, &[JITTERY_BONES_RED], &fill(SWIFTWATER_SLOOP_RED)),
        levia(&[BONESEER_SKULLCAP], &[VIGOROUS_SMASHUP_YELLOW], &fill(WRECKER_ROMP_BLUE)),
        0,
    );
    play(&mut g, JITTERY_BONES_RED);
    pass_until(&mut g, PH_B, 1);
    act(&mut g, hand(VIGOROUS_SMASHUP_YELLOW));
    act(&mut g, PASS);
    pass_until(&mut g, PH_YESNO, 1); // 誘発の層の前に Gravy（Compass）にも優先権が回る
    assert_eq!((g.phase, g.current), (PH_YESNO, 1), "{}", where_(&g));
    assert!(g.p[0].auras.is_empty() && g.p[1].auras.is_empty());
    act(&mut g, Action::new(A_NO, 0));
    assert_eq!(g.p[1].deck.len(), 20);
}

// ======================= Battle Clearing Bellow =======================

/// 次の「元のパワーが 6 以上」の攻撃に +6（IARCards.php:2272-2291）。6 未満の攻撃には付かず、効果は残る。
#[test]
fn battle_clearing_bellow_plus_six() {
    let mut l = levia(
        &[BONESEER_SKULLCAP],
        // play は先頭の合法手でピッチするので、Dread Screamer を最後に置く
        &[BATTLE_CLEARING_BELLOW_BLUE, WRECKER_ROMP_BLUE, WRECKER_ROMP_BLUE, WRECKER_ROMP_BLUE, DREAD_SCREAMER_BLUE],
        &fill(WRECKER_ROMP_BLUE),
    );
    // Dread Screamer は墓地の表向きが 3 枚以上で出せる（追加コストで 3 枚追放。パワー 0 のカードなら 6 以上の追放にならない）
    l.grave = vec![ROCKYARD_RODEO_BLUE; 3];
    let mut g = game(gravy(&GRAVY_EQ, &[], &fill(MURDEROUS_RABBLE_BLUE)), l, 1);
    play(&mut g, BATTLE_CLEARING_BELLOW_BLUE);
    pass_until(&mut g, PH_M, 1);
    assert!(g.has_effect(E_BCB, 1));
    assert_eq!(g.ap, 1, "go again");
    // 元のパワー 4 の攻撃には付かない
    play(&mut g, DREAD_SCREAMER_BLUE);
    pass_until(&mut g, PH_B, 0);
    assert_eq!(cards::attack_power(&g), 4);
    assert!(g.has_effect(E_BCB, 1));
}

#[test]
fn battle_clearing_bellow_on_six_power_attack() {
    let mut g = game(
        gravy(&GRAVY_EQ, &[], &fill(MURDEROUS_RABBLE_BLUE)),
        levia(
            &[BONESEER_SKULLCAP],
            &[BATTLE_CLEARING_BELLOW_BLUE, WRECKER_ROMP_BLUE, WRECKER_ROMP_BLUE, WRECKER_ROMP_BLUE, WRECKER_ROMP_BLUE],
            &fill(WRECKER_ROMP_BLUE),
        ),
        1,
    );
    play(&mut g, BATTLE_CLEARING_BELLOW_BLUE);
    pass_until(&mut g, PH_M, 1);
    play(&mut g, WRECKER_ROMP_BLUE);
    pass_until(&mut g, PH_B, 0);
    assert_eq!(cards::attack_power(&g), 12);
    let life = g.p[0].life;
    act(&mut g, PASS);
    for _ in 0..50 {
        if g.n_chain == 0 || g.is_over() {
            break;
        }
        let l = legal(&g);
        g.step(if l.contains(&PASS) { PASS } else { l[0] });
    }
    assert_eq!(g.p[0].life, life - 12);
    assert!(!g.has_effect(E_BCB, 1), "リンクの終わりに消える");
}

// ======================= Circlet of Eternal End =======================

/// ブロックしたら相手の追放のカードを 1 枚裏向きにしてよい（IARCards.php:1518-1540）。
#[test]
fn circlet_turns_banished_card_face_down() {
    let mut l = levia(&[BONESEER_SKULLCAP], &[WRECKER_ROMP_BLUE, WRECKER_ROMP_BLUE, WRECKER_ROMP_BLUE], &fill(WRECKER_ROMP_BLUE));
    l.banish = vec![(DREAD_SCREAMER_RED, false)];
    let mut eq = vec![CIRCLET_OF_ETERNAL_END];
    eq.extend(GRAVY_EQ);
    let mut g = game(gravy(&eq, &[], &fill(MURDEROUS_RABBLE_BLUE)), l, 1);
    assert_eq!(g.blood_debt_count(1), 1);
    play(&mut g, WRECKER_ROMP_BLUE);
    block_equip(&mut g, 0, CIRCLET_OF_ETERNAL_END);
    pass_until(&mut g, PH_MAYCHOOSEMZ, 0);
    only_choice(&mut g);
    assert!(g.p[1].banish.is_down(0));
    assert_eq!(g.blood_debt_count(1), 0, "裏向きは Blood Debt に数えない");
}

/// 選択肢は相手の追放の表向きのカードだけ（MultiZoneIndices "THEIRBANISH" は裏向きを飛ばす: Search.php:215。
/// 統合の記録 /tmp/integ/rec/levia_all_a_vs_gravy_k3_mountain/g80507 #100）。表向きが無ければ聞かれない。
#[test]
fn circlet_skips_face_down_banish() {
    for face_up in [true, false] {
        let mut l = levia(&[BONESEER_SKULLCAP], &[WRECKER_ROMP_BLUE, WRECKER_ROMP_BLUE, WRECKER_ROMP_BLUE], &fill(WRECKER_ROMP_BLUE));
        l.banish = vec![(DREAD_SCREAMER_RED, true), (ENDLESS_MAW_RED, !face_up)];
        let mut eq = vec![CIRCLET_OF_ETERNAL_END];
        eq.extend(GRAVY_EQ);
        let mut g = game(gravy(&eq, &[], &fill(MURDEROUS_RABBLE_BLUE)), l, 1);
        play(&mut g, WRECKER_ROMP_BLUE);
        block_equip(&mut g, 0, CIRCLET_OF_ETERNAL_END);
        if face_up {
            pass_until(&mut g, PH_MAYCHOOSEMZ, 0);
            assert_eq!(g.n_opts, 1, "{}", where_(&g));
            assert_eq!(g.opts[0].idx(), 1, "表向きの Endless Maw だけ");
            only_choice(&mut g);
            assert!(g.p[1].banish.is_down(1));
        } else {
            for _ in 0..50 {
                assert_ne!(g.phase, PH_MAYCHOOSEMZ, "表向きが無ければ聞かれない（{}）", where_(&g));
                if g.n_chain == 0 || g.is_over() {
                    break;
                }
                let l = legal(&g);
                g.step(if l.contains(&PASS) { PASS } else { l[0] });
            }
        }
    }
}

// ======================= Quickdodge Flexors =======================

/// 防御リアクションの窓で {r} を払って起動するとチェインに乗り、防御値 2。ターンの終わりに破壊（HNTShared.php:28,53,653-688、
/// CardLogic.php:4614、NetworkingLibraries.php:2510-2526）。
#[test]
fn quickdodge_flexors_defends_for_two() {
    let mut eq = GRAVY_EQ.to_vec();
    eq[2] = QUICKDODGE_FLEXORS;
    let mut g = game(
        gravy(&eq, &[MURDEROUS_RABBLE_BLUE], &fill(MURDEROUS_RABBLE_BLUE)),
        levia(&[BONESEER_SKULLCAP], &[WRECKER_ROMP_BLUE, WRECKER_ROMP_BLUE, WRECKER_ROMP_BLUE], &fill(WRECKER_ROMP_BLUE)),
        1,
    );
    let s = slot(&g, 0, QUICKDODGE_FLEXORS);
    // 攻撃が無いときは起動できない
    assert!(!legal(&g).contains(&Action::new(A_EQUIP, s)));
    play(&mut g, WRECKER_ROMP_BLUE);
    pass_until(&mut g, PH_B, 0);
    act(&mut g, PASS);
    pass_until(&mut g, PH_D, 0);
    let life = g.p[0].life;
    act(&mut g, Action::new(A_EQUIP, s));
    while g.phase == PH_P {
        let a = legal(&g)[0];
        g.step(a);
    }
    pass_until(&mut g, PH_D, 0);
    assert!(g.has_effect(E_FLEX, 0));
    assert_ne!(g.p[0].k3_flags & PF_FLEX_DESTROY, 0);
    for _ in 0..200 {
        if g.main == 0 || g.is_over() {
            break;
        }
        let l = legal(&g);
        g.step(if l.contains(&PASS) { PASS } else { l[0] });
    }
    assert_eq!(g.p[0].life, life - 4, "6 - 2");
    // 破壊した装備は chr から取り除かれて墓地へ（flow.rs destroy_character）
    assert!(g.p[0].chr_slot(QUICKDODGE_FLEXORS).is_none(), "ターンの終わりに破壊");
    assert!(g.p[0].grave.as_slice().contains(&QUICKDODGE_FLEXORS));
    assert!(!g.has_effect(E_FLEX, 0));
}

// ======================= Exorcism =======================

/// 次の攻撃に +3、ヒーローに当たったら相手の追放の表向きのカードを全部裏向きに（IARCards.php:4815-4844）。
#[test]
fn exorcism_buff_and_hit() {
    let mut l = levia(&[BONESEER_SKULLCAP], &[], &fill(WRECKER_ROMP_BLUE));
    l.banish = vec![(DREAD_SCREAMER_RED, false), (ENDLESS_MAW_RED, false)];
    // play は先頭の合法手でピッチするので、Rabble（青）を Jittery Bones より前に置く
    let mut g = game(gravy(&GRAVY_EQ, &[EXORCISM_RED, MURDEROUS_RABBLE_BLUE, JITTERY_BONES_RED], &fill(MURDEROUS_RABBLE_BLUE)), l, 0);
    play(&mut g, EXORCISM_RED);
    pass_until(&mut g, PH_M, 0);
    assert!(g.has_effect(E_EXOR, 0));
    play(&mut g, JITTERY_BONES_RED);
    pass_until(&mut g, PH_B, 1);
    assert_eq!(cards::attack_power(&g), 7, "4 + 3");
    assert!(!g.has_effect(E_EXOR, 0), "攻撃のバフになり、効果の一覧からは外れる");
    let life = g.p[1].life;
    for _ in 0..50 {
        if g.n_chain == 0 || g.is_over() {
            break;
        }
        let l = legal(&g);
        g.step(if l.contains(&PASS) { PASS } else { l[0] });
    }
    assert_eq!(g.p[1].life, life - 7);
    assert!(g.p[1].banish.iter_down().all(|(_, d)| d));
    assert_eq!(g.blood_debt_count(1), 0);
}

// ======================= Base of the Mountain =======================

/// ブロックしたら手札のアクションカードを追放して防御に足せる。防御値は防御中のアクションカードの枚数
/// （CombatChain.php:1053-1060、CardLogic.php:4010-4027、DecisionQueueEffects.php:1252-1273、CardDictionary.php:897-905）。
#[test]
fn base_of_the_mountain_adds_defenders() {
    let mut eq = GRAVY_EQ.to_vec();
    eq[2] = BASE_OF_THE_MOUNTAIN;
    let mut g = game(
        gravy(&eq, &[MURDEROUS_RABBLE_BLUE, AVAST_YE_BLUE, SUNKEN_TREASURE_BLUE], &fill(MURDEROUS_RABBLE_BLUE)),
        levia(&[BONESEER_SKULLCAP], &[ENDLESS_MAW_RED, WRECKER_ROMP_BLUE, WRECKER_ROMP_BLUE], &fill(WRECKER_ROMP_BLUE)),
        1,
    );
    play(&mut g, WRECKER_ROMP_BLUE);
    block_equip(&mut g, 0, BASE_OF_THE_MOUNTAIN);
    // アクションカード 2 枚（AA が先）。Block のカードは選べない
    pass_until(&mut g, PH_MAYCHOOSEMZ, 0);
    assert_eq!(legal(&g).len(), 3, "{}", where_(&g));
    let a = legal(&g).into_iter().find(|&a| a != PASS).unwrap();
    g.step(a);
    pass_until(&mut g, PH_MAYCHOOSEMZ, 0);
    only_choice(&mut g);
    pass_until(&mut g, PH_A, 1);
    assert_eq!(g.p[0].hand.as_slice(), &[SUNKEN_TREASURE_BLUE]);
    assert!(g.p[0].banish.is_empty(), "追放から防御へ移る");
    let d: Vec<CardId> = g.chain[1..g.n_chain as usize].iter().map(|c| c.card).collect();
    assert_eq!(d.len(), 3);
    assert!(d.contains(&MURDEROUS_RABBLE_BLUE) && d.contains(&AVAST_YE_BLUE));
    let botm = g.chain[1..g.n_chain as usize].iter().find(|c| c.card == BASE_OF_THE_MOUNTAIN).copied().unwrap();
    assert_eq!(cards::block_value(&g, botm), 2);
    let life = g.p[0].life;
    for _ in 0..50 {
        if g.n_chain == 0 || g.is_over() {
            break;
        }
        let l = legal(&g);
        g.step(if l.contains(&PASS) { PASS } else { l[0] });
    }
    assert_eq!(g.p[0].life, life, "6 に対して 2 + 3 + 3");
}

// ======================= Violent Gusto =======================

/// 攻撃時に相手のオーラ 1 つを手札に戻してよい（トークンは消える）。当たったら同じ名前の相手のオーラを全部戻す
/// （IARCards.php:5003-5055、Classes/Auras.php:183-191）。
#[test]
fn violent_gusto_bounces_auras() {
    let mut g = game(
        gravy(&GRAVY_EQ, &[VIOLENT_GUSTO_RED, MURDEROUS_RABBLE_BLUE], &fill(MURDEROUS_RABBLE_BLUE)),
        levia(&[BONESEER_SKULLCAP], &[], &fill(WRECKER_ROMP_BLUE)),
        0,
    );
    g.p[1].auras.push(VIGOR);
    g.p[1].auras.push(VIGOR);
    play(&mut g, VIOLENT_GUSTO_RED);
    pass_until(&mut g, PH_MAYCHOOSEMZ, 0);
    let a = legal(&g).into_iter().find(|&a| a != PASS).unwrap();
    g.step(a);
    assert_eq!(g.p[1].auras.len(), 1);
    assert!(g.p[1].hand.is_empty(), "トークンは手札に入らない");
    assert_eq!(g.cc_k3_name, VIGOR);
    let life = g.p[1].life;
    for _ in 0..50 {
        if g.n_chain == 0 || g.is_over() {
            break;
        }
        let l = legal(&g);
        g.step(if l.contains(&PASS) { PASS } else { l[0] });
    }
    assert_eq!(g.p[1].life, life - 6);
    assert!(g.p[1].auras.is_empty(), "当たったら同じ名前のオーラを全部戻す");
}

/// オーラを選ばなければ、当たっても何も戻さない。相手にオーラが無ければ聞かれない。
#[test]
fn violent_gusto_decline() {
    let mut g = game(
        gravy(&GRAVY_EQ, &[VIOLENT_GUSTO_RED, MURDEROUS_RABBLE_BLUE], &fill(MURDEROUS_RABBLE_BLUE)),
        levia(&[BONESEER_SKULLCAP], &[], &fill(WRECKER_ROMP_BLUE)),
        0,
    );
    g.p[1].auras.push(VIGOR);
    play(&mut g, VIOLENT_GUSTO_RED);
    pass_until(&mut g, PH_MAYCHOOSEMZ, 0);
    act(&mut g, PASS);
    for _ in 0..50 {
        if g.n_chain == 0 || g.is_over() {
            break;
        }
        let l = legal(&g);
        g.step(if l.contains(&PASS) { PASS } else { l[0] });
    }
    assert_eq!(g.p[1].auras.as_slice(), &[VIGOR]);
}
