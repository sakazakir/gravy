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
    /// 隠れたゾーン（手札・裏向きのアーセナル・デッキ）から公開されたカードの列のハッシュ（診断・テスト用。観測にも規則にも使わない）。
    /// 2 つの局面でこれが同じなら、このプレイヤーの隠れたカードについて相手が見たものは同じ。1 手の中で公開されてすぐ
    /// 隠れたゾーンへ戻ったカード（強制ピッチ → ターン終了でデッキの下 → ドロー）も、ここには残る（tests/know_leak.rs が使う）。
    pub pub_hash: u32,
}

#[inline]
fn mix(h: u32, c: u8, tag: u32) -> u32 {
    (h ^ (c as u32 + 1).wrapping_mul(0x9E37_79B1) ^ tag).rotate_left(5).wrapping_mul(0x85EB_CA6B)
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
        if !to_hand {
            k.pub_hash = mix(k.pub_hash, c, 1);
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
    /// 非公開で置くとき、全員が知っていた上の区間は分からない 1 枚の下になって位置を表せなくなるので、
    /// 「デッキのどこかにある」（kdeck）へ移す（下の既知の区間と重なる位置は下として残るので重ねて数えない）。
    /// 持ち主はその区間を引き続き知っている（top_own に含める）。
    pub fn kn_put_top(&mut self, p: u8, public: bool, own: bool) {
        let pl = &mut self.p[p as usize];
        let len = pl.deck.len();
        let top = pl.deck.c[0];
        let k = &mut pl.kn;
        if public {
            k.top_pub = (k.top_pub + 1).min(len as u8);
        } else if k.top_pub > 0 {
            // 置く前の上の区間は、今の添字 1..=top_pub
            let t = (k.top_pub as usize).min(len - 1);
            let b0 = len - (k.bot_pub as usize).min(len);
            for j in 1..=t {
                if j < b0 {
                    push_lossy(&mut k.kdeck, pl.deck.c[j]);
                }
            }
            let m = t.max(k.top_own as usize).min(KTOP).min(len - 1);
            k.ktop[..m].copy_from_slice(&pl.deck.c[1..1 + m]);
            k.top_own = m as u8;
            k.top_pub = 0;
        }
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

    /// デッキの一番上（添字 0）から c を**非公開で**取り出した**後**に呼ぶ（OPT: 持ち主だけが見て、必ずデッキへ戻す）。
    /// 相手に分かるのは「上から 1 枚取った」ことだけなので、位置の分からない既知（kdeck・khid）をカードの種類で触らない
    /// （触ると、隠れたカードが何だったかが相手の観測に漏れる。v1.1 レビュー k2 重大）。
    /// 全員が知っている位置のカードだったら、戻る位置（上か下か、その中の順）は相手に分からないので
    /// 「デッキのどこかにある」（kdeck）へ移す。戻すまでの間は `kn_check` が選択肢に置いたカードもデッキとして数える。
    pub fn kn_deck_top_taken_private(&mut self, p: u8, c: u8) {
        let pl = &mut self.p[p as usize];
        let len_before = pl.deck.len() + 1;
        let k = &mut pl.kn;
        let was_pub = k.is_pub_pos(0, len_before);
        if k.top_pub > 0 {
            k.top_pub -= 1;
        }
        if k.top_own > 0 {
            let n = k.top_own as usize;
            k.ktop.copy_within(1..n, 0);
            k.ktop[n - 1] = 0;
            k.top_own -= 1;
        }
        if (k.bot_pub as usize) >= len_before {
            k.bot_pub -= 1;
        }
        if was_pub {
            push_lossy(&mut k.kdeck, c);
        }
    }

    /// 隠れたカードを**非公開で**デッキの一番下に置いた**後**に呼ぶ（Sink Below・Crown of Providence・OPT の下）。
    /// 下の既知の区間は、分からない 1 枚の上にずれて位置を表せなくなるので「デッキのどこかにある」（kdeck）へ移す。
    /// 上の既知の区間と重なる位置は上として残るので重ねて数えない（持ち主だけが知る底は追跡しない）。
    pub fn kn_bottom_private(&mut self, p: u8) {
        let pl = &mut self.p[p as usize];
        let len = pl.deck.len();
        let k = &mut pl.kn;
        // 置いたカード（添字 len-1）を除く、既知だった下の区間は添字 len-1-nb .. len-1
        let nb = (k.bot_pub as usize).min(len.saturating_sub(1));
        for j in (len - 1 - nb)..(len.saturating_sub(1)) {
            if j >= k.top_pub as usize {
                push_lossy(&mut k.kdeck, pl.deck.c[j]);
            }
        }
        k.bot_pub = 0;
    }

    /// 手札か裏向きのアーセナルから 1 枚が**非公開で**離れた（デッキの底へ）。相手はどのカードが離れたか分からないので、
    /// 「手札にあると知られている」カードは「どこかにある」（khid）へ移す。
    /// 裏向きのアーセナルから離れたときも同じ: 手札と裏向きのアーセナルは 1 つの区域として追跡しているので、離れた 1 枚が
    /// 既知のカードかもしれない（残すと不変量が壊れ、離れたカードの種類で分ければ漏れになる。v1.1 レビュー k4 軽微2 は直さない）。
    pub fn kn_hand_private_left(&mut self, p: u8) {
        let k = &mut self.p[p as usize].kn;
        for j in 0..k.khand.len() {
            let c = k.khand.c[j];
            push_lossy(&mut k.khid, c);
        }
        k.khand.clear();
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
                k.pub_hash = mix(k.pub_hash, c, 2);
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
        k.pub_hash = mix(k.pub_hash, c, 3);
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
            // 威圧で裏向きに追放された手札は、相手から見ると「手札を離れたが何か分からない」ので khid の置き場として数える
            // （khand の検査の後に足す。cards/levia_k3.rs の intimidate）
            let mut int_ban = [0i32; 256];
            for (i, &c) in pl.banish.as_slice().iter().enumerate() {
                if i < 128 && pl.ban_int >> i & 1 != 0 {
                    int_ban[(c & 0x7f) as usize] += 1;
                }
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
            // OPT で見ている間のカードはデッキから取り除かれて選択肢にある（必ずデッキへ戻る）ので、デッキとして数える
            if self.phase == PH_OPT && self.current as usize == p {
                for o in &self.opts[..self.n_opts as usize] {
                    if o.zone == crate::cards::v11_k2::Z_OPT {
                        cd[(o.idx & 0x7f) as usize] += 1;
                    }
                }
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
                } else if int_ban[c as usize] > 0 {
                    int_ban[c as usize] -= 1;
                } else {
                    return Err(format!("p{p}: どこかにあると知られている {c} が隠れたゾーンに無い"));
                }
            }
        }
        Ok(())
    }
}
