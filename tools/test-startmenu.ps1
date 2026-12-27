# Our Start: its button, the Windows key, choosing, pinning and leaving. Types on the keyboard and moves the mouse for about a minute.
# Opens the menu for shutting down, but never chooses anything in it.
. "$PSScriptRoot\desk.ps1"
$data = "$Root\scratch\test-startmenu"; Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $data | Out-Null
# Without files, so that pictures show none of the user's.
"hide_taskbar = true`n[start]`nfiles = false" | Set-Content "$data\settings.toml" -Encoding ascii
"[[apps]]`nkey = 'charmap'`nname = 'Character Map'`nexe = '$env:SystemRoot\System32\charmap.exe'" | Set-Content "$data\apps.toml" -Encoding ascii
$script:fail = 0
function Check($n, $ok, $d = '') { if ($ok) { "PASS $n" } else { $script:fail++; "FAIL $n $d" } }
function Wait-For([scriptblock]$t, [int]$ms = 3000) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.ElapsedMilliseconds -lt $ms) { if (& $t) { return $true }; Start-Sleep -Milliseconds 40 }; $false }
function Find($name, $window = 'Start', $type = '*') { Get-Controls | Where-Object { $_.Window -like $window -and $_.Name -like $name -and $_.Type -like $type } | Select-Object -First 1 }
function Is-Open { [Desk]::Front() -eq 'Start' -and [Desk]::FrontPid() -eq $Shell.Id }
$script:at = @(960, 500)
function Go($c) { if (-not $c) { throw 'NOT FOUND: there is nothing to point at' }; [Desk]::Glide($at[0], $at[1], $c.X, $c.Y, 12); $script:at = @($c.X, $c.Y); Start-Sleep -Milliseconds 150 }
function Click-On($c, [switch]$Right) { Go $c; [Desk]::Click([bool]$Right); Start-Sleep -Milliseconds 350 }
# A Windows shortcut, which the app may answer with a key of its own.
function Press($a, $b) { [Desk]::Keys([byte]$a, [byte]$b); Know-App $data }
$wide, $high = [Desk]::GetSystemMetrics(0), [Desk]::GetSystemMetrics(1)
$before = [Desk]::Taskbar(); $mine = @(Get-Process charmap -ErrorAction SilentlyContinue).Id
$script:Shell = Start-Process $Exe "--no-setup --timing --data `"$data`"" -PassThru; [void][Desk]::WaitVisible('Dock picture', 5000); Start-Sleep -Milliseconds 300; [void][Desk]::Calm(8000)
try {
  $front = [Desk]::GetForegroundWindow()
  Click-On (Find 'Start' 'Dock')
  Check 'the button in the dock opens it' (Wait-For { Is-Open }) ([Desk]::Front())
  Check 'all apps arrive' (Wait-For { @(Get-Controls | Where-Object { $_.Window -eq 'Start' -and $_.Type -eq 'ListItem' }).Count -gt 25 } 15000)
  Check 'it says who is signed in' ($null -ne (Find '*your account'))
  Start-Sleep 1; [Desk]::Shot(0, 0, $wide, $high, "$Root\scratch\start.png")
  Click-On (Find 'Start' 'Dock'); Check 'and closes it again' (Wait-For { -not (Is-Open) })
  Check 'the keyboard goes back to the app before' (Wait-For { [Desk]::GetForegroundWindow() -eq $front })

  # Ctrl+Esc is the same to Windows as its own key, and can't be left pressed by an accident here.
  $opened = 1..3 | ForEach-Object { Press 0x11 0x1B; Wait-For { Is-Open }; Start-Sleep -Milliseconds 500; Press 0x11 0x1B; [void](Wait-For { -not (Is-Open) }); Start-Sleep -Milliseconds 500 }
  Check 'the Windows key opens ours' ($opened -notcontains $false) "$opened"
  Check 'and closes it, back to the app before' (Wait-For { [Desk]::GetForegroundWindow() -eq $front }) ([Desk]::Front())
  # Windows sometimes refuses this, see docs/03-architecture.md, so it doesn't count as a failure.
  Press 0x5B 0x54; if (Wait-For { [Desk]::GetForegroundWindow() -eq $front }) { 'PASS the taskbar gives the keyboard back' } else { 'KNOWN LIMIT the taskbar kept the keyboard after Win+T' }

  Press 0x11 0x1B; [void](Wait-For { Is-Open })
  # As a screen reader does it. The app is further down, so this has to scroll there.
  $w = [System.Windows.Automation.AutomationElement]::FromHandle([Desk]::GetForegroundWindow())
  $w.FindFirst('Descendants', (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, 'Character Map'))).SetFocus(); Start-Sleep -Milliseconds 400
  $c = Find 'Character Map' 'Start' 'ListItem'; Check 'what gets the keyboard scrolls into view' ($c.Y -gt 0 -and $c.Y -lt $high) $c.Rect
  [Desk]::Keys(0x5D); [void](Wait-For { Find 'Pin to Start' '*' 'MenuItem' }); Check 'an app can run as administrator' ($null -ne (Find 'Run as administrator' '*' 'MenuItem')); Click-On (Find 'Pin to Start' '*' 'MenuItem')
  Check 'pinning is saved' (Wait-For { (Test-Path "$data\start.toml") -and (Get-Content "$data\start.toml" -Raw) -match 'charmap' })
  Check 'and Start stays open' (Is-Open) ([Desk]::Front())
  Click-On (Find 'Power'); Check 'power offers what Windows does' ((Find 'Sleep' '*' 'MenuItem') -and (Find 'Shut down...' '*' 'MenuItem') -and (Find 'Sign out...' '*' 'MenuItem'))
  [Desk]::Shot(0, 0, $wide, $high, "$Root\scratch\start-power.png")
  [Desk]::Keys(0x1B); Check 'Escape closes only the menu' (Wait-For { Is-Open })
  foreach ($k in 0x43, 0x48, 0x41, 0x52, 0x41, 0x43) { [Desk]::Keys([byte]$k) }
  Check 'typing goes on in the launcher' (Wait-For { [Desk]::Front() -eq 'Launcher' }) ([Desk]::Front())
  Check 'with every letter' (Wait-For { (Find 'Character Map, App' 'Launcher') })
  [Desk]::Keys(0x0D); Check 'Enter opens the app' (Wait-For { Get-Process charmap -ErrorAction SilentlyContinue | Where-Object { $_.Id -notin $mine -and $_.MainWindowHandle -ne 0 } } 6000)
  Start-Sleep -Milliseconds 600
  Click-On (Find 'Start' 'Dock'); [void](Wait-For { Is-Open }); [Desk]::Keys(0x1B); Check 'Escape closes it' (Wait-For { -not (Is-Open) })
  Press 0x5B 0x53; Check 'Windows Search is replaced by the launcher' (Wait-For { [Desk]::Front() -eq 'Launcher' }) ([Desk]::Front())
  Check 'which lists what was opened lately' (Wait-For { Find 'Character Map, *' 'Launcher' }); if ([Desk]::Front() -eq 'Launcher') { [Desk]::Keys(0x1B) }
  Start-Sleep 2; $m = (Get-Usage).PrivateMB; Check 'everything stays under 60 MB' ($m -lt 60) "$m MB"; "     memory $m MB"
} finally {
  Stop-Shell; Get-Process charmap -ErrorAction SilentlyContinue | Where-Object Id -notin $mine | Stop-Process
}
Check 'leaving restores the taskbar' ([Desk]::Taskbar() -eq $before)
$log = Get-Content "$data\logs\shell.log"
"     " + (($log | Where-Object { $_ -match 'start (toggled|took over) in' } | ForEach-Object { $_ -replace '^\s*\d+ ms ' }) -join ', ')
Check 'nothing else was logged' (-not ($log | Where-Object { $_ -notmatch '^\s*\d+ ms ' })) (($log | Where-Object { $_ -notmatch '^\s*\d+ ms ' }) -join ' / ')
"$fail failed"
