# TODO — 未実装・簡略化・推測

Talishar（b34ad12b）との違いになりうるものを正直に並べる。traces 66 局・traces2 96 局では表に出ていない（162/162 局一致）が、
出ていないことは正しいことの証明ではない。見つけたら `tests/fixes.rs` にテストを足して直す。

## 未実装

- （CHOOSETRIGGERS は v1.1 K1 で実装した: 両者に同時の誘発があるとき手番に Mine/Theirs を聞く。`cards/v11_k1.rs` PH_CHOOSETRIG。
  K1 の記録 96 局に 19 回出て一致。）
- **攻撃の待ち行列（AttackQueue）**: このプールでは起きない想定で入口だけ（`flow.rs` play_card_effect）。
- **CloseCombatChain の反応の層の打ち消し**（7.7.3、CoreLogic.php:2845-2850）: このプールで反応の層が積まれたまま閉じる場面が
  見つかっていないので省略。
- **攻撃カード自身の MISSINGTARGET**（NetworkingLibraries.php:4910-4920: 対象の無い攻撃の層が解決すると、その攻撃に当たる効果を消して
  チェインを閉じる）: 防御のカードの MISSINGTARGET（対象の Ally がいない unsettled B）だけ実装。攻撃の層の解決前に対象の Ally が
  死ぬ場面は traces に無い。
- **CacheCombatResult のタイミング**: CCS_CurrentAttackGainedGoAgain（「この攻撃は go again を得た」の固定）は Talishar では
  キャッシュの評価のたびに立つ。エンジンはダメージの解決で立てるだけ。go again を与える効果がリンクの終わりまで残るこのプールでは
  規則に効かないので照合から外している（README）。
- **既知情報の追跡の残り**（know.rs）: 「リスト公開」の観測の切り替えは無い（既定の非公開だけ）。下の区間の順を公開とみなしたのは推測
  （PDECK の入力を相手が見られるか未確認）。デッキの上に置く・手札に戻す v1.1 のカードは `kn_put_top`・`kn_hand_add` を呼ぶこと。
  determinize は相手の判断点（相手が自分のデッキから選んでいる途中など）では選択肢と食い違いうる。

- **v1.1 の残り（2026-12-13 統合）**:
  - 連鎖上の Balance of Justice の「出せる」判定（`v11_k4::chain_equip_playable`。ブロックに出た BoJ が持ち主でない側の自動パスを
    止めうる）はコードの読みだけで、その形を狙った照合はしていない（推測。記録 767 局では不一致なし）。
  - 層の対象（Moray le Fay の誘発が狙う Ally）は観測に入れていない（層のカードと種類だけ）。
  - `cc_hit_seq`・`cc_hit_n` は on_attack が書くが読まれなくなった（ヒット時の効果は今ターンの効果を後ろから見て積む）。外してよい。
  - `put_hand_card_on_bottom` が `v11_k1.rs` と `v11_k4.rs` に 1 つずつある（既知情報の崩し方の書き方が違う。1 つにまとめる）。
  - 記録の入れ替えデッキ（`tools/talishar/decks.py` swap_deck）は Ally を 24 枚までに抑える。Ally 25 枚以上のデッキは設定が拒否する
    （K3 の記録の 3 局 g43234・g43240・g43304 は再生できない）。

- **v2（Levia）の土台・基本のカード（2026-12-14、担当 L0）**:
  - Blasmophet, the Levia Consumed への変身（Levia, Redeemed がインベントリにあるとき、Blood Debt で 13 を上から越えると YESNO。
    CardLogic.php:2325-2331）は扱わない。runner はシナリオの `inventory`（make_scenario.py が Levia のデッキに `[]` を明示する）を使う。
    インベントリが空でないシナリオは Config が拒否する。
  - RandomBanish3GY（MONBrute.php:56-78）: 墓地の表向きが 3 枚未満で 3 枚以上あると Talishar は引き直しを続けて止まらない。エンジンは
    表向きが無くなったら止める（記録で起きたら Talishar 側で確かめる）。
  - （統合で済み）追放からプレイする合法手・TT の印の許可は K2（levia_k2.rs）、威圧（INT）と終了フェイズに手札へ戻す処理・
    Hooves の誘発は K3（levia_k3.rs）が入れた。
  - 6 以上のパワーの判定（ModifiedPowerValue）は Diabolic Offering・Rockyard Rodeo の `*` だけ。チェインの上のカードを追放するときの
    「リンクの今のパワー」（CardSetters.php:128-139）は使っていない（基本のカードでチェインから追放するのは Engulfing Shadows・Carrion Husk
    だけで、どちらもパワー 0）。
  - 片手の武器 2 本（CC の規則）はデッキの規則で扱わない（`MAX_WEAPONS` = 1。プールの武器は 2H の Hexagore だけ）。
  - policy_fuzz（serve の並走）は無作為の結果の上書き（`Game.rig`）を使っていない。Levia を相手にする並走では捨てる・墓地から追放・
    ダイスで食い違う（replay だけが合わせる）。

- **v3 担当 A（Viserai の基本のカード、2026-12-16、cards/viserai_basic.rs）**:
  - 記録 144 局（a_basic_a/b 対 a_levia・levia_all_a、席の入れ替え込み、seed 1000〜1523）で 141 局が最後まで一致。残り 3 局:
    g1305・g1315 は上の「Gate の対象（同名・mod の違い）」、g1309 #7 は Levia 側の Fearless Confrontation（攻撃の層が一番下にあるのに
    手札の 2 枚目を Ability で出せる。CardDictionary.php:1543 の BottomLayer の読みと合わない。原因は切り分けていない）。
  - 未実装: Spoiled Skull・Runeblood Barrier（implemented false。Spellbound Creepers は 2 回目の担当 F が実装）。
  - Usurp（IARShared.php:22-76）の選択肢は自分と相手の Runechant 1 つずつ。このプールの相手は Runechant を作らないので選ばずに自分の
    最初の Runechant を壊す（両方にあるときの CHOOSEMULTIZONE は未実装）。誘発の層は Runechant の uid でなく「自分の Runechant の誘発を 1 つ」消す。
  - Widespread Ruin のデッキの上の追放で Back Alley Breakline の誘発を出すかは $EffectContext（ctx）が A・AA かで決めた（推測。記録では未確認）。
  - Widespread が決定キューを積んだときだけ、チェインに残ったカードの墓地行き・リンク数・装備の「チェインにある」印を後の
    OP_V_CLEARCHAIN（ClearCombatChain・CloseCombatChain の Await）まで残す。積まないときは今までどおりすぐ（ミラーの道は変わらない）。
  - 定数: COMMON の範囲 OP 170..=181 のうち 170..=172 は v11_k2 の OPT（OP_C_OPT_*）が使っていたので 173..=178 を使った。効果 ID は 1..=127 までなので 121・122。
- **v3 担当 F（2 回目、cards/viserai_f.rs）**:
  - 実装: Spellbound Creepers・Machinations of Dominion・Seven Sin Nebula・Vantom Wraith 青（has_runegate に足しただけ）。記録 96 局
    （f_a 対 levia_all_a、席の入れ替え込み、seed 6000〜6047・6100〜6147）で 93 局一致。残り 3 局は g6112（既知の Gate の対象の自動選択）、
    g6123・g6145（誘発の順番が 24 通りを超える ORDERTRIGGERS: Malefic 2 種＋Runechant 4〜5。下の A_ORDER の上限）。
  - 未実装（implemented = false）: Runechant of Lust（IsRunechant で NumRunechants・Usurp の選択肢・Rune Gate などの数え方が全部変わる。
    DESTROY・DESTROYED・USURPED の誘発とオーラの uid が要る。IARCards.php:533-577,732-765、AuraAbilities.php:1935-1940）、Runeblood Barrier
    （ダメージを防ぐ選択に MYAURAS のオーラが出て、Runechant を壊す選択が続く。CRUCards.php:1909-1971、AuraAbilities.php:1287、
    GameLogic.php:3198。防ぐ選択は今 A_EFFECT だけ）、Sonata Fantasmia（X コスト = DYNPITCH の判断点と数の入力の行動が要る。
    NetworkingLibraries.php:2857-2862、CardDictionary.php:780-785、PlayAbilities.php:804-811。行動の種類を足すかの判断は親に任せる）。
  - CS_NumAttackCardsBlocked はブロックの確定（on_block_resolve）でまとめて数える（Talishar は B の PlayCard ごと。B の間に読む所は無い）。
  - Overpower は Machinations の効果だけ見る（このプールで Overpower を与える他のカードは無い）。CachedNumActionBlocked でなく今の値を数える。
- **v3 担当 J（3 回目、cards/viserai_j.rs）**:
  - 実装: Sonata Fantasmia（X コスト）。DYNPITCH をフェイズ 36（PH_J_DYNPITCH）にし、数の入力は A_CHOOSE の Z_K2_MISC の番号
    （DYN_BASE 5 + X/2。正規化入力 {"t":"number","value":X}）。選択肢は "0,2,…,20" のうち払える X だけ（払えない X は P で行き止まり）。
    X は支払い中の層の target に持つ（$resourcesPaid = CS_DynCostResolved、NetworkingLibraries.php:2903）。CS_LastDynCost・CS_DynCostResolved の
    class state は持たない（このプールで読むのは Sonata だけ）。記録 96 局（j_a 対 levia_all_a、席の入れ替え込み、seed 9100〜9147・9150〜9197）で
    94 局一致（g9159 は既知の Gate の対象の自動選択、g9195 は A_ORDER の上限）。X は 2〜8 まで出た（12 以上の 3 枚捨ては単体テストだけ）。
  - Runeblood Barrier は 4 回目の担当 M が照合して implemented = true（下の「v3 担当 M」）。
  - 未実装: Runechant of Lust（担当 F の項のとおり。IsRunechant で数え方が全部変わる）。
- **v3 担当 M（4 回目、cards/viserai_j.rs の Runeblood Barrier を照合）**:
  - 実装: Runeblood Barrier（J のコードに足した）。J の記録で合わなかった「Runechant を壊す選択が MAYCHOOSEMULTIZONE で、1 回選ぶと全部壊れる」の原因:
    Shadow のヒーローからのダメージでは DEALDAMAGE の CheckShadowResist（GameLogic.php:1679-1681、IARShared.php:204-211）が
    Await の may を dqVars["may"] に書き（対象が無く選択は出ない）、同じリクエストの Barrier の ChooseMultiZone（AwaitEffects.php:158-175）が
    それを読んで MAYCHOOSEMULTIZONE（1 択でも聞く）になる。dqVars はキー無しで保存される（WriteGamestate.php:67・ParseGamestate.php:138）ので
    次の入力ではキーが消え、残りは CHOOSEMULTIZONE の 1 択で自動。パスすると MZDestroy（subsequent）だけ飛ぶので壊す数が 1 減る。
    ダメージの確定（FINALIZEDAMAGE）はこれらの後（記録の "took N damage" の行が選択の後の入力に付くのでそう見えただけ）。
    エンジン: `Game.vkm_may`（apply の頭で false、OP_DEALDAMAGE で相手のヒーローが Shadow かつダメージ > 0 なら true）、OP_J_RC_OPTS が読む。
    秘術ダメージの CheckShadowResist（GameLogic.php:1835）は立てていない（Barrier の持ち主が Shadow の秘術ダメージを受けるのは Viserai 同士だけ）。
    他のカードの Await(may:…) が同じリクエストで may を書き換える場合も見ていない（このプールの Levia 戦のダメージの道には無い）。
  - 土台: viserai::play_runechant は数 0 なら Mordred Tide を足さずに戻る（PlayAura、AuraAbilities.php:34。Sonata Fantasmia X = 0、rec_j3/g9367）。
  - 記録: rec_m・rec_m2（m_a 対 levia_all_a、席の入れ替え込み 96 局、seed 9500〜9547・9550〜9597、開始の手札に Barrier）で 93 局一致、
    J の rec_j2・rec_j3 144 局で 138 局一致。残りは全部 ORDERTRIGGERS の上限（下の A_ORDER: 9 個以上の誘発か 24 通りを超える並び。
    Barrier で Runechant が増えるので Malefic 2 種＋Runechant 4 個以上で出やすい。人間のリスト 41 でも出る）。
    Barrier は 123 回プレイ、77 回防ぎ（壊す選択で選ぶ 47・パス 30）。
- **v3 K3（担当 D、cards/viserai_k3.rs）の残り**:
  - 未実装（implemented = false。**担当 H が Call for Backup・Permanent Interment・Deep Recesses を実装**、下の「v3 担当 H」）: Call for Backup（防御時の誘発で墓地の攻撃 1〜2 枚を MULTICHOOSEDISCARD、相手が 1 枚を選んで追放・残りを
    デッキの上。CardLogic.php:4066-4092。複数選択の判断点の作りが要る）、Permanent Interment（攻撃時に払う量の BUTTONINPUT →
    MULTICHOOSEBANISH で Shadow を裏向き。IARCards.php:8195-8247。複数選択）、Shelter from the Storm（手札から I と DR を選ぶ・
    防ぐ効果の残り 3 回。CardDictionary.php:1254 など）、Painful Passage（手札の攻撃を追放 → ボタンで +3 か go again の
    ADDLIMITEDCURRENTEFFECT。追放からのプレイの許可の出どころを確かめていない。SUPCards.php:2775-2806）、Deep Recesses of Existence
    （CombatChainClosedTriggers の YESNO で過去のリンクのこのカードを裏向きで追放し、ライフを失った側の墓地を 1 枚ずつ追放。
    CombatChain.php:1717-1723、PENCards.php:4203-4230。チェインが閉じたときの誘発の土台が要る）。
  - Overcrowded の数えるオーラは「種類 T のオーラ」だけ（PlayAura の isToken の印はこのプールで立たない）。
  - Pummel の CCS_AttackCost は X コストのカードだけが書くので見ない（このプールに X コストの攻撃は無い）。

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
- **v2 K2: Soul Harvest の複数選択（MULTICHOOSEDISCARD）**: Talishar は 6 枚の組を 1 回の入力（mode 19）で選ぶが、エンジンは
  `PH_K2_MULTI` で 1 枚ずつ 6 回、カード ID の昇順でだけ選ぶ（組は名前の多重集合と 1 対 1。同名のカードは墓地の前のものを取る）。
  判断点が 1:1 でない。記録は `legal.php` が選べるカードの一覧（`multi_pool`）を返し、`record.py` が組を選ぶとき同名は前から取る
  （墓地の並びをエンジンと揃えるため）。replay は一覧を名前の多重集合で比べる。
- **v2 K2: FINDINDICES "GY" の空の選択肢**: Talishar は Discard::TotalCards（配列の要素数 = 枚数の 3 倍、Classes/Discard.php:40-42）まで
  添字を並べる（GameLogic.php:319-325）ので、Soul Harvest の選択肢に墓地に無い添字が混ざり、ProcessInput はそれも受け付ける
  （選ぶと "-" を追放する）。画面に出ないので `legal.php` で外し、エンジンは持たない。
- **v2: 状態の違う同名の選択肢（PR #22 レビュー 重大3・4 で直した）**: 追放のカード（追放からのプレイ・Gate の対象・Circlet）と
  今ターンの効果（Fallen Herald の残りの量）は、状態の鍵（`levia_k2::banish_class`・`Game::opt_class_key`）ごとに 1 手。2 組目以降は
  `A_ALT`（種類 17、組の番号 1..=3 × カード）。残り:
  - 同じ名前で 5 組以上あると 5 組目からは合法手に出ない（`MAX_ALT` = 3。debug では止まる）。記録ではまだ 2 組まで。
  - 鍵に入れていないもの: Gate の層（解決前）から対象として指されていること、Talishar の追放の mod の空文字列・"NA"・"-" の違い
    （エンジンは区別しない。InterchangeableChoices はこれで偽になる: 下の「新しい記録で見つかった違い」）。
  - 版 1 の記録（"i" の無いもの）は replay が名前で比べる（前と同じ照合）。
- **新しい記録で見つかった違い（2026-12-15、版 2 の 128 局 /tmp/fix22/rec_new。どちらも PR #22 の重大3 の修正の前のエンジンでも同じ所で止まる）**:
  - gravy_k3_mountain_vs_levia_all_b/g87205 #100: Gate の対象（同名 3 枚、状態の鍵は同じ）で Talishar は聞くが、エンジンは入れ替え可能と
    みなして自動で選ぶ。Talishar の InterchangeableChoices（AI/PlayerMacros.php:264-294）は uid 以外の全部を比べ、追放の mod が
    ""・"NA" と違う（BanishCardForPlayer に渡す mod が経路で違う）。エンジンは mod を BM_NONE 1 つにまとめているので見分けられない。
    直すには追放の位置ごとに mod の種類を持つ（印の bitset を足す）必要がある。
  - levia_all_b_vs_gravy_k3_circlet/g87504 #129: 相手の手番に Doomsday（Instant）で Blasmophet を出し Unique の規則で Hunger を選んだ後、
    Talishar は Jittery Bones の解決で何も聞かずにチェインを閉じるが、エンジンは Jittery Bones の MAYCHOOSEMULTIZONE を出す。
    原因は切り分けていない（推測: Unique の規則の決定キューが Jittery Bones の決定キューの続きと混ざる）。
  - 記録の検査（--check 0.3）で「一覧に無いが受け付けられた」: Carrion Husk のブロック（99 件）、Levia のヒーローの能力（6 件）、
    アーセナル・手札からのプレイ（6 件）。追放・効果の "i" の入力では出ていない。これまでの統合の記録は --check なしだった。

- **v2 の統合（2026-12-14、担当 統合）**:
  - 追放からのプレイは K2 の形に一本化した: プレイは `A_CHOOSE(Z_MYBANISH=11, カード)`（mode 14、正規化入力 {"t":"play","from":"banish"}）、
    許可が 2 つ以上のときのボタン（BUTTONINPUT、mode 17）は `A_CHOOSE(Z_K2_MISC=13, MODE_*)`（正規化入力 {"t":"button"}）。ボタンなのに
    行動の種類が A_BUTTON でないのは、行動の種類・番号を増やさないため。K1 の A_BANISH は入れていない（種類 17 はレビュー 重大3・4 の A_ALT、N_ACTIONS 3260）。
  - A_CHOOSE のゾーン（4 ビット、16 個）は 0〜15 が全部埋まった（11 MYBANISH、13 K2_MISC、15 K3）。次に選択のゾーンが要るときは
    既存の番号の意味を変えずに、行動の種類を後ろに足す（ACTION_BLOCKS の末尾）。
  - （推測）解決前の Gate の層の対象が追放から離れたとき: エンジンはどのカードにも当たらない E_GATE の効果を足す（GATE_TARGET_GONE、
    levia_k2.rs）。Talishar は消えた uid のまま効果を足すと読んだだけで、局面を作って確かめていない（PR #22 再レビュー R7）。
    この効果は Fallen Herald の効果の添字と観測 `k2.*.eff.gate` に効く。
  - 許可のボタンは記録で "Blasmophet_the_Insatiable_Hunger" が 1 回出ただけ。"Gate_to_iArathael"・"Shadowrealm_Horror"・"Pay_resources"
    の組み合わせは記録に無い（GetBanishPlayModes の並びはコードの読み: NetworkingLibraries.php:2615-2636）。
  - replay の捨てるカードの推定（rig_from）は「次の行で手札の枚数が減ったカード」に絞り、候補が残らなければ絞らない。捨てた後に同名の
    カードを引き、別の同名のカードが同じ手でプレイ中に墓地へ行く筋が重なると見分けられない（記録ではまだ出ていない）。
  - 速さ（PR #22 レビュー 重大5）: 統合した版はミラーで main（b98fc6f、v2 なし）より legal+step 約 +8%、step_auto 約 +6% 遅かった。
    直したこと: (1) `Game.v2`（Config に v2 のカード = ID > N_V11 が 1 枚でもあれば真）を足し、v2 の誘発・判定の呼び出しを
    `if g.v2` の中に入れた（手札を捨てた数 Num6PowDisc を数える `levia::card_discarded` だけは class state なので常に呼ぶ）。
    (2) continue_dq に展開されていた層・効果の列をなめるループ（支払い中の層への対象の書き込み、OP_DMGPREV_*、OP_ORDER_PLAYER、
    GetTargetOfAttack、ApplyTriggerOrder など）を `#[inline(never)]` の関数に分けた（展開すると、ループの番地の前計算が
    continue_dq の毎回の前置きに乗っていた。callgrind で約 3%）。(3) hand_playable・equip_playable の v2 の分を展開しない関数に分け、
    ミラーの道に v2 の分を含めない。(4) has_playable（strict = false）は 1 つ見つかれば残りを数えない。
    callgrind（200 局）の命令数は 2,040M → 1,904M（main 1,784M。差のうち 48M は clone の計測の memcpy で、Game が 2696 → 2960 バイトに
    なった分。1 手の計測には入らない）。
  - 速さ（bench 2000 局・2021424 手、main と交互に 4 回ずつ、taskset で 1 コア）: legal+step 中央値 561 → 577 ns/手（約 +2.9%）、
    step_auto 837 → 884 ns/判断（約 +5.6%）。同じ機械で 1 回ずつ交互に 8〜12 組回した比の中央値は legal+step 1.017〜1.031、
    step_auto 1.027〜1.044。ばらつき（同じバイナリで ±8%）が差より大きく、step_auto は +3% に収まったと言い切れない。
    残りの差は合法手の列挙（gen_moves +22M、hand_playable +12M）と、関数が大きくなって展開されなくなった小さな関数の呼び出し
    （play_card_paid・play_card_second・close_dq・is_modal など、合わせて約 +20M）に散っている（推測: v1.1・v2 の判定が足されて
    レジスタの退避が増えた分）。
  - Gravy 対 Levia（`bench 2000 ../data/decks/gravy_best_1207.json ../data/decks_levia/levia_all_a.json`、4 回の中央値）:
    legal+step 748 ns/手（平均 184.9 手/局）、step_auto 1030 ns/判断。ミラーより 1 手あたり約 1.3 倍遅い（v2 の判定を通るため）。

## 推測（runner での確認が足りないもの）

- **v3（Viserai）の土台**（`cards/viserai.rs`、担当 V0）:
  - Runechant の誘発は Talishar では自分の UniqueID のオーラを壊す（CardLogic.php:2211-2214 の DestroyAuraUniqueID）。エンジンは uid を
    持たず「Runechant を 1 つ」壊す（どれを壊しても残る並びは同じになるという推測。他のオーラが Runechant の間に挟まる局面では未確認）。
  - Arcane Barrier の選択肢は 3 つまで（`MAX_ARC_CHOICE`。今のプールの barrier の合計は 4 なので 0〜4 の 5 通りまで出うる。溢れは debug で止まる）。
  - `MAX_LAYERS` = 16: Runechant の誘発は 1 つずつ層になるので、Runechant を 14 以上積んで攻撃すると溢れうる（溢れは debug で止まる。
    記録では未発生）。`MAX_AURAS` = 24 で、Runechant を 24 を超えて作るとオーラが溢れる。
  - Usurper の終了フェイズの Forsake（IARCards.php:402-454）は YESNO の答えを「はい」のときだけ戻す読み。記録で YESNO が出た回数は報告を参照。

- Fearless の「一番下の層が自分なら Ability にしない」の判定を、D で層が自分だけのときは通す（`cards/mod.rs` fearless_ability_ok）。
  lockstep と runner の 1 例ずつで確認しただけ。
- Fearless の名前が両方とも出せない（"-"）ときに Ability になるのは traces（g1008 #198）と runner で確認。同じ癖で
  「Ability,-」（Ability だけ）のときは Talishar では選択肢 2 つのボタンになるはずだが、エンジンは 1 つとして自動で選ぶ。traces に
  その場面は無い（出たら判断点が 1 つずれる）。
- ピッチの誘発の持ち主を常にピッチした本人とする（`flow.rs` PitchAbility の $currentPlayer）。
- 装備のジェム状態（自動パスの判定で見る）を既定の 1 とみなす（`legal.rs`）。runner で配列を出力し、Dead Threads・Compass の
  piece 9 が 1 のままであることは確認した（runner はジェムを切り替えない）。
- 連鎖上の装備の「出せる」判定（`legal.rs` char_flat_is_one）は、エンジンが持たない piece を runner で見た値の定数で埋める
  （counters 0、使用回数 999/1、Is Active 1/2 など）。カードを足したら（v1.1）その装備の値を runner で確かめて足すこと。
  添字 7（Crown の使用回数）は seed 807・811 で、ほかの添字は defend・many の lockstep の多数局で不一致が出ないことで確かめた（直接その形を
  狙ったのは添字 7 だけ）。
- watery grave の「裏向きにする」誘発は、Talishar は固有 ID で探すが、エンジンは墓地の添字とカードで探す（`flow.rs` destroy_ally）。
  間で同じカードが墓地に入ると違いうる。
- 手札・墓地から出した Chum・Anka・Sawbones の GetResolvedAbilityType が "I" になるのは runner の計測（g1002・g1003・g1005 を
  全部流して集計）で確認したが、PHP のどの経路で "I" になるかは追い切れていない。

## PR #1 の第三者レビューで残したもの（2026-12-13、担当 F）

- **重大3 の本当の直し（v1.1 で）**: 攻撃対象の行動番号（`A_TARGET`）は 1+スロットの下 4 ビットで、場の Ally が 16 体になるとスロット 15 が
  ヒーローと重なる。このブランチでは `N_ACTIONS` を変えずに、Ally のカードが 15 枚を超えるデッキ・場の Ally が 15 体を超えるシナリオを
  設定の時点でエラーにし、溢れ（17 体目）は `Game::overflowed` で、番号の重なりは selfplay・lockstep の不変量で止める。
  シナリオの山札・墓地から Ally が出て 16 体になるのは止めない（lockstep の many では `engine_limit` で止まる。seed 725）。
  **v1.1 で直した**: `A_TARGET` の区間は 32、`MAX_ALLY` は 24。1 人の Ally のカード（場・手札・デッキ・墓地・アーセナル）が 24 枚を
  超えるデッキ・シナリオを設定が拒否する（`config::check_ally_limit`）ので、全部が場に出ても番号は重ならない。
- **観測・マスクの漏れ（軽微5）**: **v1.1 で直した**。Jittery 系・Blood in the Water の「デッキの上を破壊」（MYDECK-0）は Talishar の画面で
  カードの裏で出る（BuildPlayerInputPopup.php:690-693 の hideTopDeckCard、:1048-1050）ので、行動番号はカードによらない
  `Action::choose(Z_MYDECK, 0)`（`legal.rs` opt_action_card）。照合用の正規化入力は今までどおりカード名。`tests/obs.rs` の
  `policy_obs_does_not_leak_hidden_info` はこの判断点を飛ばさずにマスクを比べる。
- **軽微1（カード引数 5 ビット）**: このブランチは `types.rs` の静的な検査（`N_CARDS <= 32`）だけ。v1.1 で行動番号の割り当てを作り直して修正済み。
- **軽微6（determinize が裏向きのアーセナルを混ぜない）**: 次の PR（v1.1）で修正済み。このブランチでは直さない。
- **未確認の疑い 3（自動処理の 10 回の上限の数え方）**: ProcessMacros（AI/PlayerMacros.php:13-16、`for ($i = 0; $i < 10 && $somethingChanged; ++$i)` と
  フェイズが変わったら 0 に戻す）と `legal.rs` macros の数え方は同じ形であることをコードで確かめた。上限の前後でフェイズが一瞬変わる筋を狙った
  照合はしていない（defend・many の lockstep で unsettled の B を含む局は一致）。
- **未確認の疑い 4（Fearless の「Ability,-」のボタン）**: 確かめていない（上の「推測」のまま）。
- **未確認の疑い 5（lockstep の偏り）**: 偏った方策と局面の差し替えは `tools/lockstep.py --policy/--mod` に取り込んだ。アイテム（Gold の山、
  Goldkiss Rum）を置いた局面はシナリオの `items` をエンジンがまだ読まない（エラーにする）ので狙えていない。

## 他の担当へ

- `N_ACTIONS` は 528 → 2868 → 2876（v1.1 K2 の `A_OPT`）→ 3260（v2 の `A_ALT`。カード ID の上限 128 で固定の割り当て。表は README「行動番号」）。`Action` のビット割りが
  種類<<11 | 引数 に変わり、`Action::arg()` は u16 を返す。`A_CHOOSE` は `Action::choose(zone, card)`。`types::action_table()`・`types::kind_name()`。
- 観測は版 3（プール 59 枚で OBS_DIM 3611、COBS_DIM 657。版 2 で相手のリストを知っている前提の `op.cards.unseen` を外し、版 3 で v1.1 の
  フェイズ・効果・Ally 24 枠・OPT を足した。README「観測の版」）。
- 未実装の印のカードを含むデッキは `Config::from_deck_json` などがエラーを返す（今はプールの 59 枚すべて実装済み）。
- `A_ORDER`（誘発の順番）は順列の番号を引数に持つ（`flow.rs` order_permutation の数え方、24 個 = 違う 4 種まで。超えると debug_assert）。
- `Game::apply` を `pub` にした（unsettled の判断点をテストで作るため）。
- `Effect` に `active` を足した（6 バイト）。`Game` は 2672 バイト（既知情報、広げたゾーン、Ally 24 枠）。

## v3 担当 B（cards/viserai_k1.rs）の残り（2026-12-16）
- 未実装（implemented false）: Sinspeaker Gloomblade（追放からの攻撃時の MaySearchDeck: BUTTONINPUT Search/No_search と、一致が無いときの
  MULTISHOWCARDSDECK のフェイズ・SHUFFLEDECK が要る。GameLogic.php:3663-3684）、Runechant of Lust（IsRunechant のオーラ。Usurp の
  MYAURAS の選択肢が 2 つになる・DESTROYED / USURPED の誘発・行動フェイズの始めの破壊。IARCards.php:533-766）、Sonata Fantasmia（X コスト。
  エンジンに動的コストが無い）。
- Usurp は相手の Runechant を選択肢に入れない（このプールで相手が Runechant を持たない）。
- Swarming Gloomveil の効果は TAKEARCANE の防いだ量だけ 0 にする。DealDamageAsync の preventable（防ぐ効果の選択、CoreLogic.php:749）は見ない。
  記録 96 局でヒット時の誘発は 1 回、効果の下での秘術ダメージは照合されていない。
- Bloodsong のヒット（相手のオーラを追放）は選択肢の提示まで照合済み、解決（Gate を選ぶ）は記録に出ていない。
- CS_DamageDealtToOpponent は FINALIZEDAMAGE で受けた側の相手に数える（ダメージの元は相手とみなす。推測）。
- **v3 担当 C（cards/viserai_k2.rs、2026-12-16）**:
  - 未実装（`implemented` は false のまま）: Usurp the Shadow Throne（Usurp の仕組み・CS_UsurpedThisTurn が土台に無い。コスト 13 で無作為対局では出ない）、
    Invert Existence（MULTICHOOSETHEIRDISCARD の 2 枚までの複数選択）、Dimenxxional Ferryman（CHOOSEBOTTOM のフェイズが要る）、
    Succumb to Temptation（CS_ArcaneDamageDealt と Instant でのプレイ、相手の手札の選択）、Machinations of Dominion（CS_NumAuras）、
    Haunting Rendition（種類 "B,I" のブロックと Instant）。
  - 「選ばない」（ChooseMultiZone の exp_may = CHOOSEMULTIZONE ＋ CARDID-SKIP）は levia_k3 の Z_K3 を借りた（プロンプトのカードで意味が決まる）。
  - 観測の `k2.banish_playable`（obs.rs の追放からプレイできる数）は `n_eff == 0 && ban_tt == 0` の近道で 0 にするので、カード自身が追放から
    プレイできる Shadow of Ursur・Enshrine Sin だけのときは数えない（観測だけ。規則には効かない）。
  - 記録で見つけた担当 C のカード以外の違い（直していない）: Levia の Intimidate を受けた Viserai 側（Blood Debt あり）の終了フェイズで、
    エンジンは INTIMIDATE と BLOODDEBT の 2 つの誘発の順番を聞く（ORDERTRIGGERS）が、Talishar は聞かずに Blood Debt を解決する
    （levia_all_b 対 c_c の 48 局のうち 23 局、例 /tmp/vk/rec_c4 g3314 #19）。Gate の対象の同名カードの自動選択（上の「新しい記録で見つかった違い」の 1 つ目）も
    Viserai の対局で 4 局。
## v3 担当 H（cards/viserai_h.rs、2026-12-16）
- 実装: Call for Backup（防御時の誘発 → MULTICHOOSEDISCARD、名前の違う 2 枚 → 相手が追放する方を選び残りはデッキの上）、
  Deep Recesses of Existence（チェインが閉じたときの YESNO、viserai_basic::chain_closed_triggers の走査から。Rune Gate も）、
  Permanent Interment（攻撃時の BUTTONINPUT の支払い → MULTICHOOSEBANISH で Shadow を裏向き、1 枚ごとに +1）。
  記録 192 局（rec_h〜rec_h4、h_a 対 levia_all_a の両席）で 190 局一致。残る 2 局はこの担当のカードでない（下）。
- 複数選択は Soul Harvest と同じく 1 枚ずつ（PH 33 MULTICHOOSEDISCARD・34 MULTICHOOSEBANISH）。Call for Backup の名前の同じ組
  （Talishar は VALIDATEALLDIFFERENTNAME で巻き戻す）は合法手に出さない。legal.php は次が VALIDATEALLDIFFERENTNAME なら
  multi_pool に "distinct" を付け、record.py は名前の違う組だけを選ぶ（名前は ID の色を除いた部分で比べる）。
- Permanent Interment の払えない量（資源＋手札のピッチ値を超える）は合法手に出さない（Talishar は巻き戻し。記録 g8025 #73 で確認）。
  払う量 3 と MULTICHOOSEBANISH の 3 枚は記録に出ていない（2 までは出た）。Call for Backup の 1 枚だけの選択（名前が 1 種類で
  同名が 2 枚以上）も記録に出ていない。
- 観測: 複数選択の印は v2 K2 の `k2.phase_multi`・`k2.multi_picked` を共用（フェイズの one-hot には入らない）。
- 未実装（implemented false）: Shelter from the Storm（I と DR の選択、ダメージの回ごとに 1 点・3 回の防ぐ効果。
  CurrentEffectAbilities.php:1109、1387、CoreLogic.php:890）、Painful Passage（手札の攻撃を追放 → buff / go_again の
  ADDLIMITEDCURRENTEFFECT。追放したカードそのものは追放からプレイできず（PlayableFromBanish に当たらない）、Rune Gate・Gate などで
  出したときだけ効く。効果を追放のカードの uid に結び付け、追放からのプレイで攻撃のカードへ移す仕組みが要る。SUPCards.php:2775-2806、
  IsCombatEffectLimited CardLogic.php:268-289）、Sinspeaker Gloomblade の MaySearchDeck（担当 B のメモのまま）。
- 記録で見つけたこの担当のカード以外の違い（直していない）: Ally（Blasmophet, the Insatiable Hunger）を対象にした攻撃中に Unique の規則で
  その Ally が場を離れると Talishar はチェインを閉じるがエンジンは閉じない（/tmp/vk/rec_h/g8017 #85）。Gate の対象の同名カードの
  自動選択（既知、/tmp/vk/rec_h4/g8305 #24）。
## v3 K5（cards/viserai_k5.rs、担当 E、2026-12-16）

- 未実装（implemented = false）: Consuming Appetite（Blasmophet, the Insatiable Hunger を AA・コスト 0・タップの攻撃にする。
  AllyAbilities.php:688-720、CardDictionary.php:1176。Ally の能力の種類・コスト・タップの入口を状態つきにする必要がある）、
  Swing Big（チェインが閉じたとき防御側が Quicken を作る: CombatChain.php:1382-1386。Quicken のトークンの処理がまだ無い。
  閉じるときの入口 `cards::combat_chain_closing` は足した）、Nourishing Emptiness（Dominate: CombatChain.php:1470-1500 の
  ブロックの制限がエンジンに無い。ヒット時の知性 +1: CurrentEffectAbilities.php:1940-1955 も）、Seven Sin Nebula（
  CS_NumPlayedFromBanish の数がエンジンに無い: IARCards.php:1665-1671）。
- Reach of the Abyss（IARCards.php:4688-4699）: Talishar は Remove 済み（もうチェインに無い）防御のカードも追放するが、
  エンジンはチェインに残っているものだけ追放する（カードの保存のため）。記録ではまだ出ていない。
- Dyadic Carapace の Arcane Barrier 2 は viserai::barrier_amount にあるが、記録（Levia・Gravy 相手）では秘術ダメージを受けないので照合されていない。

## v3 2 回目の担当 G（cards/viserai_g.rs、2026-12-16）
- 未実装: Haunting Rendition（赤、種類 "B,I"）。手札から能力として使う（SETABILITYTYPEABILITY → DISCARDCARD HAND → CONVERTLAYERTOABILITY、
  NetworkingLibraries.php:3687-3692、コスト 0: CardDictionary.php:674-676、CanPlayAsInstant は手札から: CoreLogic.php:2173）と、
  解決で "haunting_rendition_red-2"（CardLogic.php:1852-1854）。その効果のダメージ軽減（CurrentEffectAbilities.php:1098-1100、
  1367-1373: 残りが 2 のとき Runechant、軽減した分を減らし ADDCURRENTTURNEFFECT）の挙動を runner で確かめていない。implemented = false。
- 意図した違い: Invert Existence の MULTICHOOSETHEIRDISCARD は 1 枚ずつ（カード ID の昇順）選び、パスで終える（PH_VG_MULTI。levia_k2 の
  PH_K2_MULTI と同じ考え方）。Talishar は組を 1 回の入力で選ぶ。
- 推測: Succumb to Temptation の CHOOSEMULTIZONE THEIRHAND で相手の手札が見える（選ぶ側の観測に入る）ことを know.rs に入れていない
  （選んだカードは墓地に入るので公開。残りの手札の既知は増やしていない）。
## v3 I（cards/viserai_i.rs、担当 I、2026-12-16）

- 実装: Spoiled Skull（記録 96 局で照合。Levia の頭）。複数選択は新しいフェイズ PH_I_MULTIBAN（35、"MULTICHOOSEBANISH"）で 1 枚ずつ 3 回
  （levia_k2 の PH_K2_MULTI と同じ分け方。観測は k2.phase_multi・k2.multi_picked に相乗り）。同じ名前の 2 枚は合法手に出さない
  （Talishar は SpecificLogic で巻き戻す: DTDCards.php:2541-2545。record.py もその組を選ばない）。
- 推測: 対象のカードが解決前に追放領域から離れたとき、Talishar はその 1 枚が選ばれても何もしない（FindCardUID が -1）。エンジンも同じに
  したが、そのときログに「You may play」の行が無いので rig が入らず、エンジンは自分の乱数で選ぶ（記録ではまだ出ていない）。
- policy_serve の複数選択（PH_I_MULTIBAN）は replay と違い rig を 1 枚ごとに入れ直していない（Soul Harvest と同じ扱いのまま）。
- 未実装（implemented = false のまま、[viserai_k5] の節に残す）: Consuming Appetite（levia_k1::modal に足し、Instant のコスト 1・
  効果で Blasmophet, the Insatiable Hunger の能力の種類を AA・攻撃のコスト 0・タップにし、攻撃に go again（持続）。Ally の入口
  default_ability・ally_playable・play_cost・pay_zone_costs を状態つきにする必要がある）、Nourishing Emptiness、Swing Big と Quicken。
- 記録で見つけた、この担当のカードに依らないずれ（直していない）: /tmp/vk/rec_i/g9029 #116 は追放の mod "-"（Plundersong Gloomblade の
  ヒットで追放）と "NA"（Levia のチェインの終わり）の違いで Talishar の InterchangeableChoices が同じカードを入れ替え可能と見ない
  （エンジンは BM_NONE で区別しない）。/tmp/vk/rec_i2/g9102 #98 は誘発 5 つ（Malefic 3・Runechant 2）の ORDERTRIGGERS でエンジンの並びが 24 個の上限を超える。

## v3 L（cards/viserai_l.rs、担当 L、2026-12-16）

- Dominate（Nourishing Emptiness）はブロック（PH_B の手札）だけ。Shelter from the Storm の "Defense Reaction" の名前の dominate の絞り込み
  （CardDictionary.php:1448 の CachedDominateActive・CachedNumDefendedFromHand）は入れていない（照合のデッキに Shelter が無い）。
- Swing Big: チェインが閉じたときのリンクのダメージは、そのリンクの Swing Big の効果（ヒーローを攻撃したときだけ作る）に書いた印から読む。
  効果の無いリンク（Ally を攻撃した Swing Big）は 0 とみなす（Talishar は chainLinkSummary の DamageDealt）。このプールでは Levia の相手に Ally が無い。
- Quicken の誘発の解決は Talishar は uid の Quicken を壊すが、ここでは最初の Quicken を壊す（Runechant と同じ。並びが違いうる）。
- 記録 rec_l の g9333（112 手目、Viserai 側に Runechant 9 個・Malefic 3 枚）で runner.php が SIGKILL（メモリ）で止まる。エンジンとは 112 手まで一致。
  Talishar 側（legal.php の列挙か）の重さで、このモジュールのカードは関わっていない（未調査）。
- Dominate の IsPlayable（CardDictionary.php:1831-1833）は Talishar はキャッシュ（CacheCombatResult の時点の CachedDominateActive・
  CachedNumDefendedFromHand）と今の NumDefendedFromHand を見るが、ここでは今の値だけ（dominate の条件が途中で変わる局面で違いうる）。
- 照合の記録 rec_l5・rec_l6 は /tmp/vk/l_scr/rec_sc.py（record.py のシナリオに Levia 側の Hunger・手札の担当 L のカード・相手の Quicken を足す）。
  config.rs は runner と同じく、開始局面の Hunger に Hunger の効果（EntersArenaAbility）を置くようにした。
- ORDERTRIGGERS の並びは合法手で 24 個まで（legal.rs）。Malefic・Quicken・Runechant（や Malefic 赤黄・Runechant）の 3 種以上が同時に積まれると
  Talishar の並び（例 105 個）が欠ける。記録 rec_l5 g9721 #31・g9733 #30、rec_l6 g9816 #35・g9834 #27（g9834 は Quicken なしでも起きる）。
  行動番号の区間を広げる要がある（土台・行動の数の変更）。
## v3 3 回目の担当 K（cards/viserai_k.rs、2026-12-16）
- 実装: Haunting Rendition・Shelter from the Storm（手札から能力: SETABILITYTYPE… → DISCARDCARD → CONVERTLAYERTOABILITY、
  NetworkingLibraries.php:3687-3722。Fearless と同じ形）、Sinspeaker Gloomblade の追放からの攻撃時の MaySearchDeck（Runechant は
  デッキに無いので Search なら MULTISHOWCARDSDECK（新しいフェイズ PH_VK_SHOWDECK 38、入力は OK だけ）→ SHUFFLEDECK。GameLogic.php:3663-3684）。
  記録 k_a・k_b × 席の入れ替え 192 局で照合（下の既知のずれ以外は全部一致）。
- 防ぐ効果の名前は量・回数つき（"haunting_rendition_red-2"、"shelter_from_the_storm_red-3"）で照合する（v11_k4::effect_key）。
  A_EFFECT の正規化もこの名前（legal.php は $currentTurnEffects の名前をそのまま使う）。名前が状態ごとに違うので A_ALT の "i" は付けない。
- Shelter の uid は「名前の数 | NumUses << 8」。FinalizeDamage（CoreLogic.php:885-898）で名前の数を NumUses に合わせる
  （OP_FINALIZEDAMAGE から `viserai_k::finalize_damage`）。ConsumeDamagePrevention で FINALIZEDAMAGE を積まない道（このプールに無い）は見ていない。
- Shelter の "Defense_Reaction" のボタンは BTN_ATTACK の位置（CS_AbilityIndex 1）を使う。アーセナルからは SETABILITYTYPEDEFENSEREACTION（ボタンなし）。
  記録に出たのは 2 回（ボタン 2、アーセナルから 1）。Haunting Rendition のブロックは 1 回。
- 推測: Shelter の能力を自分のターンに使うとき（層は能力のまま）の IsLayerStep は CS_AbilityIndex が 1 か否かで読む（is_layer_step）。記録では差は出ていない。
- 未実装（implemented = false）: Painful Passage（SUPCards.php:2775-2806。手札の攻撃を MAYCHOOSEMULTIZONE で追放（MZADDZONE "MYBANISH,HAND,"）→
  BUTTONINPUT buff/go_again → その追放のカードの uid に限った ADDLIMITEDCURRENTEFFECT（IsCombatEffectLimited CardLogic.php:268-289）。
  効果を追放のカードの uid に結び付け、Gate・Rune Gate で追放からプレイしたときに攻撃へ移す仕組みが要る）。時間切れ。
- 記録で見つけた、この担当のカードに依らないずれ（直していない）: 誘発の順番の並びが 24 個を超える（Malefic と Runechant 5〜6 個:
  /tmp/vk/rec_k3/g9426 #111、/tmp/vk/rec_k4/g9494 #147、/tmp/vk/rec_k/g9238 #152 は 9 個でエンジンは聞かずに進む）。Gate の対象の同名カードの
  自動選択（既知、/tmp/vk/rec_k2/g9268 #52・g9270 #98）。

## v3 4 回目の担当 N（cards/viserai_n.rs、2026-12-16）
- 実装: Runechant of Lust（IsRunechant のオーラ）。NumRunechants・Usurp の選択肢・Revel・Rune Gate・Grasp・Arknight Descendancy・
  Runeblood Barrier は Lust も数える。AuraPlayAbilities の秘術ダメージの誘発と CS_NumRunechantsCreated はトークンだけ。
  Usurp はトークンと Lust で選択肢 2 つ（ChooseMultiZone、prompt_card = Lust で MYAURAS）。USURPED の誘発の順番の鍵は 0xFFB
  （名前 "runechant_of_lust_yellow-USURPED"。types::MAX_CARD_ID を 0xFFA に下げた）。
  記録 rec_n・n2・n3・n4（n_a・n_b × 席の入れ替え、192 局）で下の既知のずれ以外は全部一致（Lust のプレイ 227 回、USURPED の順番 7 回、
  2 択の Usurp 2 回）。
- 推測: Quicken（viserai_l）と Lust の両方があるときの AuraPlayAbilities の最初のループの誘発の並び（オーラの位置で混ざる）は、
  エンジンでは Quicken を全部先に積む。記録では出ていない。DESTROY の解決は uid ではなく最初の Lust を壊す。
- 直した他のずれ: viserai_f::chain_playable（CS_NextNAAInstant の連鎖のアクションカード）は RequiresDiscard のカード（Bloodrush Bellow）
  なら手札 0 枚で出せない（CardDictionary.php:1887-1891。記録 n g9646 #26）。
- 残る、このカードに依らないずれ（直していない）: 誘発の順番の並びが 24 個を超える（n g9607 #143、n2 g9657 #93・g9685 #102、
  n3 g96104 #109・g96122 #136、n4 g96200 #114）。Gate の対象の同名カード（n3 g96102 #46）。
  Spellbound Creepers を相手のターンの D で起動した後、エンジンは Deadwood Dirge（A）を Instant として出せるとするが Talishar は出せない
  （n3 g96145 #14。CS_NextNAAInstant の条件。未調査）。
## v3 4 回目の担当 O（cards/viserai_o.rs、2026-12-16）
- 実装: Painful Passage（SUPCards.php:2775-2806）。手札の攻撃アクションを MAYCHOOSEMULTIZONE で追放 → BUTTONINPUT buff / go_again →
  その追放のカードの uid に限った効果（ADDLIMITEDCURRENTEFFECT）。エンジンの追放は uid を持たないので、効果の uid に追放の位置を持たせ
  （levia_k2::on_banish_remove から詰める）、追放からプレイしたら UID_PLAYED | カード に変え（remove_played_from_banish から）、
  攻撃が始まるときに追放から出したそのカードなら当てる（+3 は pow_mod、go again は cc_ga）。プレイ以外で離れたら UID_GONE（どれにも当たらない）。
- legal.php の LegalBanishClass に Painful Passage の効果（buff 1・go_again 2）を足し、エンジンの banish_class も同じ（ビット 27〜28）。
  同名のカードが追放に 2 枚あり片方に効果があると別の手（A_ALT）になる。
- 推測のまま: 追放から出したカードの層が攻撃にならなかった（打ち消しなど）ときは UID_PLAYED のまま残り、同じカードを後で追放から
  攻撃すると当たる（Talishar では uid が変わるので当たらない）。このプールでは起きない。チェインが空の間 IsCombatEffectLimited は
  偽になる（CardLogic.php:277）ので、Talishar はチェインの無いときに今ターンの効果を見る判定（go again の有無など）で効果を数えうるが、
  エンジンは見ない。記録では差は出ていない。


## v3 学習デッキの policy fuzz（2026-12-17、96 局 × 3 回。3 回目 94/96）
- 直した: 複数選択（MULTICHOOSE*）を fuzz の道具が 1 手ずつ比べていた（policy_fuzz.py が組を 1 回で Talishar に送るようにした）、
  Spoiled Skull・Permanent Interment の追放の 1 枚ずつの選択の正規化が "play from banish" になっていた（levia_k2::normalize_choose）、
  Call to the Grave で Beast Within を探して切り混ぜた直後の Beast Within の誘発が上を追放する筋で、エンジンが Talishar の切り混ぜの
  結果に合わせられなかった（Rig.top: ログの「deck was shuffled」の後の「X was banished.」を切り混ぜの後の上に置く。照合用だけ）。
- 残る 2 局（直していない、どちらも Viserai が相手のターンにアーセナルから Deadwood Dirge を使う筋）:
  - g7060 #108: 相手のターン（非 main）の Dirge は MZInds を PASSPARAMETER で渡す（ROSShared.php:263-271）。オーラが無いと ""
    になり、CHOOSEMULTIZONE が選択肢 0 の画面で止まる（Talishar の詰み）。エンジンは選択を飛ばして解決する。
  - g7065 #145: Dirge の層の上で、main（Levia）の Gate の起動をエンジンは出すが Talishar は出さない（対象 cleave_the_heavens_blue は
    Blood Debt の AA、資源も足りる。理由は未調査。上の「Gate の対象」の既知のずれとは別）。

## PR 32 の再レビューの軽微（未対応）

- obs.rs `aura.malefic_counters` の尺度は 9。Malefic 4 枚 × 3 で最大 12（次に観測の並びを変えるときに 12 へ）。
- rig.rs: 同じ手で同じ席のデッキを 2 回切り混ぜると Rig.top がずれる（今の筋では起きない）。
- train/decks.py gear_swap: `cur` を部位で数える（今は deck_dist.py が元の装備を候補に足して避けている）。
- 単体テストが無い: 新しいオーラの観測値、Rig.top（rig_from と shuffle_deck）。

## PR 33（追放からのプレイで合法手 0）の残り

- Enshrine Sin を Horror・Hunger の許可で出すとき: Talishar の SelfCostModifier（IARCards.php:8285-8297）は Gate 以外なら +1 で、
  エンジンの支払い（viserai_k2::play_cost）も +1。合法手の判定（levia_k2::banish_mode_ok）は Pay_resources だけ +1 にしている
  （Horror でも +1 にすると記録 rec_c2・rec_c3 が 1 局ずつずれた。どちらが正しいか未調査）。Horror のボタンで払えず止まる余地がある。
- 学習の前に無作為対局でマスクが全部 0 の局面を探す（/tmp/vr/repro.py 相当。学習と同じデッキの分布とビューで 8192 局 × 32 手 × 数百反復）。道具にする。
