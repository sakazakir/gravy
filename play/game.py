"""人（席 0）と AI（席 1）の 1 局。エンジンは gravy_py.GravyVecEnv（1 局だけ）をそのまま使う。

- 判断点はエンジンと同じ（= Talishar と 1:1）。合法手が 1 つの判断点は VecEnv の step が自動で進める。
- AI が見るのはエンジンの観測（env.obs、手番の席から見たもの）とマスクだけ。人の手札などの隠れ情報は渡さない。
  先読みする AI（--lookahead、lookahead/picker.py）は局面を受け取るが、人の隠れ札は determinize で引き直した世界でしか打たない。
- 人に見せるのは公開情報と人自身の札だけ（相手の手札・山札の中身・裏向きのアーセナルは数か「裏向き」だけ）。
  AI の手の記録も、裏向きの札（アーセナルに置いた札、デッキの下へ入れた札、手札・山札から選んだ札）は名前を伏せる。
- 対局の記録は学習に入れない（CLAUDE.md）。結果の集計（勝ち負け）だけを残す。
"""
from __future__ import annotations

import json
import os
import sys
import threading
import time

import numpy as np

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
_PYENV = os.path.join(ROOT, "pyenv")
if _PYENV not in sys.path:
    sys.path.insert(0, _PYENV)
import gravy_py  # noqa: E402

HUMAN, AI = 0, 1
MAX_DECISIONS = 100_000   # 打ち切りは実質なし（Talishar と同じ。学習の 30 ラウンドの上限はここでは使わない）

_TABLE = {c["id"]: c for c in gravy_py.gravy_card_table() if c["id"]}
_LAYOUT_OFF = {}
_o = 0
for _name, _n, _mx in gravy_py.gravy_obs_layout():
    _LAYOUT_OFF[_name] = _o
    _o += _n
OP_ARSENAL_UP = _LAYOUT_OFF["op.arsenal_up"]
# 人（席 0）が知っている自分のデッキの上（Compass・Chart で見た、公開された）。観測の one-hot の番号 = カードの番号
KNOWN_TOP = [(_LAYOUT_OFF[f"me.known_deck_top{k}"], _n) for k, (_nm, _n, _mx) in enumerate(
    [x for x in gravy_py.gravy_obs_layout() if x[0].startswith("me.known_deck_top")])]
_CARD_IDS = [c["id"] for c in gravy_py.gravy_card_table()]
COMPASS = "compass_of_sunken_depths"

ZONE_JA = {"hand": "手札", "arsenal": "アーセナル", "grave": "墓地", "char": "装備", "myhand": "自分の手札",
           "mydeck": "自分の山札", "mygrave": "自分の墓地", "theirgrave": "相手の墓地", "myitems": "自分のアイテム",
           "theiritems": "相手のアイテム", "myally": "自分の Ally", "theirally": "相手の Ally", "theirchar": "相手のヒーロー",
           "effect": "効果", "myarsenal": "自分のアーセナル", "theirarsenal": "相手のアーセナル"}
PASS_JA = {"M": "パス（ターンを終える方へ進む）", "B": "ブロックを終える", "INSTANT": "パス（優先権を渡す）",
           "ARS": "アーセナルに置かない", "A": "パス", "D": "パス", "OK": "OK"}
# AI の手で名前を伏せる種類（裏向きの札）
_HIDDEN_KINDS = {"arsenal", "bottom", "opt"}
_HIDDEN_ZONES = {"myhand", "mydeck", "myarsenal"}   # エンジンの zone_name（snapshot.rs）の綴り


def hidden_top(idx: int) -> bool:
    """裏向きの「山札の一番上」を選ぶ手か（エンジンの正規化入力は照合用に本当の札の名前を入れるので、名前を伏せる）。"""
    return gravy_py.gravy_action_name(idx).endswith("(top)")


def card_name(cid) -> str:
    if not cid:
        return "?"
    c = _TABLE.get(cid)
    if c:
        col = {1: "赤", 2: "黄", 3: "青"}.get(c.get("pitch"), "")
        return c["name"] + (f"（{col}）" if col else "")
    return str(cid).replace("_", " ")


def zone_ja(z: str, ai: bool = False) -> str:
    """ゾーンの名前。ai=True なら AI の手の説明（自分 = AI、相手 = あなた）。"""
    j = ZONE_JA.get(z, z)
    return j.replace("自分の", "AI の").replace("相手の", "あなたの") if ai else j


def action_label(a: dict, phase: str, idx: int, ai: bool = False) -> str:
    """合法手 1 つの説明（日本語）。a はエンジンの正規化入力（describe の legal[].action）。"""
    t = a.get("t", "?")
    c = card_name(a.get("card")) if a.get("card") else ""
    if t == "pass":
        return PASS_JA.get(phase, "パス")
    if t == "ok":
        return "OK"
    if t == "play":
        src = {"hand": "", "arsenal": "（アーセナルから）", "grave": "（墓地から）"}.get(a.get("from"), "")
        return f"プレイ: {c}{src}"
    if t == "pitch":
        return f"ピッチ: {c}"
    if t == "block":
        return f"ブロック: {c}" + ("（装備）" if a.get("from") == "char" else "")
    if t == "ability":
        return f"起動: {c}"
    if t == "item":
        return f"アイテムを起動: {c}"
    if t == "ally":
        return f"Ally を使う: {c}（{int(a.get('slot', 0)) + 1} 番目）"
    if t == "arsenal":
        return f"アーセナルに置く: {c}"
    if t == "bottom":
        return f"山札の下へ: {c}"
    if t == "yes":
        return "はい"
    if t == "no":
        return "いいえ"
    if t == "choose":
        z = a.get("zone", "")
        if hidden_top(idx):
            return f"選ぶ: {zone_ja('mydeck', ai)}の一番上（裏向き）"
        slot = f"・{int(a['slot']) + 1} 番目" if "slot" in a else ""
        return f"選ぶ: {c}（{zone_ja(z, ai)}{slot}）"
    if t == "button":
        return {"Attack": "攻撃として使う", "Ability": "起動型能力として使う", "Instant": "インスタントとして使う",
                "Mine": "自分の誘発から", "Theirs": "相手の誘発から"}.get(a.get("label"), str(a.get("label")))
    if t == "order":
        return "この順に解決: " + " → ".join(card_name(x) for x in a.get("cards", []))
    rest = {k: v for k, v in a.items() if k != "t"}
    return f"{t} {json.dumps(rest, ensure_ascii=False)}" if rest else t


def ai_action_text(a: dict, phase: str, idx: int) -> str:
    """AI の手の記録用の説明。裏向きの札は名前を伏せる。"""
    t = a.get("t", "?")
    if t in _HIDDEN_KINDS or (t == "choose" and a.get("zone") in _HIDDEN_ZONES):
        return {"arsenal": "アーセナルに札を 1 枚置いた", "bottom": "札を山札の下へ入れた"}.get(t, "非公開の札を選んだ")
    return action_label(a, phase, idx, ai=True)


class Game:
    """1 局。agent(obs (1,OBS) u8, mask (1,A) u8) -> 行動の番号。agent が None なら AI は無作為。"""

    def __init__(self, human_deck: str, ai_deck: str, human_first: bool, agent=None, seed: int = 0, meta: dict | None = None):
        self.lock = threading.Lock()
        self.agent = agent
        self.meta = dict(meta or {})
        self.meta.update(human_first=bool(human_first), started=time.time())
        want = HUMAN if human_first else AI
        env = None
        for s in range(seed, seed + 256):   # 先攻は局の種で決まるので、望む先攻になる種を探す
            env = gravy_py.GravyVecEnv(1, 1, s, decks=[human_deck, ai_deck], max_decisions=MAX_DECISIONS)
            if int(env.first[0]) == want:
                break
        assert env is not None and int(env.first[0]) == want, "先攻を決められなかった"
        self.env = env
        self.rng = np.random.default_rng(seed)   # 無作為の AI（チェックポイントなし）用。テストを再現できるように
        self.log: list[str] = []
        self.undo_stack: list[tuple[bytes, int, tuple | None]] = []
        self.undos = 0
        self.hints = 0            # 「AI の手」を見た回数（集計で分ける）
        self.last_hint = None     # (判断点の番号, [{"index", "label", "p"}]) いまの局面で見たもの
        self.evals = 0            # 「局面の評価」を見た回数（集計で分ける）
        self.last_eval = None     # (判断点の番号, {"p": 見込み, "lo", "hi", "k"})
        self.over = None          # 終局後: {"result": +1 人の勝ち / -1 AI の勝ち / 0, "rounds": ...}
        self.final = None         # 終局の直前の局面（VecEnv は終局で次の局を始めるため）
        self._last_turn = None
        self.last_played = None   # (カード, 席, ラウンド, ターンの持ち主)
        self.known_top: list[str] = []   # 人が知っている自分のデッキの上（上から）。人の番の観測から読む
        self.peek_seq = 0                # 知っている一番上が新しく分かった回数（Talishar の画面の PEEK の表示用）
        self.peek_card = ""
        self._peek_pending = False       # 人が Compass を起動した（同じカードをもう一度見たときも表示する）
        self._run_ai()
        self._refresh_known(event=False)

    # ---- 内部 ----
    def _desc(self) -> dict:
        # grave_down: 席ごとの墓地の各カードが裏向きか（describe が snapshot の grave と同じ並びで出す。公開情報）
        return json.loads(self.env.describe(0))

    def _turn_header(self, d):
        key = (d["turn"], d["main"])
        if key != self._last_turn:
            self._last_turn = key
            who = "あなた" if d["main"] == HUMAN else "AI"
            self.log.append(f"── ラウンド {d['turn'] + 1}・{who}のターン（ライフ あなた {d['life'][0]} / AI {d['life'][1]}）")

    def _step(self, a: int, d: dict, who: int):
        act = next((x["action"] for x in d["legal"] if x["index"] == a), {"t": "?"})
        self._turn_header(d)
        text = action_label(act, d["phase"], a) if who == HUMAN else ai_action_text(act, d["phase"], a)
        self.log.append(("あなた: " if who == HUMAN else "AI: ") + text)
        if who == HUMAN and act.get("t") == "ability" and act.get("card") == COMPASS:
            self._peek_pending = True
        if act.get("t") in ("play", "ability", "item", "ally"):   # Talishar の画面の「最後にプレイしたカード」（公開の手だけ）
            self.last_played = (act.get("card", ""), who, d["turn"], d["main"])
        self.env.step(np.array([a], np.int64))
        if self.env.done[0]:
            r = int(self.env.result[0])
            self.final = d
            self.over = {"result": r, "rounds": int(self.env.last_turns()[0]), "decisions": int(self.env.ep_len[0])}
            self.log.append("── 終局: " + {1: "あなたの勝ち", -1: "AI の勝ち", 0: "引き分け"}[r])

    def _refresh_known(self, event: bool = True):
        """人の番なら、人の観測から「知っている自分のデッキの上」を読む（人の番でないときは前の値のまま）。
        一番上が新しく分かったら（Compass を使った、など）記録に 1 行書き、PEEK の表示の番号を進める。"""
        if self.over is not None or int(self.env.seat[0]) != HUMAN:
            return
        o = self.env.obs[0]
        new = []
        for off, n in KNOWN_TOP:
            nz = np.flatnonzero(o[off:off + n])
            if not len(nz):
                break
            new.append(_CARD_IDS[int(nz[0])])
        if event and new and (self._peek_pending or not self.known_top or new[0] != self.known_top[0]):
            self.peek_seq += 1
            self.peek_card = new[0]
            self.log.append("あなたが知っているデッキの上: " + "、".join(card_name(c) for c in new))
        if event and new:
            self._peek_pending = False
        self.known_top = new

    def _ai_pick(self) -> int:
        mask = self.env.mask
        if self.agent is None:
            idx = np.flatnonzero(mask[0])
            return int(self.rng.choice(idx))
        if getattr(self.agent, "uses_env", False):   # 先読みする AI（lookahead/picker.py）: 局面そのものを渡す（env は変えない）
            return int(self.agent.pick_env(self.env))
        return int(self.agent(self.env.obs.copy(), mask.copy()))

    def _run_ai(self, limit: int = 5000):
        n = 0
        while self.over is None and int(self.env.seat[0]) == AI:
            d = self._desc()
            a = self._ai_pick()
            if not self.env.mask[0, a]:
                raise RuntimeError(f"AI が非合法な手 {a} を選んだ")
            self._step(a, d, AI)
            n += 1
            if n > limit:
                raise RuntimeError("AI の手が続きすぎる")

    # ---- 外から ----
    def act(self, a: int, decisions: int | None = None) -> str | None:
        """人の手を 1 つ進め、AI の手番を人の番か終局まで進める。エラーなら説明の文字列を返す。"""
        with self.lock:
            if self.over is not None:
                return "対局は終わっている"
            if int(self.env.seat[0]) != HUMAN:
                return "あなたの番ではない"
            d = self._desc()
            if decisions is not None and int(decisions) != int(d["decisions"]):
                return "画面が古い（もう一度読み込む）"
            if not (0 <= a < self.env.mask.shape[1]) or not self.env.mask[0, a]:
                return "その手は今は選べない"
            self.undo_stack.append((bytes(self.env.get_state()), len(self.log), self._last_turn))
            del self.undo_stack[:-200]
            self.last_hint = None
            self.last_eval = None
            self._step(a, d, HUMAN)
            self._run_ai()
            self._refresh_known()
            return None

    def undo(self) -> str | None:
        """人の直前の手の前へ戻す（間の AI の手も消える。AI はやり直しで別の手を選ぶことがある）。"""
        with self.lock:
            if self.over is not None and self.over.get("conceded"):
                return "投了した対局は戻せない"
            if not self.undo_stack:
                return "戻せる手がない"
            state, n, lt = self.undo_stack.pop()
            self.env.set_state(state)
            self.last_hint = None   # 判断点の番号が同じでも中身の違う局面になりうる
            self.last_eval = None
            del self.log[n:]
            self._last_turn = lt
            self.over, self.final = None, None
            self.undos += 1
            self.last_played = None
            self.log.append("（1 手戻した）")
            self._peek_pending = False
            self._refresh_known(event=False)
            return None

    def hint(self, probs, k: int = 3, log: bool = True) -> tuple[list | None, str | None]:
        """人の局面で、AI が人の席に座ったらどう打つか（方策の確率の上位 k 手）。probs(obs, mask) -> (1, A) の確率。
        AI に渡すのは人の席から見た観測とマスクだけ（AI 自身の手番と同じ入力。相手の隠れ情報は入らない）。"""
        with self.lock:
            if probs is None:
                return None, "AI のチェックポイントが無い（無作為の AI では出せない）"
            if self.over is not None:
                return None, "対局は終わっている"
            if int(self.env.seat[0]) != HUMAN:
                return None, "あなたの番ではない"
            d = self._desc()
            if self.last_hint is not None and self.last_hint[0] == d["decisions"]:
                return self.last_hint[1], None
            pr = np.asarray(probs(self.env.obs.copy(), self.env.mask.copy()))[0]
            acts = {x["index"]: x["action"] for x in d["legal"]}
            top = sorted(acts, key=lambda i: -float(pr[i]))[:k]
            out = [{"index": int(i), "label": action_label(acts[i], d["phase"], i), "p": round(float(pr[i]), 3)} for i in top]
            self.hints += 1
            self.last_hint = (d["decisions"], out)
            if log:   # 毎回自動で出すときは記録に書かない（記録が埋まるため）
                self.log.append("（AI なら: " + "、".join(f"{h['label']} {h['p'] * 100:.0f}%" for h in out) + "）")
            return out, None

    def evaluate(self, value, k: int = 32) -> tuple[dict | None, str | None]:
        """人の局面の AI の評価: 人の席から見て隠れ札（相手の手札・裏向きのアーセナル・山札の並び）を k 通りに決定化し
        （engine の determinize。既知情報は保つ。人の対局の状態は変えない）、価値ネットの平均を見込みにする。
        価値は「ここから AI どうしが打ったときの、人の席から見た結果」の予測（勝ち +1・負け −1）。人が相手の勝率ではない。
        value(obs (K,OBS), cobs (K,COBS)) -> (K,) の価値。"""
        with self.lock:
            if value is None:
                return None, "AI のチェックポイントが無い（無作為の AI では出せない）"
            if self.over is not None:
                return None, "対局は終わっている"
            if int(self.env.seat[0]) != HUMAN:
                return None, "あなたの番ではない"
            d = self._desc()
            if self.last_eval is not None and self.last_eval[0] == d["decisions"]:
                return self.last_eval[1], None
            seeds = [int(x) for x in self.rng.integers(1, 1 << 62, size=k)]
            o, c = self.env.determinized_obs(0, HUMAN, seeds)
            v = np.asarray(value(o, c), np.float64).reshape(-1)
            p = (v + 1) / 2
            m = float(p.mean())
            se = float(p.std(ddof=1) / np.sqrt(len(p))) if len(p) > 1 else 0.0
            out = {"p": round(m, 3), "lo": round(max(0.0, m - 1.96 * se), 3), "hi": round(min(1.0, m + 1.96 * se), 3), "k": len(p)}
            self.evals += 1
            self.last_eval = (d["decisions"], out)
            self.log.append(f"（AI の評価: あなたの見込み {m * 100:.0f}%）")
            return out, None

    def current_eval(self) -> dict | None:
        """いまの局面で見た「局面の評価」（局面が進んだら None）。"""
        with self.lock:
            h = self.last_eval
            if h is None or self.over is not None or int(self.env.seat[0]) != HUMAN:
                return None
            return h[1] if h[0] == self._desc()["decisions"] else None

    def current_hint(self) -> list | None:
        """いまの局面で見た「AI の手」（局面が進んだら None）。"""
        with self.lock:
            h = self.last_hint
            if h is None or self.over is not None or int(self.env.seat[0]) != HUMAN:
                return None
            return h[1] if h[0] == self._desc()["decisions"] else None

    def concede(self) -> str | None:
        """投了（AI の勝ち）。"""
        with self.lock:
            if self.over is not None:
                return "対局は終わっている"
            self.final = self._desc()
            self.over = {"result": -1, "rounds": self.final["turn"] + 1, "decisions": self.final["decisions"], "conceded": True}
            self.log.append("── 投了: AI の勝ち")
            return None

    def raw(self) -> tuple[dict, bool, np.ndarray | None]:
        """(局面の describe, 人の番か, 人の番なら人の席から見た観測)。Talishar の画面（play/talishar.py）用。
        相手の隠れ情報を含むので、そのまま人に見せない（talishar.py が公開の分だけを取り出す）。"""
        with self.lock:
            d = self.final if self.over is not None else self._desc()
            mine = self.over is None and int(self.env.seat[0]) == HUMAN
            return d, mine, (self.env.obs[0].copy() if mine else None)

    def view(self) -> dict:
        """人（席 0）に見せる局面。相手の隠れ情報は入れない。"""
        with self.lock:
            d = self.final if self.over is not None else self._desc()
            s = d["snapshot"]
            my_turn = self.over is None and int(self.env.seat[0]) == HUMAN
            op_ars_up = bool(self.env.obs[0, OP_ARSENAL_UP]) if my_turn else False
            me, op = s["p1"], s["p2"]
            v = {
                "over": self.over, "my_turn": my_turn, "phase": d["phase"], "round": d["turn"] + 1,
                "turn_player": "あなた" if d["main"] == HUMAN else "AI", "decisions": d["decisions"],
                "context": card_name(s["context"]) if str(s.get("context", "-")).islower() else s.get("context", "-"), "undos": self.undos, "hints": self.hints, "evals": self.evals, "meta": self.meta,
                "layers": [card_name(x) if x and x.islower() else x for x in s.get("layers", [])],
                "chain": [card_name(x) for x in s.get("chain", [])] if isinstance(s.get("chain"), list) else [],
                "me": self._side(me, hidden=False, down=d["grave_down"][HUMAN]),
                "op": self._side(op, hidden=True, ars_up=op_ars_up, down=d["grave_down"][AI]),
                "log": self.log[-300:],
                "legal": [],
            }
            v["me"]["known_top"] = [{"id": c, "name": card_name(c)} for c in self.known_top] if self.over is None else []
            v["hint"] = v["eval"] = None
            if my_turn:
                lh = self.last_hint
                v["hint"] = lh[1] if lh is not None and lh[0] == d["decisions"] else None
                le = self.last_eval
                v["eval"] = le[1] if le is not None and le[0] == d["decisions"] else None
                v["legal"] = [{"index": x["index"], "label": action_label(x["action"], d["phase"], x["index"]),
                               "card": "" if hidden_top(x["index"]) else x["action"].get("card", "")} for x in d["legal"]]
                # 候補の札の一覧は出さない（裏向きの山札の一番上が本当の名前で入るため）。ボタンの説明で足りる
            return v

    @staticmethod
    def _side(p: dict, hidden: bool, ars_up: bool = False, down: list | None = None) -> dict:
        def cards(xs):
            return [{"id": x, "name": card_name(x)} for x in xs]
        out = {
            "life": p["life"], "hero": {"id": p["hero"], "name": card_name(p["hero"]), "tapped": p["char"][0][3] if p.get("char") else 0},
            "resources": p.get("resources", 0),
            "equip": [{"id": c, "name": card_name(c), "status": st, "counters": dc, "tapped": tp} for c, st, dc, tp in p["char"][1:]],
            "allies": [{"id": c, "name": card_name(c), "status": st, "life": lf, "tapped": tp} for c, st, lf, tp in p.get("ally_state", [])],
            "items": cards(p.get("items", [])), "auras": cards(p.get("auras", [])),
            "grave": [dict(c, down=bool(f)) for c, f in zip(cards(p.get("grave", [])), down or [False] * len(p.get("grave", [])))],
            "banish": cards(p.get("banish", [])), "pitch": cards(p.get("pitch", [])),
            "deck_count": len(p.get("deck", [])), "hand_count": len(p.get("hand", [])),
        }
        if hidden:
            out["hand"] = []
            out["arsenal"] = cards(p["arsenal"]) if (p.get("arsenal") and ars_up) else []
            out["arsenal_down"] = len(p.get("arsenal", [])) if not ars_up else 0
        else:
            out["hand"] = cards(p.get("hand", []))
            out["arsenal"] = cards(p.get("arsenal", []))
            out["arsenal_down"] = 0
        return out


def load_policy(path: str, greedy: bool = False, threads: int = 2):
    """チェックポイント（train.run の .pt）から AI の手を選ぶ関数を作る。確率どおり（既定・学習と同じ）か最大確率。"""
    import torch

    from train.evaluate import load_agent
    from train.model import sample_masked

    torch.set_num_threads(threads)
    agent = load_agent(path, "cpu")
    od = agent.net.obs_dim
    if od != gravy_py.GravyVecEnv.OBS_DIM:   # 観測の版が違うチェックポイント（最初の AI の手で落ちる前に止める）
        raise SystemExit(f"チェックポイントの観測の次元 {od} がエンジン（{gravy_py.GravyVecEnv.OBS_DIM}、版 "
                         f"{gravy_py.GRAVY_OBS_VERSION}）と違う: {path}")

    @torch.inference_mode()
    def pick(obs: np.ndarray, mask: np.ndarray, greedy_: bool | None = None) -> int:
        lg = agent.logits(torch.from_numpy(obs), torch.from_numpy(mask))
        a, _ = sample_masked(lg, greedy if greedy_ is None else greedy_)
        return int(a[0])

    @torch.inference_mode()
    def probs(obs: np.ndarray, mask: np.ndarray) -> np.ndarray:
        """方策の確率（マスク済み。確率どおりに打つ AI はこの確率で手を選ぶ）。"""
        lg = agent.logits(torch.from_numpy(obs), torch.from_numpy(mask))
        return torch.softmax(lg.float(), dim=-1).numpy()

    @torch.inference_mode()
    def value(obs: np.ndarray, cobs: np.ndarray) -> np.ndarray:
        """価値ネット（手番の席から見た結果の予測、−1..1）。cobs は決定化した局面のもの（本物の隠れ札を渡さない）。"""
        return agent.value(torch.from_numpy(obs), torch.from_numpy(cobs)).float().numpy()

    pick.probs = probs
    # cobs の次元が今のエンジンと違うチェックポイントでは評価を出さない（押したときに落ちないように）
    pick.value = value if getattr(agent.net, "cobs_dim", None) == gravy_py.GravyVecEnv.COBS_DIM else None
    return pick
