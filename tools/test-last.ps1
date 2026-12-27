# Minimising or closing the last open window must not bring the hidden Windows taskbar up.
# Minimises your windows, uses the mouse on a window of its own for about half a minute, and puts yours back.
# -Running tests the copy that is running now, instead of starting the build.
param([switch]$Running)
. "$PSScriptRoot\desk.ps1"
$script:fail = 0
function Check($n, $ok, $d = '') { if ($ok) { "PASS $n" } else { $script:fail++; "FAIL $n $d" } }
function Wait-For([scriptblock]$t, [int]$ms = 2500) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.ElapsedMilliseconds -lt $ms) { if (& $t) { return $true }; Start-Sleep -Milliseconds 40 }; $false }
if (-not ('Last' -as [type])) { Add-Type @'
using System;using System.Collections.Generic;using System.Diagnostics;using System.Runtime.InteropServices;using System.Text;using System.Threading;
public static class Last{
 public struct R{public int l,t,r,b;}public struct Pt{public int x,y;}
 public struct Pl{public int length,flags,show;public Pt min,max;public R normal;}
 delegate bool Each(IntPtr h,IntPtr l);
 [DllImport("user32.dll")]static extern bool EnumWindows(Each e,IntPtr l);
 [DllImport("user32.dll")]static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")]static extern bool IsWindow(IntPtr h);
 [DllImport("user32.dll")]public static extern bool IsIconic(IntPtr h);
 [DllImport("user32.dll")]public static extern bool ShowWindowAsync(IntPtr h,int n);
 [DllImport("user32.dll")]static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")]static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll")]static extern IntPtr GetShellWindow();
 [DllImport("user32.dll")]static extern IntPtr GetWindow(IntPtr h,uint c);
 [DllImport("user32.dll")]static extern int GetWindowLongW(IntPtr h,int i);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern int GetWindowTextLengthW(IntPtr h);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern int GetClassNameW(IntPtr h,StringBuilder s,int n);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern IntPtr FindWindowW(string c,string t);
 [DllImport("user32.dll")]static extern bool GetWindowRect(IntPtr h,out R r);
 [DllImport("user32.dll")]static extern uint GetWindowThreadProcessId(IntPtr h,out uint p);
 [DllImport("user32.dll")]static extern bool GetWindowPlacement(IntPtr h,ref Pl p);
 [DllImport("user32.dll")]static extern bool SetWindowPlacement(IntPtr h,ref Pl p);
 [DllImport("user32.dll")]static extern int GetSystemMetrics(int i);
 [DllImport("user32.dll")]static extern IntPtr SetThreadDpiAwarenessContext(IntPtr v);
 [DllImport("dwmapi.dll")]static extern int DwmGetWindowAttribute(IntPtr h,int a,out int v,int n);
 // Open windows, the one in front first.
 public static List<IntPtr> Open(){var all=new List<IntPtr>();EnumWindows((h,l)=>{int c,ex=GetWindowLongW(h,-20);if(IsWindowVisible(h)&&!IsIconic(h)&&h!=GetShellWindow()&&GetWindowTextLengthW(h)>0&&GetWindow(h,4)==IntPtr.Zero&&(ex&0x8000080)==0&&(DwmGetWindowAttribute(h,14,out c,4)!=0||c==0))all.Add(h);return true;},IntPtr.Zero);return all;}
 static List<KeyValuePair<IntPtr,Pl>> kept=new List<KeyValuePair<IntPtr,Pl>>();
 public static int Away(){foreach(var h in Open()){var p=new Pl();p.length=Marshal.SizeOf(p);GetWindowPlacement(h,ref p);kept.Add(new KeyValuePair<IntPtr,Pl>(h,p));ShowWindowAsync(h,7);}return kept.Count;}
 public static void Back(){for(int i=kept.Count-1;i>=0;i--){var p=kept[i].Value;if(IsWindow(kept[i].Key)){SetWindowPlacement(kept[i].Key,ref p);SetForegroundWindow(kept[i].Key);}}kept.Clear();}
 static string Kind(uint ours){IntPtr h=GetForegroundWindow();if(h==IntPtr.Zero)return "nothing";uint p;GetWindowThreadProcessId(h,out p);var s=new StringBuilder(99);GetClassNameW(h,s,99);return p==ours?"ours":s.ToString().StartsWith("WindowsForms")?"window":s.ToString();}
 public static int Top(){SetThreadDpiAwarenessContext((IntPtr)(-4));R r;GetWindowRect(FindWindowW("Shell_TrayWnd",null),out r);return GetSystemMetrics(1)-r.t;}
 // Watches the taskbar and who is in front, until Stop.
 static Thread run;static volatile bool on;public static int Most;public static long Up;public static string Said;
 public static void Watch(uint ours){Most=0;Up=0;Said="";on=true;run=new Thread(()=>{SetThreadDpiAwarenessContext((IntPtr)(-4));IntPtr t=FindWindowW("Shell_TrayWnd",null);int high=GetSystemMetrics(1);var w=Stopwatch.StartNew();string was="";long last=0;bool shown=false;
  while(on){R r;GetWindowRect(t,out r);int px=high-r.t;string k=Kind(ours);long now=w.ElapsedMilliseconds;if(px>4)Up+=now-last;last=now;Most=Math.Max(Most,px);if(k!=was){Said+=now+" "+k+"; ";was=k;}if((px>4)!=shown){shown=px>4;Said+=now+(shown?" TASKBAR UP; ":" taskbar gone; ");}Thread.Sleep(1);}});run.Start();}
 public static void Stop(){on=false;run.Join();}
}
'@ }
$data = "$Root\scratch\test-last"
# The test window, and its own buttons at the top right.
function Open-Window($title = 'Last window', $more = '') { $script:Win = Start-Process "$PSHOME\powershell.exe" "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$PSScriptRoot\window.ps1`" -Titles `"$title`" -Seconds 40 $more" -PassThru; Wait-For { $script:H = [Desk]::FindWindowW([NullString]::Value, $title); $H -ne [IntPtr]::Zero -and [Desk]::IsWindowVisible($H) } 8000 }
# Each of the three is 46 wide, inside an invisible border of 8. The window is 500 wide before scaling.
function Title-Button($n) { $r = New-Object Desk+R; [void][Desk]::GetWindowRect($H, [ref]$r); $s = ($r.r - $r.l) / 500; [int]($r.r - (8 + 46 * $n - 23) * $s), [int]($r.t + 16 * $s) }
$script:at = @([int]([Desk]::GetSystemMetrics(0) / 2), [int]([Desk]::GetSystemMetrics(1) / 2))
function Go($x, $y) { [Desk]::Glide($at[0], $at[1], $x, $y, 12); $script:at = @($x, $y) }
# Does one thing to the last window and says what the taskbar did in the next moments.
function Try-It($what, [scriptblock]$do, [scriptblock]$done) {
  [void](Wait-For { [Last]::Top() -le 4 } 4000)
  [Last]::Watch([uint32]$Shell.Id); try { & $do; $ok = Wait-For $done; Start-Sleep -Milliseconds 1200 } finally { [Last]::Stop() }
  Check "${what}: it happened" $ok
  Check "${what}: the taskbar stays away" ([Last]::Most -le 4) "$([Last]::Most) px for $([Last]::Up) ms"
  $went = Wait-For { [Last]::Top() -le 4 } 4000; "     $([Last]::Said)$(if (-not $went) { 'STILL UP 5 seconds later' })"
}
if ($Running) { $script:Shell = Get-Process shell-layer | Select-Object -First 1 } else { New-Item -ItemType Directory $data -Force | Out-Null; Remove-Item "$data\*" -Recurse -Force; "hide_taskbar = true" | Set-Content "$data\settings.toml" -Encoding ascii; Start-Shell $data }
try {
  Check 'the taskbar is away to begin with' (Wait-For { [Last]::Top() -le 4 } 3000) "$([Last]::Top()) px"
  "     $([Last]::Away()) windows put away"; Start-Sleep -Milliseconds 600; $left = [Last]::Open().Count
  if ($left) { "NOTE: $left windows would not go, so Windows has somewhere else to go" }
  Check 'the test window opens' (Open-Window); Start-Sleep -Milliseconds 500
  $x, $y = Title-Button 3; Go ($x - 200) $y; [Desk]::Click($false); Start-Sleep -Milliseconds 400
  $x, $y = Title-Button 3; Go $x $y; Try-It 'minimised from its title' { [Desk]::Click($false) } { [Desk]::IsIconic($H) }
  $icon = Get-Controls | Where-Object { $_.Window -eq 'Dock' -and $_.Name -like '*PowerShell*' } | Select-Object -First 1
  if ($icon) {
    Go $icon.X $icon.Y; [Desk]::Click($false); Check 'the dock brings it back' (Wait-For { -not [Desk]::IsIconic($H) -and [Desk]::GetForegroundWindow() -eq $H }); Start-Sleep -Milliseconds 500
    Try-It 'minimised from the dock' { [Desk]::Click($false) } { [Desk]::IsIconic($H) }
    # While the taskbar is up, the dock is elsewhere.
    [void](Wait-For { [Last]::Top() -le 4 } 4000); Start-Sleep -Milliseconds 600; [Desk]::Click($false); Check 'and once more' (Wait-For { -not [Desk]::IsIconic($H) }); Start-Sleep -Milliseconds 500
  } else { $script:fail++; 'FAIL the dock has no icon for the test window' }
  $x, $y = Title-Button 1; Go $x $y; Try-It 'closed from its title' { [Desk]::Click($false) } { -not [Desk]::IsWindowVisible($H) }
  # A fullscreen app has the whole screen, so our strip isn't at the edge then.
  foreach ($how in 'minimised', 'closed') {
    if (-not $Win.HasExited) { [void]$Win.WaitForExit(2000) }
    Check "fullscreen: a window opens to be $how" ((Open-Window "Full window $how" '-Fullscreen') -and (Wait-For { [Desk]::GetForegroundWindow() -eq $H })); Start-Sleep -Milliseconds 1200
    if ($how -eq 'minimised') { Try-It 'fullscreen, minimised' { [void][Last]::ShowWindowAsync($H, 6) } { [Desk]::IsIconic($H) }; Stop-Process -Id $Win.Id }
    else { Try-It 'fullscreen, closed with Alt+F4' { [Desk]::Keys(0x12, 0x73) } { -not [Desk]::IsWindowVisible($H) } }
  }
} finally {
  if ($Win -and -not $Win.HasExited) { Stop-Process -Id $Win.Id }
  [Last]::Back(); if (-not $Running) { Stop-Shell }
}
"$fail failed"
