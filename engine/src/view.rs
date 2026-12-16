//! カードのビュー（案 2）: 観測のカードの区間と行動番号のカードの区間を「その学習（その実行）で使うカードの集合」だけで作る。
//!
//! - ローカル番号: 0 = なし（カード ID 0）、1..=n = ビューに入れたカード（ID 順）、n+1 = 「その他」（ビューが全カードでないときだけ。
//!   ビューに無いカードが現れたら（ありえない設定）debug では止め、release ではここに数える）。カードの区間の幅は `width()`
//!   = n（+ その他）。全カードのビュー `CardView::all()`（`ALL_VIEW`）は ローカル番号 = カード ID で、観測は今までの NC の並びと同じ。
//! - 表に無い ID（N_CARDS 以上。誘発の順番の鍵 ORDER_KEY_* など）は `DROP`（観測では数えない。今までの `c <= NC` と同じ）。
//! - 固定長・ヒープなし（glob→loc・loc→glob の大きさ ID_TBL = N_CARDS + 1 の表など。表に無い ID は `tix` で最後の行に寄せるので
//!   境界の確認が要らない）。ローカル番号は u16。観測の書き出しは表を 1 回引くだけ。
//! - 行動番号: カードを引数に持つ種類（A_HAND・A_ITEM・A_GRAVE・A_TO_ARS・A_PDECK・A_CHOOSE のゾーン×カード・A_ALT の組×カード）の
//!   区間の大きさを `card_block()` = 幅 + 1（ローカル番号 0..=幅）にする。規則の経路（legal・apply）は `Action`（グローバルのカード ID）
//!   のままで、番号への変換（`index`・`from_index`）は呼ぶ側（pyenv）がする。
//! - トークン（TY_TOKEN）は、どのカードがどれを作るかの表が無いので、`from_ids` が常に全部入れる（数枚なので安い）。

use crate::cards_gen::{ALLY_CARDS, CARDS, EQUIP_CARDS, N_CARDS, VISERAI_THE_FORSAKEN, VISERAI_USURPER};
use crate::types::*;

/// 表に無い ID（観測では数えない）。
pub const DROP: u16 = 0xFFFF;
/// ビューの名前の列の印: 「その他」を置く / 置かない（`CardView::from_names`・`names`）。
pub const OTHER_MARK: &str = "<other>";
pub const NO_OTHER_MARK: &str = "<no-other>";
/// Ally・装備の one-hot に入れる種類の上限（ビューの中の数）。
pub const MAX_VIEW_SLOT_CARDS: usize = 64;

/// カードのビュー（固定長、ヒープなし。Copy）。
#[derive(Clone, Copy)]
pub struct CardView {
    /// カード ID → ローカル番号（0 なし、1..=n、n+1 その他、DROP）
    loc: [u16; ID_TBL],
    /// ローカル番号 → カード ID（0 → 0、その他 → 0）。ローカル番号は 0..=N_CARDS
    glob: [CardId; ID_TBL],
    /// ビューのカードの数
    n: u16,
    /// カードの区間の幅（n + その他）
    w: u16,
    /// カード ID → 装備スロットの one-hot の添字（1 + ビューの装備の中の位置、それ以外は 1 + n_eq =「その他」）
    eq: [u8; ID_TBL],
    /// カード ID → Ally の one-hot の添字（ビューの Ally の中の位置、それ以外は n_al =「その他」）
    al: [u8; ID_TBL],
    eq_list: [CardId; MAX_VIEW_SLOT_CARDS],
    al_list: [CardId; MAX_VIEW_SLOT_CARDS],
    n_eq: u8,
    n_al: u8,
    /// 各種類の行動番号の先頭（start[k]..start[k+1] が種類 k）
    start: [u32; N_KINDS + 1],
}

/// 全カードのビュー（定数）。
pub const ALL: CardView = CardView::from_mask(&all_mask(), None);
/// 全カードのビュー（参照用の static）。
pub static ALL_VIEW: CardView = ALL;

const fn all_mask() -> [bool; ID_TBL] {
    let mut m = [false; ID_TBL];
    let mut c = 1;
    while c < N_CARDS {
        m[c] = true;
        c += 1;
    }
    m
}

impl CardView {
    /// 全カードのビュー。
    pub const fn all() -> CardView {
        ALL
    }

    /// 入れるカードの印（添字 = カード ID、1..N_CARDS だけ見る）から作る。other は「その他」を置くか（None なら全カードでないときだけ）。
    /// 「その他」を置かないビューでは、ビューに無いカードは観測で数えず（DROP）、行動番号はカード 0 の番号に寄る（debug では止まる）。
    /// チェックポイントのビューを後から（カード表が増えた後でも）同じ形で作り直すために、置くかどうかを指定できる。
    pub const fn from_mask(mask: &[bool; ID_TBL], other: Option<bool>) -> CardView {
        let mut loc = [DROP; ID_TBL];
        let mut glob = [0 as CardId; ID_TBL];
        loc[0] = 0;
        let mut n = 0usize;
        let mut c = 1;
        while c < N_CARDS {
            if mask[c] {
                n += 1;
                loc[c] = n as u16;
                glob[n] = c as CardId;
            }
            c += 1;
        }
        let other = match other {
            Some(x) => x,
            None => n < N_CARDS - 1,
        };
        let w = n + other as usize;
        if other {
            let mut c = 1;
            while c < N_CARDS {
                if !mask[c] {
                    loc[c] = (n + 1) as u16;
                }
                c += 1;
            }
        }
        // 装備・Ally の one-hot（EQUIP_CARDS・ALLY_CARDS の並びのうちビューにあるもの）
        let mut eq_list = [0 as CardId; MAX_VIEW_SLOT_CARDS];
        let mut n_eq = 0usize;
        let mut i = 0;
        while i < EQUIP_CARDS.len() {
            if mask[EQUIP_CARDS[i] as usize] {
                eq_list[n_eq] = EQUIP_CARDS[i];
                n_eq += 1;
            }
            i += 1;
        }
        let mut al_list = [0 as CardId; MAX_VIEW_SLOT_CARDS];
        let mut n_al = 0usize;
        let mut i = 0;
        while i < ALLY_CARDS.len() {
            if mask[ALLY_CARDS[i] as usize] {
                al_list[n_al] = ALLY_CARDS[i];
                n_al += 1;
            }
            i += 1;
        }
        let mut eq = [(1 + n_eq) as u8; ID_TBL];
        let mut al = [n_al as u8; ID_TBL];
        let mut i = 0;
        while i < n_eq {
            eq[eq_list[i] as usize] = (1 + i) as u8;
            i += 1;
        }
        let mut i = 0;
        while i < n_al {
            al[al_list[i] as usize] = i as u8;
            i += 1;
        }
        // 行動番号の区間
        let cb = w + 1;
        let mut start = [0u32; N_KINDS + 1];
        let mut k = 0;
        while k < N_KINDS {
            let b = if CARD_BLOCK_MUL[k] != 0 { CARD_BLOCK_MUL[k] * cb } else { FIXED_BLOCKS[k] };
            start[k + 1] = start[k] + b as u32;
            k += 1;
        }
        CardView { loc, glob, n: n as u16, w: w as u16, eq, al, eq_list, al_list, n_eq: n_eq as u8, n_al: n_al as u8, start }
    }

    /// カード ID の列から作る（順序・重複は問わない。ID 0 は無視）。トークン（TY_TOKEN）は常に全部入れる。
    /// 表に無い ID はエラー。「その他」は全カードでないときだけ置く。
    pub fn from_ids(ids: &[CardId]) -> Result<CardView, String> {
        CardView::from_ids_other(ids, None)
    }

    /// `from_ids` の「その他」を指定する版（None なら全カードでないときだけ）。
    pub fn from_ids_other(ids: &[CardId], other: Option<bool>) -> Result<CardView, String> {
        let mut m = [false; ID_TBL];
        for &c in ids {
            if c == 0 {
                continue;
            }
            if c as usize >= N_CARDS {
                return Err(format!("カード表に無いカード ID {c}"));
            }
            m[c as usize] = true;
        }
        for c in 1..N_CARDS {
            if CARDS[c].ty == TY_TOKEN {
                m[c] = true;
            }
        }
        // 対局中に変わる先のヒーロー（Viserai → Usurper。IARCards.php:378-381）はデッキのリストに無いので足す
        if m[VISERAI_THE_FORSAKEN as usize] {
            m[VISERAI_USURPER as usize] = true;
        }
        let n_eq = EQUIP_CARDS.iter().filter(|&&c| m[c as usize]).count();
        let n_al = ALLY_CARDS.iter().filter(|&&c| m[c as usize]).count();
        if n_eq > MAX_VIEW_SLOT_CARDS || n_al > MAX_VIEW_SLOT_CARDS {
            return Err(format!("ビューの装備 {n_eq}・Ally {n_al} が上限 {MAX_VIEW_SLOT_CARDS} を超える"));
        }
        let v = CardView::from_mask(&m, other);
        // 番号そのもののゾーン（Levia の許可の選択）の番号が区間に収まること（トークンを常に入れるので普通は満たす）
        // v3 担当 J: DYNPITCH の数（Sonata Fantasmia の X/2）は Sonata を含むビューでだけ要る（含まないビューでは出ない）
        let need = if m[crate::cards_gen::SONATA_FANTASMIA_BLUE as usize] { N_MODE_ARGS } else { crate::cards::levia_k2::MODE_NAMES.len() };
        if v.card_block() <= need {
            return Err(format!("ビューが小さすぎる（カードの区間 {} ≤ 番号そのもののゾーンの番号の数 {need}）", v.card_block()));
        }
        Ok(v)
    }

    /// Talishar のカード ID（文字列）の列から作る（`from_ids` と同じ。表に無い名前はエラー）。印 `OTHER_MARK`（"<other>"）が
    /// あれば「その他」を置き、`NO_OTHER_MARK`（"<no-other>"）があれば置かない（どちらも無ければ全カードでないときだけ）。
    /// `names()` はこの形（印つき）を返すので、チェックポイントに残した列からカード表が増えた後も同じ形のビューを作り直せる。
    pub fn from_names<S: AsRef<str>>(names: &[S]) -> Result<CardView, String> {
        let mut ids = Vec::with_capacity(names.len());
        let mut other = None;
        for s in names {
            let s = s.as_ref();
            if s == OTHER_MARK {
                other = Some(true);
                continue;
            }
            if s == NO_OTHER_MARK {
                other = Some(false);
                continue;
            }
            ids.push(crate::cards_gen::card_by_id(s).ok_or_else(|| format!("カード表に無いカード {s}"))?);
        }
        CardView::from_ids_other(&ids, other)
    }

    /// ビューの名前の列（ローカル番号 1..=n の順のカードの名前と、末尾に「その他」の印 `OTHER_MARK` か `NO_OTHER_MARK`）。
    /// `from_names` で同じビューに戻る。
    pub fn names(&self) -> Vec<String> {
        let mut v: Vec<String> = self.cards().iter().map(|&c| CARDS[c as usize].id.to_string()).collect();
        v.push(if self.w > self.n { OTHER_MARK } else { NO_OTHER_MARK }.to_string());
        v
    }

    /// ビューのカードの数（「その他」を除く）。
    #[inline]
    pub const fn n(&self) -> usize {
        self.n as usize
    }
    /// 観測のカードの区間の幅（n + 「その他」）。全カードのビューでは NC。
    #[inline]
    pub const fn width(&self) -> usize {
        self.w as usize
    }
    /// 全カードのビューか（カード表の全部が入っている）。
    #[inline]
    pub const fn is_all(&self) -> bool {
        self.n as usize == N_CARDS - 1
    }
    /// 「その他」のローカル番号（n+1）があるか。
    #[inline]
    pub const fn has_other(&self) -> bool {
        self.w > self.n
    }
    /// カード ID → ローカル番号（0 なし、1..=n、n+1 その他、DROP は表に無い ID）。
    #[inline(always)]
    pub fn loc(&self, card: CardId) -> u16 {
        self.loc[tix(card)]
    }
    /// ローカル番号 → カード ID（0 と「その他」は 0）。
    #[inline]
    pub fn glob(&self, l: usize) -> CardId {
        self.glob[l.min(ID_TBL - 1)]
    }
    /// ビューのカード（ローカル番号 1..=n の順のカード ID）。
    pub fn cards(&self) -> &[CardId] {
        &self.glob[1..=self.n as usize]
    }
    /// カードがビューに入っているか。
    #[inline]
    pub fn contains(&self, card: CardId) -> bool {
        let l = self.loc[tix(card)];
        l != 0 && l != DROP && l <= self.n
    }
    /// 装備スロットの one-hot の長さ（なし・ビューの装備・その他）。
    #[inline]
    pub const fn equip_len(&self) -> usize {
        self.n_eq as usize + 2
    }
    /// Ally の one-hot の長さ（ビューの Ally・その他）。
    #[inline]
    pub const fn ally_len(&self) -> usize {
        self.n_al as usize + 1
    }
    /// 場にある装備のカード → 装備スロットの one-hot の添字（1 + 位置か「その他」）。
    #[inline(always)]
    pub fn equip_idx(&self, card: CardId) -> usize {
        self.eq[tix(card)] as usize
    }
    /// 場にある Ally のカード → Ally の one-hot の添字（位置か「その他」）。
    #[inline(always)]
    pub fn ally_idx(&self, card: CardId) -> usize {
        self.al[tix(card)] as usize
    }
    /// 装備の one-hot に並ぶカード（ID）。
    pub fn equip_cards(&self) -> &[CardId] {
        &self.eq_list[..self.n_eq as usize]
    }
    /// Ally の one-hot に並ぶカード（ID）。
    pub fn ally_cards(&self) -> &[CardId] {
        &self.al_list[..self.n_al as usize]
    }

    // ---------------- 行動番号 ----------------

    /// カードを引数に持つ種類の、カードの区間 1 つの大きさ（ローカル番号 0..=幅）。
    #[inline]
    pub const fn card_block(&self) -> usize {
        self.w as usize + 1
    }
    /// 行動番号の数（方策の logits の長さ）。
    #[inline]
    pub const fn n_actions(&self) -> usize {
        self.start[N_KINDS] as usize
    }
    /// 種類 k の行動番号の先頭（k = N_KINDS で n_actions）。
    #[inline]
    pub const fn action_start(&self, k: usize) -> usize {
        self.start[k] as usize
    }
    /// 種類 k の行動番号の区間の大きさ。
    #[inline]
    pub const fn action_block(&self, k: usize) -> usize {
        (self.start[k + 1] - self.start[k]) as usize
    }

    /// 行動 → 行動番号 0..n_actions。合法手同士は衝突しない（ビューに無いカードは「その他」に寄るので、ビューが合っていれば）。
    /// 引数が区間を超える行動は区間の中に折り返す（起きない想定。debug では止める）。確保なし。
    #[inline]
    pub fn index(&self, a: Action) -> usize {
        let k = a.kind() as usize;
        if k >= N_KINDS {
            debug_assert!(false, "bad action kind {k}");
            return 0;
        }
        let arg = a.arg() as usize;
        let s = self.start[k] as usize;
        let mul = CARD_BLOCK_MUL[k];
        if mul != 0 {
            // 引数 = 区間の番号（A_CHOOSE のゾーン・A_ALT の組）<<CARD_BITS | カード
            let hi = arg >> CARD_BITS;
            let card = arg & CARD_MASK as usize;
            // 選択肢の番号そのものを引数に持つゾーン（Levia の許可の選択 Z_K2_MISC: モード 0..4）はカードとして引かない
            // （PR #30 レビュー 重大1: 小さいビューで別のモードが「その他」に重なっていた）
            if k == A_CHOOSE as usize && is_mode_zone(hi as u8) {
                debug_assert!(card < N_MODE_ARGS);
                return s + hi * self.card_block() + card.min(self.card_block() - 1);
            }
            let l = self.loc[tix(card as CardId)];
            debug_assert!(l != DROP && l <= self.n, "ビューに無いカードの行動: kind {k} card {card}");
            let l = if l == DROP { 0 } else { l as usize };
            debug_assert!(hi < mul, "action arg out of block: kind {k} arg {arg}");
            s + (hi % mul) * self.card_block() + l
        } else {
            let b = FIXED_BLOCKS[k];
            debug_assert!(arg < b, "action arg out of block: kind {k} arg {arg}");
            s + arg % b
        }
    }

    /// index() の逆変換。範囲外は PASS。「その他」の番号はカード 0 の行動になる（逆変換できない。合法手には出ない想定）。
    pub fn from_index(&self, i: usize) -> Action {
        if i >= self.n_actions() {
            return Action::PASS;
        }
        let mut k = 0;
        while self.start[k + 1] as usize <= i {
            k += 1;
        }
        let r = i - self.start[k] as usize;
        if CARD_BLOCK_MUL[k] != 0 {
            let cb = self.card_block();
            let (hi, lo) = (r / cb, r % cb);
            if k == A_CHOOSE as usize && is_mode_zone(hi as u8) {
                return Action(((k as u32) << 16) | ((hi as u32) << CARD_BITS) | lo as u32);
            }
            Action(((k as u32) << 16) | ((hi as u32) << CARD_BITS) | self.glob[lo] as u32)
        } else {
            Action(((k as u32) << 16) | r as u32)
        }
    }

    /// 全行動の表（添字 = 行動番号）: (種類、ゾーン、カードのローカル番号、その他の引数)。
    /// - カード: カードを引数に持つ行動（A_HAND・A_ITEM・A_GRAVE・A_TO_ARS・A_PDECK・A_CHOOSE・A_ALT）はローカル番号 0..=幅
    ///   （0 = カード ID 0、幅 = 「その他」のときはそれ）。全カードのビューではカード ID と同じ。それ以外は -1。
    /// - ゾーン: A_CHOOSE のゾーン（Z_*）、それ以外は -1。
    /// - その他の引数: スロット（A_EQUIP・A_ALLY）、対象（A_TARGET）、ボタン、並び、効果 ID、A_ALT の組の番号。カードの行動と引数の無い行動は -1。
    /// 方策の頭をカードの埋め込みで共有する設計（行動番号 → カード）に使う。対局の経路の外（確保あり）。
    pub fn action_table(&self) -> Vec<(u8, i16, i16, i16)> {
        (0..self.n_actions()).map(|i| self.action_table_row(i)).collect()
    }

    /// action_table の 1 行（i < n_actions）。
    pub fn action_table_row(&self, i: usize) -> (u8, i16, i16, i16) {
        // 区間の中の位置 r は 16 ビットを超えうる（A_CHOOSE はカードの区間 × 16）ので usize で割ってから i16 に（各欄は区間の番号・ローカル番号で収まる）
        let cb = self.card_block();
        let mut k = 0;
        while k + 1 < N_KINDS && self.start[k + 1] as usize <= i {
            k += 1;
        }
        let r = i - self.start[k] as usize;
        let (hi, lo) = ((r / cb) as i16, (r % cb) as i16);
        let kk = k as u8;
        match kk {
            A_HAND | A_ITEM | A_GRAVE | A_TO_ARS | A_PDECK => (kk, -1, r as i16, -1),
            // 番号そのものを引数に持つゾーン: カードの欄は -1、その他の引数に番号（ビューに依らない）
            A_CHOOSE if is_mode_zone(hi as u8) => (kk, hi, -1, lo),
            A_CHOOSE => (kk, hi, lo, -1),
            A_ALT => (kk, -1, lo, hi + 1),
            A_EQUIP | A_ALLY | A_TARGET | A_BUTTON | A_ORDER | A_EFFECT | A_OPT => (kk, -1, -1, r as i16),
            _ => (kk, -1, -1, -1),
        }
    }
}

/// A_CHOOSE で引数がカードでなく選択肢の番号そのもののゾーン（Levia の追放からプレイする許可の選択 Z_K2_MISC）。
#[inline]
pub const fn is_mode_zone(z: u8) -> bool {
    z == crate::cards::levia_k2::Z_K2_MISC
}
/// そのゾーンの番号の数（levia_k2::MODE_NAMES）。どのビューでも区間の幅（カード数＋1）より小さい。
pub const N_MODE_ARGS: usize = (crate::cards::viserai_j::DYN_BASE + crate::cards::viserai_j::DYN_N) as usize; // v3 担当 J: DYNPITCH の数（X/2）も

impl Default for CardView {
    fn default() -> Self {
        ALL
    }
}

impl PartialEq for CardView {
    fn eq(&self, o: &CardView) -> bool {
        self.loc == o.loc
    }
}

impl core::fmt::Debug for CardView {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "CardView(n={}, width={})", self.n, self.w)
    }
}

const _: () = assert!(ALL.width() == N_CARDS - 1 && ALL.is_all());
const _: () = assert!(ALL.equip_len() == EQUIP_CARDS.len() + 2 && ALL.ally_len() == ALLY_CARDS.len() + 1);
const _: () = assert!(EQUIP_CARDS.len() <= MAX_VIEW_SLOT_CARDS && ALLY_CARDS.len() <= MAX_VIEW_SLOT_CARDS);
