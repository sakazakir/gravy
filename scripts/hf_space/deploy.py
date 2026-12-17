"""Hugging Face Spaces に Gravy の対戦サーバー（play/）を立てる・入れ替える。

    pip install 'huggingface_hub>=0.25'
    HF_TOKEN=... PLAY_KEY=... \\
      python3 -m scripts.hf_space.deploy --user sakazaki-r --ckpt /path/ckpt_037000.pt --label "lrlow1 it37000" [--space gravy-play]

- 重みは非公開のモデルのリポジトリ <user>/iar-ckpt の <space>/ に上げる。Space は公開の Docker Space（中身は Dockerfile と
  README.md だけ）。コードは `git archive <commit>` を同じ非公開のモデルのリポジトリの <space>/src_<sha>.tar.gz に上げ、
  Space は起動のたびに実行時の secret HF_TOKEN でコードと重みを取り、エンジンをその場でビルドする。
- secret: HF_TOKEN（iar-ckpt を読む。HF_SPACE_TOKEN があればそれ）、PLAY_KEY（遊ぶ人の鍵、16 文字以上）。
  `--no-key` は鍵なし（URL を知っていれば誰でも遊べる）: Space の PLAY_KEY を消す。戻すときは PLAY_KEY を渡してもう一度打つ。
  PLAY_KEY を渡さなければ、初回だけ作って 1 回表示する（HF の secret は後から読めない）。トークンの値は表示しない。
- もう一度打つと作り直す（進行中の対局と戦績は消える）。
"""
from __future__ import annotations

import argparse
import json
import os
import re
import secrets
import subprocess

HERE = os.path.dirname(os.path.abspath(__file__))


def space_files(commit: str, src_file: str, ckpt_repo: str, ckpt_file: str, label: str, title: str, fe_file: str = "-",
                lookahead: bool = False, ckpt_old_file: str = "-", old_label: str = "", ckpt_hero_file: str = "-",
                hero_name: str = "-", hero_label: str = "") -> dict[str, str]:
    if not re.fullmatch(r"[0-9a-f]{40}", commit):
        raise ValueError(f"コミットは 40 桁の sha: {commit!r}")
    if not re.fullmatch(r"[A-Za-z0-9 ._()+/-]{0,60}", label):
        raise ValueError(f"ラベルに使えない文字: {label!r}")
    for lb in (old_label, hero_label):
        if not re.fullmatch(r"[A-Za-z0-9 ._()+/-]{0,60}", lb):
            raise ValueError(f"ラベルに使えない文字: {lb!r}")
    for v in (src_file, ckpt_repo, ckpt_file, fe_file, ckpt_old_file, ckpt_hero_file, hero_name):
        if not re.fullmatch(r"[A-Za-z0-9._/-]+", v):
            raise ValueError(f"使えない文字: {v!r}")
    with open(os.path.join(HERE, "Dockerfile")) as f:
        docker = f.read()
    for k, v in {"__COMMIT__": commit, "__SRC_FILE__": src_file, "__FE_FILE__": fe_file, "__CKPT_REPO__": ckpt_repo, "__CKPT_FILE__": ckpt_file, "__CKPT_LABEL__": label,
                 "__LOOKAHEAD__": "1" if lookahead else "0", "__CKPT_OLD_FILE__": ckpt_old_file, "__CKPT_OLD_LABEL__": old_label,
                 "__CKPT_HERO_FILE__": ckpt_hero_file, "__CKPT_HERO_NAME__": hero_name, "__CKPT_HERO_LABEL__": hero_label}.items():
        docker = docker.replace(k, v)
    assert "__COMMIT__" not in docker and "__CKPT" not in docker and "__SRC" not in docker and "__FE" not in docker and "__LOOK" not in docker
    readme = (f"---\ntitle: {json.dumps(title)}\nemoji: 🏴‍☠️\ncolorFrom: yellow\ncolorTo: gray\nsdk: docker\napp_port: 7860\nstartup_duration_timeout: 1h\n"
              f"pinned: false\n---\n\n{title} の AI と対戦するサーバー。\n")
    return {"Dockerfile": docker, "README.md": readme}


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--user", required=True)
    ap.add_argument("--space", default="gravy-play")
    ap.add_argument("--commit", default="HEAD", help="上げるコミット（手元の git archive なので push していなくてよい）")
    ap.add_argument("--ckpt", required=True, help="AI の重み（train.run の .pt）")
    ap.add_argument("--label", default="", help="画面に出す AI の名前（既定: ファイル名）")
    ap.add_argument("--title", default="Gravy Mirror")
    ap.add_argument("--fe", default=None, help="Talishar の画面（sakazakir/iar-simu の play/talishar_fe。dist/ と LICENSE など）")
    ap.add_argument("--ckpt-old", default=None, help="対局ごとに選べる古いチェックポイント（先読みなし）")
    ap.add_argument("--label-old", default="", help="古いチェックポイントの画面の名前")
    ap.add_argument("--lookahead", action="store_true", help="AI が今のターンの終わりまで先読みする（lookahead/）")
    ap.add_argument("--ckpt-hero", default=None, metavar="HERO=CKPT",
                    help="対面ごとの AI: どちらかのデッキがこのヒーローの対局はこの重み（例 levia_shadowborn_abomination=ckpt_034555.pt）")
    ap.add_argument("--label-hero", default="", help="対面ごとの AI の画面の名前")
    ap.add_argument("--no-key", action="store_true", help="鍵なしで公開する（Space の PLAY_KEY を消す）")
    ap.add_argument("--dry-run", action="store_true")
    a = ap.parse_args(argv)
    root = os.path.dirname(os.path.dirname(HERE))   # リポジトリの根（git archive をサブディレクトリだけにしない）
    commit = subprocess.check_output(["git", "-C", root, "rev-parse", a.commit], text=True).strip()
    if not os.path.exists(a.ckpt):
        raise SystemExit(f"重みが見つからない: {a.ckpt}")
    ckpt_repo = f"{a.user}/iar-ckpt"
    ckpt_file = f"{a.space}/{os.path.basename(a.ckpt)}"
    src_file = f"{a.space}/src_{commit[:12]}.tar.gz"
    if a.ckpt_old and not os.path.exists(a.ckpt_old):
        raise SystemExit(f"古い重みが見つからない: {a.ckpt_old}")
    ckpt_old_file = f"{a.space}/old_{os.path.basename(a.ckpt_old)}" if a.ckpt_old else "-"
    fe_file = f"{a.space}/talishar_fe.tar.gz" if a.fe else "-"
    hero_name, ckpt_hero = (a.ckpt_hero.split("=", 1) if a.ckpt_hero else ("-", None))
    if ckpt_hero and not os.path.exists(ckpt_hero):
        raise SystemExit(f"対面ごとの重みが見つからない: {ckpt_hero}")
    ckpt_hero_file = f"{a.space}/hero_{hero_name}_{os.path.basename(ckpt_hero)}" if ckpt_hero else "-"
    if a.fe:
        for n in ("dist/index.html", "LICENSE", "UPSTREAM", "build.sh", "patches"):   # GPL-3.0 の告知とソースの入手方法も要る
            if not os.path.exists(os.path.join(a.fe, n)):
                raise SystemExit(f"Talishar の画面のファイルがない: {a.fe}/{n}")
    files = space_files(commit, src_file, ckpt_repo, ckpt_file, a.label or os.path.basename(a.ckpt), a.title, fe_file,
                        lookahead=a.lookahead, ckpt_old_file=ckpt_old_file, old_label=a.label_old or (os.path.basename(a.ckpt_old) if a.ckpt_old else ""),
                        ckpt_hero_file=ckpt_hero_file, hero_name=hero_name,
                        hero_label=a.label_hero or (os.path.basename(ckpt_hero) if ckpt_hero else ""))
    if a.dry_run:
        for n, b in files.items():
            print(f"==== {n}\n{b}")
        return
    from huggingface_hub import CommitOperationAdd, HfApi
    hf = os.environ.get("HF_TOKEN")
    if not hf:
        raise SystemExit("環境変数 HF_TOKEN が要る")
    api = HfApi(token=hf)
    space = f"{a.user}/{a.space}"
    exists = api.repo_exists(space, repo_type="space")
    if a.no_key and os.environ.get("PLAY_KEY"):
        print("注意: --no-key なので PLAY_KEY は使わない（鍵なしで公開）")
    if not a.no_key and not os.environ.get("PLAY_KEY") and exists:
        print("注意: PLAY_KEY が無いので Space の鍵は今のまま（鍵なしにした Space は鍵なしのまま。鍵を戻すなら PLAY_KEY を渡す）")
    key, made = (None if a.no_key else os.environ.get("PLAY_KEY")), False
    if not key and not exists and not a.no_key:
        key, made = secrets.token_urlsafe(18), True
    if key and len(key) < 16:
        raise SystemExit("PLAY_KEY は 16 文字以上")
    api.create_repo(ckpt_repo, repo_type="model", private=True, exist_ok=True)
    if not api.model_info(ckpt_repo).private:   # 非公開のコードを上げるので、公開のリポジトリなら止める
        raise SystemExit(f"{ckpt_repo} が公開になっている（非公開にしてからやり直す）")
    api.upload_file(path_or_fileobj=a.ckpt, path_in_repo=ckpt_file, repo_id=ckpt_repo, repo_type="model")
    print(f"重みを上げた: {ckpt_repo}/{ckpt_file}")
    if a.ckpt_old:
        api.upload_file(path_or_fileobj=a.ckpt_old, path_in_repo=ckpt_old_file, repo_id=ckpt_repo, repo_type="model")
        print(f"古い重みを上げた: {ckpt_repo}/{ckpt_old_file}")
    if ckpt_hero:
        api.upload_file(path_or_fileobj=ckpt_hero, path_in_repo=ckpt_hero_file, repo_id=ckpt_repo, repo_type="model")
        print(f"対面ごとの重みを上げた: {ckpt_repo}/{ckpt_hero_file}")
    src = subprocess.check_output(["git", "-C", root, "archive", "--format=tar.gz", commit])   # 非公開のコード（.git なし）
    api.upload_file(path_or_fileobj=src, path_in_repo=src_file, repo_id=ckpt_repo, repo_type="model")
    print(f"コードを上げた: {ckpt_repo}/{src_file}（{len(src) // 1024} KB）")
    if a.fe:   # GPL-3.0: ビルドと一緒に LICENSE・UPSTREAM・patches・build.sh も置く（サーバーが /fe-source/ で配る）
        import io
        import tarfile
        buf = io.BytesIO()
        with tarfile.open(fileobj=buf, mode="w:gz") as tf:
            for n in ("dist", "LICENSE", "UPSTREAM", "patches", "build.sh", "README.md"):
                if os.path.exists(os.path.join(a.fe, n)):
                    tf.add(os.path.join(a.fe, n), arcname=n)
        api.upload_file(path_or_fileobj=buf.getvalue(), path_in_repo=fe_file, repo_id=ckpt_repo, repo_type="model")
        print(f"Talishar の画面を上げた: {ckpt_repo}/{fe_file}（{len(buf.getvalue()) // 1024} KB）")
    api.create_repo(space, repo_type="space", space_sdk="docker", private=False, exist_ok=True)
    for k, v in {"HF_TOKEN": os.environ.get("HF_SPACE_TOKEN") or hf, "PLAY_KEY": key}.items():
        if v:
            api.add_space_secret(space, k, v)
    if a.no_key:
        try:
            api.delete_space_secret(space, "PLAY_KEY")
            print("鍵（PLAY_KEY）を消した: 鍵なしで公開")
        except Exception:   # noqa: BLE001  無ければそのまま
            pass
    try:   # 前の版で入れた GitHub のトークンは要らない
        api.delete_space_secret(space, "GITHUB_TOKEN")
    except Exception:   # noqa: BLE001  無ければそのまま
        pass
    before = api.space_info(space).sha if exists else None
    ops = [CommitOperationAdd(path_in_repo=n, path_or_fileobj=b.encode()) for n, b in files.items()]
    info = api.create_commit(space, repo_type="space", operations=ops, commit_message=f"play {commit[:7]}")
    if exists and getattr(info, "oid", None) in (None, before):
        api.restart_space(space, factory_reboot=True)
    host = f"{a.user}-{a.space}".lower().replace("_", "-")
    print(f"ビルドを始めた: https://huggingface.co/spaces/{space}")
    print(f"遊ぶ URL: https://{host}.hf.space/" + ("?k=<PLAY_KEY>" if key else ""))
    if made:
        print(f"PLAY_KEY を新しく作った（控えておく）: {key}")


if __name__ == "__main__":
    main()
