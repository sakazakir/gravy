"""scripts/vast の単体テスト（API は呼ばない。作成・削除・検索・HF はすべて差し替える）。

    python3 -m pytest -q scripts/vast/test_vast.py
"""
import gzip
import base64
import json
import os
import subprocess
import time

import pytest

from scripts.vast import api, ctl, hfread, launch, state, sync

HERE = os.path.dirname(os.path.abspath(__file__))
FAKE_HF = "hf_FAKEtokenFAKEtokenFAKEtoken1234"
FAKE_VAST = "vastFAKEkeyFAKEkeyFAKEkey5678"
FAKE_GH = "github_pat_FAKEFAKEFAKEFAKE9999"


def offer(i, price, vcpu=32, machine=None):
    return dict(id=i, machine_id=machine or 1000 + i, dph_total=price, cpu_cores_effective=vcpu, gpu_name="RTX 4090",
                cpu_name="AMD EPYC", cpu_ram=64000, reliability2=0.99, inet_down=900, geolocation="X", num_gpus=1)


@pytest.fixture
def env(monkeypatch, tmp_path):
    monkeypatch.setenv("GRAVY_VAST_STATE", str(tmp_path / "pods.json"))
    monkeypatch.setenv("HF_TOKEN", FAKE_HF)
    monkeypatch.setenv("VAST_API_KEY", FAKE_VAST)
    monkeypatch.setenv("FAKE_GH_ENV", FAKE_GH)
    monkeypatch.setattr(launch, "commit_on_github", lambda repo, sha: True)
    monkeypatch.setattr(launch, "git_head", lambda: "a" * 40)

    def no_net(*a, **k):
        raise AssertionError("ネットワークを呼んだ")
    monkeypatch.setattr(api, "_request", no_net)
    monkeypatch.setattr(api, "create_instance", lambda *a, **k: (_ for _ in ()).throw(AssertionError("作成を呼んだ")))
    return tmp_path


# ---------------- 出品の選び方・見積もり ----------------
def test_offer_query_conditions():
    q = api.offer_query("4090", min_vcpu=24, min_ram_gb=48, disk_gb=50, max_dph=0.5, exclude_machines=[7, 3, 7])
    assert q["gpu_name"] == {"eq": "RTX 4090"}
    assert q["cpu_cores_effective"] == {"gte": 24}
    assert q["cpu_ram"] == {"gte": 48000}
    assert q["disk_space"] == {"gte": 50} and q["allocated_storage"] == 50
    assert q["dph_total"] == {"lte": 0.5}
    assert q["machine_id"] == {"notin": [3, 7]}
    assert q["verified"] == {"eq": True} and q["reliability2"]["gte"] >= 0.98
    assert api.gpu_name("RTX 5090") == "RTX 5090" and api.gpu_name("5090") == "RTX 5090"


def test_pick_offer_cheapest_under_cap():
    offs = [offer(1, 0.6), offer(2, 0.35), offer(3, 0.45)]
    assert launch.pick_offer(offs, None)["id"] == 2
    assert launch.pick_offer(offs, 0.3) is None
    assert launch.pick_offer([offer(1, 0.6), offer(3, 0.45)], 0.5)["id"] == 3


def test_plan_budget_respects_budget_and_hours():
    p = launch.plan_budget(0.40, max_hours=6, budget=1.0)   # 予算 1 ドルなら 2.5 時間で頭打ち
    assert p["cap_hours"] == 2.5
    assert p["max_sec"] == int(2.5 * 3600 - launch.LOAD_MARGIN_SEC - launch.HARD_EXTRA_SEC)
    assert p["worst_usd"] <= 1.0 + 1e-9
    p = launch.plan_budget(0.40, max_hours=1, budget=100)    # 時間で頭打ち
    assert p["cap_hours"] == 1 and p["worst_usd"] <= 0.40 + 1e-9
    with pytest.raises(ValueError):
        launch.plan_budget(0.40, max_hours=0.2, budget=100)  # 台の中で 600 秒も回せない


# ---------------- 台本の生成と秘密 ----------------
def _args(**kw):
    import argparse
    d = dict(repo="sakazakir/gravy", cmd="python3 -m train.run --env gravy --out \"$OUT/r\" --threads \"$VCPUS\"",
             setup_deadline_sec=900, keep_alive_sec=120, pip_extra="", ckpt_run=None, github_token_env="FAKE_GH_ENV")
    d.update(kw)
    return argparse.Namespace(**d)


def test_boot_script_contents(env):
    plan = launch.plan_budget(0.4, 2, 10)
    e = launch.pod_env(_args(), offer(1, 0.4, vcpu=48), plan, "b" * 40, "gravy-t1")
    assert e["VCPUS"] == "48" and e["COMMIT"] == "b" * 40 and e["MAX_SEC"] == str(plan["max_sec"])
    assert e["CKPT_PREFIX"] == "gravy/gravy-t1" and e["OUT_REPO"] == launch.OUT_REPO
    assert e["HF_TOKEN"] == FAKE_HF and e["GH_TOKEN"] == FAKE_GH
    s = launch.boot_script(e)
    assert "GV_SYNC_EOF" in s and "class Syncer" in s and "self_delete" in s
    assert "export JOB_CMD=" in s
    # 起動の引数は gzip+base64。戻すと同じ台本
    b64 = launch.boot_args(s)[2].split()[1]
    assert gzip.decompress(base64.b64decode(b64)).decode() == s
    # 表示用は伏せる
    shown = launch.boot_script(launch.mask_env(e))
    assert FAKE_HF not in shown and FAKE_GH not in shown and "HF_TOKEN=***" in shown.replace("'", "")
    body = launch.create_body("img", 40, "gravy-" + "x" * 80, s)
    assert body["runtype"] == "args" and len(body["label"]) == 60 and body["disk"] == 40


def test_boot_script_bash_syntax(env, tmp_path):
    e = launch.pod_env(_args(), offer(1, 0.4), launch.plan_budget(0.4, 2, 10), "c" * 40, "gravy-t2")
    p = tmp_path / "boot.sh"
    p.write_text(launch.boot_script(e))
    subprocess.run(["bash", "-n", str(p)], check=True)
    subprocess.run(["bash", "-n", os.path.join(HERE, "dryrun_job.sh")], check=True)


def test_dry_run_no_create_no_secret(env, monkeypatch, capsys):
    monkeypatch.setattr(api, "search_offers", lambda q: [offer(1, 0.5), offer(2, 0.38, vcpu=64)])
    rc = launch.main(["--max-hours", "0.75", "--budget", "0.5", "--cmd", "bash scripts/vast/dryrun_job.sh",
                      "--github-token-env", "FAKE_GH_ENV", "--dry-run", "--show-script"])
    out = capsys.readouterr()
    text = out.out + out.err
    assert rc == 0
    assert "dry-run" in text and "0.38" in text and '"vcpu": 64' in text
    for secret in (FAKE_HF, FAKE_VAST, FAKE_GH):
        assert secret not in text
    assert not os.path.exists(state.state_path())   # 記録も書かない


def test_dry_run_without_search_uses_given_price(env, monkeypatch, capsys):
    def boom(q):
        raise api.ApiError("HTTP 503: down")
    monkeypatch.setattr(api, "search_offers", boom)
    assert launch.main(["--max-hours", "1", "--budget", "1", "--cmd", "true", "--dry-run"]) == 3
    assert launch.main(["--max-hours", "1", "--budget", "1", "--cmd", "true", "--dry-run", "--price-per-hr", "0.4"]) == 0
    assert "仮の料金" in capsys.readouterr().out


# ---------------- 起動の経路（作成は差し替え） ----------------
def test_launch_records_and_monthly_cap(env, monkeypatch, capsys):
    monkeypatch.setattr(api, "search_offers", lambda q: [offer(5, 0.4, machine=77)])
    calls = []

    def fake_create(offer_id, body):
        calls.append((offer_id, body))
        return 4242
    monkeypatch.setattr(api, "create_instance", fake_create)
    rc = launch.main(["--max-hours", "2", "--budget", "0.8", "--cmd", "true", "--name", "t3"])
    assert rc == 0 and len(calls) == 1
    rec = state.load()["vast-4242"]
    assert rec["project"] == "gravy" and rec["max_usd"] == 0.8 and rec["cost_per_hr"] == 0.4 and rec["machine_id"] == 77
    assert rec["name"] == "gravy-t3" and rec["out_repo"] == launch.OUT_REPO and rec["ckpt"].endswith("gravy/gravy-t3")
    assert FAKE_HF not in json.dumps(rec)              # 記録にトークンを残さない
    assert FAKE_HF not in capsys.readouterr().out
    # 起動の本文の台本は、借りた出品の料金で MAX_SEC を決めている
    b64 = calls[0][1]["args"][2].split()[1]
    script = gzip.decompress(base64.b64decode(b64)).decode()
    assert f"export MAX_SEC={launch.plan_budget(0.4, 2, 0.8)['max_sec']}" in script
    # 月間上限: 今月の記録（動いている台は上限 0.8 で数える）＋今回が上限を超えるなら作らない
    rc = launch.main(["--max-hours", "2", "--budget", "0.8", "--cmd", "true", "--monthly-cap-usd", "1.0"])
    assert rc == 5 and len(calls) == 1


def test_launch_refuses_commit_not_on_github(env, monkeypatch):
    monkeypatch.setattr(api, "search_offers", lambda q: [offer(5, 0.4)])
    monkeypatch.setattr(launch, "commit_on_github", lambda repo, sha: False)
    assert launch.main(["--max-hours", "2", "--budget", "1", "--cmd", "true"]) == 2


def test_create_retries_and_no_double_rent(monkeypatch):
    seen = []

    def fake_create(oid, body):
        seen.append(oid)
        if oid == 1:
            raise api.ApiError("HTTP 400: no longer available")
        if oid == 2:
            raise api.ApiError("PUT /asks/2/ -> HTTP 504: timeout")
        return 99
    monkeypatch.setattr(api, "create_instance", fake_create)
    monkeypatch.setattr(api, "find_by_label", lambda label: None)
    with pytest.raises(api.ApiError, match="二重に借りない"):
        launch.create([offer(1, 0.3), offer(2, 0.31), offer(3, 0.32)], lambda o: {}, "gravy-x")
    assert seen == [1, 2]   # 時間切れの後に 3 を借りに行かない
    monkeypatch.setattr(api, "find_by_label", lambda label: {"id": 555})
    seen.clear()
    assert launch.create([offer(1, 0.3), offer(2, 0.31)], lambda o: {}, "gravy-x")[0] == 555
    monkeypatch.setattr(api, "create_instance", lambda oid, b: (_ for _ in ()).throw(api.ApiError("HTTP 402: no credit")))
    with pytest.raises(api.ApiError, match="402"):
        launch.create([offer(1, 0.3), offer(2, 0.31)], lambda o: {}, "gravy-x")


def test_watch_outcomes(monkeypatch):
    t = [0.0]
    monkeypatch.setattr(hfread, "have_token", lambda: True)
    rec = dict(out_repo="r/o")
    # 状態が出たら seen
    monkeypatch.setattr(api, "get_instance", lambda pid: dict(id=1, actual_status="running"))
    monkeypatch.setattr(hfread, "get_json", lambda repo, path: {"pod": "vast-1", "state": "setup"})
    assert launch.watch("vast-1", rec, 1, sleep=lambda s: None, now=lambda: t[0]) == "seen"
    # 動き出さないまま時間切れ → stuck、動いたが状態が来ない → mute
    monkeypatch.setattr(hfread, "get_json", lambda repo, path: None)
    monkeypatch.setattr(api, "get_instance", lambda pid: dict(id=1, actual_status="loading"))

    def adv(s):
        t[0] += 120
    assert launch.watch("vast-1", rec, 5, sleep=adv, now=lambda: t[0]) == "stuck"
    monkeypatch.setattr(api, "get_instance", lambda pid: dict(id=1, actual_status="running"))
    assert launch.watch("vast-1", rec, 5, sleep=adv, now=lambda: t[0]) == "mute"
    monkeypatch.setattr(api, "get_instance", lambda pid: (_ for _ in ()).throw(api.ApiError("HTTP 404: gone")))
    assert launch.watch("vast-1", rec, 5, sleep=adv, now=lambda: t[0]) == "gone"


# ---------------- 安全網の判断・費用の実績 ----------------
def test_decide():
    now = 10_000.0
    rec = dict(created=now - 1800, max_hours=1, max_usd=1.0, cost_per_hr=0.4, keep_alive_min=2)
    run = dict(id=7, actual_status="running")
    st = dict(pod="vast-7", state="running", at=now - 30)
    d = lambda **k: ctl.decide(dict(rec, **k.pop("rec", {})), k.pop("inst", run), k.pop("st", st), k.pop("done", False), now, 15, 20)
    assert d() == ""
    assert d(rec=dict(created=now - 3700)) == "over"                     # 時間
    assert d(rec=dict(max_usd=0.1)) == "over"                            # 費用（0.5h × 0.4 = 0.2 > 0.1）
    assert d(inst=dict(id=7, actual_status="exited")) == "stopped"
    assert d(done=True, st=dict(st, state="finished", at=now - 2000)) == "done"
    assert d(done=True, st=dict(st, state="finished", at=now - 60)) == ""   # 公開待ちの間は消さない
    assert d(inst=dict(id=7, actual_status="loading"), st=None) == "stuck"
    assert d(inst=dict(id=7, actual_status="loading"), st=None, rec=dict(created=now - 600)) == ""
    assert d(st=None, rec=dict(running_seen=now - 1500)) == "mute"
    assert d(st=None, rec=dict(running_seen=now - 600)) == ""
    assert d(st=None, rec=dict(running_seen=now - 1500, status_seen=now - 1400)) == ""   # 一度届いた台は消さない


def test_finalize_costs(env, monkeypatch):
    now = time.time()
    state.update("vast-1", project="gravy", created=now - 3600, max_usd=2.0, max_hours=3, cost_per_hr=0.5, keep_alive_min=2)
    ctl.finalize("vast-1", ended=now)
    assert state.load()["vast-1"]["final_cost"] == pytest.approx(0.5, abs=0.01) and state.load()["vast-1"]["closed"]
    # 自分で消えた台: status.json の finished の時刻から
    state.update("vast-2", project="gravy", created=now - 7200, max_usd=2.0, max_hours=3, cost_per_hr=0.5, keep_alive_min=2, out_repo="r/o")
    ctl.finalize("vast-2", status=dict(pod="vast-2", state="finished", at=now - 3600 - 420))
    assert state.load()["vast-2"]["final_cost"] == pytest.approx(0.5, abs=0.01)
    # 分からなければ上限
    state.update("vast-3", project="gravy", created=now - 600, max_usd=1.5, cost_per_hr=0.5)
    ctl.finalize("vast-3", status={})
    assert state.load()["vast-3"]["final_cost"] == 1.5
    # 今月の費用（終わった台は実績）
    assert state.month_spend(state.load()) == pytest.approx(0.5 + 0.5 + 1.5, abs=0.02)


def test_state_keeps_other_records(env):
    with open(state.state_path(), "w") as f:
        json.dump({"vast-9": {"name": "iar-job", "created": time.time(), "max_usd": 0.9}}, f)
    state.update("vast-10", project="gravy", created=time.time(), max_usd=1.0)
    s = state.load()
    assert s["vast-9"]["name"] == "iar-job" and set(state.gravy_records(s)) == {"vast-10"}
    state.add_bad_machine(123, "slow", "vast-10")
    state.add_bad_machine("x", "ignored")
    assert state.bad_machines() == [123]
    assert state.bad_machines(now=time.time() + 15 * 86400) == []


def test_redact(monkeypatch):
    monkeypatch.setenv("HF_TOKEN", FAKE_HF)
    t = api.redact(f"err https://user:{FAKE_GH}@github.com/x Bearer abc.def {FAKE_HF}")
    assert FAKE_GH not in t and FAKE_HF not in t and "abc.def" not in t


def test_latest_per_dir():
    cks = [("p/a/ckpt_000010.pt", 1), ("p/a/ckpt_000002.pt", 1), ("p/b/ckpt_000005.pt", 1)]
    assert ctl.latest_per_dir(cks) == [("p/a/ckpt_000010.pt", 1), ("p/b/ckpt_000005.pt", 1)]


# ---------------- 台の中の同期（HF は差し替え） ----------------
class FakeHf:
    def __init__(self):
        self.commits = []

    def create_commit(self, repo_id, repo_type, operations, commit_message):
        self.commits.append((repo_id, [o["path_in_repo"] for o in operations]))


def test_sync_text_and_ckpt(tmp_path, monkeypatch):
    out = tmp_path / "out"
    (out / "run").mkdir(parents=True)
    (out / "status.json").write_text('{"state":"running"}')
    (out / "run" / "log.jsonl").write_text('{"it":1}\n')
    (out / "run" / "ckpt_000001.pt").write_bytes(b"\0" * 100)
    (out / "run" / "ckpt_000002.pt.tmp").write_bytes(b"\0" * 100)   # 書きかけは上げない
    (out / "big.txt").write_bytes(b"x\n" * (sync.BIG // 2 + 10))
    monkeypatch.setenv("OUT_REPO", "o/out")
    monkeypatch.setenv("CKPT_REPO", "o/ckpt")
    monkeypatch.setenv("CKPT_PREFIX", "gravy/r1")
    hf = FakeHf()
    s = sync.Syncer(str(out), "vast-1", api=hf, op=lambda **k: k)
    assert s.push_ckpt() == 1
    assert hf.commits[-1] == ("o/ckpt", ["gravy/r1/run/ckpt_000001.pt"])
    assert json.loads((out / sync.CKPT_LIST).read_text())["files"] == ["run/ckpt_000001.pt"]
    assert s.push_ckpt() == 0                                     # 同じものは上げ直さない
    s.push_text(big_due=False)
    paths = hf.commits[-1][1]
    assert hf.commits[-1][0] == "o/out" and "vast-1/status.json" in paths and "vast-1/run/log.jsonl" in paths
    assert "vast-1/big.txt" not in paths and not any(p.endswith(".pt") or p.endswith(".tmp") for p in paths)
    s.push_text(big_due=True)
    assert hf.commits[-1][1] == ["vast-1/big.txt"]               # 変わっていないものは上げ直さない
    # 学習側の --keep で古い ckpt が消えても、HF に上げたものは残す（消す操作をしない）
    (out / "run" / "ckpt_000001.pt").unlink()
    (out / "run" / "ckpt_000003.pt").write_bytes(b"\0" * 10)
    s.push_ckpt()
    assert hf.commits[-1][1] == ["gravy/r1/run/ckpt_000003.pt"]


def test_sync_failure_does_not_stop(tmp_path, monkeypatch, capsys):
    (tmp_path / "status.json").write_text("{}")
    monkeypatch.setenv("OUT_REPO", "o/out")

    class Bad:
        def create_commit(self, **k):
            raise OSError("network")
    s = sync.Syncer(str(tmp_path), "vast-1", api=Bad(), op=lambda **k: k)
    s.step(time.time(), True, True)   # 例外を外に出さない
    assert "text failed" in capsys.readouterr().out
    assert s.sent_text == {}           # 失敗したものは次の周でまた上げる


def test_read_text_tail_and_binary(tmp_path):
    p = tmp_path / "a.txt"
    p.write_bytes(b"line\n" * (sync.TAIL_MAX // 5 + 100))
    b = sync.read_text(str(tmp_path), "a.txt")
    assert len(b) <= sync.TAIL_MAX and b.startswith(b"line\n")
    (tmp_path / "b.txt").write_bytes(b"ab\0cd")
    assert sync.read_text(str(tmp_path), "b.txt") is None
