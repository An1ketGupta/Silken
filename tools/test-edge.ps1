# The hidden Windows taskbar must not slide in at the screen edge, nor with the Windows key. Our menu must still show it.
# Takes over the mouse for about a minute. Opens and closes Start.
. "$PSScriptRoot\desk.ps1"
$script:fail = 0
function Check($n, $ok, $d = '') { if ($ok) { "PASS $n" } else { $script:fail++; "FAIL $n $d" } }
function Wait-For([scriptblock]$t, [int]$ms = 2500) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.ElapsedMilliseconds -lt $ms) { if (& $t) { return $true }; Start-Sleep -Milliseconds 40 }; $false }
Add-Type -Name E -Namespace S -MemberDefinition '[DllImport("user32.dll")]static extern bool GetWindowRect(IntPtr h,out R r);[DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern IntPtr FindWindowW(string c,string t);public struct R{public int l,t,r,b;}[DllImport("user32.dll")]static extern IntPtr WindowFromPoint(long p);[DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern int GetWindowTextW(IntPtr h,System.Text.StringBuilder s,int n);public static string At(int x,int y){var s=new System.Text.StringBuilder(99);GetWindowTextW(WindowFromPoint(((long)y<<32)|(uint)x),s,99);return s.ToString();}public static int Top(){R r;GetWindowRect(FindWindowW("Shell_TrayWnd",null),out r);return r.t;}' -ErrorAction SilentlyContinue
$wide, $high = [Desk]::GetSystemMetrics(0), [Desk]::GetSystemMetrics(1)
function Shown { [S.E]::Top() -lt $high - 10 }
$script:at = @([int]($wide / 2), [int]($high / 2))
function Go($x, $y) { [Desk]::Glide($at[0], $at[1], $x, $y, 15); $script:at = @($x, $y) }
function Away { Go ([int]($wide / 2)) ([int]($high / 2)); [void](Wait-For { -not (Shown) }) }
# Rests on the edge, and says whether the taskbar came.
function Touch($x) { Go $x ($high - 1); $came = Wait-For { Shown } 1200; Away; $came }

$before = [Desk]::Taskbar(); $data = "$Root\scratch\test-edge"; New-Item -ItemType Directory $data -Force | Out-Null; Remove-Item "$data\*" -Recurse -Force
$spots = 0.1, 0.5, 0.9 | ForEach-Object { [int]($wide * $_) }
# In the middle, because Windows' notifications can cover the edge on the right.
if ($before -eq 1) { Check 'without us the edge shows the taskbar, so this test means something' (Touch $spots[1]) }
foreach ($dock in 'left', 'bottom') {
  "hide_taskbar = true`n[dock]`nedge = `"$dock`"" | Set-Content "$data\settings.toml" -Encoding ascii
  $script:Shell = Start-Process $Exe "--no-setup --timing --data `"$data`"" -PassThru; [void][Desk]::WaitVisible('Dock picture', 5000); Start-Sleep -Milliseconds 300; [void][Desk]::Calm(8000)
  try {
    $app = [Desk]::GetForegroundWindow()
    foreach ($x in $spots) { Check "dock at the ${dock}: the taskbar stays away at $x" (-not (Touch $x)) }
    # Windows' own Start would bring the taskbar with it, for a moment.
    foreach ($n in 1..3) {
      $px = [Desk]::WinKey(); Know-App $data; Check "dock at the ${dock}: the Windows key opens ours, time $n" ([Desk]::Front() -eq 'Start' -and [Desk]::FrontPid() -eq $Shell.Id) ([Desk]::Front()); Check "dock at the ${dock}: and no taskbar shows" ($px -le 4) "$px pixels"
      $px = [Desk]::WinKey(); Know-App $data; Check "dock at the ${dock}: pressed again, ours closes without the taskbar" ([Desk]::FrontPid() -ne $Shell.Id -and $px -le 4) "$px pixels, $([Desk]::Front())"
    }
    # Combinations stay with Windows. This one opens its emoji panel, and the second press closes it, but never our Start.
    [Desk]::Keys(0x5B, 0xBE); Start-Sleep -Milliseconds 900; $f = [Desk]::Front(); Check "dock at the ${dock}: a combination doesn't open ours" ($f -ne 'Start') $f; [Desk]::Keys(0x5B, 0xBE); Start-Sleep -Milliseconds 700
    [Desk]::Keys(0x11, 0x1B); Know-App $data; Check "dock at the ${dock}: Ctrl+Esc opens ours" (Wait-For { [Desk]::Front() -eq 'Start' -and [Desk]::FrontPid() -eq $Shell.Id }) ([Desk]::Front())
    Check "dock at the ${dock}: and the taskbar goes away" (Wait-For { -not (Shown) })
    [Desk]::Keys(0x11, 0x1B); Know-App $data; Check "dock at the ${dock}: pressed again, it closes" (Wait-For { [Desk]::FrontPid() -ne $Shell.Id -and -not (Shown) }); Start-Sleep -Milliseconds 400
    # Windows' Search had the keyboard in between, and must not be taken for that app.
    Check "dock at the ${dock}: and the app from before has the keyboard" (Wait-For { [Desk]::GetForegroundWindow() -eq $app }) ([Desk]::Front())
    $b = Get-Controls | Where-Object { $_.Window -eq 'Dock' -and $_.Name -eq 'Start' }; Go $b.X $b.Y; [Desk]::Click($true); Start-Sleep -Milliseconds 400
    $b = Get-Controls | Where-Object { $_.Type -eq 'MenuItem' -and $_.Name -eq 'Show Windows taskbar' }; Go $b.X $b.Y; [Desk]::Click($false); Know-App $data
    Check "dock at the ${dock}: our menu shows it" (Wait-For { Shown })
    Start-Sleep -Milliseconds 800; Check "dock at the ${dock}: and it stays while it is used" (Shown)
    # The arrow lists the apps with an icon there. Only our own rows are named here, never those of the user's apps.
    $arrow = { Get-Controls | Where-Object { $_.Window -eq 'Dock' -and $_.Name -like 'Background apps*' } }
    $row = { Get-Controls | Where-Object { $_.Type -eq 'MenuItem' -and $_.Name -eq 'Show Windows taskbar' } }
    $b = & $arrow; Go $b.X $b.Y; [Desk]::Click($false); Know-App $data
    Check "dock at the ${dock}: the arrow opens its list" (Wait-For { & $row }); Check "dock at the ${dock}: and the taskbar makes way" (Wait-For { -not (Shown) }) "in front: $([Desk]::Front())"
    [Desk]::Keys(0x1B); Know-App $data; Check "dock at the ${dock}: Esc closes the list" (Wait-For { -not (& $row) })
    Check "dock at the ${dock}: and the app from before has the keyboard again" (Wait-For { [Desk]::GetForegroundWindow() -eq $app }) ([Desk]::Front())
    Start-Sleep -Milliseconds 900; $b = & $arrow; Go $b.X $b.Y; [Desk]::Click($false); [void](Wait-For { & $row }); $b = & $row; Go $b.X $b.Y; [Desk]::Click($false); Know-App $data
    Check "dock at the ${dock}: the list shows the taskbar" (Wait-For { Shown })
    # Through the dock, the app from before gets the keyboard again.
    [Desk]::Keys(0x11, 0x12, 0x44); [void](Wait-For { [Desk]::FrontPid() -eq $Shell.Id }); [Desk]::Keys(0x1B); Away
    foreach ($x in $spots[1..2]) { Check "dock at the ${dock}: it stays away after that, too, at $x" (-not (Touch $x)) }
    if ($dock -eq 'bottom') { Go $spots[1] ($high - 1); Check 'the dock has the edge below it' (Wait-For { [S.E]::At($spots[1], $high - 1) -eq 'Dock' }) "it is $([S.E]::At($spots[1], $high - 1))"; Away }
  } finally { Stop-Shell }
  Check "dock at the ${dock}: leaving restores its setting" ([Desk]::Taskbar() -eq $before)
}
if ($before -eq 1) { Check 'after leaving, the edge works again' (Touch $spots[1]) }
$odd = Get-Content "$data\logs\shell.log" | Where-Object { $_ -notmatch '^\s*\d+ ms ' }; Check 'nothing else was logged' (-not $odd) ($odd -join ' / ')
"$fail failed"
