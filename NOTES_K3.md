# NOTES_K3 — 担当 K3（Ally 6 種と Ally の上限）

作業ツリー `/home/user/wt/k3`（ブランチ `wt-k3`、出発点 b4170d4）。スクラッチ `/tmp/agentK3/`。

## カードごとの状態

| カード | 状態 | 根拠 |
|---|---|---|
| Limpit, Hop-a-long | 済 | 攻撃だけの Ally（攻撃コスト 1）、攻撃に go again（手札から出すときは無し: 実機 t1・t18）。単体テスト `limpit_go_again_only_when_attacking` |
| Swabbie | 済 | 攻撃だけの Ally（攻撃コスト 2、t19）。`swabbie_attack` |
| Wailer Humperdinck | 済 | 攻撃だけの Ally（攻撃コスト 6。払えなければ合法手に無い）。`wailer_kills_oysten_order_triggers`・`wailer_unaffordable` |
| Chowder, Hearty Cook | 済 | Sawbones と同じ組（Instant / Attack）。Instant で `Game::gain_life(p, 1)`（中身は K2）。`chowder_instant_gains_life` |
| Moray le Fay | 済 | Sawbones と同じ組。Instant はコスト {r}、支払いの後に自分と相手の全部の Ally から 1 体を選ぶ → 解決で +1 力カウンター。`moray_power_counter`・`moray_auto_target_self`・`moray_instant_unaffordable` |
| Oysten, Heart of Gold | 済 | 攻撃だけの Ally（コスト 0）。死亡時に持ち主の誘発（Gold）→ WATERYGRAVE と ORDERTRIGGERS。`oysten_attack`・`wailer_kills_oysten_order_triggers` |

## 決めた共通の仕組み

- **Ally の破壊の順**: `Game::destroy_ally(player, i)`（名前・引数は v1 のまま）が `remove_ally` の直後に `cards::v11_k3::ally_destroyed` を呼び、
  そのあと墓地へ置いて WATERYGRAVE を積む（Talishar の DestroyAlly: AllyDestroyedAbility → RemoveAllyEffects → AllyAddGraveyard、AllyAbilities.php:87-107）。
  死亡時の誘発は `Layer { kind: LK_TRIGGER, card: Oysten, ability: TR_OYSTEN(30) }`。ほかの担当は `destroy_ally` を呼ぶだけでよい。
- **ORDERTRIGGERS の鍵**: 選択肢の鍵を `v11_k3::order_key(&layer)` にした（WATERYGRAVE の誘発は `ORDER_KEY_WG = 0xFE`、それ以外はカード）。
  Talishar の WATERYGRAVE の層のカードは文字列 "WATERYGRAVE"（CardSetters.php:876-878）なので、Oysten の誘発と WATERYGRAVE は別の選択肢になる。
  逆に、同じプレイヤーの別の watery grave の Ally が同時に 2 体死ぬと、Talishar は同じ鍵 2 つなので聞かない（v1 のエンジンはカードが違えば聞いていた。v1 の記録には出ない筋）。
  正規化入力・option_cards は `order_key_name`（"WATERYGRAVE"）。
- **Ally の +1 力カウンター**: `Ally.power`（piece 9）。攻撃力に足すのは `v11_k3::attack_power_mod`（cards/mod.rs の `attack_power` の 1 か所。攻撃しているのが場の Ally なら、
  チェインのカードのスロットの Ally のカウンター）。照合は `snapshot_x` の allies の 5 番目（Talishar の `x.allies[i][9]`）。
- **Moray の対象の選択の行動**: 同じカードの Ally が 2 体いても区別できるよう、Moray の CHOOSEMULTIZONE だけは
  自分の Ally = `A_ALLY`（スロット）、相手の Ally = `A_TARGET`（1+スロット）で表す（`A_CHOOSE` はゾーン×カードで同名の Ally を区別できない）。
  正規化入力は `{"t":"choose","zone":"myally"/"theirally","card":…,"slot":i}`。判定は「決定キューの先頭が OP_C_MORAY_SET」。
- **MAX_ALLY 24**: `Player.ally_overflow`（add_ally が溢れたら立つ）と `types::ZONE_OVERFLOWS`（Zone::push・insert の溢れの回数、プロセス全体の
  AtomicU32。溢れたときだけ触る `#[cold]` の関数）。selfplay の不変量で両方を見る。`Config::from_deck_json`・`from_scenario_json` は
  1 人の Ally のカード（場・手札・デッキ・墓地・アーセナル）が 24 を超えるとエラー。
- selfplay の範囲の確認（ライフ ≤ 40）は、Chowder のライフ回復で 40 を超えるので 1000 に広げた。

## 使った定数

- `OP_C_MORAY_OPTS` 195、`OP_C_MORAY_SET` 196（K3 の範囲 195〜219）
- `TR_OYSTEN` 30（K3 の範囲 30〜39）
- `ORDER_KEY_WG` 0xFE（ORDERTRIGGERS の選択肢の鍵。カード ID の範囲の外。範囲表に無い種類）

## 記録と照合（2026-12-13）

- 自分の記録（`--decks data/decks/gravy_best_1207.json --swap 12 --swap-from <6 枚の文字列 ID>`、手元で記録）:
  - tr2: seed 43000〜43015（16 局）16/16 最後まで一致（13,369 手）。Moray の Instant・相手の Ally を選ぶ・Oysten の ORDERTRIGGERS 両方の順（14 回）を含む。
  - tr3: seed 43100〜43131（32 局）32/32（23,065 手）。
  - tr4: seed 43200〜43247（48 局）、tr5: seed 43300〜43315（16 局）。
  - **合計 112 局を記録、109 局が最後まで一致（81,810 手。2000 手の打ち切り 2 局を含む）**。残りの 3 局（g43234・g43240・g43304）は
    入れ替えで Ally のカードが 25 枚になったデッキで、`Config` が MAX_ALLY 超えとして拒否する（指示どおりの動作。記録ツール側で
    Ally を 24 枚までに抑えるべき → 報告）。
  - 記録の中の出現（112 局）: Ally の起動 chowder 1005・moray 879・swabbie 392・limpit 383・wailer 292・oysten 199、BUTTONINPUT Instant 73・Attack 64、
    Oysten の ORDERTRIGGERS の `order` 94（両方の並び）、Moray の対象で自分の Ally を選ぶ 176 など。
  - まとめ: `/mnt/project-files/gravy/traces_k/K3.tar.gz`（tr2〜tr5）。
  - 注意: `--swap-from` はカードの**文字列 ID** のカンマ区切り（数の ID ではない。数を渡すと黙って v1 だけのデッキになる）。
- v1 の記録: traces 66/66、traces2 96/96（変更後）。
- selfplay 300 局（k3deck = 自分の 6 枚 ×3 + Riggermortis・Sawbones ×3 = Ally 24 枚）: 不変量 OK。

## 速さ（参考値、6 人で共有の混んだコンテナ）

- 変更前（b4170d4）: bench legal+step 639 ns/手、Game 2456 バイト。
- 変更後: Game 2656 バイト（+200: Ally 6→8 バイト（power と詰め物）×24 体×2 人 = 384 と、16 体×6 バイト×2 = 192 の差 +192、ally_overflow など）。
  変更前のバイナリ（/tmp/agentK3/base）と交互に 2 回: 変更前 918・865 ns/手、変更後 729・891 ns/手（負荷でぶれる。差は見えない）。
  v1 のデッキの bench は手数（2,011,076 手）が変更前と同じ（v1 の挙動は変わっていない）。

## traces_v11b（全 200 局、GRAVY_ALLOW_UNIMPL=1）

- 最後まで一致 0 局、一致の中央値 8 手・最大 141 手（ほとんどが他の担当のカードで早く止まる: Crown of Dominion の開始時 Gold 84 局、
  Balance of Justice など装備、Cheating Scoundrel、Loot、Eye of Ophidia、色違いの Saltwater Swell…）。
- 止まる直前の入力か食い違いの文に K3 のカードが出る 6 局を見たが、原因はすべて他の担当のカード（Loot the Hold の効果、Saltwater Swell 赤・黄の
  ピッチ、Eye of Ophidia のピッチ誘発、防御時の MAYCHOOSEMULTIZONE（Crown of Providence と推測））。K3 のカードが原因のずれは 0。

## エンジン主導の照合（lock2.py、ROOT を k3 に、/tmp/agentK3/lock/）

- `--policy aggro --mod many_k3.py`（両者の場に Ally 3〜10 体（7 割が K3 の 6 種）、墓地に K3 の 6 種、デッキは k3deck）12 局: 12/12 終局まで一致（7,661 手）。
  seed 43700〜 の 8 局: 8/8 終局まで一致。
- `--policy random`（k3deck、局面の書き換えなし）6 局: 5 局終局・1 局 1500 手の打ち切りまで一致（7,125 手）。
