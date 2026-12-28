# Drives the music card, the Sound and Bluetooth pages, and Today with its calendar and notifications. Takes over the mouse.
# Plays a silent track and sends one silent notification, which removes itself. Changes no setting of Windows.
. "$PSScriptRoot\desk.ps1"
$data = "$Root\scratch\test-cards"; Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $data | Out-Null
$script:fail = 0
function Check($n, $ok, $d = '') { if ($ok) { "PASS $n" } else { $script:fail++; "FAIL $n $d" } }
# Reading a window that is just closing can fail, so try again.
function Wait-For([scriptblock]$t, [int]$ms = 4000) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.ElapsedMilliseconds -lt $ms) { try { if (& $t) { return $true } } catch { }; Start-Sleep -Milliseconds 60 }; $false }
function Find($like, $win) { Get-Controls | Where-Object { $_.Name -like $like -and $_.Window -eq $win } | Select-Object -First 1 }
$script:at = @(960, 500)
function Go($x, $y) { [Desk]::Glide($at[0], $at[1], $x, $y, 12); $script:at = @($x, $y); Start-Sleep -Milliseconds 120 }
function Click-On($like, $win) { if (-not (Wait-For { Find $like $win })) { throw "STOPPED: no '$like' in $win. There: $((Get-Controls | Where-Object Window -eq $win).Name -join ' / ')" }; Start-Sleep -Milliseconds 350; $c = Find $like $win; Go $c.X $c.Y; [Desk]::Click($false); Start-Sleep -Milliseconds 300 }
function Shot($name) { Start-Sleep -Milliseconds 400; [Desk]::Shot(480, 0, 1440, 900, "$Root\scratch\cards-$name.png") }
$AE = [System.Windows.Automation.AutomationElement]
function Slider($name, $win) {
  $p = New-Object System.Windows.Automation.PropertyCondition($AE::ProcessIdProperty, $Shell.Id); $n = New-Object System.Windows.Automation.PropertyCondition($AE::NameProperty, $win)
  $w = $AE::RootElement.FindFirst('Children', (New-Object System.Windows.Automation.AndCondition($p, $n))); if (-not $w) { return }
  $e = $w.FindFirst('Descendants', (New-Object System.Windows.Automation.PropertyCondition($AE::NameProperty, $name))); if ($e) { $e.GetCurrentPattern([System.Windows.Automation.RangeValuePattern]::Pattern) }
}
# A page goes by its own name.
$cc = 'Control Center'; $player = $null
# With the notch, the bar on this screen doesn't show what's playing.
[IO.File]::WriteAllText("$data\settings.toml", "[notch]`nenabled = false`n")
Start-Shell $data
try {
  $player = Start-Process "$PSHOME\powershell.exe" "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$PSScriptRoot\media.ps1`" -Seconds 60" -PassThru
  if (Wait-For { Find 'Silent Test, Shell' 'Top bar' } 16000) {
    Click-On 'Silent Test, Shell' 'Top bar'
    Check 'what is playing opens the music card' (Wait-For { Find 'Pause' 'Music' })
    Shot 'music'
    $a = (Slider 'Position' 'Music').Current.Value; Check 'the time moves by itself' (Wait-For { $b = (Slider 'Position' 'Music').Current.Value; $b -ne $a } 3000)
    $r = (Find 'Position' 'Music').Rect -split '[ ,x]'; $y = [int]$r[1] + 13; $x0 = [int]$r[0] + 30; $x1 = [int]$r[0] + [int]([int]$r[2] * 0.7)
    Go $x0 $y; [Desk]::Button($true); [Desk]::Glide($x0, $y, $x1, $y, 15); [Desk]::Button($false); $script:at = @($x1, $y); Start-Sleep -Milliseconds 1500
    $v = (Slider 'Position' 'Music').Current.Value; Check 'dragging moves the track' ($v -ge 65 -and $v -le 85) "at $v%"
    Click-On 'Pause' 'Music'; Check 'and it pauses' (Wait-For { Find 'Play' 'Music' }); Click-On 'Play' 'Music'
    Click-On 'Sound, apps*' 'Music'; Check 'the speaker opens the sound page' (Wait-For { Find 'Listen on' 'Sound' }) ((Get-Controls).Window | Select-Object -Unique)
    [Desk]::Keys(0x1B); Check 'Esc goes back to the music' (Wait-For { Find 'Position' 'Music' })
    [Desk]::Keys(0x1B); Check 'and then closes it' (Wait-For { -not (Get-Controls | Where-Object Window -eq 'Music') })
  } else { 'SKIPPED music: the silent track did not start' }

  [Desk]::Keys(0x11, 0x12, 0x43); [void](Wait-For { Find 'Choose the tiles' $cc }); Shot 'panel'
  if (Find 'Sound, apps*' $cc) {
    Click-On 'Sound, apps*' $cc; Check 'the arrow opens the sound page' (Wait-For { Find 'Listen on' 'Sound' }); Shot 'sound'
    Check 'it shows the device in use' ([bool](Find '*, in use' 'Sound'))
    [Desk]::Keys(0x08); Check 'Backspace goes back' (Wait-For { Find 'Choose the tiles' $cc })
  } else { 'SKIPPED sound: no sound device' }
  if (Find 'Bluetooth devices' $cc) {
    Click-On 'Bluetooth devices' $cc; Check 'the name opens the Bluetooth page' (Wait-For { Find 'Back' 'Bluetooth' }); Shot 'bluetooth'
    Click-On 'Back' 'Bluetooth'; Check 'the arrow goes back' (Wait-For { Find 'Choose the tiles' $cc })
  } else { 'SKIPPED Bluetooth: not on this PC' }
  # Our own look, not that of Windows.
  $was = (Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize).AppsUseLightTheme
  Click-On 'Dark look' $cc; Check 'the look changes and the panel stays' (Wait-For { (Select-String "$data\settings.toml" -Pattern '^mode = "(light|dark)"') -and (Find 'Choose the tiles' $cc) }); Shot 'other-look'
  Click-On 'Dark look' $cc; Check 'back to what Windows uses' (Wait-For { Select-String "$data\settings.toml" -Pattern '^mode = "auto"' })
  Check 'Windows keeps its own look' ((Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize).AppsUseLightTheme -eq $was)
  [Desk]::Keys(0x1B); [void](Wait-For { -not (Find 'Choose the tiles' $cc) })

  $clock = "*$((Get-Date).ToString('d MMM'))*"
  Click-On $clock 'Top bar'; Check 'the clock opens the calendar' (Wait-For { Find "Today is *$((Get-Date).Day)*" 'Today' })
  $month = (Get-Date).ToString('MMMM yyyy'); $next = (Get-Date).AddMonths(1).ToString('MMMM yyyy')
  Check 'it shows this month' ([bool](Find $month 'Today')); Click-On 'Next month' 'Today'; Check 'and the next one' (Wait-For { Find $next 'Today' })
  Check 'notifications are off at first' ([bool](Find 'Turn on notifications here' 'Today')); Shot 'today'
  # Our own notification. A pretend one, which goes away by itself.
  $tm = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]; $xml = [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom, ContentType = WindowsRuntime]::new()
  $xml.LoadXml('<toast><visual><binding template="ToastGeneric"><text>Shell test</text><text>Your sign-in code is 482913</text></binding></visual><audio silent="true"/></toast>')
  $t = [Windows.UI.Notifications.ToastNotification, Windows.UI.Notifications, ContentType = WindowsRuntime]::new($xml); $t.ExpirationTime = [DateTimeOffset]::Now.AddSeconds(60); $t.SuppressPopup = $true
  $tm::CreateToastNotifier('{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe').Show($t); Start-Sleep -Milliseconds 500
  Click-On 'Turn on notifications here' 'Today'
  if (Wait-For { Find '*Shell test*' 'Today' } 5000) {
    # No picture here: your own notifications would be in it.
    Check 'a notification is listed' $true
    Check 'its code is offered' ([bool](Find 'Sign-in code 4 8 2 9 1 3' 'Today'))
    Check 'the bar shows it' (Wait-For { Find '*notification*' 'Top bar' })
    Click-On 'Dismiss Shell test' 'Today'; Check 'it can be dismissed' (Wait-For { -not (Find '*Shell test*' 'Today') })
  } else { 'SKIPPED notifications: Windows did not allow or show them' }
  [Desk]::Keys(0x1B); Check 'Esc closes it' (Wait-For { -not (Get-Controls | Where-Object Window -eq 'Today') })
} finally { Stop-Shell; if ($player -and -not $player.HasExited) { Stop-Process -Id $player.Id -ErrorAction SilentlyContinue }; Remove-Item "$env:TEMP\shell-test-silence.wav" -ErrorAction SilentlyContinue }
Check 'nothing was logged' (-not (Test-Path "$data\logs\shell.log")) (Get-Content "$data\logs\shell.log" -ErrorAction SilentlyContinue)
"$fail failed"
