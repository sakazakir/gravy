"""2 席の GAE（ベクトル演算。局ごとの Python ループなし。時間方向にだけ T 回まわす）。

1 つの環境の中で手番の席が入れ替わる。各席について「自分の判断の列」に沿って GAE を計算し、
相手の判断は環境の遷移とみなす。報酬は終局の勝敗だけ（席 p から見て +1/-1/0）。

時刻 t の判断（席 s、価値 v_t は s から見た値）について、同じ局で s が次に判断する時刻を t' とすると
    δ_t = R_t + γ·v_{t'} − v_t          （t' が無く局が終わるなら R_t = 終局の結果、v_{t'} = 0）
    A_t = δ_t + γλ·A_{t'}
γ は「自分の判断 1 回ごと」に掛ける（報酬が終局だけなので γ=1 を推奨）。

ロールアウトの切れ目（時刻 T、手番の席 s_T）での打ち切り値:
- 席 s_T: 次の判断は時刻 T そのものなので v_{t'} = V(状態_T)（critic は s_T から見た値）。
- 相手の席: 次の判断は T より後のどこか。critic が full-information（隠れ情報込み）で零和なので、
  相手から見た期待値は −V(状態_T) で与えられる（同じ状態・同じ方策の下での期待値の符号違い）。
  γ=1 ならこれは偏りのない推定。γ<1 では、相手が次に判断するまでの自分の判断回数のぶんだけ割引がずれる（小さい）。
- どちらの席も、切れ目の先の A は 0 とする（通常の打ち切りと同じ。λ<1 の分だけ偏る）。
"""
from __future__ import annotations

import torch


def two_seat_gae(
    seat: torch.Tensor,  # (T, N) 判断した席 0/1
    value: torch.Tensor,  # (T, N) 判断した席から見た V
    done: torch.Tensor,  # (T, N) その手で局が終わった（1）
    result: torch.Tensor,  # (T, N) 終わった局の 席 0 から見た勝敗 +1/-1/0
    last_seat: torch.Tensor,  # (N,) 時刻 T に判断する席
    last_value: torch.Tensor,  # (N,) 時刻 T の V（last_seat から見た値）
    gamma: float = 1.0,
    lam: float = 0.95,
) -> torch.Tensor:
    """優位 A（形は (T, N)、席ごとの判断の列に沿った GAE）を返す。収益（価値の目標）は A + value。"""
    T, N = seat.shape
    dev = value.device
    f = torch.float32
    s_last = last_seat.long()
    v_last = last_value.to(f)
    # carry[p, i] = 席 p の「次の判断」の情報（R: それまでに受ける報酬、V: 次の判断の価値、A: 次の判断の優位）
    cR = torch.zeros(2, N, device=dev, dtype=f)
    cV = torch.stack([torch.where(s_last == 0, v_last, -v_last), torch.where(s_last == 1, v_last, -v_last)])
    cA = torch.zeros(2, N, device=dev, dtype=f)
    adv = torch.empty(T, N, device=dev, dtype=f)
    seat_l = seat.long()
    done_b = done.bool()
    res = result.to(f)
    v = value.to(f)
    gl = gamma * lam
    for t in range(T - 1, -1, -1):
        d = done_b[t]  # 毎回 where を通す（GPU で any() の同期を避ける）
        r0 = res[t]
        cR = torch.where(d, torch.stack([r0, -r0]), cR)
        cV = torch.where(d, 0.0, cV)
        cA = torch.where(d, 0.0, cA)
        s = seat_l[t][None]
        R = cR.gather(0, s)[0]
        Vn = cV.gather(0, s)[0]
        An = cA.gather(0, s)[0]
        A = R + gamma * Vn - v[t] + gl * An
        adv[t] = A
        cR.scatter_(0, s, 0.0)
        cV.scatter_(0, s, v[t][None])
        cA.scatter_(0, s, A[None])
    return adv
