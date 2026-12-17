"""Talishar-FE（Talishar の画面）を Gravy の対局（play.game.Game）につなぐ変換。

Talishar-FE は Talishar のサーバーから状態の JSON（GetUpdateSSE.php）を受け、入力を ProcessInput.php に送る。
ここではその 2 つを真似る。状態はエンジンの局面（Game.raw の describe）から作り、押せるカードとボタンには
「札」（版-番号）を付けておく。押されたら札から行動番号を引いて Game.act を呼ぶ。

- 画面のファイル（Talishar-FE のビルド、GPL-3.0）はこのリポジトリに入れない（CLAUDE.md）。sakazakir/iar-simu の
  play/talishar_fe/dist を `python3 -m play --fe-dist <dir>` で渡す。Space では deploy.py が非公開の HF のリポジトリへ上げる。
- 人に見せるのは公開情報と人自身の札だけ（AI の手札・山札は裏、裏向きのアーセナルは裏）。play/game.py の view と同じ方針。
- 判断点はエンジンと同じ（= Talishar と 1:1）。エンジンの describe の phase・layers は Talishar の名前なので、そのまま使う。
"""
from __future__ import annotations

import html
import threading

import numpy as np

from .game import AI, HUMAN, ZONE_JA, Game, _LAYOUT_OFF, action_label, card_name, hidden_top

BACK = "CardBack"
# Talishar の入力モード（FE の見た目と動き。値は Talishar と同じ番号。押された後はこちらの札で手を決める）
MODE_HAND, MODE_ARS, MODE_EQUIP, MODE_ITEM, MODE_ALLY, MODE_CHOOSE, MODE_PITCHZONE, MODE_BUTTON = 27, 5, 3, 10, 24, 16, 6, 17
PASS_MODES = {99, 101}
UNDO_MODES = {10000, 10001, 100016, 100018, 100019, 100022}
CONCEDE_MODE = 100002
HINT_MODE = 99900   # こちらだけの番号（Talishar に無い）: 「AI の手」のボタン
EVAL_MODE = 99901   # こちらだけの番号: 「局面の評価」のボタン
AUTO_HINT_MODE = 99902   # こちらだけの番号: 「AI の手」を自分の番のたびに自動で出す・止める
REMATCH_MODES = {100000, 100004, 100021}
# TypeToPlay（Talishar GameTerms.php）: キャプション "Choose " + これ
TYPE_TO_PLAY = {"M": "an action", "B": "a card to block", "A": "a reaction", "D": "a reaction", "P": "a card to pitch",
                "ARS": "a card to add to arsenal", "PDECK": "a card from the pitch zone", "CHOOSEHAND": "a card from hand",
                "MAYCHOOSEHAND": "a card from hand", "BUTTONINPUT": "a button", "CHOOSEMULTIZONE": "a card",
                "MAYCHOOSEMULTIZONE": "a card", "INSTANT": "an instant", "YESNO": "yes or no", "OK": "",
                "CHOOSEDECK": "a card from your deck", "MAYCHOOSEDECK": "a card from your deck",
                "ORDERTRIGGERS": "the order of triggers", "CHOOSETRIGGERS": "a trigger to resolve"}
SLOT = {"Head": "Head", "Chest": "Chest", "Arms": "Arms", "Legs": "Legs", "Off-Hand": "Off-Hand"}
RED, BLUE = "#cb0202", "#128ee5"


def _button(caption: str, mode: int, button_input: str = "0") -> dict:
    return {"mode": mode, "buttonInput": button_input, "caption": caption}


def _obs_val(obs, name: str) -> int:
    return int(obs[_LAYOUT_OFF[name]]) if obs is not None else 0


def _obs_onehot(obs, name: str, n: int) -> int:
    if obs is None:
        return -1
    o = _LAYOUT_OFF[name]
    nz = np.flatnonzero(obs[o:o + n])
    return int(nz[0]) if len(nz) else -1


class Bridge:
    """1 つの対局画面の札と版。"""

    def __init__(self, app, gid: str):
        self.app = app
        self.gid = gid
        self.ver = 0
        self.tokens: dict[str, list[int]] = {}
        self.multi: list[int] | None = None       # 1 か所に 2 つ以上の手: どれかを聞く窓
        self.peek_sent = None                     # 画面へ PEEK（デッキの上を見た）を送った (Game, peek_seq)
        self._hint_p: dict[int, float] = {}       # 「AI の手」の確率（_state のたびに作り直す）
        self._hint_top: int | None = None
        self._hint_on_board = False
        self.cond = threading.Condition()
        self.lock = threading.Lock()

    @property
    def game(self) -> Game | None:
        return self.app.games.get(self.gid)

    def bump(self):
        with self.cond:
            self.ver += 1
            self.cond.notify_all()

    def wait(self, ver: int, timeout: float) -> int:
        with self.cond:
            self.cond.wait_for(lambda: self.ver != ver, timeout)
            return self.ver

    def _tok(self, actions: list[int]) -> str:
        t = f"{self.ver}-{len(self.tokens)}"
        self.tokens[t] = actions
        return t

    # ---- 入力（ProcessInput.php） ----------------------------------------------------------------
    def input(self, mode: int, card_id: str, button: str) -> str:
        with self.lock:
            r = self._input(mode, card_id, button)
            if r == "OK":
                self.tokens = {}
        self.bump()
        return r

    def _input(self, mode: int, card_id: str, button: str) -> str:
        g = self.game
        if g is None:
            return "Invalid: no game"
        if getattr(g, "spectate", False) and mode not in REMATCH_MODES and mode != CONCEDE_MODE:   # 観戦（play/spectate.py）
            from .spectate import bridge_input
            return bridge_input(self, g, mode)
        if mode in UNDO_MODES:
            self.multi = None
            return "OK" if g.undo() is None else "Invalid: nothing to undo"
        if mode == CONCEDE_MODE:
            r = g.concede()
            self.app.after_move(g)
            return "OK" if r is None else f"Invalid: {r}"
        if mode in REMATCH_MODES:
            self.multi = None
            r = self.app.rematch(self.gid)
            return "OK" if r is None else f"Invalid: {r}"
        if mode == HINT_MODE:
            _, err = g.hint(self.app.probs_for(g))
            return "OK" if err is None else f"Invalid: {err}"
        if mode == AUTO_HINT_MODE:
            auto = self.app.auto_hint
            (auto.discard if self.gid in auto else auto.add)(self.gid)
            return "OK"
        if mode == EVAL_MODE:
            _, err = g.evaluate(self.app.value_for(g))
            return "OK" if err is None else f"Invalid: {err}"
        d, mine, _ = g.raw()
        if not mine:
            return "Invalid: not your turn"
        legal = {x["index"]: x["action"] for x in d["legal"]}
        if mode == 101 and d["phase"] != "B":
            mode = 99   # Pass Block and Reactions はブロックの段だけ（Talishar と同じ）。ほかではただのパス
        if mode in PASS_MODES:
            if self.multi is not None:   # 窓を閉じる（Talishar の窓のパス）
                self.multi = None
                return "OK"
            p = next((i for i, a in legal.items() if a.get("t") in ("pass", "ok")), None)
            if p is None:
                return "Invalid: cannot pass now"
            r = self._act(g, p, d)
            if mode == 101 and r == "OK":   # Pass Block and Reactions: 同じチェーンリンクの防御側のリアクションの段も飛ばす
                link = (d["turn"], d["main"], len(d["snapshot"].get("past_links") or []))
                for _ in range(20):
                    d2, mine2, _ = g.raw()
                    if not mine2 or d2["phase"] != "D" or \
                            (d2["turn"], d2["main"], len(d2["snapshot"].get("past_links") or [])) != link:
                        break
                    p2 = next((x["index"] for x in d2["legal"] if x["action"].get("t") == "pass"), None)
                    if p2 is None or self._act(g, p2, d2) != "OK":
                        break
            return r
        tok = card_id if mode != MODE_BUTTON else (button or card_id)
        acts = self.tokens.get(tok)
        if acts is None:
            return "Invalid: stale input"
        acts = [a for a in acts if a in legal]
        if not acts:
            return "Invalid: stale input"
        if len(acts) > 1:   # 同じ場所に 2 つ以上の手（例: Ally の攻撃と能力）: 窓で聞く
            self.multi = acts
            return "OK"
        self.multi = None
        return self._act(g, acts[0], d)

    def _act(self, g: Game, a: int, d: dict) -> str:
        self.tokens = {}   # 打ったら前の札は使えない（二度押しで同じ手がもう 1 回通らないように）
        r = g.act(a, d["decisions"])
        self.app.after_move(g)
        return "OK" if r is None else f"Invalid: {r}"

    # ---- 状態（GetUpdateSSE.php） ------------------------------------------------------------------
    def state(self, initial: bool = False) -> dict:
        with self.lock:
            return self._state(initial)

    def _state(self, initial: bool) -> dict:
        g = self.game
        self.tokens = {}
        if g is None:
            return {"error": "Game no longer exists"}
        d, mine, obs = g.raw()
        s = d["snapshot"]
        legal = d["legal"] if mine else []
        if self.multi is not None and not all(any(x["index"] == a for x in legal) for a in self.multi):
            self.multi = None

        # 「AI の手」: 人の番で、出していれば（または毎回の設定なら）方策の上位の手。一番の手の札は青く光らせ、札に確率を出す
        auto = self.gid in self.app.auto_hint
        hint = None
        if mine and g.over is None and self.app.probs_for(g) is not None:
            hint = g.current_hint()
            if hint is None and auto:
                try:
                    hint, _ = g.hint(self.app.probs_for(g), log=False)
                except Exception:   # 方策の失敗で画面の流れ（SSE）を切らない。案内を出さないだけにする
                    hint = None
        self._hint_p = {h["index"]: h["p"] for h in hint} if hint else {}
        self._hint_top = hint[0]["index"] if hint else None

        # 盤面の場所ごとに手をまとめる。場所: ("hand", i) ("ars",) ("char", i) ("item", i) ("ally", i) ("grave", i) ("pitch", i)
        me, op = s["p1"], s["p2"]
        at: dict[tuple, list[int]] = {}
        popup_cards: list[tuple[str, list[int], str]] = []   # (カード, 手, 区別の文字)
        popup_buttons: list[tuple[str, int]] = []
        pass_idx = None
        for x in legal:
            i, a = x["index"], x["action"]
            t, c = a.get("t"), a.get("card", "")
            places = []
            if t in ("pass", "ok"):
                pass_idx = i
                continue
            if (t in ("play", "pitch", "block", "arsenal") and a.get("from", "hand") == "hand") and t != "ability":
                places = [("hand", k) for k, h in enumerate(me["hand"]) if h == c]
            if t == "play" and a.get("from") == "arsenal":
                places = [("ars",)]
            elif t == "play" and a.get("from") == "grave":
                places = [("grave", k) for k, h in enumerate(me["grave"]) if h == c and not d["grave_down"][HUMAN][k]][:1]   # エンジンは最初の表向きの同名カードを使う
            elif t in ("ability", "block") and (a.get("zone") == "char" or a.get("from") == "char"):
                places = [("char", k) for k, e in enumerate(me["char"]) if e[0] == c][:1]
            elif t == "item":
                places = [("item", k) for k, h in enumerate(me["items"]) if h == c]
            elif t == "ally":
                places = [("ally", int(a.get("slot", 0)))]
            elif t == "bottom":
                places = [("pitch", k) for k, h in enumerate(me["pitch"]) if h == c]
            if places:
                for p in places:
                    at.setdefault(p, []).append(i)
            elif t == "choose":
                hid = hidden_top(i) or (a.get("zone") == "theirarsenal" and not (obs is not None and _obs_val(obs, "op.arsenal_up")))
                cn = BACK if hid else (c or BACK)   # 裏向きの山札の一番上・相手の裏向きのアーセナルは伏せる
                popup_cards.append((cn, [i], a.get("zone", "")))
            else:
                popup_buttons.append((action_label(a, d["phase"], i), i))

        on_board = [a for v in at.values() for a in v] + [a for _, acts, _ in popup_cards for a in acts]
        self._hint_on_board = self.multi is None and self._hint_top is not None and self._hint_top in on_board

        def card(cid, ctrl, where=None, **kw):
            o = {"cardNumber": cid or BACK, "controller": ctrl, **kw}
            acts = at.get(where) if where is not None and mine and self.multi is None else None
            if acts:
                o["action"] = {"hand": MODE_HAND, "ars": MODE_ARS, "char": MODE_EQUIP, "item": MODE_ITEM, "ally": MODE_ALLY,
                               "grave": MODE_EQUIP, "pitch": MODE_PITCHZONE}[where[0]]
                o["actionDataOverride"] = self._tok(acts)
                o["borderColor"] = "8" if d["phase"] in ("P", "B", "ARS") else "6"
                self._mark(o, acts)
            return o

        out: dict = {"playerID": 1, "otherPlayer": 2}
        tbl = {k: v for k, v in _card_table().items()}
        for p, pre, pl in ((HUMAN, "player", me), (AI, "opponent", op)):
            ctrl = p + 1
            mine_side = p == HUMAN
            if mine_side:
                out["playerHand"] = [card(c, ctrl, ("hand", k)) for k, c in enumerate(pl["hand"])]
            else:
                out["opponentHand"] = [{"cardNumber": BACK, "controller": ctrl}] * len(pl["hand"])
            out[f"{pre}Health"] = pl["life"]
            out[f"{pre}AP"] = s.get("ap", 0) if s.get("main") == ctrl else 0
            out[f"{pre}DeckCount"] = len(pl["deck"])
            out[f"{pre}DeckCard"] = {"cardNumber": BACK}
            out[f"{pre}CardBack"] = {"cardNumber": BACK}
            gdn = d["grave_down"][p]   # 裏向き（公開情報）は灰色で出す
            out[f"{pre}Discard"] = [card(c, ctrl, ("grave", k) if mine_side else None, **({"overlay": 1} if gdn[k] else {}))
                                    for k, c in enumerate(pl["grave"])]
            out[f"{pre}Pitch"] = [card(c, ctrl, ("pitch", k) if mine_side else None) for k, c in enumerate(pl["pitch"])]
            out[f"{pre}PitchCount"] = pl.get("resources", 0)
            out[f"{pre}Banish"] = [card(c, ctrl) for c in pl["banish"]]
            if pl["arsenal"]:
                up = mine_side or (obs is not None and _obs_val(obs, "op.arsenal_up"))
                me_up = obs is not None and _obs_val(obs, "me.arsenal_up")
                out[f"{pre}Arse"] = [card(pl["arsenal"][0], ctrl, ("ars",), facing="UP" if me_up else "DOWN") if mine_side
                                     else ({"cardNumber": pl["arsenal"][0], "controller": ctrl, "facing": "UP"} if up
                                           else {"cardNumber": BACK, "controller": ctrl, "facing": "DOWN"})]
            else:
                out[f"{pre}Arse"] = []
            eq = []
            for k, (c, st, dc, tp) in enumerate(pl["char"]):
                info = tbl.get(c, {})
                if k == 0:
                    eq.append(card(c, ctrl, ("char", k) if mine_side else None, slot="Hero", type="C", tapped=int(tp)))
                    continue
                if info.get("type") == "W":   # 武器（Levia の Hexagore など）は左手の武器の枠（Talishar の画面の LWep）
                    eq.append(card(c, ctrl, ("char", k) if mine_side else None, slot="LWep", type="W",
                                   tapped=int(tp), overlay=1 if st != 2 else 0))
                    continue
                slot = SLOT.get(info.get("subtype", ""), "Head")
                eq.append(card(c, ctrl, ("char", k) if mine_side else None, slot=slot, type="E", defCounters=int(dc),
                               tapped=int(tp), overlay=1 if st != 2 else 0))
            out[f"{pre}Equipment"] = eq
            out[f"{pre}Allies"] = [card(c, ctrl, ("ally", k) if mine_side else None, lifeCounters=int(lf), type="A",
                                        tapped=int(tp), overlay=1 if st != 2 else 0)
                                   for k, (c, st, lf, tp) in enumerate(pl.get("ally_state", []))]
            out[f"{pre}Items"] = [card(c, ctrl, ("item", k) if mine_side else None, type="T") for k, c in enumerate(pl["items"])]
            out[f"{pre}Auras"] = [card(c, ctrl, type="T") for c in pl["auras"]]
            out[f"{pre}Permanents"] = []
            out[f"{pre}Effects"] = []
            out[f"{pre}SoulCount"] = 0

        # コンバットチェーン（攻撃・防御の合計は人の番の観測から。AI の番の途中は画面を出さない）
        ch = s.get("chain") or []
        if ch:
            att = int(s.get("main", 1))
            owners = s.get("chain_owner") or []
            # chain_owner[k] は chain[k] の持ち主（engine/src/snapshot.rs）。無ければ守る側
            # 最後の 1 枚は chain_owner に無い（snapshot.rs）: 人の番の観測の chain.attacker_extra（攻撃側の札の枚数）から決める
            reacts = []
            for k, c in enumerate(ch[1:]):
                if k + 1 < len(owners):
                    ctl = int(owners[k + 1])
                else:
                    ctl = 3 - att
                    idx = _card_table().get(c, {}).get("index")
                    if obs is not None and idx is not None:
                        n_att = int(obs[_LAYOUT_OFF["chain.attacker_extra"] + idx - 1]) if idx >= 1 else 0
                        seen = sum(1 for r in reacts if r["cardNumber"] == c and r["controller"] == att)
                        if n_att > seen:
                            ctl = att
                reacts.append({"cardNumber": c, "controller": ctl})
            tgt = _obs_onehot(obs, "chain.target", 25)
            dside = op if att == 1 else me
            if tgt > 0 and tgt - 1 < len(dside.get("allies", [])):
                target = card_name(dside["allies"][tgt - 1])
            else:
                target = card_name(dside["hero"])
            out["activeChainLink"] = {"attackingCard": {"cardNumber": ch[0], "controller": att}, "reactions": reacts,
                                      "totalPower": _obs_val(obs, "chain.power"), "totalDefense": _obs_val(obs, "chain.defense"),
                                      "goAgain": bool(_obs_val(obs, "chain.go_again")), "attackTarget": target,
                                      "damagePrevention": "0"}
        else:
            out["activeChainLink"] = {"attackingCard": {"cardNumber": "blank"}, "reactions": [], "totalPower": 0,
                                      "totalDefense": 0, "damagePrevention": "0"}
        # 解決したリンク（命中したかはエンジンの describe に無いので no-hit と出す。TODO: 命中を出す）
        out["combatChainLinks"] = [{"result": "no-hit", "isDraconic": False} for _ in (s.get("past_link_cards") or [])]
        # スタック（エンジンの layers は Talishar と同じ名前。一番上が先）
        names = s.get("layers") or []
        lc = s.get("layer_cards") or []
        lp = s.get("layer_players") or []
        stack = []
        for k, nm in enumerate(names):
            c = nm if nm and nm.islower() else (lc[k] if k < len(lc) and lc[k] else nm)
            stack.append({"cardNumber": c, "controller": int(lp[k]) if k < len(lp) else int(s.get("main", 1))})
        n = len(stack)
        out["layerDisplay"] = {"target": "", "layerContents": stack[::-1],
                               "reorderableLayers": [{"card": c, "layerID": n - 1 - k, "isReorderable": False}
                                                     for k, c in enumerate(stack[::-1])]}
        code = d["phase"]
        tp = TYPE_TO_PLAY.get(code, "a card")
        over = g.over is not None
        out["turnPhase"] = {"turnPhase": "OVER" if over else code,
                            "caption": "Choose " + tp if (mine or over) else "Your opponent is choosing " + tp}
        if names:
            out["turnPhase"]["layer"] = names[0]
        out["turnNo"] = d["turn"] + 1
        out["turnPlayer"] = int(s.get("main", 1))
        out["amIActivePlayer"] = int(s.get("main", 1)) == HUMAN + 1
        out["havePriority"] = mine
        out["canPassPhase"] = mine and pass_idx is not None
        out["preventPassPrompt"] = ""
        if mine and code == "ARS" and not me["arsenal"] and me["hand"]:
            out["preventPassPrompt"] = "Are you sure you want to skip arsenal?"
        help_text = ("Choose " + tp) if mine else "Waiting for other player to choose " + tp
        ctx = s.get("context", "-")
        if mine and ctx and ctx != "-" and code not in ("M", "B", "P", "INSTANT", "A", "D"):
            help_text += f"（{card_name(ctx) if ctx.islower() else ctx}）"
        btns = []
        if mine and code == "B" and pass_idx is not None:
            btns = [_button("Pass", 99), _button("Pass Block and Reactions", 101)]
        if over:
            r = g.over["result"]
            help_text = {1: "あなたの勝ち", -1: "AI の勝ち", 0: "引き分け"}[r]
        if mine and not over and self.app.probs_for(g) is not None:
            if hint:
                top = hint[0]
                help_text = help_text + ("　｜　AI: 青く光る札・札の数字 = 選ぶ確率" if self._hint_on_board else f"　｜　AI: ★ {top['label']}")
            elif not auto:
                btns = btns + [_button("AI の手", HINT_MODE)]
            btns = btns + [_button("毎回を止める" if auto else "AI の手を毎回", AUTO_HINT_MODE)]
        if mine and not over and self.app.value_for(g) is not None:
            ev = g.current_eval()
            if ev:
                help_text = help_text + f"　｜　評価: あなたの見込み {ev['p'] * 100:.0f}%"
            else:
                btns = btns + [_button("局面の評価", EVAL_MODE)]
        out["playerPrompt"] = {"helpText": help_text, "buttons": btns}
        out["playerInputPopUp"] = self._popup(mine, d, popup_cards, popup_buttons, pass_idx)
        out["chatLog"] = self._log(g)
        lp_ = g.last_played
        if lp_ and lp_[2] == d["turn"] and lp_[3] == d["main"] and lp_[0]:
            out["lastPlayedCard"] = {"cardNumber": lp_[0], "controller": lp_[1] + 1}
        else:
            out["lastPlayedCard"] = {"cardNumber": BACK}
        out["lastUpdate"] = self.ver
        out.update(MyPlaymat=0, TheirPlaymat=0, chatEnabled=False, isPrivate=True, isReplay=False, landmarks=[],
                   newEvents={"eventArray": self._events(g)}, fullRematchAccepted=False)
        if initial:
            out["initialLoad"] = {"playerName": "Player 1", "opponentName": "AI " + str(g.meta.get("ckpt", "")),
                                  "isOpponentAI": True, "gameFormat": "cc"}
        if getattr(g, "spectate", False):   # 観戦: 両者の札を表向き、案内と操作を観戦用に（play/spectate.py）
            from .spectate import decorate
            decorate(self, g, d, out)
        return out

    def _events(self, g: Game) -> list[dict]:
        """一度だけ送るイベント。PEEK = 人が自分のデッキの上を知った（Compass など。画面は山札の上にそのカードを出す）。"""
        ev = []
        key = (id(g), g.peek_seq)
        if key != self.peek_sent:
            first = self.peek_sent is None or self.peek_sent[0] != id(g)
            self.peek_sent = key
            if g.peek_card and g.over is None and not (first and g.peek_seq == 0):
                ev.append({"eventType": "PEEK", "eventValue": f"1:{g.peek_card}"})
        return ev

    def _mark(self, o: dict, acts: list[int]):
        """札 o（その場所の手 acts）に「AI の手」の印を付ける: 一番の手なら青く光らせ、上位の手なら札に確率を出す。"""
        ps = [self._hint_p[a] for a in acts if a in self._hint_p]
        if not ps:
            return
        if self._hint_top in acts:
            o["borderColor"] = "1"
        if max(ps) >= 0.05:   # ほとんど選ばない手（5% 未満）には出さない（0% の札が並ぶと見づらい）
            o["label"] = f"{max(ps) * 100:.0f}%"   # スマホの幅でも切れないよう数字だけ（「AI 62%」は「AI…」に切れた）

    def _star(self, cap: str, acts: list[int]) -> str:
        ps = [self._hint_p[a] for a in acts if a in self._hint_p]
        if ps and max(ps) >= 0.05:
            cap = f"{cap}（AI {max(ps) * 100:.0f}%）"
        return ("★ " + cap) if self._hint_top in acts else cap

    def _popup(self, mine, d, cards, buttons, pass_idx) -> dict:
        if not mine:
            return {"active": False}
        if self.multi is not None:   # 同じ場所の 2 つ以上の手
            labs = {x["index"]: x["action"] for x in d["legal"]}
            return {"active": True, "popup": {"id": "BUTTONINPUT", "title": "Choose a button", "canClose": 1, "cards": []},
                    "buttons": [_button(self._star(action_label(labs[a], d["phase"], a), [a]), MODE_BUTTON, self._tok([a])) for a in self.multi
                                if a in labs]}
        if not cards and not buttons:
            return {"active": False}
        code = d["phase"]
        title = "Choose " + TYPE_TO_PLAY.get(code, "a card")
        ctx = d["snapshot"].get("context", "-")
        if ctx and ctx != "-":
            title += f"（{card_name(ctx) if ctx.islower() else ctx}）"
        zones = []
        for _, _, z in cards:
            if z not in zones:
                zones.append(z)
        multi_zone = len(zones) > 1
        if multi_zone:
            # 2 つ以上のゾーンから選ぶとき（Scooba の「墓地の黄色」など）: 自分のゾーンを先（左）に並べ、題にどこから何枚かを書き、
            # 札ごとに「自分の墓地: 名前」のボタンも出す（Talishar の画面の札には持ち主の印が出ないため）
            cards = sorted(cards, key=lambda x: (x[2].startswith("their"), zones.index(x[2])))
            parts = []
            for z in sorted(zones, key=lambda z: (z.startswith("their"), zones.index(z))):
                n = sum(1 for c in cards if c[2] == z)
                parts.append(f"{ZONE_JA.get(z, z)} {n} 枚")
            title += "　左から: " + "・".join(parts)
        pc = []
        extra = []
        for cn, acts, zone in cards:
            o = {"cardNumber": cn, "action": MODE_CHOOSE, "actionDataOverride": self._tok(acts)}
            self._mark(o, acts)
            if zone.startswith("their"):
                o["isOpponent"] = True
            pc.append(o)
            if multi_zone:
                nm = "裏向き" if cn == BACK else card_name(cn)
                extra.append(_button(f"{ZONE_JA.get(zone, zone)}: {nm}", MODE_BUTTON, self._tok(acts)))
        bt = extra + [_button(self._star(cap, [a]), MODE_BUTTON, self._tok([a])) for cap, a in buttons]
        pid = code if code in ("YESNO", "BUTTONINPUT") else "CHOOSEMULTIZONE"
        return {"active": True, "popup": {"id": pid, "title": title, "canClose": 0, "cards": pc}, "buttons": bt}

    @staticmethod
    def _log(g: Game) -> str:
        out = []
        for line in g.log[-200:]:
            e = html.escape(line)
            if line.startswith("AI"):
                out.append(f"<span style='color:{RED};'>{e}</span>")
            elif line.startswith("あなた"):
                out.append(f"<span style='color:{BLUE};'>{e}</span>")
            else:
                out.append(f"<b>{e}</b>")
        return "<br>".join(out)


_TABLE = None


def _card_table() -> dict:
    global _TABLE
    if _TABLE is None:
        import gravy_py
        _TABLE = {c["id"]: c for c in gravy_py.gravy_card_table() if c["id"]}
    return _TABLE
