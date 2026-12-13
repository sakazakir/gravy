//! 既知情報の追跡（規則には影響しない。観測と determinize のための状態）。
//!
//! 人が完全に記憶していれば分かる情報を、プレイヤーごとに `Player.kn`（`Know`）に持つ。規則の経路はこの状態を読まない
//! （読むのは obs.rs・determinize・不変量の確認だけ）ので、足しても Talishar との一致は変わらない。
//!
//! - デッキの上: `top_pub`（上から何枚を全員が知っているか: Murderous Rabble・Saltwater Swell の公開で上に残ったカード）と
//!   `top_own`（上から何枚を持ち主が知っているか: Compass で見た、Chart the High Seas で見た。`KTOP` 枚まで）。
//!   持ち主は全員が知っている分も知っているので、持ち主が知っている枚数は max(top_own, top_pub)。
//!   `ktop` は持ち主が知っている上のカードの ID（`top_own` 枚。不変量の確認と determinize の後の付け直しに使う）。
//! - デッキの下: `bot_pub`（下から何枚を全員が知っているか: ピッチしたカードを終了時に下へ戻した、Scooba・Tip the Barkeep で下に置いた）。
//!   下へ置く順は公開とみなす（推測: Talishar はピッチ置き場から 1 枚ずつ下へ戻す入力を相手にも見せる）。
//!   デッキが減って下の既知の区間が上まで来たら、上のカードも全員が知っていることになる（引いたら「手札にあると知られている」へ）。
//! - `kdeck`: 位置は分からないがデッキの中にあると全員が知っているカード（切り混ぜで上・下の既知の区間が崩れたもの）。
//! - `khand`: 手札（と裏向きのアーセナル）にあると全員が知っているカード（全員が知っているデッキの上のカードを引いた等）。
//!   手札から裏向きのアーセナルへ置いても、どのカードを置いたかは相手に分からないので、手札と裏向きのアーセナルを 1 つの区域として扱う。
//! - `khid`: 手札・アーセナル・デッキのどこかにあると全員が知っているカード（`kdeck` があるときに位置の分からないカードを引くと、
//!   引いたのが `kdeck` のどれかかもしれないので `khid` へ移す）。
//!
//! 単純化（README にも書く）: 既知のカードと同じ名前のカードが公開ゾーンへ出たら、既知の 1 枚を使ったものとして既知を 1 減らす
//! （本当は既知でない方のカードだったかもしれないので、既知は「少なくともこれだけ」の下限として正しいまま、情報は少し失う）。
//! `kdeck`・`khand`・`khid` は上限つき（溢れたら捨てる。下限としては正しいまま）。
//!
//! 公開か持ち主だけかの判断（Talishar b34ad12b）:
//! - Murderous Rabble・Saltwater Swell: `Deck::Reveal`（全員にログと REVEAL のイベント）→ 公開（SEAShared.php:849-869）。
//! - Compass of Sunken Depths: `LookAtTopCard` → PEEKTOPCARD（見る本人へのイベント）→ 持ち主だけ（SEAShared.php:524-526、OUTShared.php:745-772）。
//! - Chart the High Seas: 上 2 枚の名前は本人の SETDQCONTEXT だけ → 持ち主だけ（SEAShared.php:545-571）。2 枚とも必ずデッキを出る。
//! - Call to the Grave: 本人がデッキ全体から選び、切り混ぜる → 上・下の既知はなくなる（位置の分からない「デッキにある」に変わる）。

use crate::game::*;
use crate::types::*;

/// 持ち主が知っているデッキの上の枚数の上限（`ktop` の大きさ）。
pub const KTOP: usize = 4;

/// 1 プレイヤーについての既知情報。
#[derive(Clone, Copy, Default)]
pub struct Know {
    pub top_pub: u8,
    pub top_own: u8,
    pub ktop: [u8; KTOP],
    pub bot_pub: u8,
    pub kdeck: Zone<16>,
    pub khand: Zone<8>,
    pub khid: Zone<16>,
}

#[inline]
fn push_lossy<const N: usize>(z: &mut Zone<N>, c: u8) {
    if z.len() < N {
        z.push(c);
    }
}

#[inline]
fn take<const N: usize>(z: &mut Zone<N>, c: u8) -> bool {
    if let Some(i) = z.find(c) {
        z.remove(i);
        true
    } else {
        false
    }
}

impl Know {
    /// 持ち主が知っている上の枚数（全員が知っている分を含む）。
    #[inline]
    pub fn top_owner(&self) -> usize {
        self.top_own.max(self.top_pub) as usize
    }
    /// デッキ（枚数 len）の添字 i を全員が知っているか。
    #[inline]
    pub fn is_pub_pos(&self, i: usize, len: usize) -> bool {
        i < self.top_pub as usize || i + (self.bot_pub as usize) >= len
    }
    /// デッキ（枚数 len）の添字 i を持ち主が知っているか。
    #[inline]
    pub fn is_own_pos(&self, i: usize, len: usize) -> bool {
        i < self.top_owner() || self.is_pub_pos(i, len)
    }
}

impl Game {
    /// デッキの添字 i から c を取り除いた**後**に呼ぶ。to_hand: 手札へ（引いた）。false なら公開ゾーン（墓地・ピッチ置き場など）へ。
    pub fn kn_deck_removed(&mut self, p: u8, i: usize, c: u8, to_hand: bool) {
        let pl = &mut self.p[p as usize];
        let len_before = pl.deck.len() + 1;
        let k = &mut pl.kn;
        let was_pub = k.is_pub_pos(i, len_before);
        if i < k.top_pub as usize {
            k.top_pub -= 1;
        }
        if i < k.top_own as usize {
            let n = k.top_own as usize;
            k.ktop.copy_within(i + 1..n, i);
            k.ktop[n - 1] = 0;
            k.top_own -= 1;
        }
        if i + (k.bot_pub as usize) >= len_before {
            k.bot_pub -= 1;
        }
        if to_hand {
            if was_pub {
                push_lossy(&mut k.khand, c);
            } else if !k.kdeck.is_empty() {
                // 引いたのが「デッキにあると知られている」カードかもしれない → 「どこかにある」へ
                for j in 0..k.kdeck.len() {
                    push_lossy(&mut k.khid, k.kdeck.c[j]);
                }
                k.kdeck.clear();
            }
        } else if !was_pub && !take(&mut k.kdeck, c) {
            take(&mut k.khid, c);
        }
    }

    /// デッキの一番下に 1 枚置いた**後**に呼ぶ（公開されたカードを下へ: ピッチの戻し、Scooba、Tip the Barkeep）。
    pub fn kn_put_bottom(&mut self, p: u8) {
        let pl = &mut self.p[p as usize];
        let len = pl.deck.len() as u8;
        pl.kn.bot_pub = (pl.kn.bot_pub + 1).min(len);
    }

    /// デッキの一番上に 1 枚置いた**後**に呼ぶ（v1.1 以降のカード用）。public: 全員がそのカードを知っている、
    /// own: 持ち主が知っている（public なら own も真とみなす）。
    pub fn kn_put_top(&mut self, p: u8, public: bool, own: bool) {
        let pl = &mut self.p[p as usize];
        let len = pl.deck.len();
        let top = pl.deck.c[0];
        let k = &mut pl.kn;
        k.top_pub = if public { (k.top_pub + 1).min(len as u8) } else { 0 };
        if public || own {
            let n = (k.top_own as usize).min(KTOP - 1);
            k.ktop.copy_within(0..n, 1);
            k.ktop[0] = top;
            k.top_own = (n + 1) as u8;
        } else {
            k.top_own = 0;
        }
        if (k.bot_pub as usize) >= len {
            k.bot_pub = (len - 1) as u8;
        }
    }

    /// 上から n 枚を全員に公開する（カードはデッキに残る）。
    pub fn kn_reveal_top(&mut self, p: u8, n: usize) {
        let pl = &mut self.p[p as usize];
        let len = pl.deck.len();
        let n = n.min(len);
        let k = &mut pl.kn;
        for j in 0..n {
            if !k.is_pub_pos(j, len) {
                // 位置の分からない既知のカードと同じ名前なら、それが見えたものとして重ねて数えない
                let c = pl.deck.c[j];
                if !take(&mut k.kdeck, c) {
                    take(&mut k.khid, c);
                }
            }
        }
        k.top_pub = k.top_pub.max(n as u8);
        self.kn_peek_top(p, n);
    }

    /// 持ち主だけが上から n 枚を見る。
    pub fn kn_peek_top(&mut self, p: u8, n: usize) {
        let pl = &mut self.p[p as usize];
        let n = n.min(pl.deck.len()).min(KTOP);
        let k = &mut pl.kn;
        k.top_own = k.top_own.max(n as u8);
        let m = k.top_own as usize;
        k.ktop[..m].copy_from_slice(&pl.deck.c[..m]);
    }

    /// デッキを切り混ぜる**前**に呼ぶ: 上・下の既知の区間のカードは「デッキのどこかにある」に変わる。
    pub fn kn_shuffle(&mut self, p: u8) {
        let pl = &mut self.p[p as usize];
        let len = pl.deck.len();
        let k = &mut pl.kn;
        for j in 0..len {
            if k.is_pub_pos(j, len) {
                push_lossy(&mut k.kdeck, pl.deck.c[j]);
            }
        }
        k.top_pub = 0;
        k.top_own = 0;
        k.ktop = [0; KTOP];
        k.bot_pub = 0;
    }

    /// 手札か裏向きのアーセナルのカード c が公開された（プレイ・ピッチ・ブロック・捨てる・破壊）。
    pub fn kn_hand_public(&mut self, p: u8, c: u8) {
        let k = &mut self.p[p as usize].kn;
        if !take(&mut k.khand, c) {
            take(&mut k.khid, c);
        }
    }

    /// 公開ゾーンのカードが手札に入った（v1.1 以降のカード用: 墓地から手札へ など）。
    pub fn kn_hand_add(&mut self, p: u8, c: u8) {
        push_lossy(&mut self.p[p as usize].kn.khand, c);
    }

    /// 全員が知っているデッキのカードの種類ごとの枚数を f に渡す（上・下の既知の区間と kdeck）。確保なし。
    #[inline]
    pub fn kn_for_each_known_deck(&self, p: u8, mut f: impl FnMut(u8)) {
        let pl = &self.p[p as usize];
        let len = pl.deck.len();
        let k = &pl.kn;
        let t = (k.top_pub as usize).min(len);
        let b0 = len - (k.bot_pub as usize).min(len);
        for j in 0..len {
            if j < t || j >= b0 {
                f(pl.deck.c[j]);
            }
        }
        for &c in k.kdeck.as_slice() {
            f(c);
        }
    }

    /// 既知情報の不変量（selfplay・テスト用）。違反があれば理由を返す。
    pub fn kn_check(&self) -> Result<(), String> {
        for p in 0..2usize {
            let pl = &self.p[p];
            let k = &pl.kn;
            let len = pl.deck.len();
            if k.top_pub as usize > len || k.top_own as usize > len.min(KTOP) || k.bot_pub as usize > len {
                return Err(format!("p{p}: 既知の枚数がデッキより多い top_pub {} top_own {} bot_pub {} deck {len}", k.top_pub, k.top_own, k.bot_pub));
            }
            for j in 0..k.top_own as usize {
                if k.ktop[j] != pl.deck.c[j] {
                    return Err(format!("p{p}: 既知の上 {j} 枚目 {} が実際 {} と違う", k.ktop[j], pl.deck.c[j]));
                }
            }
            // 手札＋裏向きアーセナル ⊇ khand
            let mut ch = [0i32; 256];
            for &c in pl.hand.as_slice() {
                ch[c as usize] += 1;
            }
            if pl.arsenal != 0 && !pl.arsenal_up {
                ch[pl.arsenal as usize] += 1;
            }
            for &c in k.khand.as_slice() {
                ch[c as usize] -= 1;
                if ch[c as usize] < 0 {
                    return Err(format!("p{p}: 手札にあると知られている {c} が手札に無い"));
                }
            }
            // デッキ ⊇ 既知の区間＋kdeck
            let mut cd = [0i32; 256];
            for &c in pl.deck.as_slice() {
                cd[c as usize] += 1;
            }
            let mut bad = None;
            self.kn_for_each_known_deck(p as u8, |c| {
                cd[c as usize] -= 1;
                if cd[c as usize] < 0 {
                    bad = Some(c);
                }
            });
            if let Some(c) = bad {
                return Err(format!("p{p}: デッキにあると知られている {c} の枚数が実際より多い"));
            }
            // 残り（手札・アーセナル・デッキの既知でない分）⊇ khid
            for &c in k.khid.as_slice() {
                if ch[c as usize] > 0 {
                    ch[c as usize] -= 1;
                } else if cd[c as usize] > 0 {
                    cd[c as usize] -= 1;
                } else {
                    return Err(format!("p{p}: どこかにあると知られている {c} が隠れたゾーンに無い"));
                }
            }
        }
        Ok(())
    }
}
