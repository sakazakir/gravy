//! 行動番号（Action::index）・行動の表（action_table）・カード表（implemented）のテスト。

use gravy_engine::cards_gen::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};

#[test]
fn index_roundtrip_and_fixed_layout() {
    // 全カードのビュー: カードの区間はカード ID 0..N_CARDS-1（N_CARDS = 198。v3 で Viserai のプール 87 枚を足した。v2 は 111 で 2852）。
    // 案 2 の前は 128 枚ぶんの固定で 3260
    assert_eq!(N_CARDS, 198);
    assert_eq!(N_ACTIONS, 4940);
    for i in 0..N_ACTIONS {
        let a = Action::from_index(i);
        assert_eq!(a.index(), i, "番号 {i}");
    }
    // README の表と同じ値
    assert_eq!(Action::PASS.index(), 0);
    assert_eq!(Action::with_card(A_HAND, 1).index(), 2);
    assert_eq!(Action::with_card(A_HAND, 110).index(), 111);
    assert_eq!(Action::new(A_EQUIP, 0).index(), 199);
    assert_eq!(Action::with_card(A_ITEM, 0).index(), 207);
    assert_eq!(Action::new(A_ALLY, 0).index(), 405);
    assert_eq!(Action::with_card(A_GRAVE, 0).index(), 437);
    assert_eq!(Action::new(A_ARS_PLAY, 0).index(), 635);
    assert_eq!(Action::with_card(A_TO_ARS, 0).index(), 636);
    assert_eq!(Action::with_card(A_PDECK, 0).index(), 834);
    assert_eq!(Action::new(A_YES, 0).index(), 1032);
    assert_eq!(Action::new(A_NO, 0).index(), 1033);
    assert_eq!(Action::choose(0, 0).index(), 1034);
    assert_eq!(Action::choose(Z_THEIRALLY, 5).index(), 1034 + 7 * 198 + 5);
    assert_eq!(Action::choose(15, 110).index(), 4114);
    assert_eq!(Action::new(A_TARGET, 0).index(), 4202);
    assert_eq!(Action::new(A_BUTTON, 0).index(), 4234);
    assert_eq!(Action::new(A_ORDER, 0).index(), 4242);
    assert_eq!(Action::new(A_EFFECT, 0).index(), 4274);
    assert_eq!(Action::new(A_EFFECT, 63).index(), 4337);
    assert_eq!(Action::new(A_OPT, 0).index(), 4338);
    assert_eq!(Action::new(A_OPT, 7).index(), 4345);
    assert_eq!(Action::alt(1, 0).index(), 4346);
    assert_eq!(Action::alt(1, 110).index(), 4456);
    assert_eq!(Action::alt(3, 110).index(), 4852);
    let a = Action::alt(2, FALLEN_HERALD_YELLOW);
    assert_eq!((a.kind(), a.alt_v(), a.card()), (A_ALT, 2, FALLEN_HERALD_YELLOW));
    // A_CHOOSE の分解
    let a = Action::choose(Z_MYDECK, BACK_ALLEY_BREAKLINE_BLUE);
    assert_eq!((a.kind(), a.zone(), a.card()), (A_CHOOSE, Z_MYDECK, BACK_ALLEY_BREAKLINE_BLUE));
    // 案 6: 引数のカードは 8 ビット（カード ID 250 まで表せる）
    let a = Action::choose(Z_THEIRGRAVE, 250);
    assert_eq!((a.kind(), a.zone(), a.card()), (A_CHOOSE, Z_THEIRGRAVE, 250));
    let a = Action::alt(3, 250);
    assert_eq!((a.kind(), a.alt_v(), a.card()), (A_ALT, 3, 250));
    let a = Action::with_card(A_HAND, 250);
    assert_eq!((a.kind(), a.arg()), (A_HAND, 250));
}

#[test]
fn action_table_matches_index() {
    let t = action_table();
    assert_eq!(t.len(), N_ACTIONS);
    for (i, &(k, z, c, x)) in t.iter().enumerate() {
        let a = Action::from_index(i);
        assert_eq!(k, a.kind());
        match k {
            A_HAND | A_ITEM | A_GRAVE | A_TO_ARS | A_PDECK => {
                assert_eq!((z, c as u16, x), (-1, a.arg(), -1));
            }
            // 番号そのもののゾーン（Levia の許可の選択）: カードの欄は -1、番号は引数（PR #30 レビュー 重大1）
            A_CHOOSE if gravy_engine::view::is_mode_zone(a.zone()) => assert_eq!((z, c, x), (a.zone() as i16, -1, a.card() as i16)),
            A_CHOOSE => assert_eq!((z, c, x), (a.zone() as i16, a.card() as i16, -1)),
            A_ALT => assert_eq!((z, c, x), (-1, a.card() as i16, a.alt_v() as i16)),
            A_PASS | A_ARS_PLAY | A_YES | A_NO => assert_eq!((z, c, x), (-1, -1, -1)),
            _ => assert_eq!((z, c, x as u16), (-1, -1, a.arg())),
        }
        assert!(c < N_CARDS as i16);
    }
    // 各種類の区間は連続で、ACTION_START の順
    for k in 0..N_KINDS {
        let n = t.iter().filter(|r| r.0 as usize == k).count();
        assert_eq!(n, ACTION_BLOCKS[k]);
        assert_eq!(t[ACTION_START[k]].0 as usize, k);
    }
}

/// 小さいビュー（案 2）: 行動番号の往復、区間の大きさ、表のカードの列がローカル番号、ビューに無いカードは「その他」。
#[test]
fn small_view_actions() {
    use gravy_engine::view::CardView;
    let v = CardView::from_ids(&[GRAVY_BONES_SHIPWRECKED_LOOTER, SWABBIE_YELLOW, FALLEN_HERALD_YELLOW]).unwrap();
    let tokens = CARDS.iter().filter(|c| c.ty == TY_TOKEN).count();
    assert!(tokens >= 4);
    assert_eq!(v.n(), 3 + tokens);
    assert_eq!(v.width(), v.n() + 1); // 「その他」
    assert!(!v.is_all() && v.contains(GOLD) && v.contains(SWABBIE_YELLOW) && !v.contains(AVAST_YE_BLUE));
    let cb = v.card_block();
    assert_eq!(v.n_actions(), N_ACTIONS - (N_CARDS - cb) * 24);
    // ローカル番号は ID 順
    let cs = v.cards().to_vec();
    assert!(cs.windows(2).all(|w| w[0] < w[1]));
    for i in 0..v.n_actions() {
        let a = v.from_index(i);
        let t = v.action_table()[i];
        // 「その他」（ローカル番号 = 幅）以外は往復する
        if t.2 != v.width() as i16 {
            assert_eq!(v.index(a), i, "番号 {i}");
        }
    }
    let t = v.action_table();
    let i = v.index(Action::choose(Z_THEIRGRAVE, SWABBIE_YELLOW));
    assert_eq!(t[i], (A_CHOOSE, Z_THEIRGRAVE as i16, v.loc(SWABBIE_YELLOW) as i16, -1));
    // 全カードのビューは今までの番号の関数と同じ
    assert_eq!(CardView::all().index(Action::with_card(A_HAND, 5)), Action::with_card(A_HAND, 5).index());
    assert!(CardView::from_ids(&[N_CARDS as CardId]).is_err());
    assert_eq!(CardView::from_names(&["gravy_bones_shipwrecked_looter"]).unwrap().n(), 1 + tokens);
    // 名前の列（印つき）で同じビューに戻る。「その他」を置かないビュー（カード表が増えた後に古い全カードのビューを作り直す形）
    assert_eq!(CardView::from_names(&v.names()).unwrap(), v);
    assert_eq!(v.names().last().unwrap(), "<other>");
    let all = CardView::all();
    assert_eq!(all.names().last().unwrap(), "<no-other>");
    assert_eq!(CardView::from_names(&all.names()).unwrap(), all);
    let mut nm = all.names();
    nm.retain(|x| x != "avast_ye_blue");
    let no = CardView::from_names(&nm).unwrap();
    assert!(!no.has_other() && !no.is_all() && no.width() == NC_ALL - 1 && no.n_actions() == N_ACTIONS - 24);
    assert_eq!(no.loc(AVAST_YE_BLUE), gravy_engine::view::DROP);
}

const NC_ALL: usize = N_CARDS - 1;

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
    assert!(N_CARDS <= MAX_CARD_ID + 1);
    assert_eq!(N_V11, 59);
    for (i, c) in CARDS.iter().enumerate().skip(1) {
        // v1.1 までのプールは全カードが実装済み。v2（Levia）は実装したものだけ
        assert!(c.implemented || i > N_V11, "{}（v1.1 でプールの全カードが実装済み）", c.id);
        assert_eq!(card_by_id(c.id), Some(i as CardId));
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
    // v2（Levia）の未実装のカードは拒否する（v2 K2: Blasmophet のトークンは実装済みになったので、未実装のカードを表から探す）
    let deck = std::fs::read_to_string("../data/decks/gravy_best_1207.json").unwrap();
    if let Some(c) = CARDS.iter().skip(1).find(|c| !c.implemented) {
        let bad = deck.replacen("\"deck\": {", &format!("\"deck\": {{\"{}\": 1, ", c.id), 1);
        assert!(Config::from_deck_json(&bad, 1).unwrap_err().contains("not implemented"));
    }
    assert!(Config::from_deck_json(&deck, 1).is_ok());
    let v11 = deck.replacen("\"deck\": {", "\"deck\": {\"loot_the_hold_blue\": 1, ", 1);
    assert_ne!(v11, deck, "デッキ JSON の形が想定と違う");
    assert!(Config::from_deck_json(&v11, 1).is_ok());
    let v11_eq = deck.replacen("\"carrion_crown\"", "\"crown_of_providence\"", 1);
    assert_ne!(v11_eq, deck);
    assert!(Config::from_deck_json(&v11_eq, 1).is_ok());
    assert!(Config::from_deck_json(&deck.replacen("\"deck\": {", "\"deck\": {\"no_such_card\": 1, ", 1), 1).unwrap_err().contains("unknown"));
}

#[test]
fn variant_set_counts_classes_per_card() {
    // 同じカードで状態の鍵が違えば 2 組目以降（A_ALT）。同じ鍵は同じ組。別のカードは別に数える
    let mut vs = VariantSet::default();
    assert_eq!(vs.add(5, 100), (0, true));
    assert_eq!(vs.add(5, 100), (0, false));
    assert_eq!(vs.add(6, 100), (0, true));
    assert_eq!(vs.add(5, 200), (1, true));
    assert_eq!(vs.add(5, 300), (2, true));
    assert_eq!(vs.add(5, 200), (1, false));
    let base = Action::choose(11, 5);
    assert_eq!(variant_action(0, 5, base), Some(base));
    assert_eq!(variant_action(2, 5, base), Some(Action::alt(2, 5)));
}

/// カード → モジュール（cards_gen::FAMILY、data/card_family.txt から生成）が、表に置き換える前の各モジュールの `is_mine` の
/// matches!（v11_k2 は is_mine_play ∪ is_mine_trigger。Vigor は K3 が処理するトークンで、前は is_mine に無かった）と同じで、
/// 1 枚のカードが 2 つのモジュールに入っていないこと（入口の match の順番で結果が変わらないこと）。
#[test]
fn card_family_matches_old_is_mine() {
    let old: &[(u8, &[CardId])] = &[
        (FAM_V11_K1, &[LAST_DITCH_EFFORT_BLUE, LOOT_THE_HOLD_BLUE, LOOT_THE_ARSENAL_BLUE, SINK_BELOW_RED, SKELETAL_PUPPETRY_BLUE, CHEATING_SCOUNDREL_RED]),
        (FAM_V11_K2, &[JITTERY_BONES_RED, JITTERY_BONES_YELLOW, RESTLESS_BONES_BLUE, SALTWATER_SWELL_RED, SALTWATER_SWELL_YELLOW, BACK_ALLEY_BREAKLINE_RED, BACK_ALLEY_BREAKLINE_YELLOW, FIDDLERS_GREEN_RED, SEA_LEGS_YELLOW, EYE_OF_OPHIDIA_BLUE]),
        (FAM_V11_K3, &[OYSTEN_HEART_OF_GOLD_YELLOW, WAILER_HUMPERDINCK_YELLOW, SWABBIE_YELLOW, CHOWDER_HEARTY_COOK_YELLOW, MORAY_LE_FAY_YELLOW, LIMPIT_HOP_A_LONG_YELLOW]),
        (FAM_V11_K4, &[SWIFTWATER_SLOOP_RED, SEA_FLOOR_SALVAGE_BLUE, GIVE_NO_QUARTER_BLUE, CROWN_OF_PROVIDENCE, BALANCE_OF_JUSTICE, TRICORN_OF_SALTWATER_DEATH, CROWN_OF_DOMINION]),
        (FAM_LEVIA, &[LEVIA_SHADOWBORN_ABOMINATION, HEXAGORE_THE_DEATH_HYDRA, GAUNTLETS_OF_TYRANNICAL_REX, SAVAGE_SASH, SCABSKIN_LEATHERS, CARRION_HUSK, DREAD_SCREAMER_RED, DREAD_SCREAMER_BLUE, BONEYARD_MARAUDER_RED, ENDLESS_MAW_RED, GRAVELING_GROWL_RED, GRAVELING_GROWL_YELLOW, DIABOLIC_OFFERING_BLUE, WRECKER_ROMP_BLUE, BLOODRUSH_BELLOW_YELLOW, ROCKYARD_RODEO_BLUE, ENGULFING_SHADOWS_YELLOW]),
        (FAM_LEVIA_K1, &[CLEAVE_THE_HEAVENS_RED, CLEAVE_THE_HEAVENS_BLUE, FEEDING_FRENZY_RED, FEEDING_FRENZY_BLUE, RUMBLING_HUNGER_RED, RUMBLING_HUNGER_BLUE, FEASTING_SHADOWBEAST_RED, BECKONING_HUNGER_RED, CONSUMING_LASH_YELLOW, FALLEN_HERALD_YELLOW, BLOOD_HARVEST, MARK_OF_THE_BEAST_YELLOW]),
        (FAM_LEVIA_K2, &[DEADWOOD_RUMBLER_BLUE, BEAST_WITHIN_YELLOW, DOOMSDAY_BLUE, BLASMOPHET_THE_SOUL_HARVESTER, SOUL_HARVEST_BLUE, SHADOWREALM_HORROR_RED, PULL_FROM_BEYOND_BLUE, RITES_OF_NIGHTFALL_BLUE, GOREMASS_SUMMONING_BLUE, BLASMOPHET_THE_INSATIABLE_HUNGER, GATE_TO_IARATHAEL]),
        (FAM_LEVIA_K3, &[HOOVES_OF_THE_SHADOWBEAST, BONESEER_SKULLCAP, SCOWLING_FLESH_BAG, VIGOROUS_SMASHUP_YELLOW, BATTLE_CLEARING_BELLOW_BLUE, CIRCLET_OF_ETERNAL_END, QUICKDODGE_FLEXORS, EXORCISM_RED, BASE_OF_THE_MOUNTAIN, VIOLENT_GUSTO_RED, VIGOR]),
        // v3（Viserai）の土台と基本のカード（data/card_family.txt の [viserai]）
        (FAM_VISERAI, &[VISERAI_THE_FORSAKEN, VISERAI_USURPER, RUNECHANT, REAPING_BLADE, GRASP_OF_THE_ARKNIGHT, FYENDALS_SPRING_TUNIC, FACE_PURGATORY, NULLRUNE_GLOVES, WIDESPREAD_DESTRUCTION_YELLOW, WIDESPREAD_ANNIHILATION_BLUE, WIDESPREAD_RUIN_RED, CULL_RED, DEADWOOD_DIRGE_RED, MURMURING_GLOOMBLADE_RED, MURMURING_GLOOMBLADE_BLUE, VANTOM_WRAITH_RED, VANTOM_WRAITH_BLUE]),
        // v3 担当 B（[viserai_k1]）
        (FAM_VISERAI_K1, &[CULLINGSONG_GLOOMBLADE_RED, DEMONBOUND_GLOOMBLADE_BLUE, DEMONBOUND_GLOOMBLADE_RED, BLOODFRENZY_GLOOMBLADE_BLUE, BLOODFRENZY_GLOOMBLADE_RED, BLOODSONG_GLOOMBLADE_RED, PLUNDERSONG_GLOOMBLADE_RED, SINSPEAKER_GLOOMBLADE_RED, SWARMING_GLOOMVEIL_RED, MORDRED_TIDE_RED, READ_THE_RUNES_RED, REVEL_IN_RUNEBLOOD_RED, MALEFIC_INCANTATION_RED, MALEFIC_INCANTATION_YELLOW, SPELLBLADE_ASSAULT_BLUE, SPELLBLADE_ASSAULT_YELLOW]),
        // v3 担当 C（[viserai_k2]）
        (FAM_VISERAI_K2, &[BECOME_THE_SHADOW_LORD_BLUE, BECOME_THE_ARKNIGHT_BLUE, ARKNIGHT_SHARD_BLUE, ARKNIGHT_DESCENDANCY_BLUE, OPEN_THE_GATE_TO_IARATHAEL_RED, CORRUPT_AND_CONQUER_RED, EMBRACE_URSUR_RED, EMBRACE_URSUR_BLUE, SHADOW_OF_URSUR_BLUE, ENSHRINE_SIN_RED, OTHERWORLDLY_SINS_RED, SOUL_OF_EXISTENCE_PURPLE]),
        // v3 K3（data/card_family.txt の [viserai_k3]）
        (FAM_VISERAI_K3, &[FATE_FORESEEN_RED, LOOKING_FOR_A_SCRAP_RED, LOOKING_FOR_A_SCRAP_YELLOW, LOOKING_FOR_A_SCRAP_BLUE, PULL_FROM_BEYOND_RED, DAM_THE_SHADOWAKE_RED, DAM_THE_SHADOWAKE_YELLOW, PUMMEL_RED, SIGIL_OF_SUFFERING_RED, COMMAND_AND_CONQUER_RED, OVERCROWDED_BLUE]),
        // v3 担当 H（[viserai_h]）
        (FAM_VISERAI_H, &[CALL_FOR_BACKUP_RED, DEEP_RECESSES_OF_EXISTENCE_BLUE, PERMANENT_INTERMENT_BLUE]),
        (FAM_VISERAI_O, &[PAINFUL_PASSAGE_RED]),
        // v3 K5（[viserai_k5]）
        (FAM_VISERAI_K5, &[CONSUMING_STRENGTH_YELLOW, DEPTHS_OF_DESPAIR_BLUE, SOUL_CLEAVER_RED, BECKONING_HUNGER_YELLOW, POUND_OF_FLESH_BLUE, WILD_RIDE_RED, RECKLESS_SWING_BLUE, DYADIC_CARAPACE, SNAPDRAGON_SCALERS, REACH_OF_THE_ABYSS]),
        // v3 担当 G（[viserai_g]）
        (FAM_VISERAI_G, &[USURP_THE_SHADOW_THRONE_BLUE, DIMENXXIONAL_FERRYMAN_BLUE, INVERT_EXISTENCE_BLUE, SUCCUMB_TO_TEMPTATION_YELLOW]),
        // v3 担当 F（[viserai_f]）
        (FAM_VISERAI_F, &[SPELLBOUND_CREEPERS, MACHINATIONS_OF_DOMINION_BLUE, SEVEN_SIN_NEBULA]),
        // v3 担当 J（[viserai_j]）
        (FAM_VISERAI_J, &[SONATA_FANTASMIA_BLUE, RUNEBLOOD_BARRIER_YELLOW]),
        // v3 担当 N（[viserai_n]）
        (FAM_VISERAI_N, &[RUNECHANT_OF_LUST_YELLOW]),
        // v3 担当 I（[viserai_i]）
        (FAM_VISERAI_I, &[SPOILED_SKULL]),
        // v3 担当 L（[viserai_l]）
        (FAM_VISERAI_L, &[CONSUMING_APPETITE_YELLOW, NOURISHING_EMPTINESS_RED, SWING_BIG_RED, QUICKEN]),
        // v3 担当 K（[viserai_k]）
        (FAM_VISERAI_K, &[HAUNTING_RENDITION_RED, SHELTER_FROM_THE_STORM_RED]),
    ];
    let mut want = [FAM_BASE; N_CARDS];
    for &(f, cs) in old {
        for &c in cs {
            assert_eq!(want[c as usize], FAM_BASE, "{} が 2 つのモジュールにある", CARDS[c as usize].id);
            want[c as usize] = f;
        }
    }
    for c in 1..N_CARDS {
        assert_eq!(FAMILY[c], want[c], "{} の family", CARDS[c].id);
    }
    // is_mine は表を引く
    for c in 1..N_CARDS as CardId {
        let f = FAMILY[c as usize];
        assert_eq!(gravy_engine::cards::v11_k1::is_mine(c), f == FAM_V11_K1);
        assert_eq!(gravy_engine::cards::v11_k3::is_mine(c), f == FAM_V11_K3);
        assert_eq!(gravy_engine::cards::v11_k4::is_mine(c), f == FAM_V11_K4);
        assert_eq!(gravy_engine::cards::levia::is_mine(c), f == FAM_LEVIA);
        assert_eq!(gravy_engine::cards::levia_k1::is_mine(c), f == FAM_LEVIA_K1);
        assert_eq!(gravy_engine::cards::levia_k2::is_mine(c), f == FAM_LEVIA_K2);
        assert_eq!(gravy_engine::cards::levia_k3::is_mine(c), f == FAM_LEVIA_K3);
        assert_eq!(gravy_engine::cards::viserai::is_mine(c), f == FAM_VISERAI);
        assert_eq!(gravy_engine::cards::viserai_i::is_mine(c), f == FAM_VISERAI_I);
        // v11_k2 の 2 つは振り分けの中の小分け（どちらもモジュールの中）
        if gravy_engine::cards::v11_k2::is_mine_play(c) || gravy_engine::cards::v11_k2::is_mine_trigger(c) {
            assert_eq!(f, FAM_V11_K2);
        }
    }
    assert_eq!(FAM_NAMES.len(), N_FAM);
}

/// Game.feat（前の Game.v2）: v2 のカード（ID > N_V11）なら何かのビットが立ち、v1・v1.1 のカードは 0（feat != 0 ⇔ 前の v2）。
/// ミラーは 0、Gravy 側が K3 のカードだけなら FT_LEVIA_K3 だけ、Levia のデッキは Levia の処理を全部。
#[test]
fn feat_from_card_families() {
    use gravy_engine::cards::feat_of_card;
    use gravy_engine::game::*;
    for c in 1..=N_V2 as CardId {
        assert_eq!(feat_of_card(c) != 0, c as usize > N_V11, "{}", CARDS[c as usize].id);
    }
    // v3（ID > N_V2）: Viserai のモジュールのカードは FT_VISERAI。まだどのモジュールにも無いカード（未実装）は Blood Debt の印だけ
    for c in (N_V2 + 1) as CardId..N_CARDS as CardId {
        let viserai = matches!(FAMILY[c as usize], FAM_VISERAI | FAM_VISERAI_K1 | FAM_VISERAI_K2 | FAM_VISERAI_K3 | FAM_VISERAI_K4 | FAM_VISERAI_K5 | FAM_VISERAI_F | FAM_VISERAI_G | FAM_VISERAI_H | FAM_VISERAI_I | FAM_VISERAI_L | FAM_VISERAI_K | FAM_VISERAI_J | FAM_VISERAI_N | FAM_VISERAI_O);
        assert_eq!(feat_of_card(c) & FT_VISERAI != 0, viserai, "{}", CARDS[c as usize].id);
        if !viserai {
            assert_eq!(feat_of_card(c) & !FT_BLOOD_DEBT, 0, "{}", CARDS[c as usize].id);
        }
    }
    let rd = |p: &str| std::fs::read_to_string(format!("{}/../data/decks/{p}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let feat = |a: &str, b: &str| Game::new(&Config::from_deck_jsons(&rd(a), &rd(b), 1).unwrap(), 1).feat;
    assert_eq!(feat("gravy_best_1207.json", "mirror_1207/m01.json"), 0);
    assert_eq!(feat("gravy_vs_levia_1207/g01.json", "mirror_1207/m01.json"), FT_LEVIA_K3);
    let all = FT_LEVIA | FT_GRAVE_BANISH | FT_BLOOD_DEBT | FT_LEVIA_K1 | FT_LEVIA_K2;
    assert_eq!(feat("gravy_best_1207.json", "levia_1207/l01.json") & all, all);
}

/// PR #30 レビュー 重大1: Levia の許可の選択（Z_K2_MISC、引数はモードの番号 0..4）は、どのビューでもモードごとに別の番号になる
/// （以前は番号をカード ID として引き、ID 1..3 のカードが無いビューで全部「その他」に重なっていた）。
#[test]
fn mode_zone_distinct_in_small_view() {
    use gravy_engine::cards::levia_k2::Z_K2_MISC;
    use gravy_engine::view::{CardView, N_MODE_ARGS};
    // ID 1..3（Gravy Bones・Carrion Crown・Compass）を含まない v2 のカードだけのビュー
    let ids: Vec<CardId> = ((gravy_engine::cards_gen::N_V11 + 1)..gravy_engine::cards_gen::N_CARDS).map(|c| c as CardId).collect();
    for v in [CardView::from_ids(&ids).unwrap(), CardView::all()] {
        let idx: Vec<usize> = (0..N_MODE_ARGS as CardId).map(|m| v.index(Action::choose(Z_K2_MISC, m))).collect();
        for i in 0..idx.len() {
            for j in 0..i {
                assert_ne!(idx[i], idx[j], "モード {i} と {j} が同じ番号");
            }
            assert_eq!(v.from_index(idx[i]), Action::choose(Z_K2_MISC, i as CardId));
            let (k, z, c, x) = v.action_table_row(idx[i]);
            assert_eq!((k, z, c, x), (A_CHOOSE, Z_K2_MISC as i16, -1, i as i16));
        }
    }
    // 全カードのビューでは以前と同じ番号（カード ID m の位置）
    let all = CardView::all();
    for m in 0..N_MODE_ARGS as CardId {
        assert_eq!(all.index(Action::choose(Z_K2_MISC, m)), all.index(Action::choose(Z_K2_MISC, 0)) + m as usize);
    }
}

/// DZone の裏向きの印が insert・remove・set_down で位置に付いて動くこと（PR #30 レビュー 軽微4）。
#[test]
fn dzone_down_bits_follow_positions() {
    let mut z: DZone<8> = DZone::default();
    z.push(10, false);
    z.push(11, true);
    z.push(12, false);
    z.insert(0, 9, true); // [9d, 10, 11d, 12]
    assert_eq!(z.as_slice(), &[9, 10, 11, 12]);
    assert_eq!(z.down_bits(), 0b0101);
    assert_eq!(z.find_up(11), None);
    assert_eq!(z.count_up(10), 1);
    assert_eq!(z.remove(1), 10); // [9d, 11d, 12]
    assert_eq!(z.down_bits(), 0b011);
    z.set_down(2, true);
    z.set_down(0, false);
    assert_eq!(z.down_bits(), 0b110);
    assert_eq!(z.n_down(), 2);
    z.clear();
    assert_eq!((z.len(), z.down_bits()), (0, 0));
}

/// カード ID は u16（上限 MAX_CARD_ID = 0xFFB）。行動の引数・選択肢の添字・決定キューの引数の 12 ビットの符号化が、
/// 256 以上の ID でも別の欄に漏れず戻ること（tools/gen_cards.py --pad で ID をずらした版の replay と同じ形を単体でも見る）。
#[test]
fn card_id_encodings_12bit() {
    use gravy_engine::game::{dq_card, dq_enc_dest, dq_from, dq_instant, Opt, CTX_EFFECT, CTX_WATERYGRAVE, F_BANISH, F_HAND};
    for c in [1 as CardId, 255, 256, 1027, 0x800, MAX_CARD_ID as CardId] {
        for z in [0u8, 7, 15] {
            let a = Action::choose(z, c);
            assert_eq!((a.kind(), a.zone(), a.card()), (A_CHOOSE, z, c));
        }
        for v in 1..=MAX_ALT {
            let a = Action::alt(v, c);
            assert_eq!((a.kind(), a.alt_v(), a.card()), (A_ALT, v, c));
        }
        let a = Action::with_card(A_HAND, c);
        assert_eq!((a.kind(), a.card(), a.zone()), (A_HAND, c, 0));
        let o = Opt::new(12, c);
        assert_eq!((o.zone(), o.idx()), (12, c));
        for (f, ins) in [(F_HAND, false), (F_BANISH, true)] {
            let p = dq_enc_dest(c, f, ins);
            assert_eq!((dq_card(p), dq_from(p), dq_instant(p)), (c, f, ins));
        }
        assert!(c < CTX_EFFECT && c != CTX_WATERYGRAVE);
    }
    // 誘発の順番の鍵はカード ID の外で、選択肢の添字に収まる
    for k in [gravy_engine::cards::v11_k3::ORDER_KEY_WG, gravy_engine::cards::levia::ORDER_KEY_BD, gravy_engine::cards::levia_k3::ORDER_KEY_INT] {
        assert!(k as usize > MAX_CARD_ID && Opt::new(0, k).idx() == k);
    }
    // 表に無い ID はビューで DROP、表を引く添字は最後の行
    assert_eq!(gravy_engine::view::CardView::all().loc(MAX_CARD_ID as CardId), gravy_engine::view::DROP);
    assert_eq!(tix(MAX_CARD_ID as CardId), gravy_engine::cards_gen::N_CARDS);
}
