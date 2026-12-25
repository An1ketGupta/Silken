# Our wallpaper goes up, follows light and dark, and the user's own comes back. Changes the wallpaper for a few seconds. Doesn't use the mouse.
. "$PSScriptRoot\desk.ps1"
Add-Type -TypeDefinition @'
using System;using System.Runtime.InteropServices;
[ComImport,Guid("B92B56A9-8B55-4E14-9A89-0199BBB6F93B"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IWall{void SetWallpaper([MarshalAs(UnmanagedType.LPWStr)]string m,[MarshalAs(UnmanagedType.LPWStr)]string p);[return:MarshalAs(UnmanagedType.LPWStr)]string GetWallpaper([MarshalAs(UnmanagedType.LPWStr)]string m);
[return:MarshalAs(UnmanagedType.LPWStr)]string GetMonitorDevicePathAt(uint i);uint GetMonitorDevicePathCount();void GetMonitorRECT([MarshalAs(UnmanagedType.LPWStr)]string m,out RC r);void SetBackgroundColor(uint c);uint GetBackgroundColor();
void SetPosition(int p);int GetPosition();void SetSlideshow(IntPtr i);IntPtr GetSlideshow();void SetSlideshowOptions(int o,uint t);void GetSlideshowOptions(out int o,out uint t);void AdvanceSlideshow(string m,int d);int GetStatus();}
[StructLayout(LayoutKind.Sequential)]public struct RC{public int l,t,r,b;}
[ComImport,Guid("C2CF3110-460E-4fc1-B9D0-8A1C0C9CC4BD")]public class WallClass{}
public static class Walls{static IWall W(){return (IWall)new WallClass();}static string M(){return W().GetMonitorDevicePathAt(0);}
public static string Get(){return W().GetWallpaper(M());}public static int Place(){return W().GetPosition();}public static int Status(){return W().GetStatus();}public static void Set(string p,int at){var w=W();w.SetPosition(at);w.SetWallpaper(M(),p);}}
'@
$script:fail = 0
function Check($n, $ok, $d = '') { if ($ok) { "PASS $n" } else { $script:fail++; "FAIL $n $d" } }
function Wait-For([scriptblock]$t, [int]$ms = 6000) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.ElapsedMilliseconds -lt $ms) { if (& $t) { return $true }; Start-Sleep -Milliseconds 80 }; $false }
$mine, $place = [Walls]::Get(), [Walls]::Place()
if ([Walls]::Status() -band 2 -or $mine -match 'IrisService|ContentDeliveryManager') { 'SKIPPED: this PC shows a slideshow or Windows Spotlight, which can not be put back'; return }
if ($mine -and -not (Test-Path $mine)) { 'SKIPPED: the file of the current wallpaper is gone, so this test could not put it back'; return }
$data = "$Root\scratch\test-wallpaper"; Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $data | Out-Null
function Want($mode, $on) { [IO.File]::WriteAllText("$data\settings.toml", "welcomed = true`nmode = `"$mode`"`nwallpaper = $on`n") }
try {
  Want 'light' 'true'; Start-Shell $data
  Check 'our wallpaper goes up' (Wait-For { [Walls]::Get() -like '*wallpaper-light.jpg' }) ([Walls]::Get())
  [Desk]::Shot(0, 0, 1920, 1080, "$Root\scratch\wallpaper-light.png")
  Stop-Shell; Check 'exiting puts yours back' ([Walls]::Get() -eq $mine -and [Walls]::Place() -eq $place) ([Walls]::Get())
  Want 'dark' 'true'; Start-Shell $data
  Check 'dark has its own' (Wait-For { [Walls]::Get() -like '*wallpaper-dark.jpg' }) ([Walls]::Get())
  [Desk]::Shot(0, 0, 1920, 1080, "$Root\scratch\wallpaper-dark.png")
  Stop-Process -Id $Shell.Id -Force; Start-Sleep -Milliseconds 500; Want 'dark' 'false'
  Start-Shell $data; Check 'after a crash the next start puts yours back' (Wait-For { [Walls]::Get() -eq $mine }) ([Walls]::Get()); Stop-Shell
  # Someone picks another wallpaper while ours is up.
  Want 'light' 'true'; Start-Shell $data; [void](Wait-For { [Walls]::Get() -like '*wallpaper-light.jpg' })
  $other = "$data\another.jpg"; Copy-Item "$data\wallpaper-dark.jpg" $other; [Walls]::Set($other, $place); Start-Sleep -Milliseconds 500
  Stop-Shell; Check 'a wallpaper chosen meanwhile is left alone' ([Walls]::Get() -eq $other) ([Walls]::Get())
} finally { if ($Shell -and -not $Shell.HasExited) { Stop-Process -Id $Shell.Id }; if ([Walls]::Get() -ne $mine -or [Walls]::Place() -ne $place) { [Walls]::Set($mine, $place) } }
Check 'your wallpaper is back' ([Walls]::Get() -eq $mine -and [Walls]::Place() -eq $place) ([Walls]::Get())
Check 'nothing was logged' (-not (Test-Path "$data\logs\shell.log")) (Get-Content "$data\logs\shell.log" -ErrorAction SilentlyContinue)
"$fail failed"
