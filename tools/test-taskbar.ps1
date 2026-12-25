# Windows 11 26H2 can put the taskbar at any edge and make it small. Goes through all of that with our pieces open, then puts your taskbar back.
# Uses Windows' own Settings page, not the mouse. Opens and closes that page. About three minutes.
. "$PSScriptRoot\desk.ps1"
$AE = [System.Windows.Automation.AutomationElement]; $script:fail = 0
function Check($n, $ok, $d = '') { if ($ok) { "PASS $n" } else { $script:fail++; "FAIL $n $d" } }
function Wait-For([scriptblock]$t, [int]$ms = 6000) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.ElapsedMilliseconds -lt $ms) { if (& $t) { return $true }; Start-Sleep -Milliseconds 100 }; $false }
Add-Type -Name B -Namespace S -MemberDefinition '[DllImport("user32.dll")]static extern bool GetWindowRect(IntPtr h,out R r);[DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern IntPtr FindWindowW(string c,string t);public struct R{public int l,t,r,b;}public static R Bar(){R r;GetWindowRect(FindWindowW("Shell_TrayWnd",null),out r);return r;}' -ErrorAction SilentlyContinue
function By($prop, $v) { New-Object System.Windows.Automation.PropertyCondition($prop, $v) }
if (Get-Process SystemSettings -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 }) { 'NOTE: Windows Settings was already open' }
Start-Process 'ms-settings:taskbar'
$page = $null; [void](Wait-For { $script:page = $AE::RootElement.FindFirst('Children', (By $AE::NameProperty 'Settings')); $page -and $page.FindFirst('Descendants', (By $AE::AutomationIdProperty 'SystemSettings_DesktopTaskbar_TaskView_ToggleSwitch')) } 10000)
function Item($id) { $page.FindFirst('Descendants', (By $AE::AutomationIdProperty $id)) }
if (-not (Item 'LocationGridView')) { # The section may be folded.
  $g = $page.FindAll('Descendants', (By $AE::AutomationIdProperty 'EntityItemButton')); foreach ($b in $g) { $p = $null; if ($b.TryGetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern, [ref]$p) -and "$($p.Current.ExpandCollapseState)" -eq 'Collapsed') { $p.Expand(); Start-Sleep -Milliseconds 500 } }
}
$sel = [System.Windows.Automation.SelectionItemPattern]::Pattern; $only = New-Object System.Windows.Automation.AndCondition((By $AE::ControlTypeProperty ([System.Windows.Automation.ControlType]::ListItem)), ([System.Windows.Automation.Condition]::TrueCondition))
function Edges { (Item 'LocationGridView').FindAll('Descendants', $only) }
function Edge-Now { (Edges | Where-Object { $_.GetCurrentPattern($sel).Current.IsSelected }).Current.Name }
function Set-Edge($e) { (Edges | Where-Object { $_.Current.Name -eq $e }).GetCurrentPattern($sel).Select() }
function Size-Box { Item 'SystemSettings_DesktopTaskbar_TaskbarSize_ComboBox' }
function Size-Now { (Size-Box).GetCurrentPattern([System.Windows.Automation.SelectionPattern]::Pattern).Current.GetSelection()[0].Current.Name }
function Sizes { $b = Size-Box; $x = $b.GetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern); $x.Expand(); Start-Sleep -Milliseconds 500; $b.FindAll('Descendants', $only) }
function Set-Size($s) { $i = Sizes | Where-Object { $_.Current.Name -eq $s }; $i.GetCurrentPattern($sel).Select(); Start-Sleep -Milliseconds 300; try { (Size-Box).GetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern).Collapse() } catch {} }
function At { $r = [S.B]::Bar(); if ($r.r - $r.l -gt $r.b - $r.t) { if ($r.t -le 0) { 'Top' } else { 'Bottom' } } elseif ($r.l -le 0) { 'Left' } else { 'Right' } }
# Every control of ours that touches the taskbar. One that hides itself may come up over them.
function Under { if ([Desk]::Taskbar() -eq 1) { return }; $t = [S.B]::Bar(); Get-Controls | Where-Object { $_.Window -in 'Dock', 'Top bar' -and $_.Rect -match '^(-?[\d.]+),(-?[\d.]+) ([\d.]+)x([\d.]+)' } | Where-Object { [void]($_.Rect -match '^(-?[\d.]+),(-?[\d.]+) ([\d.]+)x([\d.]+)'); [double]$l, [double]$u, [double]$w, [double]$h = $Matches[1..4]; $l -lt $t.r -and $l + $w -gt $t.l -and $u -lt $t.b -and $u + $h -gt $t.t } }
if (-not (Item 'LocationGridView')) { 'SKIPPED: this Windows can not move its taskbar'; return }

$edge, $size, $hides, $work = (Edge-Now), (Size-Now), [Desk]::Taskbar(), [Desk]::Work()
$names = @(Sizes | ForEach-Object { $_.Current.Name }); (Size-Box).GetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern).Collapse()
"yours: $edge, $size, hides itself: $hides. Sizes: $($names -join ', ')"
$data = "$Root\scratch\test-taskbar"; Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $data | Out-Null
try {
  foreach ($s in $names) { Set-Size $s; Start-Sleep -Milliseconds 800
    foreach ($e in 'Bottom', 'Top', 'Left', 'Right') {
      $what = "$($e.ToLower()), $($s.ToLower())"
      Set-Edge $e; if (-not (Wait-For { (At) -eq $e })) { $script:fail++; "FAIL ${what}: Windows did not move it"; continue }
      [void][Desk]::Calm(8000); $before = [Desk]::Work(); $own = [Desk]::Taskbar() # Away from the bottom Windows never hides it.
      foreach ($dock in $(if ($e -in 'Left', 'Right') { 'bottom', $e.ToLower() } else { 'bottom' })) {
        "[dock]`nedge = `"$dock`"" | Set-Content "$data\settings.toml" -Encoding ascii
        Start-Shell $data
        $u = @(Under); Check "${what}: nothing of ours is under it, dock at the $dock" ($u.Count -eq 0 -and @(Get-Controls | Where-Object Window -eq 'Dock').Count -gt 0) "$($u.Name -join ', ')"
        [Desk]::Shot(0, 0, 1920, 1080, "$Root\scratch\taskbar-$e-$s-$dock.png")
        Stop-Shell; [void][Desk]::Calm(8000)
        Check "${what}: leaving gives the space back" (Wait-For { [Desk]::Work() -eq $before }) "$before -> $([Desk]::Work())"
      }
      # Asked to hide the taskbar. Windows only does that at the bottom.
      "hide_taskbar = true" | Set-Content "$data\settings.toml" -Encoding ascii
      Start-Shell $data; $on = [Desk]::Taskbar(); $u = @(Under); $r = [S.B]::Bar()
      "     ${what}, asked to hide: state $on, taskbar at $($r.l),$($r.t),$($r.r),$($r.b), $($u.Count) controls under it"
      [Desk]::Shot(0, 0, 1920, 1080, "$Root\scratch\taskbar-$e-$s-hidden.png")
      Stop-Shell; [void][Desk]::Calm(8000)
      Check "${what}: leaving restores it after hiding" (Wait-For { [Desk]::Taskbar() -eq $own -and [Desk]::Work() -eq $before -and (At) -eq $e }) "hides $([Desk]::Taskbar()), $before -> $([Desk]::Work()), $(At)"
    }
  }
  # Moved while we run.
  Set-Edge 'Bottom'; [void](Wait-For { (At) -eq 'Bottom' }); [void][Desk]::Calm(8000)
  Remove-Item "$data\settings.toml"; Start-Shell $data
  foreach ($e in 'Top', 'Left', 'Right', 'Bottom') { Set-Edge $e; [void](Wait-For { (At) -eq $e }); [void][Desk]::Calm(8000); Start-Sleep 1; $u = @(Under); Check "moved to the $($e.ToLower()) while we run: nothing of ours is under it" ($u.Count -eq 0) ($u.Name -join ', ') }
  Stop-Shell
} finally {
  if ($Shell -and -not $Shell.HasExited) { Stop-Shell }
  try { Set-Size $size; Start-Sleep -Milliseconds 500 } finally { Set-Edge $edge }
  [void](Wait-For { (At) -eq $edge }); [void][Desk]::Calm(8000)
}
Check 'your taskbar is as it was' ((Edge-Now) -eq $edge -and (Size-Now) -eq $size -and [Desk]::Taskbar() -eq $hides -and (Wait-For { [Desk]::Work() -eq $work })) "$(Edge-Now), $(Size-Now), $([Desk]::Taskbar()), $work -> $([Desk]::Work())"
($page.FindFirst('Descendants', (By $AE::AutomationIdProperty 'Close'))).GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
"$fail failed"
