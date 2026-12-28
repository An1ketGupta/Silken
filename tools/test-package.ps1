# Uninstalling the package from the Microsoft Store puts the taskbar, the wallpaper and the settings of Claude Code and Codex back.
# Installs a test package with a name and files of its own, and removes it again: after an exit, with the button in Settings, and while it runs.
# Changes the taskbar and wallpaper for a few seconds each time, and opens Windows Settings. Doesn't use the mouse. Needs Developer Mode.
if (-not (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock' -ErrorAction SilentlyContinue).AllowDevelopmentWithoutDevLicense) { throw 'NOT STARTED: turn on Developer Mode in Windows Settings first' }
. "$PSScriptRoot\desk.ps1"
. "$PSScriptRoot\walls.ps1"
$script:fail = 0
function Check($n, $ok, $d = '') { if ($ok) { "PASS $n" } else { $script:fail++; "FAIL $n $d" } }
function Wait-For([scriptblock]$t, [int]$ms = 6000) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.ElapsedMilliseconds -lt $ms) { if (& $t) { return $true }; Start-Sleep -Milliseconds 80 }; $false }
if (Get-Process shell-layer -ErrorAction SilentlyContinue) { throw 'NOT STARTED: a copy of the app is running. Exit it first, so that the desktop is really yours' }
$mine, $place, $bar, $work = [Walls]::Get(), [Walls]::Place(), [Desk]::Taskbar(), [Desk]::Work()
if ([Walls]::Status() -band 2 -or $mine -match 'IrisService|ContentDeliveryManager') { 'SKIPPED: this PC shows a slideshow or Windows Spotlight, which can not be put back'; return }
if ($mine -and -not (Test-Path $mine)) { 'SKIPPED: the file of the current wallpaper is gone, so this test could not put it back'; return }
& "$PSScriptRoot\package.ps1" -Test
function Set-Taskbar([long]$To) { $d = New-Object Desk+D; $d.cb = [Runtime.InteropServices.Marshal]::SizeOf($d); $d.p = [IntPtr]$To; [void][Desk]::SHAppBarMessage(10, [ref]$d) }
# Whoever hides the taskbar anyway sees it during the test. Otherwise nobody could tell whether it was put back.
$first, $space = $bar, $work
if ($first -band 1) { Set-Taskbar 2; [void](Wait-For { -not ([Desk]::Taskbar() -band 1) }); Start-Sleep 1; [void][Desk]::Calm(8000); $bar, $work = [Desk]::Taskbar(), [Desk]::Work() }
$claude = "$Root\scratch\test-package-claude"; $theirs = "{`n  `"model`": `"opus`"`n}`n"; $env:CLAUDE_CONFIG_DIR = $claude; $codex = "$Root\scratch\test-package-codex"; $env:CODEX_HOME = $codex
$name = 'ShellLayer.LocalTest'; $title = "$Product Settings"
Add-Type -Name P -Namespace S -MemberDefinition '[DllImport("kernel32.dll",CharSet=CharSet.Unicode)]public static extern int GetPackageFullName(IntPtr h,ref int n,System.Text.StringBuilder s);' -ErrorAction SilentlyContinue
function Get-Identity($p) { $s = New-Object Text.StringBuilder 300; $n = 300; if ([S.P]::GetPackageFullName($p.Handle, [ref]$n, $s) -eq 0) { "$s" } }
function Install {
  Remove-Item $claude -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $claude | Out-Null; [IO.File]::WriteAllText("$claude\settings.json", $theirs)
  Remove-Item $codex -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $codex | Out-Null
  Add-AppxPackage -Register "$Root\target\package\test\AppxManifest.xml"
  $script:family = (Get-AppxPackage $name).PackageFamilyName; $script:data = "$env:LOCALAPPDATA\Packages\$family\LocalState"
  New-Item -ItemType Directory $data -Force | Out-Null
  [IO.File]::WriteAllText("$data\settings.toml", "welcomed = true`nmode = `"light`"`nwallpaper = true`nhide_taskbar = true`n[bar]`nhide = false`n")
  $script:Shell = Start-Process "$env:LOCALAPPDATA\Microsoft\WindowsApps\$family\shell-layer.exe" '--no-setup' -PassThru; [void]$Shell.Handle
  [void][Desk]::WaitVisible('Dock picture', 8000)
  # An alias may start the program as a process of its own.
  $script:App = Get-Process shell-layer | Select-Object -First 1; [void]$App.Handle
}
function Up { (Wait-For { [Walls]::Get() -like "$data*" }) -and (Wait-For { [Desk]::Taskbar() -band 1 }) }
function Same { (Wait-For { [Desk]::Taskbar() -eq $bar -and [Desk]::Work() -eq $work }) -and [Walls]::Get() -eq $mine -and [Walls]::Place() -eq $place }
function Now { "taskbar $([Desk]::Taskbar()) of $bar, work area $([Desk]::Work()) of $work, wallpaper back: $([Walls]::Get() -eq $mine), exit code $(if ($App.HasExited) { $App.ExitCode } else { 'still running' })" }
function Clean { [IO.File]::ReadAllText("$claude\settings.json") -eq $theirs -and -not (Test-Path "$codex\hooks.json") }
function Hooked { (Wait-For { [IO.File]::ReadAllText("$claude\settings.json") -match 'agent-hook' }) -and (Wait-For { Test-Path "$codex\hooks.json" }) }
function Find($t, $n) { $h = [Desk]::FindWindowW('ShellLayer.Surface', $t); if ($h -ne 0) { [System.Windows.Automation.AutomationElement]::FromHandle($h).FindFirst('Descendants', (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, $n))) } }
# What can be pressed: a button, a switch, or a page in the list at the side.
function Press($n) {
  if (-not (Wait-For { Find $title $n })) { return $false }
  $e = Find $title $n; $p = $null
  foreach ($k in [System.Windows.Automation.InvokePattern], [System.Windows.Automation.TogglePattern], [System.Windows.Automation.SelectionItemPattern]) {
    if ($e.TryGetCurrentPattern($k::Pattern, [ref]$p)) { if ($p.Invoke) { $p.Invoke() } elseif ($p.Toggle) { $p.Toggle() } else { $p.Select() }; return $true }
  }
  $false
}
function Settings { Start-Process "$env:LOCALAPPDATA\Microsoft\WindowsApps\$family\shell-layer.exe" | Out-Null; [void](Wait-For { [Desk]::FindWindowW('ShellLayer.Surface', $title) -ne 0 }) }
function Connect { Settings; [void](Press 'Notch'); $ok = (Press 'Say when Claude Code waits') -and (Press 'Say when Codex waits'); $ok -and (Hooked) }
# So that one failure doesn't cause the next.
function Reset { if ([Walls]::Get() -ne $mine -or [Walls]::Place() -ne $place) { [Walls]::Set($mine, $place) }; if ([Desk]::Taskbar() -ne $bar) { Set-Taskbar $bar } }
function Remove { $t = [Diagnostics.Stopwatch]::StartNew(); Get-AppxPackage $name | Remove-AppxPackage; "NOTE removing took $($t.ElapsedMilliseconds) ms" }
$open = @(Get-Process SystemSettings -ErrorAction SilentlyContinue).Count
try {
  Install; Check 'the taskbar hides and our wallpaper is up' (Up) (Now)
  Check 'it runs as a package' ((Get-Identity $App) -like "$name*") (Get-Identity $App)
  Check 'Claude Code and Codex are connected' (Connect) ([IO.File]::ReadAllText("$claude\settings.json"))
  $command = (([IO.File]::ReadAllText("$claude\settings.json") | ConvertFrom-Json).hooks.Stop | Select-Object -First 1).hooks[0].command
  $p = Start-Process $command '--agent-hook' -PassThru -WindowStyle Hidden; Check 'and can start the path it was given' ($command -like "*\WindowsApps\$family\*" -and $p) $command
  if ($p -and -not $p.WaitForExit(5000)) { Stop-Process -Id $p.Id -ErrorAction SilentlyContinue }
  # A request waits for its answer only if it got through that path. Without its text, the program leaves at once.
  $say = @{ session_id = 'garden'; cwd = 'C:\work\garden'; hook_event_name = 'PermissionRequest'; tool_name = 'Bash'; tool_input = @{ command = 'git status' } } | ConvertTo-Json -Compress
  [IO.File]::WriteAllText("$codex\ask.txt", $say)
  $p = Start-Process $command '--agent-hook', 'codex' -RedirectStandardInput "$codex\ask.txt" -RedirectStandardOutput "$codex\answer.txt" -PassThru
  Check 'and what it asks gets through' (-not $p.WaitForExit(2500)); Stop-Process -Id $p.Id -ErrorAction SilentlyContinue
  Remove; Check 'uninstalling while it runs puts the desktop back' (Same) (Now)
  Check 'and Claude Code and Codex' (Clean)
  "NOTE it ended with code $(if ($App.HasExited) { $App.ExitCode }), where 0 means by itself"
  Check 'and leaves no files' (-not (Test-Path $data))

  Reset; Install; [void](Up); $on = Connect; [void](Press 'About')
  Check 'Settings offers to uninstall it' ($on -and (Press 'Uninstall'))
  Check 'which exits' ($App.WaitForExit(10000)); Check 'and puts the desktop back' (Same) (Now); Check 'and Claude Code and Codex' (Clean)
  Check 'and opens the apps in Windows Settings' (Wait-For { @(Get-Process SystemSettings -ErrorAction SilentlyContinue).Count })
  Remove; Check 'then Windows removes it' (-not (Test-Path $data) -and (Same)) (Now)

  Reset; Install; [void](Up); Start-Process "$env:LOCALAPPDATA\Microsoft\WindowsApps\$family\shell-layer.exe" '--quit'; [void]$App.WaitForExit(10000)
  Remove; Check 'uninstalling after an exit leaves the desktop as it was' (Same) (Now)
} finally {
  Get-Process shell-layer -ErrorAction SilentlyContinue | Where-Object { (Get-Identity $_) -like "$name*" } | Stop-Process -Force
  Get-AppxPackage $name | Remove-AppxPackage
  if ([Walls]::Get() -ne $mine -or [Walls]::Place() -ne $place) { [Walls]::Set($mine, $place) }
  if ([Desk]::Taskbar() -ne $first) { Set-Taskbar $first }
  $env:CLAUDE_CONFIG_DIR = $null; $env:CODEX_HOME = $null; Remove-Item $claude, $codex -Recurse -Force -ErrorAction SilentlyContinue
  if (-not $open) { Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -ErrorAction SilentlyContinue }
}
$bar, $work = $first, $space
Check 'your desktop is as before' (Same) (Now)
"$fail failed"
