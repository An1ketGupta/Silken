# Drives the real notch: under the pointer, with a click and from the keyboard. Takes over the mouse, and mutes then unmutes the sound once.
# Plays a silent track. Changes no other setting of Windows. Saves one small picture in the Screenshots folder and deletes it again.
. "$PSScriptRoot\desk.ps1"
$data = "$Root\scratch\test-notch"; Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $data | Out-Null
$script:fail = 0
function Check($n, $ok, $d = '') { if ($ok) { "PASS $n" } else { $script:fail++; "FAIL $n $d" } }
# Reading a window that is just closing can fail, so try again.
function Wait-For([scriptblock]$t, [int]$ms = 4000) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.ElapsedMilliseconds -lt $ms) { try { if (& $t) { return $true } } catch { }; Start-Sleep -Milliseconds 60 }; $false }
function Find($like, $win = 'Notch') { Get-Controls | Where-Object { $_.Name -like $like -and $_.Window -eq $win } | Select-Object -First 1 }
function Notch { (Get-Controls | Where-Object Window -eq 'Notch').Name -join ' / ' }
function Is-Open { [bool](Find 'Settings') }
$script:at = @(960, 500)
function Go($x, $y) { [Desk]::Glide($at[0], $at[1], $x, $y, 12); $script:at = @($x, $y); Start-Sleep -Milliseconds 150 }
function Shot($name) { Start-Sleep -Milliseconds 500; [Desk]::Shot(560, 0, 800, 260, "$Root\scratch\notch-$name.png") }
$mid = [int]([Desk]::GetSystemMetrics(0) / 2); $low = @($mid, 600); $mine = @()
Start-Shell $data
try {
  Go @low
  Check 'the closed notch is there' (Wait-For { (Find '*') -and -not (Is-Open) }) (Notch)
  Shot 'closed'
  Go $mid 4; Check 'opens under the pointer' (Wait-For { Is-Open } 1500) (Notch)
  Shot 'open'
  Go @low; Check 'closes after the pointer has left' (Wait-For { -not (Is-Open) } 1500) (Notch)
  # Passing over it takes less time than opening does.
  [Desk]::Glide($mid - 300, 4, $mid + 300, 4, 6); $script:at = @(($mid + 300), 4); Start-Sleep -Milliseconds 400
  Check 'passing over it opens nothing' (-not (Is-Open)); Go @low

  $p = Start-Process "$PSHOME\powershell.exe" "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$PSScriptRoot\media.ps1`" -Seconds 40" -PassThru; $mine += $p
  Check 'shows what is playing' (Wait-For { Find 'Playing Silent Test*' } 16000) (Notch)
  Check 'and the bar leaves it out' (-not (Find '*Silent Test*' 'Top bar'))
  Shot 'playing'
  Go $mid 4; [void](Wait-For { Is-Open } 1500); Shot 'music'
  $c = Find 'Pause'; if ($c) { Go $c.X $c.Y; [Desk]::Click($false) }; Check 'a click pauses the track' (Wait-For { Find 'Play' }) (Notch)
  $was = (Find 'Volume*' 'Top bar').Name; $c = Find 'Mute*'
  if ($c) { Go $c.X $c.Y; [Desk]::Click($false); Check 'mute reaches Windows' (Wait-For { (Find 'Volume*' 'Top bar').Name -ne $was }); [Desk]::Click($false); Check 'and the sound is back' (Wait-For { (Find 'Volume*' 'Top bar').Name -eq $was }) "it was '$was'" } else { 'SKIPPED mute: this PC has no sound device' }
  Go @low; Check 'closes again' (Wait-For { -not (Is-Open) } 1500)

  # Files. The clipboard isn't touched, as it belongs to the user.
  $shots = (New-Object -ComObject Shell.Application).NameSpace('shell:Screenshots').Self.Path
  $made = Join-Path $shots "Shell test $PID.png"; $b = New-Object Drawing.Bitmap 160, 90; $gr = [Drawing.Graphics]::FromImage($b); $gr.Clear([Drawing.Color]::Teal); $gr.Dispose(); $b.Save($made); $b.Dispose()
  Check 'says that there is a new screenshot' (Wait-For { Find 'New screenshot' } 3000) (Notch)
  Shot 'shot'
  Go $mid 4; Check 'opens with the screenshot among the files' (Wait-For { Find "Shell test $PID.png" } 2000) (Notch)
  Shot 'files'
  $drop = Start-Process "$PSHOME\powershell.exe" "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$PSScriptRoot\drops.ps1`" -Out `"$data\dropped.txt`" -Drag `"$PSCommandPath`"" -PassThru; $mine += $drop
  [void](Wait-For { [Desk]::FindWindowW([NullString]::Value, 'Drop here') -ne [IntPtr]::Zero } 8000); Start-Sleep -Milliseconds 600
  $c = Find "Shell test $PID.png"; Go $c.X $c.Y; [Desk]::Button($true)
  try { Go ($c.X + 20) ($c.Y + 20); Go $mid 520; Go $mid 560; Start-Sleep -Milliseconds 300 } finally { [Desk]::Button($false) }
  Check 'a file can be dragged out' (Wait-For { (Get-Content "$data\dropped.txt" -ErrorAction SilentlyContinue) -like "*$made*Copy*" -or (Get-Content "$data\dropped.txt" -ErrorAction SilentlyContinue) -like "*$made*Link*" }) (Get-Content "$data\dropped.txt" -ErrorAction SilentlyContinue)
  Check 'and stays where it was' (Test-Path $made)
  Check 'the notch got out of the way' (Wait-For { -not (Is-Open) -and -not (Find 'Clear') } 2000) (Notch)
  # The lower half of the window hands out a file.
  Go $mid 680; [Desk]::Button($true)
  try { Go ($mid + 20) 660; Go $mid 10; Start-Sleep -Milliseconds 400; Shot 'over'; Go $mid 60; Start-Sleep -Milliseconds 200 } finally { [Desk]::Button($false) }
  Check 'a file can be dropped on it' (Wait-For { Find (Split-Path $PSCommandPath -Leaf) }) (Notch)
  Shot 'dropped'
  Remove-Item $made; Go @low; [void](Wait-For { -not (Find 'Clear') } 2000); Go $mid 4
  Check 'a deleted file goes away' (Wait-For { (Find 'Clear') -and -not (Find "Shell test $PID.png") }) (Notch)
  if ($c = Find 'Clear') { Go $c.X $c.Y; [Desk]::Click($false) }; Check 'Clear empties it' (Wait-For { Find 'Drop files here*' }) (Notch)
  if ($c = Find 'Home') { Go $c.X $c.Y; [Desk]::Click($false) }
  Go @low; Stop-Process -Id $drop.Id; Start-Sleep -Milliseconds 400

  $front = [Desk]::GetForegroundWindow()
  [Desk]::Keys(0x11, 0x12, 0x4E); Check 'opens from the keyboard (Ctrl+Alt+N)' (Wait-For { Is-Open } 1500)
  Shot 'keyboard'; Start-Sleep -Milliseconds 700; Check 'and stays without the pointer' (Is-Open)
  [Desk]::Keys(0x1B); Check 'Esc closes it' (Wait-For { -not (Is-Open) } 1500)
  Check 'the keyboard goes back to the app before' (Wait-For { [Desk]::GetForegroundWindow() -eq $front })

  [Desk]::Keys(0x11, 0x12, 0x57); [void](Wait-For { [Desk]::WaitVisible('Window overview', 100) -ge 0 }); Start-Sleep -Milliseconds 500
  Go $mid 4; Start-Sleep -Milliseconds 500; Check 'the overview lies in front of it' (-not (Is-Open)); Shot 'overview'
  [Desk]::Keys(0x1B); Start-Sleep -Milliseconds 500; Go @low

  $f = Start-Process "$PSHOME\powershell.exe" "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$PSScriptRoot\window.ps1`" -Titles Full -Fullscreen -Seconds 15" -PassThru; $mine += $f
  Check 'hides for a fullscreen app' (Wait-For { [Desk]::Front() -eq 'Full' -and -not (Find '*') } 6000) (Notch)
  Stop-Process -Id $f.Id; Check 'comes back afterwards' (Wait-For { Find '*' })
} finally {
  Stop-Shell
  if ($made) { Remove-Item $made -ErrorAction SilentlyContinue }
  foreach ($p in $mine) { if ($p -and -not $p.HasExited) { Stop-Process -Id $p.Id -ErrorAction SilentlyContinue } }
  Remove-Item "$env:TEMP\shell-test-silence.wav" -ErrorAction SilentlyContinue
}
Check 'nothing was logged' (-not (Test-Path "$data\logs\shell.log")) (Get-Content "$data\logs\shell.log" -ErrorAction SilentlyContinue)
"$fail failed"
