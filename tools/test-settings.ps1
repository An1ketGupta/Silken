# The settings window and the first-run questions, mostly from the keyboard. Takes over mouse and keyboard.
. "$PSScriptRoot\desk.ps1"
$data = "$Root\scratch\test-settings"; Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue
$script:fail = 0; $title = "$Product Settings"
function Check($n, $ok, $d = '') { if ($ok) { "PASS $n" } else { $script:fail++; "FAIL $n $d" } }
function Wait-For([scriptblock]$t, [int]$ms = 3000) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.ElapsedMilliseconds -lt $ms) { if (& $t) { return $true }; Start-Sleep -Milliseconds 50 }; $false }
function Find($like, $type = '*') { Get-Controls | Where-Object { $_.Name -like $like -and $_.Window -in $title, "Set up $Product" -and $_.Type -like $type } | Select-Object -First 1 }
$script:at = @(960, 900)
function Inside($c) { $r = [System.Windows.Automation.AutomationElement]::FromHandle([Desk]::FindWindowW('ShellLayer.Surface', $c.Window)).Current.BoundingRectangle; $c.Y -gt $r.Top -and $c.Y -lt $r.Bottom - 8 -and $c.X -gt $r.Left -and $c.X -lt $r.Right }
# Waits for its target, because a busy PC can take a moment to show a page.
function Click-On($like, $type) { $script:c = $null; if (-not (Wait-For { $script:c = Find $like $type; $script:c })) { throw "NOT FOUND: $type '$like'. Only this test ends" }
  # A long page has controls outside the window, where a click would hit someone else's. Giving one the focus scrolls to it.
  if (-not (Inside $c)) {
    $w = [System.Windows.Automation.AutomationElement]::FromHandle([Desk]::FindWindowW('ShellLayer.Surface', $c.Window))
    foreach ($e in $w.FindAll('Descendants', (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, $c.Name)))) { if ($e.Current.ControlType.ProgrammaticName -eq "ControlType.$($c.Type)") { $e.SetFocus(); break } }
    if (-not (Wait-For { $script:c = Find $like $type; $c -and (Inside $c) })) { throw "STOPPED: $type '$like' is outside the window" }
  }
  [Desk]::Glide($at[0], $at[1], $c.X, $c.Y, 8); $script:at = @($c.X, $c.Y); [Desk]::Click($false); Start-Sleep -Milliseconds 200 }
# Keys only go out while one of our own windows is in front.
function Press([byte[]]$k) { if ([Desk]::FrontPid() -ne $Shell.Id) { throw "STOPPED: '$([Desk]::Front())' has the keyboard" }; [Desk]::Keys($k) }
function Setting($line) { [bool](Select-String -Path "$data\settings.toml" -SimpleMatch $line -ErrorAction SilentlyContinue) }
function Focused { [System.Windows.Automation.AutomationElement]::FocusedElement.Current.Name }
function Photo($name) { $h = [Desk]::FindWindowW('ShellLayer.Surface', $title); if ($h -eq 0) { $h = [Desk]::FindWindowW('ShellLayer.Surface', "Set up $Product") }; $r = [System.Windows.Automation.AutomationElement]::FromHandle($h).Current.BoundingRectangle; [Desk]::Shot($r.X, $r.Y, $r.Width, $r.Height, "$Root\scratch\$name.png") }
$bar, $work = [Desk]::Taskbar(), [Desk]::Work()

# First run
$script:Shell = Start-Process $Exe "--data `"$data`"" -PassThru
try {
  Check 'the first run asks its questions' (Wait-For { Find 'Welcome' } 8000); [void][Desk]::Calm(8000); Photo 'setup-1'
  Check 'over a dock that already works' ([Desk]::IsWindowVisible([Desk]::FindWindowW('ShellLayer.Surface', 'Dock picture')))
  Press 0x0D; Check 'Enter moves on to the themes' (Wait-For { Find 'Choose a theme' }); Photo 'setup-theme'
  Press 0x0D; Check 'then to light and dark' (Wait-For { Find 'Choose your look' }); Photo 'setup-look'
  Press 0x0D; Check 'asks what to use' (Wait-For { Find 'What would you like to use?' }); Photo 'setup-2'
  Press 0x0D; Check 'then how the dock and the top bar should be' (Wait-For { Find 'Set up your dock and top bar' }); Photo 'setup-pieces'
  Press 0x0D; Check 'asks about the taskbar' (Wait-For { Find 'Hide the Windows taskbar?' }); Photo 'setup-3'
  Press 0x0D; Check 'asks for a shortcut' (Wait-For { Find 'Open the launcher with a shortcut' }); Photo 'setup-4'
  Press 0x0D; Check 'asks about starting with Windows' (Wait-For { Find 'Start with Windows?' }); Photo 'setup-5'
  Press 0x0D; Check 'ends' (Wait-For { -not (Find '*') })
  Check 'leaves the taskbar alone unless told' ((Setting 'hide_taskbar = false') -and (Setting 'welcomed = true') -and [Desk]::Taskbar() -eq $bar)

  # Settings, from the keyboard
  Start-Process $Exe "--data `"$data`""; Check 'starting it again shows the settings' (Wait-For { Find 'General' 'TabItem' } 4000)
  Check 'in front' (Wait-For { [Desk]::Front() -eq $title }) ([Desk]::Front())
  Check 'its window is in the dock' (Wait-For { Get-Controls | Where-Object { $_.Window -eq 'Dock' -and $_.Name -like "$Product*" } } 4000)
  foreach ($p in 'Dock', 'Top bar', 'Notch', 'Launcher', 'Appearance', 'Privacy', 'About') { Press 0x28; Check "Down shows $p" (Wait-For { Get-Controls | Where-Object { $_.Window -eq $title -and $_.Name -eq $p -and $_.Type -notin 'TabItem', 'Button' } }); Photo "settings-$($p -replace ' ', '-')" }
  1..7 | ForEach-Object { Press 0x26 }; Check 'and Up goes back' (Wait-For { (Focused) -eq 'General' }) (Focused); Photo 'settings-General'
  Press 0x28; Press 0x09; Press 0x09; Check 'Tab reaches the size' (Wait-For { (Focused) -eq 'Icon size' }) (Focused)
  Press 0x27; Check 'an arrow changes it' (Wait-For { Setting 'size = 52.0' }); [void][Desk]::Calm(8000)
  Press 0x09; Press 0x20; Check 'Space turns a switch off' (Wait-For { Setting 'magnify = false' }); [void][Desk]::Calm(8000)
  Press @(0x10, 0x09); Check 'Shift+Tab goes back' (Wait-For { (Focused) -eq 'Icon size' }) (Focused)

  # Shortcut
  Click-On 'Launcher' 'TabItem'; Click-On 'Shortcut to open it*' 'Button'
  Check 'waits for new keys' (Wait-For { Find '*Press the keys now' }); Press 0x4B
  Check 'explains keys it cannot use' (Wait-For { Find 'Try Ctrl*' }); Press @(0x11, 0x12, 0x44)
  Check 'refuses a shortcut that is taken' (Wait-For { Find 'Ctrl+Alt+D is already in use*' }); Photo 'settings-taken'
  Click-On 'Shortcut to open it*' 'Button'; Press @(0x11, 0x12, 0x78)
  Check 'takes a free one' ((Wait-For { Setting 'shortcut = "Ctrl+Alt+F9"' }) -and -not (Find '*is already in use*'))
  Press @(0x11, 0x12, 0x78); Check 'which works at once' (Wait-For { [Desk]::Front() -eq 'Launcher' }); [Desk]::Keys(0x1B)

  # Everything else. Starting with Windows uses a separate place while testing.
  [void](Wait-For { [Desk]::Front() -eq $title }); Click-On 'General' 'TabItem'
  Click-On 'Start with Windows' 'Button'; Start-Sleep -Milliseconds 400
  $p = $null; $w = [System.Windows.Automation.AutomationElement]::FromHandle([Desk]::FindWindowW('ShellLayer.Surface', $title)).FindFirst('Descendants', (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, 'Start with Windows')))
  Check 'start with Windows turns on, and says so' ($w.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$p) -and $p.Current.ToggleState -eq 'On')
  Click-On 'Start with Windows' 'Button'
  Click-On 'Launcher' 'Button'; Check 'a piece turned off is gone' (Wait-For { [Desk]::FindWindowW('ShellLayer.Surface', 'Launcher') -eq 0 })
  Click-On 'Top bar' 'Button'; Click-On 'Dock' 'Button'; Check 'the last piece stays on' (Wait-For { Get-Controls | Where-Object { $_.Window -eq 'Dock' } } 5000); [void][Desk]::Calm(8000)
  Click-On 'Appearance' 'TabItem'; Click-On 'Nord' 'RadioButton'; Check 'a theme applies at once' (Wait-For { Setting 'theme = "nord"' }); [void][Desk]::Calm(8000); Photo 'settings-theme'
  Press 0x28; Check 'Down goes to the one below' (Wait-For { Setting 'theme = "one"' }); [void][Desk]::Calm(8000)
  Click-On 'Tide' 'RadioButton'; [void][Desk]::Calm(8000); Click-On 'Light' 'RadioButton'; Check 'light colours apply at once' (Wait-For { Setting 'mode = "light"' }); [void][Desk]::Calm(8000); Photo 'settings-light'
  Click-On 'Teal' 'RadioButton'; Check 'an accent applies at once' (Wait-For { Setting 'accent = "#0B7A75"' }); [void][Desk]::Calm(8000); Photo 'settings-accent'
  Press @(0x12, 0x73); Check 'Alt+F4 closes only the window' ((Wait-For { [Desk]::FindWindowW('ShellLayer.Surface', $title) -eq 0 }) -and -not $Shell.HasExited)
  Check 'and leaves the dock' (Wait-For { -not (Get-Controls | Where-Object { $_.Window -eq 'Dock' -and $_.Name -like "$Product*" }) } 4000)
  # By now everything has been used once, so from here only a leak can make memory grow. One reading can be off by a megabyte or so.
  function Settled { Start-Sleep -Milliseconds 1500; (Get-Usage).PrivateMB }
  $closed = @(Settled); $open = @()
  foreach ($round in 1..5) {
    Start-Process $Exe "--data `"$data`""; if (-not (Wait-For { [Desk]::Front() -eq $title } 4000)) { throw 'Settings did not open again' }
    1..7 | ForEach-Object { Press 0x28 } # Every page
    if ($round -eq 5) { $open += Settled }
    Press @(0x12, 0x73); [void](Wait-For { [Desk]::FindWindowW('ShellLayer.Surface', $title) -eq 0 })
    if ($round -in 1, 5) { $closed += Settled }
  }
  Check 'opening it again and again leaves nothing behind' ($closed[2] -lt $closed[1] + 2) "$closed MB"
  "     memory after closing: $($closed[0]) MB, then $($closed[1]) after one more round and $($closed[2]) after five; $($open[0]) MB while open"
} finally { Stop-Shell; Remove-Item 'HKCU:\Software\ShellLayerTest' -Recurse -ErrorAction SilentlyContinue }
Start-Sleep -Milliseconds 300; [void][Desk]::Calm(8000)
Check 'the desktop is as it was' ([Desk]::Taskbar() -eq $bar -and [Desk]::Work() -eq $work) "$([Desk]::Taskbar()) $([Desk]::Work())"
Check 'nothing was logged' (-not (Test-Path "$data\logs\shell.log")) (Get-Content "$data\logs\shell.log" -ErrorAction SilentlyContinue)
"$fail failed"
