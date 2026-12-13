"""Vast.ai の薄いクライアント（標準ライブラリだけ）。

鍵は環境変数 VAST_API_KEY から読み、値は表示・記録しない（誤りの本文も伏せる）。
iar-simu の scripts/runpod/vast.py の知見を小さく書き直したもの:
- 出品の検索は POST /api/v0/bundles/（無料の読み取り）。借りるのは PUT /api/v0/asks/{出品}/（**課金が始まる**。create_instance だけが呼ぶ）。
- 一覧は v1（v0 の /instances/?owner=me は HTTP 410、iar-simu の予行 2026-11-28）。消えたインスタンスは HTTP 410 を返す。
- インスタンス id は pods.json で iar-simu と同じ "vast-<番号>" にする（iar-simu の `check` が安全網として見られるように）。
"""
from __future__ import annotations

import json
import os
import re
import time
import urllib.error
import urllib.request

API = "https://console.vast.ai/api/v0"
API_V1 = "https://console.vast.ai/api/v1"
KEY_ENV = "VAST_API_KEY"
PREFIX = "vast-"
UA = "gravy-train/0.1"

# 出品の条件の既定（iar-simu の実績: 信頼度・CUDA・回線が低い台で起動失敗や準備の遅れが多かった）
MIN_RELIABILITY = 0.98
MIN_CUDA = 12.8          # 既定のイメージ（pytorch 2.9.1 + CUDA 12.8）以上。12.7 の台で cuInit が失敗した（iar-simu 11-28）
MIN_INET_DOWN = 200      # Mbps。イメージ約 4.5GB の取得が遅いと準備だけで課金が進む
MAX_INET_COST = 0.01     # $/GB
TRIES = 3                # 取り合いで負けたら次の出品へ

GPU_ALIASES = {"4090": "RTX 4090", "5090": "RTX 5090", "3090": "RTX 3090", "a6000": "RTX A6000", "l40s": "L40S",
               "h100": "H100 SXM", "a100": "A100 SXM4"}


class ApiError(RuntimeError):
    pass


def have_key() -> bool:
    return bool(os.environ.get(KEY_ENV))


def _key() -> str:
    k = os.environ.get(KEY_ENV)
    if not k:
        raise ApiError(f"環境変数 {KEY_ENV} が設定されていません（値は表示しません）")
    return k


def redact(text: str) -> str:
    """誤りの本文などから秘密らしきものを伏せる（環境にある秘密の値そのもの・URL の userinfo・Bearer の値）。"""
    text = re.sub(r"https://[^@/\s]*@", "https://***@", str(text))
    text = re.sub(r"(?i)(bearer\s+)[A-Za-z0-9._\-]+", r"\1***", text)
    for k in SECRET_ENVS:
        v = os.environ.get(k)
        if v and len(v) >= 8:
            text = text.replace(v, "***")
    return text


SECRET_ENVS = (KEY_ENV, "HF_TOKEN", "GITHUB_TOKEN", "RUNPOD_GITHUB_TOKEN", "RUNPOD_API_KEY", "CONTAINER_API_KEY")


def inst_id(pid: str) -> int:
    s = str(pid)
    s = s[len(PREFIX):] if s.startswith(PREFIX) else s
    if not s.isdigit():
        raise ApiError(f"インスタンス id は {PREFIX}<数字>: {pid!r}")
    return int(s)


def _request(method, path, body=None, auth=True, timeout=60, base=None):
    data = None if body is None else json.dumps(body).encode()
    req = urllib.request.Request((base or API) + path, data=data, method=method)
    req.add_header("content-type", "application/json")
    req.add_header("user-agent", UA)
    if auth:
        req.add_header("authorization", f"Bearer {_key()}")
    try:
        with urllib.request.urlopen(req, timeout=timeout) as r:
            raw = r.read()
            return json.loads(raw) if raw else None
    except urllib.error.HTTPError as e:
        raise ApiError(f"{method} {path} -> HTTP {e.code}: {redact(e.read().decode(errors='replace')[:400])}") from None


# ---------------- 出品の検索（無料） ----------------
def gpu_name(g: str) -> str:
    return GPU_ALIASES.get(g.strip().lower().replace("rtx", "").strip(), g.strip())


def offer_query(gpu: str, min_vcpu: int = 16, min_ram_gb: int = 32, disk_gb: int = 40, max_dph: float | None = None,
                min_reliability: float = MIN_RELIABILITY, verified: bool = True, num_gpus: int = 1,
                exclude_machines=(), limit: int = 100) -> dict:
    """出品の検索の本文。vCPU は cpu_cores_effective（GPU の割り当てに比例してコンテナが使えるコア数）で絞る:
    エンジン（VecEnv）は CPU で回るので、学習の速さは vCPU に強く依る（見込み）。"""
    q = {
        "gpu_name": {"eq": gpu_name(gpu)}, "num_gpus": {"eq": int(num_gpus)},
        "rentable": {"eq": True}, "rented": {"eq": False},
        "reliability2": {"gte": float(min_reliability)}, "cuda_max_good": {"gte": MIN_CUDA},
        "cpu_cores_effective": {"gte": int(min_vcpu)}, "cpu_ram": {"gte": int(min_ram_gb) * 1000},
        "disk_space": {"gte": int(disk_gb)}, "inet_down": {"gte": MIN_INET_DOWN},
        "inet_down_cost": {"lte": MAX_INET_COST}, "inet_up_cost": {"lte": MAX_INET_COST},
        "allocated_storage": int(disk_gb),   # dph_total にこのディスク代を含める
        "order": [["dph_total", "asc"]], "type": "on-demand", "limit": int(limit),
    }
    if verified:
        q["verified"] = {"eq": True}
    if max_dph:
        q["dph_total"] = {"lte": float(max_dph)}
    if exclude_machines:
        q["machine_id"] = {"notin": sorted({int(m) for m in exclude_machines})}
    return q


def search_offers(query: dict) -> list:
    r = _request("POST", "/bundles/", query, auth=have_key()) or {}
    offers = [o for o in r.get("offers") or [] if isinstance(o, dict) and o.get("dph_total")]
    return sorted(offers, key=lambda o: float(o["dph_total"]))


def offer_summary(o: dict) -> dict:
    return dict(id=o.get("id"), machine_id=o.get("machine_id"), gpu=o.get("gpu_name"), num_gpus=o.get("num_gpus"),
                dph_total=round(float(o.get("dph_total") or 0), 4), vcpu=o.get("cpu_cores_effective"),
                cpu=(o.get("cpu_name") or "")[:40], ram_gb=round(float(o.get("cpu_ram") or 0) / 1024, 1),
                reliability=o.get("reliability2"), inet_down=o.get("inet_down"), geo=o.get("geolocation"),
                cuda=o.get("cuda_max_good"))


# ---------------- 借りる（課金が始まる） ----------------
def create_instance(offer_id: int, body: dict) -> int:
    """出品を借りる。**課金が始まる唯一の呼び出し**。返り値はインスタンスの番号。テストでは差し替える。"""
    r = _request("PUT", f"/asks/{int(offer_id)}/", body) or {}
    if not r.get("success") or not r.get("new_contract"):
        raise ApiError(f"HTTP 400: create failed: {redact(json.dumps(r)[:300])}")
    return int(r["new_contract"])


# ---------------- 状態・一覧・削除 ----------------
def _gone(e: ApiError):
    if "HTTP 410" in str(e) or "HTTP 404" in str(e):
        raise ApiError(f"HTTP 404: gone ({str(e)[:80]})") from None
    raise e


def get_instance(pid) -> dict:
    """インスタンスの情報（生の dict）。消えていれば "HTTP 404" を含む ApiError。"""
    try:
        r = _request("GET", f"/instances/{inst_id(pid)}/") or {}
    except ApiError as e:
        _gone(e)
    inst = r.get("instances")
    if isinstance(inst, list):
        inst = inst[0] if inst else None
    if not inst:
        raise ApiError(f"HTTP 404: instance {inst_id(pid)} not found")
    return inst


def list_instances() -> list:
    r = _request("GET", "/instances/", base=API_V1) or {}
    if isinstance(r, dict) and not ({"instances", "results"} & set(r)):
        raise ApiError(f"GET /api/v1/instances/: 知らない応答の形 {sorted(r)[:10]}")   # 黙って空にしない
    items = r if isinstance(r, list) else (r.get("instances") or r.get("results") or [])
    return [i for i in items if isinstance(i, dict)]


def delete_instance(pid):
    try:
        return _request("DELETE", f"/instances/{inst_id(pid)}/")
    except ApiError as e:
        _gone(e)


def find_by_label(label: str, tries: int = 3, wait: float = 5.0) -> dict | None:
    """作成の応答が時間切れ・5xx のとき、同じ label のインスタンスが出来ていないか探す（二重に借りないため）。"""
    for i in range(tries):
        try:
            hit = [x for x in list_instances() if x.get("label") == label]
        except (ApiError, OSError):
            hit = []
        if hit:
            return hit[0]
        if i + 1 < tries:
            time.sleep(wait)
    return None


def status_of(inst: dict) -> str:
    """running / loading / exited / stopped / offline / unknown など（Vast の actual_status。止める指示が出ていれば stopped）。"""
    s = inst.get("actual_status") or "loading"
    if inst.get("intended_status") == "stopped" and s == "running":
        return "stopped"
    return str(s)


def started_at(inst: dict) -> float | None:
    try:
        return float(inst.get("start_date")) if inst.get("start_date") else None
    except (TypeError, ValueError):
        return None
