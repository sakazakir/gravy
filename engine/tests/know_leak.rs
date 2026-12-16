//! 既知情報（know.rs）が隠れたカードの種類で変わらないことのテスト（v1.1 レビュー k2 重大・integ 重大1）。
//!
//! 見る人 v から見て区別のつかない 2 つの世界（相手の隠れたカードだけが違う）を同じ行動で進め、公開された結果が同じである間は
//! v の方策の観測が 1 バイトも違わないことを確かめる。
//!
//! tests/obs.rs の「隠れ情報を並べ直しても観測が変わらない」は、その時点の状態だけを見る。know.rs が「知っている」とした所は
//! 並べ直せないので、知りすぎの誤り（隠れたカードの種類が既知情報に写る）は原理的に見つからない。こちらは遷移を見る:
//! 非公開の出来事（OPT、ドロー、手札を底へ…）の前に 2 つの世界を作り、出来事の後の既知情報が同じかを比べる。
//!
//! - 決まった局面のテスト: Eye of Ophidia の OPT（直す前は、見たカードが相手の `op.known.deck`・`op.known.hidden` から消えた）。
//! - 無作為の対局のテスト: 人間のミラー用リスト（Eye of Ophidia・Crown of Providence・Sink Below 入り）で進めた対局の途中から、
//!   2 つの世界を同じ手で進める。

use gravy_engine::cards_gen::*;
use gravy_engine::config::SideConfig;
use gravy_engine::game::*;
use gravy_engine::obs::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};

// ======================= 共通 =======================

fn pobs(g: &Game, v: u8) -> Vec<u8> {
    let mut o = vec![0u8; OBS_DIM];
    write_policy_obs(g, v, &mut o);
    o
}

/// 観測の区間（名前、開始、長さ）。
fn segs() -> Vec<(String, usize, usize)> {
    let mut at = 0;
    obs_layout()
        .into_iter()
        .map(|(name, len, _)| {
            let r = (name, at, len);
            at += len;
            r
        })
        .collect()
}

/// 既知情報の区間か（know.rs から作る区間すべて）。
fn is_known_seg(name: &str) -> bool {
    name.starts_with("me.kn.") || name.starts_with("op.kn.") || name.starts_with("me.known") || name.starts_with("op.known")
}

/// 違う区間の名前と中身（known: 既知情報の区間だけ / そうでない区間だけ）。
fn diff(a: &[u8], b: &[u8], sg: &[(String, usize, usize)], known: bool) -> Vec<String> {
    let mut out = Vec::new();
    for (name, at, len) in sg {
        if is_known_seg(name) == known && a[*at..*at + *len] != b[*at..*at + *len] {
            let nz = |x: &[u8]| x.iter().enumerate().filter(|(_, &v)| v != 0).map(|(i, &v)| (i, v)).collect::<Vec<_>>();
            out.push(format!("{name}: {:?} / {:?}", nz(&a[*at..*at + *len]), nz(&b[*at..*at + *len])));
        }
    }
    out
}

fn legal(g: &Game) -> Vec<Action> {
    let mut l = ActionList::default();
    g.legal(&mut l);
    l.as_slice().to_vec()
}

// ======================= 決まった局面: Eye of Ophidia の OPT =======================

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

/// p1 が先手で M にいて、手札は Saltwater Swell と Eye of Ophidia（Swell を出すと Eye が強制ピッチされ、OPT が先に解決する）。
fn opt_setup(d1: &[CardId]) -> Game {
    let mut d = d1.to_vec();
    while d.len() < 20 {
        d.push(MURDEROUS_RABBLE_BLUE);
    }
    let d2 = vec![MURDEROUS_RABBLE_BLUE; 20];
    let c = Config { p: [side(&[SALTWATER_SWELL_RED, EYE_OF_OPHIDIA_BLUE], &d), side(&[], &d2)], first: 0, turn: 1 };
    Game::new(&c, 7)
}

/// 2 つの世界を同じ手で OPT の解決まで進め、相手（席 1）の観測が毎手同じことを確かめる。opt_arg: OPT の行動（並び×3＋上の枚数）。
#[track_caller]
fn run_opt_twins(mut a: Game, mut b: Game, opt_arg: u8) -> (Game, Game) {
    let sg = segs();
    assert!(a.kn_check().is_ok() && b.kn_check().is_ok(), "{:?} {:?}", a.kn_check(), b.kn_check());
    assert_eq!(pobs(&a, 1), pobs(&b, 1), "始めから相手の観測が違う（局面の作り方の誤り）");
    let before = (pobs(&a, 1), pobs(&b, 1));
    let mut seen_opt = false;
    for _ in 0..40 {
        if a.phase == PH_OPT && a.current == 0 {
            assert!(b.phase == PH_OPT && b.current == 0);
            assert_eq!(legal(&a), legal(&b), "OPT の合法手（どちらの世界も違う 2 枚を見ている）");
            // 見ている間も、相手の観測は世界によらない
            assert_eq!(pobs(&a, 1), pobs(&b, 1), "OPT で見ている間: {:?}", diff(&pobs(&a, 1), &pobs(&b, 1), &sg, true));
            assert!(a.kn_check().is_ok() && b.kn_check().is_ok(), "{:?} {:?}", a.kn_check(), b.kn_check());
            let act = Action::new(A_OPT, opt_arg);
            a.step(act);
            b.step(act);
            seen_opt = true;
        } else if seen_opt {
            break;
        } else {
            let (la, lb) = (legal(&a), legal(&b));
            assert_eq!(la, lb);
            let act = if a.phase == PH_M && a.current == 0 { Action::with_card(A_HAND, SALTWATER_SWELL_RED) } else if la.contains(&Action::PASS) { Action::PASS } else { la[0] };
            a.step(act);
            b.step(act);
        }
        let (oa, ob) = (pobs(&a, 1), pobs(&b, 1));
        assert_eq!(oa, ob, "相手の観測が世界で違う（隠れたカードが漏れた）: {:?} {:?}", diff(&oa, &ob, &sg, true), diff(&oa, &ob, &sg, false));
        assert!(a.kn_check().is_ok() && b.kn_check().is_ok(), "{:?} {:?}", a.kn_check(), b.kn_check());
    }
    assert!(seen_opt, "OPT に届かなかった");
    // OPT の前後で、相手が知っている「デッキにある」「どこかにある」のカードは変わらない
    let (oa, ob) = (pobs(&a, 1), pobs(&b, 1));
    for (name, at, len) in &sg {
        if name == "op.known.deck" || name == "op.known.hidden" || name == "op.known.hand" {
            assert_eq!(before.0[*at..*at + *len], oa[*at..*at + *len], "{name} が OPT で変わった（世界 A）");
            assert_eq!(before.1[*at..*at + *len], ob[*at..*at + *len], "{name} が OPT で変わった（世界 B）");
        }
    }
    (a, b)
}

const X: CardId = CHART_THE_HIGH_SEAS_BLUE;
const Y: CardId = PORTSIDE_EXCHANGE_BLUE;
const Z: CardId = AVAST_YE_BLUE;

/// 「デッキのどこかにある」と知られているカード（kdeck）と同じ種類を OPT で見ても、相手の既知は減らない。
/// 世界 A は上 2 枚が X・Y、世界 B は Z・Y（X は 3 枚目）。相手は X がデッキにあることだけを知っている。
#[test]
fn opt_does_not_leak_seen_card_in_kdeck() {
    for arg in [0u8, 1, 2, 3, 4, 5] {
        let mut a = opt_setup(&[X, Y, Z]);
        let mut b = opt_setup(&[Z, Y, X]);
        a.p[0].kn.kdeck.push(X);
        b.p[0].kn.kdeck.push(X);
        let (a, b) = run_opt_twins(a, b, arg);
        assert_eq!(a.p[0].kn.kdeck.as_slice(), &[X], "並び {arg}");
        assert_eq!(b.p[0].kn.kdeck.as_slice(), &[X], "並び {arg}");
    }
}

/// 「手札・アーセナル・デッキのどこかにある」（khid）でも同じ。
#[test]
fn opt_does_not_leak_seen_card_in_khid() {
    for arg in [1u8, 3, 4] {
        let mut a = opt_setup(&[X, Y, Z]);
        let mut b = opt_setup(&[Z, Y, X]);
        a.p[0].kn.khid.push(X);
        b.p[0].kn.khid.push(X);
        let (a, b) = run_opt_twins(a, b, arg);
        assert_eq!(a.p[0].kn.khid.as_slice(), &[X]);
        assert_eq!(b.p[0].kn.khid.as_slice(), &[X]);
    }
}

/// 全員が知っている上のカード（Saltwater Swell の公開で残ったもの等）を OPT で見たら、相手は「デッキのどこかにある」ことを
/// 知ったままになる（戻る位置は分からない）。一緒に見た隠れたカード（世界 A は Y、B は Z）は漏れない。
#[test]
fn opt_keeps_public_top_card_as_known_in_deck() {
    for arg in [0u8, 1, 2, 3, 4, 5] {
        let mut a = opt_setup(&[X, Y, Z]);
        let mut b = opt_setup(&[X, Z, Y]);
        for g in [&mut a, &mut b] {
            g.p[0].kn.top_pub = 1;
            g.p[0].kn.top_own = 1;
            g.p[0].kn.ktop[0] = X;
        }
        let sg = segs();
        let (at, len) = sg.iter().find(|s| s.0 == "op.known.deck").map(|s| (s.1, s.2)).unwrap();
        let before = pobs(&a, 1)[at..at + len].to_vec();
        assert_eq!(before.iter().map(|&x| x as u32).sum::<u32>(), 1, "相手は上の X だけを知っている");
        let (a, b) = run_opt_twins(a, b, arg);
        for g in [&a, &b] {
            assert_eq!(g.p[0].kn.top_pub, 0, "並び {arg}: 見た後の上の位置は相手に分からない");
            assert_eq!(g.p[0].kn.kdeck.as_slice(), &[X], "並び {arg}: X はデッキのどこかにあると知られたまま");
        }
    }
}

/// 下の既知の区間（ピッチを戻したカード）は、OPT で下に置いたら「デッキのどこかにある」へ移る（枚数は減らさない）。上だけなら残る。
#[test]
fn opt_bottom_demotes_public_bottom_region() {
    for (arg, to_bottom) in [(2u8, false), (1, true), (0, true)] {
        let mut a = opt_setup(&[X, Y, Z]);
        let mut b = opt_setup(&[Z, Y, X]);
        for g in [&mut a, &mut b] {
            g.p[0].kn.bot_pub = 3; // 下 3 枚（Murderous Rabble）を全員が知っている
        }
        let (a, b) = run_opt_twins(a, b, arg);
        for g in [&a, &b] {
            if to_bottom {
                assert_eq!(g.p[0].kn.bot_pub, 0);
                assert_eq!(g.p[0].kn.kdeck.as_slice(), &[MURDEROUS_RABBLE_BLUE; 3]);
            } else {
                assert_eq!(g.p[0].kn.bot_pub, 3);
                assert!(g.p[0].kn.kdeck.is_empty());
            }
        }
    }
}

// ======================= 無作為の対局: 2 つの世界を同じ手で進める =======================

const DECK_DIR: &str = "../data/decks/mirror_1207";

/// ミラー用の人間のリストのうち、非公開の出来事が多いもの（Eye of Ophidia 入り。多くは Crown of Providence・Compass も持つ）。
fn deck_jsons() -> Vec<String> {
    let mut names: Vec<_> = std::fs::read_dir(DECK_DIR).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().map(|x| x == "json").unwrap_or(false)).collect();
    names.sort();
    let all: Vec<String> = names.iter().map(|p| std::fs::read_to_string(p).unwrap()).collect();
    let eye: Vec<String> = all.iter().filter(|s| s.contains("eye_of_ophidia")).cloned().collect();
    assert!(eye.len() >= 10, "Eye of Ophidia 入りのリスト {}", eye.len());
    eye
}

fn new_game(decks: &[String], s: u64) -> Game {
    let mut rng = Rng::new(s ^ 0xD3C5);
    let ca = Config::from_deck_json(&decks[rng.below(decks.len())], s * 2 + 1).unwrap();
    let cb = Config::from_deck_json(&decks[rng.below(decks.len())], s * 2 + 2).unwrap();
    let c = Config { p: [ca.p[0].clone(), cb.p[1].clone()], first: ca.first, turn: 0 };
    Game::new(&c, s)
}

/// 相手（1 − v）のデッキの、全員が知っている上・下を除く位置だけを並べ直す（手札は同じ。デッキの中身も同じ）。
fn twin_deck(g: &Game, v: u8, rng: &mut Rng) -> Game {
    let mut h = *g;
    let p = &mut h.p[(1 - v) as usize];
    let len = p.deck.len();
    let lo = (p.kn.top_pub as usize).min(len);
    let hi = (len - (p.kn.bot_pub as usize).min(len)).max(lo);
    for i in (lo + 1..hi).rev() {
        let j = lo + rng.below(i - lo + 1);
        p.deck.c.swap(i, j);
    }
    // 相手だけが知っている上は、新しい並びのカードに付け直す
    for j in 0..p.kn.top_own as usize {
        p.kn.ktop[j] = p.deck.c[j];
    }
    h
}

/// 相手の手札・裏向きのアーセナル・デッキを、既知情報を保って配り直す（エンジンの determinize。自分のデッキは元のまま）。
fn twin_all(g: &Game, v: u8, seed: u64) -> Game {
    let mut h = *g;
    h.determinize(v, seed);
    h.p[v as usize].deck = g.p[v as usize].deck;
    // determinize はゲーム内の乱数も引き直すが、この確かめは「隠れた札の違いだけ」で既知情報が変わらないことを見るので、
    // 切り混ぜの乱数は 2 つの世界で揃える（揃えないと見る人のデッキの切り混ぜの結果が違い、公開と無関係に分かれる）
    h.rng = g.rng;
    h
}

/// 診断用: プレイヤー p の隠れたゾーンと既知情報。
fn dump(g: &Game, p: u8) -> String {
    let pl = &g.p[p as usize];
    let k = &pl.kn;
    format!(
        "phase {} current {} hand {:?} arsenal {}({}) deck {:?} top_pub {} top_own {} bot_pub {} kdeck {:?} khand {:?} khid {:?} grave {:?} pitch {:?}",
        phase_name(g.phase),
        g.current,
        pl.hand.as_slice(),
        pl.arsenal,
        if pl.arsenal_up { "表" } else { "裏" },
        pl.deck.as_slice(),
        k.top_pub,
        k.top_own,
        k.bot_pub,
        k.kdeck.as_slice(),
        k.khand.as_slice(),
        k.khid.as_slice(),
        pl.grave.as_slice(),
        pl.pitch.as_slice()
    )
}

#[derive(Default, Debug)]
struct Stats {
    windows: usize,
    steps: usize,
    opp_steps: usize,
    opt_prompts: usize,
    hand_differs: usize,
}

/// 2 つの世界を同じ手で進める。公開の結果が同じである間は、見る人 v の観測の既知情報の区間も同じでなければならない。
fn run_window(a0: &Game, b0: &Game, v: u8, rng: &mut Rng, max_steps: usize, sg: &[(String, usize, usize)], st: &mut Stats, ctx: &str) {
    let (mut a, mut b) = (*a0, *b0);
    let (mut oa, mut ob) = (vec![0u8; OBS_DIM], vec![0u8; OBS_DIM]);
    write_policy_obs(&a, v, &mut oa);
    write_policy_obs(&b, v, &mut ob);
    assert!(oa == ob, "{ctx}: 作った時点で観測が違う {:?} {:?}", diff(&oa, &ob, sg, true), diff(&oa, &ob, sg, false));
    assert!(b.kn_check().is_ok(), "{ctx}: {:?}", b.kn_check());
    st.windows += 1;
    let o = (1 - v) as usize;
    st.hand_differs += (a.p[o].hand.as_slice() != b.p[o].hand.as_slice()) as usize;
    let (mut la, mut lb) = (ActionList::default(), ActionList::default());
    for k in 0..max_steps {
        if a.is_over() || b.is_over() || a.current != b.current || a.phase != b.phase {
            break;
        }
        a.legal(&mut la);
        b.legal(&mut lb);
        let act = la.a[rng.below(la.len())];
        let mine = a.current == v;
        if mine {
            // 見る人の合法手（方策のマスク）は、見えない情報に依らない
            let (mut x, mut y) = (la.as_slice().to_vec(), lb.as_slice().to_vec());
            x.sort_unstable_by_key(|z| z.index());
            y.sort_unstable_by_key(|z| z.index());
            assert!(x == y, "{ctx} +{k}: 見る人の合法手が世界で違う（phase {}）", phase_name(a.phase));
        } else if !lb.as_slice().contains(&act) {
            break; // 相手の手札が違って同じ手が打てない: ここで世界が分かれる
        }
        let ph = a.phase;
        let (pa, pb) = (a, b);
        a.step(act);
        b.step(act);
        write_policy_obs(&a, v, &mut oa);
        write_policy_obs(&b, v, &mut ob);
        // 公開の結果（既知情報の区間以外）が違えば、世界が公開の上で分かれた（違うカードが公開された等）
        if sg.iter().any(|(name, at, len)| !is_known_seg(name) && oa[*at..*at + *len] != ob[*at..*at + *len]) {
            break;
        }
        // 隠れたゾーンから公開されたカードの列が違うのも、公開の上で分かれたものとして扱う（know.rs の pub_hash）。
        // 例: 1 手の中で強制ピッチ（相手の手札が違えば違うカード）→ ターン終了 → ピッチしたカードをデッキの下へ → ドロー、まで
        // 進むと、公開されたカードは次の判断点では隠れたゾーンにしか残らない（「手札にあると知られている」）。
        // デッキの上を公開してそのまま残す（Saltwater Swell・Murderous Rabble）のもここで分かれる
        if (0..2).any(|p| a.p[p].kn.pub_hash != b.p[p].kn.pub_hash) {
            break;
        }
        let d = diff(&oa, &ob, sg, true);
        assert!(
            d.is_empty(),
            "{ctx} +{k}: 公開の結果は同じなのに既知情報が世界で違う（隠れたカードが漏れた）。直前の手 kind {} arg {}（phase {}、{}）: {:?}\n世界 A: {}\n世界 B: {}",
            act.kind(),
            act.arg(),
            phase_name(ph),
            if mine { "見る人の手" } else { "相手の手" },
            d,
            dump(&a, 1 - v),
            dump(&b, 1 - v)
                + &format!("\n手の前 A: {}\n手の前 B: {}", dump(&pa, 1 - v), dump(&pb, 1 - v))
        );
        st.steps += 1;
        st.opp_steps += !mine as usize;
        st.opt_prompts += (ph == PH_OPT && !mine) as usize;
    }
}

fn twin_fuzz(games: u64, every: u32, window: usize) -> Stats {
    let decks = deck_jsons();
    let sg = segs();
    let mut st = Stats::default();
    let mut l = ActionList::default();
    for s in 0..games {
        let mut g = new_game(&decks, s + 500);
        let mut rng = Rng::new(s ^ 0x7A11);
        let mut wr = Rng::new(s ^ 0x51DE);
        let mut k = 0u32;
        while !g.is_over() && k < 2500 {
            g.legal(&mut l);
            if k % every == 0 {
                let v = g.current;
                let ctx = format!("局 {s} 手 {k} 席 {v}");
                let t1 = twin_deck(&g, v, &mut wr);
                run_window(&g, &t1, v, &mut wr, window, &sg, &mut st, &format!("{ctx}（デッキだけ並べ直し）"));
                let t2 = twin_all(&g, v, wr.next());
                run_window(&g, &t2, v, &mut wr, window, &sg, &mut st, &format!("{ctx}（手札も配り直し）"));
            }
            g.step(l.a[rng.below(l.len())]);
            k += 1;
        }
    }
    st
}

#[test]
fn known_info_does_not_depend_on_hidden_cards() {
    let st = twin_fuzz(40, 13, 32);
    println!("{st:?}");
    assert!(st.windows > 3000, "{st:?}");
    assert!(st.opp_steps > 10_000, "相手の手を同じに進めた数が少ない: {st:?}");
    assert!(st.opt_prompts >= 5, "相手の OPT を通った数が少ない: {st:?}");
    assert!(st.hand_differs > 500, "相手の手札が違う世界の数が少ない: {st:?}");
}

/// 大きい版: cargo test --release --test know_leak -- --ignored --nocapture
#[test]
#[ignore]
fn known_info_does_not_depend_on_hidden_cards_big() {
    let st = twin_fuzz(600, 5, 48);
    println!("{st:?}");
    assert!(st.opt_prompts >= 100, "{st:?}");
}
