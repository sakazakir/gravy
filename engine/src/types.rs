//! 基本の型: カード表の行、固定長ゾーン、行動（Action）、定数。

/// カード種別（Talishar の CardType）。
pub const TY_HERO: u8 = 1; // "C"
pub const TY_EQUIP: u8 = 2; // "E"
pub const TY_TOKEN: u8 = 3; // "T"
pub const TY_ACTION: u8 = 4; // "A"
pub const TY_ATTACK: u8 = 5; // "AA"
pub const TY_DR: u8 = 6; // "DR"
pub const TY_BLOCK: u8 = 7; // "B"
pub const TY_RESOURCE: u8 = 8; // "R"
pub const TY_WEAPON: u8 = 9; // "W"（v2: Hexagore。キャラクターの配列の 2 番目 = chr[1]）
pub const TY_INSTANT: u8 = 10; // "I"（v2: Doomsday）
pub const TY_AR: u8 = 11; // "AR"（v3: 攻撃の反応。Pummel）

pub const SUB_NONE: u8 = 0;
pub const SUB_HEAD: u8 = 1;
pub const SUB_OFFHAND: u8 = 2;
pub const SUB_CHEST: u8 = 3;
pub const SUB_ARMS: u8 = 4;
pub const SUB_LEGS: u8 = 5;
pub const SUB_ITEM: u8 = 6;
pub const SUB_ALLY: u8 = 7;
pub const SUB_AURA: u8 = 8;
pub const SUB_GEM: u8 = 9; // Eye of Ophidia など（資源カードの Gem）
pub const SUB_FLAIL: u8 = 10; // v2: 武器の Flail（Hexagore）
pub const SUB_SWORD: u8 = 11; // v3: 武器の Sword（Reaping Blade・Seven Sin Nebula）

/// クラス（CardInfo.class のビット）。
pub const CL_PIRATE: u8 = 1;
pub const CL_NECRO: u8 = 2;
pub const CL_GENERIC: u8 = 4;
pub const CL_BRUTE: u8 = 8; // v2（Levia）
pub const CL_RUNEBLADE: u8 = 16; // v3（Viserai）

/// タレント（CardInfo.talent のビット、Talishar の CardTalent）。
pub const TL_SHADOW: u8 = 1;

/// カード ID の型。0 = なし、1..=MAX_CARD_ID がカード（tools/gen_cards.py が data/pool*.txt の順に振る）。
pub type CardId = u16;
/// カード ID の上限。行動（`Action`）の引数のカードは 12 ビット（`CARD_BITS`）で、選択肢（`game::Opt`）の添字も 12 ビットなので、
/// 0xFFC..=0xFFE は誘発の順番の鍵（`ORDER_KEY_*`。`Opt` の添字に入る）に取ってある。裏向きの印などはカード ID に入れない
/// （墓地・追放の裏向きは `DZone` の bitset、効果の元 `Game::ctx` はカードと重ならない値、決定キューのカードは `game::dq_card(Frame::p)`（下 12 ビット））。
/// 行動番号・観測のカードの区間はビュー（view.rs `CardView`）のカードの数で決まる（案 2）。tools/gen_cards.py の上限と同じ。
pub const MAX_CARD_ID: usize = 0xFFA; // v3 担当 N: 0xFFB は誘発の順番の鍵 "USURPED"
/// 状態（ゾーン・層・効果の元など）が持てるカード ID の上限（= MAX_CARD_ID）。
pub const MAX_STATE_CARD_ID: usize = MAX_CARD_ID;
/// 行動の引数・選択肢の添字のカードのビット数と、そのマスク。
pub const CARD_BITS: u32 = 12;
pub const CARD_MASK: u32 = (1 << CARD_BITS) - 1;

/// カード ID で引く表の大きさ（N_CARDS + 1）。添字 N_CARDS は「表に無い ID」（誘発の順番の鍵など）の行。
pub const ID_TBL: usize = crate::cards_gen::N_CARDS + 1;
/// カード ID → 表（大きさ ID_TBL）の添字。表に無い ID（N_CARDS 以上）は N_CARDS の行に寄せる
/// （分岐なしの min で、表を引くときの境界の確認が要らない）。
#[inline(always)]
pub const fn tix(c: CardId) -> usize {
    let i = c as usize;
    if i < crate::cards_gen::N_CARDS {
        i
    } else {
        crate::cards_gen::N_CARDS
    }
}

/// カード表の 1 行（tools/gen_cards.py が data/cards.json から生成）。
#[derive(Clone, Copy, Debug)]
pub struct CardInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub ty: u8,
    pub sub: u8,
    pub pirate: bool,
    pub necro: bool,
    pub cost: i8,
    pub pitch: i8,
    pub power: i8,
    pub block: i8,
    pub go_again: bool,
    pub watery_grave: bool,
    pub high_tide: bool,
    pub blade_break: bool,
    pub battleworn: bool,
    pub ally_health: i8,
    /// 色（1 赤、2 黄、3 青、0 なし）。Talishar の ColorContains と同じくピッチ値から
    pub color: u8,
    /// クラスのビット（CL_*）
    pub class: u8,
    pub legendary: bool,
    pub temper: bool,
    /// v2: Blood Debt（GeneratedHasBloodDebt / カードのクラスの HasBloodDebt）
    pub blood_debt: bool,
    /// v2: タレントのビット（TL_*）
    pub talent: u8,
    /// エンジンが効果を実装済みか（data/cards.json の implemented）。未実装のカードを含むデッキは Config が拒否する
    pub implemented: bool,
}

/// 裏向きの印つきの固定長ゾーン（墓地・追放）。カード ID（CardId）に印は入れず、裏向きは位置ごとの bitset `down`（ビット i = 添字 i）に持つ。
/// 読むときは `Deref` で `Zone<N>` として読める（カードの列には印が入らない）。書くときは必ずこの型の関数を通す（印の位置を詰めるため）。
/// 「表向きの同じカード」を探すときは `find_up`（以前は裏向きのカードは ID に印が付いていて一致しなかった）。
#[derive(Clone, Copy)]
pub struct DZone<const N: usize> {
    z: Zone<N>,
    /// 裏向きの bitset（u128 の little endian）。u128 のままだと 16 バイト境界に揃えられて詰め物が増えるので、バイト列で持つ
    down: [u8; 16],
}

impl<const N: usize> Default for DZone<N> {
    fn default() -> Self {
        const { assert!(N <= 128) };
        DZone { z: Zone::default(), down: [0; 16] }
    }
}

impl<const N: usize> core::ops::Deref for DZone<N> {
    type Target = Zone<N>;
    #[inline]
    fn deref(&self) -> &Zone<N> {
        &self.z
    }
}

impl<const N: usize> DZone<N> {
    #[inline]
    fn bits(&self) -> u128 {
        u128::from_le_bytes(self.down)
    }
    #[inline]
    fn set_bits(&mut self, x: u128) {
        self.down = x.to_le_bytes();
    }
    /// 添字 i が裏向きか。
    #[inline]
    pub fn is_down(&self, i: usize) -> bool {
        i < 128 && self.bits() >> i & 1 != 0
    }
    /// 裏向きの bitset（ビット i = 添字 i）。
    #[inline]
    pub fn down_bits(&self) -> u128 {
        self.bits()
    }
    /// 裏向きの枚数。
    #[inline]
    pub fn n_down(&self) -> usize {
        self.bits().count_ones() as usize
    }
    #[inline]
    pub fn push(&mut self, x: CardId, down: bool) {
        let n = self.z.len();
        self.z.push(x);
        if down && n < N {
            self.set_bits(self.bits() | 1u128 << n);
        }
    }
    /// 添字 i を裏向きにする（Ally の裏向きの墓地・Intimidate など）。
    #[inline]
    pub fn set_down(&mut self, i: usize, down: bool) {
        if i < 128 {
            if down {
                self.set_bits(self.bits() | 1u128 << i);
            } else {
                self.set_bits(self.bits() & !(1u128 << i));
            }
        }
    }
    /// 添字 i のカードを置き換える（印はそのまま）。
    #[inline]
    pub fn set(&mut self, i: usize, x: CardId) {
        self.z.c[i] = x;
    }
    #[inline]
    pub fn remove(&mut self, i: usize) -> CardId {
        self.set_bits(crate::game::bits_remove(self.bits(), i));
        self.z.remove(i)
    }
    #[inline]
    pub fn insert(&mut self, i: usize, x: CardId, down: bool) {
        let n = self.z.len();
        if n >= N {
            self.z.insert(i, x); // 溢れの印だけ立てる
            return;
        }
        let d = self.bits();
        let low = d & ((1u128 << i) - 1);
        let high = if i + 1 >= 128 { 0 } else { (d >> i) << (i + 1) };
        self.set_bits(low | high | ((down as u128) << i));
        self.z.insert(i, x);
    }
    #[inline]
    pub fn clear(&mut self) {
        self.z.clear();
        self.down = [0; 16];
    }
    /// 表向きの x の最初の位置。
    #[inline]
    pub fn find_up(&self, x: CardId) -> Option<usize> {
        self.z.as_slice().iter().enumerate().position(|(i, &y)| y == x && !self.is_down(i))
    }
    /// 表向きの x の枚数。
    #[inline]
    pub fn count_up(&self, x: CardId) -> usize {
        self.z.as_slice().iter().enumerate().filter(|&(i, &y)| y == x && !self.is_down(i)).count()
    }
    /// (カード, 裏向きか) の列。
    #[inline]
    pub fn iter_down(&self) -> impl Iterator<Item = (CardId, bool)> + '_ {
        self.z.as_slice().iter().enumerate().map(|(i, &c)| (c, self.is_down(i)))
    }
    /// 溢れの印（Zone::over）を立てる（設定の読み込みが上限を超えたとき）。
    #[inline]
    pub fn mark_over(&mut self) {
        self.z.over = true;
    }
}

/// 上限つきの固定長ゾーン（カード ID の列）。並びは Talishar の配列と同じ（先頭 = 添字 0）。
#[derive(Clone, Copy)]
pub struct Zone<const N: usize> {
    pub c: [CardId; N],
    pub n: u8,
    /// 上限を超えて入れようとした（入れずに捨てた）印。release でも残す（selfplay の不変量・Game::overflowed で確かめる）
    pub over: bool,
}

impl<const N: usize> Default for Zone<N> {
    fn default() -> Self {
        Zone { c: [0; N], n: 0, over: false }
    }
}

impl<const N: usize> Zone<N> {
    #[inline]
    pub fn len(&self) -> usize {
        self.n as usize
    }
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.n == 0
    }
    #[inline]
    pub fn as_slice(&self) -> &[CardId] {
        &self.c[..self.n as usize]
    }
    #[inline]
    pub fn push(&mut self, x: CardId) {
        let n = self.n as usize;
        if n < N {
            self.c[n] = x;
            self.n += 1;
        } else {
            self.over = true;
            debug_assert!(false, "zone overflow");
        }
    }
    #[inline]
    pub fn insert(&mut self, i: usize, x: CardId) {
        let n = self.n as usize;
        if n >= N {
            self.over = true;
            debug_assert!(false, "zone overflow");
            return;
        }
        self.c.copy_within(i..n, i + 1);
        self.c[i] = x;
        self.n += 1;
    }
    #[inline]
    pub fn remove(&mut self, i: usize) -> CardId {
        let n = self.n as usize;
        let x = self.c[i];
        self.c.copy_within(i + 1..n, i);
        self.n -= 1;
        self.c[n - 1] = 0;
        x
    }
    #[inline]
    pub fn find(&self, x: CardId) -> Option<usize> {
        self.as_slice().iter().position(|&y| y == x)
    }
    #[inline]
    pub fn count(&self, x: CardId) -> usize {
        self.as_slice().iter().filter(|&&y| y == x).count()
    }
    #[inline]
    pub fn clear(&mut self) {
        self.n = 0;
    }
}

/// 行動。上位 16 ビットが種類（`A_*`）、下位 16 ビットが引数（案 6 で u16 から u32 に）。
/// 判断点ごとに Talishar の入力（mode）と 1:1。同名のカードは同じ行動（最初の 1 枚を使う。Talishar の runner と同じ）。
/// カードを引数に持つ行動の引数はカード ID（1..=MAX_CARD_ID、12 ビット = `CARD_BITS`）。`A_CHOOSE` の引数は ゾーン(4 ビット)<<12 | カード(12 ビット)、
/// `A_ALT` は (組の番号 − 1)<<12 | カード。行動番号（方策の logits の添字）はビューの関数（view.rs `CardView::index`）。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Default)]
pub struct Action(pub u32);

pub const A_PASS: u8 = 0; // mode 99（OK / 任意の選択を断る も含む）
pub const A_HAND: u8 = 1; // mode 27: 手札のカード（M/INSTANT/A/D でプレイ、P でピッチ、B でブロック）。引数 = カード
pub const A_EQUIP: u8 = 2; // mode 3: ヒーロー・装備（能力、B ではブロック）。引数 = スロット 0..5
pub const A_ITEM: u8 = 3; // mode 10: アイテム（Gold、Goldkiss Rum）。引数 = カード
pub const A_ALLY: u8 = 4; // mode 24: Ally。引数 = 場に出た順のスロット
pub const A_GRAVE: u8 = 5; // mode 36: 墓地からプレイ（watery grave）。引数 = カード
pub const A_ARS_PLAY: u8 = 6; // mode 5: アーセナルのカードをプレイ
pub const A_TO_ARS: u8 = 7; // mode 4: 終了時に手札からアーセナルへ。引数 = カード
pub const A_PDECK: u8 = 8; // mode 6: ピッチ置き場のカードをデッキの下へ。引数 = カード
pub const A_YES: u8 = 9; // mode 20 YES
pub const A_NO: u8 = 10; // mode 20 NO
pub const A_CHOOSE: u8 = 11; // mode 16: 選択肢。引数 = ゾーン(4bit)<<12 | カード(12bit)（Action::choose）
pub const A_TARGET: u8 = 12; // mode 16: 攻撃対象。引数 0 = ヒーロー、1+i = 相手の Ally スロット i
pub const A_BUTTON: u8 = 13; // mode 17: ボタン。引数 = ボタン番号（BTN_*）
pub const A_ORDER: u8 = 14; // 誘発の順番（ORDERTRIGGERS）。引数 = 違う並びの番号 k（flow.rs order_permutation の数え方、24 個まで）
pub const A_EFFECT: u8 = 15; // mode 16: 今ターンの効果を選ぶ（CURRENTTURNEFFECTS-i、ダメージを防ぐ効果）。引数 = 効果 ID（E_*）
pub const A_OPT: u8 = 16; // v1.1 K2: OPT（Eye of Ophidia）の並べ方。引数 = 並びの番号×3 + 上に置く枚数（cards/v11_k2.rs）
/// v2（PR #22 レビュー 重大3・4）: 同じ名前で状態の違う選択肢の 2 組目以降。引数 = (組の番号 v − 1)(2 ビット)<<12 | カード(12 ビット)、
/// v = 1..=MAX_ALT。1 組目（v = 0）は今までの行動（A_CHOOSE・A_EFFECT）のまま。組は判断点の選択肢の並び（追放の位置・効果の添字）で
/// 最初に出た順に数える。対象: 追放からのプレイ（mode 14）、追放のカードの選択（Gate の対象 MYBANISH・Circlet の THEIRBANISH）、
/// 今ターンの効果の選択（CURRENTTURNEFFECTS。Fallen Herald の残りの量）。組の分け方は `cards::levia_k2::banish_class`・
/// `Game::opt_class_key`。正規化入力は 1 組目と同じ形に "i"（その組の最初の位置: 追放の位置・効果の添字）を足したもの
pub const A_ALT: u8 = 17;
/// A_ALT の組の番号の上限（1 組目を除く）。超える組は合法手に出ない（debug では止まる。engine/TODO.md）
pub const MAX_ALT: u8 = 3;
/// 種類の数（A_PASS..=A_ALT）。種類を足すときは後ろに足し、FIXED_BLOCKS・CARD_BLOCK_MUL の後ろに区間を足す（既存の番号を変えない）。
pub const N_KINDS: usize = 18;

pub const BTN_INSTANT: u8 = 0;
pub const BTN_ATTACK: u8 = 1;

/// 選択肢のゾーン（A_CHOOSE の引数の上位 4 ビット、Talishar の MZ 文字列の接頭辞）。
pub const Z_MYHAND: u8 = 0;
pub const Z_MYDECK: u8 = 1;
pub const Z_MYGRAVE: u8 = 2;
pub const Z_THEIRGRAVE: u8 = 3;
pub const Z_MYITEMS: u8 = 4;
pub const Z_THEIRITEMS: u8 = 5;
pub const Z_MYALLY: u8 = 6;
pub const Z_THEIRALLY: u8 = 7;
/// 攻撃対象の選択肢のヒーロー（THEIRCHAR-0）。A_CHOOSE には入らない（A_TARGET）。
pub const Z_THEIRHERO: u8 = 8;
/// 選択肢のゾーン: 今ターンの効果（CURRENTTURNEFFECTS）。Opt.idx は効果の添字。A_CHOOSE には入らない（A_EFFECT）。
pub const Z_EFFECT: u8 = 9;
/// v1.1 K4: 自分のアーセナル（MYARS-0。Crown of Providence）
pub const Z_MYARS: u8 = 14;
/// A_CHOOSE のゾーンの数（4 ビット）。8..15 は v1.1 以降のゾーン（MYBANISH・MYARSENAL など）のために空けてある。
pub const N_CHOOSE_ZONES: usize = 16;

/// カードを引数に持たない種類の行動番号の区間の大きさ（添字 = 種類）。カードを引数に持つ種類（`card_block_mul` が 0 でないもの）の
/// 区間は ビューのカードの区間の大きさ（`CardView::card_block`）× この倍率 で、ここの値は使わない。engine/README.md に表がある。
pub const FIXED_BLOCKS: [usize; N_KINDS] = [
    1,                             // A_PASS
    0,                             // A_HAND（カード）
    8,                             // A_EQUIP（スロット）
    0,                             // A_ITEM（カード）
    32,                            // A_ALLY（スロット）
    0,                             // A_GRAVE（カード）
    1,                             // A_ARS_PLAY
    0,                             // A_TO_ARS（カード）
    0,                             // A_PDECK（カード）
    1,                             // A_YES
    1,                             // A_NO
    0,                             // A_CHOOSE（ゾーン×カード）
    32,                            // A_TARGET（0 ヒーロー、1+スロット）
    8,                             // A_BUTTON
    32,                            // A_ORDER（並びの番号）
    crate::effects::A_EFFECT_SPAN, // A_EFFECT（効果 ID の下 6 ビット）
    8,                             // A_OPT（v1.1 K2: OPT の並べ方）
    0,                             // A_ALT（v2: 状態の違う同名の 2 組目以降 × カード）
];

/// カードを引数に持つ種類の、カードの区間の数（A_CHOOSE はゾーンの数、A_ALT は組の数、他は 1）。0 はカードを引数に持たない種類。
pub const CARD_BLOCK_MUL: [usize; N_KINDS] = {
    let mut m = [0usize; N_KINDS];
    m[A_HAND as usize] = 1;
    m[A_ITEM as usize] = 1;
    m[A_GRAVE as usize] = 1;
    m[A_TO_ARS as usize] = 1;
    m[A_PDECK as usize] = 1;
    m[A_CHOOSE as usize] = N_CHOOSE_ZONES;
    m[A_ALT as usize] = MAX_ALT as usize;
    m
};

impl Action {
    /// 引数がカードでない行動（スロット・番号など。8 ビット）。
    #[inline]
    pub const fn new(kind: u8, arg: u8) -> Action {
        Action(((kind as u32) << 16) | arg as u32)
    }
    /// カードを引数に持つ行動（A_HAND・A_ITEM・A_GRAVE・A_TO_ARS・A_PDECK。カード ID 12 ビット）。
    #[inline]
    pub const fn with_card(kind: u8, card: CardId) -> Action {
        debug_assert!(card as u32 <= CARD_MASK);
        Action(((kind as u32) << 16) | (card as u32 & CARD_MASK))
    }
    /// A_CHOOSE（ゾーン、カード ID。Z_K2_MISC では番号そのもの）。
    #[inline]
    pub const fn choose(zone: u8, card: CardId) -> Action {
        debug_assert!(card as u32 <= CARD_MASK);
        Action(((A_CHOOSE as u32) << 16) | ((zone as u32 & 15) << CARD_BITS) | (card as u32 & CARD_MASK))
    }
    /// A_ALT（組の番号 v = 1..=MAX_ALT、カード ID）。
    #[inline]
    pub const fn alt(v: u8, card: CardId) -> Action {
        debug_assert!(card as u32 <= CARD_MASK);
        Action(((A_ALT as u32) << 16) | (((v as u32).wrapping_sub(1) & 3) << CARD_BITS) | (card as u32 & CARD_MASK))
    }
    /// A_ALT の組の番号（1..=MAX_ALT）。
    #[inline]
    pub const fn alt_v(self) -> u8 {
        ((self.0 >> CARD_BITS) & 3) as u8 + 1
    }
    #[inline]
    pub const fn kind(self) -> u8 {
        (self.0 >> 16) as u8
    }
    /// 引数（16 ビット）。
    #[inline]
    pub const fn arg(self) -> u16 {
        (self.0 & 0xffff) as u16
    }
    /// A_CHOOSE のゾーン（A_ALT では組の番号 − 1）。
    #[inline]
    pub const fn zone(self) -> u8 {
        ((self.0 >> CARD_BITS) & 15) as u8
    }
    /// カードを引数に持つ行動のカード（下 12 ビット）。
    #[inline]
    pub const fn card(self) -> CardId {
        (self.0 & CARD_MASK) as CardId
    }
    pub const PASS: Action = Action::new(A_PASS, 0);

    /// 全カードのビュー（`CardView::ALL`）での行動番号（`CardView::index` の近道。照合・表示・テスト用）。
    #[inline]
    pub fn index(self) -> usize {
        crate::view::ALL_VIEW.index(self)
    }

    /// 全カードのビューでの index() の逆変換。範囲外は PASS。
    pub fn from_index(i: usize) -> Action {
        crate::view::ALL_VIEW.from_index(i)
    }
}

/// 全カードのビューの行動番号の数（方策の logits の長さ）。ビューごとの数は `CardView::n_actions`。
pub const N_ACTIONS: usize = crate::view::ALL_VIEW.n_actions();

/// 全カードのビューの各種類の行動番号の先頭（ACTION_START[k]..ACTION_START[k+1] が種類 k）。
pub const ACTION_START: [usize; N_KINDS + 1] = {
    let mut s = [0usize; N_KINDS + 1];
    let mut k = 0;
    while k <= N_KINDS {
        s[k] = crate::view::ALL.action_start(k);
        k += 1;
    }
    s
};
/// 全カードのビューの各種類の行動番号の区間の大きさ。
pub const ACTION_BLOCKS: [usize; N_KINDS] = {
    let mut s = [0usize; N_KINDS];
    let mut k = 0;
    while k < N_KINDS {
        s[k] = ACTION_START[k + 1] - ACTION_START[k];
        k += 1;
    }
    s
};

/// 行動の種類の名前（人が読む用・Python 用）。
pub fn kind_name(k: u8) -> &'static str {
    match k {
        A_PASS => "pass",
        A_HAND => "hand",
        A_EQUIP => "equip",
        A_ITEM => "item",
        A_ALLY => "ally",
        A_GRAVE => "grave",
        A_ARS_PLAY => "arsenal_play",
        A_TO_ARS => "to_arsenal",
        A_PDECK => "pitch_to_deck",
        A_YES => "yes",
        A_NO => "no",
        A_CHOOSE => "choose",
        A_TARGET => "target",
        A_BUTTON => "button",
        A_ORDER => "order",
        A_EFFECT => "effect",
        A_OPT => "opt",
        A_ALT => "alt",
        _ => "?",
    }
}

/// 全カードのビューの行動の表（`CardView::action_table` を見よ）。
pub fn action_table() -> Vec<(u8, i16, i16, i16)> {
    crate::view::ALL_VIEW.action_table()
}

/// 同じ名前の選択肢を状態の組に分ける（A_ALT の組の番号を数える。固定長・確保なし）。容量は合法手の上限と同じ
/// （Circlet の相手の追放の選択肢は表向き全部になりうる。PR #22 再レビュー R4）。
/// `add(カード, 状態の鍵)` は (組の番号 v, 新しい組か) を返す。v はそのカードで何組目か（0 = 1 組目）。
#[derive(Clone, Copy)]
pub struct VariantSet {
    card: [CardId; MAX_LEGAL],
    key: [u32; MAX_LEGAL],
    n: usize,
}

impl Default for VariantSet {
    fn default() -> Self {
        VariantSet { card: [0; MAX_LEGAL], key: [0; MAX_LEGAL], n: 0 }
    }
}

impl VariantSet {
    #[inline]
    pub fn add(&mut self, card: CardId, key: u32) -> (u8, bool) {
        let mut v = 0u8;
        for j in 0..self.n {
            if self.card[j] == card {
                if self.key[j] == key {
                    return (v, false);
                }
                v += 1;
            }
        }
        if self.n < MAX_LEGAL {
            self.card[self.n] = card;
            self.key[self.n] = key;
            self.n += 1;
        } else {
            debug_assert!(false, "VariantSet overflow");
        }
        (v, true)
    }
}

/// 組の番号 v の行動: 0 なら base（今までの行動）、1..=MAX_ALT なら A_ALT、それより多い組は None（debug では止める）。
#[inline]
pub fn variant_action(v: u8, card: CardId, base: Action) -> Option<Action> {
    if v == 0 {
        Some(base)
    } else if v <= MAX_ALT {
        Some(Action::alt(v, card))
    } else {
        debug_assert!(false, "同じ名前で状態の違う組が {} 組を超える", MAX_ALT + 1);
        None
    }
}

/// 合法手の上限。選択肢（両方の墓地の表向きのカードなど）は (ゾーン, カード) で重ならないので、
/// 70 種類のプールでも 2 つの墓地で 2×(デッキの種類数) 程度。余裕を見て 128。
pub const MAX_LEGAL: usize = 128;

// カードを引数に持つ行動の引数のカードは 12 ビット。カード表は上限（MAX_CARD_ID）に収まる
const _: () = assert!(crate::cards_gen::N_CARDS <= MAX_CARD_ID + 1, "カード ID が上限（MAX_CARD_ID）を超える");
const _: () = assert!(MAX_CARD_ID as u32 <= CARD_MASK);

/// 合法手の固定長バッファ。
#[derive(Clone, Copy)]
pub struct ActionList {
    pub a: [Action; MAX_LEGAL],
    pub n: usize,
}

impl Default for ActionList {
    fn default() -> Self {
        ActionList { a: [Action(0); MAX_LEGAL], n: 0 }
    }
}

impl ActionList {
    #[inline]
    pub fn clear(&mut self) {
        self.n = 0;
    }
    #[inline]
    pub fn push(&mut self, x: Action) {
        if !self.a[..self.n].contains(&x) {
            if self.n < MAX_LEGAL {
                self.a[self.n] = x;
                self.n += 1;
            } else {
                debug_assert!(false, "ActionList overflow");
            }
        }
    }
    #[inline]
    pub fn as_slice(&self) -> &[Action] {
        &self.a[..self.n]
    }
    #[inline]
    pub fn len(&self) -> usize {
        self.n
    }
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.n == 0
    }
    #[inline]
    pub fn contains(&self, x: Action) -> bool {
        self.as_slice().contains(&x)
    }
}

/// 小さな PRNG（xorshift64*）。状態の中に置く。
#[derive(Clone, Copy)]
pub struct Rng(pub u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1)
    }
    #[inline]
    pub fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545F4914F6CDD1D)
    }
    #[inline]
    pub fn below(&mut self, n: usize) -> usize {
        ((self.next() >> 33) as usize) % n.max(1)
    }
}

// 誘発の順番の鍵がカード ID と重ならず、選択肢の添字（12 ビット）に収まること
const _: () = assert!(crate::cards::v11_k3::ORDER_KEY_WG as usize > MAX_STATE_CARD_ID);
const _: () = assert!(crate::cards::levia::ORDER_KEY_BD as usize > MAX_STATE_CARD_ID);
const _: () = assert!(crate::cards::levia_k3::ORDER_KEY_INT as usize > MAX_STATE_CARD_ID);
const _: () = assert!(crate::cards::v11_k3::ORDER_KEY_WG as u32 <= CARD_MASK);
const _: () = assert!(crate::cards::levia::ORDER_KEY_BD as u32 <= CARD_MASK);
const _: () = assert!(crate::cards::levia_k3::ORDER_KEY_INT as u32 <= CARD_MASK);
const _: () = assert!(crate::cards::viserai_n::ORDER_KEY_USURPED as usize > MAX_STATE_CARD_ID);
const _: () = assert!(crate::cards_gen::N_CARDS <= MAX_STATE_CARD_ID + 1);

const CARD_SET_WORDS: usize = ID_TBL.div_ceil(64);

/// カード ID の集合（ID_TBL ビットの bitset、確保なし）。表に無い ID（N_CARDS 以上）は全部 1 つの要素（`tix`）に寄る:
/// カードだけを入れる用。
#[derive(Clone, Copy)]
pub struct CardSet([u64; CARD_SET_WORDS]);

impl Default for CardSet {
    fn default() -> Self {
        CardSet([0; CARD_SET_WORDS])
    }
}

impl CardSet {
    #[inline]
    pub fn has(&self, c: CardId) -> bool {
        let i = tix(c);
        self.0[i >> 6] >> (i & 63) & 1 != 0
    }
    #[inline]
    pub fn insert(&mut self, c: CardId) {
        let i = tix(c);
        self.0[i >> 6] |= 1u64 << (i & 63);
    }
}
