//! 観測の符号化（src/obs.rs）のテスト: 区間の表と長さ、隠れ情報の漏れ、席の対称性、速さ（#[ignore]）。
//! 局面は無作為の方策で進めた対局から取る（デッキは data/decks/gravy_best_1207.json）。

use gravy_engine::obs::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};

const DECK: &str = "../data/decks/gravy_best_1207.json";

/// 無作為の方策で n 局進め、各局から every 手ごとの局面を集める（終局は含めない）。
fn sample_states(n: u64, every: u32, cap: u32) -> Vec<Game> {
    let deck = std::fs::read_to_string(DECK).unwrap();
    let mut out = Vec::new();
    let mut l = ActionList::default();
    for s in 0..n {
        let mut g = Game::new(&Config::from_deck_json(&deck, s + 100).unwrap(), s + 100);
        let mut rng = Rng::new(s ^ 0x0B5);
        let mut k = 0u32;
        while !g.is_over() && k < cap {
            g.legal(&mut l);
            if k % every == 0 {
                out.push(g);
            }
            g.step(l.a[rng.below(l.len())]);
            k += 1;
        }
    }
    out
}

fn pobs(g: &Game, v: u8) -> Vec<u8> {
    let mut o = vec![0u8; OBS_DIM];
    write_policy_obs(g, v, &mut o);
    o
}

/// 方策のマスク（今の判断する人の合法手の行動番号、昇順）。
fn mask(g: &Game) -> Vec<usize> {
    let mut l = ActionList::default();
    g.legal(&mut l);
    let mut m: Vec<usize> = l.as_slice().iter().map(|a| a.index()).collect();
    m.sort_unstable();
    m
}

/// 「デッキの上を破壊」（Jittery Bones・Blood in the Water の MAYCHOOSEMULTIZONE の MYDECK-0）がある判断点。
/// Talishar の画面はこの選択肢をカードの裏で出す（BuildPlayerInputPopup.php:690-693,1048-1050）ので、行動番号は
/// カードによらない `Action::choose(Z_MYDECK, 0)`（legal.rs opt_action_card。PR #1 レビュー 軽微5 の修正）。
fn has_deck_top_choice(g: &Game) -> bool {
    let mut l = ActionList::default();
    g.legal(&mut l);
    l.as_slice().contains(&Action::choose(Z_MYDECK, 0))
}

fn cobs(g: &Game, v: u8) -> Vec<u8> {
    let mut o = vec![0u8; COBS_DIM];
    write_critic_extra(g, v, &mut o);
    o
}

/// 席 v から見えない情報だけを並べ直す（エンジンの determinize: 既知情報を保ったまま、相手の手札＋裏向きアーセナル＋デッキの
/// 知られていない位置を配り直し、自分のデッキの知らない部分を混ぜる）。
fn perturb_hidden(g: &Game, v: u8, seed: u64) -> Game {
    let mut h = *g;
    h.determinize(v, seed);
    h
}

fn shuffle(x: &mut [CardId], rng: &mut Rng) {
    for i in (1..x.len()).rev() {
        let j = rng.below(i + 1);
        x.swap(i, j);
    }
}

/// know.rs に依らない並べ直し（v1 と同じ）: 相手の手札・裏向きのアーセナル・デッキを全部 1 つの山にして配り直す。
/// own_deck なら自分のデッキも全部混ぜる。know.rs が「知っている」とした位置も混ぜるので、既知のカードそのものを書く区間
/// （`known_free`）は変わってよい。それ以外の区間が変わらないことで、know.rs が誤って多く知っていても（漏れていても）
/// 観測のほかの区間とマスクに隠れ情報が出ていないことを確かめる（v1.1 レビュー integ 重大1: determinize だけでは、
/// know.rs の知りすぎを原理的に見つけられない。既知情報の区間そのものは tests/know_leak.rs が遷移で確かめる）。
fn shuffle_all_hidden(g: &Game, v: u8, seed: u64, own_deck: bool) -> Game {
    let mut h = *g;
    let mut rng = Rng::new(seed);
    let o = (1 - v) as usize;
    let p = &mut h.p[o];
    let nh = p.hand.len();
    let nd = p.deck.len();
    let ars = p.arsenal != 0 && !p.arsenal_up;
    let mut buf: Vec<CardId> = p.hand.as_slice().iter().chain(p.deck.as_slice()).copied().collect();
    if ars {
        buf.push(p.arsenal);
    }
    shuffle(&mut buf, &mut rng);
    p.hand.c[..nh].copy_from_slice(&buf[..nh]);
    p.deck.c[..nd].copy_from_slice(&buf[nh..nh + nd]);
    if ars {
        p.arsenal = buf[nh + nd];
    }
    if own_deck {
        let d = &mut h.p[v as usize].deck;
        let n = d.len();
        shuffle(&mut d.c[..n], &mut rng);
    }
    h
}

/// 既知のカードそのものを書く区間（位置を知られているカード・既知のカードの枚数表）。枚数（`*.kn.*`）は入れない:
/// 並べ直しても変わらないはず。own_deck なら自分のデッキの位置に依る区間も入れる。
fn known_free(name: &str, own_deck: bool) -> bool {
    name.starts_with("op.known_deck_top")
        || name == "op.known.deck"
        || name == "op.known.hand"
        || name == "op.known.hidden"
        || (own_deck && (name.starts_with("me.known_deck_top") || name == "me.known.deck"))
}

/// known_free の区間を 0 にした方策の観測。
fn pobs_masked(g: &Game, v: u8, own_deck: bool) -> Vec<u8> {
    let mut o = pobs(g, v);
    let mut at = 0;
    for (name, len, _) in obs_layout() {
        if known_free(&name, own_deck) {
            o[at..at + len].fill(0);
        }
        at += len;
    }
    o
}

/// 相手のリストを知らない前提の確認用: 相手の隠れたカードのうち既知でない 1 枚を、別の種類のカードに差し替える
/// （相手のデッキの中身が違っても方策の観測は変わらないはず）。差し替えられる所が無ければ None。
fn swap_unknown_opp_card(g: &Game, v: u8, rng: &mut Rng) -> Option<Game> {
    let mut h = *g;
    let o = (1 - v) as usize;
    let p = &mut h.p[o];
    let len = p.deck.len();
    let lo = (p.kn.top_pub as usize).min(len);
    let hi = (len - (p.kn.bot_pub as usize).min(len)).max(lo);
    // デッキの知られていない位置で、kdeck・khid に無い種類
    let cands: Vec<usize> =
        (lo..hi).filter(|&j| p.kn.kdeck.find(p.deck.c[j]).is_none() && p.kn.khid.find(p.deck.c[j]).is_none()).collect();
    if cands.is_empty() {
        return None;
    }
    let j = cands[rng.below(cands.len())];
    let old = p.deck.c[j];
    // 置き換える種類（表にある実装済みのカードのうち、別のもの）
    let new = if old == gravy_engine::cards_gen::AVAST_YE_BLUE { gravy_engine::cards_gen::JITTERY_BONES_BLUE } else { gravy_engine::cards_gen::AVAST_YE_BLUE };
    p.deck.c[j] = new;
    if j < p.kn.top_own as usize {
        p.kn.ktop[j] = new;
    }
    Some(h)
}

/// 席を入れ替えた局面（プレイヤー 0 と 1 の中身と、席の番号を持つ項目をすべて入れ替える）。
fn swap_seats(g: &Game) -> Game {
    let mut h = *g;
    h.p.swap(0, 1);
    h.current = 1 - g.current;
    h.main = 1 - g.main;
    h.first = 1 - g.first;
    h.winner = match g.winner {
        1 => 2,
        2 => 1,
        x => x,
    };
    h.layer_prio.swap(0, 1);
    h.ab_idx.swap(0, 1);
    h.pending_naa.swap(0, 1);
    for l in h.layers.iter_mut().take(h.n_layers as usize) {
        l.player = 1 - l.player;
    }
    for f in h.dq.iter_mut().take(h.n_dq as usize) {
        f.player = 1 - f.player;
    }
    for c in h.chain.iter_mut().take(h.n_chain as usize) {
        c.player = 1 - c.player;
    }
    for c in h.past.iter_mut().take(h.n_past as usize) {
        c.player = 1 - c.player;
    }
    for e in h.eff.iter_mut().take(h.n_eff as usize) {
        e.player = 1 - e.player;
    }
    h
}

#[test]
fn layout_matches_dims() {
    let l = obs_layout();
    assert_eq!(l.iter().map(|x| x.1).sum::<usize>(), OBS_DIM, "obs_layout の長さの合計");
    let c = critic_layout();
    assert_eq!(c.iter().map(|x| x.1).sum::<usize>(), COBS_DIM, "critic_layout の長さの合計");
    assert!(l.iter().chain(c.iter()).all(|x| x.2 >= 1 && x.1 >= 1));
    assert!(OBS_VERSION >= 1);
    // 名前はスロットごとの繰り返し（equip.* / ally.*）以外は重ならない
    let mut seen = std::collections::HashSet::new();
    for (name, _, _) in l.iter().chain(c.iter()) {
        if !name.contains("equip.") && !name.contains("ally.") {
            assert!(seen.insert(name.clone()), "名前が重なる: {name}");
        }
    }
    // 書き込みは長さちょうど（debug_assert も見る）。前のゴミを残さない
    let g = sample_states(1, 1, 5)[0];
    let mut o = vec![0xAAu8; OBS_DIM];
    write_policy_obs(&g, 0, &mut o);
    assert_eq!(o, pobs(&g, 0));
}

#[test]
fn policy_obs_does_not_leak_hidden_info() {
    let states = sample_states(40, 7, 3000);
    assert!(states.len() > 500, "局面 {}", states.len());
    let mut critic_changed = 0;
    let mut critic_changed_det = 0;
    let mut checks = 0;
    let mut mask_checks = 0;
    let mut deck_top_choices = 0;
    for (i, g) in states.iter().enumerate() {
        for v in 0..2u8 {
            for k in 0..3u64 {
                let h = perturb_hidden(g, v, (i as u64) * 31 + k * 7 + v as u64);
                assert_eq!(pobs(g, v), pobs(&h, v), "局面 {i} 席 {v}: 隠れ情報を並べ直したら方策の観測が変わった");
                // マスクも方策の入力（PR #1 レビュー 軽微5）。判断する人から見えない情報でマスクが変わってはいけない
                if v == g.current {
                    assert_eq!(mask(g), mask(&h), "局面 {i} 席 {v}: 隠れ情報を並べ直したらマスクが変わった");
                    mask_checks += 1;
                    deck_top_choices += has_deck_top_choice(g) as usize;
                }
                // know.rs に依らない並べ直し（v1 と同じ強さ）: 相手の隠れたカードを全部混ぜても、既知のカードそのものの区間
                // 以外の観測とマスクは変わらない。自分のデッキも全部混ぜると、その位置に依る区間以外は変わらない
                let s = (i as u64) * 131 + k * 17 + v as u64 + 1;
                let h1 = shuffle_all_hidden(g, v, s, false);
                assert_eq!(pobs_masked(g, v, false), pobs_masked(&h1, v, false), "局面 {i} 席 {v}: 相手の隠れたカードを全部混ぜたら観測が変わった");
                if v == g.current {
                    assert_eq!(mask(g), mask(&h1), "局面 {i} 席 {v}: 相手の隠れたカードを全部混ぜたらマスクが変わった");
                }
                let h2 = shuffle_all_hidden(g, v, s, true);
                assert_eq!(pobs_masked(g, v, true), pobs_masked(&h2, v, true), "局面 {i} 席 {v}: 自分のデッキも全部混ぜたら観測が変わった");
                checks += 1;
                critic_changed += (cobs(g, v) != cobs(&h2, v)) as usize;
                critic_changed_det += (cobs(g, v) != cobs(&h, v)) as usize;
            }
        }
    }
    // critic 用は隠れ情報を見るので、全部混ぜると多くは変わる（デッキの上 4 枚・相手の手札の内訳。v1 と同じ基準）
    assert!(critic_changed * 2 > checks, "critic が変わった割合 {critic_changed}/{checks}");
    // determinize（既知の位置は動かさない）でも 3 割は変わる（無作為の長い局では、デッキが尽きた局面や
    // デッキが既知の下の区間だけになった局面が多く、変わらないこともある）
    assert!(critic_changed_det * 3 > checks, "determinize で critic が変わった割合 {critic_changed_det}/{checks}");
    assert!(mask_checks * 4 > checks, "マスクを比べた数 {mask_checks}/{checks}");
    // 裏向きの「デッキの上を破壊」の判断点も含めて比べている（行動番号がカードによらないので、マスクは変わらない）
    assert!(deck_top_choices > 0, "デッキの上を破壊する選択の判断点が標本に無い");
}

#[test]
fn policy_obs_does_not_depend_on_opponent_list() {
    // 版 2: 相手のデッキリストは知らない前提。相手の隠れたカード（既知でないもの）の種類を変えても方策の観測は変わらない
    let states = sample_states(30, 7, 3000);
    let mut rng = Rng::new(99);
    let mut n = 0;
    for (i, g) in states.iter().enumerate() {
        for v in 0..2u8 {
            if let Some(h) = swap_unknown_opp_card(g, v, &mut rng) {
                assert!(h.kn_check().is_ok());
                assert_eq!(pobs(g, v), pobs(&h, v), "局面 {i} 席 {v}: 相手のデッキの中身を変えたら方策の観測が変わった");
                n += 1;
            }
        }
    }
    assert!(n > 200, "確かめた数 {n}");
}

#[test]
fn determinize_keeps_known_info_and_card_counts() {
    let states = sample_states(30, 5, 3000);
    let mut moved = 0;
    for (i, g) in states.iter().enumerate() {
        for v in 0..2u8 {
            let h = perturb_hidden(g, v, i as u64 * 7 + v as u64);
            assert!(h.kn_check().is_ok(), "局面 {i} 席 {v}: {:?}", h.kn_check());
            for k in 0..2 {
                assert_eq!(g.card_count(k), h.card_count(k));
                // 種類ごとの総数（手札＋アーセナル＋デッキ）も同じ
                let multiset = |x: &Game| {
                    let p = &x.p[k];
                    let mut m: Vec<CardId> = p.hand.as_slice().iter().chain(p.deck.as_slice()).copied().collect();
                    m.push(p.arsenal);
                    m.sort_unstable();
                    m
                };
                assert_eq!(multiset(g), multiset(&h));
            }
            let (me, op) = (v as usize, 1 - v as usize);
            // viewer の手札・アーセナルは動かない
            assert_eq!(g.p[me].hand.as_slice(), h.p[me].hand.as_slice());
            assert_eq!(g.p[me].arsenal, h.p[me].arsenal);
            // 全員が知っている上・下、自分が知っている上は動かない
            let (gd, hd) = (&g.p[op].deck, &h.p[op].deck);
            let k = &g.p[op].kn;
            for j in 0..gd.len() {
                if k.is_pub_pos(j, gd.len()) {
                    assert_eq!(gd.c[j], hd.c[j], "局面 {i}: 相手のデッキの公開の位置 {j}");
                }
            }
            let (gd, hd) = (&g.p[me].deck, &h.p[me].deck);
            let k = &g.p[me].kn;
            for j in 0..gd.len() {
                if k.is_own_pos(j, gd.len()) {
                    assert_eq!(gd.c[j], hd.c[j], "局面 {i}: 自分のデッキの知っている位置 {j}");
                }
            }
            // 「手札にあると知られている」相手のカードは手札（か裏向きアーセナル）に残る
            for &c in g.p[op].kn.khand.as_slice() {
                let p = &h.p[op];
                assert!(p.hand.find(c).is_some() || (p.arsenal == c && !p.arsenal_up), "局面 {i}: 手札の既知 {c}");
            }
            moved += (g.p[op].hand.as_slice() != h.p[op].hand.as_slice()) as usize;
        }
    }
    assert!(moved > 100, "相手の手札が配り直された数 {moved}");
}

#[test]
fn policy_obs_sees_public_changes() {
    // 逆向きの確認: 公開情報（相手の墓地・ライフ・自分の手札）を変えれば観測は変わる
    let states = sample_states(5, 13, 1000);
    for g in &states {
        let v = g.current;
        let o = (1 - v) as usize;
        let mut h = *g;
        h.p[o].life -= 1;
        assert_ne!(pobs(g, v), pobs(&h, v));
        let mut h = *g;
        h.p[o].grave.push(MURDEROUS_RABBLE, false);
        assert_ne!(pobs(g, v), pobs(&h, v));
    }
}
const MURDEROUS_RABBLE: CardId = gravy_engine::cards_gen::MURDEROUS_RABBLE_BLUE;

#[test]
fn seat_symmetry() {
    let states = sample_states(30, 5, 3000);
    for (i, g) in states.iter().enumerate() {
        let h = swap_seats(g);
        for v in 0..2u8 {
            assert_eq!(pobs(g, v), pobs(&h, 1 - v), "局面 {i} 席 {v}: 席を入れ替えた局面の方策の観測が違う");
            assert_eq!(cobs(g, v), cobs(&h, 1 - v), "局面 {i} 席 {v}: critic 用が違う");
        }
        // 席を入れ替えた局面でも合法手は同じ（手番の席から見て）。符号化の前提の確認
        let (mut a, mut b) = (ActionList::default(), ActionList::default());
        g.legal(&mut a);
        h.legal(&mut b);
        assert_eq!(a.as_slice(), b.as_slice(), "局面 {i}");
    }
}

#[test]
fn values_mostly_within_layout_max() {
    // 最大値の目安は正規化用（超えても壊れない）。目安を大きく外す区間が無いかを見る: 255 に張り付く値が無いこと
    let states = sample_states(30, 3, 3000);
    let l = obs_layout();
    let mut names = Vec::new();
    for (name, len, _) in &l {
        for _ in 0..*len {
            names.push(name.clone());
        }
    }
    for g in &states {
        let o = pobs(g, g.current);
        for (j, &x) in o.iter().enumerate() {
            // turn_no は無作為の長い局で 255 を超える（切り詰めは仕様）
            assert!(x < 255 || names[j] == "turn_no", "{} が 255", names[j]);
        }
    }
}

/// 速さ: cargo test --release --test obs -- --ignored --nocapture
#[test]
#[ignore]
fn bench_encode() {
    let states = sample_states(200, 3, 3000);
    let mut o = vec![0u8; OBS_DIM];
    let mut c = vec![0u8; COBS_DIM];
    let reps = 20;
    let t = std::time::Instant::now();
    for _ in 0..reps {
        for g in &states {
            write_policy_obs(std::hint::black_box(g), g.current, &mut o);
            std::hint::black_box(&o);
        }
    }
    let ns_p = t.elapsed().as_nanos() as f64 / (reps * states.len()) as f64;
    let t = std::time::Instant::now();
    for _ in 0..reps {
        for g in &states {
            write_critic_extra(std::hint::black_box(g), g.current, &mut c);
            std::hint::black_box(&c);
        }
    }
    let ns_c = t.elapsed().as_nanos() as f64 / (reps * states.len()) as f64;
    println!("OBS_DIM {OBS_DIM} COBS_DIM {COBS_DIM}: 方策 {ns_p:.0} ns/回、critic {ns_c:.0} ns/回（{} 局面）", states.len());
}

/// デッキ JSON の全カード（ヒーロー・武器・装備・メイン）の ID。
fn deck_card_ids(txt: &str, out: &mut Vec<CardId>) {
    let v: serde_json::Value = serde_json::from_str(txt).unwrap();
    let id = |s: &str| gravy_engine::cards_gen::card_by_id(s).unwrap_or_else(|| panic!("{s}"));
    out.push(id(v["hero"].as_str().unwrap()));
    for k in ["weapons", "equip"] {
        for x in v[k].as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
            out.push(id(x.as_str().unwrap()));
        }
    }
    for (name, _) in v["deck"].as_object().unwrap() {
        out.push(id(name));
    }
}

/// ディレクトリの *.json の全カードのビュー（ミラーのプールなど）。
fn dir_view(dir: &str) -> gravy_engine::view::CardView {
    let mut ids = Vec::new();
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().map_or(false, |x| x == "json") {
            deck_card_ids(&std::fs::read_to_string(&p).unwrap(), &mut ids);
        }
    }
    gravy_engine::view::CardView::from_ids(&ids).unwrap()
}

/// 案 2: 小さいビューの観測は、全カードのビューの観測をビューのカードへ並べ替えたものと同じ（区間ごと・カードごとに比べる）。
/// ビューに無いカードは局面に出ないので「その他」は 0。名前と並びは全カードのビューと同じ。
#[test]
fn view_obs_matches_full() {
    use gravy_engine::view::CardView;
    let d1 = std::fs::read_to_string(DECK).unwrap();
    let d2 = std::fs::read_to_string("../data/decks/levia_1207/l01.json").unwrap();
    let mut ids = Vec::new();
    deck_card_ids(&d1, &mut ids);
    deck_card_ids(&d2, &mut ids);
    let v = CardView::from_ids(&ids).unwrap();
    assert!(!v.is_all() && v.n() < NC);
    let full = CardView::all();
    let lf: Vec<_> = obs_layout().into_iter().chain(critic_layout()).collect();
    let lv: Vec<_> = obs_layout_view(&v).into_iter().chain(critic_layout_view(&v)).collect();
    let kinds: Vec<u8> = seg_kinds(&v, true).into_iter().chain(seg_kinds(&v, false)).collect();
    assert_eq!(kinds, seg_kinds(&full, true).into_iter().chain(seg_kinds(&full, false)).collect::<Vec<_>>());
    assert_eq!(lf.iter().map(|x| &x.0).collect::<Vec<_>>(), lv.iter().map(|x| &x.0).collect::<Vec<_>>());
    assert_eq!(lv.iter().map(|x| x.1).sum::<usize>(), obs_dim(&v) + cobs_dim(&v));
    assert_eq!(obs_dim(&full), OBS_DIM);
    let mut l = ActionList::default();
    let mut checked = 0;
    for s in 0..12u64 {
        let mut g = Game::new(&Config::from_deck_jsons(&d1, &d2, s).unwrap(), s);
        let mut rng = Rng::new(s ^ 0x51);
        let mut k = 0;
        while !g.is_over() && k < 1500 {
            g.legal(&mut l);
            // 行動番号: 合法手はビューのカードだけで、ビューの番号が重ならない
            let mut idx: Vec<usize> = l.as_slice().iter().map(|&a| v.index(a)).collect();
            idx.sort_unstable();
            idx.dedup();
            assert_eq!(idx.len(), l.len());
            for &a in l.as_slice() {
                assert_eq!(v.from_index(v.index(a)), a);
            }
            if k % 5 == 0 {
                for viewer in 0..2u8 {
                    let mut f = vec![0u8; OBS_DIM + COBS_DIM];
                    let mut o = vec![0u8; obs_dim(&v) + cobs_dim(&v)];
                    write_policy_obs(&g, viewer, &mut f[..OBS_DIM]);
                    write_critic_extra(&g, viewer, &mut f[OBS_DIM..]);
                    let od = obs_dim(&v);
                    write_policy_obs_view(&g, viewer, &v, &mut o[..od]);
                    write_critic_extra_view(&g, viewer, &v, &mut o[od..]);
                    let (mut pf, mut pv) = (0, 0);
                    for (j, ((name, nf, _), (_, nv, _))) in lf.iter().zip(&lv).enumerate() {
                        let (sf, sv) = (&f[pf..pf + nf], &o[pv..pv + nv]);
                        match kinds[j] {
                            SEG_COUNT => {
                                for (li, &c) in v.cards().iter().enumerate() {
                                    assert_eq!(sv[li], sf[c as usize - 1], "{name} {c}");
                                }
                                assert_eq!(sv[v.n()], 0, "{name} その他");
                            }
                            SEG_ONEHOT => {
                                assert_eq!(sv[0], sf[0], "{name} なし");
                                for (li, &c) in v.cards().iter().enumerate() {
                                    assert_eq!(sv[li + 1], sf[c as usize], "{name} {c}");
                                }
                                assert_eq!(sv[v.n() + 1], 0, "{name} その他");
                            }
                            SEG_EQUIP => {
                                assert_eq!(sv[0], sf[0]);
                                for (li, &c) in v.equip_cards().iter().enumerate() {
                                    assert_eq!(sv[li + 1], sf[full.equip_idx(c)], "{name} {c}");
                                }
                            }
                            SEG_ALLY => {
                                for (li, &c) in v.ally_cards().iter().enumerate() {
                                    assert_eq!(sv[li], sf[full.ally_idx(c)], "{name} {c}");
                                }
                            }
                            _ => assert_eq!(sv, sf, "{name}"),
                        }
                        // どの区間でも合計は同じ（ビューに無いカードが落ちていない）
                        assert_eq!(sv.iter().map(|&x| x as u32).sum::<u32>(), sf.iter().map(|&x| x as u32).sum::<u32>(), "{name} 合計");
                        pf += nf;
                        pv += nv;
                    }
                    checked += 1;
                }
            }
            g.step(l.a[rng.below(l.len())]);
            k += 1;
        }
    }
    assert!(checked > 200, "{checked}");
}

/// 速さ（案 2）: 全カードのビューと小さいビュー（ミラーのプール）の観測の書き出し。
/// cargo test --release --test obs -- --ignored --nocapture bench_encode_view
#[test]
#[ignore]
fn bench_encode_view() {
    use gravy_engine::view::CardView;
    let states = sample_states(200, 3, 3000);
    let mirror = dir_view("../data/decks/mirror_1207");
    for (name, v) in [("全カード", CardView::all()), ("ミラーのプール", mirror), ("全カード", CardView::all()), ("ミラーのプール", mirror)] {
        let (od, cd) = (obs_dim(&v), cobs_dim(&v));
        let mut o = vec![0u8; od];
        let mut c = vec![0u8; cd];
        let reps = 20;
        let t = std::time::Instant::now();
        for _ in 0..reps {
            for g in &states {
                write_policy_obs_view(std::hint::black_box(g), g.current, &v, &mut o);
                std::hint::black_box(&o);
                write_critic_extra_view(std::hint::black_box(g), g.current, &v, &mut c);
                std::hint::black_box(&c);
            }
        }
        let ns = t.elapsed().as_nanos() as f64 / (reps * states.len()) as f64;
        println!("{name}（{} 枚）: obs {od} cobs {cd} 行動 {}: 方策＋critic {ns:.0} ns/回", v.n(), v.n_actions());
    }
}
