//! 観測の符号化（学習・探索用。ルールとは別のモジュール。版番号 `OBS_VERSION` つき）。
//!
//! - 方策の観測 `write_policy_obs`: 席 `viewer` から見える情報だけ（`OBS_DIM` バイトの u8）。
//!   人が見られる情報（公開ゾーン、枚数、自分の手札・アーセナル）と、自分のリストから導ける情報（自分のデッキの残りの内訳）、
//!   既知情報（know.rs: 自分が知っている自分のデッキの上、相手のデッキの上の公開カード、相手・自分について「デッキにある」
//!   「手札にある」「どこかにある」と全員が知っているカード）を入れる。
//!   **入れない**: 相手の手札の中身、相手の裏向きアーセナル、両者のデッキの順番（知っている所を除く）、
//!   **相手のデッキリスト**（版 1 にあった「相手の見えていないカードの合計の内訳」は相手のリストを知っている前提なので外した）。
//! - critic 用の追加 `write_critic_extra`: 隠れ情報（相手の手札・裏向きアーセナル・デッキの内訳、両者のデッキの上から `TOP_K` 枚）。
//! - `obs_layout()` / `critic_layout()`: 各区間の（名前、長さ、最大値の目安）。Python 側の正規化（1/最大値）と解析に使う。
//!
//! 符号化は 1 本の関数（`encode_policy`）を「書き込み」と「区間の名前の記録」の 2 つの受け手で呼ぶので、
//! 書き込みと名前の表がずれない（テストで長さの合計 == OBS_DIM を確かめる）。書き込みの経路は確保なし。
//! 値は 0..=255 に切り詰める。符号つきの値は「正の部分」「負の部分」の 2 次元に分ける。
//! 席に依らない（me = viewer、op = 相手。席の番号そのものは入れない）ので、席を入れ替えた局面は同じ観測になる。
//!
//! カードの種類の次元は「表にあるカードの数」`NC`（= cards_gen::N_CARDS - 1。ID 順）。カードを表に足すと `NC` が増え、
//! カードの区間の後ろの区間の位置がずれるので `OBS_DIM` が変わる（版は同じ番号のまま、Python 側は OBS_DIM と obs_layout() の
//! 名前で区間を引く）。学習済みのネットを引き継ぐときは、区間の名前と ID 順の並び（新しいカードは各区間の末尾に入る）で
//! 重みを写す（engine/README.md「観測の版」）。

use crate::cards_gen::*;
use crate::game::*;
use crate::types::*;
use crate::view::{CardView, ALL, DROP};

/// 観測の版。中身・並びを変えたら上げる（学習済みのネットは版が違うと使えない）。
/// 版 3（v1.1）: フェイズ 25 種（CHOOSETRIGGERS・OPT）、効果 27 種（v1.1 のカードの効果）と Give No Quarter の残り回数、
/// Ally のスロット 24・力カウンター、今ターンに引いた枚数、OPT で見ているカード、攻撃対象の区間 25。
/// 版 4（v2: Levia）: カードの表が 107 種に（NC）、末尾に v2 の区間（追放の裏向き・TT、Blood Debt、6 以上のパワーの数、ダイス、
/// Levia のカードの効果 7 種、Blood Debt の誘発）。
/// 版 5（v2 の 47 枚の統合）: カードの表が 110 種に（Hunger・Gate・Vigor のトークン）、Ally の種類に Hunger、v2 の区間の後ろに
/// K1（k1.*）・K2（k2.*）・K3（v2k3.*）の区間。
/// 版 6（案 2・6）: カードの区間（枚数・one-hot）と Ally・装備の one-hot をビュー（view.rs `CardView`、その学習のカードの集合）だけで作る。
/// 全カードのビューの観測は版 5 と 1 バイトも同じ（名前・並び・OBS_DIM 5808）。行動番号もビューの関数になり、全カードのビューでも
/// カードの区間が 128 → 111（カード ID 0..=110）に縮んだ（N_ACTIONS 3260 → 2852）。版 5 のチェックポイントは train/remap.py が写す。
/// 版 7（v3: Viserai）: カードの表が 197 種（Viserai のプール・Runechant・Usurper・Quicken）、末尾に v3 の区間（席ごとに Runechant の数・
/// 今ターンに作った数・Gate を作った/使った数・失ったライフ・Blood Debt の攻撃の数・Usurper か・Runechant の誘発の層、全体に
/// 解決中の arcane ダメージ。15）。ミラーのビューでもこの区間が足されるので次元が 15 増える。版 6 の並びは data/obs_layouts/v6.json。
pub const OBS_VERSION: u32 = 7;

/// カードの種類の数（ID 1..N_CARDS-1。0 は「なし」なので入れない）。
pub const NC: usize = N_CARDS - 1;
/// critic に入れるデッキの上の枚数。
pub const TOP_K: usize = 4;
/// 方策に入れる既知のデッキの上の枚数（know::KTOP と同じ）。
pub const KN_TOP: usize = crate::know::KTOP;
/// 観測に入れる Ally のスロット数（場の上限 MAX_ALLY と同じ。スロット番号は行動 A_ALLY の引数）。
pub const OBS_ALLIES: usize = MAX_ALLY;
/// 装備（ヒーロー含む）のスロット数。
pub const OBS_EQUIP: usize = 6;
/// フェイズの one-hot の長さ（PH_M(0)..=PH_OPT(24)。21 = CHOOSETRIGGERS、22・23 は空き）。新しいフェイズを足したら広げる
/// （`uncovered` が範囲外を見つける）。
const N_PHASES: usize = crate::cards::viserai_k::PH_VK_SHOWDECK as usize + 1; // v3: 38 MULTISHOWCARDSDECK まで（36 DYNPITCH・33..=35 の複数選択も覆う。PR 32 のレビュー: 38 が one-hot から落ちていた）
const N_LK: usize = 13; // 層の種類 0..=12
const N_FROM: usize = 7; // F_NONE..=F_DECK
/// 観測に入れる今ターンの効果の ID（この並びが区間の並び。名前は EFF_NAMES）。宣言表 src/effects.rs の区間 G の行の順
/// （`uncovered` が表に無い ID を見つける）。
const EFF_IDS: [u8; crate::effects::N_OBS_G] = crate::effects::OBS_G_IDS;
const N_EFF_IDS: usize = EFF_IDS.len();
/// 効果 ID → EFF_IDS の添字（表に無い ID は 0xFF）。
const EFF_SLOT: [u8; 256] = {
    let mut t = [0xFFu8; 256];
    let mut i = 0;
    while i < N_EFF_IDS {
        t[EFF_IDS[i] as usize] = i as u8;
        i += 1;
    }
    t
};
/// OPT（Eye of Ophidia）で見るカードの枚数の上限。
const OPT_SEEN: usize = 2;

// Ally・装備スロットの one-hot の並びは cards_gen::ALLY_CARDS・EQUIP_CARDS のうちビューにあるもの。それ以外は「その他」。
// カードの区間（枚数・one-hot）はビュー（view.rs）のローカル番号で並ぶ。全カードのビューではカード ID 順（NC）。

// ---------------- 長さ（手で数えた値。tests/obs.rs で obs_layout() の合計と一致を確かめる） ----------------
// カードの区間の幅 nc（ビューの width）、装備・Ally の one-hot の長さ（ビューの equip_len・ally_len）の関数。
const fn equip_slot_dim(v: &CardView) -> usize {
    v.equip_len() + 3 + 2 + 3 + 1 // カード(なし・種類・その他)、状態、防御±、uses・on_chain・tapped、counters（v3）
}
const fn ally_slot_dim(v: &CardView) -> usize {
    v.ally_len() + 7 // カード(Ally の種類・その他)、life・power・used・tapped・chum・attacking・targeted
}
const PLAYER_SCALARS: usize = 24;
const fn player_dim(v: &CardView) -> usize {
    PLAYER_SCALARS + 3 + OBS_EQUIP * equip_slot_dim(v) + OBS_ALLIES * ally_slot_dim(v)
}
const fn global_dim(nc: usize) -> usize {
    N_PHASES * 2 + 4 + (nc + 1) * 3 + N_FROM + 3 + 4 + 2 * (N_EFF_IDS + 1)
}
const TARGET_DIM: usize = MAX_ALLY + 1; // ヒーロー、守る側の Ally スロット 0..MAX_ALLY-1
const fn chain_dim(nc: usize) -> usize {
    4 + (nc + 1) + 1 + N_FROM + TARGET_DIM + 2 + nc * 2 + 11
}
const fn layer_dim(nc: usize) -> usize {
    1 + N_LK + (nc + 1) + 1 + N_LK + nc * 2
}
const fn cardvec_dim(nc: usize) -> usize {
    nc * 12
}
const fn know_dim(nc: usize) -> usize {
    2 * KN_TOP * (nc + 1) + 5 + 6 * nc + OPT_SEEN * (nc + 1)
}
/// v2（Levia）の今ターンの効果（宣言表 src/effects.rs の区間 V2。この並びが区間の並び）
const V2_EFF_IDS: [u8; crate::effects::N_OBS_V2] = crate::effects::OBS_V2_IDS;
const V2_EFF_NAMES: [&str; crate::effects::N_OBS_V2] = crate::effects::OBS_V2_NAMES;
/// v2 の区間（観測の末尾に足した。既存の区間の名前・並びは変えない）: 席ごとに追放・Blood Debt・6 以上のパワーの数（8）と効果（7）、
/// 全体に Blood Debt の誘発の層（1）
const V2_DIM: usize = 2 * (8 + V2_EFF_IDS.len()) + 1;
/// v2 K1 の今ターンの効果（宣言表 src/effects.rs の区間 K1。V2 の区間のさらに後ろに足す。この並びが区間の並び）。
/// トークン（Blasmophet, the Insatiable Hunger・Gate to i'Arathael）の効果は K2 の区間（k2.*.eff.hunger・eff.gate）にある
const K1_EFF_IDS: [u8; crate::effects::N_OBS_K1] = crate::effects::OBS_K1_IDS;
const K1_EFF_NAMES: [&str; crate::effects::N_OBS_K1] = crate::effects::OBS_K1_NAMES;
/// v2 K1 の区間: 席ごとに効果 2 種の数と Fallen Herald の残りの軽減量（1）
const K1_DIM: usize = 2 * (K1_EFF_IDS.len() + 1);

/// v2 K2 の区間（K1 の後ろ。cards/levia_k2.rs）: 席ごとに効果 6 つと「追放領域のプレイできるカードの数」・
/// Gate to i'Arathael（オーラ）の数（8）、全体に複数選択のフェイズ・選んだ枚数・追放からのプレイ中・追放からの攻撃（4）
const K2_DIM: usize = 2 * 8 + 4;

/// v2 K3 の区間（K2 の後ろ。cards/levia_k3.rs）: 席ごとに効果 3 つ・Flexors の破壊予定・Base of the Mountain の追放の数・Vigor の数、
/// 全体に Exorcism の数（このリンク）
const V2K3_DIM: usize = 2 * (crate::effects::OBS_K3_IDS.len() + 3) + 1;

/// v3 の区間（V2K3 の後ろ。cards/viserai.rs）: 席ごとに Runechant の数・作った数・Gate の数・失ったライフ・Blood Debt の攻撃の数・
/// Usurper か・Runechant の誘発の数（7）、全体に解決中の秘術ダメージ（1）
const V3_DIM: usize = 2 * 15 + 1; // 席ごとに 7 + オーラ 8（PR 32 のレビュー）

/// ビュー v での方策の観測の長さ。
pub const fn obs_dim(v: &CardView) -> usize {
    let nc = v.width();
    global_dim(nc) + 2 * player_dim(v) + chain_dim(nc) + layer_dim(nc) + cardvec_dim(nc) + know_dim(nc) + V2_DIM + K1_DIM + K2_DIM + V2K3_DIM + V3_DIM
}
/// ビュー v での critic 用の追加の長さ。
pub const fn cobs_dim(v: &CardView) -> usize {
    let nc = v.width();
    nc * 3 + 2 * TOP_K * (nc + 1)
}
/// 全カードのビューでの方策の観測の長さ。
pub const OBS_DIM: usize = obs_dim(&ALL);
/// 全カードのビューでの critic 用の追加の長さ。
pub const COBS_DIM: usize = cobs_dim(&ALL);

/// 符号化の受け手（書き込み / 区間の名前の記録）。
trait Sink {
    /// スカラー 1 つ（0..=255 に切り詰める）。
    fn s(&mut self, pre: &'static str, name: &'static str, v: i32, max: u8);
    /// 符号つきのスカラー（正の部分と負の部分の 2 次元）。
    fn signed(&mut self, pre: &'static str, name: &'static str, v: i32, max: u8);
    /// one-hot（idx が len 以上なら何も立てない）。
    fn oh(&mut self, pre: &'static str, name: &'static str, len: usize, idx: usize);
    /// カードの one-hot（長さ ビューの幅 + 1。0 = なし、ローカル番号の位置を立てる。None・表に無い ID は何も立てない）。
    fn card_oh(&mut self, pre: &'static str, name: &'static str, card: Option<CardId>);
    /// ビュー（装備・Ally の one-hot の添字を引く）。
    fn view(&self) -> &CardView;
    /// カードの種類ごとの枚数の区間（ビューの幅の次元）を開き、そこへ数えるための先頭位置を返す。
    fn cards(&mut self, pre: &'static str, name: &'static str, max: u8) -> usize;
    /// `cards` で開いた区間に 1 枚足す（ID 0 は無視。裏向きのビットは落とす）。
    fn add(&mut self, base: usize, card: CardId);
}

struct Writer<'a> {
    out: &'a mut [u8],
    i: usize,
    v: &'a CardView,
}

impl Sink for Writer<'_> {
    #[inline(always)]
    fn s(&mut self, _: &'static str, _: &'static str, v: i32, _: u8) {
        self.out[self.i] = v.clamp(0, 255) as u8;
        self.i += 1;
    }
    #[inline(always)]
    fn signed(&mut self, _: &'static str, _: &'static str, v: i32, _: u8) {
        self.out[self.i] = v.clamp(0, 255) as u8;
        self.out[self.i + 1] = (-v).clamp(0, 255) as u8;
        self.i += 2;
    }
    #[inline(always)]
    fn oh(&mut self, _: &'static str, _: &'static str, len: usize, idx: usize) {
        if idx < len {
            self.out[self.i + idx] = 1;
        }
        self.i += len;
    }
    #[inline(always)]
    fn card_oh(&mut self, _: &'static str, _: &'static str, card: Option<CardId>) {
        let len = self.v.width() + 1;
        if let Some(c) = card {
            let l = self.v.loc(c);
            debug_assert!(l == DROP || l as usize <= self.v.n(), "ビューに無いカード {c}");
            // DROP（0xFFFF）は len（≤ N_CARDS + 1）以上なので立たない
            if (l as usize) < len {
                self.out[self.i + l as usize] = 1;
            }
        }
        self.i += len;
    }
    #[inline(always)]
    fn view(&self) -> &CardView {
        self.v
    }
    #[inline(always)]
    fn cards(&mut self, _: &'static str, _: &'static str, _: u8) -> usize {
        let b = self.i;
        self.i += self.v.width();
        b
    }
    #[inline(always)]
    fn add(&mut self, base: usize, card: CardId) {
        // ローカル番号 1..=幅 だけ数える（0 = なし、DROP = 表に無い ID は数えない）
        let l = self.v.loc(card) as usize;
        debug_assert!(l == DROP as usize || l <= self.v.n(), "ビューに無いカード {card}");
        if l.wrapping_sub(1) < self.v.width() {
            let x = &mut self.out[base + l - 1];
            *x = x.saturating_add(1);
        }
    }
}

struct Layout<'a> {
    v: Vec<(String, usize, u8)>,
    /// 区間の種類（SEG_*。v と同じ並び）
    kinds: Vec<u8>,
    view: &'a CardView,
}

/// 区間の種類（`obs_seg_kinds`）: 添字の区間、カードの枚数の区間、カードの one-hot、装備の one-hot、Ally の one-hot。
pub const SEG_INDEX: u8 = 0;
pub const SEG_COUNT: u8 = 1;
pub const SEG_ONEHOT: u8 = 2;
pub const SEG_EQUIP: u8 = 3;
pub const SEG_ALLY: u8 = 4;

impl Layout<'_> {
    fn push(&mut self, pre: &str, name: &str, len: usize, max: u8) {
        self.push_k(pre, name, len, max, SEG_INDEX);
    }
    fn push_k(&mut self, pre: &str, name: &str, len: usize, max: u8, kind: u8) {
        self.v.push((format!("{pre}{name}"), len, max.max(1)));
        self.kinds.push(kind);
    }
}

impl Sink for Layout<'_> {
    fn s(&mut self, pre: &'static str, name: &'static str, _: i32, max: u8) {
        self.push(pre, name, 1, max);
    }
    fn signed(&mut self, pre: &'static str, name: &'static str, _: i32, max: u8) {
        self.push(pre, &format!("{name}+"), 1, max);
        self.push(pre, &format!("{name}-"), 1, max);
    }
    fn oh(&mut self, pre: &'static str, name: &'static str, len: usize, _: usize) {
        let k = if name == "equip.card" {
            SEG_EQUIP
        } else if name == "ally.card" {
            SEG_ALLY
        } else {
            SEG_INDEX
        };
        self.push_k(pre, name, len, 1, k);
    }
    fn card_oh(&mut self, pre: &'static str, name: &'static str, _: Option<CardId>) {
        self.push_k(pre, name, self.view.width() + 1, 1, SEG_ONEHOT);
    }
    fn view(&self) -> &CardView {
        self.view
    }
    fn cards(&mut self, pre: &'static str, name: &'static str, max: u8) -> usize {
        self.push_k(pre, name, self.view.width(), max, SEG_COUNT);
        0
    }
    fn add(&mut self, _: usize, _: CardId) {}
}

#[inline]
fn opt_idx(x: Option<usize>) -> usize {
    x.unwrap_or(usize::MAX)
}

/// AB_NONE → 0、BTN_INSTANT → 1、BTN_ATTACK → 2（それ以外は立てない）。
#[inline]
fn ability_idx(a: u8) -> usize {
    match a {
        AB_NONE => 0,
        BTN_INSTANT => 1,
        BTN_ATTACK => 2,
        _ => usize::MAX,
    }
}

/// 1 プレイヤーの公開のスカラー・装備・Ally。
#[inline(always)]
fn encode_player<S: Sink>(g: &Game, p: u8, pre: &'static str, s: &mut S) {
    let pl = &g.p[p as usize];
    let mut down = 0;
    down += pl.grave.n_down() as i32;
    let mut gold = 0;
    let mut rum = 0;
    let mut items_other = 0;
    for &c in pl.items.as_slice() {
        match c {
            GOLD => gold += 1,
            GOLDKISS_RUM => rum += 1,
            _ => items_other += 1,
        }
    }
    let loan = pl.auras.count(LOAN_SHARK_YELLOW) as i32;
    // スカラー 23
    s.s(pre, "life", pl.life as i32, 40);
    s.signed(pre, "res", pl.res as i32, 6);
    s.signed(pre, "need", pl.need as i32, 6);
    s.s(pre, "n_hand", pl.hand.len() as i32, 8);
    s.s(pre, "n_deck", pl.deck.len() as i32, 60);
    s.s(pre, "n_grave", pl.grave.len() as i32, 40);
    s.s(pre, "n_grave_down", down, 10);
    s.s(pre, "n_pitch", pl.pitch.len() as i32, 6);
    s.s(pre, "n_banish", pl.banish.len() as i32, 4);
    s.s(pre, "has_arsenal", (pl.arsenal != 0) as i32, 1);
    s.s(pre, "arsenal_up", (pl.arsenal != 0 && pl.arsenal_up) as i32, 1);
    s.s(pre, "gold", gold, 6);
    s.s(pre, "goldkiss_rum", rum, 3);
    s.s(pre, "items_other", items_other, 2);
    s.s(pre, "loan_shark", loan, 2);
    s.s(pre, "n_allies", pl.n_allies as i32, 6);
    s.s(pre, "gold_created", pl.gold_created as i32, 4);
    s.s(pre, "allies_to_grave", pl.allies_to_grave as i32, 2);
    s.s(pre, "wg_played", pl.wg_played as i32, 2);
    s.s(pre, "next_naa_ga", pl.next_naa_ga as i32, 1);
    s.s(pre, "actions_played", pl.actions_played as i32, 6);
    // 今ターンに引いた枚数（公開の数。Balance of Justice が相手の値を読む）
    s.s(pre, "drawn", pl.drawn as i32, 4);
    // （res と need が 2 次元ずつなので、ここまでで 24）
    s.oh(pre, "ab_idx", 3, ability_idx(g.ab_idx[p as usize]));
    // 装備（スロットごと）
    for k in 0..OBS_EQUIP {
        let e = pl.chr[k];
        let present = k < pl.n_chr as usize && e.card != 0;
        let cidx = if !present { 0 } else { s.view().equip_idx(e.card) };
        let elen = s.view().equip_len();
        s.oh(pre, "equip.card", elen, cidx);
        s.oh(pre, "equip.status", 3, if present { e.status as usize } else { usize::MAX });
        s.signed(pre, "equip.def_counters", if present { e.def_counters as i32 } else { 0 }, 2);
        s.s(pre, "equip.uses", if present { e.uses as i32 } else { 0 }, 1);
        s.s(pre, "equip.on_chain", (present && e.on_chain) as i32, 1);
        s.s(pre, "equip.tapped", (present && e.tapped) as i32, 1);
        // v3: カウンター（Fyendal's Spring Tunic のエネルギー、Spellbound Creepers の数。公開）
        s.s(pre, "equip.counters", if present { e.counters as i32 } else { 0 }, 3);
    }
    // Ally（スロットごと。スロット番号は行動 A_ALLY の引数と同じ）
    let attacking_slot = if g.n_chain > 0 && g.chain[0].player == p && g.chain[0].from == F_PLAY {
        g.chain[0].idx as usize
    } else {
        usize::MAX
    };
    for k in 0..OBS_ALLIES {
        let present = k < pl.n_allies as usize;
        let a = pl.allies[k.min(MAX_ALLY - 1)];
        let cidx = if present { s.view().ally_idx(a.card) } else { usize::MAX };
        let alen = s.view().ally_len();
        s.oh(pre, "ally.card", alen, cidx);
        s.s(pre, "ally.life", if present { a.life as i32 } else { 0 }, 6);
        s.s(pre, "ally.power", if present { a.power as i32 } else { 0 }, 3); // +1 力カウンター（Moray le Fay）
        s.s(pre, "ally.used", (present && a.status == 1) as i32, 1);
        s.s(pre, "ally.tapped", (present && a.tapped) as i32, 1);
        let mut chum = false;
        if present {
            for e in &g.eff[..g.n_eff as usize] {
                chum |= e.id == E_CHUM && e.uid == a.uid;
            }
        }
        s.s(pre, "ally.chum_forced", chum as i32, 1);
        s.s(pre, "ally.attacking", (present && attacking_slot == k) as i32, 1);
        let targeted = present && g.n_chain > 0 && g.attack_target_ally != 0 && g.attack_target_ally == a.uid && g.def() == p;
        s.s(pre, "ally.targeted", targeted as i32, 1);
    }
}

/// 方策の観測の本体（書き込みと名前の記録で共有）。
#[inline(always)]
fn encode_policy<S: Sink>(g: &Game, viewer: u8, s: &mut S) {
    let v = viewer & 1;
    let o = 1 - v;
    let (me, op) = (&g.p[v as usize], &g.p[o as usize]);

    // ---------------- 全体 ----------------
    s.oh("", "phase", N_PHASES, g.phase as usize);
    s.oh("", "turn2", N_PHASES, g.turn2 as usize);
    s.s("", "i_act", (g.current == v) as i32, 1);
    s.s("", "my_turn", (g.main == v) as i32, 1);
    s.s("", "i_went_first", (g.first == v) as i32, 1);
    s.s("", "turn_no", g.turn_no as i32, 24);
    s.card_oh("", "prompt_card", Some(g.prompt_card));
    s.card_oh("", "pend_card", Some(g.pend_card));
    // 解決ステップ中に出そうとした自分の手札のアクション（相手のものは手札の中身なので入れない）
    s.card_oh("", "my_pending_naa", Some(g.pending_naa[v as usize]));
    s.oh("", "pend_from", N_FROM, if g.pend_card != 0 { g.pend_from as usize } else { usize::MAX });
    s.oh("", "pend_ability", 3, if g.pend_card != 0 { ability_idx(g.pend_ability) } else { usize::MAX });
    s.s("", "pend_target_ally", (g.pend_card != 0 && g.pend_target == 1) as i32, 1);
    s.signed("", "pend_paid", g.pend_paid as i32, 4);
    s.s("", "ap", g.ap as i32, 3);
    // 今ターンの効果（ID ごと・持ち主ごとの数）
    let mut eff = [[0i32; N_EFF_IDS]; 2];
    let mut gnq_left = [0i32; 2];
    for e in &g.eff[..g.n_eff as usize] {
        let k = EFF_SLOT[e.id as usize] as usize;
        if k < N_EFF_IDS {
            eff[(e.player != v) as usize][k] += 1;
        }
        // Give No Quarter は効果の uid が「軽減の残り回数」（cards/v11_k4.rs）
        if e.id == crate::cards::v11_k4::E_GNQ {
            gnq_left[(e.player != v) as usize] += e.uid as i32;
        }
    }
    for (who, pre) in [(0usize, "me."), (1usize, "op.")] {
        for k in 0..N_EFF_IDS {
            s.s(pre, EFF_NAMES[k], eff[who][k], 2);
        }
        s.s(pre, "eff.gnq_left", gnq_left[who], 4);
    }

    // ---------------- プレイヤー ----------------
    encode_player(g, v, "me.", s);
    encode_player(g, o, "op.", s);

    // ---------------- コンバットチェイン ----------------
    let nch = g.n_chain as usize;
    let mut past_on = 0;
    for c in &g.past[..g.n_past as usize] {
        past_on += c.still_on_chain as i32;
    }
    s.s("chain.", "n_chain", nch as i32, 4);
    s.s("chain.", "links", g.links as i32, 6);
    s.s("chain.", "n_past", g.n_past as i32, 6);
    s.s("chain.", "past_on_chain", past_on, 4);
    let atk = if nch > 0 { Some(g.chain[0]) } else { None };
    s.card_oh("chain.", "attack_card", atk.map(|c| c.card));
    s.s("chain.", "attacker_is_me", atk.map(|c| (c.player == v) as i32).unwrap_or(0), 1);
    s.oh("chain.", "attack_from", N_FROM, atk.map(|c| c.from as usize).unwrap_or(usize::MAX));
    // 対象: なし（何も立てない）/ ヒーロー / 守る側の Ally スロット 0..MAX_ALLY-1
    let tgt = if nch == 0 {
        usize::MAX
    } else if g.attack_target_ally == 0 {
        0
    } else {
        opt_idx(g.p[g.def() as usize].ally_index_uid(g.attack_target_ally).map(|i| i + 1))
    };
    s.oh("chain.", "target", TARGET_DIM, tgt);
    let (pow, def) = if nch > 0 { g.evaluate_combat() } else { (0, 0) };
    s.s("chain.", "power", pow as i32, 8);
    s.s("chain.", "defense", def as i32, 8);
    let blk = s.cards("chain.", "blocks", 2);
    let rea = s.cards("chain.", "attacker_extra", 2);
    if let Some(a) = atk {
        for c in &g.chain[1..nch] {
            if c.player != a.player {
                s.add(blk, c.card);
            } else {
                s.add(rea, c.card);
            }
        }
    }
    s.s("chain.", "go_again", g.cc_go_again as i32, 1);
    s.s("chain.", "damage", g.cc_damage as i32, 8);
    s.signed("chain.", "pow_mod", g.cc_pow as i32, 3);
    s.s("chain.", "hit_gold", g.cc_hit_gold as i32, 2);
    s.s("chain.", "ga_effect", g.cc_ga as i32, 1);
    s.s("chain.", "hook", g.cc_hook as i32, 1);
    s.s("chain.", "leyline", g.cc_leyline as i32, 3);
    s.s("chain.", "fearless", g.cc_fearless as i32, 1);
    s.s("chain.", "target_set", g.chain_target_set as i32, 1);
    s.s("chain.", "layer_resolved", g.layer_resolved as i32, 1);
    // （pow_mod が 2 次元なので、ここまで 11）

    // ---------------- 層 ----------------
    let layers = g.layers();
    s.s("layer.", "n_layers", layers.len() as i32, 6);
    let top = layers.first();
    s.oh("layer.", "top_kind", N_LK, top.map(|l| l.kind as usize).unwrap_or(usize::MAX));
    s.card_oh("layer.", "top_card", top.map(|l| l.card));
    s.s("layer.", "top_is_mine", top.map(|l| (l.player == v) as i32).unwrap_or(0), 1);
    let mut kinds = [0i32; N_LK];
    for l in layers {
        if (l.kind as usize) < N_LK {
            kinds[l.kind as usize] += 1;
        }
    }
    for k in 0..N_LK {
        s.s("layer.", LK_NAMES[k], kinds[k], 2);
    }
    let lm = s.cards("layer.", "my_cards", 2);
    let lo = s.cards("layer.", "op_cards", 2);
    for l in layers {
        if l.card != 0 {
            s.add(if l.player == v { lm } else { lo }, l.card);
        }
    }

    // ---------------- カードの種類ごとの枚数 ----------------
    let b = s.cards("me.", "cards.hand", 3);
    for &c in me.hand.as_slice() {
        s.add(b, c);
    }
    let gu = s.cards("me.", "cards.grave_up", 3);
    let gd = s.cards("me.", "cards.grave_down", 3);
    for (c, d) in me.grave.iter_down() {
        s.add(if d { gd } else { gu }, c);
    }
    let b = s.cards("me.", "cards.pitch", 2);
    for &c in me.pitch.as_slice() {
        s.add(b, c);
    }
    let b = s.cards("me.", "cards.banish", 1);
    for &c in me.banish.as_slice() {
        s.add(b, c);
    }
    let b = s.cards("me.", "cards.arsenal", 1);
    s.add(b, me.arsenal);
    // 自分のデッキの残り（順序なしの内訳。自分のリストと公開情報から導ける）
    let b = s.cards("me.", "cards.deck", 3);
    for &c in me.deck.as_slice() {
        s.add(b, c);
    }
    let gu = s.cards("op.", "cards.grave_up", 3);
    let gd = s.cards("op.", "cards.grave_down", 3);
    for (c, d) in op.grave.iter_down() {
        s.add(if d { gd } else { gu }, c);
    }
    let b = s.cards("op.", "cards.pitch", 2);
    for &c in op.pitch.as_slice() {
        s.add(b, c);
    }
    let b = s.cards("op.", "cards.banish", 1);
    for (i, &c) in op.banish.as_slice().iter().enumerate() {
        // 威圧で裏向きに追放された相手の手札は見えない（枚数は v2 の banish_down に出る）
        if i < 128 && op.ban_int >> i & 1 != 0 {
            continue;
        }
        s.add(b, c);
    }
    let b = s.cards("op.", "cards.arsenal_up", 1);
    if op.arsenal_up {
        s.add(b, op.arsenal);
    }

    // ---------------- 既知情報（know.rs） ----------------
    // 自分のデッキの上で自分が知っているカード（Compass・Chart で見た、公開された）
    let mk = &me.kn;
    let own_n = mk.top_owner().min(me.deck.len());
    for k in 0..KN_TOP {
        s.card_oh("me.known_", TOP_NAMES[k], if k < own_n { Some(me.deck.c[k]) } else { None });
    }
    // 相手が自分について知っていること
    s.s("me.", "kn.top_pub", mk.top_pub as i32, 2);
    s.s("me.", "kn.bot_pub", mk.bot_pub as i32, 12);
    let b = s.cards("me.", "known.deck", 3);
    g.kn_for_each_known_deck(v, |c| s.add(b, c));
    let b = s.cards("me.", "known.hand", 2);
    for &c in mk.khand.as_slice() {
        s.add(b, c);
    }
    let b = s.cards("me.", "known.hidden", 2);
    for &c in mk.khid.as_slice() {
        s.add(b, c);
    }
    // 相手のデッキの上の公開カード
    let ok = &op.kn;
    let pub_n = (ok.top_pub as usize).min(op.deck.len());
    for k in 0..KN_TOP {
        s.card_oh("op.known_", TOP_NAMES[k], if k < pub_n { Some(op.deck.c[k]) } else { None });
    }
    s.s("op.", "kn.top_pub", ok.top_pub as i32, 2);
    s.s("op.", "kn.top_own", ok.top_own as i32, 2); // 相手が自分のデッキの上を何枚見たか（中身は入れない）
    s.s("op.", "kn.bot_pub", ok.bot_pub as i32, 12);
    let b = s.cards("op.", "known.deck", 3);
    g.kn_for_each_known_deck(o, |c| s.add(b, c));
    let b = s.cards("op.", "known.hand", 2);
    for &c in ok.khand.as_slice() {
        s.add(b, c);
    }
    let b = s.cards("op.", "known.hidden", 2);
    for &c in ok.khid.as_slice() {
        s.add(b, c);
    }
    // OPT（Eye of Ophidia）で自分が今見ているカード（デッキから取り除かれて選択肢にある。見た順 = 行動 A_OPT の並びの基準）。
    // 相手の OPT の中身は見えないので入れない
    let mine = g.phase == PH_OPT && g.current == v;
    let mut k = 0;
    let mut seen = [0 as CardId; OPT_SEEN];
    if mine {
        for o in &g.opts[..g.n_opts as usize] {
            if o.zone() == crate::cards::v11_k2::Z_OPT && k < OPT_SEEN {
                seen[k] = o.idx() as CardId;
                k += 1;
            }
        }
    }
    for (j, name) in OPT_NAMES.iter().enumerate() {
        s.card_oh("me.", name, if j < k { Some(seen[j]) } else { None });
    }

    // ---------------- v2（Levia）: 追放・Blood Debt・無作為・効果 ----------------
    // 追放のカードの内訳（表・裏とも）は上の cards.banish、武器の状態は装備のスロット（EQUIP_CARDS に武器も入る）にある
    for (who, pre) in [(v, "v2.me."), (o, "v2.op.")] {
        let pl = &g.p[who as usize];
        let mut down = 0;
        let mut tt = 0;
        for i in 0..pl.banish.len() {
            down += pl.banish.is_down(i) as i32;
            tt += (i < 128 && pl.ban_tt >> i & 1 != 0) as i32;
        }
        s.s(pre, "banish_down", down, 10);
        s.s(pre, "banish_tt", tt, 3);
        s.s(pre, "blood_debt_in_banish", g.blood_debt_count(who) as i32, 10);
        s.s(pre, "num6_put", pl.num6_put as i32, 2); // Levia の能力・Graveling Growl・Diabolic Offering が見る
        s.s(pre, "num6_ban", pl.num6_ban as i32, 2);
        s.s(pre, "num6_disc", pl.num6_disc as i32, 2);
        s.s(pre, "bd_banished", pl.bd_banished as i32, 3);
        s.s(pre, "die_roll", pl.die_roll as i32, 6);
        let mut eff = [0i32; V2_EFF_IDS.len()];
        for e in &g.eff[..g.n_eff as usize] {
            if e.player == who {
                if let Some(k) = V2_EFF_IDS.iter().position(|&x| x == e.id) {
                    eff[k] += 1;
                }
            }
        }
        for k in 0..V2_EFF_IDS.len() {
            s.s(pre, V2_EFF_NAMES[k], eff[k], 2);
        }
    }
    let bd = layers.iter().filter(|l| l.card == 0 && l.ability == crate::cards::levia::TRIG_BLOOD_DEBT).count();
    s.s("v2.", "blood_debt_trigger", bd as i32, 1);

    // ---------------- v2 K1: Consuming Lash・Fallen Herald の効果 ----------------
    for (who, pre) in [(v, "k1.me."), (o, "k1.op.")] {
        let mut eff = [0i32; K1_EFF_IDS.len()];
        for e in &g.eff[..g.n_eff as usize] {
            if e.player == who {
                if let Some(k) = K1_EFF_IDS.iter().position(|&x| x == e.id) {
                    eff[k] += 1;
                }
            }
        }
        for k in 0..K1_EFF_IDS.len() {
            s.s(pre, K1_EFF_NAMES[k], eff[k], 2);
        }
        s.s(pre, "fallen_herald_left", crate::cards::levia_k1::herald_left(g, who) as i32, 4);
    }
    // ---------------- v2 K2: Horror・Soul Harvest・追放からのプレイ（どれも公開情報）----------------
    {
        use crate::cards::levia_k2 as k2;
        for (who, pre) in [(v, "k2.me."), (o, "k2.op.")] {
            let mut eff = [0i32; 6];
            for e in &g.eff[..g.n_eff as usize] {
                if e.player == who {
                    match e.id {
                        k2::E_HORROR_BUFF => eff[0] += 1,
                        k2::E_HORROR_GA => eff[1] += 1,
                        k2::E_HORROR_PLAY => eff[2] += 1,
                        k2::E_SOUL1..=k2::E_SOUL6 => eff[3] += (e.id - k2::E_SOUL1 + 1) as i32,
                        k2::E_GATE => eff[4] += 1,
                        k2::E_HUNGER => eff[5] += 1,
                        _ => {}
                    }
                }
            }
            s.s(pre, "eff.horror_buff", eff[0], 2);
            s.s(pre, "eff.horror_ga", eff[1], 2);
            s.s(pre, "eff.horror_play", eff[2], 2);
            s.s(pre, "eff.soul_harvest", eff[3], 6);
            s.s(pre, "eff.gate", eff[4], 2);
            s.s(pre, "eff.hunger", eff[5], 2);
            let n = if g.n_eff == 0 && g.p[who as usize].ban_tt == 0 && g.feat & crate::game::FT_VISERAI == 0 { 0 } else { (0..g.p[who as usize].banish.len()).filter(|&i| k2::banish_modes(g, who, i) != 0).count() };
            s.s(pre, "banish_playable", n as i32, 3);
            s.s(pre, "aura.gate", g.p[who as usize].auras.count(crate::cards_gen::GATE_TO_IARATHAEL) as i32, 3);
        }
        let mph = |x: u8| x == k2::PH_K2_MULTI || x == crate::cards::viserai_h::PH_VH_MULTIDISC || x == crate::cards::viserai_h::PH_VH_MULTIBAN || crate::cards::viserai_i::is_my_phase(x); // v3 担当 H も
        let multi = mph(g.phase) || mph(g.turn2);
        s.s("k2.", "phase_multi", multi as i32, 1);
        let picked = if multi { g.opts[..g.n_opts as usize].iter().filter(|x| x.zone() >= 16).count() } else { 0 };
        s.s("k2.", "multi_picked", picked as i32, 6);
        s.s("k2.", "pend_from_banish", (g.pend_card != 0 && g.pend_from == F_BANISH) as i32, 1);
        s.s("k2.", "attack_from_banish", atk.map_or(false, |c| c.from == F_BANISH) as i32, 1);
    }
    for (who, pre) in [(v, "v2k3.me."), (o, "v2k3.op.")] {
        let pl = &g.p[who as usize];
        for (k, &id) in crate::effects::OBS_K3_IDS.iter().enumerate() {
            let n = g.eff[..g.n_eff as usize].iter().filter(|e| e.player == who && e.id == id).count();
            s.s(pre, crate::effects::OBS_K3_NAMES[k], n as i32, 3);
        }
        s.s(pre, "flexors_destroy", (pl.k3_flags & crate::cards::levia_k3::PF_FLEX_DESTROY != 0) as i32, 1);
        s.s(pre, "mountain_banished", pl.k3_mountain as i32, 3);
        s.s(pre, "vigor", pl.auras.count(crate::cards_gen::VIGOR) as i32, 3);
    }
    s.s("v2k3.", "exorcism_link", (g.cc_k3 & crate::cards::levia_k3::CC_EXOR_MASK) as i32, 3);
    // ---------------- v3（Viserai の土台。どれも公開情報）----------------
    for (who, pre) in [(v, "v3.me."), (o, "v3.op.")] {
        let pl = &g.p[who as usize];
        s.s(pre, "runechants", pl.auras.count(RUNECHANT) as i32, 8);
        s.s(pre, "rc_created", pl.rc_created as i32, 3);
        s.s(pre, "gates_made_used", pl.gates as i32, 2);
        s.s(pre, "health_lost", pl.health_lost as i32, 10);
        s.s(pre, "bd_attacks", pl.bd_attacks as i32, 2);
        s.s(pre, "usurper", (pl.chr[0].card == VISERAI_USURPER) as i32, 1);
        let trig = g.layers().iter().filter(|l| l.player == who && l.card == RUNECHANT && matches!(l.kind, LK_TRIGGER | LK_PRETRIGGER)).count();
        s.s(pre, "runechant_triggers", trig as i32, 6);
        // 場のオーラ（公開。PR 32 のレビュー: Malefic・Runeblood Barrier・Runechant of Lust・Quicken が見えていなかった）
        let mut mal = [0i32; 2];
        for &c in pl.auras.as_slice().iter().filter(|&&c| c == MALEFIC_INCANTATION_RED || c == MALEFIC_INCANTATION_YELLOW) {
            mal[(c == MALEFIC_INCANTATION_YELLOW) as usize] += 1;
        }
        let mal_ctr: i32 = pl.vk1.mal[..(mal[0] + mal[1]).min(4) as usize].iter().map(|&m| (m & !crate::cards::viserai_k1::MAL_USED) as i32).sum();
        let mal_used = pl.vk1.mal[..(mal[0] + mal[1]).min(4) as usize].iter().filter(|&&m| m & crate::cards::viserai_k1::MAL_USED != 0).count();
        s.s(pre, "aura.malefic_red", mal[0], 3);
        s.s(pre, "aura.malefic_yellow", mal[1], 3);
        s.s(pre, "aura.malefic_counters", mal_ctr, 9);
        s.s(pre, "aura.malefic_used", mal_used as i32, 3);
        s.s(pre, "aura.runeblood_barrier", pl.auras.count(RUNEBLOOD_BARRIER_YELLOW) as i32, 3);
        s.s(pre, "aura.runechant_of_lust", pl.auras.count(RUNECHANT_OF_LUST_YELLOW) as i32, 3);
        s.s(pre, "aura.quicken", pl.auras.count(QUICKEN) as i32, 3);
        s.s(pre, "aura.other", pl.auras.as_slice().iter().filter(|&&c| !OBS_AURAS.contains(&c)).count() as i32, 3);
    }
    // 秘術ダメージの解決中なら、そのダメージ（TAKEARCANE の量。CHOOSEARCANE・支払いのピッチで読む）
    let arc = g.dq[..g.n_dq as usize].iter().find(|f| f.op == crate::cards::viserai::OP_V_TAKEARCANE).map_or(0, |f| f.p as i32);
    s.s("v3.", "arcane_damage", arc, 3);
}

/// 観測に名前で入るオーラ（v3.*.aura.*・runechants・aura.gate・loan_shark・vigor）。これ以外は aura.other に数え、uncovered が知らせる。
const OBS_AURAS: [CardId; 9] = [RUNECHANT, MALEFIC_INCANTATION_RED, MALEFIC_INCANTATION_YELLOW, RUNEBLOOD_BARRIER_YELLOW, RUNECHANT_OF_LUST_YELLOW, QUICKEN, GATE_TO_IARATHAEL, LOAN_SHARK_YELLOW, VIGOR];

/// 観測の表に入らない値が局面にあれば、その説明を返す（フェイズ・効果 ID・Ally の数。one-hot は範囲外を黙って落とすので、
/// 新しいフェイズ・効果を足したときに観測へ足し忘れたことを selfplay の不変量とテストで見つける）。対局の経路の外。
pub fn uncovered(g: &Game) -> Option<String> {
    // v2 K2: 末尾の k2. の区間にある（v3 担当 H の複数選択も同じ印 k2.phase_multi）
    let k2ph = |p: u8| p == crate::cards::levia_k2::PH_K2_MULTI || p == crate::cards::viserai_h::PH_VH_MULTIDISC || p == crate::cards::viserai_h::PH_VH_MULTIBAN || crate::cards::viserai_i::is_my_phase(p); // v3 I も（K の 38 は N_PHASES の中）
    for p in &g.p {
        if let Some(&c) = p.auras.as_slice().iter().find(|c| !OBS_AURAS.contains(c)) {
            return Some(format!("オーラ {} が観測に名前で入っていない（aura.other）", crate::cards_gen::CARDS[c as usize].id));
        }
    }
    if (g.phase as usize >= N_PHASES && !k2ph(g.phase)) || (g.turn2 as usize >= N_PHASES && !k2ph(g.turn2)) {
        return Some(format!("phase {} / turn2 {} が N_PHASES {} の外", g.phase, g.turn2, N_PHASES));
    }
    for e in &g.eff[..g.n_eff as usize] {
        // 宣言表の行はどれかの区間に入る（effects::Obs）ので、表にあれば観測に入る
        if !crate::effects::is_declared(e.id)
        {
            return Some(format!("効果 ID {} が宣言表（src/effects.rs）に無い", e.id));
        }
    }
    for p in &g.p {
        if p.n_allies as usize > OBS_ALLIES {
            return Some(format!("Ally {} 体が OBS_ALLIES {} の外", p.n_allies, OBS_ALLIES));
        }
    }
    None
}

/// critic 用の追加の本体。
#[inline(always)]
fn encode_critic<S: Sink>(g: &Game, viewer: u8, s: &mut S) {
    let v = viewer & 1;
    let o = 1 - v;
    let op = &g.p[o as usize];
    let b = s.cards("c.op.", "hand", 3);
    for &c in op.hand.as_slice() {
        s.add(b, c);
    }
    let b = s.cards("c.op.", "arsenal_down", 1);
    if !op.arsenal_up {
        s.add(b, op.arsenal);
    }
    let b = s.cards("c.op.", "deck", 3);
    for &c in op.deck.as_slice() {
        s.add(b, c);
    }
    for (who, pre) in [(v, "c.me."), (o, "c.op.")] {
        let d = &g.p[who as usize].deck;
        for k in 0..TOP_K {
            let c = if k < d.len() { Some(d.c[k]) } else { None };
            s.card_oh(pre, TOP_NAMES[k], c);
        }
    }
}

const TOP_NAMES: [&str; TOP_K] = ["deck_top0", "deck_top1", "deck_top2", "deck_top3"];
const OPT_NAMES: [&str; OPT_SEEN] = ["opt_seen0", "opt_seen1"];

const EFF_NAMES: [&str; N_EFF_IDS] = crate::effects::OBS_G_NAMES;

const LK_NAMES: [&str; N_LK] = [
    "kind.none",
    "kind.card",
    "kind.trigger",
    "kind.pretrigger",
    "kind.endturn",
    "kind.resumeturn",
    "kind.finalize",
    "kind.resolution",
    "kind.attackstep",
    "kind.defendstep",
    "kind.startturn",
    "kind.endphase",
    "kind.ability",
];

/// 方策の観測を書く（全カードのビュー。`out.len() >= OBS_DIM`）。席 `viewer` から見える情報だけ。確保なし。
pub fn write_policy_obs(g: &Game, viewer: u8, out: &mut [u8]) {
    write_policy_obs_view(g, viewer, &crate::view::ALL_VIEW, out)
}

/// 方策の観測をビュー v で書く（`out.len() >= obs_dim(v)`）。確保なし。
pub fn write_policy_obs_view(g: &Game, viewer: u8, v: &CardView, out: &mut [u8]) {
    let n = obs_dim(v);
    let out = &mut out[..n];
    out.fill(0);
    let mut w = Writer { out, i: 0, v };
    encode_policy(g, viewer, &mut w);
    debug_assert_eq!(w.i, n);
}

/// critic 用の追加（隠れ情報）を書く（全カードのビュー。`out.len() >= COBS_DIM`）。
pub fn write_critic_extra(g: &Game, viewer: u8, out: &mut [u8]) {
    write_critic_extra_view(g, viewer, &crate::view::ALL_VIEW, out)
}

/// critic 用の追加をビュー v で書く（`out.len() >= cobs_dim(v)`）。
pub fn write_critic_extra_view(g: &Game, viewer: u8, v: &CardView, out: &mut [u8]) {
    let n = cobs_dim(v);
    let out = &mut out[..n];
    out.fill(0);
    let mut w = Writer { out, i: 0, v };
    encode_critic(g, viewer, &mut w);
    debug_assert_eq!(w.i, n);
}

/// 方策の観測の区間の表（全カードのビュー。名前、長さ、最大値の目安）。長さの合計は OBS_DIM。対局の経路の外（確保あり）。
pub fn obs_layout() -> Vec<(String, usize, u8)> {
    obs_layout_view(&crate::view::ALL_VIEW)
}

/// ビュー v での方策の観測の区間の表。長さの合計は obs_dim(v)。名前と並びはビューに依らない（長さだけが変わる）。
pub fn obs_layout_view(v: &CardView) -> Vec<(String, usize, u8)> {
    layout_of(v, true).v
}

/// critic 用の追加の区間の表（全カードのビュー）。長さの合計は COBS_DIM。
pub fn critic_layout() -> Vec<(String, usize, u8)> {
    critic_layout_view(&crate::view::ALL_VIEW)
}

/// ビュー v での critic 用の追加の区間の表。
pub fn critic_layout_view(v: &CardView) -> Vec<(String, usize, u8)> {
    layout_of(v, false).v
}

/// 区間の種類（SEG_*）の列（方策の観測なら policy、critic の追加ならそれ以外。obs_layout_view・critic_layout_view と同じ並び）。
/// 写し（train/remap.py）が区間を長さでなく種類で見分けるのに使う。
pub fn seg_kinds(v: &CardView, policy: bool) -> Vec<u8> {
    layout_of(v, policy).kinds
}

fn layout_of(v: &CardView, policy: bool) -> Layout<'_> {
    let g = Game::new(&crate::Config::default(), 0);
    let mut l = Layout { v: Vec::new(), kinds: Vec::new(), view: v };
    if policy {
        encode_policy(&g, 0, &mut l);
    } else {
        encode_critic(&g, 0, &mut l);
    }
    l
}

/// 方策の観測の j 番目の次元の区間の名前（診断用。確保あり）。
pub fn obs_layout_name(j: usize) -> String {
    let mut at = 0;
    for (name, len, _) in obs_layout() {
        if j < at + len {
            return format!("{name}[{}]", j - at);
        }
        at += len;
    }
    format!("?{j}")
}
