// 自動生成（tools/gen_cards.py）。手で書き換えない。
// カード ID は tools/gen_cards.py の POOLS の順（data/pool.txt → data/pool_v11.txt）に 1 から。0 は「なし」。
// 既存のカードの ID は変えない（新しいカードは後ろに足す）。ID の上限は 127（types::MAX_CARD_ID）。
#![allow(dead_code)]

use crate::types::*;

pub const N_CARDS: usize = 70;
/// v1（data/pool.txt）のカードの数（ID 1..=N_V1）
pub const N_V1: usize = 30;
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
pub const VIOLENT_GUSTO_RED: u8 = 42;
pub const EXORCISM_RED: u8 = 43;
pub const SEA_LEGS_YELLOW: u8 = 44;
pub const CHOWDER_HEARTY_COOK_YELLOW: u8 = 45;
pub const SKELETAL_PUPPETRY_BLUE: u8 = 46;
pub const SCRUB_THE_DECK_BLUE: u8 = 47;
pub const LOOT_THE_ARSENAL_BLUE: u8 = 48;
pub const GIVE_NO_QUARTER_BLUE: u8 = 49;
pub const MORAY_LE_FAY_YELLOW: u8 = 50;
pub const LIMPIT_HOP_A_LONG_YELLOW: u8 = 51;
pub const RESTLESS_BONES_BLUE: u8 = 52;
pub const SALTWATER_SWELL_RED: u8 = 53;
pub const SALTWATER_SWELL_YELLOW: u8 = 54;
pub const JITTERY_BONES_RED: u8 = 55;
pub const JITTERY_BONES_YELLOW: u8 = 56;
pub const GOLDEN_TIPPLE_RED: u8 = 57;
pub const GOLDEN_TIPPLE_YELLOW: u8 = 58;
pub const BACK_ALLEY_BREAKLINE_RED: u8 = 59;
pub const BACK_ALLEY_BREAKLINE_YELLOW: u8 = 60;
pub const CROWN_OF_PROVIDENCE: u8 = 61;
pub const QUICKDODGE_FLEXORS: u8 = 62;
pub const CIRCLET_OF_ETERNAL_END: u8 = 63;
pub const SCUTTLE_TOES: u8 = 64;
pub const BASE_OF_THE_MOUNTAIN: u8 = 65;
pub const NULLRUNE_HOOD: u8 = 66;
pub const BALANCE_OF_JUSTICE: u8 = 67;
pub const TRICORN_OF_SALTWATER_DEATH: u8 = 68;
pub const CROWN_OF_DOMINION: u8 = 69;

pub static CARDS: [CardInfo; N_CARDS] = [
    CardInfo { id: "", name: "", ty: 0, sub: 0, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: 0, legendary: false, temper: false, implemented: false },
    CardInfo { id: "gravy_bones_shipwrecked_looter", name: "Gravy Bones, Shipwrecked Looter", ty: TY_HERO, sub: SUB_NONE, pirate: true, necro: true, cost: -1, pitch: 0, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 40, color: 0, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, implemented: true },
    CardInfo { id: "carrion_crown", name: "Carrion Crown", ty: TY_EQUIP, sub: SUB_HEAD, pirate: false, necro: true, cost: -1, pitch: 0, power: 0, block: 2, go_again: true, watery_grave: false, high_tide: false, blade_break: true, battleworn: false, ally_health: 0, color: 0, class: CL_NECRO, legendary: false, temper: false, implemented: true },
    CardInfo { id: "compass_of_sunken_depths", name: "Compass of Sunken Depths", ty: TY_EQUIP, sub: SUB_OFFHAND, pirate: true, necro: true, cost: -1, pitch: 0, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, implemented: true },
    CardInfo { id: "dead_threads", name: "Dead Threads", ty: TY_EQUIP, sub: SUB_CHEST, pirate: false, necro: true, cost: -1, pitch: 0, power: 0, block: 1, go_again: false, watery_grave: false, high_tide: false, blade_break: true, battleworn: false, ally_health: 0, color: 0, class: CL_NECRO, legendary: false, temper: false, implemented: true },
    CardInfo { id: "gold_baited_hook", name: "Gold-Baited Hook", ty: TY_EQUIP, sub: SUB_ARMS, pirate: true, necro: false, cost: -1, pitch: 0, power: 0, block: 1, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: true, ally_health: 0, color: 0, class: CL_PIRATE, legendary: false, temper: false, implemented: true },
    CardInfo { id: "mage_master_boots", name: "Mage Master Boots", ty: TY_EQUIP, sub: SUB_LEGS, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 0, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_GENERIC, legendary: false, temper: false, implemented: true },
    CardInfo { id: "gold", name: "Gold", ty: TY_TOKEN, sub: SUB_ITEM, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: -1, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_GENERIC, legendary: false, temper: false, implemented: true },
    CardInfo { id: "goldkiss_rum", name: "Goldkiss Rum", ty: TY_TOKEN, sub: SUB_ITEM, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_GENERIC, legendary: false, temper: false, implemented: true },
    CardInfo { id: "anka_drag_under_yellow", name: "Anka, Drag Under", ty: TY_ACTION, sub: SUB_ALLY, pirate: true, necro: true, cost: 2, pitch: 2, power: 5, block: -1, go_again: false, watery_grave: true, high_tide: false, blade_break: false, battleworn: false, ally_health: 3, color: 2, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, implemented: true },
    CardInfo { id: "avast_ye_blue", name: "Avast Ye!", ty: TY_ACTION, sub: SUB_NONE, pirate: true, necro: true, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, implemented: true },
    CardInfo { id: "blood_in_the_water_red", name: "Blood in the Water", ty: TY_DR, sub: SUB_NONE, pirate: true, necro: true, cost: 0, pitch: 1, power: 0, block: 4, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, implemented: true },
    CardInfo { id: "call_to_the_grave_blue", name: "Call to the Grave", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 3, power: 0, block: 2, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_GENERIC, legendary: false, temper: false, implemented: true },
    CardInfo { id: "chart_the_high_seas_blue", name: "Chart the High Seas", ty: TY_ACTION, sub: SUB_NONE, pirate: true, necro: true, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, implemented: true },
    CardInfo { id: "chum_friendly_first_mate_yellow", name: "Chum, Friendly First Mate", ty: TY_ACTION, sub: SUB_ALLY, pirate: true, necro: true, cost: 4, pitch: 2, power: 4, block: -1, go_again: false, watery_grave: true, high_tide: false, blade_break: false, battleworn: false, ally_health: 6, color: 2, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, implemented: true },
    CardInfo { id: "conqueror_of_the_high_seas_red", name: "Conqueror of the High Seas", ty: TY_ATTACK, sub: SUB_NONE, pirate: true, necro: false, cost: 4, pitch: 1, power: 7, block: 3, go_again: false, watery_grave: false, high_tide: true, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_PIRATE, legendary: false, temper: false, implemented: true },
    CardInfo { id: "golden_tipple_blue", name: "Golden Tipple", ty: TY_ATTACK, sub: SUB_NONE, pirate: true, necro: false, cost: 1, pitch: 3, power: 1, block: 2, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE, legendary: false, temper: false, implemented: true },
    CardInfo { id: "jittery_bones_blue", name: "Jittery Bones", ty: TY_ATTACK, sub: SUB_NONE, pirate: true, necro: true, cost: 0, pitch: 3, power: 2, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, implemented: true },
    CardInfo { id: "murderous_rabble_blue", name: "Murderous Rabble", ty: TY_ATTACK, sub: SUB_NONE, pirate: true, necro: false, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE, legendary: false, temper: false, implemented: true },
    CardInfo { id: "portside_exchange_blue", name: "Portside Exchange", ty: TY_ACTION, sub: SUB_NONE, pirate: true, necro: false, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE, legendary: false, temper: false, implemented: true },
    CardInfo { id: "prismatic_leyline_yellow", name: "Prismatic Leyline", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 2, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_GENERIC, legendary: false, temper: false, implemented: true },
    CardInfo { id: "riggermortis_yellow", name: "Riggermortis", ty: TY_ACTION, sub: SUB_ALLY, pirate: true, necro: true, cost: 1, pitch: 2, power: 6, block: -1, go_again: false, watery_grave: true, high_tide: false, blade_break: false, battleworn: false, ally_health: 1, color: 2, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, implemented: true },
    CardInfo { id: "saltwater_swell_blue", name: "Saltwater Swell", ty: TY_ATTACK, sub: SUB_NONE, pirate: true, necro: false, cost: 1, pitch: 3, power: 1, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE, legendary: false, temper: false, implemented: true },
    CardInfo { id: "sawbones_dock_hand_yellow", name: "Sawbones, Dock Hand", ty: TY_ACTION, sub: SUB_ALLY, pirate: true, necro: true, cost: 2, pitch: 2, power: 6, block: -1, go_again: false, watery_grave: true, high_tide: false, blade_break: false, battleworn: false, ally_health: 2, color: 2, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, implemented: true },
    CardInfo { id: "scooba_salty_sea_dog_yellow", name: "Scooba, Salty Sea Dog", ty: TY_ACTION, sub: SUB_ALLY, pirate: true, necro: true, cost: 0, pitch: 2, power: 4, block: -1, go_again: false, watery_grave: true, high_tide: false, blade_break: false, battleworn: false, ally_health: 4, color: 2, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, implemented: true },
    CardInfo { id: "sunken_treasure_blue", name: "Sunken Treasure", ty: TY_BLOCK, sub: SUB_NONE, pirate: true, necro: false, cost: -1, pitch: 3, power: 0, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE, legendary: false, temper: false, implemented: true },
    CardInfo { id: "tip_the_barkeep_blue", name: "Tip the Barkeep", ty: TY_ACTION, sub: SUB_NONE, pirate: true, necro: false, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE, legendary: false, temper: false, implemented: true },
    CardInfo { id: "fearless_confrontation_blue", name: "Fearless Confrontation", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 3, pitch: 3, power: 5, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_GENERIC, legendary: false, temper: false, implemented: true },
    CardInfo { id: "loan_shark_yellow", name: "Loan Shark", ty: TY_ACTION, sub: SUB_AURA, pirate: true, necro: false, cost: 0, pitch: 2, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_PIRATE, legendary: false, temper: false, implemented: true },
    CardInfo { id: "back_alley_breakline_blue", name: "Back Alley Breakline", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 1, pitch: 3, power: 3, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_GENERIC, legendary: false, temper: false, implemented: true },
    CardInfo { id: "riches_of_tropal_dhani_yellow", name: "Riches of Trōpal-Dhani", ty: TY_RESOURCE, sub: SUB_GEM, pirate: false, necro: false, cost: -1, pitch: 2, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_GENERIC, legendary: true, temper: false, implemented: true },
    CardInfo { id: "loot_the_hold_blue", name: "Loot the Hold", ty: TY_ACTION, sub: SUB_NONE, pirate: true, necro: true, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, implemented: false },
    CardInfo { id: "last_ditch_effort_blue", name: "Last Ditch Effort", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 3, pitch: 3, power: 4, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_GENERIC, legendary: false, temper: false, implemented: false },
    CardInfo { id: "swiftwater_sloop_red", name: "Swiftwater Sloop", ty: TY_ATTACK, sub: SUB_NONE, pirate: true, necro: false, cost: 2, pitch: 1, power: 6, block: 2, go_again: false, watery_grave: false, high_tide: true, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_PIRATE, legendary: false, temper: false, implemented: false },
    CardInfo { id: "eye_of_ophidia_blue", name: "Eye of Ophidia", ty: TY_RESOURCE, sub: SUB_GEM, pirate: false, necro: false, cost: -1, pitch: 3, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_GENERIC, legendary: true, temper: false, implemented: false },
    CardInfo { id: "oysten_heart_of_gold_yellow", name: "Oysten, Heart of Gold", ty: TY_ACTION, sub: SUB_ALLY, pirate: true, necro: true, cost: 0, pitch: 2, power: 3, block: -1, go_again: false, watery_grave: true, high_tide: false, blade_break: false, battleworn: false, ally_health: 1, color: 2, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, implemented: false },
    CardInfo { id: "wailer_humperdinck_yellow", name: "Wailer Humperdinck", ty: TY_ACTION, sub: SUB_ALLY, pirate: true, necro: true, cost: 6, pitch: 2, power: 11, block: -1, go_again: false, watery_grave: true, high_tide: false, blade_break: false, battleworn: false, ally_health: 7, color: 2, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, implemented: false },
    CardInfo { id: "fiddlers_green_red", name: "Fiddler's Green", ty: TY_BLOCK, sub: SUB_NONE, pirate: false, necro: false, cost: -1, pitch: 1, power: 0, block: 1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_GENERIC, legendary: false, temper: false, implemented: false },
    CardInfo { id: "swabbie_yellow", name: "Swabbie", ty: TY_ACTION, sub: SUB_ALLY, pirate: true, necro: true, cost: 3, pitch: 2, power: 7, block: -1, go_again: false, watery_grave: true, high_tide: false, blade_break: false, battleworn: false, ally_health: 3, color: 2, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, implemented: false },
    CardInfo { id: "sink_below_red", name: "Sink Below", ty: TY_DR, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 1, power: 0, block: 4, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_GENERIC, legendary: false, temper: false, implemented: false },
    CardInfo { id: "sea_floor_salvage_blue", name: "Sea Floor Salvage", ty: TY_ACTION, sub: SUB_NONE, pirate: true, necro: false, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE, legendary: false, temper: false, implemented: false },
    CardInfo { id: "cheating_scoundrel_red", name: "Cheating Scoundrel", ty: TY_ACTION, sub: SUB_NONE, pirate: true, necro: false, cost: 0, pitch: 1, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_PIRATE, legendary: false, temper: false, implemented: false },
    CardInfo { id: "violent_gusto_red", name: "Violent Gusto", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 1, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_GENERIC, legendary: false, temper: false, implemented: false },
    CardInfo { id: "exorcism_red", name: "Exorcism", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: false, cost: 1, pitch: 1, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_GENERIC, legendary: false, temper: false, implemented: false },
    CardInfo { id: "sea_legs_yellow", name: "Sea Legs", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 3, pitch: 2, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_GENERIC, legendary: false, temper: false, implemented: false },
    CardInfo { id: "chowder_hearty_cook_yellow", name: "Chowder, Hearty Cook", ty: TY_ACTION, sub: SUB_ALLY, pirate: true, necro: true, cost: 3, pitch: 2, power: 3, block: -1, go_again: false, watery_grave: true, high_tide: false, blade_break: false, battleworn: false, ally_health: 3, color: 2, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, implemented: false },
    CardInfo { id: "skeletal_puppetry_blue", name: "Skeletal Puppetry", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: true, cost: 2, pitch: 3, power: 0, block: 2, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_NECRO, legendary: false, temper: false, implemented: false },
    CardInfo { id: "scrub_the_deck_blue", name: "Scrub the Deck", ty: TY_ACTION, sub: SUB_NONE, pirate: true, necro: false, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE, legendary: false, temper: false, implemented: false },
    CardInfo { id: "loot_the_arsenal_blue", name: "Loot the Arsenal", ty: TY_ACTION, sub: SUB_NONE, pirate: true, necro: true, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, implemented: false },
    CardInfo { id: "give_no_quarter_blue", name: "Give No Quarter", ty: TY_ACTION, sub: SUB_NONE, pirate: true, necro: true, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, implemented: false },
    CardInfo { id: "moray_le_fay_yellow", name: "Moray le Fay", ty: TY_ACTION, sub: SUB_ALLY, pirate: true, necro: true, cost: 0, pitch: 2, power: 0, block: -1, go_again: false, watery_grave: true, high_tide: false, blade_break: false, battleworn: false, ally_health: 3, color: 2, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, implemented: false },
    CardInfo { id: "limpit_hop_a_long_yellow", name: "Limpit, Hop-a-long", ty: TY_ACTION, sub: SUB_ALLY, pirate: true, necro: true, cost: 0, pitch: 2, power: 2, block: -1, go_again: false, watery_grave: true, high_tide: false, blade_break: false, battleworn: false, ally_health: 1, color: 2, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, implemented: false },
    CardInfo { id: "restless_bones_blue", name: "Restless Bones", ty: TY_ATTACK, sub: SUB_NONE, pirate: true, necro: true, cost: 2, pitch: 3, power: 4, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, implemented: false },
    CardInfo { id: "saltwater_swell_red", name: "Saltwater Swell", ty: TY_ATTACK, sub: SUB_NONE, pirate: true, necro: false, cost: 1, pitch: 1, power: 3, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_PIRATE, legendary: false, temper: false, implemented: false },
    CardInfo { id: "saltwater_swell_yellow", name: "Saltwater Swell", ty: TY_ATTACK, sub: SUB_NONE, pirate: true, necro: false, cost: 1, pitch: 2, power: 2, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_PIRATE, legendary: false, temper: false, implemented: false },
    CardInfo { id: "jittery_bones_red", name: "Jittery Bones", ty: TY_ATTACK, sub: SUB_NONE, pirate: true, necro: true, cost: 0, pitch: 1, power: 4, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, implemented: false },
    CardInfo { id: "jittery_bones_yellow", name: "Jittery Bones", ty: TY_ATTACK, sub: SUB_NONE, pirate: true, necro: true, cost: 0, pitch: 2, power: 3, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, implemented: false },
    CardInfo { id: "golden_tipple_red", name: "Golden Tipple", ty: TY_ATTACK, sub: SUB_NONE, pirate: true, necro: false, cost: 1, pitch: 1, power: 3, block: 2, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_PIRATE, legendary: false, temper: false, implemented: false },
    CardInfo { id: "golden_tipple_yellow", name: "Golden Tipple", ty: TY_ATTACK, sub: SUB_NONE, pirate: true, necro: false, cost: 1, pitch: 2, power: 2, block: 2, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_PIRATE, legendary: false, temper: false, implemented: false },
    CardInfo { id: "back_alley_breakline_red", name: "Back Alley Breakline", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 1, pitch: 1, power: 5, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_GENERIC, legendary: false, temper: false, implemented: false },
    CardInfo { id: "back_alley_breakline_yellow", name: "Back Alley Breakline", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 1, pitch: 2, power: 4, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_GENERIC, legendary: false, temper: false, implemented: false },
    CardInfo { id: "crown_of_providence", name: "Crown of Providence", ty: TY_EQUIP, sub: SUB_HEAD, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: true, battleworn: false, ally_health: 0, color: 0, class: CL_GENERIC, legendary: false, temper: false, implemented: false },
    CardInfo { id: "quickdodge_flexors", name: "Quickdodge Flexors", ty: TY_EQUIP, sub: SUB_LEGS, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 0, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_GENERIC, legendary: false, temper: false, implemented: false },
    CardInfo { id: "circlet_of_eternal_end", name: "Circlet of Eternal End", ty: TY_EQUIP, sub: SUB_HEAD, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: true, battleworn: false, ally_health: 0, color: 0, class: CL_GENERIC, legendary: false, temper: false, implemented: false },
    CardInfo { id: "scuttle_toes", name: "Scuttle Toes", ty: TY_EQUIP, sub: SUB_LEGS, pirate: false, necro: true, cost: -1, pitch: 0, power: 0, block: 0, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_NECRO, legendary: false, temper: false, implemented: false },
    CardInfo { id: "base_of_the_mountain", name: "Base of the Mountain", ty: TY_EQUIP, sub: SUB_LEGS, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 0, go_again: false, watery_grave: false, high_tide: false, blade_break: true, battleworn: false, ally_health: 0, color: 0, class: CL_GENERIC, legendary: false, temper: false, implemented: false },
    CardInfo { id: "nullrune_hood", name: "Nullrune Hood", ty: TY_EQUIP, sub: SUB_HEAD, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 0, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_GENERIC, legendary: false, temper: false, implemented: false },
    CardInfo { id: "balance_of_justice", name: "Balance of Justice", ty: TY_EQUIP, sub: SUB_HEAD, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_GENERIC, legendary: false, temper: false, implemented: false },
    CardInfo { id: "tricorn_of_saltwater_death", name: "Tricorn of Saltwater Death", ty: TY_EQUIP, sub: SUB_HEAD, pirate: true, necro: true, cost: -1, pitch: 0, power: 0, block: 1, go_again: false, watery_grave: false, high_tide: false, blade_break: true, battleworn: false, ally_health: 0, color: 0, class: CL_PIRATE | CL_NECRO, legendary: false, temper: false, implemented: false },
    CardInfo { id: "crown_of_dominion", name: "Crown of Dominion", ty: TY_EQUIP, sub: SUB_HEAD, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_GENERIC, legendary: false, temper: false, implemented: false },
];

/// 表にある Ally のカード（ID 順）。観測の Ally の one-hot の並び。
pub static ALLY_CARDS: [u8; 11] = [ANKA_DRAG_UNDER_YELLOW, CHUM_FRIENDLY_FIRST_MATE_YELLOW, RIGGERMORTIS_YELLOW, SAWBONES_DOCK_HAND_YELLOW, SCOOBA_SALTY_SEA_DOG_YELLOW, OYSTEN_HEART_OF_GOLD_YELLOW, WAILER_HUMPERDINCK_YELLOW, SWABBIE_YELLOW, CHOWDER_HEARTY_COOK_YELLOW, MORAY_LE_FAY_YELLOW, LIMPIT_HOP_A_LONG_YELLOW];
/// 表にあるヒーロー・装備のカード（ID 順）。観測の装備スロットの one-hot の並び。
pub static EQUIP_CARDS: [u8; 15] = [GRAVY_BONES_SHIPWRECKED_LOOTER, CARRION_CROWN, COMPASS_OF_SUNKEN_DEPTHS, DEAD_THREADS, GOLD_BAITED_HOOK, MAGE_MASTER_BOOTS, CROWN_OF_PROVIDENCE, QUICKDODGE_FLEXORS, CIRCLET_OF_ETERNAL_END, SCUTTLE_TOES, BASE_OF_THE_MOUNTAIN, NULLRUNE_HOOD, BALANCE_OF_JUSTICE, TRICORN_OF_SALTWATER_DEATH, CROWN_OF_DOMINION];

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
        "violent_gusto_red" => Some(42),
        "exorcism_red" => Some(43),
        "sea_legs_yellow" => Some(44),
        "chowder_hearty_cook_yellow" => Some(45),
        "skeletal_puppetry_blue" => Some(46),
        "scrub_the_deck_blue" => Some(47),
        "loot_the_arsenal_blue" => Some(48),
        "give_no_quarter_blue" => Some(49),
        "moray_le_fay_yellow" => Some(50),
        "limpit_hop_a_long_yellow" => Some(51),
        "restless_bones_blue" => Some(52),
        "saltwater_swell_red" => Some(53),
        "saltwater_swell_yellow" => Some(54),
        "jittery_bones_red" => Some(55),
        "jittery_bones_yellow" => Some(56),
        "golden_tipple_red" => Some(57),
        "golden_tipple_yellow" => Some(58),
        "back_alley_breakline_red" => Some(59),
        "back_alley_breakline_yellow" => Some(60),
        "crown_of_providence" => Some(61),
        "quickdodge_flexors" => Some(62),
        "circlet_of_eternal_end" => Some(63),
        "scuttle_toes" => Some(64),
        "base_of_the_mountain" => Some(65),
        "nullrune_hood" => Some(66),
        "balance_of_justice" => Some(67),
        "tricorn_of_saltwater_death" => Some(68),
        "crown_of_dominion" => Some(69),
        _ => None,
    }
}
