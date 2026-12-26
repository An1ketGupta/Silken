# Drives the real top bar. Takes over the mouse, and mutes then unmutes the sound once.
. "$PSScriptRoot\desk.ps1"
Add-Type -Name W -Namespace S -MemberDefinition '[DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out RECT r);public struct RECT{public int l,t,r,b;}public static string Rect(IntPtr h){RECT r;GetWindowRect(h,out r);return r.l+","+r.t+","+r.r+","+r.b;}' -ErrorAction SilentlyContinue
$data = "$Root\scratch\test-bar"; Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue
$script:fail = 0
function Check($n, $ok, $d = '') { if ($ok) { "PASS $n" } else { $script:fail++; "FAIL $n $d" } }
function Wait-For([scriptblock]$t, [int]$ms = 4000) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.ElapsedMilliseconds -lt $ms) { if (& $t) { return $true }; Start-Sleep -Milliseconds 60 }; $false }
function Find($like, $type = 'Button') { Get-Controls | Where-Object { $_.Name -like $like -and $_.Type -eq $type } | Select-Object -First 1 }
$script:at = @(960, 500)
function Go($x, $y) { [Desk]::Glide($at[0], $at[1], $x, $y, 12); $script:at = @($x, $y); Start-Sleep -Milliseconds 150 }
function Click-On($c) { Go $c.X $c.Y; [Desk]::Click($false); Start-Sleep -Milliseconds 350 }
function Open-Window($a) { Start-Process "$PSHOME\powershell.exe" "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$PSScriptRoot\window.ps1`" $a" -PassThru }
$work0 = [Desk]::Work(); $mine = @()
# With the notch, the bar on this screen doesn't show what's playing.
New-Item -ItemType Directory $data | Out-Null; [IO.File]::WriteAllText("$data\settings.toml", "[notch]`nenabled = false`n")
Start-Shell $data
try {
  Check 'bar and dock both reserve space' (Wait-For { $w = [Desk]::Work() -split ','; [int]$w[1] -gt 0 -and [int]$w[3] -lt 1080 }) ([Desk]::Work())
  Check 'shows network, volume and clock' ((Find '*onnected*') -and (Find 'Volume*') -and (Find "*$((Get-Date).ToString('h:mm'))*"))

  $m = Open-Window '-Titles Max -Maximized -Seconds 60'; $mine += $m
  Check 'maximised window opens' (Wait-For { [Desk]::Front() -eq 'Max' } 6000)
  $w = [Desk]::Work() -split ','; $r = [S.W]::Rect([Desk]::GetForegroundWindow()) -split ','
  Check 'maximised window stays between bar and dock' ([int]$r[1] -ge [int]$w[1] - 12 -and [int]$r[3] -le [int]$w[3] + 12) "window $r work $w"
  [Desk]::Shot(0, 0, 1920, 200, "$Root\scratch\bar-max.png")

  # Status changes must arrive as events, within a second
  [void](Wait-For { Find 'Volume*' }); $before = (Find 'Volume*').Name
  [Desk]::Keys(0xAD); $t = [Diagnostics.Stopwatch]::StartNew()
  $ok = Wait-For { (Find 'Volume*').Name -ne $before } 2000; $ms = $t.ElapsedMilliseconds
  [Desk]::Keys(0xAD); $back = Wait-For { (Find 'Volume*').Name -eq $before } 2000
  Check "mute shows within a second ($ms ms)" ($ok -and $ms -lt 1000)
  Check 'volume is back as it was' $back "it was '$before', now '$((Find 'Volume*').Name)'"

  $p = Start-Process "$PSHOME\powershell.exe" "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$PSScriptRoot\media.ps1`" -Seconds 25" -PassThru; $mine += $p
  $seen = Wait-For { Find 'Pause Silent Test, Shell' } 16000
  Check 'shows what is playing' $seen "bar shows: $((Get-Controls | Where-Object Window -eq 'Top bar').Name -join ' / ')"
  if ($seen) { [Desk]::Shot(0, 0, 1920, 200, "$Root\scratch\bar-media.png"); Click-On (Find 'Pause Silent*'); Check 'click pauses it' (Wait-For { Find 'Play Silent Test, Shell' }) }

  Click-On (Find 'Main menu')
  Check 'menu opens' ([bool](Find 'Lock' 'MenuItem'))
  [Desk]::Shot(0, 0, 700, 620, "$Root\scratch\bar-menu.png")
  # Opens the restart question and cancels it. Nothing restarts.
  Click-On (Find 'Restart...' 'MenuItem')
  Check 'restart asks first, with Cancel selected' ((Find 'Restart now' 'MenuItem') -and (Find 'Cancel' 'MenuItem')) "in front: $((Get-Process -Id ([Desk]::FrontPid())).ProcessName)"
  [Desk]::Shot(0, 0, 700, 620, "$Root\scratch\bar-ask.png")
  [Desk]::Keys(0x1B); Start-Sleep -Milliseconds 300
  Check 'Esc cancels' (-not (Find 'Restart now' 'MenuItem'))

  Click-On (Find 'Main menu'); Click-On (Find 'Show dock*' 'MenuItem'); Start-Sleep -Milliseconds 200; [void][Desk]::Calm(8000)
  Check 'dock can be turned off' ((Find 'Main menu') -and -not (Find 'Recycle Bin'))
  Click-On (Find 'Main menu'); Click-On (Find 'Show dock*' 'MenuItem')
  Check 'and on again' (Wait-For { Find 'Recycle Bin' })

  [Desk]::Keys(0x11, 0x12, 0x42); Start-Sleep -Milliseconds 300; [Desk]::Keys(0x28); Start-Sleep -Milliseconds 300
  Check 'keyboard opens the menu (Ctrl+Alt+B, Down)' ([bool](Find 'Lock' 'MenuItem'))
  [Desk]::Keys(0x1B); Start-Sleep -Milliseconds 200

  $f = Open-Window '-Titles Full -Fullscreen -Seconds 15'; $mine += $f
  Check 'hides for a fullscreen app' (Wait-For { [Desk]::Front() -eq 'Full' -and -not (Find 'Main menu') } 6000)
  Stop-Process -Id $f.Id; Check 'comes back afterwards' (Wait-For { Find 'Main menu' })
} finally {
  Stop-Shell
  foreach ($p in $mine) { if ($p -and -not $p.HasExited) { Stop-Process -Id $p.Id -ErrorAction SilentlyContinue } }
}
Check 'space is given back' (Wait-For { [Desk]::Work() -eq $work0 }) ([Desk]::Work())
Check 'nothing was logged' (-not (Test-Path "$data\logs\shell.log")) (Get-Content "$data\logs\shell.log" -ErrorAction SilentlyContinue)
"$fail failed"
