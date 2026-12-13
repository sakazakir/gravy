# 場に Ally 4〜8 体・墓地に watery grave の Ally 全種と Golden Tipple・表向きアーセナル（多数の Ally の筋。--policy aggro で回す）。PR #1 の第三者レビューの道具。
import random
AL = ["chum_friendly_first_mate_yellow", "sawbones_dock_hand_yellow", "riggermortis_yellow", "anka_drag_under_yellow", "scooba_salty_sea_dog_yellow"]
def mod(sc, seed):
    r = random.Random(seed)
    for p in ("p1", "p2"):
        sc[p]["allies"] = [r.choice(AL) for _ in range(r.choice([4, 6, 8]))]
        sc[p]["grave"] = AL + ["golden_tipple_blue"]
        sc[p]["arsenal"] = [r.choice(["fearless_confrontation_blue", "conqueror_of_the_high_seas_red", "sunken_treasure_blue", "loan_shark_yellow"])]

_orig_mod = mod
def mod(sc, seed):
    _orig_mod(sc, seed)
    for p in ("p1", "p2"):
        extra = len(sc[p].get("grave", [])) + len(sc[p].get("allies", [])) + len(sc[p].get("arsenal", []))
        if len(sc[p]["deck"]) > 40:
            sc[p]["deck"] = sc[p]["deck"][: max(0, len(sc[p]["deck"]) - extra)]
