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
  - 注意: `--swap-from` はカードの**文字列 ID** のカンマ区切り（数の ID ではない。数を渡すと黙って v1 だけのデッキになる）。
- v1 の記録: traces 66/66、traces2 96/96（変更後）。
- selfplay 300 局（k3deck = 自分の 6 枚 ×3 + Riggermortis・Sawbones ×3 = Ally 24 枚）: 不変量 OK。

## 速さ（参考値、6 人で共有の混んだコンテナ）

- 変更前（b4170d4）: bench legal+step 639 ns/手、Game 2456 バイト。
