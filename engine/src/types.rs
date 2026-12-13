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

pub const SUB_NONE: u8 = 0;
pub const SUB_HEAD: u8 = 1;
pub const SUB_OFFHAND: u8 = 2;
pub const SUB_CHEST: u8 = 3;
pub const SUB_ARMS: u8 = 4;
pub const SUB_LEGS: u8 = 5;
pub const SUB_ITEM: u8 = 6;
pub const SUB_ALLY: u8 = 7;
pub const SUB_AURA: u8 = 8;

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
}

/// 上限つきの固定長ゾーン（カード ID の列）。並びは Talishar の配列と同じ（先頭 = 添字 0）。
#[derive(Clone, Copy)]
pub struct Zone<const N: usize> {
    pub c: [u8; N],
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
    pub fn as_slice(&self) -> &[u8] {
        &self.c[..self.n as usize]
    }
    #[inline]
    pub fn push(&mut self, x: u8) {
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
    pub fn insert(&mut self, i: usize, x: u8) {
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
    pub fn remove(&mut self, i: usize) -> u8 {
        let n = self.n as usize;
        let x = self.c[i];
        self.c.copy_within(i + 1..n, i);
        self.n -= 1;
        self.c[n - 1] = 0;
        x
    }
    #[inline]
    pub fn find(&self, x: u8) -> Option<usize> {
        self.as_slice().iter().position(|&y| y == x)
    }
    #[inline]
    pub fn count(&self, x: u8) -> usize {
        self.as_slice().iter().filter(|&&y| y == x).count()
    }
    #[inline]
    pub fn clear(&mut self) {
        self.n = 0;
    }
}

/// 行動。上位 8 ビットが種類、下位 8 ビットが引数。
/// 判断点ごとに Talishar の入力（mode）と 1:1。同名のカードは同じ行動（最初の 1 枚を使う。Talishar の runner と同じ）。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Default)]
pub struct Action(pub u16);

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
pub const A_CHOOSE: u8 = 11; // mode 16: 選択肢。引数 = ゾーン(3bit)<<5 | カード(5bit)
pub const A_TARGET: u8 = 12; // mode 16: 攻撃対象。引数 0 = ヒーロー、1+i = 相手の Ally スロット i
pub const A_BUTTON: u8 = 13; // mode 17: ボタン。引数 = ボタン番号（BTN_*）
pub const A_ORDER: u8 = 14; // 誘発の順番（ORDERTRIGGERS）。引数 = 違う並びの番号 k（flow.rs order_permutation の数え方、24 個まで）
pub const A_EFFECT: u8 = 15; // mode 16: 今ターンの効果を選ぶ（CURRENTTURNEFFECTS-i、ダメージを防ぐ効果）。引数 = 効果 ID（E_*）

pub const BTN_INSTANT: u8 = 0;
pub const BTN_ATTACK: u8 = 1;

/// 選択肢のゾーン（A_CHOOSE の引数の上位 3 ビット、Talishar の MZ 文字列の接頭辞）。
pub const Z_MYHAND: u8 = 0;
pub const Z_MYDECK: u8 = 1;
pub const Z_MYGRAVE: u8 = 2;
pub const Z_THEIRGRAVE: u8 = 3;
pub const Z_MYITEMS: u8 = 4;
pub const Z_THEIRITEMS: u8 = 5;
pub const Z_MYALLY: u8 = 6;
pub const Z_THEIRALLY: u8 = 7;
/// 選択肢のゾーン: 今ターンの効果（CURRENTTURNEFFECTS）。Opt.idx は効果の添字。A_CHOOSE には入らない（A_EFFECT）。
pub const Z_EFFECT: u8 = 9;

impl Action {
    #[inline]
    pub const fn new(kind: u8, arg: u8) -> Action {
        Action(((kind as u16) << 8) | arg as u16)
    }
    #[inline]
    pub const fn kind(self) -> u8 {
        (self.0 >> 8) as u8
    }
    #[inline]
    pub const fn arg(self) -> u8 {
        self.0 as u8
    }
    pub const PASS: Action = Action::new(A_PASS, 0);

    /// 固定の番号 0..N_ACTIONS（方策の logits 用）。合法手同士は衝突しない。
    #[inline]
    pub fn index(self) -> usize {
        let a = self.arg() as usize;
        match self.kind() {
            A_PASS => 0,
            A_HAND => 1 + (a & 31),             // 1..33
            A_EQUIP => 33 + (a & 7),            // 33..41
            A_ITEM => 41 + (a & 31),            // 41..73
            A_ALLY => 73 + (a & 15),            // 73..89
            A_GRAVE => 89 + (a & 31),           // 89..121
            A_ARS_PLAY => 121,
            A_TO_ARS => 122 + (a & 31),         // 122..154
            A_PDECK => 154 + (a & 31),          // 154..186
            A_YES => 186,
            A_NO => 187,
            A_CHOOSE => 188 + (a & 255),        // 188..444
            A_TARGET => 444 + (a & 15),         // 444..460
            A_BUTTON => 460 + (a & 3),          // 460..464
            A_ORDER => 464 + (a & 31),          // 464..496
            A_EFFECT => 496 + (a & 31),         // 496..528
            _ => 0,
        }
    }

    /// index() の逆変換。
    pub fn from_index(i: usize) -> Action {
        let (k, a) = match i {
            0 => (A_PASS, 0),
            1..=32 => (A_HAND, i - 1),
            33..=40 => (A_EQUIP, i - 33),
            41..=72 => (A_ITEM, i - 41),
            73..=88 => (A_ALLY, i - 73),
            89..=120 => (A_GRAVE, i - 89),
            121 => (A_ARS_PLAY, 0),
            122..=153 => (A_TO_ARS, i - 122),
            154..=185 => (A_PDECK, i - 154),
            186 => (A_YES, 0),
            187 => (A_NO, 0),
            188..=443 => (A_CHOOSE, i - 188),
            444..=459 => (A_TARGET, i - 444),
            460..=463 => (A_BUTTON, i - 460),
            464..=495 => (A_ORDER, i - 464),
            496..=527 => (A_EFFECT, i - 496),
            _ => (A_PASS, 0),
        };
        Action::new(k, a as u8)
    }
}

pub const N_ACTIONS: usize = 528;

// カードを引数に持つ行動（A_HAND・A_ITEM・A_GRAVE・A_TO_ARS・A_PDECK、A_CHOOSE の下 5 ビット）は 5 ビットで、
// カードの種類が 32 を超えると別のカードと同じ番号になる（PR #1 レビュー 軽微1。次の PR の v1.1 で幅を広げる）
const _: () = assert!(crate::cards_gen::N_CARDS <= 32, "カード ID が行動番号の 5 ビットに収まらない");

/// 合法手の固定長バッファ。
#[derive(Clone, Copy)]
pub struct ActionList {
    pub a: [Action; 64],
    pub n: usize,
}

impl Default for ActionList {
    fn default() -> Self {
        ActionList { a: [Action(0); 64], n: 0 }
    }
}

impl ActionList {
    #[inline]
    pub fn clear(&mut self) {
        self.n = 0;
    }
    #[inline]
    pub fn push(&mut self, x: Action) {
        if self.n < 64 && !self.a[..self.n].contains(&x) {
            self.a[self.n] = x;
            self.n += 1;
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
