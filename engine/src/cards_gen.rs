// 自動生成（tools/gen_cards.py）。手で書き換えない。
// カード ID は data/pool.txt の並び順（1 から）。0 は「なし」。
#![allow(dead_code)]

use crate::types::CardInfo;

pub const N_CARDS: usize = 31;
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

pub static CARDS: [CardInfo; N_CARDS] = [
    CardInfo { id: "", name: "", ty: 0, sub: 0, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0 },
    CardInfo { id: "gravy_bones_shipwrecked_looter", name: "Gravy Bones, Shipwrecked Looter", ty: crate::types::TY_HERO, sub: crate::types::SUB_NONE, pirate: true, necro: true, cost: -1, pitch: 0, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 40 },
    CardInfo { id: "carrion_crown", name: "Carrion Crown", ty: crate::types::TY_EQUIP, sub: crate::types::SUB_HEAD, pirate: false, necro: true, cost: -1, pitch: 0, power: 0, block: 2, go_again: true, watery_grave: false, high_tide: false, blade_break: true, battleworn: false, ally_health: 0 },
    CardInfo { id: "compass_of_sunken_depths", name: "Compass of Sunken Depths", ty: crate::types::TY_EQUIP, sub: crate::types::SUB_OFFHAND, pirate: true, necro: true, cost: -1, pitch: 0, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0 },
    CardInfo { id: "dead_threads", name: "Dead Threads", ty: crate::types::TY_EQUIP, sub: crate::types::SUB_CHEST, pirate: false, necro: true, cost: -1, pitch: 0, power: 0, block: 1, go_again: false, watery_grave: false, high_tide: false, blade_break: true, battleworn: false, ally_health: 0 },
    CardInfo { id: "gold_baited_hook", name: "Gold-Baited Hook", ty: crate::types::TY_EQUIP, sub: crate::types::SUB_ARMS, pirate: true, necro: false, cost: -1, pitch: 0, power: 0, block: 1, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: true, ally_health: 0 },
    CardInfo { id: "mage_master_boots", name: "Mage Master Boots", ty: crate::types::TY_EQUIP, sub: crate::types::SUB_LEGS, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 0, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0 },
    CardInfo { id: "gold", name: "Gold", ty: crate::types::TY_TOKEN, sub: crate::types::SUB_ITEM, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: -1, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0 },
    CardInfo { id: "goldkiss_rum", name: "Goldkiss Rum", ty: crate::types::TY_TOKEN, sub: crate::types::SUB_ITEM, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0 },
    CardInfo { id: "anka_drag_under_yellow", name: "Anka, Drag Under", ty: crate::types::TY_ACTION, sub: crate::types::SUB_ALLY, pirate: true, necro: true, cost: 2, pitch: 2, power: 5, block: -1, go_again: false, watery_grave: true, high_tide: false, blade_break: false, battleworn: false, ally_health: 3 },
    CardInfo { id: "avast_ye_blue", name: "Avast Ye!", ty: crate::types::TY_ACTION, sub: crate::types::SUB_NONE, pirate: true, necro: true, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0 },
    CardInfo { id: "blood_in_the_water_red", name: "Blood in the Water", ty: crate::types::TY_DR, sub: crate::types::SUB_NONE, pirate: true, necro: true, cost: 0, pitch: 1, power: 0, block: 4, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0 },
    CardInfo { id: "call_to_the_grave_blue", name: "Call to the Grave", ty: crate::types::TY_ACTION, sub: crate::types::SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 3, power: 0, block: 2, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0 },
    CardInfo { id: "chart_the_high_seas_blue", name: "Chart the High Seas", ty: crate::types::TY_ACTION, sub: crate::types::SUB_NONE, pirate: true, necro: true, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0 },
    CardInfo { id: "chum_friendly_first_mate_yellow", name: "Chum, Friendly First Mate", ty: crate::types::TY_ACTION, sub: crate::types::SUB_ALLY, pirate: true, necro: true, cost: 4, pitch: 2, power: 4, block: -1, go_again: false, watery_grave: true, high_tide: false, blade_break: false, battleworn: false, ally_health: 6 },
    CardInfo { id: "conqueror_of_the_high_seas_red", name: "Conqueror of the High Seas", ty: crate::types::TY_ATTACK, sub: crate::types::SUB_NONE, pirate: true, necro: false, cost: 4, pitch: 1, power: 7, block: 3, go_again: false, watery_grave: false, high_tide: true, blade_break: false, battleworn: false, ally_health: 0 },
    CardInfo { id: "golden_tipple_blue", name: "Golden Tipple", ty: crate::types::TY_ATTACK, sub: crate::types::SUB_NONE, pirate: true, necro: false, cost: 1, pitch: 3, power: 1, block: 2, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0 },
    CardInfo { id: "jittery_bones_blue", name: "Jittery Bones", ty: crate::types::TY_ATTACK, sub: crate::types::SUB_NONE, pirate: true, necro: true, cost: 0, pitch: 3, power: 2, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0 },
    CardInfo { id: "murderous_rabble_blue", name: "Murderous Rabble", ty: crate::types::TY_ATTACK, sub: crate::types::SUB_NONE, pirate: true, necro: false, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0 },
    CardInfo { id: "portside_exchange_blue", name: "Portside Exchange", ty: crate::types::TY_ACTION, sub: crate::types::SUB_NONE, pirate: true, necro: false, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0 },
    CardInfo { id: "prismatic_leyline_yellow", name: "Prismatic Leyline", ty: crate::types::TY_ACTION, sub: crate::types::SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 2, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0 },
    CardInfo { id: "riggermortis_yellow", name: "Riggermortis", ty: crate::types::TY_ACTION, sub: crate::types::SUB_ALLY, pirate: true, necro: true, cost: 1, pitch: 2, power: 6, block: -1, go_again: false, watery_grave: true, high_tide: false, blade_break: false, battleworn: false, ally_health: 1 },
    CardInfo { id: "saltwater_swell_blue", name: "Saltwater Swell", ty: crate::types::TY_ATTACK, sub: crate::types::SUB_NONE, pirate: true, necro: false, cost: 1, pitch: 3, power: 1, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0 },
    CardInfo { id: "sawbones_dock_hand_yellow", name: "Sawbones, Dock Hand", ty: crate::types::TY_ACTION, sub: crate::types::SUB_ALLY, pirate: true, necro: true, cost: 2, pitch: 2, power: 6, block: -1, go_again: false, watery_grave: true, high_tide: false, blade_break: false, battleworn: false, ally_health: 2 },
    CardInfo { id: "scooba_salty_sea_dog_yellow", name: "Scooba, Salty Sea Dog", ty: crate::types::TY_ACTION, sub: crate::types::SUB_ALLY, pirate: true, necro: true, cost: 0, pitch: 2, power: 4, block: -1, go_again: false, watery_grave: true, high_tide: false, blade_break: false, battleworn: false, ally_health: 4 },
    CardInfo { id: "sunken_treasure_blue", name: "Sunken Treasure", ty: crate::types::TY_BLOCK, sub: crate::types::SUB_NONE, pirate: true, necro: false, cost: -1, pitch: 3, power: 0, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0 },
    CardInfo { id: "tip_the_barkeep_blue", name: "Tip the Barkeep", ty: crate::types::TY_ACTION, sub: crate::types::SUB_NONE, pirate: true, necro: false, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0 },
    CardInfo { id: "fearless_confrontation_blue", name: "Fearless Confrontation", ty: crate::types::TY_ATTACK, sub: crate::types::SUB_NONE, pirate: false, necro: false, cost: 3, pitch: 3, power: 5, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0 },
    CardInfo { id: "loan_shark_yellow", name: "Loan Shark", ty: crate::types::TY_ACTION, sub: crate::types::SUB_AURA, pirate: true, necro: false, cost: 0, pitch: 2, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0 },
    CardInfo { id: "back_alley_breakline_blue", name: "Back Alley Breakline", ty: crate::types::TY_ATTACK, sub: crate::types::SUB_NONE, pirate: false, necro: false, cost: 1, pitch: 3, power: 3, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0 },
    CardInfo { id: "riches_of_tropal_dhani_yellow", name: "Riches of Trōpal-Dhani", ty: crate::types::TY_RESOURCE, sub: crate::types::SUB_NONE, pirate: false, necro: false, cost: -1, pitch: 2, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0 },
];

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
        _ => None,
    }
}
