"""Gravy Bones ミラーで AI と対戦するサーバー（標準ライブラリの HTTP ＋ 1 枚の HTML）。

    python3 -m play --ckpt runs/x/ckpt_037000.pt [--port 7860] [--decks-extra DIR]

- 鍵: 環境変数 PLAY_KEY があれば、最初に ?k=<鍵> で開く（以後はクッキー）。無ければ鍵なし（手元用）。
- デッキ: play/decks/*.json（推奨リスト）、data/decks/mirror_1207/*.json（人間のミラーのリスト）、--decks-extra のディレクトリの *.json。
- 結果（勝ち負け・先攻後攻・デッキ・戻した回数）だけを --results の JSONL に残す。対局の記録は学習に入れない。
- AI は素の方策（先読みなし）。既定は確率どおりに選ぶ（学習・強さの測定と同じ）。新しい対局ごとに「最大確率」も選べる。
"""
from __future__ import annotations

import argparse
import glob
import hmac
import json
import os
import random
import secrets
import threading
import time
from http import cookies
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

from .game import MAX_DECISIONS, ROOT, Game, gravy_py, load_policy

HERE = os.path.dirname(os.path.abspath(__file__))
GAME_TTL = 12 * 3600
# 同時に持つ対局の上限（鍵なしで公開したとき、対局を作り続けられてもメモリが尽きないように）。超えたら一番古い対局を消す
MAX_GAMES = int(os.environ.get("GRAVY_MAX_GAMES", "40"))
SSE_HEARTBEAT = 15.0
MIME = {".html": "text/html; charset=utf-8", ".js": "text/javascript", ".css": "text/css", ".json": "application/json",
        ".webp": "image/webp", ".png": "image/png", ".jpg": "image/jpeg", ".svg": "image/svg+xml", ".ico": "image/x-icon",
        ".woff2": "font/woff2", ".woff": "font/woff", ".txt": "text/plain", ".mp3": "audio/mpeg", ".wav": "audio/wav"}
FE_URL = "/game/play/1?playerID=1&authKey=local"

# Talishar の画面に足す CSS（FE のビルドは変えず、配る index.html に差し込む）。手札の札のラベル（「AI の手」の確率）は
# 左右に 3dvh ずつ空けるので、スマホの幅では「100%」が「10…」に切れる。左右の余白を詰め、省略しない
FE_STYLE = b"<style>[class*='_handCard_'] > [class^='_label_']{left:2px!important;right:2px!important;text-overflow:clip!important;padding:1px!important}</style>"


def hero_short_name(hero: str) -> str:
    """ヒーローの id の短い名前（levia_shadowborn_abomination → Levia）。"""
    return hero.split("_")[0].capitalize()


class App:
    def __init__(self, ckpt: str | None, deck_dirs: list[str], results: str, key: str | None, ckpt_label: str = "",
                 fe_dist: str | None = None, lookahead: bool = False, ckpt_old: str | None = None, old_label: str = "",
                 ckpt_hero: dict | None = None, hero_label: dict | None = None):
        self.key = key
        self.fe_dist = fe_dist if fe_dist and os.path.isfile(os.path.join(fe_dist, "index.html")) else None
        self.bridges: dict = {}      # 対局の id -> Talishar の画面の橋渡し（play/talishar.py）
        self.last_new: dict = {}     # 対局の id -> 最後に始めた設定（再戦用）
        self.auto_hint: set = set()  # 「AI の手」を自分の番のたびに自動で出す対局の id（ブラウザごと。次の対局にも引き継ぐ）
        self.results = results
        self.ckpt_label = ckpt_label or (os.path.basename(ckpt) if ckpt else "無作為")
        self.decks = []      # [{"id","name","path","group"}]
        for d in deck_dirs:
            for p in sorted(glob.glob(os.path.join(d, "*.json"))):
                try:
                    with open(p) as f:
                        j = json.load(f)
                except (OSError, ValueError):
                    continue
                if "hero" not in j or "deck" not in j:
                    continue
                n = sum(j["deck"].values())
                self.decks.append({"id": f"{os.path.basename(d)}/{os.path.basename(p)}", "path": p,
                                   "name": f"{os.path.basename(p)[:-5]}（{n} 枚）", "desc": j.get("name", ""),
                                   "group": os.path.basename(d), "hero": j["hero"]})
        self.by_id = {d["id"]: d for d in self.decks}
        self.ai_lock = threading.Lock()
        self.lookahead = lookahead
        m = self._load_model(ckpt, self.ckpt_label)
        self.pol, self.picker, self.probs, self.value = m["pol"], m["picker"], m["probs"], m["value"]
        self.lookahead_label = " + 先読み" if self.picker is not None else ""
        self.pol_old = {}   # 選べる古いチェックポイント（--ckpt-old）。先読みなし
        self.old_label = ""
        if ckpt_old:
            try:
                self.pol_old[False] = load_policy(ckpt_old, greedy=False)
            except SystemExit as e:   # 観測の版が違う古い重みでもサーバーは止めない（古い AI を出さないだけ）
                print(f"古い重みを使わない: {e}", flush=True)
                ckpt_old = None
        if ckpt_old:
            self.pol_old[True] = lambda o, m, _p=self.pol_old[False]: _p(o, m, True)
            self.old_label = old_label or os.path.basename(ckpt_old)
        # 対面ごとの AI（--ckpt-hero ヒーロー=重み）: どちらかのデッキがそのヒーローの対局は、その重みで打つ（例: Gravy 対 Levia の学習の重み。
        # 両方の席を同じ重みで学習しているので、人がどちらのヒーローでも使える）。「相手」の古い重みはミラー用なので、この対局では使わない
        self.hero_models: dict[str, dict] = {}
        for hero, path in (ckpt_hero or {}).items():
            lab = (hero_label or {}).get(hero) or os.path.basename(path)
            self.hero_models[hero] = self._load_model(path, lab)
        self.games: dict[str, Game] = {}
        self.lock = threading.Lock()
        self.rec_lock = threading.Lock()

    def _load_model(self, ckpt: str | None, label: str) -> dict:
        """重み 1 つの AI 一式: pol（確率どおり・最大確率）、picker（先読み、--lookahead のとき）、probs（「AI の手」）、value（「局面の評価」）。"""
        pol = {}
        if ckpt:
            pol[False] = load_policy(ckpt, greedy=False)
            pol[True] = lambda o, m, _p=pol[False]: _p(o, m, True)
        picker = None   # 先読みする AI（--lookahead）。「最大確率」を選んだ対局では使わない
        if ckpt and self.lookahead and getattr(pol[False], "value", None) is None:
            raise SystemExit(f"--lookahead には価値ネット（cobs の次元がエンジンと同じチェックポイント）が要る: {ckpt}")
        if ckpt and self.lookahead:
            from lookahead.picker import EnvPicker
            from train.evaluate import load_agent

            pool = []   # 先読みの中で終局して作業用の局が次の局を始めるときだけ使う（その局は数えない）。正しいデッキ 1 つでよい
            for d in self.decks:
                with open(d["path"]) as f:
                    txt = f.read()
                try:
                    gravy_py.gravy_validate_deck(txt, 60)
                except Exception:   # noqa: BLE001
                    continue
                pool = [txt]
                break
            # 打ち切りは本物の対局と同じ（作業用の局が判断の数の既定の上限で先に引き分けにならないように）
            picker = EnvPicker(load_agent(ckpt, "cpu"), pool, cap=dict(max_decisions=MAX_DECISIONS))
        probs = value = None   # AI の手と同じロックで方策・価値ネットを呼ぶ
        _pr = getattr(pol.get(False), "probs", None)
        if _pr is not None:
            def probs(o, m, _pr=_pr):
                with self.ai_lock:
                    return _pr(o, m)
        _vf = getattr(pol.get(False), "value", None)
        if _vf is not None:
            def value(o, c, _vf=_vf):
                with self.ai_lock:
                    return _vf(o, c)
        return {"pol": pol, "picker": picker, "probs": probs, "value": value, "label": label}

    def model_key(self, *decks) -> str:
        """対局のデッキから使う AI: どちらかのヒーローに対面ごとの重みがあればそのヒーロー、無ければ "main"。"""
        for d in decks:
            if d and d.get("hero") in self.hero_models:
                return d["hero"]
        return "main"

    def probs_for(self, g):
        k = g.meta.get("model", "main") if g is not None else "main"
        return self.probs if k == "main" else self.hero_models[k]["probs"]

    def value_for(self, g):
        k = g.meta.get("model", "main") if g is not None else "main"
        return self.value if k == "main" else self.hero_models[k]["value"]

    def agent(self, greedy: bool, old: bool = False, model: str = "main"):
        if model != "main":
            hm = self.hero_models[model]
            p, picker = hm["pol"].get(greedy), hm["picker"]
            old = False
        else:
            p, picker = (self.pol_old if old else self.pol).get(greedy), self.picker
        if p is None:
            return None
        if picker is not None and not greedy and not old:
            pk = picker

            def run_env(o, m):   # 局面を受け取れない呼び出し元のため（ふだんは pick_env）
                with self.ai_lock:
                    return p(o, m)

            def pick_env(env):
                with self.ai_lock:
                    try:
                        return pk(env)
                    except Exception as e:   # noqa: BLE001  先読みが失敗しても対局は止めない（素の方策で打つ）
                        print(f"先読みが失敗したので素の方策で打つ: {type(e).__name__}: {e}", flush=True)
                        return p(env.obs.copy(), env.mask.copy())
            run_env.uses_env = True
            run_env.pick_env = pick_env
            return run_env

        def run(o, m):
            with self.ai_lock:
                return p(o, m)
        return run

    def new_game(self, gid: str, body: dict) -> str | None:
        h, a = self.by_id.get(body.get("human_deck")), self.by_id.get(body.get("ai_deck"))
        if not h or not a:
            return "デッキを選ぶ"
        first = body.get("first", "random")
        human_first = random.random() < 0.5 if first == "random" else first == "human"
        greedy = bool(body.get("greedy"))
        model = self.model_key(h, a)
        old = bool(body.get("old")) and bool(self.pol_old) and model == "main"
        if model == "main":
            la = self.picker is not None and not greedy and not old
            label = self.old_label if old else self.ckpt_label + (" + 先読み" if la else "")
        else:
            la = self.hero_models[model]["picker"] is not None and not greedy
            label = self.hero_models[model]["label"] + (" + 先読み" if la else "")
        meta = {"human_deck": h["id"], "ai_deck": a["id"], "first_choice": first, "greedy": greedy, "old": old,
                "ckpt": label, "lookahead": la, "model": model}
        spect = bool(body.get("spectate"))
        if spect:   # 観戦（play/spectate.py）: 下 = 最新の AI（human_deck）、上 = 「相手」で選んだ AI（ai_deck）
            lab0 = label if model != "main" else self.ckpt_label + (self.lookahead_label if self.picker is not None and not greedy else "")
            meta.update(ckpt="観戦", labels={"0": lab0, "1": meta["ckpt"]})
        try:
            if spect:
                from .spectate import SpectateGame
                g = SpectateGame(h["path"], a["path"], human_first, agents=(self.agent(greedy, model=model), self.agent(greedy, old, model=model)),
                                 seed=secrets.randbelow(1 << 30), meta=meta, value=self.value_for(None) if model == "main" else self.hero_models[model]["value"])
            else:
                g = Game(h["path"], a["path"], human_first, agent=self.agent(greedy, old, model=model), seed=secrets.randbelow(1 << 30), meta=meta)
        except Exception as e:   # noqa: BLE001  画面にエラーを返す（接続を黙って切らない）
            return f"対局を始められなかった: {type(e).__name__}: {e}"
        with self.lock:
            old = self.games.get(gid)
            if old is not None and old.over is None and len(old.log) > 5:
                self._record(old, abandoned=True)
            self.games[gid] = g
            self.last_new[gid] = dict(body)
            now = time.time()
            stale = [k for k, v in self.games.items() if now - v.meta["started"] > GAME_TTL]
            rest = sorted((v.meta["started"], k) for k, v in self.games.items() if k != gid and k not in stale)
            stale += [k for _, k in rest[:max(0, len(rest) + 1 - MAX_GAMES)]]
            for k in stale:
                v = self.games[k]
                if v.over is None and len(v.log) > 5:
                    self._record(v, abandoned=True)
                ob = self.bridges.get(k)
                if ob is not None:   # 消した対局の画面の流れ（SSE）を起こす（「対局がない」を返して終わる）
                    ob.bump()
                del self.games[k]
                self.bridges.pop(k, None)
                self.last_new.pop(k, None)
                self.auto_hint.discard(k)
        if spect:
            from .spectate import ensure_runner
            ensure_runner(self)
        b = self.bridges.get(gid)
        if b is not None:
            b.multi = None
            b.bump()
        return None

    def view(self, gid: str, g: Game) -> dict:
        """簡易画面の局面。「AI の手」を自動で出す設定なら、人の番で先に出しておく。"""
        pr = self.probs_for(g)
        if gid in self.auto_hint and pr is not None:
            g.hint(pr, log=False)
        v = g.view()
        v["auto_hint"] = gid in self.auto_hint
        return v

    def rematch(self, gid: str) -> str | None:
        """同じデッキ・同じ先攻の決め方でもう 1 局（Talishar の画面の再戦）。"""
        body = self.last_new.get(gid)
        return "対局がない" if body is None else self.new_game(gid, body)

    def bridge(self, gid: str):
        from .talishar import Bridge
        with self.lock:
            b = self.bridges.get(gid)
            if b is None:
                b = Bridge(self, gid)
                if gid in self.games:   # 対局の無い id の橋渡しは残さない（鍵なしで要求を繰り返されても増えないように）
                    self.bridges[gid] = b
            return b

    def _record(self, g: Game, abandoned: bool = False):
        with self.rec_lock:
            if g.meta.get("recorded") or g.meta.get("spectate"):   # 観戦は数えない
                return
            g.meta["recorded"] = True
            self._write_row(g, abandoned)

    def _write_row(self, g: Game, abandoned: bool):
        row = dict(g.meta, ended=time.time(), result=None if abandoned else g.over["result"],
                   rounds=None if abandoned else g.over["rounds"], undos=g.undos, hints=g.hints, evals=g.evals, abandoned=abandoned)
        row.pop("recorded", None)
        try:
            os.makedirs(os.path.dirname(self.results) or ".", exist_ok=True)
            with open(self.results, "a") as f:
                f.write(json.dumps(row, ensure_ascii=False) + "\n")
        except OSError:
            pass

    def after_move(self, g: Game):
        if g.over is not None:
            self._record(g)

    def summary(self) -> dict:
        rows = []
        try:
            with open(self.results) as f:
                rows = [json.loads(x) for x in f if x.strip()]
        except OSError:
            pass
        done = [r for r in rows if not r.get("abandoned") and r.get("result") is not None]

        def tally(rs):
            w = sum(1 for r in rs if r["result"] == 1)
            l_ = sum(1 for r in rs if r["result"] == -1)
            return {"games": len(rs), "win": w, "loss": l_, "draw": len(rs) - w - l_}
        return {"all": tally(done), "first": tally([r for r in done if r.get("human_first")]),
                "second": tally([r for r in done if not r.get("human_first")]),
                "no_undo": tally([r for r in done if not r.get("undos")]),
                "clean": tally([r for r in done if not r.get("undos") and not r.get("hints") and not r.get("evals")]),
                "abandoned": sum(1 for r in rows if r.get("abandoned")), "recent": rows[-20:][::-1]}


def make_handler(app: App):
    class H(BaseHTTPRequestHandler):
        server_version = "gravy-play"

        def log_message(self, *a):   # アクセスの記録は出さない
            pass

        def _cookies(self):
            c = cookies.SimpleCookie()
            try:
                c.load(self.headers.get("Cookie", ""))
            except cookies.CookieError:
                pass
            return {k: v.value for k, v in c.items()}

        def _send(self, code, body, ctype="application/json; charset=utf-8", set_cookie=None):
            data = body if isinstance(body, bytes) else json.dumps(body, ensure_ascii=False).encode()
            self.send_response(code)
            self.send_header("Content-Type", ctype)
            self.send_header("Content-Length", str(len(data)))
            self.send_header("Cache-Control", "no-store")
            for sc in set_cookie or []:
                self.send_header("Set-Cookie", sc)
            self.end_headers()
            self.wfile.write(data)

        def _cookie_attr(self):
            # https の後ろ（HF Space）では iframe の中でも送られるよう SameSite=None; Secure、手元の http では Lax
            https = self.headers.get("X-Forwarded-Proto", "") == "https"
            return "Path=/; Max-Age=31536000; HttpOnly; " + ("SameSite=None; Secure" if https else "SameSite=Lax")

        def _auth(self, q):
            if not app.key:
                return True, []
            k = (q.get("k") or [""])[0] or self._cookies().get("k", "")
            ok = hmac.compare_digest(k.encode(), app.key.encode())
            sc = [f"k={k}; {self._cookie_attr()}"] if ok and (q.get("k") or [""])[0] else []
            return ok, sc

        def _gid(self):
            g = self._cookies().get("g", "")
            if len(g) >= 16 and g.isalnum():
                return g, []
            g = secrets.token_hex(16)
            return g, [f"g={g}; {self._cookie_attr()}"]

        def _body(self):
            try:
                n = int(self.headers.get("Content-Length") or 0)
            except ValueError:
                return {}
            if n <= 0 or n > 1 << 16:
                return {}
            try:
                return json.loads(self.rfile.read(n) or b"{}")
            except ValueError:
                return {}

        def do_GET(self):
            u = urlparse(self.path)
            q = parse_qs(u.query)
            if u.path == "/healthz":
                return self._send(200, {"ok": True})
            if u.path.startswith("/fe-source/") and self._fe_source(u.path[len("/fe-source/"):]):
                return None   # Talishar の画面（GPL-3.0）の LICENSE・上流のコミット・パッチ・作り方（対応するソースの入手方法）
            if not u.path.startswith(("/api/", "/tal/", "/game/")) and u.path not in ("/", "/index.html") and self._fe_file(u.path):
                return None   # Talishar の画面のファイル（ビルド済みの公開のファイル。鍵は API で確かめる）
            ok, sc = self._auth(q)
            if not ok:
                return self._send(403, "鍵が違う（URL の ?k= を確かめる）".encode(), "text/plain; charset=utf-8")
            gid, sc2 = self._gid()
            if u.path.startswith("/game/") and app.fe_dist:
                with open(os.path.join(app.fe_dist, "index.html"), "rb") as f:
                    return self._send(200, f.read().replace(b"</head>", FE_STYLE + b"</head>", 1), "text/html; charset=utf-8", sc + sc2)
            if u.path == "/tal/GetUpdateSSE.php":
                return self._sse(gid)
            if u.path == "/tal/ProcessInput.php":
                qq = {k: v[0] for k, v in q.items()}
                try:
                    mode = int(qq.get("mode") or 0)
                except ValueError:
                    mode = 0
                r = app.bridge(gid).input(mode, qq.get("cardID", ""), qq.get("buttonInput", ""))
                return self._send(200, r.encode(), "text/plain; charset=utf-8")
            if u.path == "/tal/GetPopupAPI.php":
                kind = (q.get("popupType") or [""])[0]
                return self._send(200, {"Settings": []} if kind == "mySettings" else ({"Cards": []} if kind else {}))
            if u.path.startswith("/tal/"):
                return self._send(200, {})
            if u.path in ("/", "/index.html"):
                with open(os.path.join(HERE, "static", "index.html"), "rb") as f:
                    return self._send(200, f.read(), "text/html; charset=utf-8", sc + sc2)
            if u.path == "/api/decks":
                return self._send(200, {"decks": [{k: d[k] for k in ("id", "name", "desc", "group")} for d in app.decks],
                                        "ckpt": app.ckpt_label + app.lookahead_label + "".join(
                                            f"（{hero_short_name(h)} が入る対局は {m['label']}{' + 先読み' if m['picker'] is not None else ''}）" for h, m in app.hero_models.items()), "old": app.old_label or None, "hint": app.probs is not None, "eval": app.value is not None, "fe": FE_URL if app.fe_dist else None}, set_cookie=sc + sc2)
            if u.path == "/api/state":
                g = app.games.get(gid)
                return self._send(200, {"game": app.view(gid, g) if g else None}, set_cookie=sc + sc2)
            if u.path == "/api/results":
                return self._send(200, app.summary(), set_cookie=sc + sc2)
            return self._send(404, {"error": "not found"})

        def do_POST(self):
            u = urlparse(self.path)
            ok, sc = self._auth(parse_qs(u.query))
            if not ok:
                return self._send(403, {"error": "鍵が違う"})
            gid, sc2 = self._gid()
            if u.path.startswith("/tal/"):   # Talishar の API の真似（ログインなし。設定・チャットなどは受け流す）
                self._body()
                return self._send(200, {"isUserLoggedIn": False} if u.path.endswith("TryLoginAPI.php") else {})
            b = self._body()
            err = None
            if u.path == "/api/new":
                err = app.new_game(gid, b)
            else:
                g = app.games.get(gid)
                if g is None:
                    return self._send(400, {"error": "対局がない（新しい対局を始める）"}, set_cookie=sc + sc2)
                if u.path == "/api/act":
                    try:
                        err = g.act(int(b.get("index", -1)), b.get("decisions"))
                    except (TypeError, ValueError):
                        err = "手の番号が読めない"
                    app.after_move(g)
                    app.bridge(gid).bump()
                elif u.path == "/api/undo":
                    err = g.undo()
                    app.bridge(gid).bump()
                elif u.path == "/api/hint":
                    if "auto" in b:   # 自動で出す設定の切り替え
                        (app.auto_hint.add if b.get("auto") else app.auto_hint.discard)(gid)
                    else:
                        _, err = g.hint(app.probs_for(g))
                    app.bridge(gid).bump()
                elif u.path == "/api/eval":
                    _, err = g.evaluate(app.value_for(g))
                    app.bridge(gid).bump()
                else:
                    return self._send(404, {"error": "not found"})
            g = app.games.get(gid)
            return self._send(400 if err else 200, {"error": err, "game": app.view(gid, g) if g else None}, set_cookie=sc + sc2)

        def _fe_file(self, path: str) -> bool:
            """Talishar-FE のビルドのファイルを返す（ディレクトリの外は断る）。"""
            if not app.fe_dist:
                return False
            root = os.path.realpath(app.fe_dist)
            try:
                f = os.path.realpath(os.path.join(root, path.lstrip("/")))
                if os.path.commonpath([f, root]) != root or not os.path.isfile(f):
                    return False
            except ValueError:
                return False
            with open(f, "rb") as fh:
                body = fh.read()
            self.send_response(200)
            self.send_header("Content-Type", MIME.get(os.path.splitext(f)[1].lower(), "application/octet-stream"))
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Cache-Control", "public, max-age=604800, immutable" if "/assets/" in path else "no-cache")
            self.end_headers()
            self.wfile.write(body)
            return True

        def _fe_source(self, name: str) -> bool:
            """--fe-dist の親ディレクトリの LICENSE・UPSTREAM・README.md・build.sh・patches/*（GPL-3.0 の告知とソースの入手方法）。"""
            if not app.fe_dist:
                return False
            base = os.path.realpath(os.path.join(app.fe_dist, ".."))
            if not os.path.isfile(os.path.join(base, "UPSTREAM")):   # talishar_fe/ 以外（リポジトリの直下など）のファイルは返さない
                return False
            if name in ("", "index.html"):
                items = [n for n in ("LICENSE", "UPSTREAM", "README.md", "build.sh") if os.path.isfile(os.path.join(base, n))]
                pd = os.path.join(base, "patches")
                items += [f"patches/{n}" for n in sorted(os.listdir(pd))] if os.path.isdir(pd) else []
                body = ("<!DOCTYPE html><meta charset=utf-8><title>Talishar-FE source</title><p>対局の画面は Talishar-FE"
                        "（GPL-3.0）に下のパッチを当ててビルドしたものです。上流のリポジトリとコミットは UPSTREAM、作り方は build.sh。</p><ul>"
                        + "".join(f'<li><a href="/fe-source/{n}">{n}</a></li>' for n in items) + "</ul>").encode()
                self._send(200, body, "text/html; charset=utf-8")
                return True
            if not (name in ("LICENSE", "UPSTREAM", "README.md", "build.sh") or (name.startswith("patches/") and "/" not in name[8:]
                                                                                   and ".." not in name)):
                return False
            f = os.path.join(base, name)
            if not os.path.isfile(f):
                return False
            with open(f, "rb") as fh:
                self._send(200, fh.read(), "text/plain; charset=utf-8")
            return True

        def _sse(self, gid: str):
            """GetUpdateSSE.php: 状態の JSON を流し、局面が変わるたびに流し直す。"""
            b = app.bridge(gid)
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.send_header("Cache-Control", "no-cache")
            self.send_header("X-Accel-Buffering", "no")
            self.end_headers()
            first = True
            try:
                while True:
                    ver = b.ver
                    st = b.state(initial=first)
                    self.wfile.write(b"data: " + json.dumps(st, ensure_ascii=False).encode() + b"\n\n")
                    self.wfile.flush()
                    first = False
                    if "error" in st:   # 対局が無い（消えた）: 流れを閉じる（接続ごとのスレッドを残さない）
                        return
                    while b.wait(ver, SSE_HEARTBEAT) == ver:
                        self.wfile.write(b"event: hb\ndata: {}\n\n")
                        self.wfile.flush()
            except (BrokenPipeError, ConnectionResetError, ConnectionAbortedError):
                return

    return H


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--ckpt", default=os.environ.get("GRAVY_CKPT"), help="AI のチェックポイント（無ければ AI は無作為）")
    ap.add_argument("--ckpt-label", default=os.environ.get("GRAVY_CKPT_LABEL", ""), help="画面に出す AI の名前")
    ap.add_argument("--lookahead", action="store_true", default=os.environ.get("GRAVY_LOOKAHEAD") == "1",
                    help="AI が迷った局面で今のターンの終わりまで先読みする（lookahead/。「最大確率」の対局では使わない）")
    ap.add_argument("--ckpt-old", default=os.environ.get("GRAVY_CKPT_OLD") or None,
                    help="対局ごとに選べる古いチェックポイント（先読みなし）")
    ap.add_argument("--ckpt-old-label", "--label-old", dest="ckpt_old_label", default=os.environ.get("GRAVY_CKPT_OLD_LABEL", ""), help="古いチェックポイントの画面の名前")
    ap.add_argument("--ckpt-hero", action="append", default=[x for x in [os.environ.get("GRAVY_CKPT_HERO")] if x],
                    metavar="HERO=CKPT", help="対面ごとの AI: どちらかのデッキがこのヒーローの対局はこの重みで打つ（例 levia_shadowborn_abomination=levia.pt）")
    ap.add_argument("--ckpt-hero-label", action="append", default=[x for x in [os.environ.get("GRAVY_CKPT_HERO_LABEL")] if x],
                    metavar="HERO=LABEL", help="対面ごとの AI の画面の名前")
    ap.add_argument("--host", default="0.0.0.0")
    ap.add_argument("--port", type=int, default=int(os.environ.get("PORT", 7860)))
    ap.add_argument("--decks-extra", action="append", default=[], help="足すデッキのディレクトリ（推奨リストなど）")
    ap.add_argument("--fe-dist", default=os.environ.get("GRAVY_FE_DIST"),
                    help="Talishar-FE のビルド（sakazakir/iar-simu の play/talishar_fe/dist）。あれば対局の画面は Talishar の画面")
    ap.add_argument("--results", default=os.environ.get("GRAVY_RESULTS", "/tmp/gravy_play/results.jsonl"))
    a = ap.parse_args(argv)
    dirs = [os.path.join(HERE, "decks")] + a.decks_extra + [os.path.join(ROOT, "data", "decks", "mirror_1207")]
    app = App(a.ckpt, dirs, a.results, os.environ.get("PLAY_KEY") or None, a.ckpt_label, a.fe_dist,
              lookahead=a.lookahead, ckpt_old=a.ckpt_old, old_label=a.ckpt_old_label,
              ckpt_hero=dict(x.split("=", 1) for x in a.ckpt_hero), hero_label=dict(x.split("=", 1) for x in a.ckpt_hero_label))
    print(f"デッキ {len(app.decks)} 個、AI {app.ckpt_label}{app.lookahead_label}、http://{a.host}:{a.port}/", flush=True)
    ThreadingHTTPServer((a.host, a.port), make_handler(app)).serve_forever()


if __name__ == "__main__":
    main()
