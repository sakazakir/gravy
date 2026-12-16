"""方策と価値の MLP（既定はトークン列・Transformer なし）。

- 入力は u8 の観測。デバイス上で float にして係数を掛ける（固定の正規化。学習で変わらない）。係数は `scale`（次元ごと。
  gravy は obs_layout の 1/最大値）があればそれ、無ければ一律 `obs_scale`。
- 方策は観測だけを見て N_ACTIONS 個の logits を出し、非合法な行動は MASK_VALUE で塞ぐ。
- 価値（critic）は 観測＋critic 用の追加（相手の手札など隠れ情報）を見る別の MLP。値は「手番の席から見た勝敗の期待値」（-1..1）。
- AMP（autocast）と torch.compile は `Agent` の引数で切り替える。
- 方策の頭は 2 通り（`head`）:
  - `linear`: 最後の層が `Linear(width, N_ACTIONS)`。
  - `shared`: カードに結び付く行動は `logit(種類, カード) = q_種類(h) · e_カード + b_行動`（カードの埋め込み e を種類の間で共有。
    q_種類 は Linear(width, 種類の数 × card_dim)）。カードに結び付かない行動（パス、はい/いいえ、ボタン、スロット）は普通の線形。
    種類は action_table の (kind, zone) の組（A_CHOOSE はゾーンごとに別の種類）。あまり出ない (種類, カード) の組も、
    同じカードの他の種類での学習から埋め込みを借りられる。
- 足せる部品（既定は無し。無ければ今までと同じ MLP で、重みの名前も同じ）:
  - `res_blocks` / `v_res_blocks`: 幹（最後の隠れ層）と頭の間に残差ブロック `x + α·W2·ReLU(W1·LayerNorm(x))`（α は 0 で始まる）を足す。
  - `attn`: カードの種類ごとのトークンに attention をかける枝（`CardAttention`）を足す。
  どちらも出力に 0 で始まるスカラーを掛けるので、足した直後は足す前と同じ関数（学習済みの重みに後から足せる。`train/surgery.py`）。
"""
from __future__ import annotations

import contextlib

import torch
import torch.nn as nn
import torch.nn.functional as F

MASK_VALUE = -1e9


def mlp(inp: int, width: int, depth: int, out: int, out_gain: float = 1.0) -> nn.Sequential:
    layers: list[nn.Module] = []
    d = inp
    for _ in range(depth):
        lin = nn.Linear(d, width)
        nn.init.orthogonal_(lin.weight, gain=2**0.5)
        nn.init.zeros_(lin.bias)
        layers += [lin, nn.ReLU()]
        d = width
    last = nn.Linear(d, out)
    nn.init.orthogonal_(last.weight, gain=out_gain)
    nn.init.zeros_(last.bias)
    layers.append(last)
    return nn.Sequential(*layers)


class ResBlock(nn.Module):
    """残差ブロック: x + α·W2·ReLU(W1·LayerNorm(x))（LayerNorm を枝の入口に置く形）。α は 0 で始まるスカラー（ReZero）なので、
    足した直後は恒等。W2 を 0 で始める形にしないのは、学習済みの重み（Adam のステップ数が大きい）に足したとき、状態が空の W2 だけが
    最初の更新から 1 成分あたりほぼ学習率ずつ同じ向きに動き、密な入力を通して隠れ状態を一度に大きく動かすため（PR #18 のレビューで
    計測: 最初の反復の KL が対照の約 120 倍）。α なら最初の更新はスカラー 1 つ分で、枝は少しずつ効き始める。"""

    def __init__(self, d: int, expand: int = 2):
        super().__init__()
        self.norm = nn.LayerNorm(d)
        self.fc1 = nn.Linear(d, d * expand)
        self.fc2 = nn.Linear(d * expand, d)
        nn.init.orthogonal_(self.fc1.weight, gain=2**0.5)
        nn.init.zeros_(self.fc1.bias)
        nn.init.orthogonal_(self.fc2.weight, gain=1.0)
        nn.init.zeros_(self.fc2.bias)
        self.alpha = nn.Parameter(torch.zeros(()))

    def forward(self, x: torch.Tensor) -> torch.Tensor:
        return x + self.alpha.to(x.dtype) * self.fc2(F.relu(self.fc1(self.norm(x))))


class _AttnBlock(nn.Module):
    """全トークンの自己 attention と小さい MLP（どちらも LayerNorm を入口に置く残差）。"""

    def __init__(self, d: int, heads: int, expand: int):
        super().__init__()
        self.heads = heads
        self.n1 = nn.LayerNorm(d)
        self.qkv = nn.Linear(d, 3 * d)
        self.proj = nn.Linear(d, d)
        self.n2 = nn.LayerNorm(d)
        self.fc1 = nn.Linear(d, expand * d)
        self.fc2 = nn.Linear(expand * d, d)

    def forward(self, t: torch.Tensor) -> torch.Tensor:
        B, T, d = t.shape
        q, k, v = self.qkv(self.n1(t)).view(B, T, 3, self.heads, d // self.heads).permute(2, 0, 3, 1, 4)
        a = F.scaled_dot_product_attention(q, k, v)  # (B, 頭, T, d/頭)
        t = t + self.proj(a.transpose(1, 2).reshape(B, T, d))
        return t + self.fc2(F.relu(self.fc1(self.n2(t))))


class CardAttention(nn.Module):
    """カードの種類ごとのトークン（n_cards 個）と文脈トークン 1 個に attention をかける枝。

    - カード c のトークン = Linear(観測の中でカード c に当たる次元を集めたもの) + カードの埋め込み。集める次元は `segs` で決まる:
      (開始位置, 0) は長さ n_cards の枚数の区間（カード c は 開始 + c − 1）、(開始位置, 1) は長さ n_cards + 1 の one-hot（カード c は 開始 + c）。
      位置は、このネットが見る入力（方策は観測、価値は 観測＋critic の追加）の中の添字。
    - 文脈トークン = 幹の隠れ状態 h の射影（場・フェイズなど、カードの区間に無い情報はここから入る）。
    - `layers` 回の自己 attention の後、文脈トークンから全トークンへの attention で読み出す。
    - 出すもの: (1) h に足す差分（width 次元）。(2) `action_table` があれば、カードに結び付く行動の logit の差分
      `q_種類 · カード c のトークン`（(種類, カード) は action_table から）。どちらも 0 で始まるスカラー（`g_h`・`g_l`）を掛ける
      （ResBlock と同じ理由で、出力の重みは 0 にしない）。
    """

    def __init__(self, segs, n_cards: int, width: int, d: int = 64, heads: int = 4, layers: int = 1, expand: int = 2,
                 action_table=None):
        super().__init__()
        if d % heads:
            raise ValueError(f"attn の次元 {d} が頭の数 {heads} で割り切れない")
        if not segs:
            raise ValueError("attn にはカードの区間（segs）が要る")
        self.n_cards, self.n_feat, self.d, self.heads = n_cards, len(segs), d, heads
        idx = torch.tensor([[int(off) + c - 1 + int(kind) for off, kind in segs] for c in range(1, n_cards + 1)], dtype=torch.int64)
        self.register_buffer("idx", idx.reshape(-1), persistent=False)
        self.feat = nn.Linear(self.n_feat, d)
        self.card_emb = nn.Parameter(torch.randn(n_cards, d) * 0.02)
        self.ctx = nn.Linear(width, d)
        self.blocks = nn.ModuleList([_AttnBlock(d, heads, expand) for _ in range(layers)])
        self.rn = nn.LayerNorm(d)
        self.rq = nn.Linear(d, d)
        self.rkv = nn.Linear(d, 2 * d)
        self.out = nn.Linear(2 * d, width)
        nn.init.orthogonal_(self.out.weight, gain=1.0)
        nn.init.zeros_(self.out.bias)
        self.g_h = nn.Parameter(torch.zeros(()))
        self.n_types = 0
        if action_table is not None:
            t = torch.as_tensor(action_table, dtype=torch.int64)[:, :3]
            card = t[:, 2]
            ok = (card >= 1) & (card <= n_cards)  # トークンのあるカードに結び付く行動だけ
            types = sorted({(int(k), int(z)) for k, z in t[ok, :2].tolist()})
            tmap = {k: i for i, k in enumerate(types)}
            self.n_types = len(types)
            # 行動ごとに、平らにした (カード, 種類) の位置。トークンの無い行動は末尾の 0 の列を指す
            g = torch.full((t.shape[0],), n_cards * max(self.n_types, 1), dtype=torch.int64)
            for a in ok.nonzero().squeeze(-1).tolist():
                g[a] = (int(card[a]) - 1) * self.n_types + tmap[(int(t[a, 0]), int(t[a, 1]))]
            self.register_buffer("act_idx", g, persistent=False)
            self.q = nn.Parameter(torch.randn(max(self.n_types, 1), d) / d**0.5)
            self.g_l = nn.Parameter(torch.zeros(()))

    def forward(self, x: torch.Tensor, h: torch.Tensor):
        """x: (B, 入力) 係数を掛けた後の float、h: (B, width)。戻り値は (h に足す差分, logit の差分 か None)。"""
        B = x.shape[0]
        f = x.index_select(1, self.idx).view(B, self.n_cards, self.n_feat)
        tok = self.feat(f)
        tok = tok + self.card_emb.to(tok.dtype)
        t = torch.cat([self.ctx(h).unsqueeze(1).to(tok.dtype), tok], dim=1)  # (B, 1 + n_cards, d)
        for blk in self.blocks:
            t = blk(t)
        tn = self.rn(t)
        H, d = self.heads, self.d
        T = t.shape[1]
        q = self.rq(tn[:, :1]).view(B, 1, H, d // H).transpose(1, 2)
        k, v = self.rkv(tn).view(B, T, 2, H, d // H).permute(2, 0, 3, 1, 4)
        pooled = F.scaled_dot_product_attention(q, k, v).transpose(1, 2).reshape(B, d)
        dh = self.out(torch.cat([tn[:, 0].to(pooled.dtype), pooled], dim=-1))
        dh = self.g_h.to(dh.dtype) * dh
        if not self.n_types:
            return dh, None
        s = torch.matmul(tn[:, 1:], self.q.to(tn.dtype).t()).reshape(B, self.n_cards * self.n_types)
        s = self.g_l.to(s.dtype) * torch.cat([s, s.new_zeros(B, 1)], dim=1)
        return dh, s.index_select(1, self.act_idx)


class SharedCardHead(nn.Module):
    """h (B, width) → logits (B, N_ACTIONS)。action_table は (N_ACTIONS, 3 以上) の (kind, zone, card or −1, …)。最初の 3 列だけ見る
    （エンジンの表は 4 列目にその他の引数を持つ。古いチェックポイントの 3 列の表もそのまま読める）。"""

    def __init__(self, width: int, action_table, card_dim: int = 32):
        super().__init__()
        t = torch.as_tensor(action_table, dtype=torch.int64)[:, :3]
        n = t.shape[0]
        card = t[:, 2]
        is_card = card >= 0
        card_idx = is_card.nonzero().squeeze(-1)
        other_idx = (~is_card).nonzero().squeeze(-1)
        types = sorted({(int(k), int(z)) for k, z in t[card_idx, :2].tolist()})
        tmap = {k: i for i, k in enumerate(types)}
        n_cards = int(card.max()) + 1 if len(card_idx) else 1
        type_of = torch.tensor([tmap[(int(k), int(z))] for k, z in t[card_idx, :2].tolist()], dtype=torch.int64)
        self.n_types, self.n_cards, self.card_dim = len(types), n_cards, card_dim
        # 平らにした (種類, カード) の位置
        self.register_buffer("flat", type_of * n_cards + card[card_idx], persistent=False)
        # cat([カードの logits, その他]) を行動番号の順に並べ直す添字
        perm = torch.cat([card_idx, other_idx])
        inv = torch.empty(n, dtype=torch.int64)
        inv[perm] = torch.arange(n)
        self.register_buffer("inv", inv, persistent=False)
        self.q = nn.Linear(width, max(self.n_types, 1) * card_dim)
        nn.init.orthogonal_(self.q.weight, gain=0.01)
        nn.init.zeros_(self.q.bias)
        self.emb = nn.Parameter(torch.randn(n_cards, card_dim) / card_dim**0.5)
        self.card_bias = nn.Parameter(torch.zeros(len(card_idx)))
        self.other = nn.Linear(width, max(len(other_idx), 1))
        nn.init.orthogonal_(self.other.weight, gain=0.01)
        nn.init.zeros_(self.other.bias)
        self.n_other = len(other_idx)

    def forward(self, h: torch.Tensor) -> torch.Tensor:
        B = h.shape[0]
        q = self.q(h).view(B, self.n_types, self.card_dim)
        s = torch.matmul(q, self.emb.to(q.dtype).t()).reshape(B, self.n_types * self.n_cards)  # (B, 種類 × カード)
        lc = s.index_select(1, self.flat) + self.card_bias.to(s.dtype)
        lo = self.other(h)[:, : self.n_other]
        return torch.cat([lc, lo], dim=1).index_select(1, self.inv)


class PolicyValue(nn.Module):
    def __init__(
        self,
        obs_dim: int,
        cobs_dim: int,
        n_actions: int,
        width: int = 256,
        depth: int = 2,
        v_width: int | None = None,
        v_depth: int | None = None,
        obs_scale: float = 0.125,
        scale: list | None = None,
        obs_version: int | None = None,
        head: str = "linear",
        action_table: list | None = None,
        card_dim: int = 32,
        res_blocks: int = 0,
        v_res_blocks: int | None = None,
        res_expand: int = 2,
        attn: dict | None = None,
        card_view: list | None = None,
    ):
        """res_blocks / v_res_blocks（無ければ res_blocks と同じ）: 方策 / 価値に足す残差ブロックの数。res_expand: ブロックの中の幅の倍率。
        attn: カードのトークンの attention の枝の設定（無ければ足さない）。キーは
          segs（方策の入力の中のカードの区間 [(開始, 0|1), …]）、v_segs（価値の入力 = 観測＋critic の追加 の中の区間。無ければ価値には足さない）、
          n_cards、d、heads、layers、expand、card_logits（真ならカードに結び付く行動の logit にも足す。action_table が要る）、
          action_table（card_logits 用。頭が shared なら上の action_table を使う）。
        card_view: 観測・行動番号のカードのビュー（gravy。カードの名前の列、ローカル番号 1.. の順。案 2）。ネットの形には効かず、
          チェックポイントに残して train/remap.py が写すのに使う。無ければ全カード（版 5 までは行動番号が 128 枚ぶんの固定）。"""
        super().__init__()
        self.obs_dim, self.cobs_dim, self.n_actions = obs_dim, cobs_dim, n_actions
        self.config = dict(
            obs_dim=obs_dim, cobs_dim=cobs_dim, n_actions=n_actions, width=width, depth=depth,
            v_width=v_width, v_depth=v_depth, obs_scale=obs_scale, scale=scale, obs_version=obs_version,
            head=head, action_table=action_table, card_dim=card_dim,
        )
        # 足した部品の設定は、使うときだけ config に入れる（部品の無いチェックポイントは、部品を知らない古いコードでも読める）
        v_res = res_blocks if v_res_blocks is None else v_res_blocks
        if res_blocks or v_res:
            self.config.update(res_blocks=res_blocks, v_res_blocks=v_res_blocks, res_expand=res_expand)
        if attn is not None:
            self.config.update(attn=attn)
        if card_view is not None:
            self.config.update(card_view=list(card_view))
        if scale is not None:
            if len(scale) != obs_dim + cobs_dim:
                raise ValueError(f"scale の長さ {len(scale)} != obs_dim + cobs_dim {obs_dim + cobs_dim}")
            sc = torch.tensor(scale, dtype=torch.float32)
        else:
            sc = torch.full((obs_dim + cobs_dim,), float(obs_scale))
        self.register_buffer("scale", sc, persistent=True)
        if head == "linear":
            self.pi = mlp(obs_dim, width, depth, n_actions, out_gain=0.01)
        elif head == "shared":
            if action_table is None or len(action_table) != n_actions:
                raise ValueError("head=shared には長さ N_ACTIONS の action_table が要る")
            if depth < 1:
                raise ValueError("head=shared は depth 1 以上")
            trunk = list(mlp(obs_dim, width, depth, 1))[:-1]  # 最後の Linear を除く（ReLU で終わる）
            self.pi = nn.Sequential(*trunk, SharedCardHead(width, action_table, card_dim))
        else:
            raise ValueError(f"head は linear か shared: {head}")
        vw = v_width or width
        self.v = mlp(obs_dim + cobs_dim, vw, v_depth or depth, 1, out_gain=1.0)
        # 足す部品は pi・v の後に登録する（パラメーターの並びの先頭は今までと同じ。最適化の状態を引き継ぐとき surgery がこれに頼る）
        if (res_blocks or v_res or attn is not None) and (depth < 1 or (v_depth or depth) < 1):
            raise ValueError("残差ブロック・attn を足すには depth 1 以上（幹の隠れ状態に足す）")
        self.pi_res = nn.ModuleList([ResBlock(width, res_expand) for _ in range(res_blocks)])
        self.v_res = nn.ModuleList([ResBlock(vw, res_expand) for _ in range(v_res)])
        self.pi_attn = self.v_attn = None
        if attn is not None:
            kw = dict(n_cards=int(attn["n_cards"]), d=int(attn.get("d", 64)), heads=int(attn.get("heads", 4)),
                      layers=int(attn.get("layers", 1)), expand=int(attn.get("expand", 2)))
            at = None
            if attn.get("card_logits"):
                at = attn.get("action_table") or action_table
                if at is None or len(at) != n_actions:
                    raise ValueError("attn の card_logits には長さ N_ACTIONS の action_table が要る")
            self.pi_attn = CardAttention(attn["segs"], width=width, action_table=at, **kw)
            if attn.get("v_segs"):
                self.v_attn = CardAttention(attn["v_segs"], width=vw, **kw)
        self._plain_pi = not (res_blocks or self.pi_attn is not None)
        self._plain_v = not (v_res or self.v_attn is not None)

    def _pi_forward(self, x: torch.Tensor) -> torch.Tensor:
        if self._plain_pi:
            return self.pi(x)
        n = len(self.pi) - 1
        h = x
        for i in range(n):
            h = self.pi[i](h)
        for blk in self.pi_res:
            h = blk(h)
        extra = None
        if self.pi_attn is not None:
            dh, extra = self.pi_attn(x, h)
            h = h + dh.to(h.dtype)
        lg = self.pi[n](h)
        return lg if extra is None else lg + extra.to(lg.dtype)

    def _v_forward(self, x: torch.Tensor) -> torch.Tensor:
        if self._plain_v:
            return self.v(x)
        n = len(self.v) - 1
        h = x
        for i in range(n):
            h = self.v[i](h)
        for blk in self.v_res:
            h = blk(h)
        if self.v_attn is not None:
            dh, _ = self.v_attn(x, h)
            h = h + dh.to(h.dtype)
        return self.v[n](h)

    def logits(self, obs: torch.Tensor, mask: torch.Tensor) -> torch.Tensor:
        """obs: (B, OBS) u8、mask: (B, A) u8/bool → マスク済みの logits（float32）。"""
        x = obs.float() * self.scale[: self.obs_dim]
        lg = self._pi_forward(x).float()
        return lg.masked_fill(mask == 0, MASK_VALUE)

    def value(self, obs: torch.Tensor, cobs: torch.Tensor) -> torch.Tensor:
        x = torch.cat([obs, cobs], dim=-1).float() * self.scale
        return torch.tanh(self._v_forward(x).float().squeeze(-1))


def sample_masked(logits: torch.Tensor, greedy: bool = False):
    """マスク済み logits から行動を選ぶ。戻り値は (行動 int64, その log 確率)。

    逆累積分布で 1 行に乱数 1 個（Gumbel-max は行動の数だけ乱数と log が要り、行動 400 で約 3 倍遅い）。
    塞いだ行動は確率 0 なので累積が平らになり、u > 0 なら選ばれない。
    """
    logp_all = F.log_softmax(logits, dim=-1)
    if greedy:
        a = logits.argmax(-1)
    else:
        # logp_all.exp() は -1e9 の所で遅い経路に入る（CPU で約 20 倍遅い）ので softmax を別に取る
        c = F.softmax(logits, dim=-1).cumsum(-1)
        u = torch.rand(c.shape[0], 1, device=c.device, dtype=c.dtype).clamp_(min=1e-7) * c[:, -1:]
        a = torch.searchsorted(c, u).squeeze(-1).clamp_(max=logits.shape[-1] - 1)
    return a, logp_all.gather(-1, a[:, None]).squeeze(-1)


def masked_entropy(logits: torch.Tensor) -> torch.Tensor:
    logp = F.log_softmax(logits, dim=-1)
    p = F.softmax(logits, dim=-1)  # logp.exp() は塞いだ所（-1e9）で遅い
    return -(p * logp).sum(-1)


class Agent:
    """ネット＋推論の設定（デバイス、AMP、compile）をまとめたもの。"""

    def __init__(self, net: PolicyValue, device: str | torch.device = "cpu", amp: bool = False, compile: bool = False):
        self.net = net.to(device)
        self.device = torch.device(device)
        self.amp = amp
        self._logits = net.logits
        self._value = net.value
        if compile:
            self._logits = torch.compile(net.logits, dynamic=True)
            self._value = torch.compile(net.value, dynamic=True)

    def autocast(self):
        if not self.amp:
            return contextlib.nullcontext()
        # bf16 なら GradScaler が要らない（CPU と Ampere 以降の GPU）。
        return torch.autocast(self.device.type, dtype=torch.bfloat16)

    def logits(self, obs, mask):
        with self.autocast():
            return self._logits(obs, mask)

    def value(self, obs, cobs):
        with self.autocast():
            return self._value(obs, cobs)

    @torch.inference_mode()
    def act(self, obs: torch.Tensor, mask: torch.Tensor, greedy: bool = False):
        return sample_masked(self.logits(obs, mask), greedy)


def build_net(obs_dim, cobs_dim, n_actions, **kw) -> PolicyValue:
    return PolicyValue(obs_dim, cobs_dim, n_actions, **kw)


def net_from_config(cfg: dict) -> PolicyValue:
    return PolicyValue(**cfg)
