# Drives the real notch: under the pointer, with a click and from the keyboard. Takes over the mouse.
# Plays a silent track. Changes no other setting of Windows. Saves one small picture in the Screenshots folder and deletes it again.
# Keeps the PC awake for a moment, and writes a task and a note into the test's own folder. Copies three short texts and puts the text back that was on the clipboard, with its formatting. With anything but text there, it skips that part.
# Its focus timer ends after a minute, with a sound.
# Connects a made-up Claude Code: its settings are in the test's own folder, and nothing it asks for is ever run.
. "$PSScriptRoot\desk.ps1"
$data = "$Root\scratch\test-notch"; Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $data | Out-Null
$script:fail = 0
function Check($n, $ok, $d = '') { if ($ok) { "PASS $n" } else { $script:fail++; "FAIL $n $d" } }
# Reading a window that is just closing can fail, so try again.
function Wait-For([scriptblock]$t, [int]$ms = 4000) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.ElapsedMilliseconds -lt $ms) { try { if (& $t) { return $true } } catch { }; Start-Sleep -Milliseconds 60 }; $false }
function Find($like, $win = 'Notch') { Get-Controls | Where-Object { $_.Name -like $like -and $_.Window -eq $win } | Select-Object -First 1 }
function Notch { (Get-Controls | Where-Object Window -eq 'Notch').Name -join ' / ' }
# Only an open one has buttons for its pages.
function Is-Open { [bool](Find 'Clipboard') }
function Page($like) { Click $like; Start-Sleep -Milliseconds 250 }
# Hidden, it has nothing but the edge that opens it.
function Is-Away { [bool](Find 'Notch') }
$script:at = @(960, 500)
function Go($x, $y) { [Desk]::Glide($at[0], $at[1], $x, $y, 12); $script:at = @($x, $y); Start-Sleep -Milliseconds 150 }
function Click($like) { $c = Find $like; if ($c) { Go $c.X $c.Y; [Desk]::Click($false); Start-Sleep -Milliseconds 150 } else { "NOTE: no '$like' to click" } }
function Shot($name) { Start-Sleep -Milliseconds 500; [Desk]::Shot($mid - 500, 0, 1000, 640, "$Root\scratch\notch-$name.png") }
$mid = [int]([Desk]::GetSystemMetrics(0) / 2); $low = @($mid, 760); <# Well below the open notch, at any scaling. #> $mine = @(); $kept = $null
$env:CLAUDE_CONFIG_DIR = "$data\claude"; New-Item -ItemType Directory $env:CLAUDE_CONFIG_DIR | Out-Null
$env:CODEX_HOME = "$data\codex"; New-Item -ItemType Directory $env:CODEX_HOME | Out-Null
$theirs = "$env:CLAUDE_CONFIG_DIR\settings.json"; [IO.File]::WriteAllText($theirs, '{ "model": "opus" }')
# What an agent does when it asks for something. Its answer goes to a file.
function Ask($n, $folder, $command, $who = '--agent-hook') {
  $say = @{ session_id = $folder; cwd = "C:\work\$folder"; hook_event_name = 'PermissionRequest'; tool_name = 'Bash'; tool_input = @{ command = $command } } | ConvertTo-Json -Compress
  [IO.File]::WriteAllText("$data\ask$n.txt", $say)
  $script:mine += Start-Process $Exe $who -RedirectStandardInput "$data\ask$n.txt" -RedirectStandardOutput "$data\answer$n.txt" -PassThru
}
function Answer($n) { Get-Content "$data\answer$n.txt" -Raw -ErrorAction SilentlyContinue }
Start-Shell $data
try {
  Go @low
  Check 'with nothing to show it is hidden' (Wait-For { Is-Away }) (Notch)
  Shot 'away'
  Go $mid 0; Start-Sleep -Milliseconds 900; Check 'under the pointer it comes out with a name, and stays closed' ((Find 'Notch, *') -and -not (Is-Open)) (Notch)
  Shot 'named'
  [Desk]::Click($false); Check 'a click opens it' (Wait-For { Is-Open } 1500) (Notch)
  Shot 'open'
  Check 'and it begins with Home' ([bool](Find 'Keep awake')) (Notch)
  Click 'Keep awake'; Start-Sleep -Milliseconds 300; Shot 'awake'; Click 'Keep awake'
  # The buttons for the pages float below. The pointer can go down to them, but beside them it is on the desktop.
  $c = Find 'Tasks'; Go $c.X $c.Y; Start-Sleep -Milliseconds 700; Check 'the buttons below keep it open' (Is-Open) (Notch)
  [Desk]::Click($false); Check 'and lead to the pages' (Wait-For { Find 'Add a task*' }) (Notch)
  Click 'Add a task*'; foreach ($k in 0x54, 0x45, 0x41, 0x20, 0x35, 0x4D) { [Desk]::Keys($k) }; [Desk]::Keys(0x0D)
  Check 'a task is added, with its length' (Wait-For { Find 'tea, 5 min*' }) (Notch); Shot 'tasks'
  Page 'Notes'; Click 'New note'; foreach ($k in 0x48, 0x49) { [Desk]::Keys($k) }; Check 'a note can be written' (Wait-For { Find 'hi*' }) (Notch); Shot 'notes'
  Start-Sleep -Milliseconds 900; Check 'both are saved' (((Get-Content "$data\tasks.toml" -Raw) -like '*tea*') -and ((Get-Content "$data\notes.toml" -Raw) -like '*hi*'))
  [Desk]::Keys(0x1B); [void](Wait-For { -not (Is-Open) } 1500); Go @low
  Go $mid 0; [Desk]::Click($false); [void](Wait-For { Is-Open } 1500); Page 'Home'
  Go @low; Check 'closes after the pointer has left' (Wait-For { Is-Away } 1500) (Notch)
  $p = Start-Process "$PSHOME\powershell.exe" "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$PSScriptRoot\media.ps1`" -Seconds 55" -PassThru; $mine += $p
  Check 'shows what is playing' (Wait-For { Find 'Playing Silent Test*' } 16000) (Notch)
  Check 'and the bar leaves it out' (-not (Find '*Silent Test*' 'Top bar'))
  Shot 'playing'
  # Passing over it takes less time than opening does.
  [Desk]::Glide($mid - 300, 4, $mid + 300, 4, 6); $script:at = @(($mid + 300), 4); Start-Sleep -Milliseconds 400
  Check 'passing over it opens nothing' (-not (Is-Open)); Go @low
  # Taken at once, before it opens under the pointer.
  [Desk]::Glide($at[0], $at[1], $mid, 12, 12); [Desk]::Button($true); try { [Desk]::Glide($mid, 12, $mid - 200, 12, 12) } finally { [Desk]::Button($false) }; $script:at = @(($mid - 200), 12)
  Start-Sleep -Milliseconds 500; Check 'it can be dragged along the edge, and stays closed' (($c = Find 'Playing Silent Test*') -and [Math]::Abs($c.X - $mid + 200) -le 3) "$($c.X) instead of $($mid - 200)"; Shot 'moved'
  Check 'and its place is kept' (Wait-For { (Get-Content "$data\settings.toml" -Raw) -match '(?m)^at = 0\.[34]' } 1500)
  [Desk]::Click($true); $c = $null; [void](Wait-For { $script:c = Find 'In the middle' 'Place of the notch'; $script:c } 1500); if ($script:c) { Go $script:c.X $script:c.Y; [Desk]::Click($false) }
  Go @low; Check 'its menu puts it back' (Wait-For { ($c = Find 'Playing Silent Test*') -and [Math]::Abs($c.X - $mid) -le 3 } 2000) (Notch)
  Go $mid 12; Check 'opens under the pointer' (Wait-For { Is-Open } 1500) (Notch); Page 'Music'; Shot 'music'
  Check 'the cover leads to what plays' ([bool](Find 'Go to Silent Test*')) (Notch)
  Click 'Hide the notch'; Check 'the cross hides it' (Wait-For { Is-Away } 1500) (Notch)
  Go @low; Start-Sleep -Milliseconds 700; Shot 'hidden'; Check 'and it stays away while the track plays' (Is-Away) (Notch)
  Go $mid 0; Check 'the top edge brings it back' (Wait-For { Is-Open } 2500) (Notch)
  Go @low; Check 'and then it stays' (Wait-For { Find 'Playing Silent Test*' } 1500) (Notch); Go $mid 12; [void](Wait-For { Is-Open } 1500)
  $c = Find 'Pause'; if ($c) { Go $c.X $c.Y; [Desk]::Click($false) }; Check 'a click pauses the track' (Wait-For { Find 'Play' }) (Notch)
  Go @low; Check 'closes again' (Wait-For { -not (Is-Open) } 1500)
  Check 'and goes away after a while' (Wait-For { Is-Away } 12000) (Notch)

  # The focus timer runs beside the other checks, and ends after them.
  Go $mid 0; [Desk]::Click($false); [void](Wait-For { Is-Open } 1500); Click 'Timer'; Check 'has a page for the timer' (Wait-For { Find '25:00 left' }) (Notch)
  Click 'Start stopwatch'; Check 'the stopwatch counts' (Wait-For { Find '0:01' } 2500) (Notch)
  Click 'Pause stopwatch'; Click 'Reset stopwatch'; Check 'and goes back to nothing' (Wait-For { Find '0:00' }) (Notch)
  $c = Find 'Length'; Go $c.X $c.Y; [Desk]::Button($true); try { Go ($c.X + 700) $c.Y } finally { [Desk]::Button($false) }
  Check 'dragging the ruler makes it shorter' (Wait-For { Find '1:00 left' }) (Notch); Go $c.X $c.Y
  Click 'Start focus timer'; $ends = [Diagnostics.Stopwatch]::StartNew(); Check 'the focus timer counts' (Wait-For { Find '0:5* left' } 2500) (Notch)
  Shot 'timer'; Go @low; Check 'the closed notch shows the time' (Wait-For { Find '*less than a minute left' } 2000) (Notch); Shot 'counting'

  # Files.
  $shots = (New-Object -ComObject Shell.Application).NameSpace('shell:Screenshots').Self.Path
  $made = Join-Path $shots "Shell test $PID.png"; $b = New-Object Drawing.Bitmap 160, 90; $gr = [Drawing.Graphics]::FromImage($b); $gr.Clear([Drawing.Color]::Teal); $gr.Dispose(); $b.Save($made); $b.Dispose()
  Check 'says that there is a new screenshot' (Wait-For { Find 'New screenshot' } 3000) (Notch)
  Shot 'shot'
  Go $mid 4; Check 'opens with the screenshot among the files' (Wait-For { Find "Shell test $PID.png" } 2000) (Notch)
  Shot 'files'
  $drop = Start-Process "$PSHOME\powershell.exe" "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$PSScriptRoot\drops.ps1`" -Out `"$data\dropped.txt`" -Top 620 -Drag `"$PSCommandPath`"" -PassThru; $mine += $drop
  [void](Wait-For { [Desk]::FindWindowW([NullString]::Value, 'Drop here') -ne [IntPtr]::Zero } 8000); Start-Sleep -Milliseconds 600
  $c = Find "Shell test $PID.png"; Go $c.X $c.Y; [Desk]::Button($true)
  try { Go ($c.X + 20) ($c.Y + 20); Go $mid 660; Go $mid 700; Start-Sleep -Milliseconds 300 } finally { [Desk]::Button($false) }
  Check 'a file can be dragged out' (Wait-For { (Get-Content "$data\dropped.txt" -ErrorAction SilentlyContinue) -like "*$made*Copy*" -or (Get-Content "$data\dropped.txt" -ErrorAction SilentlyContinue) -like "*$made*Link*" }) (Get-Content "$data\dropped.txt" -ErrorAction SilentlyContinue)
  Check 'and stays where it was' (Test-Path $made)
  Check 'the notch got out of the way' (Wait-For { -not (Is-Open) -and -not (Find 'Clear') } 2000) (Notch)
  # The lower half of the window hands out a file.
  Go $mid 820; [Desk]::Button($true)
  try { Go ($mid + 20) 800; Go $mid 10; Start-Sleep -Milliseconds 400; Shot 'over'; Go $mid 60; Start-Sleep -Milliseconds 200 } finally { [Desk]::Button($false) }
  Check 'a file can be dropped on it' (Wait-For { Find (Split-Path $PSCommandPath -Leaf) }) (Notch)
  Shot 'dropped'
  Remove-Item $made; Go @low; [void](Wait-For { -not (Find 'Clear') } 2000)
  # The timer runs, so it opens on that page.
  Go $mid 4; [void](Wait-For { Is-Open } 1500); Check 'opens on the page for what it shows' ([bool](Find 'Pause focus timer')) (Notch); Click 'Files'
  Check 'a deleted file goes away' (Wait-For { (Find 'Clear') -and -not (Find "Shell test $PID.png") }) (Notch)
  if ($c = Find 'Clear') { Go $c.X $c.Y; [Desk]::Click($false) }; Check 'Clear empties it' (Wait-For { Find 'Drop files here*' }) (Notch)
  if ($c = Find 'Music') { Go $c.X $c.Y; [Desk]::Click($false) }
  Go @low; Stop-Process -Id $drop.Id; Start-Sleep -Milliseconds 400

  Add-Type -AssemblyName System.Windows.Forms; $clip = [Windows.Forms.Clipboard]
  $kinds = @(); try { $kinds = @($clip::GetDataObject().GetFormats()) } catch { $kinds = @('unknown') }
  Go $mid 4; Click 'Clipboard'; Check 'the clipboard is off at first' (Wait-For { Find 'Keep what you copy' }) (Notch)
  if ($kinds | Where-Object { $_ -notin 'Text', 'UnicodeText', 'OEMText', 'Locale', 'System.String', 'HTML Format', 'Rich Text Format' -and $_ -notlike 'Chromium internal*' }) { 'SKIPPED copied texts: there is more than text on the clipboard' } else {
    $kept = @{}; foreach ($k in 'UnicodeText', 'Html', 'Rtf') { if ($clip::ContainsText($k)) { $kept[$k] = $clip::GetText($k) } }
    Shot 'copies-off'; Click 'Turn on'; Check 'a click turns them on' (Wait-For { Find 'Copy something*' }) (Notch)
    $clip::SetText('Shell test one'); Start-Sleep -Milliseconds 400; $clip::SetText('Shell test two')
    Check 'what is copied shows up' (Wait-For { (Find 'Shell test one,*') -and (Find 'Shell test two,*') }) (Notch)
    Shot 'copies'; Click 'Find something copied'
    $has = Wait-For { [Desk]::GetForegroundWindow() -eq [Desk]::FindWindowW('ShellLayer.Surface', 'Notch') } 1500
    Check 'a click into the field gets the keyboard' $has "it is with $((Get-Process | Where-Object MainWindowHandle -eq ([Desk]::GetForegroundWindow())).ProcessName)"
    foreach ($k in 0x4F, 0x4E, 0x45) { [Desk]::Keys($k) }
    Check 'typing finds one' (Wait-For { (Find 'Shell test one,*') -and -not (Find 'Shell test two,*') }) (Notch)
    Shot 'copies-find'; [Desk]::Keys(0x0D); Check 'Enter copies it again' (Wait-For { $clip::GetText() -eq 'Shell test one' }) (Notch)
    Check 'and the notch says so' (Wait-For { Find 'Copied' } 1500) (Notch)
    Go @low; [void](Wait-For { -not (Is-Open) } 1500); Start-Sleep -Milliseconds 1700
    $clip::SetText('Shell test one'); Check 'it says so for what is copied elsewhere, too' (Wait-For { Find 'Copied' } 1500) (Notch); Shot 'copied'; Start-Sleep -Milliseconds 1700
    # It opens on the running timer.
    Go $mid 4; [void](Wait-For { Is-Open } 1500); Click 'Clipboard'; [void](Wait-For { Find 'Shell test one,*' }); Click 'Pin'; Click 'Clear'
    Check 'Clear leaves the pinned one' (Wait-For { (Find 'Shell test one,*') -and -not (Find 'Shell test two,*') }) (Notch)
  }
  Click 'Music'; Go @low; [void](Wait-For { -not (Is-Open) } 1500)

  # Claude Code and Codex.
  Go $mid 4; Click 'Agents'; Check 'has a page for both agents' (Wait-For { (Find 'Connect Claude Code') -and (Find 'Connect Codex') }) (Notch); Shot 'connect'
  Click 'Connect Claude Code'; Check 'connects Claude Code' (Wait-For { Find 'Nothing is running*' }) (Notch)
  $s = Get-Content $theirs -Raw | ConvertFrom-Json
  Check 'and keeps what was in its settings' ($s.model -eq 'opus' -and $s.hooks.PermissionRequest[0].hooks[0].command -eq (Get-Item $Exe).FullName) (Get-Content $theirs -Raw)
  Click 'Connect Codex'; Check 'connects Codex and says what is left to do' (Wait-For { Find '*type /hooks in Codex*' }) (Notch); Shot 'codex'
  $c = "$env:CODEX_HOME\hooks.json"; Check 'its hooks are there' ((Test-Path $c) -and (Get-Content $c -Raw) -like '*--agent-hook codex | Write-Output*')
  Go @low; [void](Wait-For { -not (Is-Open)  } 1500)
  Ask 1 'garden' 'git status'; Check 'the closed notch says that it waits' (Wait-For { Find '*Claude Code waits for you*' }) (Notch); Shot 'waits'
  Ask 2 'website' 'git push'; Start-Sleep -Milliseconds 500
  Go $mid 4; Check 'opens with what it asks for' (Wait-For { (Find 'git status') -and (Find 'Allow') } 2500) (Notch); Start-Sleep -Milliseconds 900; Shot 'asks'
  if ($c = Find 'Allow') { Go $c.X $c.Y; [Desk]::Click($false); [Desk]::Click($false) }
  Check 'Allow reaches the one who asked' (Wait-For { (Answer 1) -like '*"behavior":"allow"*' }) (Answer 1)
  Check 'a second click allows nothing else' ((Wait-For { Find 'git push' }) -and -not (Answer 2)) (Answer 2)
  Start-Sleep -Milliseconds 800; Click 'Deny'; Check 'Deny does too' (Wait-For { (Answer 2) -like '*"behavior":"deny"*' }) (Answer 2)
  Check 'and the notch closes after the last one' (Wait-For { -not (Is-Open) } 2000) (Notch); Go @low
  Ask 3 'garden' ('echo one; ' * 190); [void](Wait-For { Find '*Claude Code waits for you*' }); Go $mid 4
  Check 'what is too long can only be denied' ((Wait-For { Find 'Deny' }) -and -not (Find 'Allow')) (Notch); Start-Sleep -Milliseconds 900; Shot 'long'
  Stop-Process -Id $mine[-1].Id; Check 'a request goes away with the one who asked' (Wait-For { -not (Find 'Deny') }) (Notch)
  Go @low; [void](Wait-For { -not (Is-Open) } 1500)
  Ask 4 'garden' 'npm test' '--agent-hook codex'; Check 'says when Codex waits' (Wait-For { Find '*Codex waits for you*' }) (Notch)
  Go $mid 4; [void](Wait-For { Find 'Deny' } 2500); Start-Sleep -Milliseconds 900; Click 'Deny'; Check 'Codex gets its answer' (Wait-For { (Answer 4) -like '*"behavior":"deny"*' }) (Answer 4)
  Go $mid 4; [void](Wait-For { Is-Open } 1500); Click 'Agents'; Check 'lists the sessions of both' (Wait-For { (Find 'Claude Code in *') -and (Find 'Codex in *') }) (Notch); Shot 'agents'
  Click 'Music'; Go @low; [void](Wait-For { -not (Is-Open) } 1500)

  $front = [Desk]::GetForegroundWindow()
  [Desk]::Keys(0x11, 0x12, 0x4E); Check 'opens from the keyboard (Ctrl+Alt+N)' (Wait-For { Is-Open } 1500)
  Shot 'keyboard'; Start-Sleep -Milliseconds 700; Check 'and stays without the pointer' (Is-Open)
  [Desk]::Keys(0x1B); Check 'Esc closes it' (Wait-For { -not (Is-Open) } 1500)
  Check 'the keyboard goes back to the app before' (Wait-For { [Desk]::GetForegroundWindow() -eq $front })

  [Desk]::Keys(0x11, 0x12, 0x57); [void](Wait-For { [Desk]::WaitVisible('Window overview', 100) -ge 0 }); Start-Sleep -Milliseconds 500
  Go $mid 4; Start-Sleep -Milliseconds 500; Check 'the overview lies in front of it' (-not (Is-Open)); Shot 'overview'
  [Desk]::Keys(0x1B); Start-Sleep -Milliseconds 500; Go @low

  Check 'says when the time is up' (Wait-For { Find "Time's up after 1 minute" } ([Math]::Max(1000, 64000 - $ends.ElapsedMilliseconds))) (Notch)
  Shot 'time'; Start-Sleep -Milliseconds 300

  $f = Start-Process "$PSHOME\powershell.exe" "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$PSScriptRoot\window.ps1`" -Titles Full -Fullscreen -Seconds 15" -PassThru; $mine += $f
  Check 'hides for a fullscreen app' (Wait-For { [Desk]::Front() -eq 'Full' -and -not (Find '*') } 6000) (Notch)
  Stop-Process -Id $f.Id; Check 'comes back afterwards' (Wait-For { Find '*' })
} finally {
  Stop-Shell; $env:CLAUDE_CONFIG_DIR = $null; $env:CODEX_HOME = $null
  if ($kept) { try { if ($kept.Count) { $d = New-Object Windows.Forms.DataObject; foreach ($k in $kept.Keys) { $d.SetText($kept[$k], $k) }; [Windows.Forms.Clipboard]::SetDataObject($d, $true, 10, 100) } else { [Windows.Forms.Clipboard]::Clear() } } catch { 'NOTE: the text on the clipboard could not be put back' } }
  if ($made) { Remove-Item $made -ErrorAction SilentlyContinue }
  foreach ($p in $mine) { if ($p -and -not $p.HasExited) { Stop-Process -Id $p.Id -ErrorAction SilentlyContinue } }
  Remove-Item "$env:TEMP\shell-test-silence.wav" -ErrorAction SilentlyContinue
}
Check 'nothing was logged' (-not (Test-Path "$data\logs\shell.log")) (Get-Content "$data\logs\shell.log" -ErrorAction SilentlyContinue)
"$fail failed"
