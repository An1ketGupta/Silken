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
 [DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out R r);
 [DllImport("user32.dll")]public static extern bool IsIconic(IntPtr h);
 [DllImport("shell32.dll")]public static extern IntPtr SHAppBarMessage(uint m,ref D d);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindowW(string c,string t);
 [DllImport("user32.dll")]public static extern bool IsWindowVisible(IntPtr h);
 public static long WaitVisible(string t,int ms){var s=System.Diagnostics.Stopwatch.StartNew();while(s.ElapsedMilliseconds<ms){IntPtr h=FindWindowW("ShellLayer.Surface",t);if(h!=IntPtr.Zero&&IsWindowVisible(h))return s.ElapsedMilliseconds;System.Threading.Thread.Sleep(2);}return -1;}
 [DllImport("user32.dll")]static extern IntPtr SendMessageTimeoutW(IntPtr h,uint m,IntPtr w,IntPtr l,uint f,uint ms,out IntPtr r);
 // Changing reserved screen space makes Windows freeze every window for about half a second. Wait until 700 ms pass without that.
 public static bool Calm(int ms){var s=System.Diagnostics.Stopwatch.StartNew();long good=0;while(s.ElapsedMilliseconds<ms){long a=s.ElapsedMilliseconds;IntPtr r;SendMessageTimeoutW(FindWindowW("Progman",null),0,IntPtr.Zero,IntPtr.Zero,0,3000,out r);if(s.ElapsedMilliseconds-a>30)good=s.ElapsedMilliseconds;if(s.ElapsedMilliseconds-good>700)return true;System.Threading.Thread.Sleep(5);}return false;}
 public static void Aware(){SetThreadDpiAwarenessContext((IntPtr)(-4));}
 public static long Taskbar(){D d=new D();d.cb=Marshal.SizeOf(d);return (long)SHAppBarMessage(4,ref d);}
 public static string Work(){Aware();R r=new R();SystemParametersInfoW(0x30,0,ref r,0);return r.l+","+r.t+","+r.r+","+r.b;}
 public static string Front(){var s=new StringBuilder(200);IntPtr h=GetForegroundWindow();GetWindowText(h,s,200);return s.ToString();}
 public static uint FrontPid(){uint p;GetWindowThreadProcessId(GetForegroundWindow(),out p);return p;}
 [StructLayout(LayoutKind.Sequential)]public struct P2{public int x,y;}
 [StructLayout(LayoutKind.Sequential)]public struct LI{public uint cb,t;}
 [DllImport("user32.dll")]public static extern bool GetCursorPos(out P2 p);
 [DllImport("user32.dll")]public static extern bool GetLastInputInfo(ref LI i);
 public static double IdleSeconds(){var i=new LI();i.cb=8;GetLastInputInfo(ref i);return unchecked((uint)Environment.TickCount-i.t)/1000.0;}
 static int mx=-1,my=-1,px=-1,py=-1,ax=-1,ay=-1;public static int Slips=0;static bool stopped=false;static int ours=0;static bool begun=false;
 // Our own clicks and keys count as input to Windows, so remember when they happened.
 static void Ours(){ours=Environment.TickCount;begun=true;}
 // The app presses a key of its own to bring Start to the front, and logs when. Only an input at that very moment is the app's. Any other still counts as a person's.
 public static void App(int at){var i=new LI();i.cb=8;GetLastInputInfo(ref i);if(!stopped&&Math.Abs(unchecked((int)i.t-at))<=32)ours=unchecked((int)i.t);}
 static uint Last(){var i=new LI();i.cb=8;GetLastInputInfo(ref i);return i.t;}static uint first=Last();
 // Whether Windows has had input that isn't ours. Before our first click that means any at all since this file was loaded.
 static bool Typed(){return begun?unchecked((int)Last()-ours)>50:Last()!=first;}
 // Once a person moves the mouse, nothing more is clicked, typed or moved.
 // Sometimes the pointer slips back to exactly our previous step by itself. Only then, and only if Windows has had no input but ours, it is put back.
 static bool PutBack(P2 p){if(stopped||px<0||p.x!=px||p.y!=py||Typed())return false;SetCursorPos(mx,my);System.Threading.Thread.Sleep(12);P2 q;GetCursorPos(out q);if(q.x!=mx||q.y!=my||Typed())return false;Slips++;return true;}
 // Sometimes Windows still tells the step before, right after the pointer was moved. Only if it is exactly where we last sent it, and Windows has had no input but ours, was it us.
 static bool Arrived(P2 p){if(stopped||ax<0||p.x!=ax||p.y!=ay||Typed())return false;mx=ax;my=ay;return true;}
 // The last input is measured before the button is released, because the release counts as input too.
 static void Mine(){Aware();P2 p;GetCursorPos(out p);bool moved=mx>=0&&(Math.Abs(p.x-mx)>3||Math.Abs(p.y-my)>3);if(stopped||(moved&&!Arrived(p)&&!PutBack(p))||Typed()){double idle=IdleSeconds(),own=unchecked(Environment.TickCount-ours)/1000.0;if(!stopped)mouse_event(4u,0,0,0,IntPtr.Zero);stopped=true;throw new Exception(string.Format("STOPPED: someone else used the mouse or keyboard (pointer expected {0},{1}, found {2},{3}, last input {4:0.00} s ago, the test's own {5})",mx,my,p.x,p.y,idle,begun?own.ToString("0.00")+" s ago":"none"));}}
 public static void Glide(int x0,int y0,int x,int y,int n){if(x<=0&&y<=0)throw new Exception("NOT FOUND: there is nothing to point at. Only this test ends");Mine();for(int i=1;i<=n;i++){if(i>1)Mine();ax=x0+(x-x0)*i/n;ay=y0+(y-y0)*i/n;SetCursorPos(ax,ay);P2 q;GetCursorPos(out q);px=mx;py=my;mx=q.x;my=q.y;System.Threading.Thread.Sleep(12);}}
 public static void Click(bool right){Mine();mouse_event(right?8u:2u,0,0,0,IntPtr.Zero);System.Threading.Thread.Sleep(40);mouse_event(right?16u:4u,0,0,0,IntPtr.Zero);Ours();}
 public static void Button(bool down){if(down)Mine();mouse_event(down?2u:4u,0,0,0,IntPtr.Zero);Ours();}
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern int GetClassNameW(IntPtr h,StringBuilder s,int n);
 // Turns the wheel by so many notches. Down is negative.
 public static void Wheel(int by){Mine();mouse_event(0x800u,0,0,unchecked((uint)(by*120)),IntPtr.Zero);Ours();}
 // A key on its own, other than mute, is only ever meant for our windows. If another app came to the front, it must not get it.
 static void ForUs(byte[] k){if(k.Length>1||k[0]==0xAD)return;var s=new StringBuilder(100);GetClassNameW(GetForegroundWindow(),s,100);if(s.ToString()!="ShellLayer.Surface"){stopped=true;throw new Exception("STOPPED: someone else's window came to the front");}}
 // Esc for a Windows panel, such as Quick Settings, that a test has just opened.
 public static void EscPanel(){Mine();string n="";try{n=System.Diagnostics.Process.GetProcessById((int)FrontPid()).ProcessName;}catch{}if(Array.IndexOf(new[]{"ShellExperienceHost","ShellHost","explorer","StartMenuExperienceHost"},n)<0){stopped=true;throw new Exception("STOPPED: someone else's window came to the front ("+n+")");}Tap(0x1B);}
 static void Tap(byte k){keybd_event(k,0,0,IntPtr.Zero);System.Threading.Thread.Sleep(30);keybd_event(k,0,2,IntPtr.Zero);Ours();System.Threading.Thread.Sleep(80);}
 // Holds Alt down or lets it go. Whoever holds it must let it go in a finally, or the user's keyboard is left with it.
 public static void Alt(bool down){if(down)Mine();keybd_event(0x12,0,down?0u:2u,IntPtr.Zero);Ours();}
 // Presses a key while Alt is held. Together they are a shortcut, so no app gets them.
 public static void WithAlt(byte k){Mine();Tap(k);}
 public static void Keys(params byte[] k){Mine();ForUs(k);foreach(var x in k)keybd_event(x,0,0,IntPtr.Zero);System.Threading.Thread.Sleep(30);for(int i=k.Length-1;i>=0;i--)keybd_event(k[i],0,2,IntPtr.Zero);Ours();System.Threading.Thread.Sleep(80);}
 // Presses the Windows key by itself and lets it go, like a person, and returns the most pixels of the taskbar that were on the screen in the next 700 ms.
 public static int WinKey(){Mine();Aware();IntPtr t=FindWindowW("Shell_TrayWnd",null);int high=GetSystemMetrics(1),most=0;var s=System.Diagnostics.Stopwatch.StartNew();bool up=false;keybd_event(0x5B,0,0,IntPtr.Zero);try{while(s.ElapsedMilliseconds<700){if(!up&&s.ElapsedMilliseconds>=80){keybd_event(0x5B,0,2,IntPtr.Zero);up=true;Ours();}R r;GetWindowRect(t,out r);most=Math.Max(most,high-r.t);System.Threading.Thread.Sleep(1);}}finally{if(!up){keybd_event(0x5B,0,2,IntPtr.Zero);Ours();}}return most;}
 // Presses keys and returns how many milliseconds later a window of ours is visible, or -1.
 public static long Opens(string t,params byte[] k){Mine();var s=System.Diagnostics.Stopwatch.StartNew();foreach(var x in k)keybd_event(x,0,0,IntPtr.Zero);long at=WaitVisible(t,2000);if(at>=0)at=s.ElapsedMilliseconds;for(int i=k.Length-1;i>=0;i--)keybd_event(k[i],0,2,IntPtr.Zero);Ours();System.Threading.Thread.Sleep(80);return at;}
 public static void Shot(int x,int y,int w,int h,string f){Aware();using(var b=new Bitmap(w,h)){using(var g=Graphics.FromImage(b))g.CopyFromScreen(x,y,0,0,new Size(w,h));b.Save(f);}}
}
'@ }
[Desk]::Aware()
# Moving the pointer doesn't count as using the PC, so the screens could turn off during a test. Windows then hardly draws anything. Ends with this process.
Add-Type -Name Awake -Namespace S -MemberDefinition '[DllImport("kernel32.dll")]public static extern uint SetThreadExecutionState(uint f);' -ErrorAction SilentlyContinue
[void][S.Awake]::SetThreadExecutionState(2147483651L)
# An abort must end the whole test, not just one line.
$ErrorActionPreference = 'Stop'
# Never take over the screen while someone is in a call or using the PC.
function Test-InCall {
  foreach ($k in 'microphone', 'webcam', 'graphicsCaptureProgrammatic', 'graphicsCaptureWithoutBorder') {
    foreach ($a in Get-ChildItem "HKCU:\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\$k" -Recurse -ErrorAction SilentlyContinue) {
      $v = Get-ItemProperty $a.PSPath; if ($v.LastUsedTimeStart -and $v.LastUsedTimeStop -eq 0) { return $true }
    }
  }
  $false
}
if (-not $global:DeskReady) {
  if (Test-InCall) { throw 'NOT STARTED: the microphone, camera or screen sharing is in use' }
  if ([Desk]::IdleSeconds() -lt 20) { throw 'NOT STARTED: the PC is in use. Leave it alone for 20 seconds first' }
  $global:DeskReady = $true
}
[void][Desk]::Calm(8000) # The test before this one may have just closed the app.
$Root = Split-Path $PSScriptRoot
$Product = [regex]::Match([IO.File]::ReadAllText("$Root\product.toml"), '(?m)^name = "(.+)"').Groups[1].Value # What our windows are called
$Exe = if ($env:SHELL_EXE) { $env:SHELL_EXE } else { "$Root\target\$(if ($env:SHELL_PROFILE) { $env:SHELL_PROFILE } else { 'fast' })\shell-layer.exe" }
# The bar hides itself unless its settings say otherwise. For the tests it stays, unless they ask for -Hiding or bring a [bar] of their own.
function Start-Shell([string]$Data = "$Root\scratch\data", [switch]$Hiding) {
  $set = "$Data\settings.toml"; $has = if (Test-Path $set) { [IO.File]::ReadAllText($set) } else { '' }
  if (-not $Hiding -and $has -notmatch '(?m)^\[bar\]' -and $has -notmatch '^not \[') { [void](New-Item -ItemType Directory -Force $Data); [IO.File]::WriteAllText($set, "$has`n[bar]`nhide = false`n") }
  $script:Shell = Start-Process $Exe "--no-setup --data `"$Data`"" -PassThru; [void][Desk]::WaitVisible('Dock picture', 5000); Start-Sleep -Milliseconds 300; [void][Desk]::Calm(8000)
}
function Stop-Shell { if ([Desk]::Slips) { "NOTE: the pointer slipped back a step by itself $([Desk]::Slips) times so far, and was put back" }; Start-Process $Exe '--quit' -Wait; if (-not $Shell.WaitForExit(3000)) { 'did not exit in time'; Stop-Process -Id $Shell.Id } }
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
# Call after pressing a Windows shortcut that ours answers. The app must run with --timing.
function Know-App([string]$Data) { Start-Sleep -Milliseconds 250; $l = Get-Content "$Data\logs\shell.log" -ErrorAction SilentlyContinue | Where-Object { $_ -match 'asked for the front at (\d+)' } | Select-Object -Last 1; if ($l -match 'at (\d+)$') { [Desk]::App([BitConverter]::ToInt32([BitConverter]::GetBytes([uint32]$Matches[1]), 0)) } }
function Get-Usage { $p = Get-Process -Id $Shell.Id; $ws = (Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$($Shell.Id)").WorkingSetPrivate; [pscustomobject]@{ PrivateMB = [math]::Round($ws / 1MB, 1); CommitMB = [math]::Round($p.PrivateMemorySize64 / 1MB, 1); CpuMs = [int]$p.TotalProcessorTime.TotalMilliseconds; Handles = $p.HandleCount } }
