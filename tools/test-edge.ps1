# The hidden Windows taskbar must not slide in at the screen edge, but the Windows key must still show it.
# Takes over the mouse for about 40 seconds. Opens and closes the Start menu.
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
if ($before -eq 1) { Check 'without us the edge shows the taskbar, so this test means something' (Touch $spots[2]) }
foreach ($dock in 'left', 'bottom') {
  "hide_taskbar = true`n[dock]`nedge = `"$dock`"" | Set-Content "$data\settings.toml" -Encoding ascii
  Start-Shell $data
  try {
    foreach ($x in $spots) { Check "dock at the ${dock}: the taskbar stays away at $x" (-not (Touch $x)) }
    [Desk]::Keys(0x11, 0x1B); Check "dock at the ${dock}: the Start menu's key still shows it" (Wait-For { Shown })
    [Desk]::Keys(0x11, 0x1B); [void](Wait-For { -not (Shown) }); Start-Sleep -Milliseconds 400
    foreach ($x in $spots[1..2]) { Check "dock at the ${dock}: it stays away after that, too, at $x" (-not (Touch $x)) }
    if ($dock -eq 'bottom') { Go $spots[1] ($high - 1); Check 'the dock has the edge below it' (Wait-For { [S.E]::At($spots[1], $high - 1) -eq 'Dock' }) "it is $([S.E]::At($spots[1], $high - 1))"; Away }
  } finally { Stop-Shell }
  Check "dock at the ${dock}: leaving restores its setting" ([Desk]::Taskbar() -eq $before)
}
if ($before -eq 1) { Check 'after leaving, the edge works again' (Touch $spots[2]) }
Check 'nothing was logged' (-not (Test-Path "$data\logs\shell.log")) (Get-Content "$data\logs\shell.log" -ErrorAction SilentlyContinue)
"$fail failed"
