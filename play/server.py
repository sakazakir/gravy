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

from .game import ROOT, Game, load_policy

HERE = os.path.dirname(os.path.abspath(__file__))
GAME_TTL = 12 * 3600


class App:
    def __init__(self, ckpt: str | None, deck_dirs: list[str], results: str, key: str | None, ckpt_label: str = ""):
        self.key = key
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
                                   "group": os.path.basename(d)})
        self.by_id = {d["id"]: d for d in self.decks}
        self.pol = {}
        if ckpt:
            self.pol[False] = load_policy(ckpt, greedy=False)
            self.pol[True] = lambda o, m, _p=self.pol[False]: _p(o, m, True)
        self.games: dict[str, Game] = {}
        self.ai_lock = threading.Lock()
        self.lock = threading.Lock()
        self.rec_lock = threading.Lock()

    def agent(self, greedy: bool):
        p = self.pol.get(greedy)
        if p is None:
            return None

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
        meta = {"human_deck": h["id"], "ai_deck": a["id"], "first_choice": first, "greedy": greedy, "ckpt": self.ckpt_label}
        try:
            g = Game(h["path"], a["path"], human_first, agent=self.agent(greedy), seed=secrets.randbelow(1 << 30), meta=meta)
        except Exception as e:   # noqa: BLE001  画面にエラーを返す（接続を黙って切らない）
            return f"対局を始められなかった: {type(e).__name__}: {e}"
        with self.lock:
            old = self.games.get(gid)
            if old is not None and old.over is None and len(old.log) > 5:
                self._record(old, abandoned=True)
            self.games[gid] = g
            now = time.time()
            for k in [k for k, v in self.games.items() if now - v.meta["started"] > GAME_TTL]:
                del self.games[k]
        return None

    def _record(self, g: Game, abandoned: bool = False):
        with self.rec_lock:
            if g.meta.get("recorded"):
                return
            g.meta["recorded"] = True
            self._write_row(g, abandoned)

    def _write_row(self, g: Game, abandoned: bool):
        row = dict(g.meta, ended=time.time(), result=None if abandoned else g.over["result"],
                   rounds=None if abandoned else g.over["rounds"], undos=g.undos, abandoned=abandoned)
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
            ok, sc = self._auth(q)
            if not ok:
                return self._send(403, "鍵が違う（URL の ?k= を確かめる）".encode(), "text/plain; charset=utf-8")
            gid, sc2 = self._gid()
            if u.path in ("/", "/index.html"):
                with open(os.path.join(HERE, "static", "index.html"), "rb") as f:
                    return self._send(200, f.read(), "text/html; charset=utf-8", sc + sc2)
            if u.path == "/api/decks":
                return self._send(200, {"decks": [{k: d[k] for k in ("id", "name", "desc", "group")} for d in app.decks],
                                        "ckpt": app.ckpt_label}, set_cookie=sc + sc2)
            if u.path == "/api/state":
                g = app.games.get(gid)
                return self._send(200, {"game": g.view() if g else None}, set_cookie=sc + sc2)
            if u.path == "/api/results":
                return self._send(200, app.summary(), set_cookie=sc + sc2)
            return self._send(404, {"error": "not found"})

        def do_POST(self):
            u = urlparse(self.path)
            ok, sc = self._auth(parse_qs(u.query))
            if not ok:
                return self._send(403, {"error": "鍵が違う"})
            gid, sc2 = self._gid()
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
                elif u.path == "/api/undo":
                    err = g.undo()
                else:
                    return self._send(404, {"error": "not found"})
            g = app.games.get(gid)
            return self._send(400 if err else 200, {"error": err, "game": g.view() if g else None}, set_cookie=sc + sc2)

    return H


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--ckpt", default=os.environ.get("GRAVY_CKPT"), help="AI のチェックポイント（無ければ AI は無作為）")
    ap.add_argument("--ckpt-label", default=os.environ.get("GRAVY_CKPT_LABEL", ""), help="画面に出す AI の名前")
    ap.add_argument("--host", default="0.0.0.0")
    ap.add_argument("--port", type=int, default=int(os.environ.get("PORT", 7860)))
    ap.add_argument("--decks-extra", action="append", default=[], help="足すデッキのディレクトリ（推奨リストなど）")
    ap.add_argument("--results", default=os.environ.get("GRAVY_RESULTS", "/tmp/gravy_play/results.jsonl"))
    a = ap.parse_args(argv)
    dirs = [os.path.join(HERE, "decks")] + a.decks_extra + [os.path.join(ROOT, "data", "decks", "mirror_1207")]
    app = App(a.ckpt, dirs, a.results, os.environ.get("PLAY_KEY") or None, a.ckpt_label)
    print(f"デッキ {len(app.decks)} 個、AI {app.ckpt_label}、http://{a.host}:{a.port}/", flush=True)
    ThreadingHTTPServer((a.host, a.port), make_handler(app)).serve_forever()


if __name__ == "__main__":
    main()
