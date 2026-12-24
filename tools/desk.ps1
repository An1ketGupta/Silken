# Test helpers: read the dock through UI Automation, move the real pointer, take screenshots.
# Dot-source this file. The pointer helpers take over the mouse while they run.
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes,System.Drawing
if (-not ('Desk' -as [type])) { Add-Type -ReferencedAssemblies System.Drawing @'
using System;using System.Drawing;using System.Runtime.InteropServices;using System.Text;
public class Desk{
 [StructLayout(LayoutKind.Sequential)]public struct R{public int l,t,r,b;}
 [StructLayout(LayoutKind.Sequential)]public struct D{public int cb;public IntPtr h;public uint m,e;public R rc;public IntPtr p;}
 [DllImport("user32.dll")]public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
 [DllImport("user32.dll")]public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr v);
 [DllImport("user32.dll")]public static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")]public static extern void mouse_event(uint f,int x,int y,uint d,IntPtr e);
 [DllImport("user32.dll")]public static extern void keybd_event(byte k,byte s,uint f,IntPtr e);
 [DllImport("user32.dll")]public static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll")]public static extern int GetSystemMetrics(int i);
 [DllImport("user32.dll")]public static extern bool SystemParametersInfoW(uint a,uint b,ref R r,uint c);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern int GetWindowText(IntPtr h,StringBuilder s,int n);
 [DllImport("user32.dll")]public static extern uint GetWindowThreadProcessId(IntPtr h,out uint p);
 [DllImport("user32.dll")]public static extern bool IsIconic(IntPtr h);
 [DllImport("shell32.dll")]public static extern IntPtr SHAppBarMessage(uint m,ref D d);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindowW(string c,string t);
 [DllImport("user32.dll")]public static extern bool IsWindowVisible(IntPtr h);
 public static long WaitVisible(string t,int ms){var s=System.Diagnostics.Stopwatch.StartNew();while(s.ElapsedMilliseconds<ms){IntPtr h=FindWindowW("ShellLayer.Surface",t);if(h!=IntPtr.Zero&&IsWindowVisible(h))return s.ElapsedMilliseconds;System.Threading.Thread.Sleep(2);}return -1;}
 public static void Aware(){SetThreadDpiAwarenessContext((IntPtr)(-4));}
 public static long Taskbar(){D d=new D();d.cb=Marshal.SizeOf(d);return (long)SHAppBarMessage(4,ref d);}
 public static string Work(){Aware();R r=new R();SystemParametersInfoW(0x30,0,ref r,0);return r.l+","+r.t+","+r.r+","+r.b;}
 public static string Front(){var s=new StringBuilder(200);IntPtr h=GetForegroundWindow();GetWindowText(h,s,200);return s.ToString();}
 public static uint FrontPid(){uint p;GetWindowThreadProcessId(GetForegroundWindow(),out p);return p;}
 public static void Glide(int x0,int y0,int x,int y,int n){Aware();for(int i=1;i<=n;i++){SetCursorPos(x0+(x-x0)*i/n,y0+(y-y0)*i/n);System.Threading.Thread.Sleep(12);}}
 public static void Click(bool right){mouse_event(right?8u:2u,0,0,0,IntPtr.Zero);System.Threading.Thread.Sleep(40);mouse_event(right?16u:4u,0,0,0,IntPtr.Zero);}
 public static void Button(bool down){mouse_event(down?2u:4u,0,0,0,IntPtr.Zero);}
 public static void Keys(params byte[] k){foreach(var x in k)keybd_event(x,0,0,IntPtr.Zero);System.Threading.Thread.Sleep(30);for(int i=k.Length-1;i>=0;i--)keybd_event(k[i],0,2,IntPtr.Zero);System.Threading.Thread.Sleep(80);}
 public static void Shot(int x,int y,int w,int h,string f){Aware();using(var b=new Bitmap(w,h)){using(var g=Graphics.FromImage(b))g.CopyFromScreen(x,y,0,0,new Size(w,h));b.Save(f);}}
}
'@ }
[Desk]::Aware()
$Root = Split-Path $PSScriptRoot
$Exe = if ($env:SHELL_EXE) { $env:SHELL_EXE } else { "$Root\target\$(if ($env:SHELL_PROFILE) { $env:SHELL_PROFILE } else { 'fast' })\shell-layer.exe" }
function Start-Shell([string]$Data = "$Root\scratch\data") { $script:Shell = Start-Process $Exe "--data `"$Data`"" -PassThru; Start-Sleep -Milliseconds 1800 }
function Stop-Shell { Start-Process $Exe '--quit' -Wait; if (-not $Shell.WaitForExit(3000)) { 'did not exit in time'; Stop-Process -Id $Shell.Id } }
# Buttons and menu items our process exposes, with screen rectangles.
function Get-Controls {
  $c = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ProcessIdProperty, $Shell.Id)
  foreach ($w in [System.Windows.Automation.AutomationElement]::RootElement.FindAll('Children', $c)) {
    foreach ($x in $w.FindAll('Descendants', [System.Windows.Automation.Condition]::TrueCondition)) {
      $r = $x.Current.BoundingRectangle
      [pscustomobject]@{ Window = $w.Current.Name; Type = $x.Current.ControlType.ProgrammaticName -replace 'ControlType\.'; Name = $x.Current.Name; X = [int]($r.X + $r.Width / 2); Y = [int]($r.Y + $r.Height / 2); Rect = "$($r.X),$($r.Y) $($r.Width)x$($r.Height)" }
    }
  }
}
function Get-Usage { $p = Get-Process -Id $Shell.Id; $ws = (Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$($Shell.Id)").WorkingSetPrivate; [pscustomobject]@{ PrivateMB = [math]::Round($ws / 1MB, 1); CommitMB = [math]::Round($p.PrivateMemorySize64 / 1MB, 1); CpuMs = [int]$p.TotalProcessorTime.TotalMilliseconds; Handles = $p.HandleCount } }
