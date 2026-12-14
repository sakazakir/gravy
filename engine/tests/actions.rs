//! 行動番号（Action::index）・行動の表（action_table）・カード表（implemented）のテスト。

use gravy_engine::cards_gen::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};

#[test]
fn index_roundtrip_and_fixed_layout() {
    assert_eq!(N_ACTIONS, 3004); // v1.1 K2: A_OPT（8）、v2 K1: A_BANISH（128）を足した
    for i in 0..N_ACTIONS {
        let a = Action::from_index(i);
        assert_eq!(a.index(), i, "番号 {i}");
    }
    // 番号はカード ID の上限で固定（プールが増えても変わらない）。README の表と同じ値
    assert_eq!(Action::PASS.index(), 0);
    assert_eq!(Action::new(A_HAND, 1).index(), 2);
    assert_eq!(Action::new(A_HAND, 127).index(), 128);
    assert_eq!(Action::new(A_EQUIP, 0).index(), 129);
    assert_eq!(Action::new(A_ITEM, 0).index(), 137);
    assert_eq!(Action::new(A_ALLY, 0).index(), 265);
    assert_eq!(Action::new(A_GRAVE, 0).index(), 297);
    assert_eq!(Action::new(A_ARS_PLAY, 0).index(), 425);
    assert_eq!(Action::new(A_TO_ARS, 0).index(), 426);
    assert_eq!(Action::new(A_PDECK, 0).index(), 554);
    assert_eq!(Action::new(A_YES, 0).index(), 682);
    assert_eq!(Action::new(A_NO, 0).index(), 683);
    assert_eq!(Action::choose(0, 0).index(), 684);
    assert_eq!(Action::choose(Z_THEIRALLY, 5).index(), 684 + 7 * 128 + 5);
    assert_eq!(Action::choose(15, 127).index(), 2731);
    assert_eq!(Action::new(A_TARGET, 0).index(), 2732);
    assert_eq!(Action::new(A_BUTTON, 0).index(), 2764);
    assert_eq!(Action::new(A_ORDER, 0).index(), 2772);
    assert_eq!(Action::new(A_EFFECT, 0).index(), 2804);
    assert_eq!(Action::new(A_EFFECT, 63).index(), 2867);
    assert_eq!(Action::new(A_OPT, 0).index(), 2868);
    assert_eq!(Action::new(A_OPT, 7).index(), 2875);
    // A_CHOOSE の分解
    let a = Action::choose(Z_MYDECK, BACK_ALLEY_BREAKLINE_BLUE);
    assert_eq!((a.kind(), a.zone(), a.card()), (A_CHOOSE, Z_MYDECK, BACK_ALLEY_BREAKLINE_BLUE));
}

#[test]
fn action_table_matches_index() {
    let t = action_table();
    assert_eq!(t.len(), N_ACTIONS);
    for (i, &(k, z, c, x)) in t.iter().enumerate() {
        let a = Action::from_index(i);
        assert_eq!(k, a.kind());
        match k {
            A_HAND | A_ITEM | A_GRAVE | A_TO_ARS | A_PDECK | A_BANISH => {
                assert_eq!((z, c as u16, x), (-1, a.arg(), -1));
            }
            A_CHOOSE => assert_eq!((z, c, x), (a.zone() as i16, a.card() as i16, -1)),
            A_PASS | A_ARS_PLAY | A_YES | A_NO => assert_eq!((z, c, x), (-1, -1, -1)),
            _ => assert_eq!((z, c, x as u16), (-1, -1, a.arg())),
        }
        assert!(c < MAX_CARD_ID as i16);
    }
    // 各種類の区間は連続で、ACTION_START の順
    for k in 0..N_KINDS {
        let n = t.iter().filter(|r| r.0 as usize == k).count();
        assert_eq!(n, ACTION_BLOCKS[k]);
        assert_eq!(t[ACTION_START[k]].0 as usize, k);
    }
}

#[test]
fn legal_actions_have_unique_indices() {
    // 無作為の対局の合法手で、異なる行動が同じ番号にならない
    let deck = std::fs::read_to_string("../data/decks/gravy_best_1207.json").unwrap();
    let mut l = ActionList::default();
    for s in 0..30u64 {
        let mut g = Game::new(&Config::from_deck_json(&deck, s).unwrap(), s);
        let mut rng = Rng::new(s ^ 77);
        let mut k = 0;
        while !g.is_over() && k < 3000 {
            g.legal(&mut l);
            let mut idx: Vec<usize> = l.as_slice().iter().map(|a| a.index()).collect();
            idx.sort_unstable();
            idx.dedup();
            assert_eq!(idx.len(), l.len());
            g.step(l.a[rng.below(l.len())]);
            k += 1;
        }
    }
}

#[test]
fn card_table_ids_and_implemented() {
    // v1 の 30 枚の ID は変えない（後ろに足す）
    assert_eq!(GRAVY_BONES_SHIPWRECKED_LOOTER, 1);
    assert_eq!(RICHES_OF_TROPAL_DHANI_YELLOW, 30);
    assert_eq!(N_V1, 30);
    assert!(N_CARDS <= MAX_CARD_ID);
    assert_eq!(N_V11, 59);
    for (i, c) in CARDS.iter().enumerate().skip(1) {
        // v1.1 までのプールは全カードが実装済み。v2（Levia）は実装したものだけ
        assert!(c.implemented || i > N_V11, "{}（v1.1 でプールの全カードが実装済み）", c.id);
        assert_eq!(card_by_id(c.id), Some(i as u8));
        assert_eq!(c.color, if (1..=3).contains(&c.pitch) { c.pitch as u8 } else { 0 });
        assert_eq!(c.pirate, c.class & CL_PIRATE != 0);
        assert_eq!(c.necro, c.class & CL_NECRO != 0);
    }
    // v1.1 の静的な情報の例
    let eye = &CARDS[EYE_OF_OPHIDIA_BLUE as usize];
    assert!(eye.legendary && eye.sub == SUB_GEM && eye.ty == TY_RESOURCE && eye.class == CL_GENERIC);
    assert_eq!(CARDS[TRICORN_OF_SALTWATER_DEATH as usize].sub, SUB_HEAD);
    assert_eq!(CARDS[WAILER_HUMPERDINCK_YELLOW as usize].sub, SUB_ALLY);
    assert!(ALLY_CARDS.contains(&SWABBIE_YELLOW) && EQUIP_CARDS.contains(&CROWN_OF_PROVIDENCE));
}

/// v1.1 でプール（data/pool.txt＋data/pool_v11.txt）の全カードが実装済みになった。未実装の印（CardInfo.implemented が偽）の
/// カードを設定が拒否する仕組み（config.rs implemented_card）は残してあるが、今は偽のカードが無いので、ここでは
/// 「表の全カードが実装済み」「v1.1 のカード・装備を受け付ける」「表に無い名前は拒否する」を確かめる。
#[test]
fn config_accepts_all_pool_cards_and_rejects_unknown() {
    assert!(CARDS.iter().skip(1).take(N_V11).all(|c| c.implemented), "未実装の印のカードが残っている");
    // v2（Levia）の未実装のカードは拒否する（Blasmophet は Talishar のトークンで、デッキに入れるカードではない）
    assert!(!CARDS[BLASMOPHET_THE_SOUL_HARVESTER as usize].implemented);
    let deck = std::fs::read_to_string("../data/decks/gravy_best_1207.json").unwrap();
    assert!(Config::from_deck_json(&deck.replacen("\"deck\": {", "\"deck\": {\"blasmophet_the_soul_harvester\": 1, ", 1), 1).unwrap_err().contains("not implemented"));
    assert!(Config::from_deck_json(&deck, 1).is_ok());
    let v11 = deck.replacen("\"deck\": {", "\"deck\": {\"loot_the_hold_blue\": 1, ", 1);
    assert_ne!(v11, deck, "デッキ JSON の形が想定と違う");
    assert!(Config::from_deck_json(&v11, 1).is_ok());
    let v11_eq = deck.replacen("\"carrion_crown\"", "\"crown_of_providence\"", 1);
    assert_ne!(v11_eq, deck);
    assert!(Config::from_deck_json(&v11_eq, 1).is_ok());
    assert!(Config::from_deck_json(&deck.replacen("\"deck\": {", "\"deck\": {\"no_such_card\": 1, ", 1), 1).unwrap_err().contains("unknown"));
}
