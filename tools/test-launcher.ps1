# Opening the launcher, searching, choosing and closing it. Types on the keyboard and moves the mouse.
. "$PSScriptRoot\desk.ps1"
$data = "$Root\scratch\test-launcher"; Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $data | Out-Null
# Its menu is needed below, and the bar would hide.
"[bar]`nhide = false" | Set-Content "$data\settings.toml" -Encoding ascii
# Starts with a list of apps, as on every run but the very first. Making one can take Windows ten seconds.
"[[apps]]`nkey = 'charmap'`nname = 'Character Map'`nexe = '$env:SystemRoot\System32\charmap.exe'" | Set-Content "$data\apps.toml" -Encoding ascii
$script:fail = 0
function Check($n, $ok, $d = '') { if ($ok) { "PASS $n" } else { $script:fail++; "FAIL $n $d" } }
function Wait-For([scriptblock]$t, [int]$ms = 3000) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.ElapsedMilliseconds -lt $ms) { if (& $t) { return $true }; Start-Sleep -Milliseconds 40 }; $false }
function Results { @(Get-Controls | Where-Object { $_.Window -eq 'Launcher' -and $_.Type -eq 'ListItem' }) }
function Is-Open { [Desk]::IsWindowVisible([Desk]::FindWindowW('ShellLayer.Surface', 'Launcher')) }
function Open-It { [Desk]::Keys(0x12, 0x20); Wait-For { (Is-Open) -and [Desk]::Front() -eq 'Launcher' } 2000 }
# Only types while the launcher has the keyboard, so nothing can land in another app.
function Type-It($s) {
  foreach ($c in $s.ToUpper().ToCharArray()) {
    if ([Desk]::Front() -ne 'Launcher') { throw 'STOPPED: the launcher lost the keyboard' }
    $k = switch ($c) { '+' { 0x6B } '*' { 0x6A } '.' { 0x6E } default { [int]$c } }
    [Desk]::Keys([byte]$k)
  }
}
function Chosen { # The name of the selected result
  $w = [System.Windows.Automation.AutomationElement]::RootElement.FindFirst('Children', (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, 'Launcher')))
  foreach ($x in $w.FindAll('Descendants', (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::ListItem)))) {
    $p = $null; if ($x.TryGetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern, [ref]$p) -and $p.Current.IsSelected) { return $x.Current.Name }
  }
}
# Files of our own to preview, rename and recycle. Not in the folder for temporary files, because those are left out.
$own = "$Root\scratch\test-files"; Remove-Item $own -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $own | Out-Null
"Hello from the launcher's test" | Set-Content "$own\zqlaunchertest.txt" -Encoding ascii
$script:Shell = Start-Process $Exe "--no-setup --timing --only `"Character Map`" --data `"$data`"" -PassThru; [void][Desk]::WaitVisible('Dock picture', 5000); Start-Sleep -Milliseconds 300; [void][Desk]::Calm(8000)
$before = [Desk]::Front(); $mine = @(Get-Process charmap -ErrorAction SilentlyContinue).Id
try {
  if (Get-Content "$data\logs\shell.log" | Where-Object { $_ -like "*launcher's shortcut is taken*" }) { throw 'Alt+Space is taken by another app on this PC' }
  Check 'the shortcut opens it' (Open-It) ([Desk]::Front())
  [Desk]::Shot(560, 180, 800, 200, "$Root\scratch\launcher-empty.png")
  Type-It '2+3*4'
  Check 'calculates' (Wait-For { (Results)[0].Name -like '= 14,*' }) ((Results).Name -join ' / ')
  [Desk]::Shot(560, 180, 800, 300, "$Root\scratch\launcher-sum.png")
  [Desk]::Keys(0x1B); Check 'Escape clears the text first' ((Wait-For { (Results).Count -eq 0 }) -and (Is-Open))
  Type-It '10 KM TO MILES'; Check 'converts units' (Wait-For { (Results)[0].Name -like '= 6.21*miles*' })
  [Desk]::Keys(0x1B)
  Type-It 'CHARCTER'
  Check 'finds an app despite a typo' (Wait-For { (Results)[0].Name -eq 'Character Map, App' }) ((Results)[0].Name)
  Check 'web search comes last' ((Results)[-1].Name -like 'Search the web for*Default browser')
  Check 'the first result is chosen' ((Chosen) -eq 'Character Map, App') (Chosen)
  # Never chooses 'Run as administrator', because Windows would then wait for an answer.
  function Offers($n) { Get-Controls | Where-Object { $_.Name -eq $n -and $_.Type -eq 'MenuItem' } | Select-Object -First 1 }
  [Desk]::Keys(0x27); Check 'the right arrow shows what else it offers' (Wait-For { (Offers 'Run as administrator') -and (Offers 'Pin to dock') } 5000)
  Start-Sleep -Milliseconds 300; [Desk]::Shot(560, 180, 1100, 600, "$Root\scratch\launcher-options.png")
  [Desk]::Keys(0x1B); Check 'Escape closes only the menu' ((Wait-For { -not (Offers 'Run as administrator') }) -and (Wait-For { (Is-Open) -and [Desk]::Front() -eq 'Launcher' }))
  $o = Get-Controls | Where-Object { $_.Window -eq 'Launcher' -and $_.Name -eq 'Options' } | Select-Object -First 1
  if ($o) { [Desk]::Glide(960, 700, $o.X, $o.Y, 10); [Desk]::Click($false) }
  Check 'so does its button' ($o -and (Wait-For { Offers 'Run as administrator' } 5000)); [Desk]::Keys(0x1B)
  [void](Wait-For { [Desk]::Front() -eq 'Launcher' }); Check 'and nothing was opened' (-not (Get-Process charmap -ErrorAction SilentlyContinue | Where-Object Id -notin $mine))
  $all = (Results).Name
  [Desk]::Keys(0x28); Check 'Down moves on' (Wait-For { (Chosen) -eq $all[1] }) (Chosen)
  [Desk]::Keys(0x26); Check 'Up moves back' (Wait-For { (Chosen) -eq $all[0] }) (Chosen)
  Start-Sleep -Milliseconds 300; [Desk]::Shot(560, 180, 800, 400, "$Root\scratch\launcher-app.png")
  $r = (Results)[-1]; [Desk]::Glide(960, 700, $r.X, $r.Y, 10); Check 'the pointer chooses too' (Wait-For { (Chosen) -like 'Search the web*' }) (Chosen)
  [Desk]::Keys(0x26); [Desk]::Keys(0x26); [Desk]::Keys(0x28); [Desk]::Keys(0x1B)
  Type-It 'CHARACTER MAP'; [void](Wait-For { (Results)[0].Name -eq 'Character Map, App' }); [Desk]::Keys(0x0D)
  Check 'Enter opens it' (Wait-For { Get-Process charmap -ErrorAction SilentlyContinue | Where-Object { $_.Id -notin $mine -and $_.MainWindowHandle -ne 0 } } 6000)
  Check 'and closes the launcher' (Wait-For { -not (Is-Open) })
  Get-Process charmap -ErrorAction SilentlyContinue | Where-Object Id -notin $mine | Stop-Process; Start-Sleep -Milliseconds 500
  Check 'remembers it' (Test-Path "$data\history.toml")
  [void](Open-It); Check 'lists what was opened lately' (Wait-For { (Results).Name -eq 'Character Map, Just now' }) ((Results).Name -join ' / ')
  Check 'chooses none of it by itself' (-not (Chosen)) (Chosen)
  Start-Sleep -Milliseconds 300; [Desk]::Shot(560, 180, 800, 300, "$Root\scratch\launcher-recent.png")
  [Desk]::Keys(0x28); Check 'Down chooses the first' (Wait-For { (Chosen) -eq 'Character Map, Just now' }) (Chosen)
  [Desk]::Keys(0x2E); Check 'Delete takes it off the list' (Wait-For { (Results).Count -eq 0 })
  [Desk]::Keys(0x1B); [void](Wait-For { -not (Is-Open) })

  # Right after a window closes there may be none in front for a moment.
  [void](Wait-For { [Desk]::GetForegroundWindow() -ne 0 -and [Desk]::Front() -ne 'Launcher' }); $front = [Desk]::GetForegroundWindow(); $fp = [Desk]::FrontPid()
  $times = 1..5 | ForEach-Object { [Desk]::Opens('Launcher', 0x12, 0x20); [void](Wait-For { [Desk]::Front() -eq 'Launcher' }); [Desk]::Keys(0x1B); [void](Wait-For { -not (Is-Open) }) }
  Check 'shows within 100 ms of the key press' (($times | Measure-Object -Maximum).Maximum -lt 100 -and $times -notcontains -1) "$times"; "     shown after $times ms"
  [void](Open-It)
  # Real file names on this PC aren't printed or photographed.
  Type-It 'READ'; Check 'finds files in the index' (Wait-For { @(Results | Where-Object { $_.Name -notlike '*, App' -and $_.Name -notlike '*, Windows settings' -and $_.Name -notlike 'Search the web*' }).Count -gt 0 } 4000)
  Check 'fits on the screen' ((Results | ForEach-Object Y | Measure-Object -Maximum).Maximum -lt [Desk]::GetSystemMetrics(1) - 10)
  # Which kind is shown, as a screen reader hears it.
  function Kind { $w = [System.Windows.Automation.AutomationElement]::RootElement.FindFirst('Children', (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, 'Launcher')))
    foreach ($x in $w.FindAll('Descendants', (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::RadioButton)))) { $p = $null; if ($x.TryGetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern, [ref]$p) -and $p.Current.IsSelected) { return $x.Current.Name } } }
  Check 'shows everything at first' ((Kind) -eq 'All') (Kind)
  [Desk]::Keys(0x09); Check 'Tab shows only apps' (Wait-For { (Kind) -eq 'Apps' -and -not (Results | Where-Object Name -like '*, Windows settings') }) (Kind)
  [Desk]::Keys(0x09); Check 'and then folders' (Wait-For { (Kind) -eq 'Folders' }) (Kind)
  [Desk]::Keys(0x1B); [Desk]::Keys(0x1B); Check 'Escape goes back to everything' ((Wait-For { -not (Kind) }) -and (Is-Open)) (Kind)
  # Never opened, only looked at.
  Type-It 'EXAMPLE.COM'; Check 'offers to open a web address' (Wait-For { (Results)[0].Name -eq 'Open example.com, Default browser' }) ((Results)[0].Name)
  [Desk]::Keys(0x1B); Type-It 'BLUETOOTH'; Check 'finds a settings page' (Wait-For { (Results).Name -contains 'Bluetooth and devices, Windows settings' })
  [Desk]::Keys(0x1B); [Desk]::Keys(0x1B)
  Check 'Escape again closes it' (Wait-For { -not (Is-Open) })
  Check 'the keyboard goes back to the app before' (Wait-For { [Desk]::GetForegroundWindow() -eq $front }) "expected window $front of $((Get-Process -Id $fp -ErrorAction SilentlyContinue).ProcessName), found $([Desk]::GetForegroundWindow()) of $((Get-Process -Id ([Desk]::FrontPid())).ProcessName)"
  [void](Open-It); [Desk]::Keys(0x12, 0x20); Check 'the shortcut also closes it' (Wait-For { -not (Is-Open) })
  $n = Get-Controls | Where-Object Name -eq 'Main menu'; [Desk]::Glide(960, 700, $n.X, $n.Y, 16); [Desk]::Click($false)
  [void](Wait-For { Get-Controls | Where-Object Name -eq 'Search' }); $n = Get-Controls | Where-Object { $_.Name -eq 'Search' -and $_.Type -eq 'MenuItem' }; [Desk]::Glide(40, 40, $n.X, $n.Y, 8); [Desk]::Click($false)
  Check 'opens from the bar menu' (Wait-For { Is-Open }); [Desk]::Keys(0x1B)
  Check 'a real list of apps arrives' (Wait-For { @(Select-String -Path "$data\apps.toml" -Pattern '^\[\[apps\]\]').Count -gt 20 } 15000)
  Check 'lists the files of the PC' (Wait-For { Test-Path "$data\index\C.names" } 60000)
  # Only windows of the test are listed. Restart is only looked at, never chosen.
  # Its window starts out of sight, so that Enter has to bring it back.
  $map = Start-Process charmap -PassThru
  if (Wait-For { $map.Refresh(); $map.MainWindowHandle -ne 0 } 6000) {
    ([System.Windows.Automation.AutomationElement]::FromHandle($map.MainWindowHandle)).GetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern).SetWindowVisualState('Minimized')
    [void](Wait-For { [Desk]::Front() -ne 'Character Map' }); Start-Sleep -Milliseconds 300
    [void](Open-It); Type-It 'CHARACTER MAP'; $row = { Results | Where-Object Name -eq 'Character Map, Character Map' }
    Check 'finds an open window' (Wait-For { & $row }) "$(@(Results).Count) results"
    $n = 0; while ((Chosen) -ne 'Character Map, Character Map' -and $n++ -lt 8) { [Desk]::Keys(0x28) }
    if ((Chosen) -eq 'Character Map, Character Map') { [Desk]::Keys(0x0D); Check 'Enter switches to it' (Wait-For { [Desk]::Front() -eq 'Character Map' }) ([Desk]::Front()) } else { Check 'the window can be chosen' $false; [Desk]::Keys(0x1B); [Desk]::Keys(0x1B) }
  } else { Check 'the test has a window to find' $false }
  Stop-Process $map.Id -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 500
  [void](Open-It); Type-It 'RESTART'; Check 'finds a command' (Wait-For { (Results)[0].Name -eq 'Restart the PC..., Asks first' })
  [Desk]::Keys(0x1B); Type-It 'DARK LOOK'; $found = Wait-For { (Chosen) -like 'Switch to the * look, Bar, dock and panels' }; Check 'finds the look' $found
  if ($found) {
    $to = if ((Chosen) -like '*dark look,*') { 'dark' } else { 'light' }
    [Desk]::Keys(0x0D); Check 'Enter changes the look' (Wait-For { Select-String -Path "$data\settings.toml" -Pattern "^mode = [`"']$to[`"']" -Quiet }) "$to, $(Select-String -Path "$data\settings.toml" -Pattern '^mode')"
    Start-Sleep -Milliseconds 1200; [void][Desk]::Calm(5000)
  } else { [Desk]::Keys(0x1B); [Desk]::Keys(0x1B) }
  # Dragged out, into a window of ours that is there first, so it can't take the keyboard later.
  $drop = Start-Process "$PSHOME\powershell.exe" "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$PSScriptRoot\drops.ps1`" -Out `"$data\dropped.txt`" -Drag `"$PSCommandPath`"" -PassThru
  [void](Wait-For { [Desk]::FindWindowW([NullString]::Value, 'Drop here') -ne [IntPtr]::Zero } 8000); Start-Sleep -Milliseconds 600
  [void](Open-It); Type-It 'ZQLAUNCHERTEST'
  if (Wait-For { (Chosen) -eq 'zqlaunchertest.txt, test-files' } 5000) {
    $r = Results | Where-Object Name -eq 'zqlaunchertest.txt, test-files' | Select-Object -First 1
    [Desk]::Glide(960, 700, $r.X, $r.Y, 10); Start-Sleep -Milliseconds 150; [Desk]::Button($true)
    try { [Desk]::Glide($r.X, $r.Y, ($r.X + 20), ($r.Y + 10), 6); $stays = Is-Open; [Desk]::Glide(($r.X + 20), ($r.Y + 10), 960, 560, 16); Start-Sleep -Milliseconds 300; [Desk]::Glide(960, 560, 965, 562, 3); Start-Sleep -Milliseconds 200 } finally { [Desk]::Button($false) }
    # 560 is below the launcher, but still in its window, which goes on around it for the shadow.
    Check 'it stays while the file is still over it' $stays
    $got = { Get-Content "$data\dropped.txt" -ErrorAction SilentlyContinue }
    Check 'a file can be dragged out' (Wait-For { (& $got) -like "*zqlaunchertest.txt*Copy*" -or (& $got) -like "*zqlaunchertest.txt*Link*" }) (& $got)
    Check 'and stays where it was' (Test-Path "$own\zqlaunchertest.txt")
    Check 'the launcher got out of the way' (Wait-For { -not (Is-Open) })
  } else { Check 'finds the file to drag' $false (Chosen) }
  Stop-Process $drop.Id -ErrorAction SilentlyContinue; if (Is-Open) { [Desk]::Keys(0x1B); [Desk]::Keys(0x1B); [void](Wait-For { -not (Is-Open) }) }
  # Only with our own file, and only while it is the chosen one.
  [void](Open-It); Type-It 'ZQLAUNCHERTEST'; $there = Wait-For { (Chosen) -eq 'zqlaunchertest.txt, test-files' } 5000; Check 'finds a new file' $there (Chosen)
  if ($there) {
    function Says($like) { Get-Controls | Where-Object { $_.Window -eq 'Launcher' -and $_.Name -like $like } | Select-Object -First 1 }
    [Desk]::Keys(0x11, 0x20); Check 'Ctrl+Space shows a preview' (Wait-For { Says 'Preview of zqlaunchertest.txt. TXT, 32 bytes*' }) ((Says 'Preview*').Name)
    Start-Sleep -Milliseconds 400; [Desk]::Shot(480, 180, 1200, 640, "$Root\scratch\launcher-preview.png")
    [Desk]::Keys(0x1B); Check 'Escape closes only the preview' ((Wait-For { -not (Says 'Preview of*') }) -and (Is-Open))
    [Desk]::Keys(0x71); Check 'F2 asks for a new name' (Wait-For { Says 'New name' })
    Type-It 'ZQLAUNCHERNEW'; Start-Sleep -Milliseconds 200; [Desk]::Shot(480, 180, 1200, 300, "$Root\scratch\launcher-rename.png")
    [Desk]::Keys(0x0D); Check 'and renames it' ((Wait-For { Test-Path "$own\zqlaunchernew.txt" }) -and -not (Test-Path "$own\zqlaunchertest.txt") -and (Wait-For { (Chosen) -eq 'zqlaunchernew.txt, test-files' })) (Chosen)
    $r = Results | Where-Object Name -eq 'zqlaunchernew.txt, test-files' | Select-Object -First 1
    [Desk]::Glide(960, 700, $r.X, $r.Y, 10); [Desk]::Click($true); Check 'its menu has the Recycle Bin' (Wait-For { Offers 'Move to the Recycle Bin' })
    Start-Sleep -Milliseconds 300; [Desk]::Shot(480, 180, 1200, 640, "$Root\scratch\launcher-file-menu.png")
    $o = Offers 'Move to the Recycle Bin'; [Desk]::Glide($r.X, $r.Y, $o.X, $o.Y, 8); [Desk]::Click($false)
    Check 'and it goes there' ((Wait-For { -not (Test-Path "$own\zqlaunchernew.txt") } 5000) -and (Wait-For { Says '*zqlaunchernew.txt* is in the Recycle Bin' })) ((Says '*Recycle Bin*').Name)
    Check 'the launcher stays open' ((Is-Open) -and [Desk]::Front() -eq 'Launcher') ([Desk]::Front())
  }
  [Desk]::Keys(0x1B); [Desk]::Keys(0x1B); [void](Wait-For { -not (Is-Open) })
  Start-Sleep 2; $m = (Get-Usage).PrivateMB; Check 'dock, bar and launcher stay under 60 MB' ($m -lt 60) "$m MB"; "     memory $m MB"
} finally {
  Stop-Shell; if ($drop) { Stop-Process $drop.Id -ErrorAction SilentlyContinue }; Remove-Item $own -Recurse -Force -ErrorAction SilentlyContinue; Get-Process charmap -ErrorAction SilentlyContinue | Where-Object Id -notin $mine | Stop-Process
}
$log = Get-Content "$data\logs\shell.log"
function Worst($what) { $v = $log | ForEach-Object { if ($_ -match "$what in ([\d.]+) ms") { [double]$Matches[1] } }; if ($v) { ($v | Measure-Object -Maximum).Maximum } else { 9999 } }
$o, $a, $f = (Worst 'launcher toggled'), (Worst 'launcher answered'), (Worst 'launcher added files')
Check 'answers each key within 50 ms' ($a -lt 50) "$a ms"
"     slowest work in the app: open $o ms, key $a ms, adding files $f ms"
Check 'nothing else was logged' (-not ($log | Where-Object { $_ -notmatch '^\s*\d+ ms ' })) (($log | Where-Object { $_ -notmatch '^\s*\d+ ms ' }) -join ' / ')
"$fail failed"
