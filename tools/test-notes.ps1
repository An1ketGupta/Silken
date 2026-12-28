# Drives notifications from the bar's icon and from the card that comes by itself, and the tiles of the Control Center. Takes over
# the mouse for about a minute. Runs beside your own copy, under another name, and leaves that alone.
# Sends itself silent notifications as an app of its own, hears the answers, and removes both. Never looks at, prints or presses yours,
# and doesn't change "Do not disturb". The first picture shows only its own notification.
$env:SHELL_COPY = 'test'
. "$PSScriptRoot\desk.ps1"
$data = "$Root\scratch\test-notes"; Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $data -Force | Out-Null
$script:fail = 0
function Check($n, $ok, $d = '') { if ($ok) { "PASS $n" } else { $script:fail++; "FAIL $n $d" } }
function Wait-For([scriptblock]$t, [int]$ms = 4000) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.ElapsedMilliseconds -lt $ms) { try { if (& $t) { $script:took = $w.ElapsedMilliseconds; return $true } } catch { }; Start-Sleep -Milliseconds 40 }; $false }
function Find($like, $win) { Get-Controls | Where-Object { $_.Name -like $like -and $_.Window -eq $win } | Select-Object -First 1 }
$script:at = @(960, 500)
function Go($x, $y) { [Desk]::Glide($at[0], $at[1], $x, $y, 12); $script:at = @($x, $y); Start-Sleep -Milliseconds 150 }
function Click-On($like, $win) { if (-not (Wait-For { Find $like $win })) { throw "STOPPED: no '$like' in $win" }; Start-Sleep -Milliseconds 350; $c = Find $like $win; Go $c.X $c.Y; [Desk]::Click($false); Start-Sleep -Milliseconds 250 }
# Another copy may have a bar at the same place, so ours isn't clicked but asked.
$AE = [System.Windows.Automation.AutomationElement]
function Press-Bar($like) {
  $p = New-Object System.Windows.Automation.PropertyCondition($AE::ProcessIdProperty, $Shell.Id)
  foreach ($w in $AE::RootElement.FindAll('Children', $p)) { if ($w.Current.Name -eq 'Top bar') { foreach ($x in $w.FindAll('Descendants', [System.Windows.Automation.Condition]::TrueCondition)) { if ($x.Current.Name -like $like) { $x.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); return } } } }
  throw "STOPPED: no '$like' on the bar"
}
function Write-It([string]$s) { foreach ($c in $s.ToUpper().ToCharArray()) { [Desk]::Keys([byte][char]$c) } }

# The app that the notifications come from.
Add-Type @'
using System;using System.Collections.Concurrent;using System.Runtime.InteropServices;using System.Threading;
[StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)]public struct Given{[MarshalAs(UnmanagedType.LPWStr)]public string Key;[MarshalAs(UnmanagedType.LPWStr)]public string Value;}
[ComImport,Guid("53E31837-6600-4A81-9395-75CFFE746F94"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IHear{void Activate([MarshalAs(UnmanagedType.LPWStr)]string app,[MarshalAs(UnmanagedType.LPWStr)]string arguments,[MarshalAs(UnmanagedType.LPArray,SizeParamIndex=3)]Given[] data,uint n);}
[ComVisible(true),Guid("5D9A3A0E-6D0B-4E5E-9A51-3F3F1C0A7B23"),ClassInterface(ClassInterfaceType.None)]
public class Hear:IHear{
 public static ConcurrentQueue<string> Heard=new ConcurrentQueue<string>();
 public void Activate(string app,string arguments,Given[] data,uint n){string s=arguments;if(data!=null)foreach(var d in data)s+="|"+d.Key+"="+d.Value;Heard.Enqueue(s);}
 public static void Start(){var ready=new ManualResetEvent(false);var t=new Thread(()=>{new RegistrationServices().RegisterTypeForComClients(typeof(Hear),RegistrationClassContext.LocalServer,RegistrationConnectionType.MultipleUse);ready.Set();Thread.Sleep(Timeout.Infinite);});t.SetApartmentState(ApartmentState.MTA);t.IsBackground=true;t.Start();ready.WaitOne(5000);}
}
'@
$app = 'ShellLayer.Probe'; $key = "HKCU:\Software\Classes\AppUserModelId\$app"
$tm = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]; [void][Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom, ContentType = WindowsRuntime]; [void][Windows.UI.Notifications.ToastNotification, Windows.UI.Notifications, ContentType = WindowsRuntime]
function Send-One($title) {
  $xml = [Windows.Data.Xml.Dom.XmlDocument]::new()
  $xml.LoadXml("<toast launch=`"open`"><visual><binding template=`"ToastGeneric`"><text>$title</text><text>The ferry leaves at nine</text></binding></visual><actions><input id=`"box`" type=`"text`" placeHolderContent=`"Write a message`"/><action content=`"Send`" arguments=`"reply`" activationType=`"background`" hint-inputId=`"box`"/><action content=`"Mark as read`" arguments=`"read`" activationType=`"background`"/></actions><audio silent=`"true`"/></toast>")
  # Windows' own doesn't pop up, whatever its settings are.
  $t = [Windows.UI.Notifications.ToastNotification]::new($xml); $t.ExpirationTime = [DateTimeOffset]::Now.AddSeconds(90); $t.SuppressPopup = $true; $tm::CreateToastNotifier($app).Show($t)
}
# The bar says how many there are, yours included.
function Many { if ("$((Find '*notification*' 'Top bar').Name)" -match '^(\d+)') { [int]$Matches[1] } else { 0 } }
function Hears { $s = $null; if (Wait-For { [Hear]::Heard.TryDequeue([ref]$s) } 5000) { $s } }
function Settings($pop) { [IO.File]::WriteAllText("$data\settings.toml", "[bar]`nhide = false`n[dock]`nenabled = false`n[launcher]`nenabled = false`n[start]`nenabled = false`n[overview]`nenabled = false`n[notch]`nenabled = false`n[control_center]`nnotifications = true`npop = `"$pop`"`n") }
$pop = 'New notification'; $list = 'Notifications'; $cc = 'Control Center'

[void](New-Item $key -Force); Set-ItemProperty $key DisplayName 'Shell test app'; Set-ItemProperty $key CustomActivator '{5D9A3A0E-6D0B-4E5E-9A51-3F3F1C0A7B23}'; [Hear]::Start()
try {
  # As at first: it follows "Do not disturb".
  Settings 'calm'; Start-Shell $data
  $mode = $tm::GetDefault().NotificationMode; "Do not disturb is $(if ("$mode" -eq 'Unrestricted') { 'off' } else { 'on' })"
  Start-Sleep -Milliseconds 1500; $many = Many; Send-One 'Shell test one'
  Check 'the bar shows it soon' (Wait-For { (Many) -eq $many + 1 } 5000); "     after $took ms"
  if ("$mode" -eq 'Unrestricted') { Check 'it pops up' (Wait-For { Find '*Shell test one*' $pop } 2000) } else { Check 'it stays quiet while the user is' (-not (Wait-For { Find '*' $pop } 2000)) }
  Press-Bar '*notification*'; Check 'the icon opens the list, without the calendar' ((Wait-For { Find 'Reply, Shell test one' $list }) -and -not (Find 'Next month' $list))
  Check "with the app's own button" ([bool](Find 'Mark as read, Shell test one' $list))
  Click-On 'Reply, Shell test one' $list; Check 'Reply shows a text field' (Wait-For { Find 'Answer to Shell test one' $list })
  Write-It 'hello'; [Desk]::Keys(0x0D); $h = Hears; Check 'the app hears the answer' ($h -eq 'reply|box=hello') $h
  Check 'and the notification is done with' (Wait-For { -not (Find '*Shell test one*' $list) })
  [Desk]::Keys(0x1B); Check 'Esc closes the list' (Wait-For { -not (Get-Controls | Where-Object Window -eq $list) })
  Stop-Shell

  # As chosen in Settings, so it also comes while "Do not disturb" is on.
  Settings 'always'; Start-Shell $data; Start-Sleep -Milliseconds 1500
  $front = [Desk]::Front(); $h0 = [Desk]::GetForegroundWindow(); Send-One 'Shell test two'
  Check 'it pops up at the top' (Wait-For { Find 'Reply, Shell test two' $pop } 5000); "     after $took ms"
  $r = (Find 'Dismiss Shell test two' $pop); Check 'at the right, below the bar' ($r.Y -lt 250 -and $r.X -gt [Desk]::GetSystemMetrics(0) * 0.8) "$($r.X), $($r.Y)"
  Check 'without taking the keyboard' ([Desk]::GetForegroundWindow() -eq $h0)
  Start-Sleep -Milliseconds 500; [Desk]::Shot([Desk]::GetSystemMetrics(0) - 640, 0, 640, 260, "$Root\scratch\notes-pop.png")
  Click-On 'Reply, Shell test two' $pop; [void](Wait-For { Find 'Answer to Shell test two' $pop }); Write-It 'nine'
  Start-Sleep -Milliseconds 300; [Desk]::Shot([Desk]::GetSystemMetrics(0) - 640, 0, 640, 260, "$Root\scratch\notes-reply.png")
  [Desk]::Keys(0x0D); $h = Hears; Check 'an answer from there arrives' ($h -eq 'reply|box=nine') $h
  Check 'then it goes' (Wait-For { -not (Get-Controls | Where-Object Window -eq $pop) })
  Check 'and the window from before has the keyboard again' (Wait-For { [Desk]::GetForegroundWindow() -eq $h0 } 1500)
  Send-One 'Shell test three'; Click-On 'Mark as read, Shell test three' $pop; $h = Hears; Check "the app's own button works" ($h -like 'read*') $h
  [void](Wait-For { -not (Get-Controls | Where-Object Window -eq $pop) }); Go 960 600; $many = Many
  Send-One 'Shell test four'; [void](Wait-For { Find '*Shell test four*' $pop }); $w = [Diagnostics.Stopwatch]::StartNew()
  Check 'one that is left alone goes by itself' (Wait-For { -not (Get-Controls | Where-Object Window -eq $pop) } 10000) "$took"; "     after $([Math]::Round($w.Elapsed.TotalSeconds, 1)) s"
  Check 'but stays in the list' ((Many) -eq $many + 1) "$many before, $(Many) now"

  Press-Bar 'Volume*'; Check 'four tiles are in sight' ((Wait-For { Find 'Show desktop' $cc }) -and -not (Find 'Keep awake' $cc))
  Start-Sleep -Milliseconds 500; [Desk]::Shot([Desk]::GetSystemMetrics(0) - 640, 0, 640, 760, "$Root\scratch\notes-tiles.png")
  $c = Find 'Show desktop' $cc; Go $c.X $c.Y
  [Desk]::Wheel(-1); Check 'the wheel shows the next ones' (Wait-For { Find 'Keep awake' $cc })
  foreach ($n in 1..2) { [Desk]::Wheel(-1); Start-Sleep -Milliseconds 150 }
  Check 'down to the last' (Wait-For { Find 'Night light*' $cc }); [Desk]::Shot([Desk]::GetSystemMetrics(0) - 640, 0, 640, 760, "$Root\scratch\notes-last.png")
  Click-On 'Choose the tiles' $cc; Check 'the pencil opens all of them' (Wait-For { Find 'Cast, Not shown' 'Tiles' })
  Click-On 'Lock, *' 'Tiles'; Check 'one can be taken away' (Wait-For { Find 'Lock, Not shown' 'Tiles' })
  Click-On 'Cast, *' 'Tiles'; Check 'and another added' (Wait-For { Find 'Cast, Number 10' 'Tiles' })
  [Desk]::Shot([Desk]::GetSystemMetrics(0) - 640, 0, 640, 760, "$Root\scratch\notes-edit.png")
  Check 'which is remembered' (Wait-For { $t = [IO.File]::ReadAllText("$data\settings.toml"); $t -match '"cast"' -and $t -notmatch '"lock"' })
  Click-On 'Go back to the usual tiles' 'Tiles'; Click-On 'Back' 'Tiles'; [void](Wait-For { Find 'All Windows settings' $cc })
  [Desk]::Keys(0x1B); Check 'Esc closes the panel' (Wait-For { -not (Get-Controls | Where-Object Window -eq $cc) })
  "memory: $((Get-Usage).PrivateMB) MB"
} finally {
  if (-not $Shell.HasExited) { Stop-Shell }
  try { $tm::History.Clear($app) } catch { }
  Remove-Item $key -Recurse -Force -ErrorAction SilentlyContinue
  Remove-Item "HKCU:\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\$app" -Recurse -Force -ErrorAction SilentlyContinue
}
# Your own copy has the shortcuts.
$log = Get-Content "$data\logs\shell.log" -ErrorAction SilentlyContinue | Where-Object { $_ -notlike '*is taken by another app*' }
Check 'nothing was logged' (-not $log) $log
"$fail failed"
