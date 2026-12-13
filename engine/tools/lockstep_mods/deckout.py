# デッキ 0〜5 枚・手札 0〜4 枚・墓地に Ally と Tip・表向きアーセナル（山札切れと表向きアーセナルの筋）。PR #1 の第三者レビューの道具。
import random
def mod(sc, seed):
    r = random.Random(seed)
    for p in ("p1", "p2"):
        n = r.choice([0, 1, 2, 5])
        sc[p]["deck"] = sc[p]["deck"][:n]
        sc[p]["hand"] = sc[p]["hand"][: r.choice([0, 1, 4])]
        sc[p]["grave"] = ["chum_friendly_first_mate_yellow", "sawbones_dock_hand_yellow", "tip_the_barkeep_blue", "anka_drag_under_yellow"]
        sc[p]["arsenal"] = [r.choice(["conqueror_of_the_high_seas_red", "back_alley_breakline_blue", "blood_in_the_water_red", "fearless_confrontation_blue", "jittery_bones_blue"])]

_orig_mod = mod
def mod(sc, seed):
    _orig_mod(sc, seed)
    for p in ("p1", "p2"):
        extra = len(sc[p].get("grave", [])) + len(sc[p].get("allies", [])) + len(sc[p].get("arsenal", []))
        if len(sc[p]["deck"]) > 40:
            sc[p]["deck"] = sc[p]["deck"][: max(0, len(sc[p]["deck"]) - extra)]
