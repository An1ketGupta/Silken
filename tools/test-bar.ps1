# Drives the real top bar. Takes over the mouse, and mutes then unmutes the sound once.
. "$PSScriptRoot\desk.ps1"
Add-Type -Name W -Namespace S -MemberDefinition '[DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out RECT r);public struct RECT{public int l,t,r,b;}[DllImport("user32.dll")]static extern IntPtr WindowFromPoint(long p);[DllImport("user32.dll")]static extern uint GetWindowThreadProcessId(IntPtr h,out int p);public static int Owner(int x,int y){int p;GetWindowThreadProcessId(WindowFromPoint(((long)y<<32)|(uint)x),out p);return p;}public static string Rect(IntPtr h){RECT r;GetWindowRect(h,out r);return r.l+","+r.t+","+r.r+","+r.b;}' -ErrorAction SilentlyContinue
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

# The same bar, hiding itself.
[IO.File]::WriteAllText("$data\settings.toml", "[notch]`nenabled = false`n"); $m = $null
function High { $r = [S.W]::Rect([Desk]::FindWindowW('ShellLayer.Surface', 'Top bar')) -split ','; [int]$r[3] - [int]$r[1] }
Go 960 600; Start-Shell $data -Hiding
try {
  Check 'it hides when nobody uses it' (Wait-For { (High) -le 4 } 6000) "$(High) px"
  Check 'and takes no space at the top' ([int]([Desk]::Work() -split ',')[1] -eq [int]($work0 -split ',')[1]) ([Desk]::Work())
  [Desk]::Shot(0, 0, 1920, 200, "$Root\scratch\bar-away.png")
  Go 600 0; Check 'it comes at the top edge' (Wait-For { (High) -gt 30 } 1500) "$(High) px"
  Start-Sleep -Milliseconds 900; Check 'and stays under the pointer' ((High) -gt 30)
  [Desk]::Shot(0, 0, 1920, 200, "$Root\scratch\bar-here.png")
  Click-On (Find 'Main menu'); Go 600 700; Start-Sleep -Milliseconds 900; Check 'it stays while its menu is open' ((High) -gt 30 -and (Find 'Lock' 'MenuItem'))
  [Desk]::Keys(0x1B); Check 'and goes afterwards' (Wait-For { (High) -le 4 } 3000) "$(High) px"
  [Desk]::Glide(500, 300, 500, 0, 4); [Desk]::Glide(500, 0, 520, 300, 4); $script:at = @(520, 300); Start-Sleep -Milliseconds 400
  Check 'touching the edge in passing brings nothing' ((High) -le 4)
  Click-On ([pscustomobject]@{ X = 600; Y = 0 }); [void](Wait-For { Find 'Volume*' }); Click-On (Find 'Volume*'); Go 600 700; Start-Sleep -Milliseconds 900
  Check 'it stays while a card is open below it' ((High) -gt 30); [Desk]::Keys(0x1B)
  $m = Open-Window '-Titles Max -Maximized -Seconds 30'
  Check 'a maximised window gets the space' (Wait-For { [Desk]::Front() -eq 'Max' -and [int]([S.W]::Rect([Desk]::GetForegroundWindow()) -split ',')[1] -le [int]($work0 -split ',')[1] } 6000)
  Go 700 0; [void](Wait-For { (High) -gt 30 } 1500); $c = Find 'Main menu'
  Check 'between its groups clicks reach the window behind' ((High) -gt 30 -and [S.W]::Owner(700, $c.Y) -eq [Desk]::FrontPid() -and [S.W]::Owner($c.X, $c.Y) -eq $Shell.Id) "at the gap $([S.W]::Owner(700, $c.Y)), at the menu $([S.W]::Owner($c.X, $c.Y)), ours $($Shell.Id)"
  Go 700 500; [void](Wait-For { (High) -le 4 } 3000)
  Go 1910 0; Start-Sleep -Milliseconds 700; Check 'its corner is left to its close button' ((High) -le 4) "$(High) px"
  [Desk]::Keys(0x11, 0x12, 0x42); Check 'Ctrl+Alt+B brings it' (Wait-For { (High) -gt 30 } 1500); [Desk]::Keys(0x1B)
} finally { Stop-Shell; if ($m -and -not $m.HasExited) { Stop-Process -Id $m.Id -ErrorAction SilentlyContinue } }

Check 'nothing was logged' (-not (Test-Path "$data\logs\shell.log")) (Get-Content "$data\logs\shell.log" -ErrorAction SilentlyContinue)
"$fail failed"
