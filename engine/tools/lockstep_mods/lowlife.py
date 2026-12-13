# ライフ 2〜6・場に Ally 2 体・墓地あり（リーサル前後の筋）。PR #1 の第三者レビューの道具。
import random
def mod(sc, seed):
    r = random.Random(seed)
    for p in ("p1", "p2"):
        sc[p]["life"] = r.choice([2, 3, 4, 5, 6])
        sc[p]["allies"] = r.sample(["chum_friendly_first_mate_yellow", "sawbones_dock_hand_yellow", "riggermortis_yellow", "anka_drag_under_yellow", "scooba_salty_sea_dog_yellow"], 2)
        sc[p]["grave"] = ["sawbones_dock_hand_yellow", "tip_the_barkeep_blue"]

_orig_mod = mod
def mod(sc, seed):
    _orig_mod(sc, seed)
    for p in ("p1", "p2"):
        extra = len(sc[p].get("grave", [])) + len(sc[p].get("allies", [])) + len(sc[p].get("arsenal", []))
        if len(sc[p]["deck"]) > 40:
            sc[p]["deck"] = sc[p]["deck"][: max(0, len(sc[p]["deck"]) - extra)]
