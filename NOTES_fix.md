# NOTES_fix.md — 担当 C2（エンジンを Talishar の記録と全一致にする）の作業メモ

基準: コミット 549f06e で replay = 66 局中 38 局が最後まで一致、35,524 手。bench 約 360〜455 ns/手（他の負荷でぶれる）。

## 直したずれ
1. Jittery Bones の選択肢: デッキが空なら MYDECK-0 を足さない（SEAShared.php:425-428）。Blood in the Water は空でも足す。→ 43 局 / 36,434 手。

## 残っているずれ（最新の replay の止まった所）
（下に更新）

## 試した仮説と結果
