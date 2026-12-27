# Our wallpaper goes up, follows light and dark, and the user's own comes back. Changes the wallpaper for a few seconds. Doesn't use the mouse.
. "$PSScriptRoot\desk.ps1"
. "$PSScriptRoot\walls.ps1"
$script:fail = 0
function Check($n, $ok, $d = '') { if ($ok) { "PASS $n" } else { $script:fail++; "FAIL $n $d" } }
function Wait-For([scriptblock]$t, [int]$ms = 6000) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.ElapsedMilliseconds -lt $ms) { if (& $t) { return $true }; Start-Sleep -Milliseconds 80 }; $false }
$mine, $place = [Walls]::Get(), [Walls]::Place()
if ([Walls]::Status() -band 2 -or $mine -match 'IrisService|ContentDeliveryManager') { 'SKIPPED: this PC shows a slideshow or Windows Spotlight, which can not be put back'; return }
if ($mine -and -not (Test-Path $mine)) { 'SKIPPED: the file of the current wallpaper is gone, so this test could not put it back'; return }
$data = "$Root\scratch\test-wallpaper"; Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $data | Out-Null
function Want($mode, $on, $theme = 'tide') { [IO.File]::WriteAllText("$data\settings.toml", "welcomed = true`ntheme = `"$theme`"`nmode = `"$mode`"`nwallpaper = $on`n") }
try {
  Want 'light' 'true'; Start-Shell $data
  Check 'our wallpaper goes up' (Wait-For { [Walls]::Get() -like '*wallpaper-light.jpg' }) ([Walls]::Get())
  [Desk]::Shot(0, 0, 1920, 1080, "$Root\scratch\wallpaper-light.png")
  Stop-Shell; Check 'exiting puts yours back' ([Walls]::Get() -eq $mine -and [Walls]::Place() -eq $place) ([Walls]::Get())
  Want 'dark' 'true'; Start-Shell $data
  Check 'dark has its own' (Wait-For { [Walls]::Get() -like '*wallpaper-dark.jpg' }) ([Walls]::Get())
  [Desk]::Shot(0, 0, 1920, 1080, "$Root\scratch\wallpaper-dark.png")
  Stop-Process -Id $Shell.Id -Force; Start-Sleep -Milliseconds 500; Want 'dark' 'false'
  Start-Shell $data; Check 'after a crash the next start puts yours back' (Wait-For { [Walls]::Get() -eq $mine }) ([Walls]::Get()); Stop-Shell
  # A theme that draws its own. The pictures of the one before go.
  Want 'dark' 'true' 'nord'; Start-Shell $data
  Check 'another theme has its own' (Wait-For { [Walls]::Get() -like '*wallpaper-nord-dark.jpg' }) ([Walls]::Get())
  Check 'and the last theme leaves nothing behind' (Wait-For { -not (Test-Path "$data\wallpaper-dark.jpg") }) ((Get-ChildItem $data).Name -join ',')
  [Desk]::Shot(0, 0, 1920, 1080, "$Root\scratch\wallpaper-nord.png")
  Stop-Shell; Check 'exiting puts yours back from there, too' ([Walls]::Get() -eq $mine -and [Walls]::Place() -eq $place) ([Walls]::Get())
  # Someone picks another wallpaper while ours is up.
  Want 'light' 'true'; Start-Shell $data; [void](Wait-For { [Walls]::Get() -like '*wallpaper-light.jpg' })
  $other = "$data\another.jpg"; Copy-Item "$data\wallpaper-light.jpg" $other; [Walls]::Set($other, $place); Start-Sleep -Milliseconds 500
  Stop-Shell; Check 'a wallpaper chosen meanwhile is left alone' ([Walls]::Get() -eq $other) ([Walls]::Get())
} finally { if ($Shell -and -not $Shell.HasExited) { Stop-Process -Id $Shell.Id }; if ([Walls]::Get() -ne $mine -or [Walls]::Place() -ne $place) { [Walls]::Set($mine, $place) } }
Check 'your wallpaper is back' ([Walls]::Get() -eq $mine -and [Walls]::Place() -eq $place) ([Walls]::Get())
Check 'nothing was logged' (-not (Test-Path "$data\logs\shell.log")) (Get-Content "$data\logs\shell.log" -ErrorAction SilentlyContinue)
"$fail failed"
