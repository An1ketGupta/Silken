# Crash reports: what is written, how the user hears of it, and how it is deleted. About a minute.
# Uses neither the mouse nor the keyboard: it only sends messages to our own windows. Settings takes the focus, but no piece is shown.
. "$PSScriptRoot\desk.ps1"
Add-Type -Name P -Namespace L -MemberDefinition '[DllImport("user32.dll")]public static extern bool PostMessageW(IntPtr h,uint m,IntPtr w,IntPtr l);' -ErrorAction SilentlyContinue
$script:fail = 0; $data = "$Root\scratch\test-crash"
Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $data | Out-Null
$only = "welcomed = true`ncrash_reports = true`n" + (('dock', 'bar', 'control_center', 'overview' | ForEach-Object { "[$_]`nenabled = false`n" }) -join '')
[IO.File]::WriteAllText("$data\settings.toml", $only)
$bar = [Desk]::Taskbar(); $work = [Desk]::Work()

function Check($n, $ok, $d = '') { if ($ok) { "PASS $n" } else { $script:fail++; "FAIL $n $d" } }
function Wait-For([scriptblock]$until, [int]$ms = 5000) { $clock = [Diagnostics.Stopwatch]::StartNew(); while ($clock.ElapsedMilliseconds -lt $ms) { if (& $until) { return $true }; Start-Sleep -Milliseconds 60 }; $false }
function Win($t) { [Desk]::FindWindowW('ShellLayer.Surface', $t) }
function Texts($t) { $h = Win $t; if ($h -eq 0) { return @() }; try { @([System.Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Descendants', [System.Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name }) } catch { @() } }
function Shows($like, $t) { Wait-For { @(Texts $t) -like $like } }
function Press($name, $t) { $c = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, $name)
  $p = [System.Windows.Automation.AutomationElement]::FromHandle((Win $t)).FindFirst('Descendants', $c); $p.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke() }
function Run($more) { $script:Shell = Start-Process $Exe "--no-setup --data `"$data`" $more" -PassThru; $null = $Shell.Handle }
function Quit { if (-not $Shell.HasExited) { Start-Process $Exe '--quit' -Wait; if (-not $Shell.WaitForExit(4000)) { Stop-Process -Id $Shell.Id; Check 'exits in time' $false } } }
$settings = "$Product Settings"

try {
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
} finally { Quit }
Check 'the desktop is as before' ([Desk]::Taskbar() -eq $bar -and [Desk]::Work() -eq $work)
"$fail failed"
