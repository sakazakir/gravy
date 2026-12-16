//! 対局の流れ: 決定キュー（継続スタック）、層と優先権、カードのプレイと支払い、コンバット、ターンの終わり。
//! Talishar の関数をほぼそのままの構造で書き写した（名前は Talishar の関数名をコメントに残す）。
//! 根拠: Libraries/NetworkingLibraries.php（PlayCard 2662-3170、PassInput 1683、Pass 1809、ResolveChainLink 1899、
//! ResolveCombatDamage 1974、FinalizeChainLink 2126、BeginTurnPass 2328、EndStep 2340、FinishTurnPass 2419、PassTurn 2441、
//! FinalizeTurn 2488、PlayCardEffect 4761）、CardLogic.php（AddDecisionQueue 372、ProcessDecisionQueue 419、
//! ContinueDecisionQueue 511、FinalizeAction 4332）、AI/PlayerMacros.php（ProcessMacros）。

use crate::cards;
use crate::cards_gen::*;
use crate::game::*;
use crate::types::*;

// ---- 決定キューの操作（Frame.op）----
// ゲームの段階（IsGamePhase）
pub const OP_RESUMEPAYING: u8 = 1;
pub const OP_RESUMEPLAY: u8 = 2;
pub const OP_RESOLVECHAINLINK: u8 = 3;
pub const OP_RESOLVECOMBATDAMAGE: u8 = 4;
pub const OP_PASSTURN: u8 = 5;
// プロンプト
pub const OP_INSTANT: u8 = 10;
// 汎用の静的操作
pub const OP_GETTARGET: u8 = 20; // GETTARGETOFATTACK
pub const OP_CHOOSETARGET: u8 = 21; // CHOOSEMULTIZONE（攻撃対象）
pub const OP_PROCESSTARGET: u8 = 22; // PROCESSATTACKTARGET
pub const OP_ABILITYCHOICE: u8 = 23; // BUTTONINPUT（Instant/Attack）
pub const OP_SETABILITY: u8 = 24; // SETABILITYTYPE
pub const OP_DEALDAMAGE: u8 = 25; // DEALDAMAGE（ヒーローへの戦闘ダメージ）
pub const OP_TRIGGERORDER: u8 = 26; // TRIGGERORDERING（誘発を層に積む）
pub const OP_ORDERTRIGGERS: u8 = 27; // ORDERTRIGGERS プロンプト
pub const OP_CHECKALLYDEATH: u8 = 28;
pub const OP_GOAGAIN: u8 = 29; // Await ResolveGoAgain（p = game::dq_enc_dest: カード | from<<12 | Instant<<15）
pub const OP_GOESWHERE: u8 = 30; // Await ResolveGoesWhere（同上）
pub const OP_DMGPREV_OPTS: u8 = 31; // FINDINDICES DAMAGEPREVENTION → CHOOSEMULTIZONE（p = 残りのダメージ）
pub const OP_DMGPREV_DO: u8 = 32; // PROCESSDAMAGEPREVENTION（p = 残りのダメージ）
pub const OP_FINALIZEDAMAGE: u8 = 33; // FINALIZEDAMAGE（ダメージは dqvar[1]）
pub const OP_ORDER_PLAYER: u8 = 34; // TRIGGERORDERING の 1 人分（ORDERTRIGGERS か ADDPRELAYERTOSTACK FIRST）
pub const OP_NOOP: u8 = 36; // 何もしない（TRIGGERTRIGGERS など: 答える人だけ変わる）
pub const OP_APPLYORDER: u8 = 35; // REORDER の入力 → ApplyTriggerOrder（last = Num(順列の番号)）
// カード固有の操作は 100 以上（cards::exec_op）

pub enum Ret {
    Static(Lr),
    Prompt,
}

#[inline]
fn is_game_phase(op: u8) -> bool {
    (OP_RESUMEPAYING..=OP_PASSTURN).contains(&op)
}

impl Game {
    // ======================= 決定キュー =======================
    /// AddDecisionQueue: 末尾がゲームの段階なら、その前に入れる。
    pub fn add_dq(&mut self, op: u8, player: u8, p: u16, sub: bool) {
        let n = self.n_dq as usize;
        if n >= MAX_DQ {
            debug_assert!(false, "dq overflow");
            return;
        }
        let f = Frame { op, player, p, sub };
        if n > 0 && is_game_phase(self.dq[n - 1].op) {
            self.dq[n] = self.dq[n - 1];
            self.dq[n - 1] = f;
        } else {
            self.dq[n] = f;
        }
        self.n_dq += 1;
    }
    /// PrependDecisionQueue
    pub fn prepend_dq(&mut self, op: u8, player: u8, p: u16, sub: bool) {
        let n = self.n_dq as usize;
        if n >= MAX_DQ {
            debug_assert!(false, "dq overflow");
            return;
        }
        self.dq.copy_within(0..n, 1);
        self.dq[0] = Frame { op, player, p, sub };
        self.n_dq += 1;
    }
    fn pop_dq(&mut self) -> Frame {
        let f = self.dq[0];
        let n = self.n_dq as usize;
        self.dq.copy_within(1..n, 0);
        self.n_dq -= 1;
        f
    }

    /// ProcessDecisionQueue
    pub fn process_dq(&mut self) {
        if !self.dq_active {
            self.dq_active = true;
            self.dq_saved_phase = self.phase;
            self.dq_saved_turn2 = self.turn2;
        }
        self.continue_dq(Lr::Empty);
    }

    /// CloseDecisionQueue
    pub fn close_dq(&mut self) {
        self.dq_active = false;
        self.phase = self.dq_saved_phase;
        self.turn2 = self.dq_saved_turn2;
        self.n_dq = 0;
        self.n_opts = 0;
        if (self.phase == PH_D || self.phase == PH_A) && self.n_chain == 0 {
            self.current = self.main;
            self.phase = PH_M;
        }
    }

    fn check_winner(&mut self) -> bool {
        if self.winner != 0 {
            return true;
        }
        let a = self.p[0].life <= 0;
        let b = self.p[1].life <= 0;
        if a || b {
            // PlayerWon: 両方 0 以下は引き分け（このエンジンでは 3 で表す）
            self.winner = if a && b { 3 } else if a { 2 } else { 1 };
            self.phase = PH_OVER;
            return true;
        }
        false
    }

    /// ShouldHoldPriorityNow（既定の設定: HoldPrioritySetting 0）
    fn should_hold_now(&self, p: u8) -> bool {
        if !self.layer_prio[p as usize] {
            return false;
        }
        let bottom = self.layers[self.n_layers as usize - 1].kind;
        // 一番下が ENDPHASE・STARTTURN・CLOSESTEP なら優先権を持たない（CardLogic.php:468-470）
        if bottom == LK_ENDPHASE || bottom == LK_STARTTURN || bottom == LK_CLOSESTEP {
            return false;
        }
        true
    }

    fn count_played_layers(&self) -> usize {
        // Stack::CountPlayedLayers（Classes/Stack.php:111-119）: 優先権のステップ（isPriorityStep、Search.php:324-336）と
        // TRIGGER 以外を数える。ABILITY・CLOSESTEP・PRETRIGGER も数える（trace g1066 #127）。
        self.layers().iter().filter(|l| matches!(l.kind, LK_CARD | LK_PRETRIGGER | LK_ABILITY | LK_CLOSESTEP)).count()
    }

    /// ContinueDecisionQueue
    pub fn continue_dq(&mut self, last: Lr) {
        let mut last = last;
        loop {
            if self.winner != 0 {
                return;
            }
            let n = self.n_dq as usize;
            if n == 0 || is_game_phase(self.dq[0].op) {
                if self.check_winner() {
                    return;
                }
                if n == 0 && self.layers().iter().any(|l| l.kind == LK_PRETRIGGER) {
                    self.add_triggers_to_stack();
                    self.process_dq();
                    return;
                }
                if n == 0 && self.n_layers > 0 {
                    let prio = if self.layer_resolved {
                        self.layer_resolved = false;
                        self.main
                    } else if self.count_played_layers() > 0 {
                        self.current
                    } else {
                        self.main
                    };
                    let mut held = false;
                    for p in [prio, 1 - prio] {
                        if self.should_hold_now(p) {
                            self.add_dq(OP_INSTANT, p, 0, false);
                            held = true;
                            self.layer_prio[p as usize] = false;
                        }
                    }
                    if held {
                        last = Lr::Empty;
                        continue;
                    }
                    self.close_dq();
                    let l = self.pop_layer();
                    if self.current != l.player {
                        self.current = l.player;
                    }
                    self.layer_prio = [true, true];
                    self.resolve_layer(l);
                    if self.n_layers == 1 && self.layers[0].kind == LK_RESOLUTION {
                        self.layer_prio[self.main as usize] = true;
                    }
                    return;
                }
                if n > 0 {
                    let f = self.dq[0];
                    match f.op {
                        OP_RESUMEPLAY => {
                            if self.current != f.player {
                                self.current = f.player;
                            }
                            self.close_dq();
                            if self.phase == PH_B && self.n_layers == 0 {
                                // ブロック: 層を作らずに解決
                                let l = Layer {
                                    kind: LK_CARD,
                                    player: self.current,
                                    card: self.pend_card,
                                    from: self.pend_from,
                                    idx: self.pend_idx,
                                    ..Default::default()
                                };
                                self.play_card_effect(l);
                            } else {
                                self.process_dq();
                            }
                            return;
                        }
                        OP_RESUMEPAYING => {
                            let player = f.player;
                            self.close_dq();
                            if self.current != player {
                                self.current = player;
                            }
                            self.play_card_second();
                            return;
                        }
                        OP_RESOLVECHAINLINK => {
                            self.close_dq();
                            self.resolve_chain_link();
                            return;
                        }
                        OP_RESOLVECOMBATDAMAGE => {
                            let dmg = if f.p == 0xffff { self.dqvar_damage() } else { f.p as i16 };
                            let to_ally = f.sub;
                            self.close_dq();
                            if self.winner == 0 {
                                self.resolve_combat_damage(dmg, to_ally);
                            }
                            return;
                        }
                        OP_PASSTURN => {
                            self.close_dq();
                            self.pass_turn();
                            return;
                        }
                        _ => {}
                    }
                }
                self.close_dq();
                self.finalize_action();
                return;
            }
            let mut f = self.pop_dq();
            if f.op == OP_INSTANT && self.n_layers > 0 && self.layers[0].kind == LK_RESOLUTION && f.player == self.main {
                // 解決ステップ中の攻撃側の優先権は M として聞く
                f.op = OP_INSTANT;
                self.current = f.player;
                self.phase = PH_M;
                self.n_opts = 0;
                return;
            }
            self.current = f.player;
            let ret = if f.sub && last == Lr::Pass { Ret::Static(Lr::Pass) } else { self.exec_op(f, last) };
            match ret {
                Ret::Static(r) => {
                    last = r;
                }
                Ret::Prompt => return,
            }
        }
    }

    fn dqvar_damage(&self) -> i16 {
        match self.dqvar[1] {
            Lr::Num(x) => x,
            _ => 0,
        }
    }

    /// DecisionQueueStaticEffect の汎用部分。
    fn exec_op(&mut self, f: Frame, last: Lr) -> Ret {
        match f.op {
            OP_INSTANT => {
                self.phase = PH_INSTANT;
                self.n_opts = 0;
                Ret::Prompt
            }
            OP_GETTARGET => {
                self.get_target_of_attack(f.player);
                Ret::Static(last)
            }
            OP_CHOOSETARGET => {
                // 選択肢は opts に入っている（get_target_of_attack が作る）
                self.phase = PH_CHOOSEMZ;
                if self.n_opts == 1 {
                    // AutopassPhaseWithOneOption は ProcessMacros が行う
                }
                Ret::Prompt
            }
            OP_PROCESSTARGET => {
                // last = 選んだ対象
                match last {
                    Lr::Mz(Z_THEIRALLY, i) => {
                        let d = (1 - f.player) as usize;
                        self.pend_target = 1;
                        self.pend_target_uid = self.p[d].allies[i as usize].uid;
                    }
                    _ => {
                        self.pend_target = 0;
                        self.pend_target_uid = 0;
                    }
                }
                // 支払い中のカードの層に対象を書き込む（後から別のカードを使っても対象が混ざらない）
                self.write_pending_layer_target(f.player);
                Ret::Static(last)
            }
            OP_ABILITYCHOICE => {
                // f.p: bit0 = Instant/Ability、bit1 = Attack
                self.n_opts = 0;
                for (b, bit) in [(BTN_INSTANT, 1u16), (BTN_ATTACK, 2u16)] {
                    if f.p & bit != 0 {
                        self.opts[self.n_opts as usize] = Opt::new(0, b as u16);
                        self.n_opts += 1;
                    }
                }
                self.phase = PH_BUTTON;
                Ret::Prompt
            }
            OP_SETABILITY => {
                if let Lr::Num(b) = last {
                    self.pend_ability = b as u8;
                    self.ab_idx[f.player as usize] = b as u8; // SETABILITY（GameLogic.php:2706）
                    if self.n_layers > 0 {
                        // 層の能力の種類を更新
                        for l in self.layers[..self.n_layers as usize].iter_mut() {
                            if l.kind == LK_CARD && l.card == self.pend_card && l.from == self.pend_from && (l.from != F_PLAY || l.idx == self.pend_idx) {
                                l.ability = b as u8;
                                break;
                            }
                        }
                    }
                }
                Ret::Static(last)
            }
            OP_DEALDAMAGE => {
                // DEALDAMAGE → DealDamageAsync（CoreLogic.php:735-790）: FINALIZEDAMAGE を前に積み、ダメージが残っていれば
                // その前に「防ぐ効果の選択」（AddDamagePreventionSelection、:807-813）を積む。f.p = ダメージ
                let dmg = f.p as i16;
                // v4 担当 M: CheckShadowResist（GameLogic.php:1679-1681、IARShared.php:204-211）が dqVars["may"] を立てる
                // （このプールに Shadow Resist の対象は無く、選択は出ない）。読むのは Runeblood Barrier だけ（viserai_j.rs OP_J_RC_OPTS）
                if self.feat & FT_VISERAI != 0 && dmg > 0 && ci(self.p[1 - f.player as usize].hero()).talent == TL_SHADOW {
                    self.vkm_may = true;
                }
                self.dqvar[1] = Lr::Num(dmg);
                self.prepend_dq(OP_FINALIZEDAMAGE, f.player, 0, false);
                if dmg > 0 {
                    self.add_damage_prevention_selection(f.player, dmg);
                }
                Ret::Static(last)
            }
            OP_DMGPREV_OPTS => self.dmgprev_opts(f),
            OP_DMGPREV_DO => self.dmgprev_do(f, last),
            OP_FINALIZEDAMAGE => {
                self.p[f.player as usize].vkj_barrier_used = 0; // v3 担当 J: ResetAuraStatus（GameLogic.php:2478）
                let dmg = self.dqvar_damage();
                if dmg > 0 {
                    self.lose_life(f.player, dmg);
                    // v3 担当 B: CS_DamageDealtToOpponent（CoreLogic.php:853）。このプールのダメージは相手から（戦闘・秘術）だけとみなす（推測）
                    let o = 1 - f.player as usize;
                    self.p[o].vk1.dealt_opp = self.p[o].vk1.dealt_opp.saturating_add(dmg.clamp(0, 255) as u8);
                }
                // v3 担当 K: Shelter の「このダメージで使った」を戻す（CoreLogic.php:885-898。ダメージ 0 でも通る）
                if self.feat & FT_VISERAI != 0 {
                    cards::viserai_k::finalize_damage(self, f.player);
                }
                Ret::Static(Lr::Num(dmg))
            }
            OP_GOAGAIN | OP_GOESWHERE => {
                let l = Layer {
                    kind: LK_CARD,
                    player: f.player,
                    card: dq_card(f.p),
                    from: dq_from(f.p),
                    ability: if dq_instant(f.p) { BTN_INSTANT } else { AB_NONE },
                    ..Default::default()
                };
                if f.op == OP_GOAGAIN {
                    cards::resolve_go_again(self, l);
                } else {
                    cards::resolve_card_destination(self, l);
                }
                // final の Await は ELSE で直前の結果を反転する（AwaitEffects.php:24-28）
                Ret::Static(if last == Lr::Pass { Lr::Num(0) } else { Lr::Pass })
            }
            OP_NOOP => Ret::Static(last),
            OP_CHECKALLYDEATH => {
                self.check_ally_death();
                Ret::Static(last)
            }
            OP_TRIGGERORDER => {
                self.trigger_ordering(last);
                Ret::Static(last)
            }
            OP_ORDERTRIGGERS => {
                self.phase = PH_ORDERTRIG;
                Ret::Prompt
            }
            OP_ORDER_PLAYER => self.order_player(f, last),
            OP_APPLYORDER => {
                let mut seq = [0 as CardId; 8];
                let n = self.n_opts as usize;
                for (i, o) in self.opts[..n].iter().enumerate() {
                    seq[i] = o.idx() as CardId;
                }
                if let Lr::Num(k) = last {
                    if let Some(perm) = order_permutation(&seq[..n], k as usize) {
                        seq[..n].copy_from_slice(&perm[..n]);
                    }
                }
                self.apply_trigger_order(f.player, &seq[..n]);
                self.n_opts = 0;
                Ret::Static(last)
            }
            _ => cards::exec_op(self, f, last),
        }
    }

    // ======================= 誘発 =======================
    /// AddTriggersToStack（CardLogic.php:488-507）
    fn add_triggers_to_stack(&mut self) {
        let mut mainn = 0;
        let mut defn = 0;
        for l in self.layers() {
            if l.kind == LK_PRETRIGGER {
                if l.player == self.main {
                    mainn += 1
                } else {
                    defn += 1
                }
            }
        }
        // 両者に誘発があると CHOOSETRIGGERS（Mine/Theirs）で手番に聞く。v1 の trace では出ていないので未実装（TODO.md）。
        // 推測: 既定の "Theirs"（手番の誘発を先に積む = 後で解決）として扱う。
        // v1.1 K1: 両者に誘発があれば CHOOSETRIGGERS（CardLogic.php:488-507。sub つき）
        if mainn > 0 && defn > 0 {
            self.add_dq(cards::v11_k1::OP_K1_CHOOSETRIG, self.main, 0, true);
            self.add_dq(OP_TRIGGERORDER, self.main, 1, true);
            return;
        }
        self.add_dq(OP_TRIGGERORDER, self.main, 1, false);
    }

    /// TRIGGERORDERING（GameLogic.php:3555-3608）: 先に積む人（"Theirs" なら手番）→ もう 1 人の順に、
    /// ORDERTRIGGERS で順を聞くか、PRETRIGGER を TRIGGER にして層の一番上へ移す。
    fn trigger_ordering(&mut self, _last: Lr) {
        // v1.1 K1: CHOOSETRIGGERS の "Mine" なら防御側から積む（= 手番の誘発が先に解決。GameLogic.php:3556）
        let first = if _last == Lr::Num(cards::v11_k1::BTN_MINE as i16) { self.def() } else { self.main };
        // 最後の TRIGGERTRIGGERS（このプールでは何もしない）の答える人は手番。誘発を積んだ後の優先権はここから
        self.prepend_dq(OP_NOOP, self.main, 0, false);
        self.prepend_dq(OP_NOOP, self.def(), 0, false);
        self.prepend_dq(OP_ORDER_PLAYER, 1 - first, 0, false);
        self.prepend_dq(OP_ORDER_PLAYER, first, 0, false);
    }

    /// OP_ORDER_PLAYER（dmgprev_opts と同じ理由で exec_op から分ける）。
    #[inline(never)]
    fn order_player(&mut self, f: Frame, last: Lr) -> Ret {
        // GameLogic.php:3590-3608: その人の PRETRIGGER のカードの種類が 2 つ以上なら ORDERTRIGGERS で順番を聞く。
        // 選択肢は DefaultTriggerOrderCardIDs（下から上の順。NetworkingLibraries.php:1606-1617）。
        let p = f.player;
        self.n_opts = 0;
        let mut uniq = 0u8;
        for k in (0..self.n_layers as usize).rev() {
            let l = self.layers[k];
            if l.kind == LK_PRETRIGGER && l.player == p && (self.n_opts as usize) < 8 {
                let c = cards::v11_k3::order_key(&l); // v1.1 K3: WATERYGRAVE はカードと別の鍵
                if !self.opts[..self.n_opts as usize].iter().any(|o| o.idx() as CardId == c) {
                    uniq += 1;
                }
                self.opts[self.n_opts as usize] = Opt::new(0, c as u16);
                self.n_opts += 1;
            }
        }
        // TriggerOrderIrrelevant（CoreLogic.php:3141-3171、GameLogic.php:3590・3600）: 順番が結果を変えない組だけなら聞かない。
        // このプールで出る組は BLOODDEBT と INTIMIDATE だけ（同じ種類の重なりは uniq に数えない）。記録 v3 rec_c4 g3314 #19
        if uniq == 2 && self.opts[..self.n_opts as usize].iter().all(|o| {
            let k = o.idx() as CardId;
            k == cards::levia::ORDER_KEY_BD || k == cards::levia_k3::ORDER_KEY_INT
        }) {
            uniq = 1;
        }
        if uniq > 1 {
            self.prepend_dq(OP_APPLYORDER, p, 0, false);
            self.phase = PH_ORDERTRIG;
            Ret::Prompt
        } else {
            self.n_opts = 0;
            // ADDPRELAYERTOSTACK "FIRST" を枚数分: 一番下の PRETRIGGER を TRIGGER にして一番上へ（GameLogic.php:3504-3518）
            self.move_pretriggers_first(p);
            Ret::Static(last)
        }
    }

    /// OP_DMGPREV_OPTS。exec_op（continue_dq に展開される）の中に置くと、効果の列をなめるループの番地の前計算が
    /// continue_dq の毎回の前置きに乗るので分ける（PR #22 レビュー 重大5）。
    #[inline(never)]
    fn dmgprev_opts(&mut self, f: Frame) -> Ret {
        // GetDamagePreventionIndices: 宣言表で prevent の印の効果（Sawbones・Fallen Herald）
        self.n_opts = 0;
        for i in 0..self.n_eff as usize {
            let e = self.eff[i];
            if crate::effects::is_prevent(e.id) && e.player == f.player && cards::viserai_k::usable(&e) {
                self.opts[self.n_opts as usize] = Opt::new(Z_EFFECT, i as u16);
                self.n_opts += 1;
            }
        }
        // v3 担当 J: Runeblood Barrier（MYAURAS が CURRENTTURNEFFECTS より先。CoreLogic.php:3459-3464）
        let barrier = self.feat & FT_VISERAI != 0 && cards::viserai_j::dmgprev_auras(self, f.player);
        if self.n_opts == 0 {
            return Ret::Static(Lr::Pass);
        }
        self.phase = PH_CHOOSEMZ;
        self.prompt_card = if barrier { RUNEBLOOD_BARRIER_YELLOW } else { cards::effect_card(self.eff[self.opts[0].idx() as usize].id) };
        Ret::Prompt
    }

    /// OP_DMGPREV_DO（dmgprev_opts と同じ理由で分ける）。
    #[inline(never)]
    fn dmgprev_do(&mut self, f: Frame, last: Lr) -> Ret {
        // PROCESSDAMAGEPREVENTION（GameLogic.php:3164-3200）: 選んだ効果で防ぎ、残っていればまた選ばせる
        let mut dmg = f.p as i16;
        if let Lr::Mz(Z_EFFECT, i) = last {
            if (i as usize) < self.n_eff as usize {
                if cards::viserai_k::is_my_effect(self.eff[i as usize].id) {
                    dmg -= cards::viserai_k::prevent(self, i as usize, dmg); // v3 担当 K: Haunting Rendition・Shelter
                } else if cards::levia_k1::is_prevention(self.eff[i as usize].id) {
                    dmg -= cards::levia_k1::prevent(self, i as usize, dmg); // v2 K1: Fallen Herald（残りの量まで）
                } else {
                    self.remove_effect_at(i as usize);
                    dmg -= 1; // Sawbones: 次のダメージを 1 防ぐ
                }
            }
        }
        // v3 担当 J: Runeblood Barrier（AuraTakeDamageAbility → PermDamagePreventionAmount、CRUCards.php:1937-1944）
        let barrier = if let Lr::Mz(cards::levia_k3::Z_K3, i) = last { cards::viserai_j::barrier_prevent(self, f.player, i as usize, dmg) } else { 0 };
        dmg -= barrier as i16;
        let dmg = dmg.max(0);
        self.dqvar[1] = Lr::Num(dmg);
        if dmg > 0 {
            self.add_damage_prevention_selection(f.player, dmg);
        }
        if barrier > 0 {
            cards::viserai_j::barrier_pay(self, f.player, barrier); // PayDamagePreventionCost（次の選択より先、GameLogic.php:3196-3198）
        }
        Ret::Static(last)
    }

    /// 支払い中のカードの層に攻撃対象を書く。層を全部なめるループが continue_dq に展開されると、展開したループの
    /// 番地の前計算が continue_dq の毎回の前置きに乗る（ミラーで命令数 約 3%。callgrind）ので展開しない。
    #[inline(never)]
    fn write_pending_layer_target(&mut self, player: u8) {
        let tgt = if self.pend_target == 1 { self.pend_target_uid } else { 0 };
        for li in 0..self.n_layers as usize {
            let l = &mut self.layers[li];
            if l.kind == LK_CARD && l.card == self.pend_card && l.from == self.pend_from && l.player == player {
                l.target = tgt;
                break;
            }
        }
    }

    /// ADDPRELAYERTOSTACK "FIRST" を、その人の PRETRIGGER の数だけ。
    #[inline(never)] // 層を全部なめるループが continue_dq に展開されると前置きが重くなる（callgrind）
    fn move_pretriggers_first(&mut self, p: u8) {
        loop {
            let Some(k) = (0..self.n_layers as usize).rev().find(|&k| self.layers[k].kind == LK_PRETRIGGER && self.layers[k].player == p) else {
                break;
            };
            let mut l = self.layers[k];
            l.kind = LK_TRIGGER;
            self.layers.copy_within(0..k, 1);
            self.layers[0] = l;
        }
    }

    /// ApplyTriggerOrder（NetworkingLibraries.php:1655-1680）: 列の順に、そのカードの一番下の PRETRIGGER を TRIGGER にして一番上へ。
    /// 列の後ろほど上（先に解決）。
    #[inline(never)] // 層を全部なめるループが continue_dq に展開されると前置きが重くなる（callgrind）
    fn apply_trigger_order(&mut self, p: u8, cards: &[CardId]) {
        for &c in cards {
            if let Some(k) = (0..self.n_layers as usize).rev().find(|&k| {
                let l = self.layers[k];
                l.kind == LK_PRETRIGGER && l.player == p && cards::v11_k3::order_key(&l) == c as CardId
            }) {
                let mut l = self.layers[k];
                l.kind = LK_TRIGGER;
                self.layers.copy_within(0..k, 1);
                self.layers[0] = l;
            }
        }
        for l in self.layers[..self.n_layers as usize].iter_mut() {
            if l.kind == LK_PRETRIGGER && l.player == p {
                l.kind = LK_TRIGGER;
            }
        }
    }

    // ======================= 優先権のパス =======================
    /// ProcessInput mode 99 → PassInput
    pub fn pass_input(&mut self) {
        match self.phase {
            PH_INSTANT | PH_MAYCHOOSEMZ | PH_MAYCHOOSEHAND | PH_MAYCHOOSEDECK | PH_OK | PH_STARTTURN | PH_ENDPHASE | PH_OPT | crate::cards::viserai_g::PH_VG_MULTI | crate::cards::viserai_k::PH_VK_SHOWDECK => {
                self.continue_dq(Lr::Pass);
            }
            PH_YESNO => self.continue_dq(Lr::No),
            PH_ORDERTRIG => {
                // パス = 既定の順（DefaultTriggerOrderCardIDs）を受け入れる
                self.continue_dq(Lr::Empty);
            }
            PH_PDECK => {
                let pl = self.current as usize;
                while !self.p[pl].pitch.is_empty() {
                    self.pitch_deck(self.current, 0);
                }
                self.pass_turn();
            }
            _ => {
                if self.pass_step() {
                    if self.phase == PH_M {
                        self.begin_turn_pass();
                    } else {
                        self.pass_turn();
                    }
                }
                // 解決ステップの攻撃側は 2 回パスする（PassInput の末尾）
                if self.n_layers == 1 && self.layers[0].kind == LK_RESOLUTION && self.current == self.main && self.winner == 0 {
                    self.pass_input_retry();
                }
            }
        }
    }

    fn pass_input_retry(&mut self) {
        match self.phase {
            PH_INSTANT | PH_MAYCHOOSEMZ | PH_MAYCHOOSEHAND | PH_MAYCHOOSEDECK | PH_OK => self.continue_dq(Lr::Pass),
            PH_YESNO => self.continue_dq(Lr::No),
            _ => {
                if self.pass_step() {
                    if self.phase == PH_M {
                        self.begin_turn_pass();
                    } else {
                        self.pass_turn();
                    }
                }
            }
        }
    }

    /// Pass(): 真を返したらターンを進める
    fn pass_step(&mut self) -> bool {
        match self.phase {
            PH_M | PH_ARS => true,
            PH_B => {
                self.add_layer(Layer { kind: LK_DEFENDSTEP, player: self.main, ..Default::default() });
                self.on_block_resolve_effects();
                self.process_dq();
                false
            }
            PH_A => {
                if self.turn2 == PH_D {
                    self.begin_chain_link_resolution();
                } else {
                    self.current = self.def();
                    self.phase = PH_D;
                    self.turn2 = PH_A;
                }
                false
            }
            PH_D => {
                if self.turn2 == PH_A {
                    self.begin_chain_link_resolution();
                } else {
                    self.current = self.main;
                    self.phase = PH_A;
                    self.turn2 = PH_D;
                }
                false
            }
            _ => false,
        }
    }

    fn begin_chain_link_resolution(&mut self) {
        self.phase = PH_M;
        self.add_dq(OP_RESOLVECHAINLINK, self.main, 0, false);
        self.process_dq();
    }

    /// FinalizeAction
    fn finalize_action(&mut self) {
        match self.phase {
            PH_M => {
                if self.n_chain > 0 {
                    self.phase = PH_B;
                    self.current = self.def();
                    self.turn2 = 0;
                } else {
                    // ShouldHoldPriority(main) は既定の設定で常に真
                    self.phase = PH_M;
                    self.current = self.main;
                    self.turn2 = 0;
                }
            }
            PH_A => {
                self.current = self.main;
                self.turn2 = 0;
            }
            PH_D => {
                self.phase = PH_A;
                self.current = self.main;
                self.turn2 = 0;
            }
            _ => {}
        }
    }

    // ======================= 層の解決 =======================
    fn resolve_layer(&mut self, l: Layer) {
        match l.kind {
            LK_CARD => {
                // 層の解決で CS_AbilityIndex を層の値にする（CardLogic.php:623）
                // 層の値は RESUMEPLAY が積んだ $cachedAbilityIndex（NetworkingLibraries.php:2696,3169、CardLogic.php:719）。
                // 能力を選ぶカードは選んだ能力、それ以外はプレイ元の添字
                self.ab_idx[l.player as usize] = if cards::is_modal(l.card) && l.ability != AB_NONE { l.ability } else { play_index_ab(l.from, l.idx) };
                self.layer_resolved = true;
                self.play_card_effect(l);
                self.p[l.player as usize].die_roll = 0; // v2: ClearDieRoll（CardLogic.php:628）
            }
            LK_ENDTURN => self.end_step(),
            LK_ENDPHASE => self.finish_turn_pass(),
            LK_RESUMETURN => {
                self.phase = PH_M;
            }
            LK_FINALIZE => self.finalize_chain_link(l.ability == 1),
            LK_CLOSESTEP => self.finalize_chain_link(true),
            LK_RESOLUTION => {
                self.reset_combat_chain_state();
                self.process_dq();
            }
            LK_ATTACKSTEP => {
                self.phase = PH_B;
                self.current = self.def();
            }
            LK_DEFENDSTEP => {
                self.phase = PH_A;
                self.current = self.main;
                self.process_dq();
            }
            LK_TRIGGER | LK_PRETRIGGER => {
                cards::process_trigger(self, l);
                self.process_dq();
            }
            LK_STARTTURN => {
                // StartActionPhaseAbilities（CardLogic.php:693-694 → CoreLogic.php:430-434）
                if self.feat & FT_VISERAI != 0 {
                    cards::viserai_j::start_action_phase(self); // v3 担当 J: Runeblood Barrier
                }
                self.process_dq();
            }
            LK_ABILITY => {
                // "ABILITY" はキーワードの層なので CS_LayerResolved を立てない（CardLogic.php:613-623 は
                // キーワード以外の層だけ）。次の優先権は今の答える人から（trace g1048 #215）。
                cards::process_ability(self, l);
                self.process_dq();
            }
            _ => self.process_dq(),
        }
    }

    // ======================= カードのプレイ =======================
    /// 行動の入力からプレイを始める（ProcessInput の各 mode → PlayCard の 1 回目）。
    pub fn play_card(&mut self, card: CardId, from: u8, idx: u8) {
        self.layer_prio = [true, true];
        let playing = self.phase != PH_P && (self.phase != PH_B || self.n_layers > 0);
        let cur = self.current;
        if playing && self.is_resolution_step() && !cards::can_play_as_instant(self, card, from, idx) {
            // 解決ステップ中のアクション（チェインを閉じてから）
            let is_naa = from != F_PLAY && from != F_EQUIP && ci(card).ty == TY_ACTION;
            let ab_a = cards::resolved_ability_type(self, card, from, idx) == AT_A;
            if is_naa || ab_a {
                if from == F_HAND {
                    let pl = cur as usize;
                    let i = (idx as usize).min(self.p[pl].hand.len());
                    self.p[pl].hand.insert(i, card);
                    self.pending_naa[pl] = card;
                }
                if from == F_ARS {
                    self.p[cur as usize].arsenal = card;
                }
                if from == F_PLAY && ab_a {
                    if ci(card).sub == SUB_ALLY {
                        self.p[cur as usize].allies[idx as usize].status = 2;
                    }
                }
                self.layer_prio[cur as usize] = false;
                self.pass_input_mode99();
                return;
            }
        }
        // 1 回目: 層を作る
        self.pend_card = card;
        self.pend_from = from;
        self.pend_idx = idx;
        self.pend_ability = cards::default_ability(card, from);
        self.pend_target = 0;
        self.pend_target_uid = 0;
        if playing {
            // 1 回目の EndResolutionStep は GetAbilityTypes が "" のときだけ（NetworkingLibraries.php:2772-2775）。
            // 能力を選ぶカード（Chum・Anka・Sawbones・Fearless）は支払いの中で終える（play_card_paid）。
            if !cards::is_modal(card) && cards::is_attack_play(self, card, from, AT_UNSET) {
                self.end_resolution_step();
            }
            // 層を作る前に CS_AbilityIndex をプレイ元の添字にする（NetworkingLibraries.php:2776）。能力を選ぶカードは後で SETABILITY が上書きする
            self.ab_idx[cur as usize] = play_index_ab(from, idx);
            let had = self.n_layers as usize;
            self.add_layer(Layer { kind: LK_CARD, player: cur, card, from, idx, ability: self.pend_ability, uid: 0, target: 0 });
            if had > 0 {
                let last = self.n_layers as usize - 1;
                if self.layers[last].kind == LK_ENDTURN {
                    self.layers[last].kind = LK_RESUMETURN;
                }
            }
        }
        // 支払いの前の決定キュー（今の DQ を後ろへ回す）
        let saved_n = self.n_dq as usize;
        let saved = self.dq;
        self.n_dq = 0;
        self.p[cur as usize].need = 0;
        if playing {
            cards::add_prepitch_dq(self, card, from, idx);
        }
        if self.phase != PH_B && cur == self.main {
            self.add_dq(OP_GETTARGET, cur, 0, false);
        }
        self.add_dq(OP_RESUMEPAYING, cur, 0, false);
        for i in 0..saved_n {
            let n = self.n_dq as usize;
            if n < MAX_DQ {
                self.dq[n] = saved[i];
                self.n_dq += 1;
            }
        }
        self.process_dq();
    }

    fn pass_input_mode99(&mut self) {
        if self.n_layers == 1 && self.layers[0].kind == LK_RESOLUTION {
            self.pass_input();
        } else {
            self.pass_input();
        }
    }

    /// EndResolutionStep: 解決ステップの層を消す。
    fn end_resolution_step(&mut self) {
        if let Some(i) = self.search_layer(LK_RESOLUTION) {
            let n = self.n_layers as usize;
            self.layers.copy_within(i + 1..n, i);
            self.n_layers -= 1;
        }
    }

    /// PlayCard の 2 回目（RESUMEPAYING の後）: コストを決めて支払いへ。
    fn play_card_second(&mut self) {
        let cur = self.current as usize;
        let playing = self.phase != PH_P && (self.phase != PH_B || self.n_layers > 0);
        if playing {
            // v3: Rune Gate（IsAlternativeCostPaid、CoreLogic.php:3688-3693）は許可を消す前に読む
            let runegate = self.feat & FT_VISERAI != 0
                && self.pend_from == F_BANISH
                && cards::viserai_basic::runegate_free(self, self.current, self.pend_card, self.k2_ban_mode);
            if self.feat & FT_LEVIA_K2 != 0 && self.pend_from == F_BANISH { cards::levia_k2::apply_banish_mode(self); } // v2 K2
            let cost = if runegate { 0 } else { cards::play_cost(self, self.pend_card, self.pend_from, self.pend_ability) };
            self.p[cur].need += cost;
            self.p[cur].need += cards::v11_k4::cost_modifier(self, self.pend_card, self.pend_from); // v1.1 K4: Give No Quarter
            if self.feat & FT_LEVIA != 0 {
                self.p[cur].need += cards::levia::cost_modifier(self, self.pend_card, self.pend_from); // v2: Savage Sash
            }
            if self.p[cur].need < 0 {
                self.p[cur].need = 0;
            }
        }
        self.pend_paid = self.p[cur].need;
        self.after_pitch_check();
    }

    /// 資源が足りなければ P へ、足りれば支払ってプレイを続ける（PlayCard の「Pay Asset-Costs」以降）。
    fn after_pitch_check(&mut self) {
        let cur = self.current as usize;
        if self.p[cur].res < self.p[cur].need {
            if self.phase != PH_P {
                self.turn2 = self.phase;
            }
            self.phase = PH_P;
            return;
        }
        self.p[cur].res -= self.p[cur].need;
        self.p[cur].need = 0;
        if self.phase == PH_P {
            self.phase = self.turn2;
        }
        self.play_card_paid();
    }

    /// Pitch（CoreLogic.php:4768-4777）: デッキのカードをピッチゾーンへ。PitchAbility の中で、デッキからのピッチは
    /// Back Alley Breakline の誘発になる（CoreLogic.php:4044）。Saltwater Swell と Chart the High Seas が使う。
    pub fn pitch_from_deck(&mut self, player: u8, i: usize) {
        let pl = player as usize;
        let c = self.p[pl].deck.remove(i);
        self.p[pl].pitch.push(c);
        self.kn_deck_removed(player, i, c, false);
        if c == BACK_ALLEY_BREAKLINE_BLUE {
            // 誘発の持ち主は PitchAbility の $currentPlayer（推測: ここでは常にピッチした本人）
            self.add_layer(Layer { kind: LK_TRIGGER, player, card: c, ..Default::default() });
        }
        cards::v11_k2::on_pitch(self, player, c); // v1.1 K2: Eye of Ophidia（CoreLogic.php:4047-4056）
        self.p[pl].res += ci(c).pitch;
    }

    /// P フェイズのピッチ（ProcessInput mode 27 → PlayCard（P））。手札からは呼び出し側で取り除く。
    pub fn pitch_card(&mut self, card: CardId) {
        let cur = self.current;
        let pl = cur as usize;
        self.p[pl].res += ci(card).pitch;
        self.p[pl].pitch.push(card);
        // PitchAbility: Riches of Tropal-Dhani（CoreLogic.php:4053）
        if card == RICHES_OF_TROPAL_DHANI_YELLOW {
            self.add_layer(Layer { kind: LK_TRIGGER, player: cur, card, ..Default::default() });
        }
        cards::v11_k2::on_pitch(self, cur, card); // v1.1 K2: Eye of Ophidia
        self.after_pitch_check();
    }

    /// 支払い後（PlayCard の後半）: 追加コスト、アクションポイント、RESUMEPLAY。
    fn play_card_paid(&mut self) {
        let cur = self.current;
        let pl = cur as usize;
        let card = self.pend_card;
        self.ctx = card as u16; // PlayCard の支払いの後（NetworkingLibraries.php:2928）
        let from = self.pend_from;
        let idx = self.pend_idx;
        let playing = self.phase != PH_P && (self.phase != PH_B || self.n_layers > 0);
        if playing {
            // EquipPayAdditionalCosts / AllyPayAdditionalCosts
            cards::pay_zone_costs(self, card, from, idx);
            let can_instant = cards::can_play_as_instant_paid(self, card, from, idx);
            if self.feat & FT_LEVIA_K3 != 0 { cards::levia_k3::assign_effects(self, card, from); } // v2 K3: AssignEffectToCard（Battle Clearing Bellow）
            self.p[pl].cards_played += 1;
            if from == F_GY && ci(card).watery_grave {
                self.p[pl].wg_played += 1;
            }
            let at = cards::resolved_ability_type(self, card, from, idx);
            let activated = from == F_PLAY || from == F_EQUIP;
            if activated {
                cards::pay_ability_costs(self, card, from, idx);
            }
            // アクションポイント
            let play_is_action = at == AT_A || at == AT_AA;
            if play_is_action {
                if self.ap > 0 {
                    if !can_instant || at == AT_AA {
                        self.ap -= 1;
                    }
                }
                // CS_NumActionsPlayed は「解決した能力の種類」が I でないとき（NetworkingLibraries.php:3097）。手札から出した
                // （墓地からも）Chum・Anka・Sawbones は GetResolvedAbilityType が "I" を返す（runner で確認: 種類 "" から GetAbilityType に落ちる）
                let ally_hand_i = from != F_PLAY && cards::is_modal(card) && card != FEARLESS_CONFRONTATION_BLUE && !cards::levia_k1::modal(card);
                if at != AT_I && !ally_hand_i {
                    self.p[pl].actions_played += 1;
                }
            }
            // 選んで攻撃になったもの（Ally の Attack、Fearless の Attack）は解決ステップを終える（NetworkingLibraries.php:2997-3030）
            if at == AT_AA && cards::is_modal(card) {
                self.end_resolution_step();
            }
            cards::pay_additional_costs(self, card, from, idx);
            // 墓地からプレイしたら取り除く
            if from == F_GY {
                if let Some(i) = self.p[pl].grave.find_up(card) {
                    self.p[pl].grave.remove(i);
                }
            }
            if from == F_BANISH { cards::levia_k2::remove_played_from_banish(self, card, idx); } // v2 K2
            if self.phase != PH_B || self.n_layers > 0 {
                cards::card_play_triggers(self, card, from);
            }
        }
        self.add_dq(OP_RESUMEPLAY, cur, 0, false);
        self.process_dq();
    }

    // ======================= 解決 =======================
    /// PlayCardEffect
    pub fn play_card_effect(&mut self, l: Layer) {
        let card = l.card;
        let from = l.from;
        let player = l.player;
        self.current = player;
        let is_block = self.phase == PH_B && self.n_layers == 0;
        let goes_on_chain = cards::goes_on_chain(self, card, from, l.ability, is_block);
        let mut opened_chain = false;
        if goes_on_chain {
            let info = ci(card);
            let resolving_now = (self.n_layers == 0 && (self.is_resolution_step() || self.n_chain == 0)) || is_block || info.ty == TY_DR;
            if !resolving_now {
                // 攻撃の待ち行列（AttackQueue）: このプールでは起きない想定（TODO）
            }
            if !is_block && info.ty != TY_DR && !cards::levia_k3::equip_is_instant(card) {
                // ApplyAttackTargets（防御として乗る Quickdodge Flexors は対象を書かない: NetworkingLibraries.php:4813）
                self.attack_target_ally = l.target;
                // CCS_AttackTarget の文字列（THEIRALLY-<添字×15>）はこの時点の添字のまま残る（照合用）
                let d = 1 - self.main as usize;
                self.cc_target_idx = if l.target == 0 { 0 } else { self.p[d].ally_index_uid(l.target).map_or(255, |i| i as u8) };
                if l.from == F_PLAY && self.pend_card != card {
                    // 保険: 層ごとの対象を持たないので、直前の対象を使う
                }
            }
            if from == F_PLAY && self.n_chain == 0 && info.sub == SUB_ALLY {
                // 場に残っていなければ解決しない
                if (l.idx as usize) >= self.p[player as usize].n_allies as usize || self.p[player as usize].allies[l.idx as usize].card != card {
                    self.process_dq();
                    return;
                }
            }
            if is_block && self.block_target_missing() {
                // PlayCardEffect は防御のカードにも攻撃対象（CCS_AttackTarget、"THEIRALLY-i"）を**防御側から見て** GetMZCards で引く。
                // 攻撃側の i 番目の Ally が無ければ "MISSINGTARGET" になり、カードはチェインに入らず行き先へ送られ、
                // チェインが閉じる（Libraries/NetworkingLibraries.php:4904-4913、4923、4936-4937）。対象が Ally の B は
                // 普通は自動パスされるので、自動処理の 10 回の上限（unsettled）で止まった B でしか起きない（trace g1003 #296 など）。
                // さらに末尾の ResolveCard は CloseCombatChain の後（フェイズ M・$currentPlayer = 手番）に GoesOnCombatChain を見るので、
                // 攻撃カード（AA）・Ally・オーラ以外は手番側の墓地へもう 1 枚置かれる（CoreLogic.php:4688-4702。trace g1014 #555 で両方の墓地に入る）。
                // 攻撃カードのうち Fearless Confrontation だけは手番側の添字しだいで置かれる（下の attack_stays）。
                // Tip the Barkeep は行き先が "-"（CardDictionary.php:2165-2168）なので、どちらにも置かれず消える。
                // 行き先へ送るのは !IsActivated のときだけ（NetworkingLibraries.php:4911-4912）。このプールで手札・アーセナルから
                // ブロックできて IsActivated が真になりうるのは Fearless Confrontation だけ（runner で全カードを確かめた）で、
                // 種類 "I,AA" なので防御側の CS_AbilityIndex が 1（"AA"）以外なら真になり消える（CardDictionary.php:1710-1721,3422-3427。
                // ブロックは CS_AbilityIndex を書き換えない: NetworkingLibraries.php:2776 は $playingCard のときだけ）。
                let fearless_vanishes = card == FEARLESS_CONFRONTATION_BLUE && self.ab_idx[player as usize] != BTN_ATTACK;
                if from == F_EQUIP {
                    self.p[player as usize].chr[l.idx as usize].on_chain = false;
                } else if card == TIP_THE_BARKEEP_BLUE || fearless_vanishes {
                    let pl = player as usize;
                    self.p[pl].card_adj = self.p[pl].card_adj.saturating_sub(1);
                } else {
                    self.add_graveyard(card, player, false);
                }
                self.close_combat_chain();
                // Fearless Confrontation は GoesOnCombatChain の特例（CardDictionary.php:3359-3360）で、この時点の $currentPlayer = 手番側の
                // CS_AbilityIndex から種類 "I,AA" を引く。手番側の添字が 1（"AA"）以外（手札の 0・2 枚目以降から出した、アーセナル、"-" など）なら
                // チェインに入る扱いにならず、攻撃カードでも手番側の墓地へ置かれる（B の自動パスだけを止めた Talishar で確かめた。tests/fixes.rs）。
                let attack_stays = info.ty == TY_ATTACK && !(card == FEARLESS_CONFRONTATION_BLUE && self.ab_idx[self.main as usize] != BTN_ATTACK);
                if from != F_EQUIP && from != F_PLAY && !attack_stays && card != TIP_THE_BARKEEP_BLUE && info.sub != SUB_ALLY && info.sub != SUB_AURA {
                    self.add_dq(OP_GOESWHERE, self.main, dq_enc_dest(card, from, false), false);
                    let m = self.main as usize;
                    self.p[m].card_adj = self.p[m].card_adj.saturating_add(1);
                }
                self.process_dq();
                return;
            }
            let index = self.add_combat_chain(card, player, from, l.idx);
            if index == 0 {
                opened_chain = true;
                self.cc_attack_from = from;
                self.add_layer(Layer { kind: LK_ATTACKSTEP, player: self.main, ..Default::default() });
                cards::on_attack(self, card, from, l.idx);
            } else if info.ty == TY_DR {
                cards::on_defense_reaction_resolve(self, card, player);
            }
        } else if !is_block {
            cards::resolve_permanent(self, card, from, player);
        }
        if !is_block {
            self.ctx = card as u16; // PlayCardEffect（NetworkingLibraries.php:5038）
            if from == F_PLAY && ci(card).sub == SUB_ALLY && opened_chain {
                cards::ally_attack_abilities(self, card, l.idx);
            }
            cards::play_ability(self, l);
            // ResolveGoAgain と ResolveCard の行き先は決定キューに積まれ、PlayAbility の選択の後に起きる
            // （NetworkingLibraries.php:5053、CoreLogic.php:4688-4703 の Await）
            let enc = dq_enc_dest(l.card, l.from, l.ability == BTN_INSTANT);
            if !opened_chain {
                self.add_dq(OP_GOAGAIN, player, enc, false);
            }
            if !goes_on_chain {
                self.add_dq(OP_GOESWHERE, player, enc, false);
            }
        }
        self.process_dq();
    }

    /// 防御のカードから見た攻撃対象が無いか（上の MISSINGTARGET の判定）。GetAttackTarget は CCS_AttackTargetUID から今の添字を
    /// 引き直し（Constants.php:782-792、見つからなければ -1 で空）、それを防御側から見た THEIRALLY（= 手番側の Ally）として読む。
    fn block_target_missing(&self) -> bool {
        if self.attack_target_ally == 0 {
            return false;
        }
        let d = self.def() as usize;
        let m = self.main as usize;
        match self.p[d].ally_index_uid(self.attack_target_ally) {
            Some(i) => i >= self.p[m].n_allies as usize,
            None => true,
        }
    }

    /// CloseCombatChain（CoreLogic.php:2835-2858）: 攻撃・防御のステップの層を消し、FINALIZECHAINLINK・CLOSESTEP が
    /// 無ければ CLOSESTEP を一番下に積み、M・手番に戻す。反応の層の打ち消し（7.7.3）はこのプールで起きる場面が無いので省略（TODO.md）。
    pub fn close_combat_chain(&mut self) {
        let mut k = 0;
        while k < self.n_layers as usize {
            if matches!(self.layers[k].kind, LK_ATTACKSTEP | LK_DEFENDSTEP) {
                let n = self.n_layers as usize;
                self.layers.copy_within(k + 1..n, k);
                self.n_layers -= 1;
            } else {
                k += 1;
            }
        }
        if self.search_layer(LK_FINALIZE).is_none() && self.search_layer(LK_CLOSESTEP).is_none() {
            self.prepend_layer(Layer { kind: LK_CLOSESTEP, player: self.main, ..Default::default() });
        }
        self.phase = PH_M;
        self.current = self.main;
    }

    /// AddCombatChain
    fn add_combat_chain(&mut self, card: CardId, player: u8, from: u8, idx: u8) -> usize {
        let i = self.n_chain as usize;
        if i < MAX_CHAIN {
            self.chain[i] = ChainCard { card, player, from, idx, pow_mod: 0, def_mod: 0, still_on_chain: true, link: self.links };
            self.n_chain += 1;
        }
        if self.phase == PH_B || ci(card).ty == TY_DR {
            // OnBlockEffects
            if from == F_EQUIP {
                self.p[player as usize].chr[idx as usize].on_chain = true;
            }
        }
        i
    }

    // ======================= コンバット =======================
    /// GetTargetOfAttack: 攻撃なら対象を決める（相手の Ally がいれば選択）。continue_dq に展開させない（dmgprev_opts と同じ理由）。
    #[inline(never)]
    fn get_target_of_attack(&mut self, player: u8) {
        let card = self.pend_card;
        if !cards::is_attack_play(self, card, self.pend_from, self.pend_ability) {
            return;
        }
        let d = (1 - player) as usize;
        let na = self.p[d].n_allies as usize;
        // Chum の効果が付いた Ally はすべて「必ず対象にする」候補（NetworkingLibraries.php:3887-3903）
        let num = 1 + na;
        self.n_opts = 0;
        for i in 0..na {
            let a = self.p[d].allies[i];
            if a.card == CHUM_FRIENDLY_FIRST_MATE_YELLOW
                && self.eff[..self.n_eff as usize].iter().any(|e| e.id == E_CHUM && e.player == player && e.uid == a.uid)
            {
                self.opts[self.n_opts as usize] = Opt::new(Z_THEIRALLY, i as u16);
                self.n_opts += 1;
            }
        }
        if self.n_opts == 0 {
            self.opts[0] = Opt::new(8, 0); // THEIRCHAR-0
            for i in 0..na {
                self.opts[1 + i] = Opt::new(Z_THEIRALLY, i as u16);
            }
            self.n_opts = num as u8;
        }
        if num > 1 {
            self.prepend_dq(OP_PROCESSTARGET, player, 0, false);
            self.prepend_dq(OP_CHOOSETARGET, player, 0, false);
        } else {
            self.pend_target = 0;
            self.pend_target_uid = 0;
        }
    }

    /// OnBlockResolveEffects（B のパスでブロックが確定したとき）: 防御時の誘発。
    fn on_block_resolve_effects(&mut self) {
        for i in 1..self.n_chain as usize {
            let c = self.chain[i];
            if c.player == self.def() {
                cards::on_block_resolve(self, c.card, c.player, i);
            }
        }
    }

    /// 攻撃のパワーと、防御の合計（EvaluateCombatChain）。
    pub fn evaluate_combat(&self) -> (i16, i16) {
        if self.n_chain == 0 {
            return (0, 0);
        }
        let a = self.chain[0];
        let mut pow = cards::attack_power(self) as i16;
        if pow < 0 {
            pow = 0;
        }
        let mut def = 0i16;
        for i in 1..self.n_chain as usize {
            let c = self.chain[i];
            if c.player != a.player {
                def += cards::block_value(self, c) as i16;
            }
        }
        if def < 0 {
            def = 0;
        }
        (pow, def)
    }

    /// ResolveChainLink
    fn resolve_chain_link(&mut self) {
        let (pow, def) = self.evaluate_combat();
        self.add_dq(OP_CHECKALLYDEATH, self.main, 0, true);
        if self.attack_target_ally != 0 {
            let d = self.def() as usize;
            if let Some(i) = self.p[d].ally_index_uid(self.attack_target_ally) {
                let mut dmg = (pow - def).max(0);
                dmg = cards::ally_damage_prevention(self, self.def(), i, dmg);
                let a = &mut self.p[d].allies[i];
                a.life -= dmg as i8;
                self.add_dq(OP_RESOLVECOMBATDAMAGE, self.main, dmg as u16, true);
            } else {
                self.add_dq(OP_RESOLVECOMBATDAMAGE, self.main, 0, true);
            }
        } else {
            let dmg = (pow - def).max(0);
            self.prepend_dq(OP_DEALDAMAGE, self.def(), dmg as u16, false);
            self.add_dq(OP_RESOLVECOMBATDAMAGE, self.main, 0xffff, false);
        }
        self.process_dq();
    }

    /// AddDamagePreventionSelection: FINDINDICES → CHOOSEMULTIZONE → PROCESSDAMAGEPREVENTION を前に積む（後の 2 つは subsequent）。
    fn add_damage_prevention_selection(&mut self, player: u8, dmg: i16) {
        self.prepend_dq(OP_DMGPREV_DO, player, dmg as u16, true);
        self.prepend_dq(OP_DMGPREV_OPTS, player, dmg as u16, false);
    }

    /// CHECKALLYDEATH: ライフ 0 以下の Ally を墓地へ。
    fn check_ally_death(&mut self) {
        for pl in 0..2u8 {
            let mut i = 0;
            while i < self.p[pl as usize].n_allies as usize {
                if self.p[pl as usize].allies[i].life <= 0 {
                    self.destroy_ally(pl, i);
                } else {
                    i += 1;
                }
            }
        }
    }

    /// DestroyAlly: 墓地へ（Chum の効果も消す）。
    pub fn destroy_ally(&mut self, player: u8, i: usize) {
        let a = self.p[player as usize].remove_ally(i);
        if self.feat & FT_LEVIA_K2 != 0 { cards::levia_k2::ally_removed(self, a); } // v2 K2: RemoveAllyEffects（Hunger の効果）
        cards::v11_k3::ally_destroyed(self, player, a); // v1.1 K3: 死亡時の能力（AllyDestroyedAbility）は墓地より先
        // RemoveAllyEffects: Chum の「攻撃対象にしなければならない」。相手の最初の Chum の効果の対象がこの Ally のときだけ
        // それを消す（AllyAbilities.php:118。2 つ目以降の効果の対象が死んでも残る。trace g2008 #482）
        let other = 1 - player;
        if let Some(k) = self.eff[..self.n_eff as usize].iter().position(|e| e.id == E_CHUM && e.player == other) {
            if self.eff[k].uid == a.uid {
                self.remove_effect_at(k);
            }
        }
        self.add_graveyard(a.card, player, false);
        // AddGraveyard: watery grave のカードが場から墓地に置かれたら「裏向きにする」誘発（CardSetters.php:876-878、
        // 解決は CardLogic.php:3952-3957）。Talishar は固有 ID で探すが、こちらは墓地の添字とカードで探す（TODO.md）。
        if ci(a.card).watery_grave {
            let gi = self.p[player as usize].grave.len().saturating_sub(1) as u8;
            self.add_layer(Layer { kind: LK_TRIGGER, player, card: a.card, idx: gi, ability: cards::TRIG_WATERY_GRAVE, ..Default::default() });
        }
    }

    /// ResolveCombatDamage
    fn resolve_combat_damage(&mut self, dmg: i16, _to_ally: bool) {
        let was_hit = dmg > 0;
        if self.search_layer(LK_FINALIZE).is_none() {
            self.prepend_layer(Layer { kind: LK_FINALIZE, player: self.main, ..Default::default() });
        }
        if cards::attack_has_go_again(self) {
            self.cc_go_again = true;
        }
        if was_hit {
            self.cc_damage += dmg;
            cards::hit_effects(self, self.attack_target_ally == 0);
        }
        cards::v11_k1::resolve_wagers(self); // v1.1 K1: ResolveWagers（NetworkingLibraries.php:2117）
        // ResolveCombatDamage の末尾の ResolveWagers が $EffectContext を攻撃のカードにする（Keywords.php:479、
        // NetworkingLibraries.php:2117。ヒットしてもしなくても）
        if self.n_chain > 0 {
            self.ctx = self.chain[0].card as u16;
        }
        self.current = self.main;
        self.process_dq();
    }

    /// FinalizeChainLink
    fn finalize_chain_link(&mut self, chain_closed: bool) {
        if cards::attack_has_go_again(self) && !chain_closed {
            self.ap += 1;
        }
        if !chain_closed {
            cards::resolution_step_triggers(self);
        }
        // チェインのカードを解決済みのリンクへ
        for i in 0..self.n_chain as usize {
            let mut c = self.chain[i];
            let ty = ci(c.card).ty;
            if ty == TY_EQUIP || ty == TY_HERO {
                c.still_on_chain = true;
            } else if c.from == F_PLAY {
                c.still_on_chain = true;
            } else {
                c.still_on_chain = true; // 行き先 GY = チェインに残る（閉じると墓地）
            }
            c.link = self.links;
            let n = self.n_past as usize;
            if n < MAX_PAST {
                self.past[n] = c;
                self.n_past += 1;
            }
        }
        // CleanUpCombatEffects（NetworkingLibraries.php:2225、2274-2297）: 今の攻撃に当たる効果を消す。持ち主も、
        // 攻撃が始まった後に足されたかも問わない（防御側の Goldkiss Rum も消える。trace g1005 #18）
        let mut k = 0;
        while k < self.n_eff as usize {
            if self.eff[k].active || cards::combat_effect_active(self, self.eff[k]) {
                self.remove_effect_at(k);
            } else {
                k += 1;
            }
        }
        cards::chain_link_resolved(self);
        // CopyCurrentTurnEffectsFromCombat（NetworkingLibraries.php:2226）
        for k in 0..self.n_eff_cc as usize {
            let e = self.eff_cc[k];
            self.add_effect(e.id, e.player, e.uid);
        }
        self.n_eff_cc = 0;
        self.links += 1;
        self.n_chain = 0;
        self.cc_go_again = false;
        self.cc_damage = 0;
        self.cc_pow = 0;
        self.cc_hit_gold = 0;
        self.cc_ga = false;
        self.cc_hook = false;
        self.cc_hit_seq = 0;
        self.cc_hit_n = 0;
        self.cc_leyline = 0;
        self.cc_fearless = 0;
        self.cc_k3 = 0; // v2 K3
        self.cc_k3_name = 0;
        if chain_closed {
            self.reset_combat_chain_state();
            self.phase = PH_M;
            self.finalize_action();
        }
        self.process_dq();
        if !chain_closed && self.search_layer(LK_ENDTURN).is_none() {
            self.prepend_layer(Layer { kind: LK_RESOLUTION, player: self.main, ..Default::default() });
        }
    }

    /// ResetCombatChainState: チェインを閉じる（残っているカードを墓地へ、装備をチェインから外す）。
    pub fn reset_combat_chain_state(&mut self) {
        // CombatChainCloseAbilities（Constants.php:625-637）: リンクの順に各カードの「チェインが閉じたとき」（v3 K5: Reach of the Abyss）
        cards::combat_chain_closing(self);
        // 攻撃中のリンクが残っていれば先に解決済みへ
        // 先に装備（Blade Break の破壊・Battleworn）、その後でカードを墓地へ（照合で確認した順）
        // v3: CombatChainClosedTriggers（Widespread。CombatChain.php:1648、装備の処理より先）が決定キューを積んだら、残ったカードを墓地へ
        // 置くのは その後の Await ClearCombatChain（Constants.php:641、CombatChain.php:1599）、装備の「チェインにある」印を消すのは
        // Await CloseCombatChain（CombatChain.php:1629-1636）。それまで解決済みのリンクは残る
        let deferred = self.feat & FT_VISERAI != 0 && cards::viserai_basic::chain_closed_triggers(self);
        for i in 0..self.n_past as usize {
            let c = self.past[i];
            if c.still_on_chain && c.from == F_EQUIP {
                if let Some(k) = self.p[c.player as usize].chr_slot(c.card) {
                    // Temper の装備は CombatChainClosedCharacterEffects がすぐに外す（CoreLogic.php:1720-1723。記録 g1403 #69）
                    if !deferred || ci(c.card).temper {
                        self.p[c.player as usize].chr[k].on_chain = false;
                    }
                    cards::equip_leaves_chain(self, c);
                }
            }
        }
        if deferred {
            self.add_dq(cards::viserai_basic::OP_V_CLEARCHAIN, self.main, 0, false);
        } else {
            self.clear_past_to_grave();
        }
        self.n_chain = 0;
        self.attack_target_ally = 0;
        cards::combat_chain_closed(self);
    }

    /// 解決済みのリンクに残ったカードを墓地へ（ClearCombatChainAwait、CombatChain.php:1599-1627）。
    pub fn clear_past_to_grave(&mut self) {
        for i in 0..self.n_past as usize {
            let c = self.past[i];
            if c.still_on_chain && c.from != F_EQUIP && c.from != F_PLAY {
                self.add_graveyard(c.card, c.player, false);
            }
        }
        self.n_past = 0;
        self.links = 0;
    }

    // ======================= ターンの終わり =======================
    /// BeginTurnPass
    fn begin_turn_pass(&mut self) {
        if self.n_layers == 0 {
            self.add_layer(Layer { kind: LK_ENDTURN, player: self.main, ..Default::default() });
        }
        self.process_dq();
    }

    /// EndStep: 終了フェイズの始まり（誘発を積む）。
    fn end_step(&mut self) {
        self.phase = PH_ENDPHASE;
        self.add_layer(Layer { kind: LK_ENDPHASE, player: self.main, ..Default::default() });
        cards::begin_end_phase_triggers(self);
    }

    /// FinishTurnPass
    fn finish_turn_pass(&mut self) {
        if self.phase == PH_OVER {
            return;
        }
        self.reset_combat_chain_state();
        cards::begin_end_phase_abilities(self);
        // BeginEndPhaseEffects は今ターンの効果を順に $EffectContext にする（CurrentEffectAbilities.php:2287-2293）
        if self.n_eff > 0 {
            self.ctx = CTX_EFFECT | self.eff[self.n_eff as usize - 1].id as u16;
        }
        self.add_dq(OP_PASSTURN, self.main, 0, false);
        self.process_dq();
    }

    /// PassTurn
    pub fn pass_turn(&mut self) {
        let m = self.main as usize;
        if self.phase != PH_ARS && self.phase != PH_PDECK {
            // Ally のライフを戻す
            for pl in 0..2 {
                for i in 0..self.p[pl].n_allies as usize {
                    let c = self.p[pl].allies[i].card;
                    self.p[pl].allies[i].life = ci(c).ally_health;
                    // v2 K2: UpdateAllyHealth は status も 2 に戻す（AllyAbilities.php:542-543。タップしない Blasmophet の「使用済み」）
                    if self.p[pl].allies[i].status != 0 {
                        self.p[pl].allies[i].status = 2;
                    }
                }
            }
            if !self.p[m].hand.is_empty() && self.p[m].arsenal == 0 {
                self.current = self.main;
                self.phase = PH_ARS;
                self.turn2 = 0;
                return;
            }
        }
        if self.end_turn_pitch(self.main) && self.end_turn_pitch(self.def()) {
            self.finalize_turn();
        }
    }

    /// EndTurnPitchHandling
    fn end_turn_pitch(&mut self, player: u8) -> bool {
        let pl = player as usize;
        let n = self.p[pl].pitch.len();
        if n == 0 {
            return true;
        }
        if n == 1 {
            self.pitch_deck(player, 0);
            return true;
        }
        let first = self.p[pl].pitch.c[0];
        if self.p[pl].pitch.as_slice().iter().all(|&c| c == first) {
            while !self.p[pl].pitch.is_empty() {
                self.pitch_deck(player, 0);
            }
            return true;
        }
        self.current = player;
        self.phase = PH_PDECK;
        false
    }

    pub fn pitch_deck(&mut self, player: u8, i: usize) {
        let pl = player as usize;
        let c = self.p[pl].pitch.remove(i);
        self.p[pl].deck.push(c);
        self.kn_put_bottom(player);
    }

    /// FinalizeTurn
    fn finalize_turn(&mut self) {
        let m = self.main as usize;
        let d = 1 - m;
        cards::end_turn_abilities(self);
        // 装備を戻す
        for pl in [m, d] {
            for i in 0..self.p[pl].n_chr as usize {
                let e = &mut self.p[pl].chr[i];
                if e.status != 0 {
                    e.status = 2;
                    e.uses = 1;
                }
            }
        }
        // EndTurnUntap（ターンプレイヤーだけ）
        let mut i = 0;
        while i < self.p[m].n_chr as usize {
            if self.p[m].chr[i].card == GOLD_BAITED_HOOK && self.p[m].gold_created == 0 && self.p[m].chr[i].tapped && self.p[m].chr[i].status != 0 {
                // Hook: Gold を作っていなければ破壊（SEAShared.php:1223 Tap() の endStepUntap）
                self.destroy_character(self.main, i);
            } else {
                // Goldkiss Rum: Pirate でないヒーローは PREVENTION の効果がある間アンタップしない（SEAShared.php:1258-1261 isUntappedPrevented）
                let held = i == 0 && !ci(self.p[m].chr[0].card).pirate && self.has_effect(E_GOLDKISS_PREV, m as u8);
                if !held {
                    self.p[m].chr[i].tapped = false;
                }
                i += 1;
            }
        }
        for i in 0..self.p[m].n_allies as usize {
            self.p[m].allies[i].tapped = false;
        }
        self.p[m].res = 0;
        self.p[m].need = 0;
        self.p[d].res = 0;
        self.p[d].need = 0;
        if self.main == self.first && self.turn_no == 0 {
            let nd = 4usize.saturating_sub(self.p[d].hand.len());
            for _ in 0..nd {
                self.draw(d as u8, false);
            }
        }
        // v3 担当 L: CurrentEffectIntellectModifier（Nourishing Emptiness。NetworkingLibraries.php:2552）
        let im = if self.feat & cards::viserai_l::FT_VISERAI_L != 0 { cards::viserai_l::intellect_mod(self) } else { 0 };
        let nm = (4 + im).saturating_sub(self.p[m].hand.len());
        for _ in 0..nm {
            self.draw(m as u8, false);
        }
        if self.main == self.first {
            self.turn_no += 1;
        }
        self.phase = PH_M;
        self.turn2 = 0;
        self.ap = 1;
        self.n_chain = 0;
        self.n_eff = 0;
        self.n_eff_cc = 0;
        for pl in 0..2 {
            let p = &mut self.p[pl];
            p.gold_created = 0;
            p.allies_to_grave = 0;
            p.wg_played = 0;
            p.next_naa_ga = false;
            p.actions_played = 0;
            p.cards_played = 0;
            p.drawn = 0; // v1.1 K4: CS_NumCardsDrawn
            cards::levia::reset_turn(p); // v2: 追放・無作為の class state
            cards::viserai::reset_turn(p); // v3: Runechant・Gate・失ったライフの数
            for i in 0..p.n_allies as usize {
                p.allies[i].status = 2;
            }
        }
        self.pending_naa = [0, 0];
        self.ctx = 0; // FinalizeTurn（NetworkingLibraries.php:2495）
        // 新しいターンの始め: AuraStartTurnAbilities が手番 → 非手番のオーラを後ろから、続けて開始フェイズの能力が
        // 手番のオーラを後ろから $EffectContext にする（AuraAbilities.php:643-655、880-891、915-923）
        let nm = (1 - self.main) as usize;
        if !self.p[nm].auras.is_empty() {
            self.ctx = self.p[nm].auras.c[0] as u16;
        } else if !self.p[1 - nm].auras.is_empty() {
            self.ctx = self.p[1 - nm].auras.c[0] as u16;
        }
        self.ab_idx = [AB_NONE, AB_NONE]; // ResetMainClassState を両者に（NetworkingLibraries.php:2556,2594）
        self.main = 1 - self.main;
        self.current = self.main;
        if self.feat != 0 {
            if self.feat & FT_LEVIA != 0 {
                cards::levia::start_turn(self); // v2: StartTurnAbilities の装備（Carrion Husk）
            }
            if self.feat & FT_LEVIA_K2 != 0 {
                cards::levia_k2::start_turn(self); // v2 K2: AllyStartTurnAbilities（Hunger の効果）
            }
            if self.feat & FT_LEVIA_K3 != 0 {
                cards::levia_k3::start_turn(self); // v2 K3: AuraStartTurnAbilities（Vigor）
            }
            if self.feat & FT_VISERAI != 0 {
                cards::viserai_basic::start_turn(self); // v3: Fyendal's Spring Tunic（CharacterStartTurnAbility）
            }
        }
        self.add_layer(Layer { kind: LK_STARTTURN, player: self.main, ..Default::default() });
        self.layer_prio = [true, true];
        self.process_dq();
    }

    /// DestroyCharacter
    /// 壊した装備は墓地へ置き、キャラクターの配列から取り除く（CoreLogic.php:2867-2900 DestroyCharacter → RemoveCharacter）。
    pub fn destroy_character(&mut self, player: u8, i: usize) {
        // v1.1 K4: チェインに載っている装備（ブロックした Balance of Justice を起動したとき）は今のリンクから取り除く（CoreLogic.php:2880）
        if self.p[player as usize].chr[i].on_chain {
            crate::cards::v11_k4::remove_from_chain(self, player, self.p[player as usize].chr[i].card);
        }
        let pl = &mut self.p[player as usize];
        let c = pl.chr[i].card;
        let n = pl.n_chr as usize;
        pl.chr.copy_within(i + 1..n, i);
        pl.chr[n - 1] = Equip::default();
        pl.n_chr -= 1;
        self.add_graveyard(c, player, false);
    }
}

/// ORDERTRIGGERS の選択肢（カードの列、重複あり）の「違う並び」の k 番目（添字の順列を辞書順に並べ、同じカードの列になるものは
/// 最初の 1 つだけ数える）。k が範囲外なら None。合法手の列挙（legal.rs）と同じ数え方。
pub fn order_permutation(cards: &[CardId], k: usize) -> Option<[CardId; 8]> {
    let n = cards.len().min(8);
    let mut idx = [0usize; 8];
    for i in 0..n {
        idx[i] = i;
    }
    let mut seen: [[CardId; 8]; 24] = [[0; 8]; 24];
    let mut ns = 0usize;
    loop {
        let mut cur = [0 as CardId; 8];
        for i in 0..n {
            cur[i] = cards[idx[i]];
        }
        if !seen[..ns].contains(&cur) {
            if ns == k {
                return Some(cur);
            }
            if ns < 24 {
                seen[ns] = cur;
                ns += 1;
            }
        }
        // 次の順列（辞書順）
        let mut i = n;
        loop {
            if i < 2 {
                return None;
            }
            i -= 1;
            if idx[i - 1] < idx[i] {
                break;
            }
        }
        let mut j = n - 1;
        while idx[j] <= idx[i - 1] {
            j -= 1;
        }
        idx.swap(i - 1, j);
        idx[i..n].reverse();
    }
}

// 能力の種類（GetResolvedAbilityType）
pub const AT_UNSET: u8 = 255;
pub const AT_NONE: u8 = 0; // カードとしてのプレイ
pub const AT_A: u8 = 1;
pub const AT_AA: u8 = 2;
pub const AT_I: u8 = 3;

/// PlayCard に渡る $index を CS_AbilityIndex の値にする。手札は位置（HandPieces=1）、アーセナルは -1（NetworkingLibraries.php:102）、
/// それ以外の領域は「スロット × ピース数」で、先頭のスロット以外は 1 にならない。GetResolvedAbilityType の読み方
/// （CardDictionary.php:1710-1721）で効くのは 1（"Attack"）か否かだけなので、それ以外は 0 か 253 にまとめる。
#[inline]
pub fn play_index_ab(from: u8, idx: u8) -> u8 {
    match from {
        F_HAND => idx,
        F_ARS => 254,
        _ => {
            if idx == 0 {
                0
            } else {
                253
            }
        }
    }
}
