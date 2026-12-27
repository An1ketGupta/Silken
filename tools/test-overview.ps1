# The window overview with 20 windows on two pretend monitors, from the keyboard and with the pointer. Takes over mouse and keyboard for about two minutes.
# Only this test's own windows are shown and closed, never yours. Pictures go to scratch\overview-<look>.png.
# -Rounds 24 opens it 120 times at the end instead of 35, which shows whether memory levels off. About two minutes longer.
param([ValidateRange(7, 100)][int]$Rounds = 7)
. "$PSScriptRoot\desk.ps1"
. "$PSScriptRoot\frames.ps1"
$data = "$Root\scratch\test-overview"; Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $data | Out-Null
$script:fail = 0; $title = 'Window overview'; $keys = 0x11, 0x12, 0x57
function Check($n, $ok, $d = '') { if ($ok) { "PASS $n $d" } else { $script:fail++; "FAIL $n $d" } }
function Wait-For([scriptblock]$t, [int]$ms = 4000) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.ElapsedMilliseconds -lt $ms) { if (& $t) { return $true }; Start-Sleep -Milliseconds 50 }; $false }
# Both monitors describe their windows, and the one with the keyboard describes them all.
function Shown { Get-Controls | Where-Object { $_.Window -eq $title } | Sort-Object Name -Unique }
function Tile($like) { Shown | Where-Object { $_.Name -like $like -and $_.Type -eq 'ListItem' } | Select-Object -First 1 }
function Is-Open { [Desk]::IsWindowVisible([Desk]::FindWindowW('ShellLayer.Surface', $title)) }
function Focused { try { [System.Windows.Automation.AutomationElement]::FocusedElement.Current.Name } catch { '' } }
$script:at = @(960, 540)
function Go($x, $y) { [Desk]::Glide($at[0], $at[1], $x, $y, 10); $script:at = @($x, $y); Start-Sleep -Milliseconds 120 }
# It takes a moment to fade out, and the shortcut would be missed if we took that for being open.
function Open-It { if (-not (Wait-For { -not (Is-Open) })) { throw 'the overview was still open. Only this test ends' }; [Desk]::Keys($keys); if (-not (Wait-For { Tile 'Ov*' })) { throw 'the overview did not open. Only this test ends' }; Start-Sleep -Milliseconds 250 }
function Open-Windows($a) { Start-Process "$PSHOME\powershell.exe" "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$PSScriptRoot\window.ps1`" $a" -PassThru }
function Start-With($more) { $script:Shell = Start-Process $Exe "--no-setup --timing --only `"Ov `" $more --data `"$data`"" -PassThru; [void][Desk]::WaitVisible('Dock picture', 5000); Start-Sleep -Milliseconds 300; [void][Desk]::Calm(8000) }
$bar, $work = [Desk]::Taskbar(), [Desk]::Work()
$mine = @(Open-Windows "-Titles `"$((1..20 | ForEach-Object { 'Ov {0:00}' -f $_ }) -join ',')`" -Minimized 2 -Seconds 260")
try {
  if (-not (Wait-For { [Desk]::Front() -like 'Ov *' } 15000)) { throw 'the test windows did not open' }
  Start-Sleep -Milliseconds 800; $front = [Desk]::Front()

  # Two monitors
  Start-With '--split'
  try {
    $ms = [Desk]::Opens($title, $keys); Check 'opens at once with 20 windows on two monitors' ($ms -ge 0 -and $ms -lt 100) "$ms ms"
    Check 'shows every window' (Wait-For { @(Shown | Where-Object Type -eq 'ListItem').Count -eq 20 }) "$(@(Shown | Where-Object Type -eq 'ListItem').Count)"
    $x = @(Shown | Where-Object Type -eq 'ListItem'); Check 'on both monitors' (@($x | Where-Object X -lt 960).Count -gt 2 -and @($x | Where-Object X -gt 960).Count -gt 2) "$(@($x | Where-Object X -lt 960).Count) and $(@($x | Where-Object X -gt 960).Count)"
    Check 'says which are minimised' (@($x | Where-Object Name -like '*minimised').Count -eq 2)
    Check 'starts on the window in front' (Wait-For { (Focused) -like "$front*" }) "$(Focused)"
    Start-Sleep -Milliseconds 300; [Desk]::Shot(0, 0, 1920, 1080, "$Root\scratch\overview-split.png")
    $was = Focused; [Desk]::Keys(0x27); Check 'an arrow key moves on' (Wait-For { (Focused) -ne $was }) "$(Focused)"
    $to = (Focused) -replace ',.*'; [Desk]::Keys(0x0D); Check 'Enter switches to it' (Wait-For { [Desk]::Front() -eq $to -and -not (Is-Open) }) "$([Desk]::Front())"
    # The other monitor's window never has the keyboard, but takes clicks.
    Open-It; $far = Shown | Where-Object { $_.Type -eq 'ListItem' -and $_.Name -notlike '*minimised' -and ($_.X -gt 960) -ne ((Tile "$to*").X -gt 960) } | Select-Object -First 1
    Go $far.X $far.Y; [Desk]::Click($false); $to = $far.Name -replace ',.*'; Check 'a click on the other monitor switches' (Wait-For { [Desk]::Front() -eq $to -and -not (Is-Open) }) "$([Desk]::Front())"
    # Only the opening and closing themselves, compared with the same desktop at rest.
    Start-Sleep -Milliseconds 500; [Frames]::Start(); Start-Sleep 4; $rest = [Frames]::Stop()
    [Frames]::Start(); foreach ($k in 1..10) { [Desk]::Keys($keys); Start-Sleep -Milliseconds 350; [Desk]::Keys($keys); Start-Sleep -Milliseconds 350 }; $moving = [Frames]::Stop()
    "at rest: $rest"; "opening: $moving"
    Check 'opens and closes smoothly' ([double][regex]::Match($moving, '\(([\d.,]+)%').Groups[1].Value -lt 5) 'fewer than 5% of frames late'
  } finally { Stop-Shell }

  # One monitor, in each look
  foreach ($look in 'light', 'contrast', 'dark') {
    [IO.File]::WriteAllText("$data\settings.toml", "mode = `"$(if ($look -eq 'light') { 'light' } else { 'dark' })`"`n")
    Start-With $(if ($look -eq 'contrast') { '--look contrast,still' })
    if ($look -ne 'dark') { Open-It; [Desk]::Shot(0, 0, 1920, 1080, "$Root\scratch\overview-$look.png"); [Desk]::Keys(0x1B); Check "$look`: Esc closes it" (Wait-For { -not (Is-Open) }); Stop-Shell }
  }
  $front = [Desk]::Front(); Open-It
  Check 'a resting pointer leaves the keyboard alone' ((Focused) -like "$front*") "in front was '$front', the keyboard is on '$(Focused)'"
  [Desk]::Keys(0x1B); Check 'Esc goes back to the same window' (Wait-For { [Desk]::Front() -eq $front -and -not (Is-Open) }) "$([Desk]::Front())"
  Open-It; $gone = (Focused) -replace ',.*'; [Desk]::Keys(0x2E)
  Check 'Delete closes a window' (Wait-For { -not (Tile "$gone*") }) $gone
  Check 'and moves on to the next' ((Is-Open) -and (Wait-For { (Focused) -like 'Ov*' -and (Focused) -notlike "$gone*" })) "$(Focused)"
  $t = Tile 'Ov 05*'; Go $t.X $t.Y; [Desk]::Shot(0, 0, 1920, 1080, "$Root\scratch\overview-dark.png")
  $c = Shown | Where-Object { $_.Name -like 'Close Ov 05*' } | Select-Object -First 1; Go $c.X $c.Y; [Desk]::Click($false)
  Check 'the close button closes a window' (Wait-For { -not (Tile 'Ov 05*') })
  $t = Tile '*minimised'; $to = $t.Name -replace ',.*'; Go $t.X $t.Y; [Desk]::Click($false)
  Check 'choosing a minimised window restores it' (Wait-For { [Desk]::Front() -eq $to -and -not (Is-Open) -and -not [Desk]::IsIconic([Desk]::GetForegroundWindow()) }) "$([Desk]::Front())"
  Open-It; Go 6 540; [Desk]::Click($false); Check 'a click beside the windows goes back' (Wait-For { -not (Is-Open) -and [Desk]::Front() -eq $to }) "$([Desk]::Front())"

  # Typing narrows the windows down.
  Open-It; $a, $b, $c = Shown | Where-Object { $_.Type -eq 'ListItem' -and $_.Name -notlike '*minimised' } | Select-Object -First 3 | ForEach-Object { $_.Name -replace ',.*' }
  foreach ($d in $a.Substring(3).ToCharArray()) { [Desk]::Keys([byte][char]$d) }; Check 'typing finds windows' (Wait-For { @(Shown | Where-Object Type -eq 'ListItem').Count -eq 1 -and (Tile "$a*") }) "$(@(Shown | Where-Object Type -eq 'ListItem').Count) left"
  [Desk]::Shot(0, 0, 1920, 1080, "$Root\scratch\overview-find.png")
  [Desk]::Keys(0x1B); Check 'the first Esc brings all back' (Wait-For { @(Shown | Where-Object Type -eq 'ListItem').Count -gt 5 })
  [Desk]::Keys(0x1B); Check 'the second one closes it' (Wait-For { -not (Is-Open) })

  # Holding Alt. The windows used last are known, so it must go to exactly these.
  foreach ($n in $a, $b, $c) { Open-It; $t = Tile "$n*"; Go $t.X $t.Y; [Desk]::Click($false); [void](Wait-For { [Desk]::Front() -eq $n -and -not (Is-Open) }) }
  Start-Sleep -Milliseconds 400
  try {
    [Desk]::Alt($true); [Desk]::WithAlt(0xC0); [Desk]::Alt($false)
    Check 'a quick press goes to the window before' (Wait-For { [Desk]::Front() -eq $b }) "$([Desk]::Front())"; [void](Wait-For { -not (Is-Open) })
    Start-Sleep -Milliseconds 400; [Desk]::Alt($true); [Desk]::WithAlt(0xC0)
    Check 'holding Alt shows the windows' (Wait-For { (Is-Open) -and (Focused) -like "$c*" }) "$(Focused)"
    Start-Sleep -Milliseconds 400; [Desk]::Shot(0, 0, 1920, 1080, "$Root\scratch\overview-held.png"); Check 'and they stay' (Is-Open)
    [Desk]::WithAlt(0xC0); Check 'another press goes on' (Wait-For { (Focused) -like "$a*" }) "$(Focused)"
    [Desk]::Alt($false); Check 'letting go switches' (Wait-For { [Desk]::Front() -eq $a -and -not (Is-Open) }) "$([Desk]::Front())"
  } finally { [Desk]::Alt($false) }

  # A window with a question must not leave it hidden behind the overview.
  $mine += Open-Windows '-Titles "Ov ask" -Ask -Seconds 60'
  Check 'the window with a question opens' (Wait-For { [Desk]::Front() -eq 'Ov ask' } 15000) "$([Desk]::Front())"
  Start-Sleep -Milliseconds 300; Open-It
  if ((Focused) -like 'Ov ask*') { [Desk]::Keys(0x2E); Check 'a question comes to the front' (Wait-For { -not (Is-Open) -and [Desk]::Front() -eq 'Ov question' }) "$([Desk]::Front())" } else { Check 'starts on the window with the question' $false "$(Focused)" }
  $mine[-1] | Stop-Process; [void](Wait-For { [Desk]::Front() -ne 'Ov question' })

  # Memory after opening it again and again. The first 15 fill caches, so growth counts from there, over 20 more. In a run of 120 it then stayed level.
  $m = foreach ($round in 1..$Rounds) { foreach ($k in 1..5) { Open-It; [Desk]::Keys(0x1B); [void](Wait-For { -not (Is-Open) }); Start-Sleep -Milliseconds 150 }; (Get-Usage).PrivateMB }
  Check 'opening it again and again leaves nothing behind' ($m[6] - $m[2] -lt 2) "$($m -join ' ') MB"
  "     memory after 5, 10, 15 ... openings: $($m -join ' ') MB"
  Get-Content "$data\logs\shell.log" | Select-String 'overview toggled' | ForEach-Object { [double]([regex]::Match($_, '([\d.]+) ms$').Groups[1].Value) } | Measure-Object -Maximum | ForEach-Object { "opening or closing took at most $($_.Maximum) ms of our time, $($_.Count) times" }
  Check 'no errors were logged' (-not (Select-String -Path "$data\logs\shell.log" -Pattern 'crash|overview:|stopped')) "$(Select-String -Path "$data\logs\shell.log" -Pattern 'crash|overview:|stopped' | Select-Object -First 2)"
} finally {
  if ($Shell -and -not $Shell.HasExited) { Stop-Shell }
  $mine | Where-Object { -not $_.HasExited } | Stop-Process
}
[void][Desk]::Calm(8000)
Check 'the desktop is as before' ([Desk]::Taskbar() -eq $bar -and [Desk]::Work() -eq $work) "$([Desk]::Taskbar()) $([Desk]::Work())"
"$fail failed"
