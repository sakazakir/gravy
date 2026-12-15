<?php
// Step helpers for runner.php when the Talishar checkout has no Libraries/PuzzleVerify.php (Talishar removed its puzzle
// code after 2026-11-03). Written for this tool; they only call Talishar's own engine functions, with the same effect as
// the helpers of the older checkouts (runner.php uses those when they exist).

if (!defined("PUZZLE_HAND_PROMPTS")) define("PUZZLE_HAND_PROMPTS", ["CHOOSEHAND" => true, "MAYCHOOSEHAND" => true]);

// Run a Talishar file (ParseGamestate.php, WriteGamestate.php) in the global scope it expects.
function PuzzleIncludeGlobal($__file)
{
  foreach (array_keys($GLOBALS) as $__name) {
    if ($__name !== "GLOBALS" && $__name !== "__file" && $__name !== "__name") $$__name = &$GLOBALS[$__name];
  }
  include $__file;
  if (isset($lastWrittenGamestate)) $GLOBALS["lastWrittenGamestate"] = $lastWrittenGamestate;
}

// A gamestate's content without the lines that change on every write (turn counters, timers, the last update id),
// so two states can be compared for "nothing happened". The line numbers are those of the older checkouts; the newer
// WriteGamestate adds 4 lines at the end (ally damage and token stats), which change only with the board.
function PuzzleStateKey($lines)
{
  $links = intval($lines[56] ?? 0);
  $volatile = [11, 18, 29, 36, 63 + $links, 66 + $links, 67 + $links, 68 + $links, 70 + $links];
  foreach ($volatile as $i) unset($lines[$i]);
  return md5(implode("\n", $lines));
}

// Load the gamestate and reset the per-request globals, as ProcessInput.php does before an input.
function PuzzleBeginStep($player)
{
  if (!function_exists("ParseGamestate")) PuzzleIncludeGlobal("ParseGamestate.php");
  else ParseGamestate();
  $GLOBALS["playerID"] = $player;
  $GLOBALS["isProcessInput"] = true;
  $GLOBALS["otherPlayer"] = 3 - intval($GLOBALS["currentPlayer"]);
  // gravy（v2）: 1 つの入力の中で前の段が乱数を使ったか（record.py の "rand"。段ごとに randomSeeded を戻すので、ここで足し合わせる）
  $GLOBALS["randAny"] = !empty($GLOBALS["randAny"]) || !empty($GLOBALS["randomSeeded"]);
  foreach (["skipWriteGamestate", "conceded", "randomSeeded", "MakeStartTurnBackup", "MakeStartGameBackup"] as $k)
    $GLOBALS[$k] = false;
  foreach (["mainPlayerGamestateStillBuilt", "makeCheckpoint", "makeBlockBackup"] as $k) $GLOBALS[$k] = 0;
  $GLOBALS["gamestateReverted"] = false;   // gravy（v2）: RevertGamestate（ParseGamestate.php:372-）が動いたか（runner.php RunStep）
  $GLOBALS["afterResolveEffects"] = [];
  $GLOBALS["animations"] = [];
  $GLOBALS["priorEvents"] = $GLOBALS["events"] ?? [];
  $GLOBALS["events"] = [];
}

// Finish an input as ProcessInput.php does: macros, game over, the AIs, the combat cache, then write the gamestate.
function PuzzleFinishStep()
{
  ProcessMacros();
  if ($GLOBALS["winner"] != 0 && ($GLOBALS["turn"][0] ?? "") != "YESNO") {
    $GLOBALS["inGameStatus"] = $GLOBALS["GameStatus_Over"];
    $GLOBALS["turn"][0] = "OVER";
    $GLOBALS["currentPlayer"] = 1;
    $GLOBALS["events"] = [];
  }
  CombatDummyAI();
  if ($GLOBALS["p1IsAI"] == "1" || $GLOBALS["p2IsAI"] == "1") EncounterAI();
  CacheCombatResult();
  if (!$GLOBALS["skipWriteGamestate"]) {
    DoGamestateUpdate();
    $GLOBALS["filename"] = $GLOBALS["filepath"] . "gamestate.txt";
    PuzzleIncludeGlobal("WriteGamestate.php");
  }
}

// The card an option names: a zone reference (MYHAND-2) or, in a hand prompt, a hand index.
function PuzzleResolveAnswer($player, $answer, $phase)
{
  if (preg_match('/^(MY|THEIR)[A-Z]+-\d+$/', $answer)) return GetMZCard($player, $answer);
  if (ctype_digit($answer) && isset(PUZZLE_HAND_PROMPTS[$phase])) return GetHand($player)[intval($answer)] ?? $answer;
  return $answer;
}
