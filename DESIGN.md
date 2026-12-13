# DESIGN.md — Gravy 専用エンジンと学習の設計

目的: CC の Gravy Bones, Shipwrecked Looter を強化学習で強くするための専用エンジンと学習系。
既存の JAX エンジン（iar-simu）の前提は引き継がず、性能を最優先にする。ルールの正は Talishar（食い違いはすべてこちらのバグ）。

## 1. 範囲

- v1: Gravy ミラー。プールは `data/pool.txt`（12/7〜12/12 の勝率上位型 60 枚＋装備5＋トークン）。
- v1.1: 人間のミラーのリストに出る入れ替え候補（Loot the Hold、Eye of Ophidia、Wailer Humperdinck、Swiftwater Sloop、色違い、他の装備など）。
- v2: 環境の主要ヒーローを相手として足す（1 ヒーローずつ）。
- Talishar の版は `tools/talishar/TALISHAR_COMMIT` に固定する（カードを写した版に上げる）。

## 2. 全体の構成

```
tools/talishar  Talishar（PHP、正解）を headless で動かし、無作為対局を記録する
      │  trace（判断点ごとの 合法手・選んだ入力・状態）
      ▼
engine/         Rust のルールエンジン（1局＝固定長の構造体。ヒープなし）
      │  同じクレートを使う
      ├─ engine/src/bin/replay   trace を再生して 合法手と状態を1手ずつ照合
      ▼
pyenv/          PyO3。N 局を Rust のスレッドで同時に進め、観測とマスクを numpy のバッファへ直接書く
      ▼
train/          PyTorch。MLP の方策・価値、PPO（大バッチ）、自己対戦、過去の自分との対戦、評価
```

## 3. エンジン（engine/）の原則

1. **状態は固定長の POD**。`#[derive(Clone)]` で memcpy で複製できる（探索が 1 局面を数十 ns で分岐できる）。
   ヒープ（Vec・Box・String）を状態に入れない。ゾーンは上限つき固定長配列＋長さ。目標は 1 局 2 KB 以下。
2. **カードは `u8` の ID**。スタッツ表は `data/cards.json`（Talishar の関数から `dump_cards.php` で出す）から作る。
3. **効果は Rust に直書き**（カード ID の `match`）。命令列のインタープリタや仮想呼び出しを置かない。
   選択が要る効果は、固定長の「継続スタック」（小さなフレームの配列）で中断・再開する。
4. **判断点は Talishar と 1:1**（優先権のパスも含めて、Talishar がプレイヤーに聞く所で必ず聞く。聞かない所では聞かない）。
   こうすると記録の再生で「合法手の集合」まで比べられる。
   学習・探索では「合法手が 1 つなら自動で進める」薄いラッパー（`step_auto`）を使い、エンジン本体には近道を入れない。
5. **行動はカード名で表す**（同名の手札は同じ行動）。Ally・装備はスロット番号。
   すべての行動は固定の番号 `0..N_ACTIONS` に写せる（方策は固定長の logits＋マスクで済む）。
6. **乱数は状態の中**（小さな PRNG）。シャッフル・無作為の効果だけが使う。
   再生では、シャッフル直後のデッキ順を記録の値で上書きできる入口を持つ。
7. **隠れ情報の並べ直し**（`determinize(player)`: その席から見えないカードを無作為に並べ直す）を持つ（探索用）。
8. `snapshot()` は Talishar の Snapshot（`tools/talishar/runner.php`）と同じ項目を JSON で返す（検証用。速さは不要）。
9. 速さの目標: 1 手（合法手の列挙込み）1 µs 以下・1 コア（MST の Rust 移植は 5.8 µs）。
   そのために: 分岐の少ない小さな構造体、`u8`/`i16` の詰めた配列、ゾーン操作は O(枚数) の memmove、動的確保ゼロ。

### 公開する API（Rust）

```rust
pub struct Game { /* POD */ }
impl Game {
    pub fn new(cfg: &Config, seed: u64) -> Game;        // デッキ・装備・先攻を渡す。開始時の処理まで進める
    pub fn to_act(&self) -> u8;                           // 判断するプレイヤー（0/1）
    pub fn winner(&self) -> Option<u8>;                   // 終局なら勝者
    pub fn legal(&self, out: &mut ActionList);            // 今の判断点の合法手（固定長バッファ）
    pub fn step(&mut self, a: Action);                    // 1 手進め、次の判断点か終局で止まる
    pub fn step_auto(&mut self, a: Action);               // step の後、合法手が 1 つの間は自動で進める
    pub fn snapshot(&self) -> serde_json::Value;          // Talishar の Snapshot と同じ形（検証用）
    pub fn determinize(&mut self, viewer: u8, rng: &mut Rng);
}
pub struct Action(pub u16);                               // 種類＋引数。Action::index() -> 0..N_ACTIONS
```

観測の符号化（`obs.rs`）はエンジンのクレートに置くが、ルールとは別のモジュールにし、版番号を持つ。

## 4. 正しさの確かめ方

1. **Talishar 主導の記録の再生（主）**: `tools/talishar/record.py` が Talishar の合法な入力だけで無作為対局を進め、
   判断点ごとに「合法な入力の一覧・選んだ入力・状態」を JSONL に残す。`engine` の `replay` がそれを読み、
   各判断点で (a) 合法手の集合、(b) 入力後の状態（ライフ、各ゾーン、資源、AP、装備・Ally の状態、チェイン、層、フェイズ、手番）を比べる。
   全判断点一致が合格。ずれは 1 件ずつ原因を直す（エンジン側を直す。記録側で隠さない）。
2. **エンジン主導の fuzz**: 学習した方策の手（無作為では出ない筋）でエンジンを進め、同じ入力を Talishar に入れて照合する。学習の前に 96 局。
3. **不変量テスト**: カードの総数の保存、ライフ・資源の範囲、終局まで必ず進む、など（無作為対局を大量に）。
4. カードごとの単体テスト（Talishar のコードの行番号を根拠に書く）。

## 5. ベクトル環境と学習

- **VecEnv（pyenv/）**: N 局（数万）を Rust のスレッドで分担。Python からは 1 回の呼び出しで全局を 1 手進める。
  観測は固定長の `u8` ベクトル（カード種類×ゾーンの枚数、スカラー）、合法手は `N_ACTIONS` のマスク。
  numpy の確保済みバッファへ直接書く（コピーなし、GIL を放す）。終局した局は自動で次の局を始める。
- **ネット**: トークン列と Transformer をやめ、MLP にする。プールが数十種類なので「ゾーンごとの枚数ベクトル」で局面をほぼ表せる。
  方策は固定長 logits＋マスク。価値（critic）は相手の手札など隠れ情報も入力にする（方策は見ない）。
  1 サンプルあたりの計算は今の 1.4M Transformer の数十分の 1 を狙う（推測。実測で確かめる）。
- **学習**: PyTorch の PPO（大バッチ、GAE）。自己対戦＋過去の自分のプール。報酬は終局の勝敗だけ。
  まず同期（対局→更新）で作り、内訳を実測してから、対局（CPU）と更新（GPU）を重ねる構成にする。
- **先読み**: 状態の複製が安いので、ターン末までの探索を対局時・学習時の両方で使えるようにする（v1 の後）。
- 守ること: 人間のログ・リスト・ユーザーの意見は学習に入れない（対戦相手のリストとして人間のリストをそのまま使うのは可）。

## 6. 性能の目標（実測で更新する）

| 項目 | 目標 | 今（iar-simu、CC） |
|---|---|---|
| エンジン 1 手（1 コア） | 1 µs 以下 | JAX: 4090 で 3,400〜4,100 手/秒（全体） |
| VecEnv（16 スレッド） | 500 万手/秒以上 | — |
| 学習全体（4090 1 枚） | 20 万手/秒以上（推測） | 約 0.4 万手/秒 |

## 7. ディレクトリ

| 場所 | 中身 |
|---|---|
| `data/pool.txt`、`data/cards.json` | プールとスタッツ（Talishar から生成） |
| `data/decks/` | デッキ（Talishar のカード ID。人間のリストは相手用） |
| `docs/` | Talishar の判断点の仕様、カードごとのルール（Talishar の行番号つき） |
| `engine/` | Rust のエンジン、`replay`・`bench` のバイナリ |
| `pyenv/` | PyO3 の VecEnv |
| `train/` | PyTorch の学習・評価 |
| `tools/talishar/` | Talishar の実行（runner.php）、記録、カード表の生成 |
