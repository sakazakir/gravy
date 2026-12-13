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

引き分けの報酬 draw_value（既定 0 = 零和）:
- 0 でないとき、引き分け（打ち切りを含む、結果 0 の終局）では両席が draw_value を受ける。大会の勝ち点（勝ち 3・引き分け 1・負け 0）と
  同じ重みなら −1/3。零和でなくなるので、相手の席の期待値は −V では与えられない（V_相手 = −V + 2·draw_value·P(引き分け)）。
- そこで、切れ目で手番でない席の「このロールアウトで最後の判断」（その後に終局が無いもの）は、次の価値が分からないものとして
  A = 0 に固定し、学習から外す（`censored_mask`）。その席のそれより前の判断は、その最後の判断の価値を打ち切り値に使う
  （普通の打ち切りと同じ形）。外れるのは 1 局・1 ロールアウトあたり高々 1 判断（T = 32 なら約 3%）。
- 残る小さな偏り: 外れるかどうかは「その後、切れ目までにその席の判断がもう無いか」で決まり、その判断の行動（手番を渡す・パスなど）
  と相関する。手番を終える行動の一部だけが方策の勾配から落ちる。
  TODO: 根本的に直すなら、critic に引き分けの確率の頭を足して V_相手 = −V + 2·draw_value·P(引き分け) を使う。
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
    draw_value: float = 0.0,  # 引き分けの局で両席が受ける報酬（0 = 零和。0 でなければ censored_mask の判断は A = 0）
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
    nzs = float(draw_value) != 0.0
    cens = censored_mask(seat, done, last_seat) if nzs else None
    for t in range(T - 1, -1, -1):
        d = done_b[t]  # 毎回 where を通す（GPU で any() の同期を避ける）
        r0 = res[t]
        rr = torch.stack([r0, -r0])
        if nzs:
            rr = rr + torch.where(r0 == 0, float(draw_value), 0.0)[None]  # 引き分けは両席とも draw_value
        cR = torch.where(d, rr, cR)
        cV = torch.where(d, 0.0, cV)
        cA = torch.where(d, 0.0, cA)
        s = seat_l[t][None]
        R = cR.gather(0, s)[0]
        Vn = cV.gather(0, s)[0]
        An = cA.gather(0, s)[0]
        A = R + gamma * Vn - v[t] + gl * An
        if nzs:
            A = torch.where(cens[t], 0.0, A)  # 次の価値が分からない判断（−V が使えない）
        adv[t] = A
        cR.scatter_(0, s, 0.0)
        cV.scatter_(0, s, v[t][None])
        cA.scatter_(0, s, A[None])
    return adv


def censored_mask(seat: torch.Tensor, done: torch.Tensor, last_seat: torch.Tensor) -> torch.Tensor:
    """零和でない報酬（draw_value ≠ 0）で、次の価値が分からない判断の印（形は (T, N)、bool）。

    切れ目（時刻 T）で手番でない席の、このロールアウトで最後の判断のうち、その時刻以降に終局が無いもの。
    1 局・1 ロールアウトあたり高々 1 つ。two_seat_gae はここの A を 0 にするので、学習のサンプルからも外す。"""
    seat_l = seat.long()
    d = done.long()
    done_after = d.flip(0).cumsum(0).flip(0) > 0  # 時刻 t 以降（t を含む）に終局がある
    same = torch.empty_like(seat_l)
    for p in (0, 1):
        m = seat_l == p
        later = m.long().flip(0).cumsum(0).flip(0)  # 時刻 t 以降（t を含む）の席 p の判断の数
        same = torch.where(m, later, same)
    return (same == 1) & ~done_after & (seat_l != last_seat.long()[None])
