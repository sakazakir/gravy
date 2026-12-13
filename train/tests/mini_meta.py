"""テスト用の小さな「相手のリストの組」（v1 のカードだけ）と、そのメタファイル（data/decks_meta/mirror_1207.json と同じ形）。

v1.1 のカードの実装が統合されるまで data/decks/mirror_1207/ のリストは VecEnv に入らない（未実装のカードを含む）ので、
テストは GRAVY_ALLOW_UNIMPL に頼らず、基本のリストから 1〜2 枚入れ替えた v1 だけのリストで、同じ形のメタファイルを作って書く。
統合後は同じ道具がそのまま mirror_1207 で動く（形が同じ）。人間のリストを模したものではない（入れ替えは無作為）。
"""
import json
import os

import numpy as np

from train import decks as D

TRAIN = ["m01.json", "m02.json", "s001.json"]
HOLDOUT = ["m03.json", "s002.json"]
WEIGHTS = {"m01.json": 0.5, "m02.json": 0.2, "s001.json": 0.1, "m03.json": 0.15, "s002.json": 0.05}


def make(tmp_path, seed: int = 0, rel: bool = False) -> str:
    """tmp_path/decks/*.json と tmp_path/meta.json を作り、メタファイルのパスを返す。rel なら dir をメタファイルからの相対で書く。"""
    db = D.CardDB.load()
    base = D.load(D.DEFAULT_DECK)
    rng = np.random.default_rng(seed)
    d = os.path.join(str(tmp_path), "decks")
    os.makedirs(d, exist_ok=True)
    seen = {D.key(base)}
    for f in TRAIN + HOLDOUT:
        while True:
            x = D.swap(base, int(rng.integers(1, 3)), db.main_pool(), rng, db)
            if D.key(x) not in seen:
                break
        seen.add(D.key(x))
        D.save(x, os.path.join(d, f), name=f"テスト用 {f}")
    meta = {"dir": "decks" if rel else d, "mirror_share": 0.5, "split": {"train": TRAIN, "holdout": HOLDOUT}, "weights": WEIGHTS}
    p = os.path.join(str(tmp_path), "meta.json")
    json.dump(meta, open(p, "w"), ensure_ascii=False, indent=1)
    return p
