"""観戦: AI どうしの 1 局を Talishar の画面で見る（両方の席を AI が打ち、一定の間隔で自動で進める）。

- 下の席（席 0、画面の手前）と上の席（席 1）のどちらも AI。人は打たない。両者の手札・アーセナルを表向きで見せる。
- AI が見るのは自分の席の観測とマスクだけ（人と対戦するときと同じ）。観戦者に見せる全部の情報は AI に渡さない。
- 「見込み」は価値ネットに本物の局面（隠れ札も含む cobs）を渡した値（学習の critic と同じ入力。観戦者はすべて見えているため）。
- 対局の記録・結果は残さない（集計に入れない。学習にも入れない）。
- 画面の操作: 一時停止・再開、1 手進める（一時停止中）、速さ。進めるのは play/server.py の App が持つ 1 本のスレッド。
  画面が 2 分読まれていなければ止める（見ていない対局で CPU を使わない）。
"""
from __future__ import annotations

import html
import threading
import time

import numpy as np

from .game import AI, HUMAN, Game, action_label, card_name

PAUSE_MODE = 99903   # こちらだけの番号（Talishar に無い）: 一時停止・再開
STEP_MODE = 99904    # 1 手進める（一時停止中）
SPEED_MODE = 99905   # 速さを切り替える
SPEEDS = [("ゆっくり", 2.0), ("ふつう", 0.9), ("速い", 0.3), ("最速", 0.05)]   # 手と手の間（秒）。パスはこの 1/4
IDLE_SEC = 120.0     # 画面がこの秒数読まれていなければ止める
SEAT_JA = {HUMAN: "下の AI", AI: "上の AI"}
BLUE, RED = "#4fa3ff", "#ff6b6b"


class SpectateGame(Game):
    """AI どうしの 1 局。agents = (下の席の AI, 上の席の AI)。それぞれ Game の agent と同じ形（None なら無作為）。"""

    spectate = True

    def __init__(self, deck0: str, deck1: str, first0: bool, agents, seed: int = 0, meta: dict | None = None, value=None):
        self.agents = tuple(agents)
        self.value_fn = value
        self.paused = False
        self.speed = 1
        self.next_at = 0.0
        self.seen = time.time()
        self.p0 = None     # 下の AI の見込み（0..1）。価値ネットが無ければ None
        super().__init__(deck0, deck1, first0, agent=self.agents[0], seed=seed, meta=dict(meta or {}, spectate=True))
        self._update_value()

    # 人の席の処理は使わない
    def _run_ai(self, limit: int = 5000):
        pass

    def _refresh_known(self, event: bool = True):
        pass

    def _turn_header(self, d):
        key = (d["turn"], d["main"])
        if key != self._last_turn:
            self._last_turn = key
            self.log.append(f"── ラウンド {d['turn'] + 1}・{SEAT_JA[d['main']]} のターン"
                            f"（ライフ 下 {d['life'][0]} / 上 {d['life'][1]}）")

    def _update_value(self):
        if self.value_fn is None or self.over is not None:
            return
        try:
            v = float(np.asarray(self.value_fn(self.env.obs.copy(), self.env.cobs.copy()), np.float64).reshape(-1)[0])
        except Exception:   # noqa: BLE001  見込みが出せなくても観戦は止めない
            self.p0 = None
            return
        seat = int(self.env.seat[0])
        self.p0 = (v + 1) / 2 if seat == HUMAN else (1 - v) / 2

    def auto_step(self) -> str | None:
        """手番の席の AI で 1 手進める。打った手の種類（"pass" など）を返す。終局していれば None。"""
        with self.lock:
            if self.over is not None:
                return None
            d = self._desc()
            seat = int(self.env.seat[0])
            self.agent = self.agents[seat]
            a = self._ai_pick()
            if not self.env.mask[0, a]:
                raise RuntimeError(f"{SEAT_JA[seat]}が非合法な手 {a} を選んだ")
            act = next((x["action"] for x in d["legal"] if x["index"] == a), {"t": "?"})
            self._turn_header(d)
            self.log.append(f"{SEAT_JA[seat]}: {action_label(act, d['phase'], a)}")
            if act.get("t") in ("play", "ability", "item", "ally"):
                self.last_played = (act.get("card", ""), seat, d["turn"], d["main"])
            self.env.step(np.array([a], np.int64))
            if self.env.done[0]:
                r = int(self.env.result[0])
                self.final = d
                self.over = {"result": r, "rounds": int(self.env.last_turns()[0]), "decisions": int(self.env.ep_len[0])}
                self.log.append("── 終局: " + {1: "下の AI の勝ち", -1: "上の AI の勝ち", 0: "引き分け"}[r])
                self.p0 = {1: 1.0, -1: 0.0, 0: 0.5}[r]
            else:
                self._update_value()
            return act.get("t", "?")

    def act(self, a: int, decisions: int | None = None) -> str | None:
        return "観戦中（打てない）"

    def undo(self) -> str | None:
        return "観戦中は戻せない"

    def hint(self, probs, k: int = 3, log: bool = True):
        return None, "観戦中"

    def evaluate(self, value, k: int = 32):
        return None, "観戦中"

    def concede(self) -> str | None:
        """観戦をやめる（引き分けとして終える。結果は残さない）。"""
        with self.lock:
            if self.over is not None:
                return "対局は終わっている"
            self.final = self._desc()
            self.over = {"result": 0, "rounds": self.final["turn"] + 1, "decisions": self.final["decisions"], "stopped": True}
            self.log.append("── 観戦をやめた")
            return None

    def raw(self):
        with self.lock:   # 進めるスレッドが env を変えている間に読まない
            d = self.final if self.over is not None else self._desc()
            self.shown_seat = int(self.env.seat[0])
        return d, False, None   # 人の番は無い（画面に打つ手を出さない）

    def decisions(self) -> int:
        with self.lock:
            return int(self._desc()["decisions"])

    def view(self) -> dict:
        v = super().view()
        with self.lock:
            d = self.final if self.over is not None else self._desc()
            op = d["snapshot"]["p2"]
            v["op"]["hand"] = [{"id": c, "name": card_name(c)} for c in op.get("hand", [])]
            v["op"]["arsenal"] = [{"id": c, "name": card_name(c)} for c in op.get("arsenal", [])]
            v["op"]["arsenal_down"] = 0
            v["my_turn"], v["legal"], v["hint"], v["eval"] = False, [], None, None
            v["spectate"] = {"paused": self.paused, "speed": SPEEDS[self.speed][0], "p0": self.p0}
            self.seen = time.time()
        return v

    # ---- 画面の操作 ----
    def control(self, mode: int) -> str | None:
        """一時停止・1 手・速さ。エラーなら説明を返す。"""
        self.seen = time.time()
        if mode == PAUSE_MODE:
            self.paused = not self.paused
            self.next_at = 0.0
            return None
        if mode == SPEED_MODE:
            self.speed = (self.speed + 1) % len(SPEEDS)
            return None
        if mode == STEP_MODE:
            if not self.paused:
                return "一時停止中だけ"
            try:
                return None if self.auto_step() is not None else "対局は終わっている"
            except Exception as e:   # noqa: BLE001  AI の失敗で画面の接続を切らない
                return f"1 手進められなかった: {type(e).__name__}: {e}"
        return "観戦中（打てない）"

    def delay(self, kind: str | None) -> float:
        s = SPEEDS[self.speed][1]
        return s / 4 if kind in ("pass", "ok") else s


# ---- 進めるスレッド ----------------------------------------------------------------------------------
def ensure_runner(app):
    """App に観戦を進めるスレッドを 1 本だけ立てる。"""
    with app.lock:
        if getattr(app, "_spectate_runner", None) is not None:
            return
        t = threading.Thread(target=_run, args=(app,), daemon=True, name="spectate")
        app._spectate_runner = t
    t.start()


def _run(app):
    while True:
        try:
            _run_once(app)
        except Exception as e:   # noqa: BLE001  予期しない失敗でもスレッドは止めない（止まるとそれ以降の観戦がすべて止まる）
            print(f"観戦のスレッド: {type(e).__name__}: {e}", flush=True)
            time.sleep(1.0)


def _run_once(app):
    moved = False
    now = time.time()
    for gid, g in list(app.games.items()):
        if not isinstance(g, SpectateGame) or g.paused or g.over is not None:
            continue
        if now - g.seen > IDLE_SEC:
            g.paused = True
            b = app.bridges.get(gid)
            if b is not None:
                b.bump()
            continue
        if now < g.next_at:
            continue
        try:
            kind = g.auto_step()
        except Exception as e:   # noqa: BLE001  1 局の失敗でほかの局を止めない
            g.paused = True
            g.log.append(f"（観戦を止めた: {type(e).__name__}: {e}）")
            kind = None
        g.next_at = time.time() + g.delay(kind)
        moved = True
        b = app.bridges.get(gid)
        if b is not None:
            b.bump()
    if not moved:
        time.sleep(0.05)


# ---- Talishar の画面（play/talishar.py の Bridge から呼ぶ） --------------------------------------------
def bridge_input(bridge, g: SpectateGame, mode: int) -> str:
    err = g.control(mode)
    return "OK" if err is None else f"Invalid: {err}"


def decorate(bridge, g: SpectateGame, d: dict, out: dict):
    """観戦の画面: 上の席の手札・アーセナルを表向きにし、案内と操作のボタン・ログの色を観戦用にする。"""
    g.seen = time.time()
    s = d["snapshot"]
    op = s["p2"]
    out["opponentHand"] = [{"cardNumber": c, "controller": 2} for c in op.get("hand", [])]
    if op.get("arsenal"):
        out["opponentArse"] = [{"cardNumber": op["arsenal"][0], "controller": 2, "facing": "UP"}]
    me = s["p1"]
    if me.get("arsenal"):
        out["playerArse"] = [{"cardNumber": me["arsenal"][0], "controller": 1, "facing": "UP"}]
    over = g.over is not None
    if over:
        txt = "観戦をやめた" if g.over.get("stopped") else {1: "下の AI の勝ち", -1: "上の AI の勝ち", 0: "引き分け"}[g.over["result"]]
    else:
        who = SEAT_JA[getattr(g, "shown_seat", HUMAN)]
        txt = f"観戦中: {who} の番・" + ("一時停止" if g.paused else f"速さ {SPEEDS[g.speed][0]}")
    if g.p0 is not None and not over:
        txt += f"　｜　下の AI の見込み {g.p0 * 100:.0f}%"
    labels = g.meta.get("labels") or {}
    if labels:
        txt += f"　｜　下 {labels.get('0', '')}・上 {labels.get('1', '')}"
    btns = []
    if not over:
        btns.append(_btn("再開" if g.paused else "一時停止", PAUSE_MODE))
        if g.paused:
            btns.append(_btn("1 手進める", STEP_MODE))
        btns.append(_btn(f"速さ: {SPEEDS[g.speed][0]}", SPEED_MODE))
    out["playerPrompt"] = {"helpText": txt, "buttons": btns}
    out["playerInputPopUp"] = {"active": False}
    out["turnPhase"]["caption"] = "観戦中" if not over else txt
    out["chatLog"] = _log(g)
    if "initialLoad" in out:
        out["initialLoad"].update(playerName="下の AI " + labels.get("0", ""), opponentName="上の AI " + labels.get("1", ""))


def _btn(caption: str, mode: int) -> dict:
    return {"caption": caption, "mode": mode, "buttonInput": "0", "prompt": ""}


def _log(g: Game) -> str:
    out = []
    for line in g.log[-200:]:
        e = html.escape(line)
        if line.startswith(SEAT_JA[HUMAN]):
            out.append(f"<span style='color:{BLUE};'>{e}</span>")
        elif line.startswith(SEAT_JA[AI]):
            out.append(f"<span style='color:{RED};'>{e}</span>")
        else:
            out.append(f"<b>{e}</b>")
    return "<br>".join(out)
