# Drives the real Control Center. Takes over the mouse. Moves volume and brightness a little and puts them back.
# With -Bluetooth it also turns Bluetooth off and on, which disconnects a Bluetooth mouse or headphones.
# Wi-Fi is only read, never switched.
param([switch]$Bluetooth)
. "$PSScriptRoot\desk.ps1"
$data = "$Root\scratch\test-control"; New-Item -ItemType Directory $data -Force | Out-Null; Remove-Item "$data\*" -Recurse -Force
$script:fail = 0
function Check($n, $ok, $d = '') { if ($ok) { "PASS $n" } else { $script:fail++; "FAIL $n $d" } }
function Wait-For([scriptblock]$t, [int]$ms = 3000) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.ElapsedMilliseconds -lt $ms) { if (& $t) { $script:took = $w.ElapsedMilliseconds; return $true }; Start-Sleep -Milliseconds 30 }; $script:took = $ms; $false }
function Panel { Get-Controls | Where-Object Window -eq 'Control Center' }
function Find($like, $window = 'Control Center') { Get-Controls | Where-Object { $_.Window -eq $window -and $_.Name -like $like } | Select-Object -First 1 }
$script:at = @(960, 500)
function Go($x, $y) { [Desk]::Glide($at[0], $at[1], $x, $y, 12); $script:at = @($x, $y); Start-Sleep -Milliseconds 120 }
function Click-On($c) { if (-not $c) { throw 'STOPPED: nothing to click' }; Go $c.X $c.Y; [Desk]::Click($false); Start-Sleep -Milliseconds 300 }

# The state according to Windows, read without our app.
$AE = [System.Windows.Automation.AutomationElement]
function Element($name) {
  $p = New-Object System.Windows.Automation.PropertyCondition($AE::ProcessIdProperty, $Shell.Id); $n = New-Object System.Windows.Automation.PropertyCondition($AE::NameProperty, 'Control Center')
  $w = $AE::RootElement.FindFirst('Children', (New-Object System.Windows.Automation.AndCondition($p, $n))); if (-not $w) { return }
  foreach ($x in $w.FindAll('Descendants', [System.Windows.Automation.Condition]::TrueCondition)) { if ($x.Current.Name -like $name) { return $x } }
}
function Slider($name) { $e = Element $name; if ($e) { $e.GetCurrentPattern([System.Windows.Automation.RangeValuePattern]::Pattern) } }
function Switched($name) { $e = Element $name; if ($e) { "$($e.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Current.ToggleState)" } }
function Screen { (Get-CimInstance -Namespace root/wmi WmiMonitorBrightness -ErrorAction SilentlyContinue).CurrentBrightness }
function Set-Screen($v) { [void](Invoke-CimMethod -InputObject (Get-CimInstance -Namespace root/wmi WmiMonitorBrightnessMethods) -MethodName WmiSetBrightness -Arguments @{ Timeout = [uint32]1; Brightness = [byte]$v }) }
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$as = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
$rt = [Windows.Devices.Radios.Radio, Windows.System.Devices, ContentType = WindowsRuntime]
function Await($op, $type) { $k = $as.MakeGenericMethod($type).Invoke($null, @($op)); [void]$k.Wait(8000); $k.Result }
function Radio($kind) { Await ($rt::GetRadiosAsync()) ([System.Collections.Generic.IReadOnlyList[Windows.Devices.Radios.Radio]]) | Where-Object { "$($_.Kind)" -eq $kind } | Select-Object -First 1 }

$screen0 = Screen; $volume0 = $null; $bt = Radio 'Bluetooth'; $bt0 = "$($bt.State)"
Start-Shell $data
try {
  $m0 = (Get-Usage).PrivateMB; Start-Sleep -Milliseconds 2500; "memory: $m0 MB at the start, $((Get-Usage).PrivateMB) MB with radios and brightness watched"
  Click-On (Find 'Volume*' 'Top bar')
  Check 'clicking the volume opens the panel' (Wait-For { Find 'All Windows settings' })
  [Desk]::Shot(1200, 0, 720, 560, "$Root\scratch\control.png")
  foreach ($n in 1..2) { Click-On (Find 'More tiles') }
  Check 'more tiles come into sight' (Wait-For { (Find 'Night light*') -and (Find 'Do not disturb*') })
  Click-On (Find 'Back to the first tiles'); Check 'and the first ones again' (Wait-For { Find 'Show desktop' })
  foreach ($r in @(@('WiFi', 'Wi-Fi,*'), @('Bluetooth', 'Bluetooth,*'))) {
    $real = Radio $r[0]; if (-not $real) { "SKIPPED $($r[0]): not on this PC"; continue }
    Check "$($r[0]) shows the true state" ((Switched $r[1]) -eq "$($real.State)") "windows $($real.State), panel $(Switched $r[1])"
  }

  $n = Find 'Wi-Fi,*'; Check 'Wi-Fi says whether it is connected' (-not $n -or $n.Name -match '^Wi-Fi, (Connected to .|Not connected|On$|Off$|Unavailable$)') 'the name is not shown here'

  $v = Slider 'Volume'
  if ($v -and (Switched 'Mute') -eq 'On') { 'SKIPPED volume: the sound is muted, and setting it would unmute it' }
  elseif ($v) {
    $volume0 = $v.Current.Value
    # Another program's change: the volume key.
    $key, $undo = if ($volume0 -gt 4) { 0xAE, 0xAF } else { 0xAF, 0xAE }
    [Desk]::Keys($key); Check 'volume changed elsewhere shows up' (Wait-For { (Slider 'Volume').Current.Value -ne $volume0 } 1000); [Desk]::Keys($undo)
    # Drag a short way, and release.
    $c = Find 'Volume'; $rect = $c.Rect -split '[ ,x]'; $x0 = [int]$c.X - 40
    Go $x0 $c.Y; [Desk]::Button($true); [Desk]::Glide($x0, $c.Y, $x0 + 30, $c.Y, 15); [Desk]::Button($false); $script:at = @(($x0 + 30), $c.Y)
    $during = (Slider 'Volume').Current.Value; Start-Sleep -Milliseconds 1000
    Check 'dragged volume stays where it was put' ((Slider 'Volume').Current.Value -eq $during) "$during then $((Slider 'Volume').Current.Value)"
    (Slider 'Volume').SetValue($volume0); $back = Wait-For { (Slider 'Volume').Current.Value -eq $volume0 }; Check 'assistive tools can set the volume' $back
    if ($back) { $volume0 = $null } # Restored, so there is nothing left to clean up.
  } else { 'SKIPPED volume: no sound device' }

  if ($null -ne $screen0) {
    Check 'brightness shows the true value' ((Slider 'Brightness').Current.Value -eq $screen0)
    $near = if ($screen0 -gt 50) { $screen0 - 5 } else { $screen0 + 5 }
    Set-Screen $near; Check 'brightness changed elsewhere shows up' (Wait-For { (Slider 'Brightness').Current.Value -eq $near } 1000); "     after $took ms"
    (Slider 'Brightness').SetValue($screen0); Check 'the panel sets the brightness' (Wait-For { (Screen) -eq $screen0 })
  } else { 'SKIPPED brightness: no built-in screen' }

  if ($Bluetooth -and $bt) {
    $other = if ($bt0 -eq 'On') { 'Off' } else { 'On' }
    [void](Await ($bt.SetStateAsync([Windows.Devices.Radios.RadioState, Windows.System.Devices, ContentType = WindowsRuntime]::$other)) ([Windows.Devices.Radios.RadioAccessStatus]))
    Check "Bluetooth turned $other elsewhere shows up" (Wait-For { (Switched 'Bluetooth,*') -eq $other } 8000); "     after $took ms"
    Click-On (Find 'Bluetooth,*'); Check "clicking turns it $bt0" (Wait-For { "$((Radio 'Bluetooth').State)" -eq $bt0 } 10000); "     after $took ms"
    Check 'and the panel agrees' (Wait-For { (Switched 'Bluetooth,*') -eq $bt0 } 3000)
  }

  # The lists are only read. Nothing is joined, paired or disconnected, and no names are printed. A page goes by its own name.
  foreach ($l in @(@('Wi-Fi networks', 'Wi-Fi', '*signal*'), @('Bluetooth devices', 'Bluetooth', '*, *onnect*'))) {
    if (-not (Find $l[0])) { "SKIPPED $($l[0]): not on this PC"; continue }
    Click-On (Find $l[0]); Check "$($l[0]) open inside the panel" (Wait-For { (Find 'Back' $l[1]) -and (Find '*in Windows settings' $l[1]) -and -not (Find 'Choose the tiles') })
    [void](Wait-For { Find $l[2] $l[1] } 5000); "     $(@(Get-Controls | Where-Object { $_.Window -eq $l[1] -and $_.Name -like $l[2] }).Count) listed, the first after $took ms"
    [Desk]::Shot(1200, 0, 720, 720, "$Root\scratch\control-$($l[0] -replace '\W').png")
    [Desk]::Keys(0x1B); Check "Esc goes back from $($l[0])" (Wait-For { Find 'Choose the tiles' })
  }

  Click-On (Find 'Volume*' 'Top bar'); Check 'clicking the bar again closes it' (Wait-For { -not (Find 'Choose the tiles') })
  [Desk]::Keys(0x11, 0x12, 0x43); Check 'Ctrl+Alt+C opens it' (Wait-For { Find 'Choose the tiles' })
  $first = $AE::FocusedElement.Current.Name; [Desk]::Keys(0x09); Start-Sleep -Milliseconds 150; $second = $AE::FocusedElement.Current.Name
  Check 'Tab moves between controls' ($first -and $second -and $first -ne $second) "$first -> $second"
  [Desk]::Keys(0x10, 0x09); Start-Sleep -Milliseconds 150; Check 'Shift+Tab goes back' ($AE::FocusedElement.Current.Name -eq $first) $AE::FocusedElement.Current.Name
  [Desk]::Keys(0x1B); Check 'Esc closes it' (Wait-For { -not (Find 'Choose the tiles') })

  "memory: $((Get-Usage).PrivateMB) MB after using the panel"
  Click-On (Find 'Main menu' 'Top bar'); Click-On (Get-Controls | Where-Object { $_.Type -eq 'MenuItem' -and $_.Name -eq 'Settings' } | Select-Object -First 1)
  function Switch-Row { Get-Controls | Where-Object { $_.Window -eq "$Product Settings" -and $_.Name -eq 'Control Center' -and $_.Type -eq 'Button' } | Select-Object -First 1 }
  [void](Wait-For { Switch-Row }); Click-On (Switch-Row)
  Check 'Settings turns it off' (Wait-For { Select-String "$data\settings.toml" -Pattern '^\[control_center\]' -Context 0, 1 | Where-Object { $_.Context.PostContext -match 'enabled = false' } })
  [Desk]::Keys(0x11, 0x12, 0x43); Start-Sleep -Milliseconds 500; Check 'turned off, it stays away' (-not (Find 'Choose the tiles'))
} finally {
  # Put everything back, even after a failure.
  if ($null -ne $volume0) { try { if (-not (Find 'Choose the tiles')) { [Desk]::Keys(0x11, 0x12, 0x43); [void](Wait-For { Find 'Choose the tiles' }) }; if ((Slider 'Volume').Current.Value -ne $volume0) { (Slider 'Volume').SetValue($volume0); Start-Sleep -Milliseconds 500 } } catch { "NOTE: volume was $volume0% before the test" } }
  if ($null -ne $screen0 -and (Screen) -ne $screen0) { Set-Screen $screen0 }
  if ($Bluetooth -and $bt -and "$((Radio 'Bluetooth').State)" -ne $bt0) { [void](Await ((Radio 'Bluetooth').SetStateAsync([Windows.Devices.Radios.RadioState, Windows.System.Devices, ContentType = WindowsRuntime]::$bt0)) ([Windows.Devices.Radios.RadioAccessStatus])) }
  Stop-Shell
}
Check 'nothing was logged' (-not (Test-Path "$data\logs\shell.log")) (Get-Content "$data\logs\shell.log" -ErrorAction SilentlyContinue)
"$fail failed"
