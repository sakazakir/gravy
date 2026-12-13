# 守り寄り: ブロックを全部出す・防御反応/インスタント/Ally の Instant を優先、攻撃対象は Ally を優先。墓地あり。
import random
AL = ["chum_friendly_first_mate_yellow", "sawbones_dock_hand_yellow", "riggermortis_yellow", "anka_drag_under_yellow", "scooba_salty_sea_dog_yellow"]
def mod(sc, seed):
    r = random.Random(seed)
    for p in ("p1", "p2"):
        sc[p]["allies"] = r.sample(AL, 3)
        sc[p]["grave"] = ["tip_the_barkeep_blue", "sawbones_dock_hand_yellow", "chum_friendly_first_mate_yellow"]
        sc[p]["deck"] = sc[p]["deck"][: len(sc[p]["deck"]) - 6]
def sc_(n):
    t = n.get("t")
    if t == "block": return 9
    if t == "button" and n.get("label") == "Instant": return 7
    if t == "ally": return 6
    if t == "play" and n.get("card") in ("blood_in_the_water_red", "fearless_confrontation_blue"): return 8
    if t == "ability": return 5
    if t == "item": return 4
    if t == "choose" and n.get("zone") == "theirally": return 6
    if t == "choose" and n.get("zone") == "effect": return 3
    if t == "play": return 3
    if t == "pass": return 0
    return 1
def policy(el, ts, rng):
    if rng.random() < 0.25: return el[rng.randrange(len(el))]
    b = max(sc_(n) for _, n in el)
    c = [x for x in el if sc_(x[1]) == b]
    return c[rng.randrange(len(c))]
