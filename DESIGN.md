# DESIGN.md — Gravy 専用エンジンと学習の設計

目的: CC の Gravy Bones, Shipwrecked Looter を強化学習で強くするための専用エンジンと学習系。
既存の JAX エンジン（iar-simu）の前提は引き継がず、性能を最優先にする。ルールの正は Talishar（食い違いはすべてこちらのバグ）。

ゴール（ユーザー、2026-12-13）: Gravy ミラーについて、**(1) デッキ探索**と、**(2) 人間よりはるかに賢い AI のプレイングが何なのかを知ること**。
設計と優先順位はこの 2 つから逆算する: デッキを入れ替えて評価できる仕組み（局ごとのデッキ、入れ替え候補カードの実装）と、
対局を人が読める形で残して説明できること（`train/show_game.py`、Talishar と同じ形の Snapshot）。

## 1. 範囲

- v1: Gravy ミラー。プールは `data/pool.txt`（12/7〜12/12 の勝率上位型 60 枚＋装備5＋トークン。30 枚）。
- v1.1: 人間のミラーのリストに出る入れ替え候補 `data/pool_v11.txt`（29 枚。Eye of Ophidia、Wailer Humperdinck、Swiftwater Sloop、色違い、他の装備など）。
  今のプールは合わせて 59 枚（ユーザーの決定 2026-12-13）。**プールから外したカード**（探索の候補にせず、エンジンにも実装しない）:
  Violent Gusto、Exorcism、Circlet of Eternal End、Scuttle Toes、Nullrune Hood、Scrub the Deck、Quickdodge Flexors、Base of the Mountain。
  **CC の禁止カード**（`data/banned_cc.txt`。今は Golden Tipple 赤・黄。出どころは Talishar の APIs/JoinGame.php の CC の禁止リスト）は
  プールに入れず、デッキの検査（pyenv の `parse_side`）が名指しでも拒否し、カード表に紛れ込んだらテスト（pyenv/tests/test_deck_pool.py）が落ちる。
- 相手のリスト: **ミラー（Gravy 対 Gravy）の対局で使われた人間のリストを優先**（`data/decks/mirror_1207/`、重みと train／holdout は
  `data/decks_meta/mirror_1207.json`）。FaB のサイドボードで特定の対面にしか効かないカードが入ったリストを避けるため（ユーザーの決定 2026-12-13）。
  学習・探索の途中は train だけ、最終確認と報告の数字は holdout だけ（5 章）。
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
2. **カードは `CardId`（u16）の ID**（1..=0xFFB。上限 `MAX_CARD_ID` = 4091。裏向きの印は DZone の bitset、行動の引数・選択肢の添字のカードは 12 ビット、
   0xFFC..=0xFFE は誘発の順番の鍵。観測と行動番号は
   その学習のカードの集合（`CardView`）だけで作る）。スタッツ表は
   `data/cards.json`（Talishar の関数から `dump_cards.php` で出す）から `tools/gen_cards.py` が `cards_gen.rs` を作る。各カードに
   `implemented`（効果を実装済みか）があり、未実装のカードを含むデッキはエンジンが拒否する（開発用の `GRAVY_ALLOW_UNIMPL=1` はバイナリだけ。VecEnv は必ず拒否）。
   Python 側はカード表を `gravy_py.gravy_card_table()` から読み、data/cards.json を直接読まない（表を二重に持たない）。
3. **効果は Rust に直書き**（カード ID の `match`）。命令列のインタープリタや仮想呼び出しを置かない。
   選択が要る効果は、固定長の「継続スタック」（小さなフレームの配列）で中断・再開する。
4. **判断点は Talishar と 1:1**（優先権のパスも含めて、Talishar がプレイヤーに聞く所で必ず聞く。聞かない所では聞かない）。
   こうすると記録の再生で「合法手の集合」まで比べられる。
   学習・探索では「合法手が 1 つなら自動で進める」薄いラッパー（`step_auto`）を使い、エンジン本体には近道を入れない。
5. **行動はカード名で表す**（同名の手札は同じ行動）。Ally・装備はスロット番号。
   すべての行動は固定の番号 `0..N_ACTIONS` に写せる（方策は固定長の logits＋マスクで済む）。番号は種類ごとの区間で、区間の大きさは
   カード ID の上限（128）などの**固定の上限**で割り当てる（`N_ACTIONS` = 2876。プールが増えても既存の番号は変わらない。種類を足すときは後ろに足す）。
   `A_CHOOSE` はゾーン（4 ビット）× カード ID。全番号の (種類、ゾーン、カード ID、その他の引数) は `types::action_table()`
   （Python は `gravy_py.action_table()`。方策の共有の頭 `--head shared` がこれでカードの埋め込みを共有する）。
   行動数・観測の次元は Python に書かず、エンジンから取る（チェックポイントは観測の版・次元・行動数が違えば再開しない）。
6. **乱数は状態の中**（小さな PRNG）。シャッフル・無作為の効果だけが使う。
   再生では、シャッフル直後のデッキ順を記録の値で上書きできる入口を持つ。
7. **隠れ情報の並べ直し**（`determinize(viewer, seed)`: その席から見えないカードを無作為に並べ直す。探索用）。
   「人が完全に記憶していれば分かる情報」（公開されたデッキの上・下、手札にあると皆が知っているカードなど）は**規則の状態とは別に**
   `Player.kn`（`know.rs`）で持つ。規則の経路は読まないので Talishar との一致に影響しない。determinize はこの既知の部分を動かさず、
   viewer の方策の観測を 1 バイトも変えない（テスト）。観測（版 3）もこの既知情報を使い、**相手のデッキリストは知らない前提**
   （版 1 の「相手の見えていないカードの内訳」を外した）。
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
    pub fn determinize(&mut self, viewer: u8, seed: u64);
}
pub struct Action(pub u16);                               // 種類<<11 | 引数。Action::index() -> 0..N_ACTIONS（2876）
```

観測の符号化（`obs.rs`）はエンジンのクレートに置くが、ルールとは別のモジュールにし、版番号を持つ。

## 4. 正しさの確かめ方

1. **Talishar 主導の記録の再生（主）**: `tools/talishar/record.py` が Talishar の合法な入力だけで無作為対局を進め、
   判断点ごとに「合法な入力の一覧・選んだ入力・状態」を JSONL に残す。`engine` の `replay` がそれを読み、
   各判断点で (a) 合法手の集合、(b) 入力後の状態（ライフ、各ゾーン、資源、AP、装備・Ally の状態、チェイン、層、フェイズ、手番）を比べる。
   全判断点一致が合格。ずれは 1 件ずつ原因を直す（エンジン側を直す。記録側で隠さない）。
2. **方策の fuzz（エンジン主導）**: 学習した方策の手（無作為では出ない筋）でエンジンを進め、同じ入力を Talishar に入れて照合する
   （`tools/talishar/policy_fuzz.py`、エンジン側は `engine/src/bin/policy_serve.rs`）。v1 で 144 局・111,178 判断点ずれ 0（2026-12-13）。
   **学習の前の照合は 1（無作為の記録の再生）と 2（方策の fuzz）の両方**を回す（無作為では方策が好む筋 — ブロックの多用、
   アイテムの起動、Gold を溜める — が薄く、方策では `no`・自分の墓地の選択などが薄い。互いの穴を埋める）。
   チェックポイントの行動数がエンジンより少ないとき（種類を後ろに足した後）、足された番号だけが合法な判断点は一様に選ぶ（`uniform_fallback` として数える）。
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
- **局ごとのデッキ**: VecEnv は席ごとのデッキの集合（重みつき）から局ごとに選ぶ。デッキは集合を作るときに開始時の `Player`（POD）に
  しておき、reset では写して切り混ぜるだけ（1 手の経路で確保なし）。選ぶ乱数は局の種から（切り混ぜとは別の系列。スレッド数に依らない）。
- **デッキの合法性の規則は 1 か所**（pyenv の `parse_side`。メイン 60 枚以上・エンジンの上限 MAX_DECK 以下、同名 3 枚・Legendary 1 枚、
  装備は部位ごとに 1 つ、武器なし、未実装・表に無い・CC の禁止カードは不可、Ally のカードはエンジンの MAX_ALLY 以下）。
  `train/decks.py`（入れ替え候補を作る写し）と `tools/talishar/decks.py`（Talishar で記録する写し。未実装と Ally の上限だけは見ない）は
  数をエンジン（ソース）から取り、食い違わないことをテストで確かめる（候補 200 個）。
- **相手のリストと holdout**: 学習（`run.py --opps-meta`）・探索の途中（`deck_search` の第 1・2 段）は `train` の側のリストを重みつきで、
  最終確認（第 3 段、`deck_eval --opps-split holdout`）は `holdout` の側だけで測る。重みは選んだ側の中で正規化し、評価は相手ごとの
  得点率の重みつき平均（層別）。holdout を学習・探索の途中で見ない（選択の偏りを最終の数字に持ち込まない）。
- 装備のスロット番号 → 札はデッキの並びから決められない（壊れた装備でスロットが詰まる）。統計は状態から引く（`VecEnv.action_cards`）。
- チェックポイントは `--keep` を超えても書いてから `--keep-age`（既定 300 秒）たつまで消さない（Vast の退避 `scripts/vast/sync.py` は 60 秒ごと）。

## 6. 性能（実測で更新する）

| 項目 | 目標 | 実測（2026-12-13、4 コアの共有 CPU） | 今（iar-simu、CC） |
|---|---|---|---|
| エンジン 1 手（1 コア、合法手の列挙込み） | 1 µs 以下 | 350〜435 ns（`bench`）。`Game` 2,200 バイト、複製 21〜30 ns | JAX: 4090 で 3,400〜4,100 手/秒（全体） |
| VecEnv（観測の書き込み込み） | 16 スレッドで 500 万判断/秒以上 | 観測 v1（1,454 次元）: 1 スレッド 0.70、2 スレッド 1.2 M 判断/秒 | — |
| 学習全体 | 4090 1 枚で 20 万判断/秒以上（推測） | CPU 2 スレッドで 1.6 万判断/秒（256×2、更新が 79%）。GPU は未計測 | 約 0.4 万手/秒 |

Talishar との照合（2026-12-13）: 無作為対局の記録 162 局・116,858 判断点で、状態・合法手の集合・`state.x` の主な項目がすべて一致（`replay`）。

## 7. ディレクトリ

| 場所 | 中身 |
|---|---|
| `data/pool.txt`、`data/pool_v11.txt`、`data/cards.json`、`data/banned_cc.txt` | プール（v1 30 枚＋追加 29 枚）とスタッツ（Talishar から生成）、CC の禁止カード |
| `data/decks/`、`data/decks_meta/` | デッキ（Talishar のカード ID）。`mirror_1207/` は相手用の人間のリスト（ミラー優先）、メタは重みと train／holdout |
| `docs/` | Talishar の判断点の仕様、カードごとのルール（Talishar の行番号つき）。`docs/notes/` は第 3 ラウンドの担当のメモ |
| `scripts/vast/` | Vast.ai の起動・退避・予行（有料。見積もりとユーザーの「進めて」の後だけ） |
| `engine/` | Rust のエンジン、`replay`・`bench` のバイナリ |
| `pyenv/` | PyO3 の VecEnv |
| `train/` | PyTorch の学習・評価 |
| `tools/talishar/` | Talishar の実行（runner.php）、記録、カード表の生成 |
