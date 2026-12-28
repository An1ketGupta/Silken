# The ambient screen and the companion on the real screen. Takes over mouse and keyboard for about two minutes, more than one of them waiting for the PC to be idle.
# Uses settings of its own. Pictures go to scratch\ambient-*.png.
. "$PSScriptRoot\desk.ps1"
$data = "$Root\scratch\test-ambient"; Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $data | Out-Null
$script:fail = 0; $name = 'Ambient screen'
function Check($n, $ok, $d = '') { if ($ok) { "PASS $n $d" } else { $script:fail++; "FAIL $n $d" } }
function Wait-For([scriptblock]$t, [int]$ms = 4000) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.ElapsedMilliseconds -lt $ms) { if (& $t) { return $true }; Start-Sleep -Milliseconds 50 }; $false }
function Is-Open { [Desk]::IsWindowVisible([Desk]::FindWindowW('ShellLayer.Surface', $name)) }
function Setting($like) { [IO.File]::ReadAllText("$data\settings.toml") -match $like }
function Friend { Get-Controls | Where-Object { $_.Window -eq 'Companion' -and $_.Type -eq 'Button' -and $_.Name -match '^(Drop|Cat|Ghost|Robot),' } | Select-Object -First 1 }
$p = New-Object Desk+P2; [void][Desk]::GetCursorPos([ref]$p); $script:at = @($p.x, $p.y)
function Go($x, $y) { [Desk]::Glide($at[0], $at[1], $x, $y, 12); $script:at = @($x, $y); Start-Sleep -Milliseconds 150 }
[IO.File]::WriteAllText("$data\settings.toml", "[ambient]`nenabled = true`nafter = 1`nnight = false`n[companion]`nenabled = true`n")
# The screens must be free to turn off, or the app takes this test for a video. They won't in a minute or two, unless Windows is set to less.
[void][S.Awake]::SetThreadExecutionState(2147483649L)
Start-Shell $data
try {
  # The companion
  Check 'the companion is there' (Wait-For { Friend } 6000) "$((Friend).Name)"
  # Its body, without the room around it, and the dock's icons as left, top, width and height.
  function Box($c) { [double[]]($c.Rect -split '[, x]') }
  $d = @(Get-Controls | Where-Object { $_.Window -eq 'Dock' -and $_.Type -eq 'Button' }); $f = Friend; $b = Box $f
  $over = @($d | Where-Object { $r = Box $_; $r[0] + $r[2] -gt $f.X - 25 -and $r[0] -lt $f.X + 25 -and $r[1] + 12 -lt $b[1] + $b[3] })
  Check 'it covers no icon of the dock' ($d.Count -gt 0 -and $over.Count -eq 0) "$($over.Count) of $($d.Count) covered"
  $f = Friend; Go $f.X ($f.Y - 150); Check 'moving the mouse is not typing' ((Friend).Name -notlike '*types*') "$((Friend).Name)"; Start-Sleep -Milliseconds 400; [Desk]::Shot(($f.X - 200), ($f.Y - 230), 400, 300, "$Root\scratch\ambient-companion.png")
  Go $f.X $f.Y; [Desk]::Click($false)
  Check 'a click makes it speak' (Wait-For { Get-Controls | Where-Object { $_.Window -like 'Companion*' -and $_.Type -eq 'Text' } }) "$((Get-Controls | Where-Object { $_.Window -like 'Companion*' -and $_.Type -eq 'Text' } | Select-Object -First 1).Name)"
  [Desk]::Shot(($f.X - 200), ($f.Y - 230), 400, 300, "$Root\scratch\ambient-bubble.png")
  $to = if ($f.X -gt 700) { $f.X - 400 } else { $f.X + 400 }
  [Desk]::Button($true); try { Go $to $f.Y } finally { [Desk]::Button($false) }
  Check 'it can be dragged along the bottom' (Wait-For { [Math]::Abs((Friend).X - $to) -lt 12 }) "from $($f.X) to $((Friend).X), wanted $to"
  Check 'and stays there' (Wait-For { Setting '(?m)^at = 0\.' })
  $f = Friend; Go $f.X $f.Y; [Desk]::Click($true)
  if (Wait-For { Get-Controls | Where-Object { $_.Name -eq 'Cat' } }) { $c = Get-Controls | Where-Object { $_.Name -eq 'Cat' } | Select-Object -First 1; Go $c.X $c.Y; [Desk]::Click($false) }
  Check 'its menu makes it a cat' (Wait-For { (Friend).Name -like 'Cat,*' -and (Setting 'who = "cat"') }) "$((Friend).Name)"
  Check 'and clicking is not typing' ((Friend).Name -notlike '*types*') "$((Friend).Name)"

  # The ambient screen, after a minute without anybody
  $front = [Desk]::Front(); $w = [Diagnostics.Stopwatch]::StartNew()
  $shown = Wait-For { Is-Open } 80000; $s = [int]$w.Elapsed.TotalSeconds
  Check 'comes after a minute' ($shown -and $s -ge 55) "$s s"
  if ($shown) {
    Start-Sleep -Milliseconds 1300; [Desk]::Shot(0, 0, [Desk]::GetSystemMetrics(0), [Desk]::GetSystemMetrics(1), "$Root\scratch\ambient-screen.png")
    Check 'covers the companion' (-not (Friend))
    Check 'has the keyboard' ([Desk]::Front() -eq $name) "'$([Desk]::Front())'"
    [Desk]::Keys(0x41); Check 'any key sends it away' (Wait-For { -not (Is-Open) })
    Check 'and gives the keyboard back' (Wait-For { [Desk]::Front() -eq $front }) "'$([Desk]::Front())', before '$front'"
    Check 'the companion is back' (Wait-For { Friend })
  }

  # From Settings, and away with the mouse
  Start-Process $Exe "--data `"$data`""; [void](Wait-For { Get-Controls | Where-Object { $_.Type -eq 'TabItem' -and $_.Name -eq 'Ambient mode' } } 6000)
  $t = Get-Controls | Where-Object { $_.Type -eq 'TabItem' -and $_.Name -eq 'Ambient mode' } | Select-Object -First 1
  Go $t.X $t.Y; [Desk]::Click($false); Start-Sleep -Milliseconds 500; $front = [Desk]::Front()
  # The button is the last control on the page, so one step back from the first reaches it.
  [Desk]::Keys(0x10, 0x09); [Desk]::Keys(0x0D)
  Check 'Settings shows it at once' (Wait-For { Is-Open }); Start-Sleep -Milliseconds 1200
  Go ($at[0] + 3) $at[1]; Start-Sleep -Milliseconds 300; Check 'a bump leaves it there' (Is-Open)
  Go ($at[0] + 80) $at[1]; Check 'moving the mouse sends it away' (Wait-For { -not (Is-Open) })
  Check 'Settings has the keyboard again' (Wait-For { [Desk]::Front() -eq $front }) "'$([Desk]::Front())'"
} finally { Stop-Shell }
"$script:fail failed"
exit $script:fail
