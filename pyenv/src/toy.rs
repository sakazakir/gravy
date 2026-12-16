//! 配管と学習を試すための小さなおもちゃのゲーム（本物のエンジンが来るまでの代わり）。
//!
//! 本物と同じ性質を持たせてある:
//! - 2 席。次に誰が動くかが可変（攻撃 → 相手の防御 → また攻撃。防御の札が無ければ自動で通り、同じ席が続けて動く）。
//! - 合法手のマスク、隠れ情報（手札の中身。相手には枚数だけ見える。critic は中身も見る）。
//! - 報酬は終局の勝敗だけ。1 局はおよそ 30〜100 手。
//! - 上手い手と下手な手の差がはっきりある（攻撃せずにターンを終える・大きい札を小さい攻撃の防御に使う、は損）。
//!
//! ルール:
//! - 札は K=6 種類（強さ 1..6）。山札は無限で、引く札の種類は状態の中の乱数で一様に決まる。
//! - ライフ 20、手札 5 枚で始まる。先攻は乱数。
//! - 手番の席は 1 ターンに 3 回まで、手札の札で攻撃できる（行動 0..K: 種類 t の札で攻撃、強さ t+1）。
//!   ターンを終える（行動 2K）と手札を 5 枚まで引き、相手のターンになる。攻撃回数を使い切るか手札が無くなると自動で終わる。
//! - 攻撃されたら、相手は手札の札 1 枚で防御する（行動 K..2K: 種類 u、u+1 だけ減らす）か、そのまま受ける（行動 2K）。
//!   防御に使った札は捨てる。ライフが 0 以下で負け。
//! - 合計 40 ターンで終わらなければライフの多い方の勝ち（同じなら引き分け）。
//!
//! 観測を本物の大きさ（600 次元・行動 400）にした版を `ToyGame<586, 387>` で作れる（増えた所は常に 0・非合法）。

use crate::core::EnvCore;

pub const K: usize = 6;
pub const BASE_OBS: usize = K + 8;
pub const BASE_ACTIONS: usize = 2 * K + 1;
pub const PASS: usize = 2 * K;
const START_LIFE: i8 = 20;
const HAND: u8 = 5;
const ENERGY: u8 = 3;
const MAX_TURNS: u16 = 40;
const NO_WINNER: u8 = 255;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToyGame<const OP: usize, const AP: usize> {
    life: [i8; 2],
    hand: [[u8; K]; 2],
    rng: u64,
    turn_player: u8,
    to_act: u8,
    /// 0 = 手番の席が攻撃を選ぶ、1 = 相手が防御を選ぶ
    phase: u8,
    energy: u8,
    pending: u8,
    turn: u16,
    winner: u8,
}

impl<const OP: usize, const AP: usize> ToyGame<OP, AP> {
    #[inline]
    fn rand(&mut self) -> u64 {
        // xorshift64*
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn hand_size(&self, p: usize) -> u8 {
        self.hand[p].iter().sum()
    }

    fn draw_to(&mut self, p: usize, n: u8) {
        while self.hand_size(p) < n {
            let t = (self.rand() >> 33) as usize % K;
            self.hand[p][t] += 1;
        }
    }

    /// 合法手を書き、その数を返す。
    #[inline]
    fn legal(&self, mask: &mut [u8]) -> usize {
        mask.fill(0);
        if self.winner != NO_WINNER {
            return 0;
        }
        let p = self.to_act as usize;
        let mut cnt = 1;
        mask[PASS] = 1;
        let off = if self.phase == 0 { 0 } else { K };
        if self.phase == 1 || self.energy > 0 {
            for t in 0..K {
                if self.hand[p][t] > 0 {
                    mask[off + t] = 1;
                    cnt += 1;
                }
            }
        }
        cnt
    }

    fn end_turn(&mut self) {
        let p = self.turn_player as usize;
        self.draw_to(p, HAND);
        self.turn += 1;
        if self.turn >= MAX_TURNS {
            self.winner = if self.life[0] > self.life[1] {
                0
            } else if self.life[1] > self.life[0] {
                1
            } else {
                2
            };
            return;
        }
        self.turn_player ^= 1;
        self.to_act = self.turn_player;
        self.phase = 0;
        self.energy = ENERGY;
    }

    /// エンジンの「1 手」（自動進行なし）。
    pub fn step(&mut self, a: usize) {
        let p = self.to_act as usize;
        if self.phase == 0 {
            if a == PASS {
                self.end_turn();
            } else {
                debug_assert!(a < K && self.hand[p][a] > 0 && self.energy > 0);
                self.hand[p][a] -= 1;
                self.energy -= 1;
                self.pending = a as u8 + 1;
                self.phase = 1;
                self.to_act ^= 1;
            }
        } else {
            let mut dmg = self.pending as i8;
            if a != PASS {
                let u = a - K;
                debug_assert!(u < K && self.hand[p][u] > 0);
                self.hand[p][u] -= 1;
                dmg = (dmg - (u as i8 + 1)).max(0);
            }
            self.life[p] -= dmg;
            self.pending = 0;
            self.phase = 0;
            self.to_act = self.turn_player;
            if self.life[p] <= 0 {
                self.winner = self.turn_player;
            }
        }
    }

    pub fn life(&self) -> [i8; 2] {
        self.life
    }
}

impl<const OP: usize, const AP: usize> EnvCore for ToyGame<OP, AP> {
    const OBS_DIM: usize = BASE_OBS + OP;
    const COBS_DIM: usize = K;
    const N_ACTIONS: usize = BASE_ACTIONS + AP;
    type Cfg = ();

    fn blank(_: &()) -> Self {
        ToyGame {
            life: [START_LIFE; 2],
            hand: [[0; K]; 2],
            rng: 1,
            turn_player: 0,
            to_act: 0,
            phase: 0,
            energy: ENERGY,
            pending: 0,
            turn: 0,
            winner: NO_WINNER,
        }
    }

    fn reset(&mut self, _: &(), seed: u64) {
        *self = Self::blank(&());
        self.rng = seed | 1;
        self.rand();
        self.draw_to(0, HAND);
        self.draw_to(1, HAND);
        self.turn_player = (self.rand() >> 40) as u8 & 1;
        self.to_act = self.turn_player;
    }

    #[inline]
    fn to_act(&self) -> u8 {
        self.to_act
    }

    #[inline]
    fn winner(&self) -> Option<u8> {
        if self.winner == NO_WINNER {
            None
        } else {
            Some(self.winner)
        }
    }

    #[inline]
    fn write_obs(&self, _: &(), obs: &mut [u8], cobs: &mut [u8], mask: &mut [u8]) {
        let p = self.to_act as usize;
        let o = p ^ 1;
        obs[..K].copy_from_slice(&self.hand[p]);
        obs[K] = self.life[p].max(0) as u8;
        obs[K + 1] = self.life[o].max(0) as u8;
        obs[K + 2] = self.hand_size(o);
        obs[K + 3] = self.phase;
        obs[K + 4] = self.energy;
        obs[K + 5] = self.pending;
        obs[K + 6] = (self.turn_player as usize == p) as u8;
        obs[K + 7] = self.turn.min(255) as u8;
        obs[BASE_OBS..].fill(0);
        cobs.copy_from_slice(&self.hand[o]);
        self.legal(mask);
    }

    #[inline]
    fn step_auto(&mut self, _: &(), action: usize) {
        self.step(action);
        let mut m = [0u8; BASE_ACTIONS];
        while self.winner == NO_WINNER {
            if self.legal(&mut m) != 1 {
                break;
            }
            self.step(PASS); // 合法手が 1 つなら必ず PASS
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::pick_uniform;
    type T = ToyGame<0, 0>;

    #[test]
    fn random_games_terminate_in_range() {
        let mut lens = Vec::new();
        for s in 0..2000u64 {
            let mut g = T::blank(&());
            g.reset(&(), s);
            let mut rng = s + 7;
            let mut n = 0;
            let (mut o, mut c, mut m) = ([0u8; T::OBS_DIM], [0u8; T::COBS_DIM], [0u8; T::N_ACTIONS]);
            while g.winner().is_none() {
                g.write_obs(&(), &mut o, &mut c, &mut m);
                assert!(m.iter().filter(|&&x| x != 0).count() >= 2, "自動進行の後は合法手が 2 つ以上");
                g.step_auto(&(), pick_uniform(&m, &mut rng));
                n += 1;
                assert!(n < 1000);
            }
            lens.push(n);
        }
        let avg = lens.iter().sum::<usize>() as f64 / lens.len() as f64;
        assert!((20.0..150.0).contains(&avg), "平均 {avg}");
    }
}
