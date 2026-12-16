// 自動生成（tools/gen_cards.py）。手で書き換えない。
// カード ID は tools/gen_cards.py の POOLS の順（data/pool.txt → data/pool_v11.txt → data/pool_levia.txt → data/pool_viserai.txt）に 1 から。0 は「なし」。
// 既存のカードの ID は変えない（新しいカードは後ろに足す）。ID の上限は 0xFFB（types::MAX_CARD_ID）。
#![allow(dead_code)]

use crate::types::*;

pub const N_CARDS: usize = 198;
/// v1（data/pool.txt）のカードの数（ID 1..=N_V1）
pub const N_V1: usize = 30;
/// v1.1 までのカードの数（ID 1..=N_V11。v2 = Levia のカードはその後ろ）
pub const N_V11: usize = 59;
/// v2 までのカードの数（ID 1..=N_V2。v3 = Viserai のカード data/pool_viserai.txt はその後ろ）
pub const N_V2: usize = 110;
pub const GRAVY_BONES_SHIPWRECKED_LOOTER: CardId = 1;
pub const CARRION_CROWN: CardId = 2;
pub const COMPASS_OF_SUNKEN_DEPTHS: CardId = 3;
pub const DEAD_THREADS: CardId = 4;
pub const GOLD_BAITED_HOOK: CardId = 5;
pub const MAGE_MASTER_BOOTS: CardId = 6;
pub const GOLD: CardId = 7;
pub const GOLDKISS_RUM: CardId = 8;
pub const ANKA_DRAG_UNDER_YELLOW: CardId = 9;
pub const AVAST_YE_BLUE: CardId = 10;
pub const BLOOD_IN_THE_WATER_RED: CardId = 11;
pub const CALL_TO_THE_GRAVE_BLUE: CardId = 12;
pub const CHART_THE_HIGH_SEAS_BLUE: CardId = 13;
pub const CHUM_FRIENDLY_FIRST_MATE_YELLOW: CardId = 14;
pub const CONQUEROR_OF_THE_HIGH_SEAS_RED: CardId = 15;
pub const GOLDEN_TIPPLE_BLUE: CardId = 16;
pub const JITTERY_BONES_BLUE: CardId = 17;
pub const MURDEROUS_RABBLE_BLUE: CardId = 18;
pub const PORTSIDE_EXCHANGE_BLUE: CardId = 19;
pub const PRISMATIC_LEYLINE_YELLOW: CardId = 20;
pub const RIGGERMORTIS_YELLOW: CardId = 21;
pub const SALTWATER_SWELL_BLUE: CardId = 22;
pub const SAWBONES_DOCK_HAND_YELLOW: CardId = 23;
pub const SCOOBA_SALTY_SEA_DOG_YELLOW: CardId = 24;
pub const SUNKEN_TREASURE_BLUE: CardId = 25;
pub const TIP_THE_BARKEEP_BLUE: CardId = 26;
pub const FEARLESS_CONFRONTATION_BLUE: CardId = 27;
pub const LOAN_SHARK_YELLOW: CardId = 28;
pub const BACK_ALLEY_BREAKLINE_BLUE: CardId = 29;
pub const RICHES_OF_TROPAL_DHANI_YELLOW: CardId = 30;
pub const LOOT_THE_HOLD_BLUE: CardId = 31;
pub const LAST_DITCH_EFFORT_BLUE: CardId = 32;
pub const SWIFTWATER_SLOOP_RED: CardId = 33;
pub const EYE_OF_OPHIDIA_BLUE: CardId = 34;
pub const OYSTEN_HEART_OF_GOLD_YELLOW: CardId = 35;
pub const WAILER_HUMPERDINCK_YELLOW: CardId = 36;
pub const FIDDLERS_GREEN_RED: CardId = 37;
pub const SWABBIE_YELLOW: CardId = 38;
pub const SINK_BELOW_RED: CardId = 39;
pub const SEA_FLOOR_SALVAGE_BLUE: CardId = 40;
pub const CHEATING_SCOUNDREL_RED: CardId = 41;
pub const SEA_LEGS_YELLOW: CardId = 42;
pub const CHOWDER_HEARTY_COOK_YELLOW: CardId = 43;
pub const SKELETAL_PUPPETRY_BLUE: CardId = 44;
pub const LOOT_THE_ARSENAL_BLUE: CardId = 45;
pub const GIVE_NO_QUARTER_BLUE: CardId = 46;
pub const MORAY_LE_FAY_YELLOW: CardId = 47;
pub const LIMPIT_HOP_A_LONG_YELLOW: CardId = 48;
pub const RESTLESS_BONES_BLUE: CardId = 49;
pub const SALTWATER_SWELL_RED: CardId = 50;
pub const SALTWATER_SWELL_YELLOW: CardId = 51;
pub const JITTERY_BONES_RED: CardId = 52;
pub const JITTERY_BONES_YELLOW: CardId = 53;
pub const BACK_ALLEY_BREAKLINE_RED: CardId = 54;
pub const BACK_ALLEY_BREAKLINE_YELLOW: CardId = 55;
pub const CROWN_OF_PROVIDENCE: CardId = 56;
pub const BALANCE_OF_JUSTICE: CardId = 57;
pub const TRICORN_OF_SALTWATER_DEATH: CardId = 58;
pub const CROWN_OF_DOMINION: CardId = 59;
pub const CLEAVE_THE_HEAVENS_RED: CardId = 60;
pub const FEEDING_FRENZY_RED: CardId = 61;
pub const LEVIA_SHADOWBORN_ABOMINATION: CardId = 62;
pub const DREAD_SCREAMER_RED: CardId = 63;
pub const RUMBLING_HUNGER_RED: CardId = 64;
pub const SHADOWREALM_HORROR_RED: CardId = 65;
pub const ROCKYARD_RODEO_BLUE: CardId = 66;
pub const WRECKER_ROMP_BLUE: CardId = 67;
pub const HEXAGORE_THE_DEATH_HYDRA: CardId = 68;
pub const DEADWOOD_RUMBLER_BLUE: CardId = 69;
pub const BLOOD_HARVEST: CardId = 70;
pub const SOUL_HARVEST_BLUE: CardId = 71;
pub const GAUNTLETS_OF_TYRANNICAL_REX: CardId = 72;
pub const FALLEN_HERALD_YELLOW: CardId = 73;
pub const CLEAVE_THE_HEAVENS_BLUE: CardId = 74;
pub const DIABOLIC_OFFERING_BLUE: CardId = 75;
pub const BLOODRUSH_BELLOW_YELLOW: CardId = 76;
pub const ENDLESS_MAW_RED: CardId = 77;
pub const DOOMSDAY_BLUE: CardId = 78;
pub const BEAST_WITHIN_YELLOW: CardId = 79;
pub const PULL_FROM_BEYOND_BLUE: CardId = 80;
pub const GRAVELING_GROWL_RED: CardId = 81;
pub const DREAD_SCREAMER_BLUE: CardId = 82;
pub const BONEYARD_MARAUDER_RED: CardId = 83;
pub const SCABSKIN_LEATHERS: CardId = 84;
pub const CARRION_HUSK: CardId = 85;
pub const RITES_OF_NIGHTFALL_BLUE: CardId = 86;
pub const ENGULFING_SHADOWS_YELLOW: CardId = 87;
pub const GOREMASS_SUMMONING_BLUE: CardId = 88;
pub const SAVAGE_SASH: CardId = 89;
pub const GRAVELING_GROWL_YELLOW: CardId = 90;
pub const HOOVES_OF_THE_SHADOWBEAST: CardId = 91;
pub const BONESEER_SKULLCAP: CardId = 92;
pub const MARK_OF_THE_BEAST_YELLOW: CardId = 93;
pub const FEASTING_SHADOWBEAST_RED: CardId = 94;
pub const FEEDING_FRENZY_BLUE: CardId = 95;
pub const VIGOROUS_SMASHUP_YELLOW: CardId = 96;
pub const RUMBLING_HUNGER_BLUE: CardId = 97;
pub const SCOWLING_FLESH_BAG: CardId = 98;
pub const BECKONING_HUNGER_RED: CardId = 99;
pub const BATTLE_CLEARING_BELLOW_BLUE: CardId = 100;
pub const CONSUMING_LASH_YELLOW: CardId = 101;
pub const BLASMOPHET_THE_SOUL_HARVESTER: CardId = 102;
pub const CIRCLET_OF_ETERNAL_END: CardId = 103;
pub const QUICKDODGE_FLEXORS: CardId = 104;
pub const EXORCISM_RED: CardId = 105;
pub const BASE_OF_THE_MOUNTAIN: CardId = 106;
pub const VIOLENT_GUSTO_RED: CardId = 107;
pub const BLASMOPHET_THE_INSATIABLE_HUNGER: CardId = 108;
pub const GATE_TO_IARATHAEL: CardId = 109;
pub const VIGOR: CardId = 110;
pub const VISERAI_THE_FORSAKEN: CardId = 111;
pub const GRASP_OF_THE_ARKNIGHT: CardId = 112;
pub const REAPING_BLADE: CardId = 113;
pub const BECOME_THE_SHADOW_LORD_BLUE: CardId = 114;
pub const BECOME_THE_ARKNIGHT_BLUE: CardId = 115;
pub const WIDESPREAD_DESTRUCTION_YELLOW: CardId = 116;
pub const FYENDALS_SPRING_TUNIC: CardId = 117;
pub const WIDESPREAD_ANNIHILATION_BLUE: CardId = 118;
pub const FACE_PURGATORY: CardId = 119;
pub const ARKNIGHT_SHARD_BLUE: CardId = 120;
pub const CULL_RED: CardId = 121;
pub const CULLINGSONG_GLOOMBLADE_RED: CardId = 122;
pub const DEADWOOD_DIRGE_RED: CardId = 123;
pub const WIDESPREAD_RUIN_RED: CardId = 124;
pub const MURMURING_GLOOMBLADE_RED: CardId = 125;
pub const MURMURING_GLOOMBLADE_BLUE: CardId = 126;
pub const VANTOM_WRAITH_RED: CardId = 127;
pub const SPELLBOUND_CREEPERS: CardId = 128;
pub const DEMONBOUND_GLOOMBLADE_BLUE: CardId = 129;
pub const CORRUPT_AND_CONQUER_RED: CardId = 130;
pub const USURP_THE_SHADOW_THRONE_BLUE: CardId = 131;
pub const DIMENXXIONAL_FERRYMAN_BLUE: CardId = 132;
pub const ARKNIGHT_DESCENDANCY_BLUE: CardId = 133;
pub const INVERT_EXISTENCE_BLUE: CardId = 134;
pub const OPEN_THE_GATE_TO_IARATHAEL_RED: CardId = 135;
pub const MALEFIC_INCANTATION_RED: CardId = 136;
pub const PLUNDERSONG_GLOOMBLADE_RED: CardId = 137;
pub const SPELLBLADE_ASSAULT_BLUE: CardId = 138;
pub const SONATA_FANTASMIA_BLUE: CardId = 139;
pub const SUCCUMB_TO_TEMPTATION_YELLOW: CardId = 140;
pub const FATE_FORESEEN_RED: CardId = 141;
pub const VANTOM_WRAITH_BLUE: CardId = 142;
pub const OTHERWORLDLY_SINS_RED: CardId = 143;
pub const BLOODFRENZY_GLOOMBLADE_BLUE: CardId = 144;
pub const SHADOW_OF_URSUR_BLUE: CardId = 145;
pub const RUNECHANT_OF_LUST_YELLOW: CardId = 146;
pub const LOOKING_FOR_A_SCRAP_RED: CardId = 147;
pub const DEMONBOUND_GLOOMBLADE_RED: CardId = 148;
pub const EMBRACE_URSUR_RED: CardId = 149;
pub const CALL_FOR_BACKUP_RED: CardId = 150;
pub const READ_THE_RUNES_RED: CardId = 151;
pub const LOOKING_FOR_A_SCRAP_BLUE: CardId = 152;
pub const REVEL_IN_RUNEBLOOD_RED: CardId = 153;
pub const MALEFIC_INCANTATION_YELLOW: CardId = 154;
pub const PULL_FROM_BEYOND_RED: CardId = 155;
pub const MACHINATIONS_OF_DOMINION_BLUE: CardId = 156;
pub const LOOKING_FOR_A_SCRAP_YELLOW: CardId = 157;
pub const DYADIC_CARAPACE: CardId = 158;
pub const BLOODSONG_GLOOMBLADE_RED: CardId = 159;
pub const MORDRED_TIDE_RED: CardId = 160;
pub const ENSHRINE_SIN_RED: CardId = 161;
pub const EMBRACE_URSUR_BLUE: CardId = 162;
pub const RUNEBLOOD_BARRIER_YELLOW: CardId = 163;
pub const DAM_THE_SHADOWAKE_RED: CardId = 164;
pub const SWARMING_GLOOMVEIL_RED: CardId = 165;
pub const SHELTER_FROM_THE_STORM_RED: CardId = 166;
pub const SIGIL_OF_SUFFERING_RED: CardId = 167;
pub const DEEP_RECESSES_OF_EXISTENCE_BLUE: CardId = 168;
pub const PAINFUL_PASSAGE_RED: CardId = 169;
pub const SNAPDRAGON_SCALERS: CardId = 170;
pub const SEVEN_SIN_NEBULA: CardId = 171;
pub const HAUNTING_RENDITION_RED: CardId = 172;
pub const SOUL_OF_EXISTENCE_PURPLE: CardId = 173;
pub const REACH_OF_THE_ABYSS: CardId = 174;
pub const COMMAND_AND_CONQUER_RED: CardId = 175;
pub const BLOODFRENZY_GLOOMBLADE_RED: CardId = 176;
pub const OVERCROWDED_BLUE: CardId = 177;
pub const PERMANENT_INTERMENT_BLUE: CardId = 178;
pub const SPELLBLADE_ASSAULT_YELLOW: CardId = 179;
pub const SINSPEAKER_GLOOMBLADE_RED: CardId = 180;
pub const SPOILED_SKULL: CardId = 181;
pub const NULLRUNE_GLOVES: CardId = 182;
pub const DAM_THE_SHADOWAKE_YELLOW: CardId = 183;
pub const CONSUMING_STRENGTH_YELLOW: CardId = 184;
pub const PUMMEL_RED: CardId = 185;
pub const CONSUMING_APPETITE_YELLOW: CardId = 186;
pub const DEPTHS_OF_DESPAIR_BLUE: CardId = 187;
pub const SWING_BIG_RED: CardId = 188;
pub const SOUL_CLEAVER_RED: CardId = 189;
pub const BECKONING_HUNGER_YELLOW: CardId = 190;
pub const POUND_OF_FLESH_BLUE: CardId = 191;
pub const WILD_RIDE_RED: CardId = 192;
pub const RECKLESS_SWING_BLUE: CardId = 193;
pub const NOURISHING_EMPTINESS_RED: CardId = 194;
pub const RUNECHANT: CardId = 195;
pub const VISERAI_USURPER: CardId = 196;
pub const QUICKEN: CardId = 197;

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
pub const FAM_VISERAI: u8 = 9;
pub const FAM_VISERAI_K1: u8 = 10;
pub const FAM_VISERAI_K2: u8 = 11;
pub const FAM_VISERAI_K3: u8 = 12;
pub const FAM_VISERAI_K4: u8 = 13;
pub const FAM_VISERAI_K5: u8 = 14;
pub const FAM_VISERAI_F: u8 = 15;
pub const FAM_VISERAI_G: u8 = 16;
pub const FAM_VISERAI_H: u8 = 17;
pub const FAM_VISERAI_I: u8 = 18;
pub const FAM_VISERAI_L: u8 = 19;
pub const FAM_VISERAI_K: u8 = 20;
pub const FAM_VISERAI_J: u8 = 21;
pub const FAM_VISERAI_N: u8 = 22;
pub const FAM_VISERAI_O: u8 = 23;
pub const N_FAM: usize = 24;
pub const FAM_NAMES: [&str; N_FAM] = ["base", "v11_k1", "v11_k2", "v11_k3", "v11_k4", "levia", "levia_k1", "levia_k2", "levia_k3", "viserai", "viserai_k1", "viserai_k2", "viserai_k3", "viserai_k4", "viserai_k5", "viserai_f", "viserai_g", "viserai_h", "viserai_i", "viserai_l", "viserai_k", "viserai_j", "viserai_n", "viserai_o"];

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
    CardInfo { id: "viserai_the_forsaken", name: "Viserai, the Forsaken", ty: TY_HERO, sub: SUB_NONE, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 40, color: 0, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "grasp_of_the_arknight", name: "Grasp of the Arknight", ty: TY_EQUIP, sub: SUB_ARMS, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 2, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: true, ally_health: 0, color: 0, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "reaping_blade", name: "Reaping Blade", ty: TY_WEAPON, sub: SUB_SWORD, pirate: false, necro: false, cost: -1, pitch: 0, power: 3, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "become_the_shadow_lord_blue", name: "Become the Shadow Lord", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "become_the_arknight_blue", name: "Become the Arknight", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "widespread_destruction_yellow", name: "Widespread Destruction", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 3, pitch: 2, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "fyendals_spring_tunic", name: "Fyendal's Spring Tunic", ty: TY_EQUIP, sub: SUB_CHEST, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 1, go_again: false, watery_grave: false, high_tide: false, blade_break: true, battleworn: false, ally_health: 0, color: 0, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "widespread_annihilation_blue", name: "Widespread Annihilation", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 4, pitch: 3, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "face_purgatory", name: "Face Purgatory", ty: TY_EQUIP, sub: SUB_HEAD, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: true, battleworn: false, ally_health: 0, color: 0, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "arknight_shard_blue", name: "Arknight Shard", ty: TY_RESOURCE, sub: SUB_GEM, pirate: false, necro: false, cost: -1, pitch: 3, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_RUNEBLADE, legendary: true, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "cull_red", name: "Cull", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 1, power: 0, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "cullingsong_gloomblade_red", name: "Cullingsong Gloomblade", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 1, power: 2, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "deadwood_dirge_red", name: "Deadwood Dirge", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 1, power: 0, block: 2, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "widespread_ruin_red", name: "Widespread Ruin", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 1, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "murmuring_gloomblade_red", name: "Murmuring Gloomblade", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 1, power: 4, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "murmuring_gloomblade_blue", name: "Murmuring Gloomblade", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 3, power: 2, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "vantom_wraith_red", name: "Vantom Wraith", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 1, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "spellbound_creepers", name: "Spellbound Creepers", ty: TY_EQUIP, sub: SUB_LEGS, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 1, go_again: false, watery_grave: false, high_tide: false, blade_break: true, battleworn: false, ally_health: 0, color: 0, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "demonbound_gloomblade_blue", name: "Demonbound Gloomblade", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 3, power: 1, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "corrupt_and_conquer_red", name: "Corrupt and Conquer", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 1, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: 0, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "usurp_the_shadow_throne_blue", name: "Usurp the Shadow Throne", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 13, pitch: 3, power: 13, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "dimenxxional_ferryman_blue", name: "Dimenxxional Ferryman", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: 0, legendary: false, temper: false, blood_debt: false, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "arknight_descendancy_blue", name: "Arknight Descendancy", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 5, pitch: 3, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "invert_existence_blue", name: "Invert Existence", ty: TY_INSTANT, sub: SUB_NONE, pirate: false, necro: false, cost: 1, pitch: 3, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "open_the_gate_to_iarathael_red", name: "Open the Gate to i'Arathael", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 1, power: 4, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: 0, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "malefic_incantation_red", name: "Malefic Incantation", ty: TY_ACTION, sub: SUB_AURA, pirate: false, necro: false, cost: 0, pitch: 1, power: 0, block: 2, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "plundersong_gloomblade_red", name: "Plundersong Gloomblade", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 1, power: 2, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "spellblade_assault_blue", name: "Spellblade Assault", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 3, power: 2, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "sonata_fantasmia_blue", name: "Sonata Fantasmia", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 3, power: 0, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "succumb_to_temptation_yellow", name: "Succumb to Temptation", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 2, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "fate_foreseen_red", name: "Fate Foreseen", ty: TY_DR, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 1, power: 0, block: 4, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "vantom_wraith_blue", name: "Vantom Wraith", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 3, power: 4, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "otherworldly_sins_red", name: "Otherworldly Sins", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: false, cost: 1, pitch: 1, power: 0, block: 2, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "bloodfrenzy_gloomblade_blue", name: "Bloodfrenzy Gloomblade", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 1, pitch: 3, power: 1, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "shadow_of_ursur_blue", name: "Shadow of Ursur", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 3, power: 2, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "runechant_of_lust_yellow", name: "Runechant of Lust", ty: TY_INSTANT, sub: SUB_AURA, pirate: false, necro: false, cost: 0, pitch: 2, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "looking_for_a_scrap_red", name: "Looking for a Scrap", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 1, pitch: 1, power: 4, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "demonbound_gloomblade_red", name: "Demonbound Gloomblade", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 1, power: 3, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "embrace_ursur_red", name: "Embrace Ursur", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 1, pitch: 1, power: 3, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "call_for_backup_red", name: "Call for Backup", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 3, pitch: 1, power: 7, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "read_the_runes_red", name: "Read the Runes", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 1, power: 0, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "looking_for_a_scrap_blue", name: "Looking for a Scrap", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 1, pitch: 3, power: 2, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "revel_in_runeblood_red", name: "Revel in Runeblood", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 1, power: 0, block: 2, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "malefic_incantation_yellow", name: "Malefic Incantation", ty: TY_ACTION, sub: SUB_AURA, pirate: false, necro: false, cost: 0, pitch: 2, power: 0, block: 2, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "pull_from_beyond_red", name: "Pull from Beyond", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 1, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: 0, legendary: false, temper: false, blood_debt: false, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "machinations_of_dominion_blue", name: "Machinations of Dominion", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "looking_for_a_scrap_yellow", name: "Looking for a Scrap", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 1, pitch: 2, power: 3, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "dyadic_carapace", name: "Dyadic Carapace", ty: TY_EQUIP, sub: SUB_CHEST, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_RUNEBLADE, legendary: false, temper: true, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "bloodsong_gloomblade_red", name: "Bloodsong Gloomblade", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 1, power: 2, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "mordred_tide_red", name: "Mordred Tide", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 1, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "enshrine_sin_red", name: "Enshrine Sin", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 1, power: 0, block: 2, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "embrace_ursur_blue", name: "Embrace Ursur", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 1, pitch: 3, power: 1, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "runeblood_barrier_yellow", name: "Runeblood Barrier", ty: TY_ACTION, sub: SUB_AURA, pirate: false, necro: false, cost: 3, pitch: 2, power: 0, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "dam_the_shadowake_red", name: "Dam the Shadowake", ty: TY_BLOCK, sub: SUB_NONE, pirate: false, necro: false, cost: -1, pitch: 1, power: 0, block: 4, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: 0, legendary: false, temper: false, blood_debt: false, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "swarming_gloomveil_red", name: "Swarming Gloomveil", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 1, power: 3, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "shelter_from_the_storm_red", name: "Shelter from the Storm", ty: TY_DR, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 1, power: 0, block: 4, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "sigil_of_suffering_red", name: "Sigil of Suffering", ty: TY_DR, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 1, power: 0, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "deep_recesses_of_existence_blue", name: "Deep Recesses of Existence", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 4, pitch: 3, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "painful_passage_red", name: "Painful Passage", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 1, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "snapdragon_scalers", name: "Snapdragon Scalers", ty: TY_EQUIP, sub: SUB_LEGS, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 0, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "seven_sin_nebula", name: "Seven Sin Nebula", ty: TY_WEAPON, sub: SUB_SWORD, pirate: false, necro: false, cost: -1, pitch: 0, power: 3, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "haunting_rendition_red", name: "Haunting Rendition", ty: TY_BLOCK, sub: SUB_NONE, pirate: false, necro: false, cost: -1, pitch: 1, power: 0, block: 4, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "soul_of_existence_purple", name: "Soul of Existence", ty: TY_RESOURCE, sub: SUB_GEM, pirate: false, necro: false, cost: -1, pitch: 4, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: 0, legendary: true, temper: false, blood_debt: false, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "reach_of_the_abyss", name: "Reach of the Abyss", ty: TY_EQUIP, sub: SUB_ARMS, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: 0, legendary: false, temper: false, blood_debt: false, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "command_and_conquer_red", name: "Command and Conquer", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 1, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "bloodfrenzy_gloomblade_red", name: "Bloodfrenzy Gloomblade", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 1, pitch: 1, power: 3, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "overcrowded_blue", name: "Overcrowded", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 3, power: 1, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "permanent_interment_blue", name: "Permanent Interment", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 3, power: 2, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: 0, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "spellblade_assault_yellow", name: "Spellblade Assault", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 2, power: 3, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "sinspeaker_gloomblade_red", name: "Sinspeaker Gloomblade", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 1, power: 2, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "spoiled_skull", name: "Spoiled Skull", ty: TY_EQUIP, sub: SUB_HEAD, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: -1, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_BRUTE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "nullrune_gloves", name: "Nullrune Gloves", ty: TY_EQUIP, sub: SUB_ARMS, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: 0, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "dam_the_shadowake_yellow", name: "Dam the Shadowake", ty: TY_BLOCK, sub: SUB_NONE, pirate: false, necro: false, cost: -1, pitch: 2, power: 0, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: 0, legendary: false, temper: false, blood_debt: false, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "consuming_strength_yellow", name: "Consuming Strength", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 2, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_BRUTE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "pummel_red", name: "Pummel", ty: TY_AR, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 1, power: 0, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "consuming_appetite_yellow", name: "Consuming Appetite", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 3, pitch: 2, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_BRUTE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "depths_of_despair_blue", name: "Depths of Despair", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 3, pitch: 3, power: 5, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: 0, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "swing_big_red", name: "Swing Big", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 1, power: 8, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_BRUTE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "soul_cleaver_red", name: "Soul Cleaver", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 1, power: 6, block: 2, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: 0, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "beckoning_hunger_yellow", name: "Beckoning Hunger", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 3, pitch: 2, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 2, class: CL_BRUTE, legendary: false, temper: false, blood_debt: true, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "pound_of_flesh_blue", name: "Pound of Flesh", ty: TY_ACTION, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 3, power: 0, block: 3, go_again: true, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_BRUTE, legendary: false, temper: false, blood_debt: false, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "wild_ride_red", name: "Wild Ride", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 1, power: 6, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_BRUTE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "reckless_swing_blue", name: "Reckless Swing", ty: TY_DR, sub: SUB_NONE, pirate: false, necro: false, cost: 0, pitch: 3, power: 0, block: 4, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 3, class: CL_BRUTE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "nourishing_emptiness_red", name: "Nourishing Emptiness", ty: TY_ATTACK, sub: SUB_NONE, pirate: false, necro: false, cost: 2, pitch: 1, power: 6, block: 3, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 1, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "runechant", name: "Runechant", ty: TY_TOKEN, sub: SUB_AURA, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
    CardInfo { id: "viserai_usurper", name: "Viserai, Usurper", ty: TY_HERO, sub: SUB_NONE, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 20, color: 0, class: CL_RUNEBLADE, legendary: false, temper: false, blood_debt: false, talent: TL_SHADOW, implemented: true },
    CardInfo { id: "quicken", name: "Quicken", ty: TY_TOKEN, sub: SUB_AURA, pirate: false, necro: false, cost: -1, pitch: 0, power: 0, block: -1, go_again: false, watery_grave: false, high_tide: false, blade_break: false, battleworn: false, ally_health: 0, color: 0, class: CL_GENERIC, legendary: false, temper: false, blood_debt: false, talent: 0, implemented: true },
];

/// カード ID → 処理のモジュール（FAM_*）。大きさ ID_TBL = N_CARDS + 1 の表で、添字は `types::tix`（カード ID そのもの、
/// 表に無い ID は最後の行 = base。`game::family`。境界の確認が要らない）。
pub static FAMILY: [u8; ID_TBL] = [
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
    FAM_LEVIA_K3, FAM_LEVIA_K3, FAM_LEVIA_K3, FAM_LEVIA_K3, FAM_LEVIA_K2, FAM_LEVIA_K2, FAM_LEVIA_K3, FAM_VISERAI,
    FAM_VISERAI, FAM_VISERAI, FAM_VISERAI_K2, FAM_VISERAI_K2, FAM_VISERAI, FAM_VISERAI, FAM_VISERAI, FAM_VISERAI,
    FAM_VISERAI_K2, FAM_VISERAI, FAM_VISERAI_K1, FAM_VISERAI, FAM_VISERAI, FAM_VISERAI, FAM_VISERAI, FAM_VISERAI,
    FAM_VISERAI_F, FAM_VISERAI_K1, FAM_VISERAI_K2, FAM_VISERAI_G, FAM_VISERAI_G, FAM_VISERAI_K2, FAM_VISERAI_G, FAM_VISERAI_K2,
    FAM_VISERAI_K1, FAM_VISERAI_K1, FAM_VISERAI_K1, FAM_VISERAI_J, FAM_VISERAI_G, FAM_VISERAI_K3, FAM_VISERAI, FAM_VISERAI_K2,
    FAM_VISERAI_K1, FAM_VISERAI_K2, FAM_VISERAI_N, FAM_VISERAI_K3, FAM_VISERAI_K1, FAM_VISERAI_K2, FAM_VISERAI_H, FAM_VISERAI_K1,
    FAM_VISERAI_K3, FAM_VISERAI_K1, FAM_VISERAI_K1, FAM_VISERAI_K3, FAM_VISERAI_F, FAM_VISERAI_K3, FAM_VISERAI_K5, FAM_VISERAI_K1,
    FAM_VISERAI_K1, FAM_VISERAI_K2, FAM_VISERAI_K2, FAM_VISERAI_J, FAM_VISERAI_K3, FAM_VISERAI_K1, FAM_VISERAI_K, FAM_VISERAI_K3,
    FAM_VISERAI_H, FAM_VISERAI_O, FAM_VISERAI_K5, FAM_VISERAI_F, FAM_VISERAI_K, FAM_VISERAI_K2, FAM_VISERAI_K5, FAM_VISERAI_K3,
    FAM_VISERAI_K1, FAM_VISERAI_K3, FAM_VISERAI_H, FAM_VISERAI_K1, FAM_VISERAI_K1, FAM_VISERAI_I, FAM_VISERAI, FAM_VISERAI_K3,
    FAM_VISERAI_K5, FAM_VISERAI_K3, FAM_VISERAI_L, FAM_VISERAI_K5, FAM_VISERAI_L, FAM_VISERAI_K5, FAM_VISERAI_K5, FAM_VISERAI_K5,
    FAM_VISERAI_K5, FAM_VISERAI_K5, FAM_VISERAI_L, FAM_VISERAI, FAM_VISERAI, FAM_VISERAI_L, FAM_BASE,
];

/// 表にある Ally のカード（ID 順）。観測の Ally の one-hot の並び。
pub const ALLY_CARDS: [CardId; 13] = [ANKA_DRAG_UNDER_YELLOW, CHUM_FRIENDLY_FIRST_MATE_YELLOW, RIGGERMORTIS_YELLOW, SAWBONES_DOCK_HAND_YELLOW, SCOOBA_SALTY_SEA_DOG_YELLOW, OYSTEN_HEART_OF_GOLD_YELLOW, WAILER_HUMPERDINCK_YELLOW, SWABBIE_YELLOW, CHOWDER_HEARTY_COOK_YELLOW, MORAY_LE_FAY_YELLOW, LIMPIT_HOP_A_LONG_YELLOW, BLASMOPHET_THE_SOUL_HARVESTER, BLASMOPHET_THE_INSATIABLE_HUNGER];
/// 表にあるヒーロー・武器・装備のカード（ID 順）。観測の装備スロットの one-hot の並び。
pub const EQUIP_CARDS: [CardId; 35] = [GRAVY_BONES_SHIPWRECKED_LOOTER, CARRION_CROWN, COMPASS_OF_SUNKEN_DEPTHS, DEAD_THREADS, GOLD_BAITED_HOOK, MAGE_MASTER_BOOTS, CROWN_OF_PROVIDENCE, BALANCE_OF_JUSTICE, TRICORN_OF_SALTWATER_DEATH, CROWN_OF_DOMINION, LEVIA_SHADOWBORN_ABOMINATION, HEXAGORE_THE_DEATH_HYDRA, GAUNTLETS_OF_TYRANNICAL_REX, SCABSKIN_LEATHERS, CARRION_HUSK, SAVAGE_SASH, HOOVES_OF_THE_SHADOWBEAST, BONESEER_SKULLCAP, SCOWLING_FLESH_BAG, CIRCLET_OF_ETERNAL_END, QUICKDODGE_FLEXORS, BASE_OF_THE_MOUNTAIN, VISERAI_THE_FORSAKEN, GRASP_OF_THE_ARKNIGHT, REAPING_BLADE, FYENDALS_SPRING_TUNIC, FACE_PURGATORY, SPELLBOUND_CREEPERS, DYADIC_CARAPACE, SNAPDRAGON_SCALERS, SEVEN_SIN_NEBULA, REACH_OF_THE_ABYSS, SPOILED_SKULL, NULLRUNE_GLOVES, VISERAI_USURPER];

/// Talishar の文字列 ID からカード ID を引く（設定・照合用。対局の経路では使わない）。
pub fn card_by_id(s: &str) -> Option<CardId> {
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
        "viserai_the_forsaken" => Some(111),
        "grasp_of_the_arknight" => Some(112),
        "reaping_blade" => Some(113),
        "become_the_shadow_lord_blue" => Some(114),
        "become_the_arknight_blue" => Some(115),
        "widespread_destruction_yellow" => Some(116),
        "fyendals_spring_tunic" => Some(117),
        "widespread_annihilation_blue" => Some(118),
        "face_purgatory" => Some(119),
        "arknight_shard_blue" => Some(120),
        "cull_red" => Some(121),
        "cullingsong_gloomblade_red" => Some(122),
        "deadwood_dirge_red" => Some(123),
        "widespread_ruin_red" => Some(124),
        "murmuring_gloomblade_red" => Some(125),
        "murmuring_gloomblade_blue" => Some(126),
        "vantom_wraith_red" => Some(127),
        "spellbound_creepers" => Some(128),
        "demonbound_gloomblade_blue" => Some(129),
        "corrupt_and_conquer_red" => Some(130),
        "usurp_the_shadow_throne_blue" => Some(131),
        "dimenxxional_ferryman_blue" => Some(132),
        "arknight_descendancy_blue" => Some(133),
        "invert_existence_blue" => Some(134),
        "open_the_gate_to_iarathael_red" => Some(135),
        "malefic_incantation_red" => Some(136),
        "plundersong_gloomblade_red" => Some(137),
        "spellblade_assault_blue" => Some(138),
        "sonata_fantasmia_blue" => Some(139),
        "succumb_to_temptation_yellow" => Some(140),
        "fate_foreseen_red" => Some(141),
        "vantom_wraith_blue" => Some(142),
        "otherworldly_sins_red" => Some(143),
        "bloodfrenzy_gloomblade_blue" => Some(144),
        "shadow_of_ursur_blue" => Some(145),
        "runechant_of_lust_yellow" => Some(146),
        "looking_for_a_scrap_red" => Some(147),
        "demonbound_gloomblade_red" => Some(148),
        "embrace_ursur_red" => Some(149),
        "call_for_backup_red" => Some(150),
        "read_the_runes_red" => Some(151),
        "looking_for_a_scrap_blue" => Some(152),
        "revel_in_runeblood_red" => Some(153),
        "malefic_incantation_yellow" => Some(154),
        "pull_from_beyond_red" => Some(155),
        "machinations_of_dominion_blue" => Some(156),
        "looking_for_a_scrap_yellow" => Some(157),
        "dyadic_carapace" => Some(158),
        "bloodsong_gloomblade_red" => Some(159),
        "mordred_tide_red" => Some(160),
        "enshrine_sin_red" => Some(161),
        "embrace_ursur_blue" => Some(162),
        "runeblood_barrier_yellow" => Some(163),
        "dam_the_shadowake_red" => Some(164),
        "swarming_gloomveil_red" => Some(165),
        "shelter_from_the_storm_red" => Some(166),
        "sigil_of_suffering_red" => Some(167),
        "deep_recesses_of_existence_blue" => Some(168),
        "painful_passage_red" => Some(169),
        "snapdragon_scalers" => Some(170),
        "seven_sin_nebula" => Some(171),
        "haunting_rendition_red" => Some(172),
        "soul_of_existence_purple" => Some(173),
        "reach_of_the_abyss" => Some(174),
        "command_and_conquer_red" => Some(175),
        "bloodfrenzy_gloomblade_red" => Some(176),
        "overcrowded_blue" => Some(177),
        "permanent_interment_blue" => Some(178),
        "spellblade_assault_yellow" => Some(179),
        "sinspeaker_gloomblade_red" => Some(180),
        "spoiled_skull" => Some(181),
        "nullrune_gloves" => Some(182),
        "dam_the_shadowake_yellow" => Some(183),
        "consuming_strength_yellow" => Some(184),
        "pummel_red" => Some(185),
        "consuming_appetite_yellow" => Some(186),
        "depths_of_despair_blue" => Some(187),
        "swing_big_red" => Some(188),
        "soul_cleaver_red" => Some(189),
        "beckoning_hunger_yellow" => Some(190),
        "pound_of_flesh_blue" => Some(191),
        "wild_ride_red" => Some(192),
        "reckless_swing_blue" => Some(193),
        "nourishing_emptiness_red" => Some(194),
        "runechant" => Some(195),
        "viserai_usurper" => Some(196),
        "quicken" => Some(197),
        _ => None,
    }
}
