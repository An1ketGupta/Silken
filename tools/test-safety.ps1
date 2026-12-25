# Checks that the desktop is always put back. Briefly changes the taskbar's auto-hide setting, then restores it.
. "$PSScriptRoot\desk.ps1"
Add-Type -Name N -Namespace S -MemberDefinition '[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern uint RegisterWindowMessageW(string s);[DllImport("user32.dll")]public static extern bool PostMessageW(IntPtr h,uint m,IntPtr w,IntPtr l);' -ErrorAction SilentlyContinue
Add-Type -Name T -Namespace S -MemberDefinition '[StructLayout(LayoutKind.Sequential)]public struct D{public int cb;public IntPtr h;public uint m,e;public int l,t,r,b;public IntPtr p;}[DllImport("shell32.dll")]public static extern IntPtr SHAppBarMessage(uint m,ref D d);public static void Set(int v){D d=new D();d.cb=Marshal.SizeOf(d);d.p=(IntPtr)v;SHAppBarMessage(10,ref d);}' -ErrorAction SilentlyContinue
$script:fail = 0
function Check($n, $ok, $d = '') { if ($ok) { "PASS $n" } else { $script:fail++; "FAIL $n $d" } }
$mine = [Desk]::Taskbar(); $work = [Desk]::Work()
$data = "$Root\scratch\safety"; Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $data | Out-Null
'hide_taskbar = true' | Set-Content "$data\settings.toml" -Encoding ascii
try {
  [S.T]::Set(0); Start-Sleep -Milliseconds 600
  Check 'setup: taskbar visible' ([Desk]::Taskbar() -eq 0)
  Start-Shell $data
  Check 'hides the taskbar when asked' ([Desk]::Taskbar() -eq 1)
  Check 'original state is on disk' (Test-Path "$data\restore.toml")
  Stop-Shell
  Check 'normal exit restores it' ([Desk]::Taskbar() -eq 0)
  Check 'and removes the saved state' (-not (Test-Path "$data\restore.toml"))
  Start-Shell $data; Stop-Process -Id $Shell.Id -Force; Start-Sleep -Milliseconds 800
  Check 'after a crash the original is still on disk' (Test-Path "$data\restore.toml")
  Start-Shell $data; Stop-Shell
  Check 'the next normal exit restores it' ([Desk]::Taskbar() -eq 0)
} finally { [S.T]::Set($mine); Start-Sleep -Milliseconds 600 }
Check 'your own taskbar setting is back' ([Desk]::Taskbar() -eq $mine)

$data2 = "$Root\scratch\safety2"
Start-Shell $data2; $held = [Desk]::Work()
Start-Process $Exe "--no-setup --data `"$data2`"" -Wait
Check 'a second copy exits by itself' (@(Get-Process shell-layer).Count -eq 1)
$c = [Desk]::FindWindowW('ShellLayer.Control', $Product)
[void][S.N]::PostMessageW($c, [S.N]::RegisterWindowMessageW('TaskbarCreated'), 0, 0)
# Windows takes 1 to 2 seconds. The space must first go and then return, or a signal that reaches nobody would pass too.
$left = $false; $back = $false; $w = [Diagnostics.Stopwatch]::StartNew()
while (-not $back -and $w.ElapsedMilliseconds -lt 6000) { $now = [Desk]::Work(); if ($now -ne $held) { $left = $true } elseif ($left) { $back = $true }; Start-Sleep -Milliseconds 10 }
Check 'reserves space again when Explorer restarts (simulated)' ($back -and $held -ne $work) "left=$left, now $([Desk]::Work())"
[void][S.N]::PostMessageW($c, 0x7E, 0, 0); [void][S.N]::PostMessageW($c, 0x1A, 0, 0); Start-Sleep -Milliseconds 900
Check 'survives display and theme messages' (-not $Shell.HasExited -and @(Get-Controls).Count -gt 0)
Stop-Shell
'not [ toml' | Set-Content "$data2\settings.toml" -Encoding ascii
Start-Shell $data2; Check 'starts with a damaged settings file' (@(Get-Controls).Count -gt 0); Stop-Shell

# Three crashes in a row. The hidden taskbar is there to see that safe mode puts it back.
$data3 = "$Root\scratch\safety3"; Remove-Item $data3 -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $data3 | Out-Null
'hide_taskbar = true' | Set-Content "$data3\settings.toml" -Encoding ascii
function Settings-Window { [Desk]::FindWindowW('ShellLayer.Surface', "$Product Settings") -ne 0 }
try {
  [S.T]::Set(0); Start-Sleep -Milliseconds 600
  foreach ($how in 'fault', 'panic', 'fault') {
    $script:Shell = Start-Process $Exe "--no-setup --data `"$data3`" --crash $how" -PassThru; $null = $Shell.Handle
    [void]$Shell.WaitForExit(30000); $log = Get-Item "$data3\logs\shell.log" -ErrorAction SilentlyContinue # Written at the moment of the crash.
    $ms = if ($Shell.HasExited -and $log) { [int]($Shell.ExitTime - $log.LastWriteTime).TotalMilliseconds } else { 99999 }
    Check "after a $how it is gone within a second ($ms ms)" ($Shell.HasExited -and $ms -lt 1000)
    Remove-Item "$data3\logs" -Recurse -ErrorAction SilentlyContinue; [void][Desk]::Calm(8000)
  }
  $script:Shell = Start-Process $Exe "--no-setup --data `"$data3`"" -PassThru
  $w = [Diagnostics.Stopwatch]::StartNew(); while (-not (Settings-Window) -and $w.ElapsedMilliseconds -lt 5000) { Start-Sleep -Milliseconds 50 }; Start-Sleep -Milliseconds 800
  Check 'after three crashes only Settings opens' ((Settings-Window) -and -not (Get-Controls | Where-Object Window -in 'Dock', 'Top bar')) ((Get-Controls).Window | Select-Object -Unique)
  Check 'with the taskbar as it was' ([Desk]::Taskbar() -eq 0)
  $r = [System.Windows.Automation.AutomationElement]::FromHandle([Desk]::FindWindowW('ShellLayer.Surface', "$Product Settings")).Current.BoundingRectangle; [Desk]::Shot($r.X, $r.Y, $r.Width, $r.Height, "$Root\scratch\safe-mode.png")
  $b = Get-Controls | Where-Object Name -eq 'Start normally' | Select-Object -First 1
  if ($b) { [Desk]::Glide(960, 900, $b.X, $b.Y, 8); [Desk]::Click($false) }
  $w.Restart(); while (-not ($d = Get-Controls | Where-Object Window -eq 'Dock') -and $w.ElapsedMilliseconds -lt 5000) { Start-Sleep -Milliseconds 80 }
  Check 'and one click brings the rest back' ([bool]$d); [void][Desk]::Calm(8000)
  Check 'with the taskbar hidden again' ([Desk]::Taskbar() -eq 1)
  Stop-Shell
  Start-Shell $data3; Check 'the next start is a normal one' ([bool](Get-Controls | Where-Object Window -eq 'Dock')); Stop-Shell
  Check 'and exiting restores the taskbar' ([Desk]::Taskbar() -eq 0)
} finally { if (-not $Shell.HasExited) { Stop-Process -Id $Shell.Id }; [S.T]::Set($mine); Start-Sleep -Milliseconds 600 }
[void][Desk]::Calm(8000)
Check 'work area is back' ([Desk]::Work() -eq $work) ([Desk]::Work())
"$fail failed"
