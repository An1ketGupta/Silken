# Uninstalling puts the real taskbar and wallpaper back, also after a crash. Changes both for a few seconds. Doesn't use the mouse.
# Everything else that uninstalling does is in test-setup.ps1.
. "$PSScriptRoot\desk.ps1"
. "$PSScriptRoot\walls.ps1"
$script:fail = 0
function Check($n, $ok, $d = '') { if ($ok) { "PASS $n" } else { $script:fail++; "FAIL $n $d" } }
function Wait-For([scriptblock]$t, [int]$ms = 6000) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.ElapsedMilliseconds -lt $ms) { if (& $t) { return $true }; Start-Sleep -Milliseconds 80 }; $false }
if (Get-Process shell-layer -ErrorAction SilentlyContinue) { throw 'NOT STARTED: a copy of the app is running. Exit it first, so that the desktop is really yours' }
$mine, $place, $bar, $work = [Walls]::Get(), [Walls]::Place(), [Desk]::Taskbar(), [Desk]::Work()
if ([Walls]::Status() -band 2 -or $mine -match 'IrisService|ContentDeliveryManager') { 'SKIPPED: this PC shows a slideshow or Windows Spotlight, which can not be put back'; return }
if ($mine -and -not (Test-Path $mine)) { 'SKIPPED: the file of the current wallpaper is gone, so this test could not put it back'; return }
$data = "$Root\scratch\test-leave"; $claude = "$Root\scratch\test-leave-claude"
function Fresh {
  foreach ($d in $data, $claude) { Remove-Item $d -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $d | Out-Null }
  [IO.File]::WriteAllText("$data\settings.toml", "welcomed = true`nmode = `"light`"`nwallpaper = true`nhide_taskbar = true`n")
}
function Uninstall { $p = Start-Process $Exe "--uninstall --data `"$data`"" -PassThru; [void]$p.Handle; if ($p.WaitForExit(30000)) { $p.ExitCode } else { Stop-Process -Id $p.Id; 'hangs' } }
function Up { (Wait-For { [Walls]::Get() -like "$data*" }) -and (Wait-For { [Desk]::Taskbar() -band 1 }) }
function Same { (Wait-For { [Desk]::Taskbar() -eq $bar -and [Desk]::Work() -eq $work }) -and [Walls]::Get() -eq $mine -and [Walls]::Place() -eq $place }
function Now { "taskbar $([Desk]::Taskbar()) of $bar, work area $([Desk]::Work()) of $work, wallpaper back: $([Walls]::Get() -eq $mine)" }
$env:CLAUDE_CONFIG_DIR = $claude
$copy = "$Root\scratch\test-leave-picture.jpg"
try {
  Fresh; Start-Shell $data; Check 'the taskbar hides and our wallpaper is up' (Up) (Now)
  $code = Uninstall; Check 'uninstalling while it runs puts both back' ($code -eq 0 -and (Same)) "$code, $(Now)"
  Check 'and leaves no files' (-not (Test-Path $data)) ((Get-ChildItem $data -ErrorAction SilentlyContinue).Name -join ', ')

  Fresh; Start-Shell $data; [void](Up)
  Stop-Process -Id $Shell.Id -Force; [void]$Shell.WaitForExit(3000); Start-Sleep -Milliseconds 500
  Check 'after a crash they are still ours' ([Walls]::Get() -like "$data*" -and [Desk]::Taskbar() -band 1) (Now)
  $code = Uninstall; Check 'uninstalling after a crash puts both back' ($code -eq 0 -and (Same)) "$code, $(Now)"

  # The user had deleted the file of their picture. Windows and we have the only copies.
  Fresh; Start-Shell $data; [void](Up); Stop-Shell
  Copy-Item "$data\wallpaper-light.jpg" $copy -Force; [Walls]::Set($copy, $place); Start-Sleep 1; Remove-Item $copy
  Fresh; Start-Shell $data; Check 'our wallpaper is up over a deleted picture' (Up) (Now)
  $code = Uninstall; $now = [Walls]::Get()
  Check 'a deleted picture is kept, because it is on the desktop' ($code -eq 0 -and (Test-Path $now) -and ((Get-ChildItem $data).Name -join ',') -eq 'wallpaper-yours.jpg') "$code, $((Get-ChildItem $data -ErrorAction SilentlyContinue).Name -join ', ')"
} finally {
  if ($Shell -and -not $Shell.HasExited) { Stop-Process -Id $Shell.Id -Force }
  if ([Walls]::Get() -ne $mine -or [Walls]::Place() -ne $place) { [Walls]::Set($mine, $place) }
  if ([Desk]::Taskbar() -ne $bar) { [void](Uninstall) }
  $env:CLAUDE_CONFIG_DIR = $null
  foreach ($d in $data, $claude, $copy) { Remove-Item $d -Recurse -Force -ErrorAction SilentlyContinue }
}
Check 'your desktop is as before' (Same) (Now)
"$fail failed"
