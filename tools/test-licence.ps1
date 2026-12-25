# The trial, the licence and crash reports, against a pretend shop on this PC. About a minute.
# Uses neither the mouse nor the keyboard: it only sends messages to our own windows. They take the focus, but no piece is shown.
# Needs the fast build, because released programs refuse a pretend shop.
. "$PSScriptRoot\desk.ps1"
Add-Type -Name P -Namespace L -MemberDefinition '[DllImport("user32.dll")]public static extern bool PostMessageW(IntPtr h,uint m,IntPtr w,IntPtr l);' -ErrorAction SilentlyContinue
$script:fail = 0; $port = 8791; $shop = "--shop http://127.0.0.1:$port"
$data = "$Root\scratch\licence"; $log = "$Root\scratch\pretend-shop.log"
Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $data | Out-Null; Remove-Item $log, "$log.refunded" -ErrorAction SilentlyContinue
$only = "welcomed = true`ncrash_reports = true`n" + (('dock', 'bar', 'control_center', 'overview' | ForEach-Object { "[$_]`nenabled = false`n" }) -join '')
[IO.File]::WriteAllText("$data\settings.toml", $only)
$bar = [Desk]::Taskbar(); $work = [Desk]::Work()

function Check($n, $ok, $d = '') { if ($ok) { "PASS $n" } else { $script:fail++; "FAIL $n $d" } }
function Wait-For([scriptblock]$until, [int]$ms = 5000) { $clock = [Diagnostics.Stopwatch]::StartNew(); while ($clock.ElapsedMilliseconds -lt $ms) { if (& $until) { return $true }; Start-Sleep -Milliseconds 60 }; $false }
function Win($t = $Product) { [Desk]::FindWindowW('ShellLayer.Surface', $t) }
function Say([IntPtr]$h, [uint32]$m, [int]$w) { [void][L.P]::PostMessageW($h, $m, [IntPtr]$w, [IntPtr]::Zero) }
function Texts($t = $Product) { $h = Win $t; if ($h -eq 0) { return @() }; try { @([System.Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Descendants', [System.Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name }) } catch { @() } }
function Shows($like, $t = $Product) { Wait-For { @(Texts $t) -like $like } }
# Replaces what is in the field, and presses Enter.
function Enter-Key($key) { $h = Win; Say $h 0x100 0x23; 1..40 | ForEach-Object { Say $h 0x100 8 }; foreach ($c in $key.ToCharArray()) { Say $h 0x102 ([int]$c) }; Say $h 0x100 13 }
function Press($name, $t) { $c = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, $name)
  $p = [System.Windows.Automation.AutomationElement]::FromHandle((Win $t)).FindFirst('Descendants', $c); $p.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke() }
function Run($more) { $script:Shell = Start-Process $Exe "--no-setup --data `"$data`" $more" -PassThru; $null = $Shell.Handle }
function Quit { if (-not $Shell.HasExited) { Start-Process $Exe '--quit' -Wait; if (-not $Shell.WaitForExit(4000)) { Stop-Process -Id $Shell.Id; Check 'exits in time' $false } } }
function Open-Shop { $script:Seller = Start-Process powershell "-NoProfile -ExecutionPolicy Bypass -File `"$PSScriptRoot\pretend-shop.ps1`" -Port $port -Seconds 120 -Log `"$log`"" -WindowStyle Hidden -PassThru; [void](Wait-For { Get-NetTCPConnection -LocalPort $port -State Listen -ErrorAction SilentlyContinue }) }
$settings = "$Product Settings"

try {
  Open-Shop
  Run "--trial-day 8 $shop"
  Check 'when the trial is over, one window says so' (Shows 'Your free trial is over')
  Check 'and nothing else is on screen' ((Win 'Dock picture') -eq 0 -and (Win 'Top bar') -eq 0 -and (Win 'Launcher') -eq 0)
  Check 'it offers to buy, to enter a key and to quit' (-not (Compare-Object (@(Texts) | Where-Object { $_ -in 'Buy a licence', 'Licence key', 'Activate', 'Quit' }) @('Licence key', 'Activate', 'Quit', 'Buy a licence')))
  foreach ($k in @('hello', "This doesn't look like*"), @('WRONG-KEY-1', "The shop doesn't know this key*"), @('USED-KEY-1', 'This key is in use on another PC*'), @('REFUNDED-KEY-1', 'This key was refunded*'), @('OTHER-KEY-1', 'This key is for a different product*')) {
    Enter-Key $k[0]; Check "explains why $($k[0]) fails" (Shows $k[1]) (@(Texts) -join ' / ')
  }
  Check 'gives back a key of another product' ((Get-Content $log) -match '^deactivate .*lki_other')
  Enter-Key ' GOOD-KEY-1 '; Check 'a good key brings everything back' ((Shows 'This PC has a licence*' $settings) -and (Win) -eq 0 -and (Wait-For { (Win 'Launcher') -ne 0 }))
  $names = (Get-Content $log) -match '^activate' -replace '.*"name":"([^"]+)".*', '$1' | Sort-Object -Unique
  Check 'the shop only got a random name for this PC' (@($names).Count -eq 1 -and $names -match '^[0-9a-f-]{36}$') $names

  Stop-Process -Id $Seller.Id; Quit
  Run "--trial-day 60 $shop"; [void](Wait-For { (Win 'Launcher') -ne 0 }); Start-Process $Exe "--data `"$data`""
  Check 'months later and offline it still works' ((Wait-For { (Win $settings) -ne 0 }) -and (Win) -eq 0)
  1..5 | ForEach-Object { Say (Win $settings) 0x100 0x28 }; Check 'and says that there is a licence' (Shows '*ends in*' $settings)
  Press 'Deactivate on this PC' $settings; Check 'it cannot be deactivated offline' (Shows '*still active on this PC*' $settings)
  Quit; Open-Shop

  # The shop was restarted, so it no longer knows the activation, just as after a refund.
  '' | Set-Content "$log.refunded"
  Run "--trial-day 100 $shop"; Start-Sleep 2; Check 'one refusal changes nothing' ((Win) -eq 0 -and -not $Shell.HasExited); Quit
  Run "--trial-day 104 $shop"; Check 'a second one days later ends the licence' (Shows 'Your licence has ended'); Quit
  Remove-Item "$log.refunded"
  Run "--signed-in --trial-day 104 $shop"; Check 'Windows does not open that window at every sign-in' ($Shell.WaitForExit(5000)); Quit
  Run "--trial-day 104 $shop"; [void](Shows 'Your licence has ended'); Enter-Key 'GOOD-KEY-1'; [void](Shows 'This PC has a licence*' $settings)
  Press 'Deactivate on this PC' $settings; Check 'deactivating returns to the end of the trial' (Shows 'Your free trial is over')
  Say (Win) 0x10 0; Check 'closing that window exits' ($Shell.WaitForExit(4000)); Quit

  # Crashes
  foreach ($how in 'panic', 'fault') {
    Remove-Item "$data\crash.txt", "$data\last-crash.txt" -ErrorAction SilentlyContinue
    Run "--crash $how"; Check "a $how ends the program" ($Shell.WaitForExit(40000)); # Windows' own error reporting can take 17 s over a fault
    $r = Get-Content "$data\crash.txt" -Raw -ErrorAction SilentlyContinue
    Check "and leaves a report" ($r -match '(?m)^app\+[0-9a-f]+' -and $r -match '^Version ') $r
    Check 'without any text in quotes' ($r -and $r -notmatch 'secret')
  }
  Run ''; Check 'the next start notices it' (Wait-For { Test-Path "$data\last-crash.txt" })
  [void][L.P]::PostMessageW([Desk]::FindWindowW('ShellLayer.Control', $Product), 0x8002, [IntPtr]1, [IntPtr]0x405) # The notification was chosen
  Check 'choosing the notification shows the report' ((Shows 'Version *' $settings) -and (Shows 'fault c0000005*' $settings))
  Press 'Delete' $settings; Check 'and it can be deleted' (Wait-For { -not (Test-Path "$data\last-crash.txt") }); Quit
  [IO.File]::WriteAllText("$data\settings.toml", $only.Replace('crash_reports = true', ''))
  Run '--crash panic'; [void]$Shell.WaitForExit(10000); Check 'no report is kept unless the user wants them' (-not (Test-Path "$data\crash.txt"))
} finally { Quit; Stop-Process -Id $Seller.Id -ErrorAction SilentlyContinue }
Check 'the desktop is as before' ([Desk]::Taskbar() -eq $bar -and [Desk]::Work() -eq $work)
"$fail failed"
