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

/// 「デッキの上を破壊」（Jittery Bones・Blood in the Water の MAYCHOOSEMULTIZONE の `choose mydeck <カード>`）がある判断点。
/// Talishar の画面はこの選択肢をカードの裏で出す（BuildPlayerInputPopup.php:690-693,1048-1050）ので、カード ID を引数に持つ
/// エンジンの行動番号は自分のデッキの上を教えてしまう（既知の漏れ。TODO.md「観測・マスクの漏れ」。統合ブランチで行動番号を直す）。
fn has_deck_top_choice(g: &Game) -> bool {
    let mut l = ActionList::default();
    g.legal(&mut l);
    l.as_slice().iter().any(|a| a.kind() == A_CHOOSE && a.zone() == Z_MYDECK)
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
    let mut checks = 0;
    let mut mask_checks = 0;
    let mut deck_top_skipped = 0;
    for (i, g) in states.iter().enumerate() {
        for v in 0..2u8 {
            for k in 0..3u64 {
                let h = perturb_hidden(g, v, (i as u64) * 31 + k * 7 + v as u64);
                assert_eq!(pobs(g, v), pobs(&h, v), "局面 {i} 席 {v}: 隠れ情報を並べ直したら方策の観測が変わった");
                // マスクも方策の入力（PR #1 レビュー 軽微5）。判断する人から見えない情報でマスクが変わってはいけない
                if v == g.current {
                    if has_deck_top_choice(g) {
                        deck_top_skipped += 1;
                    } else {
                        assert_eq!(mask(g), mask(&h), "局面 {i} 席 {v}: 隠れ情報を並べ直したらマスクが変わった");
                        mask_checks += 1;
                    }
                }
                checks += 1;
                critic_changed += (cobs(g, v) != cobs(&h, v)) as usize;
            }
        }
    }
    // critic 用は隠れ情報を見るので、並べ直すと多くは変わる（デッキの上 4 枚・相手の手札の内訳。無作為の長い局では
    // デッキが尽きた局面や、デッキが既知の下の区間だけになった局面が多く、変わらないこともある）
    assert!(critic_changed * 3 > checks, "critic が変わった割合 {critic_changed}/{checks}");
    assert!(mask_checks * 4 > checks, "マスクを比べた数 {mask_checks}/{checks}（デッキの上の選択で飛ばした {deck_top_skipped}）");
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
                    let mut m: Vec<u8> = p.hand.as_slice().iter().chain(p.deck.as_slice()).copied().collect();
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
        h.p[o].grave.push(MURDEROUS_RABBLE);
        assert_ne!(pobs(g, v), pobs(&h, v));
    }
}
const MURDEROUS_RABBLE: u8 = gravy_engine::cards_gen::MURDEROUS_RABBLE_BLUE;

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
