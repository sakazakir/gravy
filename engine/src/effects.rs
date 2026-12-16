//! 今ターンの効果（`Game::eff`、Talishar の currentTurnEffects）の ID の宣言表。
//!
//! 効果を足すときは下の `effects!` に 1 行足すだけでよい（効果の処理そのものは各カードのモジュールに書く）。1 行から作るもの:
//! - 定数 `E_*`（`effects::<モジュール>` に置き、`game.rs`・`cards/*.rs` が `pub use` で今までの場所に出す）
//! - `cards::effect_name`（Talishar の効果の名前）・`cards::effect_card`（元のカード）の表
//! - 観測の区間（`obs.rs`）に入れる ID と名前の並び（区間ごとに、この表の行の順）
//! - ダメージを防ぐ効果（PROCESSDAMAGEPREVENTION の選択肢、行動 A_EFFECT で選ぶ）の印
//!
//! 行の形: `定数名 = ID, "Talishar の名前", 元のカード（cards_gen の定数）, 観測の区間[("観測の名前")] [, prevent];`
//! - ID は観測と行動番号に効くので、既存の値は変えない。新しい効果は空いている ID を使う（1..=254。`Game::ctx` は u16 で CTX_EFFECT = 0x1000 なのでカード ID・印とは重ならない）。
//! - 観測の区間: `G`（全体の効果。区間 eff.*）・`V2`（v2.*）・`K1`（k1.*）・`K3`（v2k3.*）は名前を付ける。`K2` は obs.rs の
//!   v2 K2 の区間が個別に数える（名前なし）。区間の並び（= 観測の並び）はこの表の行の順なので、区間の途中に行を挟まない
//!   （新しい区間を足すときは obs.rs に区間を足し、OBS_DIM が変わることを学習側に知らせる）。
//! - `prevent`: 行動 A_EFFECT の引数は効果 ID の下 6 ビット（区間は `A_EFFECT_SPAN` = 64）。`prevent` の効果どうしで
//!   下 6 ビットが重なるとコンパイルが止まる。

use crate::cards_gen::*;

/// 行動 A_EFFECT の区間の大きさ（引数 = 効果 ID の下 6 ビット）。
pub const A_EFFECT_SPAN: usize = 64;

/// 観測の区間。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Obs {
    /// 全体の効果の区間（obs.rs の EFF_IDS）
    G,
    /// v2（Levia）の区間
    V2,
    /// v2 K1 の区間
    K1,
    /// v2 K2 の区間（obs.rs が個別に数える）
    K2,
    /// v2 K3 の区間
    K3,
}

/// 宣言表の 1 行。
#[derive(Clone, Copy, Debug)]
pub struct EffDef {
    pub id: u8,
    /// 定数名（`E_*`）
    pub konst: &'static str,
    /// Talishar の効果の名前（currentTurnEffects の ID）
    pub name: &'static str,
    /// 元のカード
    pub card: crate::types::CardId,
    pub obs: Obs,
    /// 観測の名前（`K2` は空）
    pub obs_name: &'static str,
    /// ダメージを防ぐ効果（A_EFFECT で選ぶ）
    pub prevent: bool,
}

macro_rules! effects {
    (@oname) => { "" };
    (@oname $n:literal) => { $n };
    (@prevent) => { false };
    (@prevent prevent) => { true };
    ($(
        $(#[$gm:meta])*
        mod $m:ident {
            $(
                $(#[$em:meta])*
                $c:ident = $id:literal, $tal:literal, $card:ident, $sec:ident $(($oname:literal))? $(, $prev:ident)?;
            )*
        }
    )*) => {
        $(
            $(#[$gm])*
            pub mod $m {
                $( $(#[$em])* pub const $c: u8 = $id; )*
            }
        )*
        /// 宣言表の全行（表の順）。
        pub const EFFECTS: &[EffDef] = &[$($(
            EffDef {
                id: $id,
                konst: stringify!($c),
                name: $tal,
                card: $card,
                obs: Obs::$sec,
                obs_name: effects!(@oname $($oname)?),
                prevent: effects!(@prevent $($prev)?),
            },
        )*)*];
    };
}

effects! {
    /// v1（game.rs）
    mod base {
        /// 今ターン青が墓地に置かれた（watery grave を墓地からプレイ可）
        E_GRAVY = 1, "gravy_bones_shipwrecked_looter", GRAVY_BONES_SHIPWRECKED_LOOTER, G("eff.gravy");
        /// Avast Ye!: 次の Pirate の Ally の攻撃に go again と「ヒット時 Gold」
        E_AVAST = 2, "avast_ye_blue", AVAST_YE_BLUE, G("eff.avast");
        /// Gold-Baited Hook: 次の Pirate の攻撃に「ヒット時 Gold を奪う、なければ作る」
        E_HOOK = 3, "gold_baited_hook", GOLD_BAITED_HOOK, G("eff.hook");
        /// Prismatic Leyline: 次の赤の攻撃 +1
        E_LEYLINE = 4, "prismatic_leyline_yellow-RED", PRISMATIC_LEYLINE_YELLOW, G("eff.leyline_r");
        /// Mage Master Boots
        E_BOOTS = 5, "mage_master_boots", MAGE_MASTER_BOOTS, G("eff.boots");
        /// Goldkiss Rum: 次のアクションに go again
        E_GOLDKISS = 6, "goldkiss_rum", GOLDKISS_RUM, G("eff.goldkiss");
        /// Goldkiss Rum: Pirate でないヒーローはアンタップできない（Gravy は Pirate なので意味なし）
        E_GOLDKISS_PREV = 7, "goldkiss_rum-PREVENTION", GOLDKISS_RUM, G("eff.goldkiss_prev");
        /// Jittery Bones の go again
        E_JITTERY = 8, "jittery_bones_blue", JITTERY_BONES_BLUE, G("eff.jittery");
        /// Chum: 相手（player）はこの Ally（uid）を攻撃対象にしなければならない
        E_CHUM = 9, "chum_friendly_first_mate_yellow", CHUM_FRIENDLY_FIRST_MATE_YELLOW, G("eff.chum");
        /// Anka: player が次に引いたとき 1 枚捨てる
        E_ANKA = 10, "anka_drag_under_yellow", ANKA_DRAG_UNDER_YELLOW, G("eff.anka");
        /// Sawbones: 次のダメージを 1 軽減
        E_SAWBONES = 11, "sawbones_dock_hand_yellow", SAWBONES_DOCK_HAND_YELLOW, G("eff.sawbones"), prevent;
        /// Fearless Confrontation: 攻撃 -1、dominate を失う
        E_FEARLESS = 12, "fearless_confrontation_blue", FEARLESS_CONFRONTATION_BLUE, G("eff.fearless");
        /// Carrion Crown（効果の印）
        E_CARRION = 13, "carrion_crown", CARRION_CROWN, G("eff.carrion");
        /// Prismatic Leyline: 次の黄の攻撃 +2（E_LEYLINE は赤 +1）
        E_LEY_Y = 14, "prismatic_leyline_yellow-YELLOW", PRISMATIC_LEYLINE_YELLOW, G("eff.leyline_y");
        /// Prismatic Leyline: 次の青の攻撃 +3
        E_LEY_B = 15, "prismatic_leyline_yellow-BLUE", PRISMATIC_LEYLINE_YELLOW, G("eff.leyline_b");
    }
    /// v1.1 K1（cards/v11_k1.rs、範囲 16〜39）
    mod v11_k1 {
        /// loot_the_hold_blue: 次の Pirate の Ally の攻撃に「ヒーローに命中 → Gold、相手が 1 枚捨てる」
        E_LOOT_H = 16, "loot_the_hold_blue", LOOT_THE_HOLD_BLUE, G("eff.loot_the_hold");
        /// loot_the_arsenal_blue: 次の Pirate の Ally の攻撃に「ヒーローに命中 → 相手のアーセナルを破壊、Gold」
        E_LOOT_A = 17, "loot_the_arsenal_blue", LOOT_THE_ARSENAL_BLUE, G("eff.loot_the_arsenal");
        /// last_ditch_effort_blue: この攻撃に +4（デッキ 0 枚でプレイしたとき）
        E_LDE = 18, "last_ditch_effort_blue", LAST_DITCH_EFFORT_BLUE, G("eff.last_ditch");
        /// skeletal_puppetry_blue: 次の Ally の攻撃に +1 と go again
        E_PUPPETRY = 19, "skeletal_puppetry_blue", SKELETAL_PUPPETRY_BLUE, G("eff.puppetry");
        /// skeletal_puppetry_blue-PAID: 代替コストを払った印（コストの計算で消える）
        E_PUP_PAID = 20, "skeletal_puppetry_blue-PAID", SKELETAL_PUPPETRY_BLUE, G("eff.puppetry_paid");
        /// cheating_scoundrel_red-BUFF: 次の攻撃アクションカードに +3 と「攻撃時に wager」
        E_CS_BUFF = 21, "cheating_scoundrel_red-BUFF", CHEATING_SCOUNDREL_RED, G("eff.scoundrel_buff");
        /// cheating_scoundrel_red-WAGER: 次に wager に負けそうなとき、捨てて勝ちに変えてよい
        E_CS_WAGER = 22, "cheating_scoundrel_red-WAGER", CHEATING_SCOUNDREL_RED, G("eff.scoundrel_wager");
        /// cheating_scoundrel_red: このリンクの wager の印（ResolveWagers で消える）
        E_CS_MARK = 23, "cheating_scoundrel_red", CHEATING_SCOUNDREL_RED, G("eff.scoundrel_mark");
    }
    /// v1.1 K2（cards/v11_k2.rs、範囲 40〜42）
    mod v11_k2 {
        /// Jittery Bones（赤）の go again（効果の名前はカード ID: SEAShared.php:439-440）
        E_JITTERY_RED = 40, "jittery_bones_red", JITTERY_BONES_RED, G("eff.jittery_red");
        /// Jittery Bones（黄）の go again
        E_JITTERY_YELLOW = 41, "jittery_bones_yellow", JITTERY_BONES_YELLOW, G("eff.jittery_yellow");
        /// Restless Bones（青）の go again
        E_RESTLESS = 42, "restless_bones_blue", RESTLESS_BONES_BLUE, G("eff.restless");
    }
    /// v1.1 K4（cards/v11_k4.rs）
    mod v11_k4 {
        /// Give No Quarter の効果（"give_no_quarter_blue"）。`uid` = 残り回数（CardLogic.php:251-252 で 2 から）。
        E_GNQ = 80, "give_no_quarter_blue", GIVE_NO_QUARTER_BLUE, G("eff.give_no_quarter");
    }
    /// v2 K3（cards/levia_k3.rs、範囲 43〜63）
    mod levia_k3 {
        /// Battle Clearing Bellow「次の元のパワー 6 以上の攻撃 +6」（IARCards.php:2272-2291）。`uid` = 0 はまだ付いていない
        /// （AppliestoUniqueID が -1）、1 は付いた（EffectNeedsAttaching: 付くまで働かず、リンクの終わりにも消えない）
        E_BCB = 43, "battle_clearing_bellow_blue", BATTLE_CLEARING_BELLOW_BLUE, K3("eff.battle_clearing_bellow");
        /// Exorcism「次の攻撃 +3、ヒーローに命中したら相手の追放を全部裏向きに」（IARCards.php:4815-4845）
        E_EXOR = 44, "exorcism_red", EXORCISM_RED, K3("eff.exorcism");
        /// Quickdodge Flexors「元の防御値 2」（HNTShared.php:683-685、CardLogic.php:4614。チェインが閉じると消える:
        /// RemoveThisLinkEffects、CurrentEffectAbilities.php:661）
        E_FLEX = 45, "quickdodge_flexors", QUICKDODGE_FLEXORS, K3("eff.quickdodge_flexors");
    }
    /// v2（cards/levia.rs、範囲 90〜99）
    mod levia {
        /// Endless Maw の「この攻撃 +3」（MONShared.php:102,152）
        E_MAW = 90, "endless_maw_red", ENDLESS_MAW_RED, V2("eff.endless_maw");
        /// Dread Screamer の go again（CurrentEffectAbilities.php:1773-1775、MONShared.php:155）
        E_SCREAM_R = 91, "dread_screamer_red", DREAD_SCREAMER_RED, V2("eff.dread_screamer_r");
        E_SCREAM_B = 92, "dread_screamer_blue", DREAD_SCREAMER_BLUE, V2("eff.dread_screamer_b");
        /// Bloodrush Bellow「Brute の攻撃 +2」（WTRShared.php:62,123。ターンの終わりまで残る: CurrentEffectAbilities.php:2151）
        E_BELLOW = 93, "bloodrush_bellow_yellow", BLOODRUSH_BELLOW_YELLOW, V2("eff.bloodrush_bellow");
        /// "bloodrush_bellow_yellow-GOAGAIN"（CurrentEffectAbilities.php:1678。非アタックアクションの go again で消える）
        E_BELLOW_GA = 94, "bloodrush_bellow_yellow-GOAGAIN", BLOODRUSH_BELLOW_YELLOW, V2("eff.bloodrush_bellow_ga");
        /// Gauntlets of Tyrannical Rex「次の攻撃 +1」（SUPCards.php:1836-1845）
        E_GAUNT = 95, "gauntlets_of_tyrannical_rex", GAUNTLETS_OF_TYRANNICAL_REX, V2("eff.gauntlets_rex");
        /// Savage Sash「6 以上のパワーの攻撃アクションのコスト -1」（PlayAbilities.php:7、CurrentEffectAbilities.php:926-928。消えない）
        E_SASH = 96, "savage_sash", SAVAGE_SASH, V2("eff.savage_sash");
    }
    /// v2 K1（cards/levia_k1.rs、範囲 100〜109）
    mod levia_k1 {
        /// "consuming_lash_yellow": 次の攻撃に go again（IARCards.php:2410-2420）
        E_LASH = 101, "consuming_lash_yellow", CONSUMING_LASH_YELLOW, K1("eff.consuming_lash");
        /// "fallen_herald_yellow": 次のダメージを合計 4 まで防ぐ（uid = 残りの量。IARCards.php:6642-6652、FloatingPrevention OMNShared.php:135-147）。
        /// 防ぐ効果の選択（A_EFFECT、区間 64）の引数は効果 ID の下 6 ビット（102 → 38）
        E_HERALD = 102, "fallen_herald_yellow", FALLEN_HERALD_YELLOW, K1("eff.fallen_herald"), prevent;
    }
    /// v2 K2（cards/levia_k2.rs、範囲 110〜125）
    mod levia_k2 {
        /// "shadowrealm_horror_red-BUFF"（+1。MSTCards.php:2095,2103）
        E_HORROR_BUFF = 110, "shadowrealm_horror_red-BUFF", SHADOWREALM_HORROR_RED, K2;
        /// "shadowrealm_horror_red-GOAGAIN"（MSTCards.php:2096,2107）
        E_HORROR_GA = 111, "shadowrealm_horror_red-GOAGAIN", SHADOWREALM_HORROR_RED, K2;
        /// "shadowrealm_horror_red-PLAY"（追放した 3 枚のうち 1 枚をプレイできる。MONBrute.php:93-96）。uid = 追放領域の位置 | 枚数<<8
        E_HORROR_PLAY = 112, "shadowrealm_horror_red-PLAY", SHADOWREALM_HORROR_RED, K2;
        /// "soul_harvest_blue-n"（n = 1..6、+n。MONCards.php:3675,3684）。ID は E_SOUL1 + n - 1
        E_SOUL1 = 113, "soul_harvest_blue-1", SOUL_HARVEST_BLUE, K2;
        E_SOUL2 = 114, "soul_harvest_blue-2", SOUL_HARVEST_BLUE, K2;
        E_SOUL3 = 115, "soul_harvest_blue-3", SOUL_HARVEST_BLUE, K2;
        E_SOUL4 = 116, "soul_harvest_blue-4", SOUL_HARVEST_BLUE, K2;
        E_SOUL5 = 117, "soul_harvest_blue-5", SOUL_HARVEST_BLUE, K2;
        E_SOUL6 = 118, "soul_harvest_blue-6", SOUL_HARVEST_BLUE, K2;
        /// "gate_to_iarathael"（追放領域の 1 枚をプレイできる。IARCards.php:903-950）。uid = 追放領域の位置 | 1<<8
        E_GATE = 119, "gate_to_iarathael", GATE_TO_IARATHAEL, K2;
        /// "blasmophet_the_insatiable_hunger"（追放領域の Blood Debt の A・AA を 1 回プレイできる。IARCards.php:1444-1506）。uid = その Ally の uid
        E_HUNGER = 120, "blasmophet_the_insatiable_hunger", BLASMOPHET_THE_INSATIABLE_HUNGER, K2;
    }
    /// v3 担当 A（cards/viserai_basic.rs、範囲 121〜127）。観測は K2 の区間（obs.rs が個別に数えないので観測には入らない。攻撃のパワーで見える）
    mod viserai_basic {
        /// Murmuring Gloomblade を Usurp してプレイした（+2。IARCards.php:6477-6487）
        E_GLOOM_R = 121, "murmuring_gloomblade_red", MURMURING_GLOOMBLADE_RED, K2;
        E_GLOOM_B = 122, "murmuring_gloomblade_blue", MURMURING_GLOOMBLADE_BLUE, K2;
    }
    /// v3 担当 B（cards/viserai_k1.rs、範囲 136〜155）。Gloomblade は usurp したら「この攻撃 +2」（効果の名前はカード ID）
    mod viserai_k1 {
        E_CULL = 136, "cullingsong_gloomblade_red", CULLINGSONG_GLOOMBLADE_RED, G("eff.cullingsong");
        E_DEMON_R = 137, "demonbound_gloomblade_red", DEMONBOUND_GLOOMBLADE_RED, G("eff.demonbound_r");
        E_DEMON_B = 138, "demonbound_gloomblade_blue", DEMONBOUND_GLOOMBLADE_BLUE, G("eff.demonbound_b");
        E_BFRENZY_R = 139, "bloodfrenzy_gloomblade_red", BLOODFRENZY_GLOOMBLADE_RED, G("eff.bloodfrenzy_r");
        E_BFRENZY_B = 140, "bloodfrenzy_gloomblade_blue", BLOODFRENZY_GLOOMBLADE_BLUE, G("eff.bloodfrenzy_b");
        E_BSONG = 141, "bloodsong_gloomblade_red", BLOODSONG_GLOOMBLADE_RED, G("eff.bloodsong");
        E_PLUNDER = 142, "plundersong_gloomblade_red", PLUNDERSONG_GLOOMBLADE_RED, G("eff.plundersong");
        E_SINSPEAK = 143, "sinspeaker_gloomblade_red", SINSPEAKER_GLOOMBLADE_RED, G("eff.sinspeaker");
        /// Swarming Gloomveil のヒット: 受けたプレイヤーへの秘術ダメージは防げない（EVRShared.php:598-600、CoreLogic.php:713-714）
        E_SWARM = 144, "swarming_gloomveil_red", SWARMING_GLOOMVEIL_RED, G("eff.swarming_gloomveil");
        /// Mordred Tide: このターン Runechant を作るたびに +1 枚（AuraAbilities.php:93）
        E_MORDRED = 145, "mordred_tide_red", MORDRED_TIDE_RED, G("eff.mordred_tide");
        /// Revel in Runeblood: 終了フェイズに Runechant を全部壊す（CurrentEffectAbilities.php:2295-2300）
        E_REVEL = 146, "revel_in_runeblood_red", REVEL_IN_RUNEBLOOD_RED, G("eff.revel_in_runeblood");
    }
    /// v3 担当 C（cards/viserai_k2.rs）
    mod viserai_k2 {
        /// Otherworldly Sins: 次の Shadow / Runeblade の攻撃 +3（IARCards.php:2147-2179）
        E_OTHERWORLDLY = 156, "otherworldly_sins_red", OTHERWORLDLY_SINS_RED, G("eff.otherworldly_sins");
        /// Embrace Ursur 赤: この攻撃に go again（IARCards.php:4527、4556-4558）
        E_EMBRACE_RED = 157, "embrace_ursur_red", EMBRACE_URSUR_RED, G("eff.embrace_ursur_red");
        /// Embrace Ursur 青
        E_EMBRACE_BLUE = 158, "embrace_ursur_blue", EMBRACE_URSUR_BLUE, G("eff.embrace_ursur_blue");
        /// Shadow of Ursur: この攻撃に go again（MONCards.php:3484、3492-3494）
        E_SHADOW_URSUR = 159, "shadow_of_ursur_blue", SHADOW_OF_URSUR_BLUE, G("eff.shadow_of_ursur");
        /// Corrupt and Conquer（追放から）: 防御リアクション不可（CardDictionary.php:3299）
        E_CORRUPT = 160, "corrupt_and_conquer_red", CORRUPT_AND_CONQUER_RED, G("eff.corrupt_and_conquer");
    }
    /// v3 K3（cards/viserai_k3.rs、範囲 181〜200）
    mod viserai_k3 {
        /// Looking for a Scrap「パワー 1 のカードを墓地から追放したら +1 と go again」（OUTShared.php:104,158,416-421）
        E_SCRAP_R = 181, "looking_for_a_scrap_red", LOOKING_FOR_A_SCRAP_RED, G("eff.scrap_r");
        E_SCRAP_Y = 182, "looking_for_a_scrap_yellow", LOOKING_FOR_A_SCRAP_YELLOW, G("eff.scrap_y");
        E_SCRAP_B = 183, "looking_for_a_scrap_blue", LOOKING_FOR_A_SCRAP_BLUE, G("eff.scrap_b");
        /// Pummel「この攻撃 +4、ヒーローに命中したら相手は 1 枚捨てる」（WTRShared.php:93,143,363-365、CardLogic.php:1431-1438）
        E_PUMMEL = 184, "pummel_red", PUMMEL_RED, G("eff.pummel");
    }
    /// v3 担当 G（cards/viserai_g.rs、範囲 185〜195）
    mod viserai_g {
        /// Succumb to Temptation: Runeblade の攻撃アクションがヒーローに当たったら相手の手札を 1 枚選んで捨てさせる（ROSShared.php:226-229、
        /// CurrentEffectAbilities.php:50-55,1367-1372,2253）
        E_SUCCUMB = 185, "succumb_to_temptation_yellow", SUCCUMB_TO_TEMPTATION_YELLOW, G("eff.succumb");
    }
    /// v3 担当 H（cards/viserai_h.rs、範囲 221〜225。観測は K3 の区間の末尾）
    mod viserai_h {
        /// "permanent_interment_blue": 裏向きにした 1 枚ごとに今の攻撃 +1（IARCards.php:8220、CombatEffectActive :8240、EffectPowerModifier :8244）
        E_PERM_INTERMENT = 221, "permanent_interment_blue", PERMANENT_INTERMENT_BLUE, K3("eff.permanent_interment");
    }
    /// v3 K5（cards/viserai_k5.rs、範囲 201〜220。観測は v2 K1 の区間 k1.* の末尾）
    mod viserai_k5 {
        /// "consuming_strength_yellow": 次の攻撃 +2（IARCards.php:2357-2367。AddCurrentTurnEffectNextAttack）
        E_STRENGTH = 201, "consuming_strength_yellow", CONSUMING_STRENGTH_YELLOW, K1("eff.consuming_strength");
        /// "snapdragon_scalers": 今の攻撃に go again（WTRShared.php:316-318、CombatEffectActive :136、DoesCurrentTurnEffectGrantGoAgain
        /// CurrentEffectAbilities.php:1753-1770）
        E_SNAP = 202, "snapdragon_scalers", SNAPDRAGON_SCALERS, K1("eff.snapdragon_scalers");
    }
    /// v3 担当 L（cards/viserai_l.rs、範囲 246〜255。観測は v2 K1 の区間 k1.* の末尾）
    mod viserai_l {
        /// "consuming_appetite_yellow": Blasmophet, the Insatiable Hunger が攻撃できる（タップ）・その攻撃に go again（IARCards.php:4627-4648、
        /// AllyAbilities.php:688-721、CardDictionary.php:1176）
        E_APPETITE = 246, "consuming_appetite_yellow", CONSUMING_APPETITE_YELLOW, K1("eff.consuming_appetite");
        /// "nourishing_emptiness_red": 知性 +1（MONGeneric.php:78、CurrentEffectAbilities.php:1951）
        E_NOURISH = 247, "nourishing_emptiness_red", NOURISHING_EMPTINESS_RED, K1("eff.nourishing_emptiness");
        /// "swing_big_red": チェインが閉じたときにダメージ 0 なら防御側が Quicken を作る（EVRShared.php:187-191、CombatChain.php:1382-1386）
        E_SWING = 248, "swing_big_red", SWING_BIG_RED, K1("eff.swing_big");
        /// "quicken": 今の攻撃に go again（WTRCards.php:2073-2089）
        E_QUICKEN = 249, "quicken", QUICKEN, K1("eff.quicken");
    }
    /// v3 担当 F（cards/viserai_f.rs、範囲 161〜170）
    mod viserai_f {
        /// Machinations of Dominion: Runeblade の攻撃アクションに、このターンにオーラを出した・作った（CS_NumAuras ≥ 1）なら go again
        /// （ROSShared.php:57,225-228、CurrentEffectAbilities.php:1842-1844）
        E_MACH = 161, "machinations_of_dominion_blue", MACHINATIONS_OF_DOMINION_BLUE, G("eff.machinations");
    }
    /// v3 担当 K（cards/viserai_k.rs、範囲 236〜245）
    mod viserai_k {
        /// Haunting Rendition: 次のダメージを 2 まで防ぐ（残りが 2 のときに使うと Runechant）。uid = 残りの量
        /// （CardLogic.php:1852-1854、CurrentEffectAbilities.php:1098-1100,1367-1375）。照合の名前は "-<残り>" つき
        E_HAUNT = 236, "haunting_rendition_red", HAUNTING_RENDITION_RED, G("eff.haunting_rendition"), prevent;
        /// Shelter from the Storm: ダメージ 1 回ごとに 1 防ぐ、3 回（CardLogic.php:1864-1866、CurrentEffectAbilities.php:1109-1111,
        /// 1387-1393、CoreLogic.php:885-898）。uid = 名前の数 | NumUses << 8
        E_SHELTER = 237, "shelter_from_the_storm_red", SHELTER_FROM_THE_STORM_RED, G("eff.shelter_from_the_storm"), prevent;
    }
    /// v3 担当 O（cards/viserai_o.rs、範囲 238〜245。観測は v2 K1 の区間 k1.* の末尾）
    mod viserai_o {
        /// Painful Passage: 追放したカードを追放から出して攻撃したらその攻撃 +3（SUPCards.php:2789-2795、IsCombatEffectLimited
        /// CardLogic.php:268-289）。uid = 追放の位置（viserai_o の UID_*）
        E_PP_BUFF = 238, "painful_passage_red-buff", PAINFUL_PASSAGE_RED, K1("eff.painful_passage_buff");
        /// Painful Passage: 同じく go again（SUPCards.php:2801-2803）
        E_PP_GA = 239, "painful_passage_red-go_again", PAINFUL_PASSAGE_RED, K1("eff.painful_passage_go_again");
    }
}

// ---------------- 表から作るもの（すべて const。実行時の確保なし） ----------------

/// 効果 ID → 表の行の添字（無い ID は 0xFF）。重複・範囲外の ID はここでコンパイルが止まる。
const ROW: [u8; 256] = {
    assert!(EFFECTS.len() < 0xFF, "効果が多すぎる");
    let mut t = [0xFFu8; 256];
    let mut i = 0;
    while i < EFFECTS.len() {
        let id = EFFECTS[i].id;
        assert!(id >= 1 && id < 0xFF, "効果 ID は 1..=254");
        assert!(t[id as usize] == 0xFF, "効果 ID が重複している");
        t[id as usize] = i as u8;
        i += 1;
    }
    t
};

/// A_EFFECT の引数（効果 ID の下 6 ビット）。
#[inline(always)]
pub const fn action_arg(id: u8) -> u8 {
    id & (A_EFFECT_SPAN as u8 - 1)
}

/// ダメージを防ぐ効果（A_EFFECT で選ぶ）の印。A_EFFECT の引数が重なるとコンパイルが止まる（区間 64 の上限）。
const PREVENT: [bool; 256] = {
    let mut t = [false; 256];
    let mut used = [false; A_EFFECT_SPAN];
    let mut i = 0;
    while i < EFFECTS.len() {
        let e = EFFECTS[i];
        if e.prevent {
            let a = action_arg(e.id) as usize;
            assert!(!used[a], "ダメージを防ぐ効果どうしで A_EFFECT の引数（ID の下 6 ビット）が重なる。区間 64 を超える");
            used[a] = true;
            t[e.id as usize] = true;
        }
        i += 1;
    }
    t
};

/// ダメージを防ぐ効果（PROCESSDAMAGEPREVENTION の選択肢になる）か。
#[inline(always)]
pub fn is_prevent(id: u8) -> bool {
    PREVENT[id as usize]
}

/// 効果 ID → Talishar の効果の名前（無い ID は "?"）。
pub const NAME: [&str; 256] = {
    let mut t = ["?"; 256];
    let mut i = 0;
    while i < EFFECTS.len() {
        t[EFFECTS[i].id as usize] = EFFECTS[i].name;
        i += 1;
    }
    t
};

/// 効果 ID → 元のカード（無い ID は 0）。
pub const CARD: [crate::types::CardId; 256] = {
    let mut t = [0 as crate::types::CardId; 256];
    let mut i = 0;
    while i < EFFECTS.len() {
        t[EFFECTS[i].id as usize] = EFFECTS[i].card;
        i += 1;
    }
    t
};

/// 効果 ID が表にあるか。
#[inline(always)]
pub fn is_declared(id: u8) -> bool {
    ROW[id as usize] != 0xFF
}

/// 区間 `s` の行の数。
pub const fn count(s: Obs) -> usize {
    let mut n = 0;
    let mut i = 0;
    while i < EFFECTS.len() {
        if EFFECTS[i].obs as u8 == s as u8 {
            n += 1;
        }
        i += 1;
    }
    n
}

/// 区間 `s` の ID の並び（表の順）。
pub const fn ids<const N: usize>(s: Obs) -> [u8; N] {
    let mut t = [0u8; N];
    let (mut i, mut k) = (0, 0);
    while i < EFFECTS.len() {
        if EFFECTS[i].obs as u8 == s as u8 {
            t[k] = EFFECTS[i].id;
            k += 1;
        }
        i += 1;
    }
    assert!(k == N, "区間の長さが合わない");
    t
}

/// 区間 `s` の観測の名前の並び（表の順）。
pub const fn names<const N: usize>(s: Obs) -> [&'static str; N] {
    let mut t = [""; N];
    let (mut i, mut k) = (0, 0);
    while i < EFFECTS.len() {
        if EFFECTS[i].obs as u8 == s as u8 {
            t[k] = EFFECTS[i].obs_name;
            k += 1;
        }
        i += 1;
    }
    assert!(k == N, "区間の長さが合わない");
    t
}

/// 区間ごとの ID の並び（obs.rs が使う。並び = 観測の並び）。
pub const N_OBS_G: usize = count(Obs::G);
pub const OBS_G_IDS: [u8; N_OBS_G] = ids(Obs::G);
pub const OBS_G_NAMES: [&str; N_OBS_G] = names(Obs::G);
pub const N_OBS_V2: usize = count(Obs::V2);
pub const OBS_V2_IDS: [u8; N_OBS_V2] = ids(Obs::V2);
pub const OBS_V2_NAMES: [&str; N_OBS_V2] = names(Obs::V2);
pub const N_OBS_K1: usize = count(Obs::K1);
pub const OBS_K1_IDS: [u8; N_OBS_K1] = ids(Obs::K1);
pub const OBS_K1_NAMES: [&str; N_OBS_K1] = names(Obs::K1);
pub const N_OBS_K3: usize = count(Obs::K3);
pub const OBS_K3_IDS: [u8; N_OBS_K3] = ids(Obs::K3);
pub const OBS_K3_NAMES: [&str; N_OBS_K3] = names(Obs::K3);

/// 名前を付ける区間の行に名前があり、K2 の行に名前が無いこと（コンパイル時）。
const _: () = {
    let mut i = 0;
    while i < EFFECTS.len() {
        let e = EFFECTS[i];
        let named = !matches!(e.obs, Obs::K2);
        assert!(named == !e.obs_name.is_empty(), "観測の名前は G・V2・K1・K3 の行にだけ付ける");
        i += 1;
    }
};
