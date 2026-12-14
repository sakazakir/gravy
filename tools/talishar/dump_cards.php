<?php
// Talishar のカード定義関数から、プールのカードのスタッツを JSON で書き出す。
// 使い方: php tools/talishar/dump_cards.php <talishar_dir> < data/pool.txt > data/cards.json
// Talishar (GPL-3.0) は呼び出すだけで、コードは写さない。
ob_start();
$tal = $argv[1];
$ids = array_values(array_filter(array_map("trim", explode("\n", stream_get_contents(STDIN))), fn($l) => $l !== "" && $l[0] !== "#"));
chdir($tal);
error_reporting(E_ALL & ~E_WARNING & ~E_NOTICE & ~E_DEPRECATED);
if (!file_exists("APIKeys/APIKeys.php")) copy("APIKeys/APIKeys.php.template", "APIKeys/APIKeys.php");
include_once "WriteLog.php";
include_once "GameLogic.php";
include_once "GameTerms.php";
include_once "HostFiles/Redirector.php";
include_once "Libraries/SHMOPLibraries.php";
include_once "Libraries/StatFunctions.php";
include_once "Libraries/UILibraries.php";
include_once "Libraries/PlayerSettings.php";
include_once "Libraries/NetworkingLibraries.php";
include_once "Libraries/CacheLibraries.php";
include_once "includes/MetafyHelper.php";
include_once "AI/CombatDummy.php";
include_once "Libraries/HTTPLibraries.php";
include_once "Libraries/ReplayLibraries.php";
require_once "Libraries/CoreLibraries.php";
include_once "APIKeys/APIKeys.php";
include_once "Libraries/ValidationLibraries.php";
include_once "includes/functions.inc.php";
$out = [];
foreach ($ids as $id) {
  $r = ["id" => $id, "name" => CardName($id), "type" => CardType($id), "subtype" => CardSubType($id),
    "class" => CardClass($id), "talent" => CardTalent($id), "cost" => intval(GeneratedCardCost($id)),
    "pitch" => intval(PitchValue($id)), "power" => intval(GeneratedPowerValue($id)), "block" => intval(GeneratedBlockValue($id)),
    "go_again" => (bool)HasGoAgain($id), "watery_grave" => HasWateryGrave($id), "high_tide" => HasHighTide($id),
    "blade_break" => HasBladeBreak($id), "battleworn" => HasBattleworn($id), "temper" => HasTemper($id),
    "legendary" => HasLegendary($id), "ally_health" => intval(GeneratedCharacterHealth($id))];
  // v2（Levia）: Blood Debt。HasBloodDebt（CardDictionary.php:4090）はヒーローの状態を読むので、その先の「カードのクラスか生成の表」だけを呼ぶ
  $cls = GetClass($id, 0);
  $r["blood_debt"] = (bool)($cls != "-" ? $cls->HasBloodDebt() : GeneratedHasBloodDebt($id));
  $out[] = $r;
}
while (ob_get_level()) ob_end_clean();
echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_UNICODE) . "\n";
