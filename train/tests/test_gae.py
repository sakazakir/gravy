"""2 席の GAE の正しさ。素朴な参照実装（局ごと・席ごとのループ）と、性質（MC 収益・繋ぎ・零和の打ち切り）で確かめる。"""
import numpy as np
import pytest
import torch

from train.envs import make_env
from train.gae import two_seat_gae


def rollout(n=64, T=200, seed=0):
    """おもちゃのゲームを無作為に進め、席・終局・結果の列を取る。"""
    env = make_env("toy", n, 1, seed)
    a = np.zeros(n, np.int64)
    seats, dones, results = [], [], []
    for t in range(T):
        seats.append(env.seat.copy())
        env.random_actions(a, seed * 7919 + t)
        env.step(a)
        dones.append(env.done.copy())
        results.append(env.result.copy())
    return (torch.from_numpy(np.stack(seats)), torch.from_numpy(np.stack(dones)), torch.from_numpy(np.stack(results)),
            torch.from_numpy(env.seat.copy()))


def reference(seat, value, done, result, last_seat, last_value, gamma, lam):
    """局ごと・席ごとに「自分の判断の列」を作って普通の GAE を回す（ループで素直に）。"""
    T, N = seat.shape
    adv = np.zeros((T, N))
    for i in range(N):
        ep = {0: [], 1: []}  # 今の局での席ごとの判断の時刻

        def finish(tail):
            # tail[p] = (R, V_next) 最後の判断の後に受ける報酬と次の価値
            for p in (0, 1):
                ts = ep[p]
                A_next = 0.0
                for j in range(len(ts) - 1, -1, -1):
                    t = ts[j]
                    if j == len(ts) - 1:
                        R, Vn = tail[p]
                    else:
                        R, Vn = 0.0, float(value[ts[j + 1], i])
                    delta = R + gamma * Vn - float(value[t, i])
                    A_next = delta + gamma * lam * A_next
                    adv[t, i] = A_next
                ep[p] = []

        for t in range(T):
            ep[int(seat[t, i])].append(t)
            if done[t, i]:
                r0 = float(result[t, i])
                finish({0: (r0, 0.0), 1: (-r0, 0.0)})
        s, v = int(last_seat[i]), float(last_value[i])
        finish({s: (0.0, v), 1 - s: (0.0, -v)})
    return adv


@pytest.mark.parametrize("gamma,lam", [(1.0, 0.95), (0.99, 0.9), (1.0, 1.0), (0.97, 0.0)])
def test_matches_reference(gamma, lam):
    seat, done, result, last_seat = rollout(n=24, T=150, seed=1)
    g = torch.Generator().manual_seed(0)
    value = torch.rand(seat.shape, generator=g) * 2 - 1
    last_value = torch.rand(seat.shape[1], generator=g) * 2 - 1
    got = two_seat_gae(seat, value, done, result, last_seat, last_value, gamma, lam).numpy()
    ref = reference(seat.numpy(), value.numpy(), done.numpy(), result.numpy(), last_seat.numpy(), last_value.numpy(),
                    gamma, lam)
    np.testing.assert_allclose(got, ref, atol=1e-5)


def episode_ids(done):
    """各時刻が属する局の番号（局ごと・環境ごと）と、その局が切れ目までに終わったか。"""
    d = done.long()
    ep = torch.cumsum(d, 0) - d  # 時刻 t の手は、t までに終わった局の数 番目の局
    finished_by_end = ep < d.sum(0, keepdim=True)
    return ep, finished_by_end


def test_lambda1_equals_monte_carlo():
    seat, done, result, last_seat = rollout(n=64, T=300, seed=2)
    value = torch.rand(seat.shape) * 2 - 1
    adv = two_seat_gae(seat, value, done, result, last_seat, torch.zeros(seat.shape[1]), 1.0, 1.0)
    ep, fin = episode_ids(done)
    # 局の結果（席 0 から見た）を各時刻へ
    T, N = seat.shape
    res_of_ep = torch.zeros(T + 1, N)
    for i in range(N):  # テストなのでループでよい
        k = 0
        for t in range(T):
            if done[t, i]:
                res_of_ep[k, i] = float(result[t, i])
                k += 1
    r0 = res_of_ep.gather(0, ep)
    mc = torch.where(seat == 0, r0, -r0)
    m = fin
    assert m.sum() > 5000
    torch.testing.assert_close((adv + value)[m], mc[m])


def test_chaining_matches_long_rollout():
    """長いロールアウトの GAE と、短く切って繋いだ GAE: 切れ目の前に終わった局の判断は完全に一致する。"""
    n, T, cut = 48, 240, 60
    seat, done, result, last_seat = rollout(n=n, T=T + 1, seed=3)
    value = torch.rand(seat.shape) * 2 - 1
    long_adv = two_seat_gae(seat[:T], value[:T], done[:T], result[:T], seat[T], value[T], 1.0, 0.9)
    pieces = []
    for s in range(0, T, cut):
        e = s + cut
        pieces.append(two_seat_gae(seat[s:e], value[s:e], done[s:e], result[s:e], seat[e], value[e], 1.0, 0.9))
    short_adv = torch.cat(pieces)
    # 各片の中で終わった局（片の切れ目を跨がない局）
    ok = torch.zeros(T, n, dtype=torch.bool)
    for s in range(0, T, cut):
        e = s + cut
        _, fin = episode_ids(done[s:e])
        ok[s:e] = fin
    assert ok.sum() > 3000
    torch.testing.assert_close(short_adv[ok], long_adv[ok])
    # λ=0 なら、切れ目で手番の席の最後の判断も一致する（打ち切り値 V(状態_T) が次の判断の価値そのもの）
    la = two_seat_gae(seat[:T], value[:T], done[:T], result[:T], seat[T], value[T], 1.0, 0.0)
    pa = torch.cat([two_seat_gae(seat[s:s + cut], value[s:s + cut], done[s:s + cut], result[s:s + cut],
                                 seat[s + cut], value[s + cut], 1.0, 0.0) for s in range(0, T, cut)])
    diff = (la - pa).abs() > 1e-6
    # 違うのは「切れ目で手番でない席」の、切れ目の前の最後の判断だけ（局・席あたり高々 1 つ）
    for s in range(cut, T, cut):
        blk = diff[s - cut:s]
        assert int(blk.sum(0).max()) <= 1
        for i in torch.nonzero(blk.any(0)).flatten().tolist():
            t = int(torch.nonzero(blk[:, i]).flatten()[0]) + s - cut
            assert int(seat[t, i]) != int(seat[s, i])


def test_zero_sum_bootstrap_with_oracle_value():
    """価値が本当の結果（神託）なら、打ち切りの有無に依らず全部の優位が 0。相手の席の −V の符号の確認。"""
    n, T, cut = 32, 400, 50
    seat, done, result, last_seat = rollout(n=n, T=T + 1, seed=4)
    ep, fin = episode_ids(done)
    res_of_ep = torch.zeros(T + 2, n)
    for i in range(n):
        k = 0
        for t in range(T + 1):
            if done[t, i]:
                res_of_ep[k, i] = float(result[t, i])
                k += 1
    r0 = res_of_ep.gather(0, ep)
    oracle = torch.where(seat == 0, r0, -r0)
    known = fin  # 結果が分かっている時刻だけ
    for s in range(0, T - cut, cut):
        e = s + cut
        adv = two_seat_gae(seat[s:e], oracle[s:e], done[s:e], result[s:e], seat[e], oracle[e], 1.0, 0.95)
        m = known[s:e] & known[e][None]
        torch.testing.assert_close(adv[m], torch.zeros_like(adv[m]))


# ---- 零和でない報酬（引き分けは両席とも draw_value）----

def synth(n=40, T=120, seed=0, p_done=0.05, p_draw=0.35):
    """席・終局・結果の列を乱数で作る（引き分けを多めに）。GAE の計算だけを確かめるので、ゲームは要らない。"""
    g = torch.Generator().manual_seed(seed)
    seat = (torch.rand(T, n, generator=g) < 0.5).to(torch.uint8)
    # 同じ席が続くようにする（実際の対局に近い形）
    keep = torch.rand(T, n, generator=g) < 0.7
    for t in range(1, T):
        seat[t] = torch.where(keep[t], seat[t - 1], seat[t])
    done = (torch.rand(T, n, generator=g) < p_done).to(torch.uint8)
    u = torch.rand(T, n, generator=g)
    res = torch.where(u < p_draw, 0, torch.where(u < p_draw + (1 - p_draw) / 2, 1, -1)).to(torch.int8)
    result = res * done.to(torch.int8)
    last_seat = (torch.rand(n, generator=g) < 0.5).to(torch.uint8)
    return seat, done, result, last_seat


def reference_nzs(seat, value, done, result, last_seat, last_value, gamma, lam, c):
    """零和でない報酬の参照実装: 引き分けは両席とも c。切れ目で手番でない席の最後の判断は A = 0（次の価値が分からない）。"""
    T, N = seat.shape
    adv = np.zeros((T, N))
    cens = np.zeros((T, N), bool)
    for i in range(N):
        ep = {0: [], 1: []}

        def finish(tail):
            for p in (0, 1):
                ts = ep[p]
                A_next = 0.0
                for j in range(len(ts) - 1, -1, -1):
                    t = ts[j]
                    if j == len(ts) - 1:
                        if tail[p] is None:
                            cens[t, i] = True
                            adv[t, i] = 0.0
                            A_next = 0.0
                            continue
                        R, Vn = tail[p]
                    else:
                        R, Vn = 0.0, float(value[ts[j + 1], i])
                    delta = R + gamma * Vn - float(value[t, i])
                    A_next = delta + gamma * lam * A_next
                    adv[t, i] = A_next
                ep[p] = []

        for t in range(T):
            ep[int(seat[t, i])].append(t)
            if done[t, i]:
                r0 = float(result[t, i])
                pen = c if r0 == 0 else 0.0
                finish({0: (r0 + pen, 0.0), 1: (-r0 + pen, 0.0)})
        s, v = int(last_seat[i]), float(last_value[i])
        finish({s: (0.0, v), 1 - s: None})
    return adv, cens


@pytest.mark.parametrize("gamma,lam,c", [(1.0, 0.95, -1 / 3), (0.99, 0.9, -1.0), (1.0, 1.0, -1 / 3), (0.97, 0.0, 0.25)])
def test_draw_value_matches_reference(gamma, lam, c):
    from train.gae import censored_mask

    seat, done, result, last_seat = synth(seed=11)
    g = torch.Generator().manual_seed(5)
    value = torch.rand(seat.shape, generator=g) * 2 - 1
    last_value = torch.rand(seat.shape[1], generator=g) * 2 - 1
    got = two_seat_gae(seat, value, done, result, last_seat, last_value, gamma, lam, draw_value=c).numpy()
    ref, cens = reference_nzs(seat.numpy(), value.numpy(), done.numpy(), result.numpy(), last_seat.numpy(),
                              last_value.numpy(), gamma, lam, c)
    np.testing.assert_allclose(got, ref, atol=1e-5)
    m = censored_mask(seat, done, last_seat).numpy()
    np.testing.assert_array_equal(m, cens)
    assert 0 < m.sum() <= seat.shape[1] and m.sum(0).max() == 1  # 1 局・1 ロールアウトあたり高々 1 つ
    assert (got[m] == 0).all()
    # 引き分けの値が効いている（0 のときと違う）。0 のときは今までの零和の計算そのもの
    zs = two_seat_gae(seat, value, done, result, last_seat, last_value, gamma, lam).numpy()
    assert np.abs(got - zs).max() > 0.1
    np.testing.assert_array_equal(two_seat_gae(seat, value, done, result, last_seat, last_value, gamma, lam, draw_value=0.0).numpy(), zs)


def test_draw_value_oracle_gives_zero_advantage():
    """価値が「自分の席の本当の収益」（引き分けは両席とも c）なら、結果が分かっている判断の優位は全部 0。
    零和の −V を使うと、引き分けの局の相手の席でずれる（それを使っていないことの確認）。"""
    c = -1 / 3
    n, T, cut = 40, 400, 50
    seat, done, result, _ = synth(n=n, T=T + 1, seed=21)
    ep, fin = episode_ids(done)
    res_of_ep = torch.zeros(T + 2, n)
    for i in range(n):
        k = 0
        for t in range(T + 1):
            if done[t, i]:
                res_of_ep[k, i] = float(result[t, i])
                k += 1
    r0 = res_of_ep.gather(0, ep)
    oracle = torch.where(seat == 0, r0, -r0) + torch.where(r0 == 0, c, 0.0)
    checked = 0
    for s in range(0, T - cut, cut):
        e = s + cut
        adv = two_seat_gae(seat[s:e], oracle[s:e], done[s:e], result[s:e], seat[e], oracle[e], 1.0, 0.95, draw_value=c)
        m = fin[s:e] & fin[e][None]
        torch.testing.assert_close(adv[m], torch.zeros_like(adv[m]), atol=1e-6, rtol=0)
        checked += int(m.sum())
        # 零和の打ち切り（−V）だと、引き分けで終わる局の相手の席の判断がずれる
        bad = two_seat_gae(seat[s:e], oracle[s:e], done[s:e], result[s:e], seat[e], oracle[e], 1.0, 0.95)
        assert (bad[m].abs() > 1e-3).any()
    assert checked > 5000
