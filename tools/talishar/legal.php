<?php
// 今の判断点で Talishar が受け付ける入力を列挙する（runner.php の {"legal":true} と {"probe":[...]} から呼ぶ）。
// Talishar（GPL-3.0）のコードは写さず、その関数（IsPlayable、CanPassPhase など）を呼ぶだけ。
// 列挙の規則（どの入力を数え、どれを除くか）と根拠の行番号は docs/TALISHAR_PROTOCOL.md に書く。
//
// 1 つの入力は ["n" => 正規化した入力, "r" => runner.php の RunStep に渡す生の入力]。
// 同じ正規化入力になる生の入力が複数あるときは、最初の 1 つ（ゾーンの先頭に近いもの）だけを残す。

// 優先権の判断点（手札・装備などを押す画面）。それ以外の $turn[0] は決定キューのプロンプト。
const LEGAL_PRIORITY_PHASES = ["M", "A", "D", "B", "P", "INSTANT", "ARS", "PDECK"];

// プロンプトの選択肢の接頭辞 → 正規化したゾーン名
const LEGAL_MZ_ZONES = [
  "MYHAND" => "myhand", "THEIRHAND" => "theirhand", "MYDISCARD" => "mygrave", "THEIRDISCARD" => "theirgrave",
  "MYDECK" => "mydeck", "THEIRDECK" => "theirdeck", "MYITEMS" => "myitems", "THEIRITEMS" => "theiritems",
  "MYALLY" => "myally", "THEIRALLY" => "theirally", "MYAURAS" => "myauras", "THEIRAURAS" => "theirauras",
  "MYCHAR" => "mychar", "THEIRCHAR" => "theirchar", "MYARS" => "myarsenal", "THEIRARS" => "theirarsenal",
  "MYARSENAL" => "myarsenal", "THEIRARSENAL" => "theirarsenal", "MYBANISH" => "mybanish", "THEIRBANISH" => "theirbanish",
  "MYPITCH" => "mypitch", "THEIRPITCH" => "theirpitch", "MYPERM" => "myperm", "THEIRPERM" => "theirperm",
  "LAYER" => "layer", "CC" => "chain", "COMBATCHAINLINK" => "chain", "COMBATCHAINATTACKS" => "pastattack",
  "PASTCHAINLINK" => "pastlink", "MYSOUL" => "mysoul", "THEIRSOUL" => "theirsoul",
];

// 自分の（$p から見た）ゾーンの配列と 1 枚の要素数
function LegalZone($p, $zone)
{
  return match ($zone) {
    "hand" => [GetHand($p), HandPieces()],
    "grave" => [GetDiscard($p), DiscardPieces()],
    "arsenal" => [GetArsenal($p), ArsenalPieces()],
    "char" => [GetPlayerCharacter($p), CharacterPieces()],
    "items" => [GetItems($p), ItemPieces()],
    "allies" => [GetAllies($p), AllyPieces()],
    "auras" => [GetAuras($p), AuraPieces()],
    "banish" => [GetBanish($p), BanishPieces()],
    "perm" => [GetPermanents($p), PermanentPieces()],
    "pitch" => [GetPitch($p), PitchPieces()],
  };
}

// 墓地のカードの向き（piece 2 の mod。"DOWN" などは裏向き）
function LegalGraveDown($p, $i)
{
  $d = GetDiscard($p);
  return isFaceDownMod($d[$i + 2] ?? "-");
}

// Ally の番号（場に出た順＝Talishar の配列の順。0 から）
function LegalAllySlot($i) { return intdiv($i, AllyPieces()); }

// 優先権の判断点で押せる入力。BuildGameState.php の各ゾーンの $playable（画面で押せる）と
// NetworkingLibraries.php ProcessInput の各 mode の受け付け条件（どちらも IsPlayable）の両方を満たすもの。
function LegalPriority($p)
{
  global $turn, $combatChain, $mainPlayer;
  $phase = $turn[0];
  $out = [];
  $r = "";
  if ($phase == "PDECK") {
    // ピッチしたカードをデッキの下に置く順（mode 6、カード名で指定。NetworkingLibraries.php:108-119）
    foreach (Stride(GetPitch($p), PitchPieces()) as $c)
      $out[] = ["n" => ["t" => "bottom", "card" => NoBlind($c)], "r" => ["p" => $p, "mode" => 6, "card" => $c]];
    return $out;
  }
  // 手札（mode 27。P はピッチ、B はブロック、ほかはプレイ）。ARS ではアーセナルに置く（mode 4、HasCard で手札にあれば可:
  // NetworkingLibraries.php:77-88。画面は ARS のとき手札をすべて mode 4 で押せる: BuildGameState.php:797,818）。
  // ARS でも手札以外のゾーンは他のフェイズと同じく IsPlayable で押せる（Ally の攻撃など）。
  [$hand] = LegalZone($p, "hand");
  foreach ($hand as $i => $c) {
    if ($phase == "ARS") { $out[] = ["n" => ["t" => "arsenal", "card" => NoBlind($c)], "r" => ["p" => $p, "mode" => 4, "card" => $c]]; continue; }
    if (!IsPlayable($c, $phase, "HAND", $i)) continue;
    // 解決ステップでの「アクションを出す＝パスして、鎖が閉じた後に自動で出す」近道は数えない（PlayCard、
    // NetworkingLibraries.php:2712-2763）。同じ結果はパスの後の判断点で出せる。
    if (LegalIsResolutionShortcut($c, "HAND", $i)) continue;
    $t = $phase == "P" ? ["t" => "pitch", "card" => NoBlind($c)] : ($phase == "B" ? ["t" => "block", "from" => "hand", "card" => NoBlind($c)]
      : ["t" => "play", "from" => "hand", "card" => NoBlind($c)]);
    $out[] = ["n" => $t, "r" => ["p" => $p, "mode" => 27, "card" => strval($i)]];
  }
  if ($phase != "P") {
    // アーセナル（mode 5。画面は P のとき押せない: BuildGameState.php:1173）
    [$z, $n] = LegalZone($p, "arsenal");
    for ($i = 0; $i + $n <= count($z); $i += $n) {
      if (!IsPlayable($z[$i], $phase, "ARS", $i)) continue;
      if (LegalIsResolutionShortcut($z[$i], "ARS", $i)) continue;
      $t = $phase == "B" ? ["t" => "block", "from" => "arsenal", "card" => NoBlind($z[$i])] : ["t" => "play", "from" => "arsenal", "card" => NoBlind($z[$i])];
      $out[] = ["n" => $t, "r" => ["p" => $p, "mode" => 5, "card" => strval($i)]];
    }
    // ヒーローと装備（mode 3。画面は壊れていない（status > 0）ものだけ押せる: BuildGameState.php:984-985）
    [$z, $n] = LegalZone($p, "char");
    for ($i = 0; $i + $n <= count($z); $i += $n) {
      if (intval($z[$i + 1]) <= 0 || !IsPlayable($z[$i], $phase, "CHAR", $i)) continue;
      $t = $phase == "B" ? ["t" => "block", "from" => "char", "card" => NoBlind($z[$i])] : ["t" => "ability", "zone" => "char", "card" => NoBlind($z[$i])];
      $out[] = ["n" => $t, "r" => ["p" => $p, "mode" => 3, "card" => strval($i)]];
    }
    // 墓地（mode 36。画面: 表向きで PlayableFromGraveyard か AbilityPlayableFromGraveyard、かつ IsPlayable: BuildGameState.php:857-858）
    [$z, $n] = LegalZone($p, "grave");
    for ($i = 0; $i + $n <= count($z); $i += $n) {
      $c = $z[$i];
      $ok = (PlayableFromGraveyard($c, "-", $p, $i) && !isFaceDownMod($z[$i + 2] ?? "-")) || AbilityPlayableFromGraveyard($c, $i);
      if (!$ok || !IsPlayable($c, $phase, "GY", $i)) continue;
      if (LegalIsResolutionShortcut($c, "GY", $i)) continue;
      $out[] = ["n" => ["t" => "play", "from" => "grave", "card" => NoBlind($c)], "r" => ["p" => $p, "mode" => 36, "card" => strval($i)]];
    }
    // アイテム（mode 10）
    [$z, $n] = LegalZone($p, "items");
    for ($i = 0; $i + $n <= count($z); $i += $n) {
      if (!IsPlayable($z[$i], $phase, "PLAY", $i)) continue;
      if (LegalIsResolutionShortcut($z[$i], "PLAY", $i)) continue;
      $out[] = ["n" => ["t" => "item", "card" => NoBlind($z[$i])], "r" => ["p" => $p, "mode" => 10, "card" => strval($i)]];
    }
    // Ally（mode 24。画面: IsPlayable かつ（status 2 か タップされていない）: BuildGameState.php:1367-1368）
    {
      [$z, $n] = LegalZone($p, "allies");
      for ($i = 0; $i + $n <= count($z); $i += $n) {
        if (!IsPlayable($z[$i], $phase, "PLAY", $i)) continue;
        if (!($z[$i + 1] == 2 || !CheckTapped("MYALLY-" . $i, $p))) continue;
        if (LegalIsResolutionShortcut($z[$i], "PLAY", $i)) continue;
        $out[] = ["n" => ["t" => "ally", "slot" => LegalAllySlot($i), "card" => NoBlind($z[$i])], "r" => ["p" => $p, "mode" => 24, "card" => strval($i)]];
      }
      // オーラ（mode 22。画面: status 2 かつ IsPlayable: BuildGameState.php:1418）
      [$z, $n] = LegalZone($p, "auras");
      for ($i = 0; $i + $n <= count($z); $i += $n) {
        if (!($z[$i + 1] == 2 && IsPlayable($z[$i], $phase, "PLAY", $i))) continue;
        $out[] = ["n" => ["t" => "aura", "card" => NoBlind($z[$i])], "r" => ["p" => $p, "mode" => 22, "card" => strval($i)]];
      }
      // パーマネント（mode 34）
      [$z, $n] = LegalZone($p, "perm");
      for ($i = 0; $i + $n <= count($z); $i += $n) {
        if (!IsPlayable($z[$i], $phase, "PLAY", $i)) continue;
        $out[] = ["n" => ["t" => "perm", "card" => NoBlind($z[$i])], "r" => ["p" => $p, "mode" => 34, "card" => strval($i)]];
      }
      // 追放（mode 14）
      [$z, $n] = LegalZone($p, "banish");
      for ($i = 0; $i + $n <= count($z); $i += $n) {
        if (!IsPlayable($z[$i], $phase, "BANISH", $i)) continue;
        $out[] = ["n" => ["t" => "play", "from" => "banish", "card" => NoBlind($z[$i])], "r" => ["p" => $p, "mode" => 14, "card" => strval($i)]];
      }
      // 戦闘の鎖の上のカードの能力（mode 21: BuildGameState.php:423-424）
      for ($i = 0; $i + CombatChainPieces() <= count($combatChain); $i += CombatChainPieces()) {
        if (!(AbilityPlayableFromCombatChain($combatChain[$i]) && IsPlayable($combatChain[$i], $phase, "PLAY", $i))) continue;
        $out[] = ["n" => ["t" => "chain", "card" => NoBlind($combatChain[$i])], "r" => ["p" => $p, "mode" => 21, "card" => strval($i)]];
      }
    }
  }
  if (CanPassPhase($phase)) $out[] = ["n" => ["t" => "pass"], "r" => ["p" => $p, "mode" => 99]];
  return $out;
}

// PlayCard の冒頭（NetworkingLibraries.php:2712-2763）が「出さずに戻してパスする」近道になる入力か。
function LegalIsResolutionShortcut($cardID, $from, $index)
{
  global $turn;
  if ($turn[0] == "P" || $turn[0] == "B") return false;
  if (SearchLayersForPhase("RESOLUTIONSTEP") == -1) return false;
  $cardType = CardType($cardID);
  $canPlayAsInstant = CanPlayAsInstant($cardID, $index, $from) || DelimStringContains($cardType, "I") && $turn[0] != "M";
  if ($canPlayAsInstant) return false;
  $p = intval($GLOBALS["currentPlayer"]);
  $isAnAction = $from != "PLAY" && DelimStringContains($cardType, "A") && !GoesOnCombatChain($turn[0], $cardID, $from, $p);
  $card = GetClass($cardID, $p);
  if ($card != "-" && $card->IsAttackLayer()) $isAnAction = false;
  $isNotAbility = GetAbilityTypes($cardID, $index, $from) == "" || GetAbilityNames($cardID, $index, $from) == "-,Action";
  if ($isAnAction && $isNotAbility && !HasMeld($cardID)) return true;
  $blockShortcut = in_array($cardID, ["teklo_plasma_pistol", "plasma_barrel_shot", "cogwerx_dueling_pistol"], true)
    && str_contains(GetAbilityNames($cardID, $index, $from), "Attack");
  return GetResolvedAbilityType($cardID, $from) == "A" && !$blockShortcut;
}

// プロンプトの選択肢 1 つ（"MYHAND-2" など）を正規化する。$p は答えるプレイヤー。
function LegalOption($p, $opt)
{
  // 今ターンの効果を選ぶ（ダメージを防ぐ効果の選択など: "CURRENTTURNEFFECTS-4"）。同じ効果は同じ入力。
  if (preg_match('/^CURRENTTURNEFFECTS-(\d+)$/', $opt, $m)) {
    global $currentTurnEffects;
    return ["t" => "choose", "zone" => "effect", "card" => NoBlind($currentTurnEffects[intval($m[1])] ?? $opt)];
  }
  if (preg_match('/^([A-Z]+)-(\d+)(?:-(\d+))?$/', $opt, $m) && isset(LEGAL_MZ_ZONES[$m[1]])) {
    $zone = LEGAL_MZ_ZONES[$m[1]];
    $card = NoBlind(GetMZCard($p, $opt));
    $n = ["t" => "choose", "zone" => $zone, "card" => $card];
    $owner = str_starts_with($m[1], "THEIR") ? 3 - $p : $p;
    $i = intval($m[2]);
    if ($zone == "myally" || $zone == "theirally") $n["slot"] = LegalAllySlot($i);
    if (($zone == "mygrave" || $zone == "theirgrave") && LegalGraveDown($owner, $i)) $n["down"] = true;
    if ($zone == "layer") $n["slot"] = intdiv($i, LayerPieces());
    if ($zone == "chain") $n["slot"] = intdiv($i, CombatChainPieces());
    if ($zone == "pastlink") { $n["link"] = intval($m[3] ?? 0); $n["slot"] = intdiv($i, ChainLinksPieces()); }
    return $n;
  }
  return null;
}

// 複数選択（mode 19）の組み合わせ。$opts の添字の部分集合のうち大きさが [$min, $max] のもの。
function LegalSubsets($k, $min, $max)
{
  $out = [];
  for ($mask = 0; $mask < (1 << $k); ++$mask) {
    $s = [];
    for ($j = 0; $j < $k; ++$j) if ($mask & (1 << $j)) $s[] = $j;
    if (count($s) >= $min && count($s) <= $max) $out[] = $s;
  }
  return $out;
}

// 決定キューのプロンプトの入力。BuildPlayerInputPopup.php が出すボタン・カードと、ProcessInput の受け付け条件。
function LegalPrompt($p)
{
  global $turn;
  $phase = $turn[0];
  $opts = ($turn[2] ?? "") === "" ? [] : explode(",", $turn[2]);
  $out = [];
  $mayPass = false;   // 「選ばない」（パス）が別の結果になるプロンプト
  switch ($phase) {
    case "YESNO":
    case "DOCRANK":
      // パス（mode 99）は NO と同じ（PassInput、NetworkingLibraries.php:1729-1731）なので数えない。
      // 「今ターンは聞かない」（mode 115）は設定の変更なので数えない。
      $out[] = ["n" => ["t" => "yes"], "r" => ["p" => $p, "mode" => 20, "button" => "YES"]];
      $out[] = ["n" => ["t" => "no"], "r" => ["p" => $p, "mode" => 20, "button" => "NO"]];
      break;
    case "BUTTONINPUT":
    case "BUTTONINPUTNOPASS":
    case "CHOOSEARCANE":
    case "CHOOSETRIGGERS":
    case "ARSENALORHEAVE":
      foreach ($opts as $o)
        $out[] = ["n" => ["t" => "button", "label" => $o], "r" => ["p" => $p, "mode" => 17, "button" => $o]];
      break;
    case "DYNPITCH":
    case "CHOOSENUMBER":
    case "NUMBERINPUT":
      foreach ($opts as $o)
        $out[] = ["n" => ["t" => "number", "value" => intval($o)], "r" => ["p" => $p, "mode" => 7, "button" => $o]];
      break;
    case "CHOOSECARD":
    case "MAYCHOOSECARD":
      foreach ($opts as $o) if ($o !== "")
        $out[] = ["n" => ["t" => "choose", "zone" => "card", "card" => NoBlind($o)], "r" => ["p" => $p, "mode" => 23, "button" => $o]];
      $mayPass = $phase == "MAYCHOOSECARD";
      break;
    case "CHOOSETOP":
    case "CHOOSEBOTTOM":
      foreach ($opts as $o) if ($o !== "")
        $out[] = ["n" => ["t" => $phase == "CHOOSETOP" ? "choosetop" : "choosebottom", "card" => NoBlind($o)],
          "r" => ["p" => $p, "mode" => $phase == "CHOOSETOP" ? 8 : 9, "button" => $o, "card" => $o]];
      break;
    case "CHOOSEHAND":
    case "MAYCHOOSEHAND":
    case "CHOOSEHANDCANCEL":
    case "MAYCHOOSEHANDHEAVE":
      $hand = GetHand($p);
      foreach ($opts as $o) if ($o !== "" && $o !== "PASS")
        $out[] = ["n" => ["t" => "choose", "zone" => "myhand", "card" => NoBlind($hand[intval($o)] ?? $o)], "r" => ["p" => $p, "mode" => 16, "card" => $o]];
      $mayPass = str_starts_with($phase, "MAY");
      break;
    case "CHOOSEDECK":
    case "MAYCHOOSEDECK":
    case "CHOOSETHEIRDECK":
    case "MAYCHOOSETHEIRDECK":
      $deck = GetDeck(str_contains($phase, "THEIR") ? 3 - $p : $p);
      foreach ($opts as $o) if ($o !== "" && $o !== "PASS")
        $out[] = ["n" => ["t" => "choose", "zone" => str_contains($phase, "THEIR") ? "theirdeck" : "mydeck", "card" => NoBlind($deck[intval($o)] ?? $o)],
          "r" => ["p" => $p, "mode" => 11, "card" => $o]];
      $mayPass = str_starts_with($phase, "MAY");
      break;
    case "CHOOSEMULTIZONE":
    case "MAYCHOOSEMULTIZONE":
      $lim = ["MAXCOUNT" => null, "MINCOUNT" => null];
      $off = 0;
      while ($off < count($opts) && preg_match('/^(MAXCOUNT|MINCOUNT)-(\d+)$/', $opts[$off], $m)) { $lim[$m[1]] = intval($m[2]); ++$off; }
      if ($off > 0) {
        // 複数選択（mode 19 の chk は MAXCOUNT/MINCOUNT を除いた添字: NetworkingLibraries.php:255-318）
        $real = array_slice($opts, $off);
        $max = $lim["MAXCOUNT"] ?? count($real);
        $min = $lim["MINCOUNT"] ?? 0;
        foreach (LegalSubsets(count($real), $min, $max) as $s) {
          $cards = array_map(fn($j) => LegalOption($p, $real[$j]), $s);
          usort($cards, fn($a, $b) => strcmp(json_encode($a), json_encode($b)));
          $out[] = ["n" => ["t" => "multi", "items" => $cards], "r" => ["p" => $p, "mode" => 19, "chk" => array_map("strval", $s)]];
        }
        break;
      }
      foreach ($opts as $o) if ($o !== "" && $o !== "PASS")
        $out[] = ["n" => LegalOption($p, $o) ?? ["t" => "choose", "zone" => "raw", "card" => $o], "r" => ["p" => $p, "mode" => 16, "card" => $o]];
      $mayPass = $phase == "MAYCHOOSEMULTIZONE";
      break;
    case "CHOOSEDISCARD":
    case "MAYCHOOSEDISCARD":
    case "CHOOSEDISCARDCANCEL":
    case "CHOOSEARSENAL":
    case "MAYCHOOSEARSENAL":
    case "CHOOSEARSENALCANCEL":
    case "CHOOSECHARACTER":
    case "CHOOSETHEIRCHARACTER":
    case "CHOOSECOMBATCHAIN":
    case "MAYCHOOSECOMBATCHAIN":
    case "CHOOSEPERMANENT":
    case "MAYCHOOSEPERMANENT":
    case "CHOOSEMYAURA":
    case "CHOOSEBANISH":
    case "CHOOSETHEIRHAND":
    case "CHOOSECARDID":
    case "MAYCHOOSETHEIRDISCARD":
      // 選択肢は各ゾーンの添字（ChoosePopup の mode 16）
      $zoneOf = ["DISCARD" => "MYDISCARD", "ARSENAL" => "MYARS", "THEIRCHARACTER" => "THEIRCHAR", "CHARACTER" => "MYCHAR",
        "COMBATCHAIN" => "CC", "PERMANENT" => "MYPERM", "MYAURA" => "MYAURAS", "BANISH" => "MYBANISH", "THEIRHAND" => "THEIRHAND",
        "THEIRDISCARD" => "THEIRDISCARD"];
      $key = preg_replace('/^(MAY)?CHOOSE|CANCEL$/', '', $phase);
      foreach ($opts as $o) if ($o !== "" && $o !== "PASS") {
        $n = $phase == "CHOOSECARDID" ? ["t" => "choose", "zone" => "card", "card" => NoBlind($o)]
          : (LegalOption($p, ($zoneOf[$key] ?? "RAW") . "-" . $o) ?? ["t" => "choose", "zone" => "raw", "card" => $o]);
        $out[] = ["n" => $n, "r" => ["p" => $p, "mode" => 16, "card" => $o]];
      }
      $mayPass = str_starts_with($phase, "MAY");
      break;
    case "HANDTOPBOTTOM":
      foreach (GetHand($p) as $c) {
        $out[] = ["n" => ["t" => "handtop", "card" => NoBlind($c)], "r" => ["p" => $p, "mode" => 12, "button" => $c]];
        $out[] = ["n" => ["t" => "handbottom", "card" => NoBlind($c)], "r" => ["p" => $p, "mode" => 13, "button" => $c]];
      }
      break;
    case "ORDERTRIGGERS":
      // 同時の誘発の順番。runner から ProcessInput の "REORDER"（ApplyTriggerOrder、NetworkingLibraries.php:1404-1407,1655-）で並べる。
      // cards の並び: 後ろのものほど先に解決する（画面の「右端が先に解決」と同じ）。パス（既定の順を受け入れる）は数えない（同じ並びの入力と同じ）。
      $ids = TriggerOrderCardIDs($turn[2] ?? "");
      foreach (LegalPerms($ids) as $perm)
        $out[] = ["n" => ["t" => "order", "cards" => array_map("NoBlind", $perm)], "r" => ["p" => $p, "mode" => "REORDER", "button" => implode(",", $perm)]];
      break;
    case "OK":
    case "MULTISHOWCARDSDECK":
    case "MULTISHOWCARDSTHEIRDECK":
      $out[] = ["n" => ["t" => "ok"], "r" => ["p" => $p, "mode" => 99]];
      break;
    case "OPT":
      // 上と下に分けて並べる（runner.php の "OPT"）。上の並び × 下の並びのすべて。
      $seen = array_values(array_filter(explode(",", str_replace(";", ",", $turn[2] ?? "")), "strlen"));
      foreach (LegalOptOrders($seen) as [$top, $bot])
        $out[] = ["n" => ["t" => "opt", "top" => array_map("NoBlind", $top), "bottom" => array_map("NoBlind", $bot)],
          "r" => ["p" => $p, "mode" => "OPT", "button" => implode(",", $top), "card" => implode(",", $bot)]];
      break;
    default:
      if (str_starts_with($phase, "MULTICHOOSE") || str_starts_with($phase, "MAYMULTICHOOSE")) {
        // mode 19。$turn[2] = "最大-選択肢,...-最小"（NetworkingLibraries.php:319-356）
        $params = explode("-", $turn[2] ?? "");
        $max = intval($params[0]);
        $list = ($params[1] ?? "") === "" ? [] : explode(",", $params[1]);
        $min = count($params) > 2 ? intval($params[2]) : 0;
        $min = min($min, count($list));
        // gravy（v2 K2）: 組をすべて並べると C(k, 6) 個になる（墓地 30 枚の Soul Harvest で 2^30 の走査が終わらなかった）ので、
        // 選べるカードの一覧（pool）と枚数の範囲だけを 1 つの入力として返す。組は record.py が seed つきで選び（"multi" の入力に直す）、
        // replay はエンジンの選べるカードの一覧と比べる。行き止まりの判定はしない（LegalInputs・LegalStateAlive で生きているとみなす）
        // FINDINDICES "GY"（GameLogic.php:319-325）は Discard::TotalCards（配列の要素数 = 枚数の 3 倍、Classes/Discard.php:40-42）まで
        // 回すので、墓地に無い添字（カードの無い選択肢）が並ぶ。画面には出ない（選べない）ので一覧から外す（engine/TODO.md）
        $items = [];
        $keys = [];
        foreach ($list as $j => $o) {
          $it = LegalMultiItem($p, $phase, $o);
          if (is_numeric($it["card"])) continue;
          $items[] = $it;
          $keys[] = strval($j);
        }
        // gravy（v3 担当 H）: 次が VALIDATEALLDIFFERENTNAME（Call for Backup）なら名前の同じ組は巻き戻し（GameLogic.php:2350-2366）なので、
        // record.py が名前の違う組だけを選ぶよう印を付ける
        global $decisionQueue;
        $nx = ($decisionQueue[0] ?? "") == "VALIDATEALLDIFFERENTNAME" ? ["distinct" => true] : [];
        $out[] = ["n" => ["t" => "multi_pool", "items" => $items, "min" => $min, "max" => min($max, count($items))] + $nx,
          "r" => ["p" => $p, "mode" => 19, "pool" => $keys, "min" => $min, "max" => min($max, count($items))]];
        break;
      }
      // 知らないプロンプト: 生の選択肢をそのまま mode 16 で出す（record.py が "unknown_prompt" として数える）
      foreach ($opts as $o)
        $out[] = ["n" => ["t" => "unknown", "phase" => $phase, "opt" => $o], "r" => ["p" => $p, "mode" => 16, "card" => $o]];
      $mayPass = true;
  }
  if ($mayPass && CanPassPhase($phase)) $out[] = ["n" => ["t" => "pass"], "r" => ["p" => $p, "mode" => 99]];
  return $out;
}

function LegalMultiItem($p, $phase, $o)
{
  switch ($phase) {
    case "MULTICHOOSEHAND": case "MAYMULTICHOOSEHAND": return ["zone" => "myhand", "card" => NoBlind(GetHand($p)[intval($o)] ?? $o)];
    case "MULTICHOOSEDISCARD": return ["zone" => "mygrave", "card" => NoBlind(GetDiscard($p)[intval($o)] ?? $o)] + (LegalGraveDown($p, intval($o)) ? ["down" => true] : []);
    case "MULTICHOOSETHEIRDISCARD": return ["zone" => "theirgrave", "card" => NoBlind(GetDiscard(3 - $p)[intval($o)] ?? $o)] + (LegalGraveDown(3 - $p, intval($o)) ? ["down" => true] : []);
    case "MULTICHOOSEDECK": return ["zone" => "mydeck", "card" => NoBlind(GetDeck($p)[intval($o)] ?? $o)];
    case "MULTICHOOSETHEIRDECK": return ["zone" => "theirdeck", "card" => NoBlind(GetDeck(3 - $p)[intval($o)] ?? $o)];
    case "MULTICHOOSEBANISH": return ["zone" => "mybanish", "card" => NoBlind(GetBanish($p)[intval($o)] ?? $o)];
    case "MULTICHOOSEITEMS": return ["zone" => "myitems", "card" => NoBlind(GetItems($p)[intval($o)] ?? $o)];
    default: return ["zone" => "text", "card" => $o];
  }
}

// OPT の並べ方のすべて（上の順列 × 下の順列）。同じ名前の並びは後で 1 つにまとめる。
function LegalOptOrders($cards)
{
  $out = [];
  $k = count($cards);
  for ($mask = 0; $mask < (1 << $k); ++$mask) {
    $top = []; $bot = [];
    for ($j = 0; $j < $k; ++$j) if ($mask & (1 << $j)) $top[] = $cards[$j]; else $bot[] = $cards[$j];
    foreach (LegalPerms($top) as $t) foreach (LegalPerms($bot) as $b) $out[] = [$t, $b];
  }
  return $out;
}

function LegalPerms($a)
{
  if (count($a) <= 1) return [$a];
  $out = [];
  foreach ($a as $i => $x) {
    $rest = $a; array_splice($rest, $i, 1);
    foreach (LegalPerms($rest) as $r) $out[] = array_merge([$x], $r);
  }
  return $out;
}

// Talishar が受け付ける入力（同じ正規化入力は先頭の 1 つ）。行き止まりの除外はしない。
function LegalAccepted()
{
  global $turn, $currentPlayer;
  if (($turn[0] ?? "") == "OVER" || intval($GLOBALS["winner"]) != 0) return [];
  $p = intval($currentPlayer);
  $all = in_array($turn[0], LEGAL_PRIORITY_PHASES, true) ? LegalPriority($p) : LegalPrompt($p);
  $all = LegalSplitClasses($p, $all);
  $seen = [];
  $out = [];
  foreach ($all as $x) {
    $k = json_encode($x["n"]);
    if (isset($seen[$k])) continue;
    $seen[$k] = true;
    $out[] = $x;
  }
  return $out;
}

// gravy（v2、PR #22 レビュー 重大3・4）: 追放のカード（追放からのプレイ mode 14、MYBANISH・THEIRBANISH の選択肢）と今ターンの効果
// （CURRENTTURNEFFECTS の選択肢）は、同じ名前でも状態が違えば別の入力にする（Talishar は添字ごとに聞く）。同じ名前の中で最初に出た
// 状態の組は今までの形のまま、2 組目以降は "i"（その組の最初の位置。追放は BanishPieces、効果は CurrentTurnEffectPieces で割った添字）を足す。
// 状態の分け方はエンジンの levia_k2::banish_class・Game::opt_class_key と同じ。
function LegalSplitClasses($p, $all)
{
  $classes = [];
  foreach ($all as $j => $x) {
    $c = LegalClassOf($p, $x);
    if ($c === null) continue;
    [$i, $key] = $c;
    $nk = json_encode($x["n"]);
    if (!isset($classes[$nk])) $classes[$nk] = [];
    if (!isset($classes[$nk][$key])) $classes[$nk][$key] = $i;
    if (array_key_first($classes[$nk]) !== $key) $all[$j]["n"]["i"] = $classes[$nk][$key];
  }
  return $all;
}

// 入力 x が状態で分ける対象なら [位置, 状態の鍵]、そうでなければ null。
function LegalClassOf($p, $x)
{
  global $currentTurnEffects;
  $r = $x["r"];
  if (($x["n"]["t"] ?? "") == "play" && ($x["n"]["from"] ?? "") == "banish" && ($r["mode"] ?? null) === 14) {
    $off = intval($r["card"]);
    return [intdiv($off, BanishPieces()), LegalBanishClass($p, $off)];
  }
  if (($r["mode"] ?? null) !== 16 || !is_string($r["card"] ?? null)) return null;
  if (preg_match('/^(MY|THEIR)BANISH-(\d+)$/', $r["card"], $m)) {
    $off = intval($m[2]);
    return [intdiv($off, BanishPieces()), LegalBanishClass($m[1] == "MY" ? $p : 3 - $p, $off)];
  }
  if (preg_match('/^CURRENTTURNEFFECTS-(\d+)$/', $r["card"], $m)) {
    $off = intval($m[1]);
    // 効果のカードと残りの回数（NumUses = piece 3。Fallen Herald の残りの軽減量: OMNShared.php:135-147 FloatingPrevention）
    return [intdiv($off, CurrentTurnEffectPieces()), "k" . ($currentTurnEffects[$off] ?? "") . "|" . ($currentTurnEffects[$off + 3] ?? 0)];
  }
  return null;
}

// 追放（持ち主 owner）の配列の位置 off のカードの状態の鍵: カード・mod（TT・INT・裏向き）・Gate の許可があるか・どの Horror の許可に入るか
// （GetBanishPlayModes の FindSpecificEffect、NetworkingLibraries.php:2615-2620）。
function LegalBanishClass($owner, $off)
{
  global $CurrentTurnEffects;
  $b = GetBanish($owner);
  $mod = $b[$off + 1] ?? "-";
  $uid = $b[$off + 2] ?? "-";
  $gate = $CurrentTurnEffects->FindSpecificEffect("gate_to_iarathael", $uid, $owner)->Index() != -1 ? 1 : 0;
  $horror = $CurrentTurnEffects->FindSpecificEffect("shadowrealm_horror_red-PLAY", $uid, $owner)->Index();
  // Painful Passage の効果が結び付いたカード（SUPCards.php:2789。追放から出して攻撃すると +3 か go again）は別の手
  $pp = ($CurrentTurnEffects->FindSpecificEffect("painful_passage_red-buff", $uid, $owner)->Index() != -1 ? 1 : 0)
    | ($CurrentTurnEffects->FindSpecificEffect("painful_passage_red-go_again", $uid, $owner)->Index() != -1 ? 2 : 0);
  return "k" . ($b[$off] ?? "") . "|" . ($mod == "TT" ? 1 : 0) . "|" . ($mod == "INT" ? 1 : 0) . "|" . (isFaceDownMod($mod) ? 1 : 0) . "|$gate|$horror" . ($pp ? "|pp$pp" : "");
}

// 今の判断点の合法な入力の一覧。Talishar が受け付ける入力のうち、その後どう答えても対局が進まなくなる
// （払えないコストのピッチ、選択肢の無いプロンプト）ものを除く。Talishar は払えないカードのプレイも受け付けるが、
// 人はそこで undo するしかない（docs/TALISHAR_PROTOCOL.md「行き止まりの除外」）。終局なら空。
function LegalInputs()
{
  $acc = LegalAccepted();
  $out = [];
  $saved = $GLOBALS["lastWrittenGamestate"];
  foreach ($acc as $x) {
    if ($x["n"]["t"] == "pass" || $x["n"]["t"] == "multi_pool" || LegalLeadsAlive($saved, $x["r"], 0)) $out[] = $x;
  }
  LegalRestore($saved);
  PuzzleBeginStep(1);
  return $out;
}

// 状態 $saved で生の入力 $raw を入れた後、対局が進められるか（行き止まりでないか）。
function LegalLeadsAlive($saved, $raw, $depth)
{
  LegalRestore($saved);
  $t = RunStep($raw);
  if (isset($t["error"])) return false;
  return LegalStateAlive($depth + 1);
}

// 今の状態（RunStep の直後）が行き止まりでないか。
function LegalStateAlive($depth)
{
  global $turn, $currentPlayer;
  if (intval($GLOBALS["winner"]) != 0 || ($turn[0] ?? "") == "OVER") return true;
  $phase = $turn[0];
  if ($phase == "P") {
    // 払えるか: 浮いている資源＋手札のピッチできるカードのピッチ値の合計 >= 必要な資源（Resources piece 0, 1）
    $p = intval($currentPlayer);
    $res = GetResources($p);
    $have = intval($res[0] ?? 0);
    foreach (GetHand($p) as $i => $c) if (IsPlayable($c, "P", "HAND", $i, $r, $p, $turn[3] ?? "")) $have += intval(PitchValue($c));
    if ($have < intval($res[1] ?? 0)) return false;
    // gravy（v2）: 払い終えた後に追加コストで巻き戻る（RunStep の "reverted"）ピッチしか無ければ行き止まり。ピッチを 1 枚ずつ試す
    // （4 段まで。それより深い連鎖は進められるとみなす）。
    if ($depth >= 4) return true;
    $acc = LegalAccepted();
    $here = $GLOBALS["lastWrittenGamestate"];
    foreach ($acc as $x) if ($x["n"]["t"] != "pass" && LegalLeadsAlive($here, $x["r"], $depth)) return true;
    return false;
  }
  if (in_array($phase, LEGAL_PRIORITY_PHASES, true)) return true;
  if ($depth >= 4) return true;   // 深いプロンプトの連鎖は進められるとみなす（推測。record.py の "no legal input" で確かめる）
  $acc = LegalAccepted();
  if (!$acc) return false;
  if ($acc[0]["n"]["t"] == "multi_pool") return $acc[0]["n"]["max"] >= $acc[0]["n"]["min"] && $acc[0]["n"]["min"] <= count($acc[0]["n"]["items"]); // gravy（v2 K2）
  $here = $GLOBALS["lastWrittenGamestate"];
  foreach ($acc as $x) if (LegalLeadsAlive($here, $x["r"], $depth)) return true;
  return false;
}

// 生の入力を 1 つずつ試して、受け付けられたか（状態が変わったか）を返す。試すたびに今の状態へ戻す。
// Talishar の undo は使わず、runner が書いた gamestate（ファイルとキャッシュ）をそのまま書き戻す。
function LegalProbe($raws)
{
  global $gameName, $filename;
  $saved = $GLOBALS["lastWrittenGamestate"];
  // 何もしない入力（手札の無い添字）の結果。自動処理の途中の状態では、無効な入力でも自動処理が進むので、
  // それと同じ結果になる入力は「受け付けられた」と数えない（same_as_null）。
  LegalRestore($saved);
  RunStep(["p" => intval($GLOBALS["currentPlayer"]), "mode" => 27, "card" => "99999"]);
  $nullKey = LegalStateKey($GLOBALS["lastWrittenGamestate"]);
  $res = [];
  foreach ($raws as $raw) {
    LegalRestore($saved);
    $t = RunStep($raw);
    $res1 = ["ok" => !isset($t["error"]), "error" => $t["error"] ?? null, "phase" => $t["state"]["phase"] ?? null];
    // runner の「状態が変わったか」（PuzzleStateKey）は、前回の書き込みの行末の空白（"- " と "-"）の違いを変化と見てしまうので、
    // 行末の空白を除いてから比べる。
    if ($res1["ok"] && LegalStateKey($saved) === LegalStateKey($GLOBALS["lastWrittenGamestate"])) {
      $res1["ok"] = false;
      $res1["error"] = "input had no effect";
    }
    if ($res1["ok"]) $res1["same_as_null"] = LegalStateKey($GLOBALS["lastWrittenGamestate"]) === $nullKey;
    if ($res1["ok"]) $res1["alive"] = LegalStateAlive(1);
    if (!empty($GLOBALS["LEGAL_DEBUG"]) && $res1["ok"]) {
      $a = explode("\r\n", $saved); $b = explode("\r\n", $GLOBALS["lastWrittenGamestate"]);
      $res1["diff"] = [];
      for ($j = 0; $j < max(count($a), count($b)); ++$j) if (($a[$j] ?? null) !== ($b[$j] ?? null)) $res1["diff"][] = [$j, substr($a[$j] ?? "", 0, 120), substr($b[$j] ?? "", 0, 120)];
    }
    $res[] = $res1;
  }
  LegalRestore($saved);
  PuzzleBeginStep(1);
  return $res;
}

function LegalRestore($saved)
{
  global $gameName, $filename;
  file_put_contents($filename, $saved);
  WriteGamestateCache($gameName, $saved);
  $GLOBALS["lastWrittenGamestate"] = $saved;
}

// 抜き取り検査（record.py --check）用: 今の判断点で「押せそうな」生の入力をすべて（IsPlayable で絞らずに）出す。
// 一覧（LegalInputs）に無いものは Talishar に受け付けられないはず。正規化入力は一覧と同じ作り方。
function LegalCandidates()
{
  global $turn, $currentPlayer, $combatChain;
  $p = intval($currentPlayer);
  $phase = $turn[0] ?? "";
  $out = [];
  $pass = ["n" => ["t" => "pass"], "r" => ["p" => $p, "mode" => 99]];
  if (!in_array($phase, LEGAL_PRIORITY_PHASES, true)) {
    $out = LegalPrompt($p);
    $out[] = $pass;
    return $out;
  }
  if ($phase == "PDECK") {
    foreach (Stride(GetPitch($p), PitchPieces()) as $c)
      $out[] = ["n" => ["t" => "bottom", "card" => NoBlind($c)], "r" => ["p" => $p, "mode" => 6, "card" => $c]];
    $out[] = $pass;
    return $out;
  }
  foreach (GetHand($p) as $i => $c) {
    if ($phase == "ARS") { $out[] = ["n" => ["t" => "arsenal", "card" => NoBlind($c)], "r" => ["p" => $p, "mode" => 4, "card" => $c]]; continue; }
    $t = $phase == "P" ? ["t" => "pitch", "card" => NoBlind($c)] : ($phase == "B" ? ["t" => "block", "from" => "hand", "card" => NoBlind($c)]
      : ["t" => "play", "from" => "hand", "card" => NoBlind($c)]);
    $x = ["n" => $t, "r" => ["p" => $p, "mode" => 27, "card" => strval($i)]];
    if (LegalIsResolutionShortcut($c, "HAND", $i)) $x["shortcut"] = true;
    $out[] = $x;
  }
  $zones = [["arsenal", 5], ["char", 3], ["grave", 36], ["items", 10], ["allies", 24], ["auras", 22]];
  foreach ($zones as [$zn, $mode]) {
    [$z, $n] = LegalZone($p, $zn);
    for ($i = 0; $i + $n <= count($z); $i += $n) {
      $c = NoBlind($z[$i]);
      $t = match ($zn) {
        "arsenal" => $phase == "B" ? ["t" => "block", "from" => "arsenal", "card" => $c] : ["t" => "play", "from" => "arsenal", "card" => $c],
        "char" => $phase == "B" ? ["t" => "block", "from" => "char", "card" => $c] : ["t" => "ability", "zone" => "char", "card" => $c],
        "grave" => ["t" => "play", "from" => "grave", "card" => $c],
        "items" => ["t" => "item", "card" => $c],
        "allies" => ["t" => "ally", "slot" => LegalAllySlot($i), "card" => $c],
        "auras" => ["t" => "aura", "card" => $c],
      };
      $x = ["n" => $t, "r" => ["p" => $p, "mode" => $mode, "card" => strval($i)]];
      $from = ["arsenal" => "ARS", "char" => "CHAR", "grave" => "GY"][$zn] ?? "PLAY";
      if (LegalIsResolutionShortcut($z[$i], $from, $i)) $x["shortcut"] = true;
      $out[] = $x;
    }
  }
  $out[] = $pass;
  return $out;
}

function LegalStateKey($gs)
{
  return PuzzleStateKey(array_map("rtrim", explode("\r\n", $gs)));
}

// 今の状態が Talishar の自動処理（ProcessMacros）の途中で止まっているか: 入力なしで 1 回処理を回すと状態が変わるなら true。
// ProcessMacros（AI/PlayerMacros.php:3-160）は同じフェイズで 10 回までしか回らないので、層が多いと途中で止まることがある。
function LegalUnsettled()
{
  global $currentPlayer;
  $saved = $GLOBALS["lastWrittenGamestate"];
  PuzzleBeginStep(intval($currentPlayer));
  PuzzleFinishStep();
  $changed = LegalStateKey($saved) !== LegalStateKey($GLOBALS["lastWrittenGamestate"]);
  LegalRestore($saved);
  PuzzleBeginStep(1);
  return $changed;
}

// 正規化入力の比べ方: 連想配列のキーを並べ替えてから JSON にする（Python から来た順に依らない）。
function LegalCanon($a)
{
  if (!is_array($a)) return $a;
  if (array_is_list($a)) return array_map("LegalCanon", $a);
  ksort($a);
  return array_map("LegalCanon", $a);
}

// 正規化入力 → 生の入力。今の判断点で Talishar が受け付ける入力（行き止まりの除外の前）から同じものを探す。無ければ null。
function LegalToRaw($n)
{
  PuzzleBeginStep(1);
  $key = json_encode(LegalCanon($n));
  foreach (LegalAccepted() as $x) if (json_encode(LegalCanon($x["n"])) === $key) return $x["r"];
  return null;
}
