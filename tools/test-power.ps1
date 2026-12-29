# Drives the power items of the bar's menu with the mouse for about half a minute, beside your own copy. Restart and Shut down are only asked
# for, and cancelled. -Lock also locks the PC at the end, so you have to sign in again.
param([switch]$Lock)
$env:SHELL_COPY = 'test'
. "$PSScriptRoot\desk.ps1"
Add-Type -Name Desktop -Namespace S -MemberDefinition '[DllImport("user32.dll",SetLastError=true)]static extern IntPtr OpenInputDesktop(uint f,bool i,uint a);[DllImport("user32.dll")]static extern bool CloseDesktop(IntPtr h);[DllImport("user32.dll")]static extern bool SwitchDesktop(IntPtr h);public static bool Locked(){IntPtr h=OpenInputDesktop(0,false,0x100);if(h==IntPtr.Zero)return true;bool ok=SwitchDesktop(h);CloseDesktop(h);return !ok;}'
$data = "$Root\scratch\test-power"; Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $data -Force | Out-Null
[IO.File]::WriteAllText("$data\settings.toml", "[bar]`nhide = false`n[dock]`nenabled = false`n[launcher]`nenabled = false`n[start]`nenabled = false`n[overview]`nenabled = false`n[notch]`nenabled = false`n[ambient]`nenabled = false`n")
$script:fail = 0
function Check($n, $ok, $d = '') { if ($ok) { "PASS $n" } else { $script:fail++; "FAIL $n $d" } }
function Wait-For([scriptblock]$t, [int]$ms = 3000) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.ElapsedMilliseconds -lt $ms) { try { if (& $t) { return $true } } catch { }; Start-Sleep -Milliseconds 40 }; $false }
function Item($like) { Get-Controls | Where-Object { $_.Name -like $like -and $_.Type -eq 'MenuItem' } | Select-Object -First 1 }
$p = New-Object Desk+P2; [void][Desk]::GetCursorPos([ref]$p); $script:at = @($p.x, $p.y)
function Click-Item($like) { if (-not (Wait-For { Item $like })) { throw "STOPPED: no '$like' in the menu" }; Start-Sleep -Milliseconds 300; $c = Item $like; [Desk]::Glide($at[0], $at[1], $c.X, $c.Y, 12); $script:at = @($c.X, $c.Y); Start-Sleep -Milliseconds 150; [Desk]::Click($false) }
# Your own bar may be at the same place, so ours isn't clicked but asked.
$AE = [System.Windows.Automation.AutomationElement]
function Open-Menu {
  $c = New-Object System.Windows.Automation.PropertyCondition($AE::ProcessIdProperty, $Shell.Id)
  foreach ($w in $AE::RootElement.FindAll('Children', $c)) { if ($w.Current.Name -eq 'Top bar') { foreach ($x in $w.FindAll('Descendants', [System.Windows.Automation.Condition]::TrueCondition)) { if ($x.Current.Name -eq 'Main menu') { $x.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); return } } } }
  throw 'STOPPED: no menu on the bar'
}
Start-Shell $data
try {
  foreach ($n in @(@('Restart...', 'Restart now'), @('Shut down...', 'Shut down now'), @('Restart...', 'Restart now'))) {
    Open-Menu; Click-Item $n[0]
    Check "$($n[0]) asks first" (Wait-For { Item $n[1] })
    Start-Sleep -Milliseconds 1200; Check 'and the question stays' ([bool](Item $n[1])) "in front: $((Get-Process -Id ([Desk]::FrontPid())).ProcessName)"
    Click-Item 'Cancel'; Check 'Cancel closes it' (Wait-For { -not (Item $n[1]) })
  }
  if ($Lock) { Open-Menu; Click-Item 'Lock'; Check 'Lock locks the PC' (Wait-For { [S.Desktop]::Locked() } 6000) }
} finally { Stop-Shell }
$log = Get-Content "$data\logs\shell.log" -ErrorAction SilentlyContinue | Where-Object { $_ -notlike '*is taken by another app*' }
Check 'nothing was logged' (-not $log) $log
"$fail failed"
