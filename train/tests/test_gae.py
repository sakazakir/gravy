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
