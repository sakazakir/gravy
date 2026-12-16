//! 合法手の列挙、行動の適用（ProcessInput に当たる）、自動パス（ProcessMacros に当たる）。
//! 根拠: CardDictionary.php IsPlayable（1735-1962）、AI/PlayerMacros.php ProcessMacros / HasPlayableCard、
//! Libraries/NetworkingLibraries.php ProcessInput（31-1420）。

use crate::cards;
use crate::cards_gen::*;
use crate::flow::*;
use crate::game::*;
use crate::types::*;

impl Game {
    /// 判断するプレイヤー（0/1）。
    #[inline]
    pub fn to_act(&self) -> u8 {
        self.current
    }

    /// 終局なら勝者（0/1）。引き分けは 2。
    pub fn winner(&self) -> Option<u8> {
        match self.winner {
            0 => None,
            1 => Some(0),
            2 => Some(1),
            _ => Some(2),
        }
    }

    pub fn is_over(&self) -> bool {
        self.winner != 0
    }

    /// 今の判断点の合法手。
    pub fn legal(&self, out: &mut ActionList) {
        out.clear();
        if self.winner != 0 {
            return;
        }
        let p = self.current;
        match self.phase {
            PH_M | PH_INSTANT | PH_A | PH_D | PH_B | PH_P => {
                self.gen_moves(p, self.phase, out, true);
                if self.phase != PH_P {
                    out.push(Action::PASS);
                }
            }
            PH_ARS => {
                let pl = p as usize;
                for &c in self.p[pl].hand.as_slice() {
                    out.push(Action::with_card(A_TO_ARS, c));
                }
                // ARS でも Ally の攻撃は出せる（TALISHAR_PROTOCOL.md §3.6、CardDictionary.php:1912-1923）
                for i in 0..self.p[pl].n_allies as usize {
                    if cards::ally_playable(self, p, i, PH_ARS, false, true) {
                        out.push(Action::new(A_ALLY, i as u8));
                    }
                }
                out.push(Action::PASS);
            }
            PH_PDECK => {
                let pl = p as usize;
                for &c in self.p[pl].pitch.as_slice() {
                    out.push(Action::with_card(A_PDECK, c));
                }
                // PDECK のパス（今の順でまとめて戻す）は数えない（TALISHAR_PROTOCOL.md §5.3）
            }
            PH_YESNO => {
                out.push(Action::new(A_YES, 0));
                out.push(Action::new(A_NO, 0));
            }
            PH_OK => out.push(Action::PASS),
            cards::viserai_k::PH_VK_SHOWDECK => out.push(Action::PASS), // v3 担当 K: MULTISHOWCARDSDECK
            PH_OPT => cards::v11_k2::legal_opt(self, out), // v1.1 K2
            cards::levia_k2::PH_K2_MULTI => cards::levia_k2::legal_multi(self, out), // v2 K2
            cards::viserai_g::PH_VG_MULTI => cards::viserai_g::legal_multi(self, out), // v3 担当 G
            cards::viserai_g::PH_VG_BOTTOM => self.gen_option_moves(out), // v3 担当 G: CHOOSEBOTTOM
            cards::viserai_h::PH_VH_MULTIDISC | cards::viserai_h::PH_VH_MULTIBAN => cards::viserai_h::legal_multi(self, out), // v3 担当 H
            cards::viserai_i::PH_I_MULTIBAN => cards::viserai_i::legal_multi(self, out), // v3 I: Spoiled Skull
            cards::viserai_j::PH_J_DYNPITCH => cards::viserai_j::legal_dyn(self, out), // v3 担当 J: DYNPITCH
            PH_CHOOSEMZ | PH_MAYCHOOSEMZ | PH_CHOOSEHAND | PH_MAYCHOOSEHAND | PH_CHOOSEDECK | PH_MAYCHOOSEDECK => {
                self.gen_option_moves(out);
                if self.phase == PH_MAYCHOOSEMZ || self.phase == PH_MAYCHOOSEHAND || self.phase == PH_MAYCHOOSEDECK {
                    out.push(Action::PASS);
                }
            }
            PH_BUTTON if cards::levia_k2::legal_modes(self, out) => {} // v2 K2: 追放からプレイする許可
            // v3: CHOOSEARCANE（Arcane Barrier の量。払える量だけが選択肢に入っている）
            cards::viserai::PH_CHOOSEARCANE => {
                for i in 0..self.n_opts as usize {
                    out.push(Action::new(A_BUTTON, self.opts[i].idx() as u8));
                }
            }
            cards::viserai::PH_CHOOSEHANDCANCEL => self.gen_option_moves(out), // v3: 支払いのピッチ
            PH_BUTTON => {
                for i in 0..self.n_opts as usize {
                    if cards::viserai_h::pi_unaffordable(self, self.opts[i].idx()) {
                        continue; // v3 担当 H: Permanent Interment の払えない量
                    }
                    if self.opts[i].idx() == BTN_ATTACK as u16 && !cards::button_attack_affordable(self) {
                        continue;
                    }
                    if self.opts[i].idx() == BTN_INSTANT as u16 && !(cards::v11_k3::button_instant_affordable(self) && cards::levia_k1::button_instant_affordable(self)) {
                        continue;
                    }
                    out.push(Action::new(A_BUTTON, self.opts[i].idx() as u8));
                }
            }
            cards::v11_k1::PH_CHOOSETRIG => {
                // v1.1 K1: CHOOSETRIGGERS（パスは Mine と同じなので数えない。TALISHAR_PROTOCOL.md §5.3）
                out.push(Action::new(A_BUTTON, cards::v11_k1::BTN_MINE));
                out.push(Action::new(A_BUTTON, cards::v11_k1::BTN_THEIRS));
            }
            PH_ORDERTRIG => {
                // 違う並びすべて（ORDERTRIGGERS のパスは既定の並びと同じなので数えない。TALISHAR_PROTOCOL.md §5.3）
                let n = self.n_opts as usize;
                let mut cards = [0 as CardId; 8];
                for (i, o) in self.opts[..n].iter().enumerate() {
                    cards[i] = o.idx() as CardId;
                }
                let mut k = 0;
                while k < 24 && order_permutation(&cards[..n], k).is_some() {
                    out.push(Action::new(A_ORDER, k as u8));
                    k += 1;
                }
                // 並びは 24 個（違う 4 種）まで。このプールで同時に積まれる誘発は 4 種以下の想定で、超えると合法手が黙って欠ける
                debug_assert!(order_permutation(&cards[..n], 24).is_none(), "ORDERTRIGGERS: 並びが 24 個を超える");
            }
            _ => {}
        }
    }

    fn gen_option_moves(&self, out: &mut ActionList) {
        if cards::v11_k3::is_ally_slot_prompt(self) {
            return cards::v11_k3::ally_slot_moves(self, out); // v1.1 K3: Moray の対象（Ally をスロットで区別）
        }
        let mut vs = VariantSet::default();
        for i in 0..self.n_opts as usize {
            let o = self.opts[i];
            if let Some(key) = self.opt_class_key(o) {
                // v2（PR #22 レビュー 重大3・4）: 追放のカード・今ターンの効果は、同じ名前でも状態の鍵が違えば別の手
                let c = self.opt_alt_card(o);
                let (v, new) = vs.add(c, key);
                if new {
                    if let Some(a) = variant_action(v, c, self.opt_base_action(o)) {
                        out.push(a);
                    }
                }
            } else if o.zone() == 8 {
                out.push(Action::new(A_TARGET, 0));
            } else if self.phase == PH_CHOOSEMZ && self.is_target_prompt() {
                out.push(Action::new(A_TARGET, 1 + o.idx() as u8));
            } else {
                out.push(Action::choose(o.zone(), self.opt_action_card(o)));
            }
        }
    }

    /// 状態で選び分ける選択肢（追放のカード・今ターンの効果）の鍵。それ以外は None（今までどおり名前で 1 手）。
    /// - 自分の追放（Gate の対象など MYBANISH）・相手の追放（Circlet の THEIRBANISH）: `levia_k2::banish_class`
    /// - 今ターンの効果（ダメージを防ぐ効果）: 効果 ID と、Fallen Herald なら残りの量（Talishar の NumUses。IARCards.php:6642-6652 の
    ///   FloatingPrevention は効果の添字ごとに残りを減らす）
    pub fn opt_class_key(&self, o: Opt) -> Option<u32> {
        match o.zone() {
            crate::cards::levia_k2::Z_MYBANISH => Some(crate::cards::levia_k2::banish_class(self, self.current, o.idx() as usize)),
            crate::cards::levia_k3::Z_K3 if self.prompt_card == CIRCLET_OF_ETERNAL_END => {
                Some(crate::cards::levia_k2::banish_class(self, 1 - self.current, o.idx() as usize))
            }
            Z_EFFECT => {
                let e = self.eff[o.idx() as usize];
                if cards::viserai_k::is_my_effect(e.id) {
                    return Some(cards::viserai_k::class_key(&e)); // v3 担当 K
                }
                let uses = if cards::levia_k1::is_prevention(e.id) { e.uid as u32 } else { 0 };
                Some(e.id as u32 | uses << 8)
            }
            _ => None,
        }
    }

    /// 状態で選び分ける選択肢の A_ALT のカード（効果は効果のカード）。
    #[inline]
    fn opt_alt_card(&self, o: Opt) -> CardId {
        if o.zone() == Z_EFFECT {
            crate::cards::effect_card(self.eff[o.idx() as usize].id)
        } else {
            self.opt_action_card(o)
        }
    }

    /// 状態で選び分ける選択肢の 1 組目の手（今までの行動）。
    #[inline]
    pub fn opt_base_action(&self, o: Opt) -> Action {
        if o.zone() == Z_EFFECT {
            Action::new(A_EFFECT, crate::effects::action_arg(self.eff[o.idx() as usize].id)) // v2 K1: 区間は 64（Fallen Herald 102 → 38）
        } else {
            Action::choose(o.zone(), self.opt_action_card(o))
        }
    }

    /// A_ALT（組の番号 v、カード）が指す選択肢（その組の最初の選択肢）。
    pub fn alt_opt(&self, v: u8, card: CardId) -> Option<Opt> {
        let mut vs = VariantSet::default();
        for o in &self.opts[..self.n_opts as usize] {
            let Some(key) = self.opt_class_key(*o) else { continue };
            let c = self.opt_alt_card(*o);
            let (k, new) = vs.add(c, key);
            if new && c == card && k == v {
                return Some(*o);
            }
        }
        None
    }

    /// 「デッキの上を破壊」の選択肢か（Jittery 系・Blood in the Water の MAYCHOOSEMULTIZONE の MYDECK-0）。Talishar の画面は
    /// この選択肢をカードの裏で出す（BuildPlayerInputPopup.php:690-693・1048-1050 の hideTopDeckCard）ので、選ぶ本人も
    /// 中身を知らない（Compass などで知っている場合は既知情報として観測に入る）。
    #[inline]
    pub fn is_hidden_deck_top(&self, o: Opt) -> bool {
        o.zone() == Z_MYDECK
            && self.phase == PH_MAYCHOOSEMZ
            && (cards::v11_k2::is_jittery(self.prompt_card) || self.prompt_card == BLOOD_IN_THE_WATER_RED)
    }

    /// 選択肢の行動番号（`Action::choose`）に入れるカード ID。裏向きで出る「デッキの上」は 0（カードによらない番号にして、
    /// マスクから自分のデッキの上が分からないようにする: PR #1 レビュー 軽微5）。それ以外は選択肢が指すカード。
    #[inline]
    pub fn opt_action_card(&self, o: Opt) -> CardId {
        if self.is_hidden_deck_top(o) {
            0
        } else {
            self.opt_card(o)
        }
    }

    fn is_target_prompt(&self) -> bool {
        self.n_opts > 0 && (self.opts[0].zone() == 8 || (self.n_dq > 0 && self.dq[0].op == OP_PROCESSTARGET))
    }

    /// 選択肢が指すカード。
    pub fn opt_card(&self, o: Opt) -> CardId {
        let me = self.current as usize;
        let th = 1 - me;
        let i = o.idx() as usize;
        match o.zone() {
            Z_MYHAND => self.p[me].hand.c[i],
            Z_MYDECK => self.p[me].deck.c[i],
            Z_MYGRAVE => self.p[me].grave.c[i],
            Z_THEIRGRAVE => self.p[th].grave.c[i],
            Z_MYITEMS => self.p[me].items.c[i],
            Z_THEIRITEMS => self.p[th].items.c[i],
            Z_MYALLY => self.p[me].allies[i].card,
            Z_THEIRALLY => self.p[th].allies[i].card,
            8 => self.p[th].hero(),
            Z_EFFECT => crate::cards::effect_card(self.eff[i].id),
            crate::cards::v11_k1::Z_THEIRARS => self.p[th].arsenal, // v1.1 K1
            crate::cards::v11_k2::Z_OPT => o.idx() as CardId, // v1.1 K2: OPT で見ているカード（ID そのもの）
            Z_MYARS => self.p[me].arsenal,
            crate::cards::levia_k2::Z_K2_MISC => o.idx() as CardId, // v2 K2: 番号そのもの
            crate::cards::levia_k2::Z_MYBANISH => self.p[me].banish.c[i], // v2 K2
            crate::cards::levia_k3::Z_K3 => crate::cards::levia_k3::opt_card(self, o), // v2 K3
            _ => 0,
        }
    }

    /// 優先権のある判断点（M/INSTANT/A/D/B/P）で、パス以外の手を out に足す。
    /// strict = true: 合法手（払えない手・解決ステップの近道を除く。TALISHAR_PROTOCOL.md §3.3・§5.2）。
    /// strict = false: Talishar の HasPlayableCard（IsPlayable だけ。資源を見ない。墓地は見ない）。自動パスの判定用で、
    /// 空かどうかだけが意味を持つ（1 つ見つかった後は途中で戻ることがある）。
    pub fn gen_moves(&self, p: u8, phase: u8, out: &mut ActionList, strict: bool) {
        let pl = p as usize;
        let me = &self.p[pl];
        match phase {
            PH_P => {
                // v2: 追加コストで手札を 1 枚捨てるカードの支払い中は、払い終えた後に手札が 1 枚残るピッチだけ
                // （残らない筋は Talishar が巻き戻す = 行き止まり。tools/talishar/legal.php LegalStateAlive）
                let keep = (strict && self.feat & FT_LEVIA != 0 && self.pend_from != F_EQUIP && self.pend_from != F_PLAY && cards::levia::requires_discard(self.pend_card)) as usize;
                for &c in me.hand.as_slice() {
                    let pv = ci(c).pitch;
                    if pv > 0 {
                        if keep > 0 {
                            let rest = me.need as i32 - me.res as i32 - pv as i32;
                            let ok = if rest <= 0 { me.hand.len() >= 2 } else { cards::affordable_keep(self, p, me.need - pv, c, keep) };
                            if !ok {
                                continue;
                            }
                        }
                        out.push(Action::with_card(A_HAND, c));
                    }
                }
            }
            PH_B => {
                // 対象が Ally の B は普通は自動パスされるが、自動処理の 10 回の上限（unsettled、TALISHAR_PROTOCOL.md §3.4）で
                // 止まったときは IsPlayable がブロックを出せるとする（対象を見ない）ので、ここでも対象は見ない。
                // v3 担当 F: Overpower（Machinations of Dominion）で攻撃・アクションのカードが 1 枚ブロックしていれば、もうアクションで防げない
                let op = self.feat & FT_VISERAI != 0 && cards::viserai_f::overpower_blocks(self);
                // v3 担当 L: Dominate（Nourishing Emptiness）で手札から 1 枚防御していれば、もう手札から防げない（CardDictionary.php:1680-1684）
                let dom = self.feat & cards::viserai_l::FT_VISERAI_L != 0 && cards::viserai_l::dominate_blocks(self);
                for &c in me.hand.as_slice() {
                    let info = ci(c);
                    if dom {
                        break;
                    }
                    if op && matches!(info.ty, TY_ACTION | TY_ATTACK) {
                        continue;
                    }
                    if info.block >= 0 && info.ty != TY_DR {
                        out.push(Action::with_card(A_HAND, c));
                    }
                }
                // v3 K3: Ambush（アーセナルから防御できる。CardDictionary.php:1849、GeneratedHasAmbush: このプールでは Overcrowded だけ）
                if me.arsenal != 0 && cards::viserai_k3::has_ambush(me.arsenal) && !(op && matches!(ci(me.arsenal).ty, TY_ACTION | TY_ATTACK)) {
                    out.push(Action::new(A_ARS_PLAY, 0));
                }
                for i in 0..me.n_chr as usize {
                    let e = me.chr[i];
                    if e.status != 0 && !e.on_chain && ci(e.card).block >= 0 && ci(e.card).ty == TY_EQUIP {
                        out.push(Action::new(A_EQUIP, i as u8));
                    }
                }
            }
            _ => {
                let instant_ok = matches!(phase, PH_M | PH_A | PH_D | PH_INSTANT);
                let main_ok = phase == PH_M && self.ap > 0 && p == self.main && !self.has_pending_attack_layer();
                // 解決ステップ: アクションカードと Gold は近道なので合法手に入れない（TALISHAR_PROTOCOL.md §3.3。装備の起動は数える）
                let shortcut = strict && self.is_resolution_step(); // legal.php LegalIsResolutionShortcut（P・B 以外）
                // 手札
                for &c in me.hand.as_slice() {
                    if cards::hand_playable(self, p, c, phase, main_ok, F_HAND, strict) && !(shortcut && cards::is_shortcut_action_g(self, c, F_HAND)) {
                        out.push(Action::with_card(A_HAND, c));
                    }
                }
                // アーセナル
                if me.arsenal != 0 && cards::hand_playable(self, p, me.arsenal, phase, main_ok, F_ARS, strict) && !(shortcut && cards::is_shortcut_action_g(self, me.arsenal, F_ARS)) {
                    out.push(Action::new(A_ARS_PLAY, 0));
                }
                // strict = false（has_playable）は空かどうかだけを見るので、1 つ見つかれば残りを数えない
                if !strict && !out.is_empty() {
                    return;
                }
                if self.feat & FT_LEVIA_K2 != 0 {
                    cards::levia_k2::banish_moves(self, p, phase, main_ok, strict, shortcut, out); // v2 K2: 追放領域
                }
                // 墓地（watery grave）
                if strict && self.has_effect(E_GRAVY, p) && me.chr[0].status != 0 {
                    for (gi, (g, down)) in me.grave.iter_down().enumerate() {
                        if down || !ci(g).watery_grave {
                            continue;
                        }
                        if cards::hand_playable(self, p, g, phase, main_ok, F_GY, strict) && !(shortcut && cards::is_shortcut_action(g, F_GY)) {
                            out.push(Action::with_card(A_GRAVE, g));
                        }
                        let _ = gi;
                    }
                }
                if instant_ok {
                    // ヒーロー・装備
                    for i in 0..me.n_chr as usize {
                        if cards::equip_playable(self, p, i, phase, main_ok, strict) {
                            out.push(Action::new(A_EQUIP, i as u8));
                        }
                    }
                    // アイテム
                    for &c in me.items.as_slice() {
                        // HasPlayableCard は ItemActiveStateTracked のアイテム（Goldkiss Rum）を
                        // ジェム状態が 0（既定、CardDictionary.php:3898）のとき見ない（AI/PlayerMacros.php:540-544）
                        if !strict && c == crate::cards_gen::GOLDKISS_RUM {
                            continue;
                        }
                        if cards::item_playable(self, p, c, phase, main_ok, strict) && !(shortcut && cards::is_shortcut_action(c, F_PLAY)) {
                            out.push(Action::with_card(A_ITEM, c));
                        }
                    }
                    if self.feat & FT_LEVIA_K2 != 0 {
                        cards::levia_k2::aura_moves(self, p, phase, strict, out); // v2 K2: オーラの起動（Gate to i'Arathael）
                    }
                    // Ally
                    for i in 0..me.n_allies as usize {
                        if cards::ally_playable(self, p, i, phase, main_ok, strict) {
                            out.push(Action::new(A_ALLY, i as u8));
                        }
                    }
                }
            }
        }
    }

    /// 層に攻撃が積まれている間はアクションをプレイできない（このエンジンでは M で層があるときは INSTANT になる）。
    fn has_pending_attack_layer(&self) -> bool {
        self.layers().iter().any(|l| l.kind != LK_RESOLUTION)
    }

    /// IsReactionPhase（CardLogic.php:4369）
    pub fn is_reaction_phase(&self) -> bool {
        matches!(self.phase, PH_A | PH_D) || matches!(self.dq_saved_phase, PH_A | PH_D)
    }

    pub fn has_playable(&self, p: u8, phase: u8) -> bool {
        // HasPlayableCard は戦闘連鎖の今のリンクのカードも IsPlayable("CC") で見る（AI/PlayerMacros.php:556-561）。
        // 防御リアクションは CanPlayAsInstant が場所を問わず真になるので、連鎖上の Blood in the Water でも
        // 防御側は「出せるカードがある」扱いになり、自動パスされない（合法手はパスだけ）。
        if p == self.def() && self.is_hero_attack_target() && cards::dr_window(self, phase) && !(self.feat & FT_VISERAI != 0 && cards::viserai_k3::dr_blocked(self)) {
            for c in &self.chain[..self.n_chain as usize] {
                // v3 K5: IsPlayable("CC") の IsPlayRestricted（Reckless Swing は手札 0 枚なら出せない: WTRCards.php:2227-2232）
                if c.card != 0 && crate::cards_gen::CARDS[c.card as usize].ty == TY_DR && !cards::viserai_k5::chain_dr_restricted(self, p, c.card) {
                    return true;
                }
            }
        }
        // v3 K3: 攻撃の反応（Pummel）も同じく CanPlayAsInstant が場所と制限を問わず真（CoreLogic.php:2150。反応フェイズで手番側）なので、
        // 防御に出た連鎖上の Pummel があると、Pummel の制限（IsPlayRestricted）を満たす攻撃なら攻撃側は自動パスされない
        // （記録 d b/g4105 #39 は攻撃のコスト 2 で止まる、a/g4012 #40 はコスト 1 で自動パス）
        if self.feat & FT_VISERAI != 0 && p == self.main && (phase == PH_A || (matches!(phase, PH_M | PH_D | PH_INSTANT) && self.is_reaction_phase())) {
            if cards::viserai_k3::chain_ar_playable(self) {
                return true;
            }
        }
        // 連鎖上の装備（ブロックに出た Compass / Dead Threads）も IsPlayable("CC", $i) で Instant の能力として数える
        // （AI/PlayerMacros.php:565-570。$i は今のリンクの何枚目か、攻撃が 0）。持ち主を問わない（自分の装備は
        // ジェム状態 = piece 9 が 0 なら飛ばすが、この 2 枚は 1 のまま）。制限は CheckTapped("MYCHAR-$i", $currentPlayer)
        // （CardDictionary.php:3163-3171,3183-3184）で、判断するプレイヤーのキャラクター配列の平らな添字 $i+14 を読む
        // （SEAShared.php:1238-1249）。Dead Threads はさらに判断するプレイヤーの NumAllyPutInGraveyard > 0。
        // seed 807・811（レビュー 重大1）で、添字 7 が char[1] の使用回数（Carrion Crown は 1）を読むことを Talishar で確認。
        if matches!(phase, PH_INSTANT | PH_M) {
            for (k, c) in self.chain[..self.n_chain as usize].iter().enumerate() {
                if c.from != F_EQUIP {
                    continue;
                }
                match c.card {
                    crate::cards_gen::COMPASS_OF_SUNKEN_DEPTHS if !self.char_flat_is_one(p, k + 14) => return true,
                    crate::cards_gen::DEAD_THREADS if !self.char_flat_is_one(p, k + 14) && self.p[p as usize].allies_to_grave > 0 => return true,
                    _ => {}
                }
            }
        }
        // v3: 連鎖の今のリンクの Cull も IsPlayable("CC") で見る（AI/PlayerMacros.php:565-570）。CanPlayAsInstant は $from に THEIR が
        // 無ければ（"CC"）どちらかが失ったライフで真になる（CoreLogic.php:2062-2064）ので、持ち主を問わず自動パスされない（記録 g1221 #9）
        if self.feat & FT_VISERAI != 0
            && matches!(phase, PH_INSTANT | PH_M | PH_A | PH_D)
            && (self.p[0].health_lost > 0 || self.p[1].health_lost > 0)
            && self.chain[..self.n_chain as usize].iter().any(|c| c.card == crate::cards_gen::CULL_RED)
        {
            return true;
        }
        // v3 担当 F: 連鎖の今のリンクの Spellbound Creepers（ブロックに出た）も IsPlayable("CC") で Instant の能力として数える。
        // 制限（CardDictionary.php:2672-2673）は判断するプレイヤーの CS_NumAttackCardsAttacked/Blocked だけ（持ち主・使用回数を問わない）
        if self.feat & FT_VISERAI != 0 && cards::viserai_f::chain_playable(self, p, phase) {
            return true;
        }
        if cards::v11_k4::chain_equip_playable(self, p, phase) {
            return true; // v1.1 K4: 連鎖上の Balance of Justice
        }
        let mut out = ActionList::default();
        self.gen_moves(p, phase, &mut out, false);
        !out.is_empty()
    }

    /// プレイヤー `p` のキャラクター配列を Talishar の平らな列（1 枚 16 piece、Constants.php:43-62）とみなしたとき、
    /// 添字 `f` の値が `== 1` か（CheckTapped("MYCHAR-…") が生の添字で読む値。SEAShared.php:1238-1249）。
    /// エンジンが持たない piece は Talishar で実際に見た値（runner で配列を出力: このプールでは counters 0、
    /// 使用回数 = Gravy・Dead Threads・Compass は 999・他は 1（Hook は起動しても 1、Crown・Boots は起動で壊れる）、
    /// 破壊予定 0、凍結 0、Is Active = Gravy・Dead Threads・Compass は 1・他は 2、subcards "-"、uid ";;n"、向き "UP"、
    /// marked 0、slot は文字列）を使う。カード ID・文字列の piece は `== 1` が偽（PHP 8 の比較）。
    pub fn char_flat_is_one(&self, p: u8, f: usize) -> bool {
        let pl = &self.p[p as usize];
        let (j, q) = (f / 16, f % 16);
        if j >= pl.n_chr as usize {
            return false; // isset が偽
        }
        let e = &pl.chr[j];
        let unlimited = matches!(e.card, crate::cards_gen::GRAVY_BONES_SHIPWRECKED_LOOTER | crate::cards_gen::DEAD_THREADS | crate::cards_gen::COMPASS_OF_SUNKEN_DEPTHS);
        match q {
            1 => e.status == 1,
            4 => e.def_counters == 1,
            5 => !unlimited, // 使用回数（CharacterNumUsesPerTurn、CardDictionary.php:3774-3794）
            6 => e.on_chain,
            9 => unlimited, // Is Active（CharacterDefaultActiveState、CardDictionary.php:3797-）
            14 => e.tapped,
            _ => false,
        }
    }

    /// IsHeroAttackTarget
    pub fn is_hero_attack_target(&self) -> bool {
        self.n_chain > 0 && self.attack_target_ally == 0
    }

    // ======================= 行動の適用 =======================
    /// 1 手進め、次の判断点か終局で止まる。
    pub fn step(&mut self, a: Action) {
        self.steps += 1;
        self.apply(a);
        self.macros();
        if self.winner != 0 && self.phase != PH_YESNO {
            self.phase = PH_OVER;
            self.current = 0;
        }
        // v2: 使わなかった無作為の上書きはこの手で捨てる（game.rs Rig）
        self.rig = Rig::default();
    }

    /// step の後、合法手が 1 つの間は自動で進める（学習・探索用の薄いラッパー）。
    pub fn step_auto(&mut self, a: Action) {
        self.step(a);
        let mut l = ActionList::default();
        loop {
            if self.winner != 0 {
                return;
            }
            self.legal(&mut l);
            if l.len() != 1 {
                return;
            }
            self.step(l.a[0]);
        }
    }

    /// 入力を 1 つ処理する（ProcessInput）。自動処理（macros）は回さない。step は apply + macros。
    /// 単体テストで「自動処理の 10 回の上限で止まった判断点（unsettled）」を作るのにも使う。
    pub fn apply(&mut self, a: Action) {
        self.vkm_may = false; // v4 担当 M: dqVars のキーはリクエストをまたがない（game.rs vkm_may）
        let p = self.current;
        let pl = p as usize;
        // カードを引数に持つ種類（A_HAND・A_ITEM・A_GRAVE・A_TO_ARS・A_PDECK）は carg（12 ビット）、それ以外は arg（8 ビット）
        let arg = a.arg() as u8;
        let carg = a.card();
        match a.kind() {
            A_PASS => self.pass_input(),
            A_HAND => {
                let Some(i) = self.p[pl].hand.find(carg) else { return };
                self.p[pl].hand.remove(i);
                if self.phase == PH_P {
                    self.kn_hand_public(p, carg);
                    self.pitch_card(carg);
                } else {
                    let pend = self.pending_naa[pl];
                    self.play_card(carg, F_HAND, i as u8);
                    // 解決ステップ中のアクションは手札に戻る（StorePendingNAA）。そのときは公開されていない
                    if !(self.pending_naa[pl] == carg && pend != carg) {
                        self.kn_hand_public(p, carg);
                    }
                }
            }
            A_EQUIP => {
                let i = arg as usize;
                let c = self.p[pl].chr[i].card;
                if self.phase == PH_B {
                    self.p[pl].chr[i].on_chain = true;
                }
                self.play_card(c, F_EQUIP, arg);
            }
            A_ITEM if cards::levia_k2::apply_aura(self, carg) => {} // v2 K2: オーラの起動
            A_ITEM => {
                let Some(i) = self.p[pl].items.find(carg) else { return };
                self.play_card(carg, F_PLAY, i as u8);
            }
            A_ALLY if cards::v11_k3::is_ally_slot_prompt(self) => self.continue_dq(Lr::Mz(Z_MYALLY, arg as u16)), // v1.1 K3
            A_ALLY => {
                let i = arg as usize;
                self.p[pl].allies[i].status = 1;
                let c = self.p[pl].allies[i].card;
                self.play_card(c, F_PLAY, arg);
            }
            A_GRAVE => {
                let Some(i) = self.p[pl].grave.find_up(carg) else { return };
                self.play_card(carg, F_GY, i as u8);
            }
            A_ARS_PLAY => {
                let c = self.p[pl].arsenal;
                self.p[pl].arsenal = 0;
                self.p[pl].arsenal_up = false;
                self.play_card(c, F_ARS, 0);
                // 解決ステップ中のアクションはアーセナルに戻る（公開されていない）
                if self.p[pl].arsenal != c {
                    self.kn_hand_public(p, c);
                }
            }
            A_TO_ARS => {
                let Some(i) = self.p[pl].hand.find(carg) else { return };
                self.p[pl].hand.remove(i);
                self.p[pl].arsenal = carg;
                self.p[pl].arsenal_up = false;
                self.pass_turn();
            }
            A_PDECK => {
                let Some(i) = self.p[pl].pitch.find(carg) else { return };
                self.pitch_deck(p, i);
                self.pass_turn();
            }
            A_YES => self.continue_dq(Lr::Yes),
            A_NO => self.continue_dq(Lr::No),
            A_CHOOSE => {
                let (zone, card) = (a.zone(), a.card());
                if cards::levia_k2::apply_choose(self, zone, 0, card) { return; } // v2 K2: 追放からのプレイ
                for i in 0..self.n_opts as usize {
                    let o = self.opts[i];
                    if o.zone() == zone && self.opt_action_card(o) == card {
                        self.continue_dq(Lr::Mz(o.zone(), o.idx()));
                        return;
                    }
                }
            }
            A_TARGET => {
                if arg == 0 {
                    self.continue_dq(Lr::Mz(8, 0));
                } else {
                    self.continue_dq(Lr::Mz(Z_THEIRALLY, (arg - 1) as u16));
                }
            }
            A_BUTTON => self.continue_dq(Lr::Num(arg as i16)),
            A_ORDER => self.continue_dq(Lr::Num(arg as i16)),
            A_OPT => self.continue_dq(Lr::Num(arg as i16)), // v1.1 K2
            A_ALT => {
                // v2（PR #22 レビュー 重大3・4）: 同じ名前で状態の違う 2 組目以降
                let (v, card) = (a.alt_v(), a.card());
                if cards::levia_k2::apply_choose(self, cards::levia_k2::Z_MYBANISH, v, card) { return; }
                if let Some(o) = self.alt_opt(v, card) {
                    self.continue_dq(Lr::Mz(o.zone(), o.idx()));
                }
            }
            A_EFFECT => {
                for i in 0..self.n_opts as usize {
                    let o = self.opts[i];
                    if o.zone() == Z_EFFECT && crate::effects::action_arg(self.eff[o.idx() as usize].id) == arg {
                        self.continue_dq(Lr::Mz(Z_EFFECT, o.idx()));
                        return;
                    }
                }
            }
            _ => {}
        }
    }

    // ======================= 自動パス =======================
    /// ProcessMacros（既定のプレイヤー設定）。Talishar が聞かずに進める所をここで進める。
    pub fn macros(&mut self) {
        let mut last_phase = self.phase;
        let mut i = 0;
        let mut changed = true;
        while i < 10 && changed {
            if self.winner != 0 {
                return;
            }
            if last_phase != self.phase {
                i = 0;
            }
            last_phase = self.phase;
            changed = false;
            match self.phase {
                PH_B => {
                    if !self.is_hero_attack_target() {
                        changed = true;
                        self.pass_input();
                    }
                }
                PH_ENDPHASE | PH_STARTTURN => {
                    changed = true;
                    self.pass_input();
                }
                PH_P => {
                    if let Some(c) = self.forced_pitch() {
                        let pl = self.current as usize;
                        self.p[pl].hand.remove(0);
                        self.kn_hand_public(pl as u8, c);
                        changed = true;
                        self.pitch_card(c);
                    }
                }
                PH_INSTANT | PH_M => {
                    if self.phase == PH_INSTANT || (self.phase == PH_M && (self.ap == 0 || self.current != self.main)) {
                        let cur = self.current;
                        if !self.has_playable(cur, self.phase) {
                            changed = true;
                            self.pass_input();
                        } else if self.n_layers > 0 && (self.phase == PH_INSTANT || self.layers[0].kind == LK_RESOLUTION) {
                            let first = self.layers[0].kind;
                            if first == LK_DEFENDSTEP || first == LK_ATTACKSTEP {
                                changed = true;
                                self.pass_input();
                            }
                        }
                    }
                }
                PH_CHOOSEMZ | PH_CHOOSEHAND => {
                    // 効果の元（$EffectContext）が Gravy Bones（ヒーロー、または同じ名前の今ターンの効果）で、選択肢が全部同じカードなら
                    // 先頭を自動で選ぶ（AI/PlayerMacros.php:351-380。$EffectContext は古い値が残る: trace g1030 #485）
                    let gravy_ctx = self.phase == PH_CHOOSEMZ
                        && (self.ctx == GRAVY_BONES_SHIPWRECKED_LOOTER as u16 || self.ctx == CTX_EFFECT | E_GRAVY as u16 || self.ctx == DEADWOOD_DIRGE_RED as u16)
                        && self.n_opts > 1
                        && {
                            let c0 = self.opt_card(self.opts[0]);
                            self.opts[1..self.n_opts as usize].iter().all(|&o| self.opt_card(o) == c0)
                        };
                    if self.n_opts == 1 || gravy_ctx {
                        changed = true;
                        let o = self.opts[0];
                        self.continue_dq(Lr::Mz(o.zone(), o.idx()));
                    } else if self.n_opts > 1 && self.interchangeable() {
                        changed = true;
                        let o = self.opts[0];
                        self.continue_dq(Lr::Mz(o.zone(), o.idx()));
                    }
                }
                cards::viserai::PH_CHOOSEARCANE | cards::viserai::PH_CHOOSEHANDCANCEL => {
                    // AutopassPhaseWithOneOption（AI/PlayerMacros.php:489-505）: CHOOSEARCANE・CHOOSEHAND* は選択肢 1 つなら自動
                    if self.n_opts == 1 {
                        changed = true;
                        let o = self.opts[0];
                        let r = if self.phase == cards::viserai::PH_CHOOSEARCANE { Lr::Num(o.idx() as i16) } else { Lr::Mz(o.zone(), o.idx()) };
                        self.continue_dq(r);
                    }
                }
                PH_BUTTON => {
                    if self.n_opts == 1 {
                        changed = true;
                        let b = self.opts[0].idx();
                        self.continue_dq(Lr::Num(b as i16));
                    }
                }
                _ => {}
            }
            // 解決ステップ中に出そうとしたアクション（StorePendingNAA）をチェインが閉じた後に出す
            if self.winner == 0 && self.phase == PH_M && self.current == self.main && self.ap > 0 && !self.is_resolution_step() {
                let m = self.main as usize;
                let c = self.pending_naa[m];
                if c != 0 {
                    self.pending_naa[m] = 0;
                    if let Some(hi) = self.p[m].hand.find(c) {
                        if cards::hand_playable(self, self.main, c, PH_M, true, F_HAND, true) {
                            self.p[m].hand.remove(hi);
                            self.play_card(c, F_HAND, hi as u8);
                            if self.pending_naa[m] != c {
                                self.kn_hand_public(m as u8, c);
                            }
                            changed = true;
                        }
                    }
                }
            }
            i += 1;
        }
    }

    /// InterchangeableChoices: 同じゾーンで同じ状態のカードだけなら選ぶ意味がない。
    fn interchangeable(&self) -> bool {
        if let Some(r) = cards::levia_k2::interchangeable(self) { return r; } // v2 K2: Unique の規則・Gate の対象
        let z = self.opts[0].zone();
        if !matches!(z, Z_MYHAND | Z_MYGRAVE | Z_MYITEMS | Z_MYALLY) {
            return false;
        }
        let first = self.opts[0];
        for k in 1..self.n_opts as usize {
            let o = self.opts[k];
            if o.zone() != z {
                return false;
            }
            if z == Z_MYALLY {
                let me = &self.p[self.current as usize];
                let a = me.allies[first.idx() as usize];
                let b = me.allies[o.idx() as usize];
                if a.card != b.card || a.life != b.life || a.status != b.status || a.tapped != b.tapped || a.power != b.power {
                    return false;
                }
            } else if self.opt_card(o) != self.opt_card(first) {
                return false;
            } else if z == Z_MYGRAVE {
                let me = &self.p[self.current as usize];
                if me.grave.c[o.idx() as usize] != me.grave.c[first.idx() as usize] || me.grave.is_down(o.idx() as usize) != me.grave.is_down(first.idx() as usize) {
                    return false;
                }
            }
        }
        true
    }

    /// ForcedPitchIndex: 手札を全部ピッチしないと払えないなら先頭から自動でピッチする。
    fn forced_pitch(&self) -> Option<CardId> {
        let me = &self.p[self.current as usize];
        if me.hand.is_empty() {
            return None;
        }
        let mut total = 0i32;
        let mut minp = i32::MAX;
        for &c in me.hand.as_slice() {
            let pv = ci(c).pitch as i32;
            if pv <= 0 {
                return None;
            }
            total += pv;
            minp = minp.min(pv);
        }
        let avail = me.res as i32;
        let req = me.need as i32;
        if avail + total < req {
            return None;
        }
        if avail + total - minp >= req {
            return None;
        }
        Some(me.hand.c[0])
    }

    /// 終局までの手数の上限などに使う、ゾーンのカード総数（不変量の確認用）。
    pub fn card_count(&self, p: usize) -> usize {
        let me = &self.p[p];
        let grave = me.grave.as_slice().iter().filter(|&&c| !matches!(ci(c).ty, TY_EQUIP | TY_HERO | TY_TOKEN | TY_WEAPON)).count();
        let banish = me.banish.as_slice().iter().filter(|&&c| !matches!(ci(c).ty, TY_EQUIP | TY_HERO | TY_TOKEN | TY_WEAPON)).count();
        let mut n = me.hand.len() + me.deck.len() + grave + me.pitch.len() + banish + (me.arsenal != 0) as usize;
        n += me.allies().iter().filter(|a| ci(a.card).ty != TY_TOKEN).count(); // v2 K1: トークンの Ally（Blasmophet）は数えない
        n += me.auras.as_slice().iter().filter(|&&c| ci(c).ty != TY_TOKEN).count();
        // チェインの上
        for i in 0..self.n_chain as usize {
            let c = self.chain[i];
            if c.player as usize == p && c.from != F_EQUIP && c.from != F_PLAY {
                n += 1;
            }
        }
        for i in 0..self.n_past as usize {
            let c = self.past[i];
            if c.player as usize == p && c.from != F_EQUIP && c.from != F_PLAY && c.still_on_chain {
                n += 1;
            }
        }
        for l in self.layers() {
            if l.kind == LK_CARD && l.player as usize == p && (l.from == F_HAND || l.from == F_GY || l.from == F_ARS || l.from == F_BANISH) {
                // 墓地からプレイした層はまだ墓地に残っている（支払い後に取り除く）
                n += 1;
            }
        }
        // 支払い中（層を作らないブロックは除く）
        (n as isize - me.card_adj as isize).max(0) as usize
    }
}

#[allow(dead_code)]
fn _unused() {
    let _ = GOLD;
}
