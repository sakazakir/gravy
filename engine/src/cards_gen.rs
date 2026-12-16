// 自動生成（tools/gen_cards.py）。手で書き換えない。
// カード ID は tools/gen_cards.py の POOLS の順（data/pool.txt → data/pool_v11.txt → data/pool_levia.txt）に 1 から。0 は「なし」。
// 既存のカードの ID は変えない（新しいカードは後ろに足す）。ID の上限は 250（types::MAX_CARD_ID）。
#![allow(dead_code)]

use crate::types::*;

pub const N_CARDS: usize = 111;
/// v1（data/pool.txt）のカードの数（ID 1..=N_V1）
pub const N_V1: usize = 30;
/// v1.1 までのカードの数（ID 1..=N_V11。v2 = Levia のカードはその後ろ）
pub const N_V11: usize = 59;
pub const GRAVY_BONES_SHIPWRECKED_LOOTER: u8 = 1;
pub const CARRION_CROWN: u8 = 2;
pub const COMPASS_OF_SUNKEN_DEPTHS: u8 = 3;
pub const DEAD_THREADS: u8 = 4;
pub const GOLD_BAITED_HOOK: u8 = 5;
pub const MAGE_MASTER_BOOTS: u8 = 6;
pub const GOLD: u8 = 7;
pub const GOLDKISS_RUM: u8 = 8;
pub const ANKA_DRAG_UNDER_YELLOW: u8 = 9;
pub const AVAST_YE_BLUE: u8 = 10;
pub const BLOOD_IN_THE_WATER_RED: u8 = 11;
pub const CALL_TO_THE_GRAVE_BLUE: u8 = 12;
pub const CHART_THE_HIGH_SEAS_BLUE: u8 = 13;
pub const CHUM_FRIENDLY_FIRST_MATE_YELLOW: u8 = 14;
pub const CONQUEROR_OF_THE_HIGH_SEAS_RED: u8 = 15;
pub const GOLDEN_TIPPLE_BLUE: u8 = 16;
pub const JITTERY_BONES_BLUE: u8 = 17;
pub const MURDEROUS_RABBLE_BLUE: u8 = 18;
pub const PORTSIDE_EXCHANGE_BLUE: u8 = 19;
pub const PRISMATIC_LEYLINE_YELLOW: u8 = 20;
pub const RIGGERMORTIS_YELLOW: u8 = 21;
pub const SALTWATER_SWELL_BLUE: u8 = 22;
pub const SAWBONES_DOCK_HAND_YELLOW: u8 = 23;
pub const SCOOBA_SALTY_SEA_DOG_YELLOW: u8 = 24;
pub const SUNKEN_TREASURE_BLUE: u8 = 25;
pub const TIP_THE_BARKEEP_BLUE: u8 = 26;
pub const FEARLESS_CONFRONTATION_BLUE: u8 = 27;
pub const LOAN_SHARK_YELLOW: u8 = 28;
pub const BACK_ALLEY_BREAKLINE_BLUE: u8 = 29;
pub const RICHES_OF_TROPAL_DHANI_YELLOW: u8 = 30;
pub const LOOT_THE_HOLD_BLUE: u8 = 31;
pub const LAST_DITCH_EFFORT_BLUE: u8 = 32;
pub const SWIFTWATER_SLOOP_RED: u8 = 33;
pub const EYE_OF_OPHIDIA_BLUE: u8 = 34;
pub const OYSTEN_HEART_OF_GOLD_YELLOW: u8 = 35;
pub const WAILER_HUMPERDINCK_YELLOW: u8 = 36;
pub const FIDDLERS_GREEN_RED: u8 = 37;
pub const SWABBIE_YELLOW: u8 = 38;
pub const SINK_BELOW_RED: u8 = 39;
pub const SEA_FLOOR_SALVAGE_BLUE: u8 = 40;
pub const CHEATING_SCOUNDREL_RED: u8 = 41;
pub const SEA_LEGS_YELLOW: u8 = 42;
pub const CHOWDER_HEARTY_COOK_YELLOW: u8 = 43;
pub const SKELETAL_PUPPETRY_BLUE: u8 = 44;
pub const LOOT_THE_ARSENAL_BLUE: u8 = 45;
pub const GIVE_NO_QUARTER_BLUE: u8 = 46;
pub const MORAY_LE_FAY_YELLOW: u8 = 47;
pub const LIMPIT_HOP_A_LONG_YELLOW: u8 = 48;
pub const RESTLESS_BONES_BLUE: u8 = 49;
pub const SALTWATER_SWELL_RED: u8 = 50;
pub const SALTWATER_SWELL_YELLOW: u8 = 51;
pub const JITTERY_BONES_RED: u8 = 52;
pub const JITTERY_BONES_YELLOW: u8 = 53;
pub const BACK_ALLEY_BREAKLINE_RED: u8 = 54;
pub const BACK_ALLEY_BREAKLINE_YELLOW: u8 = 55;
pub const CROWN_OF_PROVIDENCE: u8 = 56;
pub const BALANCE_OF_JUSTICE: u8 = 57;
pub const TRICORN_OF_SALTWATER_DEATH: u8 = 58;
pub const CROWN_OF_DOMINION: u8 = 59;
pub const CLEAVE_THE_HEAVENS_RED: u8 = 60;
pub const FEEDING_FRENZY_RED: u8 = 61;
pub const LEVIA_SHADOWBORN_ABOMINATION: u8 = 62;
pub const DREAD_SCREAMER_RED: u8 = 63;
pub const RUMBLING_HUNGER_RED: u8 = 64;
pub const SHADOWREALM_HORROR_RED: u8 = 65;
pub const ROCKYARD_RODEO_BLUE: u8 = 66;
pub const WRECKER_ROMP_BLUE: u8 = 67;
pub const HEXAGORE_THE_DEATH_HYDRA: u8 = 68;
pub const DEADWOOD_RUMBLER_BLUE: u8 = 69;
pub const BLOOD_HARVEST: u8 = 70;
pub const SOUL_HARVEST_BLUE: u8 = 71;
pub const GAUNTLETS_OF_TYRANNICAL_REX: u8 = 72;
pub const FALLEN_HERALD_YELLOW: u8 = 73;
pub const CLEAVE_THE_HEAVENS_BLUE: u8 = 74;
pub const DIABOLIC_OFFERING_BLUE: u8 = 75;
pub const BLOODRUSH_BELLOW_YELLOW: u8 = 76;
pub const ENDLESS_MAW_RED: u8 = 77;
pub const DOOMSDAY_BLUE: u8 = 78;
pub const BEAST_WITHIN_YELLOW: u8 = 79;
pub const PULL_FROM_BEYOND_BLUE: u8 = 80;
pub const GRAVELING_GROWL_RED: u8 = 81;
pub const DREAD_SCREAMER_BLUE: u8 = 82;
pub const BONEYARD_MARAUDER_RED: u8 = 83;
pub const SCABSKIN_LEATHERS: u8 = 84;
pub const CARRION_HUSK: u8 = 85;
pub const RITES_OF_NIGHTFALL_BLUE: u8 = 86;
pub const ENGULFING_SHADOWS_YELLOW: u8 = 87;
pub const GOREMASS_SUMMONING_BLUE: u8 = 88;
pub const SAVAGE_SASH: u8 = 89;
pub const GRAVELING_GROWL_YELLOW: u8 = 90;
pub const HOOVES_OF_THE_SHADOWBEAST: u8 = 91;
pub const BONESEER_SKULLCAP: u8 = 92;
pub const MARK_OF_THE_BEAST_YELLOW: u8 = 93;
pub const FEASTING_SHADOWBEAST_RED: u8 = 94;
pub const FEEDING_FRENZY_BLUE: u8 = 95;
pub const VIGOROUS_SMASHUP_YELLOW: u8 = 96;
pub const RUMBLING_HUNGER_BLUE: u8 = 97;
pub const SCOWLING_FLESH_BAG: u8 = 98;
pub const BECKONING_HUNGER_RED: u8 = 99;
pub const BATTLE_CLEARING_BELLOW_BLUE: u8 = 100;
pub const CONSUMING_LASH_YELLOW: u8 = 101;
pub const BLASMOPHET_THE_SOUL_HARVESTER: u8 = 102;
pub const CIRCLET_OF_ETERNAL_END: u8 = 103;
pub const QUICKDODGE_FLEXORS: u8 = 104;
pub const EXORCISM_RED: u8 = 105;
pub const BASE_OF_THE_MOUNTAIN: u8 = 106;
pub const VIOLENT_GUSTO_RED: u8 = 107;
pub const BLASMOPHET_THE_INSATIABLE_HUNGER: u8 = 108;
pub const GATE_TO_IARATHAEL: u8 = 109;
pub const VIGOR: u8 = 110;

/// カードの処理のモジュール（FAMILY。data/card_family.txt の節の順。base = engine/src/cards/mod.rs が直接書くカード）
pub const FAM_BASE: u8 = 0;
pub const FAM_V11_K1: u8 = 1;
pub const FAM_V11_K2: u8 = 2;
pub const FAM_V11_K3: u8 = 3;
pub const FAM_V11_K4: u8 = 4;
pub const FAM_LEVIA: u8 = 5;
pub const FAM_LEVIA_K1: u8 = 6;
pub const FAM_LEVIA_K2: u8 = 7;
pub const FAM_LEVIA_K3: u8 = 8;
pub const N_FAM: usize = 9;
pub const FAM_NAMES: [&str; N_FAM] = ["base", "v11_k1", "v11_k2", "v11_k3", "v11_k4", "levia", "levia_k1", "levia_k2", "levia_k3"];

pub static CARDS: [CardInfo; N_CARDS] = [
    CardInfo { id: "", name: "", ty: 0, sub: 0, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: 0, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: false },
    CardInfo { id: "gravy_bones_shipwrecked_looter", name: "Gravy Bones, Shipwrecked Looter", ty: TY_HERO, sub: SUB_NONE, pirate: true, necro: true, cost: -1, pitch: 0, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 40, color: 0, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "carrion_crown", name: "Carrion Crown", ty: TY_EQUIP, sub: SUB_HEAD, pirate: false, necro: true, cost: -1, pitch: 0, power: 0, block: 2, go_again: true, watery_grave: false, high_tide: false, blade_break: true, battleworn: false, ally_health: 0, color: 0, class: CL_NECRO, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "compass_of_sunken_depths", name: "Compass of Sunken Depths", ty: TY_EQUIP, sub: SUB_OFFHAND, pirate: true, necro: true, cost: -1, pitch: 0, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "dead_threads", name: "Dead Threads", ty: TY_EQUIP, sub: SUB_CHEST, pirate: false, necro: true, cost: -1, pitch: 0, power: 0, block: 1, go_again: false, watery_grave: false, high_tide: false, blade_break: true, battleworn: false, ally_health: 0, color: 0, class: CL_NECRO, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "gold_baited_hook", name: "Gold-Baited Hook", ty: TY_EQUIP, sub: SUB_ARMS, pirate: true, necro: false, cost: -1, pitch: 0, power: 0, block: 1, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: true, ally_health: 0, color: 0, class: CL_PIRATE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "mage_master_boots", name: "Mage Master Boots", ty: TY_EQUIP, sub: SUB_LEGS, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 0, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "gold", name: "Gold", ty: TY_TOKEN, sub: SUB_ITEM, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: -1, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "goldkiss_rum", name: "Goldkiss Rum", ty: TY_TOKEN, sub: SUB_ITEM, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "anka_drag_under_yellow", name: "Anka, Drag Under", ty: TY_ACTION, sub: SUB_ALLY, pirate: true, necro: true, cost: 2, pitch: 2, power: 5, block: -1, go_again: false, watery_grave: true, high_tide: false, blade_break: false, battleworn: false, ally_health: 3, color: 2, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "avast_ye_blue", name: "Avast Ye!", ty: TY_ACTION, sub: SUB_NONE, pirate: true, necro: true, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "blood_in_the_water_red", name: "Blood in the Water", ty: TY_DR, sub: SUB_NONE, pirate: true, necro: true, cost: 0, pitch: 1, power: 0, block: 4, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "call_to_the_grave_blue", name: "Call to the Grave", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 3, power: 0, block: 2, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "chart_the_high_seas_blue", name: "Chart the High Seas", ty: TY_ACTION, sub: SUB_NONE, pirate: true, necro: true, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "chum_friendly_first_mate_yellow", name: "Chum, Friendly First Mate", ty: TY_ACTION, sub: SUB_ALLY, pirate: true, necro: true, cost: 4, pitch: 2, power: 4, block: -1, go_again: false, watery_grave: true, high_tide: false, blade_break: false, battleworn: false, ally_health: 6, color: 2, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "conqueror_of_the_high_seas_red", name: "Conqueror of the High Seas", ty: TY_ATTACK, sub: SUB_NONE, pirate: true, necro: false, cost: 4, pitch: 1, power: 7, block: 3, go_again: false, watery_grave: false, high_tide: true, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_PIRATE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "golden_tipple_blue", name: "Golden Tipple", ty: TY_ATTACK, sub: SUB_NONE, pirate: true, necro: false, cost: 1, pitch: 3, power: 1, block: 2, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "jittery_bones_blue", name: "Jittery Bones", ty: TY_ATTACK, sub: SUB_NONE, pirate: true, necro: true, cost: 0, pitch: 3, power: 2, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "murderous_rabble_blue", name: "Murderous Rabble", ty: TY_ATTACK, sub: SUB_NONE, pirate: true, necro: false, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "portside_exchange_blue", name: "Portside Exchange", ty: TY_ACTION, sub: SUB_NONE, pirate: true, necro: false, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "prismatic_leyline_yellow", name: "Prismatic Leyline", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 2, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "riggermortis_yellow", name: "Riggermortis", ty: TY_ACTION, sub: SUB_ALLY, pirate: true, necro: true, cost: 1, pitch: 2, power: 6, block: -1, go_again: false, watery_grave: true, high_tide: false, blade_break: false, battleworn: false, ally_health: 1, color: 2, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "saltwater_swell_blue", name: "Saltwater Swell", ty: TY_ATTACK, sub: SUB_NONE, pirate: true, necro: false, cost: 1, pitch: 3, power: 1, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "sawbones_dock_hand_yellow", name: "Sawbones, Dock Hand", ty: TY_ACTION, sub: SUB_ALLY, pirate: true, necro: true, cost: 2, pitch: 2, power: 6, block: -1, go_again: false, watery_grave: true, high_tide: false, blade_break: false, battleworn: false, ally_health: 2, color: 2, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "scooba_salty_sea_dog_yellow", name: "Scooba, Salty Sea Dog", ty: TY_ACTION, sub: SUB_ALLY, pirate: true, necro: true, cost: 0, pitch: 2, power: 4, block: -1, go_again: false, watery_grave: true, high_tide: false, blade_break: false, battleworn: false, ally_health: 4, color: 2, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "sunken_treasure_blue", name: "Sunken Treasure", ty: TY_BLOCK, sub: SUB_NONE, pirate: true, necro: false, cost: -1, pitch: 3, power: 0, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "tip_the_barkeep_blue", name: "Tip the Barkeep", ty: TY_ACTION, sub: SUB_NONE, pirate: true, necro: false, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "fearless_confrontation_blue", name: "Fearless Confrontation", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 3, pitch: 3, power: 5, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "loan_shark_yellow", name: "Loan Shark", ty: TY_ACTION, sub: SUB_AURA, pirate: true, necro: false, cost: 0, pitch: 2, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_PIRATE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "back_alley_breakline_blue", name: "Back Alley Breakline", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 1, pitch: 3, power: 3, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "riches_of_tropal_dhani_yellow", name: "Riches of Trōpal-Dhani", ty: TY_RESOURCE, sub: SUB_GEM, pirate: false, necro: false, cost: -1, pitch: 2, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_GENERIC, legendary: true, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "loot_the_hold_blue", name: "Loot the Hold", ty: TY_ACTION, sub: SUB_NONE, pirate: true, necro: true, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "last_ditch_effort_blue", name: "Last Ditch Effort", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 3, pitch: 3, power: 4, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "swiftwater_sloop_red", name: "Swiftwater Sloop", ty: TY_ATTACK, sub: SUB_NONE, pirate: true, necro: false, cost: 2, pitch: 1, power: 6, block: 2, go_again: false, watery_grave: false, high_tide: true, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_PIRATE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "eye_of_ophidia_blue", name: "Eye of Ophidia", ty: TY_RESOURCE, sub: SUB_GEM, pirate: false, necro: false, cost: -1, pitch: 3, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_GENERIC, legendary: true, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "oysten_heart_of_gold_yellow", name: "Oysten, Heart of Gold", ty: TY_ACTION, sub: SUB_ALLY, pirate: true, necro: true, cost: 0, pitch: 2, power: 3, block: -1, go_again: false, watery_grave: true, high_tide: false, blade_break: false, battleworn: false, ally_health: 1, color: 2, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "wailer_humperdinck_yellow", name: "Wailer Humperdinck", ty: TY_ACTION, sub: SUB_ALLY, pirate: true, necro: true, cost: 6, pitch: 2, power: 11, block: -1, go_again: false, watery_grave: true, high_tide: false, blade_break: false, battleworn: false, ally_health: 7, color: 2, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "fiddlers_green_red", name: "Fiddler's Green", ty: TY_BLOCK, sub: SUB_NONE, pirate: false, necro: false, cost: -1, pitch: 1, power: 0, block: 1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "swabbie_yellow", name: "Swabbie", ty: TY_ACTION, sub: SUB_ALLY, pirate: true, necro: true, cost: 3, pitch: 2, power: 7, block: -1, go_again: false, watery_grave: true, high_tide: false, blade_break: false, battleworn: false, ally_health: 3, color: 2, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "sink_below_red", name: "Sink Below", ty: TY_DR, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 1, power: 0, block: 4, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "sea_floor_salvage_blue", name: "Sea Floor Salvage", ty: TY_ACTION, sub: SUB_NONE, pirate: true, necro: false, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "cheating_scoundrel_red", name: "Cheating Scoundrel", ty: TY_ACTION, sub: SUB_NONE, pirate: true, necro: false, cost: 0, pitch: 1, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_PIRATE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "sea_legs_yellow", name: "Sea Legs", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 3, pitch: 2, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "chowder_hearty_cook_yellow", name: "Chowder, Hearty Cook", ty: TY_ACTION, sub: SUB_ALLY, pirate: true, necro: true, cost: 3, pitch: 2, power: 3, block: -1, go_again: false, watery_grave: true, high_tide: false, blade_break: false, battleworn: false, ally_health: 3, color: 2, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "skeletal_puppetry_blue", name: "Skeletal Puppetry", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: true, cost: 2, pitch: 3, power: 0, block: 2, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_NECRO, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "loot_the_arsenal_blue", name: "Loot the Arsenal", ty: TY_ACTION, sub: SUB_NONE, pirate: true, necro: true, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "give_no_quarter_blue", name: "Give No Quarter", ty: TY_ACTION, sub: SUB_NONE, pirate: true, necro: true, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "moray_le_fay_yellow", name: "Moray le Fay", ty: TY_ACTION, sub: SUB_ALLY, pirate: true, necro: true, cost: 0, pitch: 2, power: 0, block: -1, go_again: false, watery_grave: true, high_tide: false, blade_break: false, battleworn: false, ally_health: 3, color: 2, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "limpit_hop_a_long_yellow", name: "Limpit, Hop-a-long", ty: TY_ACTION, sub: SUB_ALLY, pirate: true, necro: true, cost: 0, pitch: 2, power: 2, block: -1, go_again: false, watery_grave: true, high_tide: false, blade_break: false, battleworn: false, ally_health: 1, color: 2, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "restless_bones_blue", name: "Restless Bones", ty: TY_ATTACK, sub: SUB_NONE, pirate: true, necro: true, cost: 2, pitch: 3, power: 4, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "saltwater_swell_red", name: "Saltwater Swell", ty: TY_ATTACK, sub: SUB_NONE, pirate: true, necro: false, cost: 1, pitch: 1, power: 3, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_PIRATE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "saltwater_swell_yellow", name: "Saltwater Swell", ty: TY_ATTACK, sub: SUB_NONE, pirate: true, necro: false, cost: 1, pitch: 2, power: 2, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_PIRATE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "jittery_bones_red", name: "Jittery Bones", ty: TY_ATTACK, sub: SUB_NONE, pirate: true, necro: true, cost: 0, pitch: 1, power: 4, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "jittery_bones_yellow", name: "Jittery Bones", ty: TY_ATTACK, sub: SUB_NONE, pirate: true, necro: true, cost: 0, pitch: 2, power: 3, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "back_alley_breakline_red", name: "Back Alley Breakline", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 1, pitch: 1, power: 5, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "back_alley_breakline_yellow", name: "Back Alley Breakline", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 1, pitch: 2, power: 4, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "crown_of_providence", name: "Crown of Providence", ty: TY_EQUIP, sub: SUB_HEAD, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: true, battleworn: false, ally_health: 0, color: 0, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "balance_of_justice", name: "Balance of Justice", ty: TY_EQUIP, sub: SUB_HEAD, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "tricorn_of_saltwater_death", name: "Tricorn of Saltwater Death", ty: TY_EQUIP, sub: SUB_HEAD, pirate: true, necro: true, cost: -1, pitch: 0, power: 0, block: 1, go_again: false, watery_grave: false, high_tide: false, blade_break: true, battleworn: false, ally_health: 0, color: 0, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "crown_of_dominion", name: "Crown of Dominion", ty: TY_EQUIP, sub: SUB_HEAD, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "cleave_the_heavens_red", name: "Cleave the Heavens", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 1, power: 6, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_BRUTE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "feeding_frenzy_red", name: "Feeding Frenzy", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 1, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_BRUTE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "levia_shadowborn_abomination", name: "Levia, Shadowborn Abomination", ty: TY_HERO, sub: SUB_NONE, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 40, color: 0, class: CL_BRUTE, legendary: false, temper: false, blood_debt: false, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "dread_screamer_red", name: "Dread Screamer", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 1, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_BRUTE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "rumbling_hunger_red", name: "Rumbling Hunger", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 1, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_BRUTE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "shadowrealm_horror_red", name: "Shadowrealm Horror", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 1, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_BRUTE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "rockyard_rodeo_blue", name: "Rockyard Rodeo", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 3, pitch: 3, power: 0, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "wrecker_romp_blue", name: "Wrecker Romp", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 3, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_BRUTE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "hexagore_the_death_hydra", name: "Hexagore, the Death Hydra", ty: TY_WEAPON, sub: SUB_FLAIL, pirate: false, necro: false, cost: -1, pitch: 0, power: 6, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_BRUTE, legendary: false, temper: false, blood_debt: false, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "deadwood_rumbler_blue", name: "Deadwood Rumbler", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 3, pitch: 3, power: 6, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_BRUTE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "blood_harvest", name: "Blood Harvest", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 3, pitch: 0, power: 6, block: 0, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_BRUTE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "soul_harvest_blue", name: "Soul Harvest", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 6, pitch: 3, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: 0, legendary: true, temper: false, blood_debt: false, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "gauntlets_of_tyrannical_rex", name: "Gauntlets of Tyrannical Rex", ty: TY_EQUIP, sub: SUB_ARMS, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 2, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_BRUTE, legendary: false, temper: true, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "fallen_herald_yellow", name: "Fallen Herald", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 2, power: 6, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: 0, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "cleave_the_heavens_blue", name: "Cleave the Heavens", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 3, power: 4, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_BRUTE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "diabolic_offering_blue", name: "Diabolic Offering", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 1, pitch: 3, power: 0, block: 0, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_BRUTE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "bloodrush_bellow_yellow", name: "Bloodrush Bellow", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: false, cost: 1, pitch: 2, power: 0, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_BRUTE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "endless_maw_red", name: "Endless Maw", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 3, pitch: 1, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_BRUTE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "doomsday_blue", name: "Doomsday", ty: TY_INSTANT, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 3, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: 0, legendary: true, temper: false, blood_debt: false, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "beast_within_yellow", name: "Beast Within", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 3, pitch: 2, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_BRUTE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "pull_from_beyond_blue", name: "Pull from Beyond", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: 0, legendary: false, temper: false, blood_debt: false, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "graveling_growl_red", name: "Graveling Growl", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 1, pitch: 1, power: 7, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_BRUTE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "dread_screamer_blue", name: "Dread Screamer", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 3, power: 4, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_BRUTE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "boneyard_marauder_red", name: "Boneyard Marauder", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 1, pitch: 1, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_BRUTE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "scabskin_leathers", name: "Scabskin Leathers", ty: TY_EQUIP, sub: SUB_LEGS, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: true, ally_health: 0, color: 0, class: CL_BRUTE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "carrion_husk", name: "Carrion Husk", ty: TY_EQUIP, sub: SUB_CHEST, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 6, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: 0, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "rites_of_nightfall_blue", name: "Rites of Nightfall", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: false, cost: 1, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: 0, legendary: false, temper: false, blood_debt: false, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "engulfing_shadows_yellow", name: "Engulfing Shadows", ty: TY_DR, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 2, power: 0, block: 4, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: 0, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "goremass_summoning_blue", name: "Goremass Summoning", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_BRUTE, legendary: false, temper: false, blood_debt: false, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "savage_sash", name: "Savage Sash", ty: TY_EQUIP, sub: SUB_CHEST, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 2, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_BRUTE, legendary: false, temper: true, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "graveling_growl_yellow", name: "Graveling Growl", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 1, pitch: 2, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_BRUTE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "hooves_of_the_shadowbeast", name: "Hooves of the Shadowbeast", ty: TY_EQUIP, sub: SUB_LEGS, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: true, ally_health: 0, color: 0, class: CL_BRUTE, legendary: false, temper: false, blood_debt: false, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "boneseer_skullcap", name: "Boneseer Skullcap", ty: TY_EQUIP, sub: SUB_HEAD, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_BRUTE, legendary: false, temper: true, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "mark_of_the_beast_yellow", name: "Mark of the Beast", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 2, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_BRUTE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "feasting_shadowbeast_red", name: "Feasting Shadowbeast", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 1, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_BRUTE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "feeding_frenzy_blue", name: "Feeding Frenzy", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 3, power: 4, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_BRUTE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "vigorous_smashup_yellow", name: "Vigorous Smashup", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 3, pitch: 2, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_BRUTE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "rumbling_hunger_blue", name: "Rumbling Hunger", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 3, power: 4, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_BRUTE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "scowling_flesh_bag", name: "Scowling Flesh Bag", ty: TY_EQUIP, sub: SUB_HEAD, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: true, battleworn: false, ally_health: 0, color: 0, class: CL_BRUTE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "beckoning_hunger_red", name: "Beckoning Hunger", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 3, pitch: 1, power: 7, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_BRUTE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "battle_clearing_bellow_blue", name: "Battle Clearing Bellow", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: false, cost: 3, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_BRUTE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "consuming_lash_yellow", name: "Consuming Lash", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 2, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_BRUTE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "blasmophet_the_soul_harvester", name: "Blasmophet, the Soul Harvester", ty: TY_TOKEN, sub: SUB_ALLY, pirate: false, necro: false, cost: -1, pitch: 0, power: 6, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 6, color: 0, class: 0, legendary: false, temper: false, blood_debt: false, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "circlet_of_eternal_end", name: "Circlet of Eternal End", ty: TY_EQUIP, sub: SUB_HEAD, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: true, battleworn: false, ally_health: 0, color: 0, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "quickdodge_flexors", name: "Quickdodge Flexors", ty: TY_EQUIP, sub: SUB_LEGS, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 0, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "exorcism_red", name: "Exorcism", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: false, cost: 1, pitch: 1, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "base_of_the_mountain", name: "Base of the Mountain", ty: TY_EQUIP, sub: SUB_LEGS, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 0, go_again: false, watery_grave: false, high_tide: false, blade_break: true, battleworn: false, ally_health: 0, color: 0, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "violent_gusto_red", name: "Violent Gusto", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 1, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "blasmophet_the_insatiable_hunger", name: "Blasmophet, the Insatiable Hunger", ty: TY_TOKEN, sub: SUB_ALLY, pirate: false, necro: false, cost: -1, pitch: 0, power: 6, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 6, color: 0, class: 0, legendary: false, temper: false, blood_debt: false, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "gate_to_iarathael", name: "Gate to i'Arathael", ty: TY_TOKEN, sub: SUB_AURA, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: 0, legendary: false, temper: false, blood_debt: false, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "vigor", name: "Vigor", ty: TY_TOKEN, sub: SUB_AURA, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
];

/// カード ID → 処理のモジュール（FAM_*）。u8 の全部（256）ぶんの表で、添字はカード ID そのもの（`game::family`。境界の確認が要らない）。
pub static FAMILY: [u8; 256] = [
    FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE,
    FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE,
    FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE,
    FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_V11_K1,
    FAM_V11_K1, FAM_V11_K4, FAM_V11_K2, FAM_V11_K3, FAM_V11_K3, FAM_V11_K2, FAM_V11_K3, FAM_V11_K1,
    FAM_V11_K4, FAM_V11_K1, FAM_V11_K2, FAM_V11_K3, FAM_V11_K1, FAM_V11_K1, FAM_V11_K4, FAM_V11_K3,
    FAM_V11_K3, FAM_V11_K2, FAM_V11_K2, FAM_V11_K2, FAM_V11_K2, FAM_V11_K2, FAM_V11_K2, FAM_V11_K2,
    FAM_V11_K4, FAM_V11_K4, FAM_V11_K4, FAM_V11_K4, FAM_LEVIA_K1, FAM_LEVIA_K1, FAM_LEVIA, FAM_LEVIA,
    FAM_LEVIA_K1, FAM_LEVIA_K2, FAM_LEVIA, FAM_LEVIA, FAM_LEVIA, FAM_LEVIA_K2, FAM_LEVIA_K1, FAM_LEVIA_K2,
    FAM_LEVIA, FAM_LEVIA_K1, FAM_LEVIA_K1, FAM_LEVIA, FAM_LEVIA, FAM_LEVIA, FAM_LEVIA_K2, FAM_LEVIA_K2,
    FAM_LEVIA_K2, FAM_LEVIA, FAM_LEVIA, FAM_LEVIA, FAM_LEVIA, FAM_LEVIA, FAM_LEVIA_K2, FAM_LEVIA,
    FAM_LEVIA_K2, FAM_LEVIA, FAM_LEVIA, FAM_LEVIA_K3, FAM_LEVIA_K3, FAM_LEVIA_K1, FAM_LEVIA_K1, FAM_LEVIA_K1,
    FAM_LEVIA_K3, FAM_LEVIA_K1, FAM_LEVIA_K3, FAM_LEVIA_K1, FAM_LEVIA_K3, FAM_LEVIA_K1, FAM_LEVIA_K2, FAM_LEVIA_K3,
    FAM_LEVIA_K3, FAM_LEVIA_K3, FAM_LEVIA_K3, FAM_LEVIA_K3, FAM_LEVIA_K2, FAM_LEVIA_K2, FAM_LEVIA_K3, FAM_BASE,
    FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE,
    FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE,
    FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE,
    FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE,
    FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE,
    FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE,
    FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE,
    FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE,
    FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE,
    FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE,
    FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE,
    FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE,
    FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE,
    FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE,
    FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE,
    FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE,
    FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE,
    FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE, FAM_BASE,
];

/// 表にある Ally のカード（ID 順）。観測の Ally の one-hot の並び。
pub const ALLY_CARDS: [u8; 13] = [ANKA_DRAG_UNDER_YELLOW, CHUM_FRIENDLY_FIRST_MATE_YELLOW, RIGGERMORTIS_YELLOW, SAWBONES_DOCK_HAND_YELLOW, SCOOBA_SALTY_SEA_DOG_YELLOW, OYSTEN_HEART_OF_GOLD_YELLOW, WAILER_HUMPERDINCK_YELLOW, SWABBIE_YELLOW, CHOWDER_HEARTY_COOK_YELLOW, MORAY_LE_FAY_YELLOW, LIMPIT_HOP_A_LONG_YELLOW, BLASMOPHET_THE_SOUL_HARVESTER, BLASMOPHET_THE_INSATIABLE_HUNGER];
/// 表にあるヒーロー・武器・装備のカード（ID 順）。観測の装備スロットの one-hot の並び。
pub const EQUIP_CARDS: [u8; 22] = [GRAVY_BONES_SHIPWRECKED_LOOTER, CARRION_CROWN, COMPASS_OF_SUNKEN_DEPTHS, DEAD_THREADS, GOLD_BAITED_HOOK, MAGE_MASTER_BOOTS, CROWN_OF_PROVIDENCE, BALANCE_OF_JUSTICE, TRICORN_OF_SALTWATER_DEATH, CROWN_OF_DOMINION, LEVIA_SHADOWBORN_ABOMINATION, HEXAGORE_THE_DEATH_HYDRA, GAUNTLETS_OF_TYRANNICAL_REX, SCABSKIN_LEATHERS, CARRION_HUSK, SAVAGE_SASH, HOOVES_OF_THE_SHADOWBEAST, BONESEER_SKULLCAP, SCOWLING_FLESH_BAG, CIRCLET_OF_ETERNAL_END, QUICKDODGE_FLEXORS, BASE_OF_THE_MOUNTAIN];

/// Talishar の文字列 ID からカード ID を引く（設定・照合用。対局の経路では使わない）。
pub fn card_by_id(s: &str) -> Option<u8> {
    match s {
        "gravy_bones_shipwrecked_looter" => Some(1),
        "carrion_crown" => Some(2),
        "compass_of_sunken_depths" => Some(3),
        "dead_threads" => Some(4),
        "gold_baited_hook" => Some(5),
        "mage_master_boots" => Some(6),
        "gold" => Some(7),
        "goldkiss_rum" => Some(8),
        "anka_drag_under_yellow" => Some(9),
        "avast_ye_blue" => Some(10),
        "blood_in_the_water_red" => Some(11),
        "call_to_the_grave_blue" => Some(12),
        "chart_the_high_seas_blue" => Some(13),
        "chum_friendly_first_mate_yellow" => Some(14),
        "conqueror_of_the_high_seas_red" => Some(15),
        "golden_tipple_blue" => Some(16),
        "jittery_bones_blue" => Some(17),
        "murderous_rabble_blue" => Some(18),
        "portside_exchange_blue" => Some(19),
        "prismatic_leyline_yellow" => Some(20),
        "riggermortis_yellow" => Some(21),
        "saltwater_swell_blue" => Some(22),
        "sawbones_dock_hand_yellow" => Some(23),
        "scooba_salty_sea_dog_yellow" => Some(24),
        "sunken_treasure_blue" => Some(25),
        "tip_the_barkeep_blue" => Some(26),
        "fearless_confrontation_blue" => Some(27),
        "loan_shark_yellow" => Some(28),
        "back_alley_breakline_blue" => Some(29),
        "riches_of_tropal_dhani_yellow" => Some(30),
        "loot_the_hold_blue" => Some(31),
        "last_ditch_effort_blue" => Some(32),
        "swiftwater_sloop_red" => Some(33),
        "eye_of_ophidia_blue" => Some(34),
        "oysten_heart_of_gold_yellow" => Some(35),
        "wailer_humperdinck_yellow" => Some(36),
        "fiddlers_green_red" => Some(37),
        "swabbie_yellow" => Some(38),
        "sink_below_red" => Some(39),
        "sea_floor_salvage_blue" => Some(40),
        "cheating_scoundrel_red" => Some(41),
        "sea_legs_yellow" => Some(42),
        "chowder_hearty_cook_yellow" => Some(43),
        "skeletal_puppetry_blue" => Some(44),
        "loot_the_arsenal_blue" => Some(45),
        "give_no_quarter_blue" => Some(46),
        "moray_le_fay_yellow" => Some(47),
        "limpit_hop_a_long_yellow" => Some(48),
        "restless_bones_blue" => Some(49),
        "saltwater_swell_red" => Some(50),
        "saltwater_swell_yellow" => Some(51),
        "jittery_bones_red" => Some(52),
        "jittery_bones_yellow" => Some(53),
        "back_alley_breakline_red" => Some(54),
        "back_alley_breakline_yellow" => Some(55),
        "crown_of_providence" => Some(56),
        "balance_of_justice" => Some(57),
        "tricorn_of_saltwater_death" => Some(58),
        "crown_of_dominion" => Some(59),
        "cleave_the_heavens_red" => Some(60),
        "feeding_frenzy_red" => Some(61),
        "levia_shadowborn_abomination" => Some(62),
        "dread_screamer_red" => Some(63),
        "rumbling_hunger_red" => Some(64),
        "shadowrealm_horror_red" => Some(65),
        "rockyard_rodeo_blue" => Some(66),
        "wrecker_romp_blue" => Some(67),
        "hexagore_the_death_hydra" => Some(68),
        "deadwood_rumbler_blue" => Some(69),
        "blood_harvest" => Some(70),
        "soul_harvest_blue" => Some(71),
        "gauntlets_of_tyrannical_rex" => Some(72),
        "fallen_herald_yellow" => Some(73),
        "cleave_the_heavens_blue" => Some(74),
        "diabolic_offering_blue" => Some(75),
        "bloodrush_bellow_yellow" => Some(76),
        "endless_maw_red" => Some(77),
        "doomsday_blue" => Some(78),
        "beast_within_yellow" => Some(79),
        "pull_from_beyond_blue" => Some(80),
        "graveling_growl_red" => Some(81),
        "dread_screamer_blue" => Some(82),
        "boneyard_marauder_red" => Some(83),
        "scabskin_leathers" => Some(84),
        "carrion_husk" => Some(85),
        "rites_of_nightfall_blue" => Some(86),
        "engulfing_shadows_yellow" => Some(87),
        "goremass_summoning_blue" => Some(88),
        "savage_sash" => Some(89),
        "graveling_growl_yellow" => Some(90),
        "hooves_of_the_shadowbeast" => Some(91),
        "boneseer_skullcap" => Some(92),
        "mark_of_the_beast_yellow" => Some(93),
        "feasting_shadowbeast_red" => Some(94),
        "feeding_frenzy_blue" => Some(95),
        "vigorous_smashup_yellow" => Some(96),
        "rumbling_hunger_blue" => Some(97),
        "scowling_flesh_bag" => Some(98),
        "beckoning_hunger_red" => Some(99),
        "battle_clearing_bellow_blue" => Some(100),
        "consuming_lash_yellow" => Some(101),
        "blasmophet_the_soul_harvester" => Some(102),
        "circlet_of_eternal_end" => Some(103),
        "quickdodge_flexors" => Some(104),
        "exorcism_red" => Some(105),
        "base_of_the_mountain" => Some(106),
        "violent_gusto_red" => Some(107),
        "blasmophet_the_insatiable_hunger" => Some(108),
        "gate_to_iarathael" => Some(109),
        "vigor" => Some(110),
        _ => None,
    }
}
