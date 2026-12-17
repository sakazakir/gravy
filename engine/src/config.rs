//! 開始局面の設定（デッキ JSON・runner.php のシナリオ JSON から）と、デッキ順の上書き・決定化の入口。
//! 設定の読み込みは対局の経路の外なので serde_json を使う（1 手の処理では使わない）。

use crate::cards_gen::*;
use crate::game::*;
use crate::types::*;
use serde_json::Value;

#[derive(Clone, Debug, Default)]
pub struct SideConfig {
    pub hero: CardId,
    /// v2: 武器（キャラクターの配列の hero の次。runner.php:48 の [hero, weapons, equip]）
    pub weapons: Vec<CardId>,
    pub equip: Vec<CardId>,
    pub deck: Vec<CardId>, // 先頭が一番上
    pub hand: Vec<CardId>,
    pub life: Option<i16>,
    /// 局面を作るための項目（runner.php の「Rig the zones」と同じ意味。シナリオ JSON だけ）。
    /// 墓地（置く順。AddGraveyard を通すので Gravy の「青が墓地に置かれた」の効果は付く。今ターンの数は 0 に戻す）
    pub grave: Vec<CardId>,
    /// 表向きのアーセナル（Gravy は 1 枠なので最後の 1 枚が残る）
    pub arsenal: Vec<CardId>,
    /// 場の Ally（出た順。出たばかりではなく、使える状態で置く）
    pub allies: Vec<CardId>,
    /// v2: 追放（置く順。`(カード, 裏向き)`。runner.php は BanishCardForPlayer(…, "DECK", "DOWN" か "-") で置く）
    pub banish: Vec<(CardId, bool)>,
    /// v3: オーラ（置く順。runner.php は PlayAura で置き、その誘発（Viserai の Runechant）と今ターンの数を捨てる）
    pub auras: Vec<CardId>,
}

impl SideConfig {
    /// この席のカード（ヒーロー・武器・装備・デッキと、シナリオのゾーン）が立てる Game.feat のビット（`cards::feat_of_card` の和）。
    pub fn feat(&self) -> u32 {
        let f = crate::cards::feat_of_card;
        let mut x = f(self.hero);
        for z in [&self.weapons, &self.equip, &self.deck, &self.hand, &self.grave, &self.arsenal, &self.allies, &self.auras] {
            x |= z.iter().fold(0, |a, &c| a | f(c));
        }
        self.banish.iter().fold(x, |a, &(c, _)| a | f(c))
    }
}

#[derive(Clone, Debug, Default)]
pub struct Config {
    pub p: [SideConfig; 2],
    pub first: u8, // 0/1（Talishar の 1/2 から 1 引いた値）
    pub turn: u16,
}

/// 開発用: 未実装の印（`implemented` が false）のカードを含むデッキも受け付ける。カードを実装している途中に
/// replay・serve・selfplay などのバイナリからだけ使う（環境変数 `GRAVY_ALLOW_UNIMPL=1` のとき `allow_unimplemented_from_env` が立てる）。
/// VecEnv（pyenv）からは呼ばない: 学習・評価で未実装のカードを黙って「効果なし」で動かさないため。
pub static ALLOW_UNIMPLEMENTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// バイナリの最初に呼ぶ。環境変数 `GRAVY_ALLOW_UNIMPL=1` なら未実装のカードも受け付ける。立てたら真を返す。
pub fn allow_unimplemented_from_env() -> bool {
    let on = std::env::var("GRAVY_ALLOW_UNIMPL").map(|v| v == "1").unwrap_or(false);
    if on {
        ALLOW_UNIMPLEMENTED.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    on
}

/// 文字列 ID → カード ID。表に無いカードと、表にあっても効果が未実装のカード（`CardInfo.implemented` が false）は
/// エラーにする（未実装のカードを黙って「効果なし」で動かさない）。
pub fn implemented_card(s: &str) -> Result<CardId, String> {
    let id = card_by_id(s).ok_or_else(|| format!("unknown card {s}"))?;
    if !CARDS[id as usize].implemented && !ALLOW_UNIMPLEMENTED.load(std::sync::atomic::Ordering::Relaxed) {
        return Err(format!("card {s} is not implemented in the engine yet"));
    }
    Ok(id)
}

fn ids(v: &Value) -> Result<Vec<CardId>, String> {
    let mut out = Vec::new();
    if let Some(a) = v.as_array() {
        for x in a {
            let s = x.as_str().ok_or("card id must be a string")?;
            out.push(implemented_card(s)?);
        }
    }
    Ok(out)
}

/// 1 人の Ally のカード（場・手札・デッキ・墓地・アーセナルの合計）が MAX_ALLY を超えるとエラー
/// （全部が場に出ると Ally の配列が溢れるので、そういうデッキ・シナリオは受け付けない。PR #1 レビュー 重大3、v1.1 K3）。
/// 攻撃対象の行動番号（A_TARGET、区間 32）は 1+スロット ≤ MAX_ALLY なのでヒーロー（0）と重ならない。
pub fn check_ally_limit(c: &Config) -> Result<(), String> {
    for (k, s) in c.p.iter().enumerate() {
        let n = [&s.allies, &s.hand, &s.deck, &s.grave, &s.arsenal].iter().map(|z| z.iter().filter(|&&x| ci(x).sub == SUB_ALLY).count()).sum::<usize>();
        if n > MAX_ALLY {
            return Err(format!("p{}: {} Ally cards exceed MAX_ALLY ({})", k + 1, n, MAX_ALLY));
        }
    }
    Ok(())
}

impl Config {
    /// runner.php に渡すシナリオ（make_scenario.py の出力）から。
    pub fn from_scenario_json(s: &str) -> Result<Config, String> {
        let v: Value = serde_json::from_str(s).map_err(|e| e.to_string())?;
        let mut c = Config::default();
        for (k, key) in ["p1", "p2"].iter().enumerate() {
            let d = &v[*key];
            let hero = d["hero"].as_str().ok_or("hero")?;
            c.p[k].hero = implemented_card(hero)?;
            c.p[k].weapons = ids(&d["weapons"])?;
            c.p[k].equip = ids(&d["equip"])?;
            c.p[k].deck = ids(&d["deck"])?;
            c.p[k].hand = ids(&d["hand"])?;
            c.p[k].life = d["life"].as_i64().map(|x| x as i16);
            c.p[k].grave = ids(&d["grave"])?;
            c.p[k].arsenal = ids(&d["arsenal"])?;
            c.p[k].allies = ids(&d["allies"])?;
            if let Some(a) = d["banish"].as_array() {
                for x in a {
                    let s = x.as_str().ok_or("card id must be a string")?;
                    let (name, down) = match s.strip_suffix(":down") {
                        Some(n) => (n, true),
                        None => (s, false),
                    };
                    c.p[k].banish.push((implemented_card(name)?, down));
                }
            }
            // インベントリ（Levia, Redeemed など）はエンジンに無い。runner は "inventory" があればそれを使う（無ければ CC の Levia に
            // levia_redeemed を入れる）ので、空でないものは受け付けない（Blasmophet への変身の YESNO が出る。TODO.md）
            if d["inventory"].as_array().map(|a| !a.is_empty()).unwrap_or(false) {
                return Err("scenario 'inventory' is not supported by the engine yet".to_string());
            }
            // runner.php は読むがエンジンがまだ置けないゾーン。黙って無視すると両者が違う局面から始まるのでエラーにする
            c.p[k].auras = ids(&d["auras"])?; // v3
            for key in ["items"] {
                if d[key].as_array().map(|a| !a.is_empty()).unwrap_or(false) {
                    return Err(format!("scenario zone '{key}' is not supported by the engine yet"));
                }
            }
        }
        c.first = (v["first"].as_u64().unwrap_or(1) as u8).clamp(1, 2) - 1;
        c.turn = v["turn"].as_u64().unwrap_or(0) as u16;
        check_ally_limit(&c)?; // v1.1 K3
        Ok(c)
    }

    /// デッキ JSON（data/decks/*.json）を両者に使い、seed で切り混ぜる（Python の make_scenario とは乱数が違う）。
    pub fn from_deck_json(s: &str, seed: u64) -> Result<Config, String> {
        Config::from_deck_jsons(s, s, seed)
    }

    /// v2: 席ごとのデッキ JSON（p1 = s1、p2 = s2。Gravy 対 Levia）。同じデッキなら `from_deck_json` と同じ開始局面。
    pub fn from_deck_jsons(s1: &str, s2: &str, seed: u64) -> Result<Config, String> {
        let side = |s: &str| -> Result<(CardId, Vec<CardId>, Vec<CardId>, Vec<CardId>), String> {
            let v: Value = serde_json::from_str(s).map_err(|e| e.to_string())?;
            let hero = implemented_card(v["hero"].as_str().ok_or("hero")?)?;
            let weapons = ids(&v["weapons"])?;
            let equip = ids(&v["equip"])?;
            let mut cards = Vec::new();
            if let Some(m) = v["deck"].as_object() {
                for (name, n) in m {
                    let id = implemented_card(name)?;
                    for _ in 0..n.as_u64().unwrap_or(0) {
                        cards.push(id);
                    }
                }
            }
            Ok((hero, weapons, equip, cards))
        };
        let sides = [side(s1)?, side(s2)?];
        let mut rng = Rng::new(seed);
        let mut c = Config::default();
        for k in 0..2 {
            let (hero, ref weapons, ref equip, ref cards) = sides[k];
            let mut d = cards.clone();
            for i in (1..d.len()).rev() {
                let j = rng.below(i + 1);
                d.swap(i, j);
            }
            c.p[k] = SideConfig { hero, weapons: weapons.clone(), equip: equip.clone(), hand: d[..4].to_vec(), deck: d[4..].to_vec(), life: None, ..Default::default() };
        }
        c.first = (rng.next() & 1) as u8;
        check_ally_limit(&c)?; // v1.1 K3
        Ok(c)
    }
}

impl Game {
    /// 開始局面（Talishar の開始後と同じ: first の M、AP 1、ターン 0）。
    pub fn new(c: &Config, seed: u64) -> Game {
        let mut g = Game {
            p: [Player::default(); 2],
            phase: PH_M,
            turn2: 0,
            current: c.first,
            main: c.first,
            first: c.first,
            ap: 1,
            turn_no: c.turn,
            winner: 0,
            uid_ctr: 0,
            layers: [Layer::default(); MAX_LAYERS],
            n_layers: 0,
            layer_prio: [true, true],
            layer_resolved: false,
            dq: [Frame::default(); MAX_DQ],
            n_dq: 0,
            dq_active: false,
            dq_saved_phase: 0,
            dq_saved_turn2: 0,
            dqvar: [Lr::Empty; 2],
            vkm_may: false,
            opts: [Opt::default(); MAX_OPTS],
            n_opts: 0,
            prompt_card: 0,
            pend_card: 0,
            pend_from: 0,
            pend_idx: 0,
            pend_ability: AB_NONE,
            k2_ban_mode: 0xff, // v2 K2
            pend_target: 0,
            pend_target_uid: 0,
            pend_paid: 0,
            chain: [ChainCard::default(); MAX_CHAIN],
            n_chain: 0,
            past: [ChainCard::default(); MAX_PAST],
            n_past: 0,
            links: 0,
            attack_target_ally: 0,
            chain_target_set: false,
            cc_target_idx: 0,
            cc_go_again: false,
            cc_damage: 0,
            cc_pow: 0,
            cc_attack_from: 0,
            cc_hit_gold: 0,
            cc_ga: false,
            cc_hook: false,
            cc_hit_seq: 0,
            cc_hit_n: 0,
            cc_leyline: 0,
            cc_fearless: 0,
            cc_k3: 0,
            cc_k3_name: 0,
            eff: [Effect::default(); MAX_EFF],
            n_eff: 0,
            eff_cc: [Effect::default(); 4],
            n_eff_cc: 0,
            ab_idx: [AB_NONE, AB_NONE],
            pending_naa: [0, 0],
            ctx: 0,
            rng: Rng::new(seed),
            rig: Rig::default(),
            steps: 0,
            feat: c.p[0].feat() | c.p[1].feat(),
        };
        for k in 0..2 {
            let s = &c.p[k];
            let pl = &mut g.p[k];
            pl.life = s.life.unwrap_or(ci(s.hero).ally_health as i16);
            pl.chr[0] = Equip { card: s.hero, status: 2, def_counters: 0, uses: 1, on_chain: false, tapped: false, counters: 0 };
            // キャラクターの配列: [hero, 武器…, 装備…]（runner.php:48）。合わせて 6 まで
            for (i, &e) in s.weapons.iter().chain(s.equip.iter()).enumerate().take(5) {
                // v3: Fyendal's Spring Tunic は最初のターンの StartTurnAbilities（CharacterAbilities.php:45-51）でカウンター 1（先手だけ）
                let counters = (e == FYENDALS_SPRING_TUNIC && k as u8 == c.first) as u8;
                pl.chr[i + 1] = Equip { card: e, status: 2, def_counters: 0, uses: 1, on_chain: false, tapped: false, counters };
            }
            pl.n_chr = 1 + (s.weapons.len() + s.equip.len()).min(5) as u8;
            for &x in &s.hand {
                pl.hand.push(x);
            }
            for &x in &s.deck {
                pl.deck.push(x);
            }
        }
        // 局面を作る項目（runner.php の「Rig the zones」と同じ順: プレイヤーごとに 墓地 → アーセナル → Ally）。
        // runner は置いた後にクラス状態（今ターンの数）を元に戻し、層を空にする。効果（currentTurnEffects）は戻さない。
        for k in 0..2 {
            let s = &c.p[k];
            // v2: 追放 → 墓地の順（runner.php の Rig the zones）。置いた後に今ターンの数（class state）を戻す
            for &(x, down) in &s.banish {
                g.banish_card(x, k as u8, F_DECK, if down { BM_DOWN } else { BM_NONE }, k as u8, crate::cards::levia::modified_power(&g, x, k as u8));
            }
            crate::cards::levia::reset_turn(&mut g.p[k]);
            crate::cards::viserai::reset_turn(&mut g.p[k]);
            for &x in &s.grave {
                g.add_graveyard(x, k as u8, false);
            }
            g.p[k].allies_to_grave = 0;
            // v3: オーラ（runner は置いた後に層と今ターンの数を戻すので、ここでも誘発・数は起こさない）
            for &x in &s.auras {
                g.p[k].auras.push(x);
            }
            for &x in &s.arsenal {
                g.p[k].arsenal = x;
                g.p[k].arsenal_up = true;
            }
            for &x in &s.allies {
                let uid = g.new_uid();
                g.p[k].add_ally(Ally { card: x, status: 2, life: ci(x).ally_health, tapped: false, uid, power: 0 });
                // v3 担当 L: runner の PlayAlly は EntersArenaAbility を呼ぶ（Hunger は自分の uid の効果。IARCards.php:1499-1501）
                if x == BLASMOPHET_THE_INSATIABLE_HUNGER {
                    g.add_effect(crate::cards::levia_k2::E_HUNGER, k as u8, uid);
                }
            }
        }
        g.n_layers = 0;
        crate::cards::v11_k4::game_start(&mut g); // v1.1 K4: Crown of Dominion の開始時の Gold
        g
    }

    /// デッキを切り混ぜる（SHUFFLEDECK）。乱数は状態の中の Rng。
    pub fn shuffle_deck(&mut self, p: u8) {
        self.kn_shuffle(p);
        let d = &mut self.p[p as usize].deck;
        let n = d.len();
        for i in (1..n).rev() {
            let j = self.rng.below(i + 1);
            d.c.swap(i, j);
        }
        // 照合用（rig::rig_from）: Talishar の切り混ぜの結果の上のカードに合わせる。学習の対局では rig は空
        if self.rig.n_top > 0 && self.rig.top_player == p {
            let d = &mut self.p[p as usize].deck;
            for k in 0..(self.rig.n_top as usize).min(n) {
                if let Some(j) = (k..n).find(|&j| d.c[j] == self.rig.top[k]) {
                    d.c.swap(k, j);
                }
            }
            self.rig.n_top = 0;
        }
    }

    /// 切り混ぜの後のデッキ順を外から上書きする（Talishar の記録の再生・照合用）。枚数が違えば false。
    pub fn set_deck_order(&mut self, p: u8, order: &[CardId]) -> bool {
        let d = &mut self.p[p as usize].deck;
        if order.len() != d.len() {
            return false;
        }
        let mut a = d.as_slice().to_vec();
        let mut b = order.to_vec();
        a.sort_unstable();
        b.sort_unstable();
        if a != b {
            return false;
        }
        let old: [CardId; MAX_DECK] = { let mut t = [0 as CardId; MAX_DECK]; let n = d.len().min(MAX_DECK); t[..n].copy_from_slice(&d.c[..n]); t };
        d.c[..order.len()].copy_from_slice(order);
        // v3 C: 切り混ぜの直後に同じ手の中でデッキのカードを選ばせている（Become the Arknight: SHUFFLEDECK → MYDECK の選択）なら、
        // 選択肢（デッキの添字）を新しい並びに付け直す
        self.remap_deck_opts(p, &old);
        true
    }

    /// p がデッキのカードを選んでいる途中（選択肢が全部 MYDECK の添字）にデッキの並びが old から今の並びに変わったら、
    /// 選択肢を新しい並びに付け直す。選択肢はカードで決まる検索の結果なので、同じカードの位置を昇順に取り直す。
    fn remap_deck_opts(&mut self, p: u8, old: &[CardId; MAX_DECK]) {
        if !(self.current == p && self.n_opts > 0 && self.opts[..self.n_opts as usize].iter().all(|o| o.zone() == Z_MYDECK)) {
            return;
        }
        let mut want = [0u8; crate::cards_gen::N_CARDS + 1];
        for o in &self.opts[..self.n_opts as usize] {
            want[old[o.idx() as usize] as usize] += 1;
        }
        let d = &self.p[p as usize].deck;
        let mut k = 0;
        for i in 0..d.len() {
            let c = d.c[i] as usize;
            if want[c] > 0 && k < self.n_opts as usize {
                want[c] -= 1;
                self.opts[k] = Opt::new(Z_MYDECK, i as u16);
                k += 1;
            }
        }
    }

    /// 決定化（探索用）: viewer から見えないカードを、既知情報（know.rs）を保ったまま無作為に並べ直す。
    ///
    /// - 相手: 手札・裏向きのアーセナル・威圧で裏向きに追放された手札（v2）・デッキの「全員が知っている上と下」以外の位置のカードを
    ///   1 つの山にして配り直す。
    ///   「手札にあると知られている」カード（`kn.khand`）は手札（か裏向きのアーセナル）に、「デッキにあると知られている」カード
    ///   （`kn.kdeck`）はデッキに残す。全員が知っているデッキの上（`top_pub`）と下（`bot_pub`）は動かさない。
    ///   相手だけが知っている上（`top_own`）は viewer には分からないので並べ直し、相手の `ktop` を新しい並びに付け直す。
    /// - 自分: デッキの「自分が知っている上（max(top_own, top_pub)）と全員が知っている下」以外の並びだけを混ぜる。手札・アーセナルは動かさない。
    /// - 相手の解決ステップ待ちのアクション（`pending_naa`）が配り直しで手札から消えたら取り消す（viewer の観測には入っていない）。
    ///
    /// - ゲームの中の乱数（`rng`、Call to the Grave の後の切り混ぜ）も種から引き直す。
    ///
    /// 保つもの: カードの総数、viewer の方策の観測（obs.rs。テストと selfplay で 1 バイトも変わらないことを確かめる）、既知情報の不変量。
    /// 限界（推測を含む）: 相手が自分のデッキのカードを選んでいる途中（Chart の選択など、選択肢がデッキの添字を指す）の局面で呼ぶと、
    /// 選択肢と並べ直したデッキが食い違いうる（相手の判断点では呼ばない想定）。
    pub fn determinize(&mut self, viewer: u8, seed: u64) {
        let mut rng = Rng::new(seed);
        let v = (viewer & 1) as usize;
        let o = 1 - v;
        // ---- 相手 ----
        {
            let pl = &mut self.p[o];
            let k = pl.kn;
            let len = pl.deck.len();
            let lo = (k.top_pub as usize).min(len);
            let hi = (len - (k.bot_pub as usize).min(len)).max(lo);
            let nh = pl.hand.len();
            let ars = pl.arsenal != 0 && !pl.arsenal_up;
            let n_hs = nh + ars as usize; // 手札側の枠（既知の手札を置ける枠）
            let n_ds = hi - lo; // デッキ側の枠
            // v2 K3: 威圧で裏向きに追放された相手の手札（ban_int）も viewer には何か分からない（obs.rs も数だけ）ので、手札側の山に入れて
            // 配り直す（PR #22 レビュー 軽微6）。既知の手札（khand）は手札・アーセナルに残すので、威圧の枠には山の札だけを置く
            // （intimidate は kn_hand_private_left で既知を khid へ移している）
            const MAX_INT: usize = 32;
            let mut int_pos = [0u8; MAX_INT];
            let mut n_int = 0;
            let mut bits = pl.ban_int;
            while bits != 0 && n_int < MAX_INT {
                let i = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                if i < pl.banish.len() {
                    int_pos[n_int] = i as u8;
                    n_int += 1;
                }
            }
            debug_assert!(bits == 0, "determinize: 威圧の追放が {MAX_INT} 枚を超える");
            const NB: usize = MAX_HAND + 1 + MAX_INT + MAX_DECK;
            let mut pool = [0 as CardId; NB];
            let mut np = 0;
            for &c in pl.hand.as_slice() {
                pool[np] = c;
                np += 1;
            }
            if ars {
                pool[np] = pl.arsenal;
                np += 1;
            }
            for &i in &int_pos[..n_int] {
                pool[np] = pl.banish.c[i as usize];
                np += 1;
            }
            for j in lo..hi {
                pool[np] = pl.deck.c[j];
                np += 1;
            }
            // 既知のカードを山から取り分ける
            let mut rh = [0 as CardId; MAX_HAND + 1];
            let mut nrh = 0;
            let mut rd = [0 as CardId; MAX_DECK];
            let mut nrd = 0;
            for &c in k.khand.as_slice() {
                if nrh < n_hs {
                    if let Some(i) = pool[..np].iter().position(|&x| x == c) {
                        pool[i] = pool[np - 1];
                        np -= 1;
                        rh[nrh] = c;
                        nrh += 1;
                    }
                }
            }
            for &c in k.kdeck.as_slice() {
                if nrd < n_ds {
                    if let Some(i) = pool[..np].iter().position(|&x| x == c) {
                        pool[i] = pool[np - 1];
                        np -= 1;
                        rd[nrd] = c;
                        nrd += 1;
                    }
                }
            }
            shuffle(&mut pool[..np], &mut rng);
            // 手札側 = 取り分け + 山の先頭、デッキ側 = 取り分け + 山の残り
            let mut hs = [0 as CardId; MAX_HAND + 1];
            hs[..nrh].copy_from_slice(&rh[..nrh]);
            let take_h = n_hs - nrh;
            hs[nrh..n_hs].copy_from_slice(&pool[..take_h]);
            // 威圧の枠 = 山の続き
            for (j, &i) in int_pos[..n_int].iter().enumerate() {
                pl.banish.set(i as usize, pool[take_h + j]); // 威圧の枠は裏向きのまま
            }
            let take_h = take_h + n_int;
            let mut ds = [0 as CardId; MAX_DECK];
            ds[..nrd].copy_from_slice(&rd[..nrd]);
            ds[nrd..n_ds].copy_from_slice(&pool[take_h..np]);
            debug_assert_eq!(nrd + np - take_h, n_ds);
            shuffle(&mut hs[..n_hs], &mut rng);
            shuffle(&mut ds[..n_ds], &mut rng);
            pl.hand.c[..nh].copy_from_slice(&hs[..nh]);
            if ars {
                pl.arsenal = hs[nh];
            }
            pl.deck.c[lo..hi].copy_from_slice(&ds[..n_ds]);
            // 相手だけが知っている上は新しい並びのカードに付け直す
            let m = pl.kn.top_own as usize;
            pl.kn.ktop[..m].copy_from_slice(&pl.deck.c[..m]);
            let pn = self.pending_naa[o];
            if pn != 0 && self.p[o].hand.find(pn).is_none() {
                self.pending_naa[o] = 0;
            }
        }
        // ---- 自分のデッキの知らない部分 ----
        {
            let pl = &mut self.p[v];
            let len = pl.deck.len();
            let lo = pl.kn.top_owner().min(len);
            let hi = (len - (pl.kn.bot_pub as usize).min(len)).max(lo);
            let old: [CardId; MAX_DECK] = { let mut t = [0 as CardId; MAX_DECK]; let n = len.min(MAX_DECK); t[..n].copy_from_slice(&pl.deck.c[..n]); t };
            shuffle(&mut pl.deck.c[lo..hi], &mut rng);
            // Become the Arknight でデッキを検索している途中（選択肢はカードで決まる検索の結果の添字）なら、選択肢を新しい並びに
            // 付け直す（付け直さないと、本物の局面で合法な「このカードを選ぶ」手が決定化した世界で合法でなくなる）。
            // 位置そのものに意味がある選択肢（Jittery Bones・Blood in the Water の MYDECK-0 =「デッキの上」）は付け直さない
            // （付け直すと本当の上のカードを追いかけて、viewer の知らない情報が漏れる）
            if self.prompt_card == crate::cards_gen::BECOME_THE_ARKNIGHT_BLUE {
                self.remap_deck_opts(v as u8, &old);
            }
        }
        // ゲームの中の乱数（この後の切り混ぜに使う）も引き直す。本当の局の乱数のままだと、先読みの中の切り混ぜが本当の並べ替えと
        // 同じになり、切り混ぜの前に位置が分かっていた札の本当の行き先（= 本当に引く札）が漏れる。
        self.rng = Rng::new(rng.next());
    }
}

#[inline]
fn shuffle(x: &mut [CardId], rng: &mut Rng) {
    for i in (1..x.len()).rev() {
        let j = rng.below(i + 1);
        x.swap(i, j);
    }
}
