<?php
// Plays one scenario in a local Talishar checkout, headless, and prints the state after every input.
//
// Usage: php runner.php <talishar_dir> < scenario.json   (scenario format: see scenarios.py)
//        php runner.php <talishar_dir> --serve   then one scenario line (its "talishar" list may be empty),
//        then one input per line; each input gets one JSON line back (fuzz.py). An empty line ends the game.
// Talishar (GPL-3.0) is only called, not copied: this script includes its files from <talishar_dir>.
ob_start();
$tal = $argv[1];
$serve = in_array("--serve", $argv, true);
$sc = json_decode($serve ? fgets(STDIN) : stream_get_contents(STDIN), true);
chdir($tal);
error_reporting(E_ALL & ~E_WARNING & ~E_NOTICE & ~E_DEPRECATED);
if (!file_exists("APIKeys/APIKeys.php")) copy("APIKeys/APIKeys.php.template", "APIKeys/APIKeys.php");
// The same engine files Talishar's own puzzle verifier loads (Libraries/PuzzleEngine.php), plus the game setup.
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
include_once "MenuFiles/StartHelper.php";
// Talishar removed its puzzle code after 2026-11-03: then this tool's own copy of the step helpers is used.
if (file_exists("Libraries/PuzzleVerify.php")) include_once "Libraries/PuzzleVerify.php";
else include_once __DIR__ . "/puzzle_compat.php";
include_once __DIR__ . "/legal.php";   // record.py の {"legal":true} / {"probe":[...]}

// --- Start a game the way Start.php does, from deck files -------------------------------------------------
$gameName = (string)random_int(900000000, 999999999);
$gameDir = "./Games/$gameName/";
@mkdir($gameDir, 0700, true);
$filepath = $gameDir;
$filename = $gameDir . "gamestate.txt";
foreach ([1, 2] as $p) {
  $d = $sc["p$p"];
  $char = array_merge([$d["hero"]], $d["weapons"], $d["equip"]);
  file_put_contents($gameDir . "p{$p}Deck.txt",
    implode(" ", $char) . "\r\n" . implode(" ", $d["deck"]) . "\r\n" . str_repeat("\r\n", 10));
}
$firstPlayer = $sc["first"];
$fmt = $sc["format"] ?? "draft";   // Talishar format code name: "draft" (iAR) or "sage"
file_put_contents($gameDir . "GameFile.txt", "1\r\n2\r\n5\r\n$fmt\r\nprivate\r\n\r\n$firstPlayer\r\n");
$p1Key = "k1"; $p2Key = "k2"; $p1IsAI = "0"; $p2IsAI = "0"; $p1id = ""; $p2id = "";
$p1StartingHealth = ""; $format = $fmt;
$p1StartingEquipment = new stdClass(); $p2StartingEquipment = new stdClass();
$p1Inventory = ""; $p2Inventory = "";
$mem = fopen("php://memory", "w+");
fwrite($mem, "20 20\r\n");
foreach ([1, 2] as $p) {
  $h = fopen($gameDir . "p{$p}Deck.txt", "r");
  initializePlayerState($mem, $h, $p);
  fclose($h);
}
fwrite($mem, "\r\n0\r\n$firstPlayer\r\n1\r\n0\r\nM 1\r\n1\r\n\r\n" .
  "0 0 0 0 0 0 0 GY NA 0 0 0 0 0 0 0 NA 0 0 -1 -1 NA 0 0 0 -1 0 0 0 0 - 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 -1 0 0 0 0 0 0 0\r\n" .
  "\r\n\r\n\r\n\r\n0\r\n0 - - -\r\n\r\n\r\n1\r\n\r\n0\r\n\r\nk1\r\nk2\r\n0\r\n0\r\n\r\n0\r\n0\r\n0\r\n0\r\n0\r\n" . time() .
  "\r\n\r\n\r\n-\r\n\r\n\r\n0\r\n0\r\n");
rewind($mem);
$gamestate = stream_get_contents($mem);
fclose($mem);
file_put_contents($filename, $gamestate);
WriteGamestateCache($gameName, $gamestate);
file_put_contents($gameDir . "gamelog.txt", "");
$now = round(microtime(true) * 1000);
WriteCache($gameName, "1!$now!$now!-1!-1!$now!!!0!0!0!0!draft!5!0!0");
include "ParseGamestate.php";
include "StartEffects.php";
$lastWrittenGamestate = file_get_contents($filename);

function Stride($zone, $n)
{
  $out = [];
  for ($i = 0; $i + $n <= count($zone); $i += $n) $out[] = $zone[$i];
  return $out;
}

function TappedAllies($p) {
  $allies = GetAllies($p);
  $out = [];
  for ($i = 0; $i + AllyPieces() <= count($allies); $i += AllyPieces())
    if (intval($allies[$i + 11] ?? 0) == 1) $out[] = $allies[$i];  // AllyCard::Tapped()
  return $out;
}

// Mode 30's answer: a card id (its name), or a name the fuzz typed (Mask of Many Faces offers sage.NAMES, e.g.
// "Crouching Tiger", which is no card id: CardName gives "" for it, so the effect got no name).
function TextCardName($t) {
  if ($t === "") return "";
  $n = CardName($t);
  return $n !== "" ? $n : $t;
}

function Snapshot()
{
  global $turn, $currentPlayer, $mainPlayer, $winner, $actionPoints, $combatChain, $layers, $chainLinks, $currentTurn, $dqVars, $dqState;
  $out = ["dq_card" => strval($dqVars["cardID"] ?? ""),   // the card an Await prompt is about (Heave's YESNO, EVRShared.php:671-688)
    // The prompt's help text (SETDQCONTEXT, GameLogic.php:2593; "-" when none), for fuzz.py's fixed-answer log (prompt_audit.py)
    "dq_context" => strval($dqState[4] ?? ""),
    "phase" => $turn[0] ?? "", "current" => intval($currentPlayer), "main" => intval($mainPlayer),
    "winner" => intval($winner), "ap" => intval($actionPoints), "layers" => Stride($layers, LayerPieces()),
    "layer_cards" => Stride(array_slice($layers, 2), LayerPieces()),
    "layer_players" => array_map("intval", Stride(array_slice($layers, 1), LayerPieces())),
    "chain" => Stride($combatChain, CombatChainPieces()), "links" => count($chainLinks), "options" => $turn[2] ?? "",
    "turn" => intval($currentTurn), "chain_owner" => array_map("intval", Stride(array_slice($combatChain, 1), CombatChainPieces()))];
  // Cards of resolved links still on the open chain, with their owners (fab_jax puts them in the graveyard).
  $out["past_links"] = [];
  foreach ($chainLinks as $link)
    for ($i = 0; $i + ChainLinksPieces() <= count($link); $i += ChainLinksPieces())
      // Not an attack proxy from PLAY that is not an "AA" (an aura attack under Cosmo): the chain closing drops it
      // (CombatChain.php:1626), it never reaches the graveyard.
      if ($link[$i + 2] == 1 && !($i == 0 && $link[$i + 3] == "PLAY" && CardType($link[$i]) != "AA"))
        $out["past_links"][] = [$link[$i], intval($link[$i + 1])];
  // Every card of each resolved link, for PASTCHAINLINK-j-i options (fuzz.py Shove Off).
  $out["past_link_cards"] = array_map(fn($link) => Stride($link, ChainLinksPieces()), $chainLinks);
  // The card each option of a prompt points at ("MYHAND-2", or a bare hand index), for fuzz.py.
  $out["discard_pieces"] = DiscardPieces();   // MULTICHOOSEDISCARD options are discard indices
  $out["option_cards"] = array_map(fn($o) => PuzzleResolveAnswer(intval($currentPlayer), $o, $turn[0] ?? ""),
    ($turn[2] ?? "") === "" ? [] : explode(",", $turn[2]));
  foreach ([1, 2] as $p) {
    $banish = GetBanish($p);
    $b = [];
    for ($i = 0; $i + BanishPieces() <= count($banish); $i += BanishPieces())
      $b[] = $banish[$i] . ($banish[$i + 1] == "DOWN" ? ":down" : ($banish[$i + 1] == "INT" ? ":int" : ""));  // INT: intimidated
    $out["p$p"] = ["life" => intval(GetHealth($p)), "hero" => GetPlayerCharacter($p)[0] ?? "", "hand" => GetHand($p), "deck" => GetDeck($p),
      "grave" => Stride(GetDiscard($p), DiscardPieces()), "banish" => $b, "pitch" => Stride(GetPitch($p), PitchPieces()),
      "arsenal" => Stride(GetArsenal($p), ArsenalPieces()), "auras" => Stride(GetAuras($p), AuraPieces()), "items" => Stride(GetItems($p), ItemPieces()),
      "permanents" => Stride(GetPermanents($p), PermanentPieces()),
      "allies" => Stride(GetAllies($p), AllyPieces()), "resources" => intval(GetResources($p)[0] ?? 0),
      "tapped" => TappedAllies($p),
      "marked" => intval(GetPlayerCharacter($p)[13] ?? 0)];  // CC: the hero is marked (HNTShared.php:930-943)
    // Status (2 ready, 1 used, 0 destroyed), life / defense counters, tapped: for fuzz.py.
    $al = GetAllies($p);
    $out["p$p"]["ally_state"] = [];
    for ($i = 0; $i + AllyPieces() <= count($al); $i += AllyPieces())
      $out["p$p"]["ally_state"][] = [$al[$i], intval($al[$i + 1]), intval($al[$i + 2]), intval($al[$i + 11])];
    $ch = GetPlayerCharacter($p);
    $out["p$p"]["char"] = [];
    for ($i = 0; $i + CharacterPieces() <= count($ch); $i += CharacterPieces())
      $out["p$p"]["char"][] = [$ch[$i], intval($ch[$i + 1]), intval($ch[$i + 4]), intval($ch[$i + 14] ?? 0)];
  }
  // record.py（担当 A）: エンジンと比べるための追加の項目（docs/TALISHAR_PROTOCOL.md「Snapshot の x」）。既存の項目は変えない。
  $out["x"] = SnapshotExtra();
  // Blinding of the Old Ones renames every card of a blinded player "<id>~BLIND" for their turn (BlindPlayer,
  // MPGShared.php:131): the snapshot lists the plain ids, only the hero keeps the mark (the engine's sage.blind_now).
  $heroes = [$out["p1"]["hero"], $out["p2"]["hero"]];
  $out = StripBlind($out);
  [$out["p1"]["hero"], $out["p2"]["hero"]] = $heroes;
  return $out;
}

// Snapshot の "x": 今ターンの効果、各ゾーンの全要素（piece ごと）、class state と combat chain state の既定値でないもの、
// 資源、ターンの情報。Talishar の配列をそのまま切り分けるだけ（意味は Constants.php のコメント）。
function SnapshotExtra()
{
  global $currentTurnEffects, $nextTurnEffects, $combatChainState, $layers, $turn, $chainLinks, $chainLinkSummary, $classStateDefaults;
  global $actionPoints, $mainPlayer, $defPlayer, $currentPlayer, $decisionQueue, $dqVars, $EffectContext, $firstPlayer, $currentTurn;
  $chunk = fn($a, $n) => $n > 0 ? array_chunk(array_values($a), $n) : [];
  $x = ["turn" => array_values($turn ?? []), "first" => intval($firstPlayer), "effects" => $chunk($currentTurnEffects ?? [], CurrentTurnEffectsPieces()),
    "next_effects" => $chunk($nextTurnEffects ?? [], NextTurnEffectsPieces()), "layers" => $chunk($layers ?? [], LayerPieces()),
    "chain_links" => array_map(fn($l) => $chunk($l, ChainLinksPieces()), $chainLinks ?? []),
    "link_summary" => $chunk($chainLinkSummary ?? [], ChainLinkSummaryPieces()),
    "dq" => array_values($decisionQueue ?? []), "context" => strval($EffectContext ?? "")];
  $ccs = [];
  foreach ($GLOBALS as $k => $v) if (is_string($k) && str_starts_with($k, "CCS_") && is_int($v)) $ccs[substr($k, 4)] = $combatChainState[$v] ?? null;
  $x["ccs"] = $ccs;
  foreach ([1, 2] as $p) {
    $cs = [];
    $st = GetPlayerClassState($p);
    foreach ($classStateDefaults as $name => $def) if (isset($st[$name]) && strval($st[$name]) !== strval($def)) $cs[$name] = $st[$name];
    $x["p$p"] = ["class_state" => $cs, "resources" => array_values(GetResources($p)),
      "char" => $chunk(GetPlayerCharacter($p), CharacterPieces()), "grave" => $chunk(GetDiscard($p), DiscardPieces()),
      "arsenal" => $chunk(GetArsenal($p), ArsenalPieces()), "items" => $chunk(GetItems($p), ItemPieces()),
      "auras" => $chunk(GetAuras($p), AuraPieces()), "allies" => $chunk(GetAllies($p), AllyPieces()),
      "pitch" => $chunk(GetPitch($p), PitchPieces()), "banish" => $chunk(GetBanish($p), BanishPieces()),
      "char_effects" => array_values(GetCharacterEffects($p) ?? [])];
  }
  return $x;
}

// A blinded player's card id without its "~BLIND" (fuzz.py names the engine's card)
function NoBlind($c)
{
  return str_replace("~BLIND", "", (string)$c);
}

function StripBlind($x)
{
  if (is_string($x)) return str_replace("~BLIND", "", $x);
  if (is_array($x)) return array_map('StripBlind', $x);
  return $x;
}

// Flat index of a card in a zone with $pieces entries per card, or -1.
// SAGE: the first untapped item of the name (Concealed Object, fuzz.py A_ACTIVATE + 10; the tapped flag at + 10)
function UntappedItem($p, $name)
{
  $items = GetItems($p);
  for ($i = 0; $i + ItemPieces() <= count($items); $i += ItemPieces())
    if (NoBlind($items[$i]) === $name && ($items[$i + 10] ?? 0) != 1) return $i;
  return -1;
}

function ZoneIndex($zone, $pieces, $name)
{
  for ($i = 0; $i + $pieces <= count($zone); $i += $pieces) if (NoBlind($zone[$i]) === $name) return $i;
  // Transcend's Inner Chi has one id per Transcend card (MST095_inner_chi_blue ...); the engine has one inner_chi_blue.
  for ($i = 0; $i + $pieces <= count($zone); $i += $pieces) if (preg_replace('/^[A-Z]{3}\d{3}_/', '', NoBlind($zone[$i])) === $name) return $i;
  return -1;
}

// Fai's start of the game (StartEffects.php:129-142) asks for a Phoenix Flame of the deck (MAYCHOOSEDECK -> ADDDISCARD)
// before the opening draw. Declined here: the scenario's graveyard already holds the Flame the engine put there
// (fuzz.py random_game, fab_jax/sage.py phx_start), and its deck and hand are set below.
for ($k = 0; $k < 2 && ($turn[0] ?? "") == "MAYCHOOSEDECK"
     && in_array(GetPlayerCharacter(intval($currentPlayer))[0] ?? "", ["fai", "fai_rising_rebellion"], true); ++$k) {
  PuzzleBeginStep(1);
  ProcessInput(intval($currentPlayer), 99, "", "-", 0, [], false, "");
  PuzzleFinishStep();
}

// --- Rig the zones the scenario sets, after the opening draw -----------------------------------------------
PuzzleBeginStep(1);
$classStates = [1 => GetPlayerClassState(1), 2 => GetPlayerClassState(2)];
foreach ([1, 2] as $p) {
  $d = $sc["p$p"];
  if (isset($d["hand"])) { $z = &GetHand($p); $z = $d["hand"]; unset($z); }
  $z = &GetDeck($p); $z = $d["deck"]; unset($z);
  if (isset($d["life"])) { $z = &GetHealth($p); $z = $d["life"]; unset($z); }
  foreach ($d["banish"] ?? [] as $c) {
    $down = str_ends_with($c, ":down");
    BanishCardForPlayer($down ? substr($c, 0, -5) : $c, $p, "DECK", $down ? "DOWN" : "-");
  }
  foreach ($d["grave"] ?? [] as $c) AddGraveyard($c, $p, "DECK");
  foreach ($d["auras"] ?? [] as $c) PlayAura($c, $p, isToken: $c == "runechant");
  foreach ($d["arsenal"] ?? [] as $c) AddArsenal($c, $p, "DECK", "UP");
  foreach ($d["allies"] ?? [] as $c) PlayAlly($c, $p);
  // Boots of Omnis Ward's gem on (char piece 9: 0 off, 1 on): off makes Talishar pass priority for the player,
  // while the engine always offers the ability. Other gems keep Talishar's default: for Okana Scar Wraps an off
  // gem means "equip Edge of Autumn without asking" (CardLogic.php:1739-1745), as the engine does.
  $z = &GetPlayerCharacter($p);
  // Concealed Sedative's gem on too: off, its hit trigger never asks (PENCards.php IsActive); the engine always asks.
  // Hope Merchant's Hood's too (DefaultActiveState 0): off, Talishar passes priority for it, as Boots of Omnis Ward.
  for ($i = 0; $i + CharacterPieces() <= count($z); $i += CharacterPieces())
    if (in_array($z[$i], ["boots_of_omnis_ward", "concealed_sedative", "hope_merchants_hood"]) && ($z[$i + 9] ?? 2) == 0) $z[$i + 9] = 1;
  unset($z);
  // CC Levia, Shadowborn Abomination comes with Levia, Redeemed in her inventory (the Kyoto list; fab_jax/cc.py
  // assumes it too): Talishar puts it into play at game start (StartEffects.php:226-228, InventoryStartGameAbilities,
  // not run here) and keeps it in the inventory, which the Blasmophet transform asks for (CardLogic.php:2336).
  // gravy（v2）: シナリオに "inventory" があればそれを使う（空ならインベントリなし。エンジンは変身を扱わない）
  if (array_key_exists("inventory", $d)) {
    $inv = &GetInventory($p); $inv = $d["inventory"]; unset($inv);
    foreach ($d["inventory"] as $c) if ($c == "levia_redeemed") PutPermanentIntoPlay($p, $c);
  } else if ($fmt == "cc" && ($d["hero"] ?? "") == "levia_shadowborn_abomination") {
    $inv = &GetInventory($p); $inv = ["levia_redeemed"]; unset($inv);
    PutPermanentIntoPlay($p, "levia_redeemed");
  }
}
$currentTurn = $sc["turn"]; // 0 is the first turn, when Talishar also draws the defender up at its end
$layers = []; // setup is not a game event: drop triggers it raised (e.g. Viserai on creating Runechants)
// ...nor the turn counters it moved (a rigged 6-power card in banish would count for Levia this turn)
foreach ([1, 2] as $p) { $z = &GetPlayerClassState($p); $z = $classStates[$p]; unset($z); }
PuzzleFinishStep();

// --- Play the inputs ------------------------------------------------------------------------------------
// fuzz.py "rand": [v, low, high]: the next GetRandom(low, high) gives v (SAGE Life of the Party's mode is
// random; the engine's own draw is replayed here). Talishar seeds mt_rand from the game state once per
// input (CoreLibraries.php SeedRandom); this seeds it instead with the first seed that draws v.
// fuzz.py "rig" (CC): the cards the engine picked at random, [{p, zone, cards, mod, draw}]: zone "hand" for
// DiscardRandom (GetRandom(0, n - 1), none with one card; `draw` cards drawn first), "hand" with mod for
// BanishRandom / Intimidate (GetRandom() % n), "grave" for RandomBanish3GY (GetRandom(0, n - 1) each, the
// card removed before the next). The draws are worked out from the zones now, before every pass.
function RigDraws($rig, $st)
{
  $draws = [];
  foreach ($rig as $r) {
    $p = (int)$r["p"];
    if ($r["zone"] == "grave") $z = Stride(GetDiscard($p), DiscardPieces());
    else {
      $z = array_merge(GetHand($p), array_slice(GetDeck($p), 0, (int)($r["draw"] ?? 0)));
      // this input plays or pitches a hand card (the first copy, as RunStep finds it): it leaves the hand first
      if (($st["mode"] ?? null) === 27 && (int)($st["p"] ?? 0) == $p && ($j = array_search($st["name"], $z, true)) !== false)
        array_splice($z, $j, 1);
    }
    $mine = [];
    foreach ($r["cards"] as $c) {
      $i = array_search($c, $z, true);
      // not there (yet): rig only the entries before it (a later entry, such as a card chosen from the graveyard
      // after the random discard that puts it there, must not undo an earlier one)
      if ($i === false) return $draws;
      $n = count($z);
      // a hand roll indexes the hand sorted by name (CoreLibraries.php RandomHandIndex, used by DiscardRandom,
      // BanishRandom and Intimidate); the graveyard's is the zone's own order
      $v = $i;
      if ($r["zone"] != "grave") { $sorted = $z; sort($sorted, SORT_STRING); $v = array_search($c, $sorted, true); }
      if (!empty($r["mod"])) $mine[] = [$v, "mod", $n];
      else if ($r["zone"] == "grave" || $n > 1) $mine[] = [$v, 0, $n - 1];
      array_splice($z, $i, 1);
    }
    $draws = array_merge($draws, $mine);
  }
  return $draws;
}

function BeginStep($p, $st)
{
  PuzzleBeginStep($p);
  $draws = isset($st["rand"]) ? [$st["rand"]] : [];
  if (isset($st["rig"])) $draws = array_merge($draws, RigDraws($st["rig"], $st));
  if (!$draws) return;
  // TODO: no seed found within 3M leaves the last one silently; log it.
  for ($seed = 1; $seed < 3000000; ++$seed) {
    mt_srand($seed);
    $ok = true;
    foreach ($draws as [$v, $lo, $hi]) {
      $r = $lo === "mod" ? mt_rand() % $hi : mt_rand($lo, $hi);
      if ($r != $v) { $ok = false; break; }
    }
    if ($ok) break;
  }
  mt_srand($seed);
  $GLOBALS["randomSeeded"] = true;
}

// One input; returns its trace entry, which has "error" when the input could not be played.
function RunStep($st)
{
  global $turn, $layers, $mainPlayer, $currentPlayer, $currentTurn, $lastWrittenGamestate;
  // record.py（担当 A）: 今の判断点の合法な入力の一覧（legal.php）。状態は変えない。
  if (isset($st["legal"])) {
    PuzzleBeginStep(1);
    return ["legal" => LegalInputs(), "state" => Snapshot(), "unsettled" => LegalUnsettled()] + (empty($st["candidates"]) ? [] : ["candidates" => LegalCandidates()]);
  }
  // 正規化入力（docs/TALISHAR_PROTOCOL.md §4）で 1 手進める。生の入力に直してから既存の処理に渡す。
  if (isset($st["n"])) {
    $raw = LegalToRaw($st["n"]);
    if ($raw === null) return ["step" => $st, "error" => "no such input here", "state" => Snapshot()];
    return RunStep($raw) + ["raw" => $raw];
  }
  // record.py: 生の入力を 1 つずつ試し、受け付けられたかを返す（試すたびに今の状態へ戻す）。
  if (isset($st["probe"])) { $GLOBALS["LEGAL_DEBUG"] = !empty($st["debug"]); return ["probe" => LegalProbe($st["probe"])]; }
  if (isset($st["sync"])) {
    // fuzz.py: pass priority, whoever holds it, until one of `phases` is reached with `current` to act
    // (and no layers waiting when `empty`, except ones named in `allow`), a prompt, or the game moves past `turn`.
    $w = $st["sync"];
    for ($n = 0; $n < ($w["max"] ?? 40); ++$n) {
      BeginStep(1, $st);
      if ($turn[0] == "OVER") break;
      if (isset($w["turn"]) && $currentTurn > $w["turn"]) break;
      if (isset($w["stop_main"]) && $currentTurn == $w["turn"] && $mainPlayer != $w["stop_main"]) break;
      if (in_array($turn[0], $w["phases"], true) && (!isset($w["current"]) || $currentPlayer == $w["current"])
          && (!isset($w["turn"]) || $currentTurn == $w["turn"]) && (!isset($w["main"]) || $mainPlayer == $w["main"])
          && (empty($w["empty"]) || count(array_diff(Stride($layers, LayerPieces()), $w["allow"] ?? [])) == 0)) break;
      // A prompt is never passed: passing answers it (No, or decline), which the engine did not choose.
      if (!in_array($turn[0], ["M", "A", "D", "B", "INSTANT", "ARS", "ENDTURN"], true)) break;
      if (!empty($w["layers"]) && count($layers) == 0) break;  // only resolve what is waiting
      $before = $lastWrittenGamestate;
      ProcessInput(intval($currentPlayer), 99, "", "-", 0, [], false, "");
      PuzzleFinishStep();
      if ($lastWrittenGamestate === $before) return ["step" => $st, "error" => "pass had no effect", "state" => Snapshot(), "passes" => $n];
    }
    return ["step" => $st, "state" => Snapshot(), "passes" => $n];
  }
  if (isset($st["until"])) {
    // Pass priority, whoever holds it, until the phase is reached with no layers waiting.
    for ($n = 0; $n < 30; ++$n) {
      BeginStep(1, $st);
      if ($turn[0] == $st["until"] && count($layers) == 0 && (!isset($st["main"]) || $mainPlayer == $st["main"])) break;
      // PROMPT: pass priority until a player is asked something (a choice, a button, yes/no).
      if ($st["until"] == "PROMPT" && !in_array($turn[0], ["M", "A", "D", "B", "P", "INSTANT", "ARS", "PDECK", "ENDTURN"], true)) break;
      ProcessInput(intval($currentPlayer), 99, "", "-", 0, [], false, "");
      PuzzleFinishStep();
    }
    $snap = Snapshot();
    if ($n == 30) return ["step" => $st, "error" => "phase not reached", "state" => $snap];
    return ["step" => $st, "state" => $snap, "passes" => $n];
  }
  $p = $st["p"];
  $mode = $st["mode"];
  $card = (string)($st["card"] ?? "-");
  $button = (string)($st["button"] ?? "");
  BeginStep($p, $st);
  if (isset($st["name"])) {
    $name = $st["name"];
    switch ($st["zone"] ?? "hand") {
      case "hand": $i = ZoneIndex(GetHand($p), 1, $name); break;   // Inner Chi: any MSTnnn_ id (ZoneIndex)
      // CC: Fang's second Obsidian Fire Vein is the `nth` (1) copy of the name (fuzz.py, the engine's A_ACTIVATE + 5)
      case "char": $i = isset($st["nth"]) ? CharCopy($p, $name, (int)$st["nth"]) : FindCharacterIndex($p, $name); break;
      // SAGE: the engine counts playable Crouching Tigers (x tt), any copy will do: the first one Talishar
      // lets this player play (an expired one keeps its place in the banished zone).
      case "banish": $i = $name == "crouching_tiger" ? PlayableTiger($p, (int)($st["qi"] ?? 0)) : (isset($st["down"]) ? BanishCopy(GetBanish($p), $name, (bool)$st["down"], (int)($st["nth"] ?? 0))
                                             : ZoneIndex(GetBanish($p), BanishPieces(), $name)); break;
      case "theirbanish": $i = ZoneIndex(GetBanish(3 - $p), BanishPieces(), $name); break;
      case "arsenal": $i = ZoneIndex(GetArsenal($p), ArsenalPieces(), $name); break;
      // An aura attack (Cosmo) is the `nth` copy of the name (fuzz.py, the engine's ward slot).
      case "aura": $i = ZoneCopy(GetAuras($p), AuraPieces(), $name, (int)($st["nth"] ?? 0)); break;
      case "item": $i = isset($st["untapped"]) ? UntappedItem($p, $name) : ZoneIndex(GetItems($p), ItemPieces(), $name); break;   // SAGE: Gold (fuzz.py, A_ACTIVATE + 7)
      case "ally": $i = ZoneCopy(GetAllies($p), AllyPieces(), $name, (int)($st["nth"] ?? 0)); break;
      // Oscilio: the `osc`-th copy of the name that may be played now (fuzz.py; the graveyards' orders differ)
      case "grave": $i = isset($st["osc"]) ? PlayableGraveCopy($p, $name, (int)$st["osc"])
                                           : ZoneIndex(GetDiscard($p), DiscardPieces(), $name); break;
      default: $i = -1;
    }
    if ($i < 0) return ["step" => $st, "error" => "$name not found", "state" => Snapshot()];
    $card = $mode == 4 ? GetHand($p)[$i] : (string)$i;   // the hand card's own id (Inner Chi: MSTnnn_inner_chi_blue)
  }
  // Inner Chi pitched, arsenaled or ordered back from the pitch zone (PDECK) by name: its own MSTnnn_ id
  if ($mode === 4 || $mode === 6)
    foreach ((($GLOBALS["turn"][0] ?? "") == "PDECK" ? [Stride(GetPitch($p), PitchPieces())] : [GetHand($p)]) as $z)
      if (!in_array($card, $z, true) && ($k = ZoneIndex($z, 1, $card)) >= 0) { $card = $z[$k]; break; }
  $before = $lastWrittenGamestate;
  try {
    if ($mode === "OPT") {
      // Talishar's own "OPT" input keeps an empty list as one blank card: drop empty entries (fuzz.py)
      $top = array_values(array_filter(explode(",", $button), "strlen"));
      $bot = array_values(array_filter(explode(",", $card), "strlen"));
      // Inner Chi by name: the looked-at card's own MSTnnn_ id (the prompt holds them as turn[2] "top;bottom")
      $seen = array_values(array_filter(explode(",", str_replace(";", ",", $turn[2] ?? "")), "strlen"));
      foreach ([&$top, &$bot] as &$l) foreach ($l as &$c) {
        $k = array_search($c, $seen, true);
        if ($k === false && ($k = ZoneIndex($seen, 1, $c)) >= 0) $c = $seen[$k];
        if ($k !== false && $k >= 0) $seen[$k] = "";
      }
      unset($l, $c);
      OptAndLog(new Deck($p), $p, $top, $bot);
      ContinueDecisionQueue();
    }
    else ProcessInput($p, $mode, $button, $card, count($st["chk"] ?? []), $st["chk"] ?? [], false,
      isset($st["text_card"]) ? TextCardName($st["text_card"]) : "");   // mode 30: a card name
    PuzzleFinishStep();
  } catch (Throwable $e) {
    return ["step" => $st, "error" => $e->getMessage()];
  }
  // gravy（v2）: 追加コストが払えず Talishar が状態を巻き戻した（RevertGamestate。例: RequiresDiscard のカードで捨てる手札が無い、
  // NetworkingLibraries.php:4035-4041）。人の undo と同じで対局は進まないので、行き止まり（TALISHAR_PROTOCOL.md §5.2）として拒否する。
  // runner は undo の控え（gamestateBackup_N.txt）を試行のたびに戻さないので、巻き戻し先は本物の対局と違う古い状態になる。
  if (!empty($GLOBALS["gamestateReverted"])) return ["step" => $st, "error" => "reverted", "state" => Snapshot()];
  $snap = Snapshot();
  if (PuzzleStateKey(explode("\r\n", $lastWrittenGamestate)) === PuzzleStateKey(explode("\r\n", $before)))
    return ["step" => $st, "error" => "input had no effect", "state" => $snap];
  return ["step" => $st, "state" => $snap];
}

// The `nth` copy of `name` in a player's character zone (counting destroyed copies too), -1 when it is destroyed.
function CharCopy($p, $name, $nth) {
  $char = GetPlayerCharacter($p);
  for ($i = 0; $i < count($char); $i += CharacterPieces())
    if (NoBlind($char[$i]) == $name && $nth-- == 0) return $char[$i + 1] != 0 ? $i : -1;
  return -1;
}

// The `nth` copy of `name` in a player's graveyard that Talishar lets them play now (Oscilio), -1 when none.
function PlayableGraveCopy($p, $name, $nth) {
  global $turn;
  $d = GetDiscard($p);
  for ($i = 0; $i + DiscardPieces() <= count($d); $i += DiscardPieces())
    if (NoBlind($d[$i]) == $name && IsPlayable($d[$i], $turn[0], "GY", $i) && $nth-- == 0) return $i;
  return -1;
}

// The `nth` copy of `name` in a zone (fuzz.py counts the engine's allies in the order they came into play).
function ZoneCopy($zone, $pieces, $name, $nth) {
  for ($i = 0; $i + $pieces <= count($zone); $i += $pieces)
    if (NoBlind($zone[$i]) == $name && $nth-- == 0) return $i;
  return -1;
}

// $qi: the Blessing of Qi bonus the engine gives this Tiger (sage.on_link: the largest left, 0 for none);
// Talishar ties each bonus to one Tiger's UniqueID (AuraAbilities.php ADDLIMITEDCURRENTEFFECT).
function PlayableTiger($p, $qi) {
  global $currentTurnEffects;
  $bonus = [];
  for ($j = 0; $j + CurrentTurnEffectsPieces() <= count($currentTurnEffects); $j += CurrentTurnEffectsPieces()) {
    $c = $currentTurnEffects[$j];
    if ($currentTurnEffects[$j + 1] == $p && str_starts_with($c, "blessing_of_qi_"))
      $bonus[$currentTurnEffects[$j + 2]] = $c == "blessing_of_qi_red" ? 3 : ($c == "blessing_of_qi_yellow" ? 2 : 1);
  }
  $banish = GetBanish($p);
  $first = -1;
  for ($i = 0; $i + BanishPieces() <= count($banish); $i += BanishPieces()) {
    if ($banish[$i] != "crouching_tiger" || $banish[$i + 1] != "TT") continue;
    if ($first < 0) $first = $i;
    if (($bonus[$banish[$i + 2]] ?? 0) == $qi) return $i;
  }
  return $first >= 0 ? $first : ZoneIndex($banish, BanishPieces(), "crouching_tiger");
}

// The `nth` copy of `name` in a banish zone that is face-down (or not): fuzz.py plays the engine's copy.
function BanishCopy($banish, $name, $down, $nth) {
  for ($i = 0; $i + BanishPieces() <= count($banish); $i += BanishPieces())
    if (NoBlind($banish[$i]) == $name && ($banish[$i + 1] == "DOWN") == $down && $nth-- == 0) return $i;
  return -1;
}

$trace = [["step" => null, "state" => Snapshot()]];
foreach ($sc["talishar"] as $st) {
  $trace[] = $t = RunStep($st);
  if (isset($t["error"])) break;
}
if ($serve) {
  $out = fn($x) => [ob_get_level() && ob_clean(), fwrite(STDOUT, json_encode($x) . "\n"), fflush(STDOUT)];
  $out($trace[count($trace) - 1]);
  while (($line = fgets(STDIN)) !== false && trim($line) !== "") {
    $GLOBALS["replayLogLines"] = "";
    $GLOBALS["randAny"] = false; $GLOBALS["randomSeeded"] = false;
    try { $t = RunStep(json_decode($line, true)); } catch (Throwable $e) { $t = ["error" => $e->getMessage()]; }
    // record.py: この入力の間に Talishar が乱数を使った（GetRandom が種を入れた。CoreLibraries.php:50-56,65-94）
    if ((!empty($GLOBALS["randomSeeded"]) || !empty($GLOBALS["randAny"])) && !isset($t["legal"]) && !isset($t["probe"])) $t["rand"] = true;
    // Talishar's game log of this input, as plain text
    $t["log"] = array_values(array_filter(array_map(fn($l) => trim(html_entity_decode(strip_tags($l))),
      explode("\r\n", $GLOBALS["replayLogLines"] ?? ""))));
    $out($t);
  }
}

DeleteCache($gameName);
foreach (glob("./Games/$gameName/*") ?: [] as $f) @unlink($f);
@rmdir("./Games/$gameName");
while (ob_get_level()) ob_end_clean();
fwrite(STDOUT, json_encode($trace) . "\n");
