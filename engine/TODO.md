# TODO — 未実装・簡略化・推測

Talishar（b34ad12b）との違いになりうるものを正直に並べる。traces 66 局・traces2 96 局では表に出ていない（162/162 局一致）が、
出ていないことは正しいことの証明ではない。見つけたら `tests/fixes.rs` にテストを足して直す。

## 未実装

- **CHOOSETRIGGERS**（両者に同時の誘発があるとき、手番に Mine/Theirs を聞く。GameLogic.php の TRIGGERORDERING まわり）。
  traces では出ていない。いまは既定の「Theirs」（手番の誘発を先に積む = 後で解決）として扱う（`flow.rs` add_triggers_to_stack）。推測。
- **攻撃の待ち行列（AttackQueue）**: このプールでは起きない想定で入口だけ（`flow.rs` play_card_effect）。
- **CloseCombatChain の反応の層の打ち消し**（7.7.3、CoreLogic.php:2845-2850）: このプールで反応の層が積まれたまま閉じる場面が
  見つかっていないので省略。
- **攻撃カード自身の MISSINGTARGET**（NetworkingLibraries.php:4910-4920: 対象の無い攻撃の層が解決すると、その攻撃に当たる効果を消して
  チェインを閉じる）: 防御のカードの MISSINGTARGET（対象の Ally がいない unsettled B）だけ実装。攻撃の層の解決前に対象の Ally が
  死ぬ場面は traces に無い。
- **CacheCombatResult のタイミング**: CCS_CurrentAttackGainedGoAgain（「この攻撃は go again を得た」の固定）は Talishar では
  キャッシュの評価のたびに立つ。エンジンはダメージの解決で立てるだけ。go again を与える効果がリンクの終わりまで残るこのプールでは
  規則に効かないので照合から外している（README）。
- **公開情報の追跡**（見たデッキの上など）: `config.rs` の切り混ぜは入口だけ。

## 簡略化（意図した違い）

- **払えない手を合法手から外す**: Talishar の IsPlayable は資源を見ないが、エンジンは払えないプレイを出さない
  （`cards/mod.rs` affordable）。traces の合法手と一致しているのは、記録側の合法手も行き止まり（払えない手）を除いているため（docs/TALISHAR_PROTOCOL.md §5.2）。
- **`card_adj`**: 対象の無いブロックで Talishar がカードを両者の墓地に置く（ResolveCard の重複、CoreLogic.php:4688-4702）・
  Tip the Barkeep が行き先 "-" で消える、のを selfplay のカードの保存の不変量で数え直すための補正（`Player.card_adj`）。規則には効かない。
- **`ab_idx`（CS_AbilityIndex）**: プレイ元の添字は「1 か否か」だけ正確（手札は位置、アーセナルは -1、他の領域は 0 か 253）。
  GetResolvedAbilityType で効くのが 1（"Attack"）か否かだけなので（`flow.rs` play_index_ab）。
- **`ctx`（$EffectContext）**: 自動選択（Gravy が元で選択肢が全部同じカード）に効く所だけ書いている。CurrentEffectDamageEffects などの
  文脈は持たない。`CTX_DIAG=1 replay` で見ると、効果の名前の文脈（`goldkiss_rum` と `goldkiss_rum-PREVENTION` の順など）で
  食い違う所が残る。いまの規則には効かない。
- **効果の残り回数**: このプールの効果は全部 1 回なので持たない。
- **装備の uses・アイテムの piece**: Talishar の値は traces で一定なので持たない（README「比べない項目」）。
- **Ally の「相手ヒーローに与えたダメージ」「どこから出たか」**: このプールの規則で読まれないので持たない。
- **NumActionsPlayed などのカウンター**: 規則で読まないものは照合のためだけに持つ。それ以外の class state（CardsEnteredGY など）は持たない。

## 推測（runner での確認が足りないもの）

- Fearless の「一番下の層が自分なら Ability にしない」の判定を、D で層が自分だけのときは通す（`cards/mod.rs` fearless_ability_ok）。
  lockstep と runner の 1 例ずつで確認しただけ。
- Fearless の名前が両方とも出せない（"-"）ときに Ability になるのは traces（g1008 #198）と runner で確認。同じ癖で
  「Ability,-」（Ability だけ）のときは Talishar では選択肢 2 つのボタンになるはずだが、エンジンは 1 つとして自動で選ぶ。traces に
  その場面は無い（出たら判断点が 1 つずれる）。
- ピッチの誘発の持ち主を常にピッチした本人とする（`flow.rs` PitchAbility の $currentPlayer）。
- 装備のジェム状態（自動パスの判定で見る）を既定の 1 とみなす（`legal.rs`）。
- watery grave の「裏向きにする」誘発は、Talishar は固有 ID で探すが、エンジンは墓地の添字とカードで探す（`flow.rs` destroy_ally）。
  間で同じカードが墓地に入ると違いうる。
- 手札・墓地から出した Chum・Anka・Sawbones の GetResolvedAbilityType が "I" になるのは runner の計測（g1002・g1003・g1005 を
  全部流して集計）で確認したが、PHP のどの経路で "I" になるかは追い切れていない。

## 他の担当へ

- `N_ACTIONS` は 496 → 528（`A_EFFECT` = 15、添字 496..528: Sawbones の防止に使う今ターンの効果の選択）。方策の出力の大きさを合わせる。
  `A_ORDER`（誘発の順番）は順列の番号を引数に持つ。
- `Game::apply` を `pub` にした（unsettled の判断点をテストで作るため）。
- `Effect` に `active` を足した（6 バイト）。`Game` は 2200 バイト。
