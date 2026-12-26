# Drives the real dock with the real pointer, using its own test windows. Takes over the mouse for about a minute.
. "$PSScriptRoot\desk.ps1"
$data = "$Root\scratch\test-dock"; Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $data | Out-Null
$charmap = "$env:SystemRoot\System32\charmap.exe"; $ps = "$PSHOME\powershell.exe"
@"
chosen = true
[[pins]]
key = '$($charmap.ToLower())'
name = "Character Map"
exe = '$charmap'
[[pins]]
key = '$("$env:SystemRoot\System32\dialer.exe".ToLower())'
name = "Phone Dialer"
exe = '$env:SystemRoot\System32\dialer.exe'
"@ | Set-Content "$data\pins.toml" -Encoding ascii
$script:fail = 0
function Check($name, $ok, $detail = '') { if ($ok) { "PASS $name" } else { $script:fail++; "FAIL $name $detail" } }
function Wait-For([scriptblock]$test, [int]$ms = 4000) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.ElapsedMilliseconds -lt $ms) { if (& $test) { return $true }; Start-Sleep -Milliseconds 80 }; $false }
function Find($like, $type = 'Button') { Get-Controls | Where-Object { $_.Name -like $like -and $_.Type -eq $type } | Select-Object -First 1 }
$script:at = @(960, 500)
function Go($x, $y) { [Desk]::Glide($at[0], $at[1], $x, $y, 14); $script:at = @($x, $y); Start-Sleep -Milliseconds 200 }
function Click-On($c, [switch]$Right) { Go $c.X $c.Y; [Desk]::Click([bool]$Right); Start-Sleep -Milliseconds 350 }
function Away { Go 960 420; Start-Sleep -Milliseconds 250 }
function Open-Windows($argline) { Start-Process $ps "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$PSScriptRoot\window.ps1`" $argline" -PassThru }

Add-Type -Name Z -Namespace S -MemberDefinition '[DllImport("user32.dll")]public static extern bool IsZoomed(IntPtr h);[StructLayout(LayoutKind.Sequential)]public struct P{public int x,y;}[DllImport("user32.dll")]public static extern IntPtr WindowFromPoint(P p);[DllImport("user32.dll")]public static extern uint GetWindowThreadProcessId(IntPtr h,out uint p);public static uint Owner(int x,int y){P p;p.x=x;p.y=y;uint o;GetWindowThreadProcessId(WindowFromPoint(p),out o);return o;}' -ErrorAction SilentlyContinue

Add-Type -Name F -Namespace Flash -MemberDefinition '[StructLayout(LayoutKind.Sequential)]public struct I{public uint s;public IntPtr h;public uint f,n,t;}[DllImport("user32.dll")]static extern bool FlashWindowEx(ref I i);[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindow(string c,string t);public static bool Now(IntPtr h){I i=new I();i.s=(uint)Marshal.SizeOf(i);i.h=h;i.f=2;i.n=3;return FlashWindowEx(ref i);}' -ErrorAction SilentlyContinue

$bar0 = [Desk]::Taskbar(); $work0 = [Desk]::Work()
$mine = @()
Start-Shell $data
try {
  Check 'reserves space at the bottom' ([Desk]::Work() -ne $work0) ([Desk]::Work())
  Check 'leaves the taskbar setting alone' ([Desk]::Taskbar() -eq $bar0)
  Check 'shows pins' ((Find 'Character Map') -and (Find 'Phone Dialer'))

  # Launch, minimise, focus
  Click-On (Find 'Character Map')
  Check 'click launches' (Wait-For { Find 'Character Map, active' } 8000) "dock says '$((Find 'Character Map*').Name)', in front '$([Desk]::Front())', running $(@(Get-Process charmap -ErrorAction SilentlyContinue).Count)"
  $mine += Get-Process charmap -ErrorAction SilentlyContinue
  Click-On (Find 'Character Map*')
  Check 'click on the active app minimises it' (Wait-For { [Desk]::IsIconic((Get-Process charmap).MainWindowHandle) }) "in front '$([Desk]::Front())'"
  Click-On (Find 'Character Map*')
  Check 'click restores it to the front' (Wait-For { [Desk]::Front() -eq 'Character Map' }) ([Desk]::Front())

  # Several windows of one app
  $w = Open-Windows '-Titles "Shell test A,Shell test B"'; $mine += $w
  Check 'running app appears' (Wait-For { Find '*PowerShell*' } 6000)
  Away
  Click-On (Find '*PowerShell*')
  Check 'several windows give a list' ((Find 'Shell test A*' 'MenuItem') -and (Find 'Shell test B*' 'MenuItem'))
  Click-On (Find 'Shell test A*' 'MenuItem')
  Check 'choosing one brings it forward' (Wait-For { [Desk]::Front() -eq 'Shell test A' }) ([Desk]::Front())
  Click-On (Find '*PowerShell*')
  [Desk]::Keys(0x1B); Start-Sleep -Milliseconds 300
  Check 'Esc closes the list and returns focus' (-not (Find 'Shell test A*' 'MenuItem') -and [Desk]::Front() -eq 'Shell test A') ([Desk]::Front())

  # A window that wants attention
  # PowerShell would pass $null as an empty text, which matches nothing.
  $b = [Flash.F]::FindWindow([NullString]::Value, 'Shell test B')
  if ($b -eq [IntPtr]::Zero) { throw 'the window that should flash was not found' }
  [void][Flash.F]::Now($b)
  Check 'a flashing window marks its app' (Wait-For { Find '*PowerShell*, wants attention' }) "dock says '$((Find '*PowerShell*').Name)'"
  [Desk]::Shot(500, 780, 1000, 300, "$Root\scratch\attention.png")
  if ([Desk]::Taskbar() -band 1) {
    # Its own window says how far it has come up.
    function Get-TrayTop { $r = [System.Windows.Automation.AutomationElement]::FromHandle([Desk]::FindWindowW('Shell_TrayWnd', [NullString]::Value)).Current.BoundingRectangle; [int]$r.Y }
    $low = [Desk]::GetSystemMetrics(1) - 10
    if (Wait-For { (Get-TrayTop) -lt $low }) { Start-Sleep -Milliseconds 500; $y = (Find '*PowerShell*').Y; Check 'the dock went up above the taskbar' ($y -lt (Get-TrayTop)) "icon at $y, taskbar from $(Get-TrayTop)" } else { 'SKIP the dock above the taskbar: Windows did not bring it up' }
  }
  Click-On (Find '*PowerShell*')
  Check 'a click goes straight to that window' (Wait-For { [Desk]::Front() -eq 'Shell test B' }) ([Desk]::Front())
  Check 'the mark is gone once it was looked at' (Wait-For { Find '*PowerShell*, active' }) "dock says '$((Find '*PowerShell*').Name)'"

  # Right-click menu and pinning
  Click-On (Find '*PowerShell*') -Right
  [Desk]::Shot(500, 560, 1000, 520, "$Root\scratch\menu.png")
  Click-On (Find 'Pin to dock' 'MenuItem')
  Check 'pin is saved' (Wait-For { (Get-Content "$data\pins.toml" -Raw) -match 'powershell.exe' })

  # Drag the first icon past the second
  $a = Find 'Character Map*'; $b = Find 'Phone Dialer*'
  Go $a.X $a.Y; [Desk]::Button($true); Start-Sleep -Milliseconds 80
  Go ($b.X + 25) $b.Y; [Desk]::Shot(500, 780, 1000, 300, "$Root\scratch\drag.png"); [Desk]::Button($false); Start-Sleep -Milliseconds 500
  Check 'dragging reorders' ((Find 'Character Map*').X -gt (Find 'Phone Dialer*').X)
  Check 'new order is saved' ((Get-Content "$data\pins.toml" -Raw).IndexOf('dialer') -lt (Get-Content "$data\pins.toml" -Raw).IndexOf('charmap'))
  Away

  # Fullscreen
  $f = Open-Windows '-Titles Full -Fullscreen -Seconds 20'; $mine += $f
  Check 'hides for a fullscreen app' (Wait-For { -not (Find 'Recycle Bin' ) } 6000)
  Stop-Process -Id $f.Id; Check 'comes back afterwards' (Wait-For { Find 'Recycle Bin' })

  # Keyboard
  [Desk]::Keys(0x11, 0x12, 0x44); Start-Sleep -Milliseconds 300
  Check 'Ctrl+Alt+D focuses the dock' ([Desk]::FrontPid() -eq $Shell.Id)
  [Desk]::Keys(0x27); [Desk]::Shot(500, 780, 1000, 300, "$Root\scratch\focus.png"); [Desk]::Keys(0x1B); Start-Sleep -Milliseconds 300
  Check 'Esc leaves the dock' ([Desk]::FrontPid() -ne $Shell.Id)

  # Settings menu: right-click the separator before the bin
  $r = Find 'Recycle Bin'; Go ($r.X - 47) $r.Y; [Desk]::Click($true); Start-Sleep -Milliseconds 350
  [Desk]::Shot(500, 400, 1000, 680, "$Root\scratch\settings-menu.png")
  Click-On (Find 'Left*' 'MenuItem'); Start-Sleep -Milliseconds 200; [void][Desk]::Calm(8000)
  $r = Find 'Recycle Bin'
  Check 'moves to the left' ($r.X -lt 100) $r.Rect
  Go ($r.X + 2) $r.Y; [Desk]::Shot(0, 200, 500, 700, "$Root\scratch\left.png")
  Go ($r.X) ($r.Y - 47); [Desk]::Click($true); Start-Sleep -Milliseconds 350
  Click-On (Find 'Hide dock automatically*' 'MenuItem'); Start-Sleep -Milliseconds 200; [void][Desk]::Calm(8000)
  Away; Start-Sleep -Milliseconds 500
  # Only the dock's edge: the top bar keeps its own space.
  Check 'auto-hide gives the space back' (([Desk]::Work() -split ',')[3] -eq ($work0 -split ',')[3]) ([Desk]::Work())
  [Desk]::Shot(0, 200, 500, 700, "$Root\scratch\tucked.png")
  Go 0 540; Start-Sleep -Milliseconds 400; [Desk]::Shot(0, 200, 500, 700, "$Root\scratch\revealed.png"); Away
} finally {
  Stop-Shell
  foreach ($p in $mine) { if ($p -and -not $p.HasExited) { Stop-Process -Id $p.Id -ErrorAction SilentlyContinue } }
}
# Hiding only while a window covers it, set before starting.
$data = "$Root\scratch\test-covered"; Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $data | Out-Null
"[dock]`nhide = `"covered`"" | Set-Content "$data\settings.toml" -Encoding ascii
# Whether the place of the bin still belongs to us. Its picture can't tell, as the Windows taskbar may come up there too.
function Tucked { $r = Find 'Recycle Bin'; [S.Z]::Owner($r.X, $r.Y) -ne $Shell.Id }
Start-Shell $data
try {
  Check 'hiding when covered takes no space' (([Desk]::Work() -split ',')[3] -eq ($work0 -split ',')[3]) ([Desk]::Work())
  $f = Open-Windows '-Titles Cover -Maximized -Seconds 30'
  Check 'a window over the dock hides it' (Wait-For { [Desk]::Front() -eq 'Cover' -and (Tucked) } 8000)
  [Desk]::Shot(400, 780, 1120, 300, "$Root\scratch\covered.png")
  Go 960 1079; Check 'the edge brings it back' (Wait-For { -not (Tucked) } 2000); Start-Sleep -Milliseconds 400; [Desk]::Shot(400, 780, 1120, 300, "$Root\scratch\covered-revealed.png")
  Away; Check 'and moving away hides it again' (Wait-For { Tucked } 3000)
  $theirs = [bool](Get-Process | Where-Object { $_.MainWindowHandle -ne 0 -and $_.Id -ne $f.Id -and [S.Z]::IsZoomed($_.MainWindowHandle) })
  Stop-Process -Id $f.Id; Start-Sleep -Milliseconds 1200
  if ($theirs) { 'SKIPPED coming back: a maximised window of yours still covers the dock' } else { Check 'without the window it is back' (-not (Tucked)) }
} finally { Stop-Shell; if ($f -and -not $f.HasExited) { Stop-Process -Id $f.Id } }
Check 'exit restores the desktop' ([Desk]::Work() -eq $work0 -and [Desk]::Taskbar() -eq $bar0)
Check 'nothing was logged' (-not (Test-Path "$data\logs\shell.log")) (Get-Content "$data\logs\shell.log" -ErrorAction SilentlyContinue)
"$fail failed"
