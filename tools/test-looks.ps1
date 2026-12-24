# Screenshots of light mode and of a simulated second monitor with larger scaling. Takes over the mouse.
. "$PSScriptRoot\desk.ps1"
$work0 = [Desk]::Work(); $script:fail = 0
function Check($n, $ok, $d = '') { if ($ok) { "PASS $n" } else { $script:fail++; "FAIL $n $d" } }
function Click-On($c) { [Desk]::Glide(960, 500, $c.X, $c.Y, 12); Start-Sleep -Milliseconds 150; [Desk]::Click($false); Start-Sleep -Milliseconds 450 }
$d = "$Root\scratch\looks"; Remove-Item $d -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $d | Out-Null
"mode = `"light`"`n[dock]`nedge = `"right`"" | Set-Content "$d\settings.toml" -Encoding ascii
Start-Shell $d
try {
  Click-On (Get-Controls | Where-Object Name -eq 'Main menu' | Select-Object -First 1)
  [Desk]::Shot(0, 0, 1920, 1080, "$Root\scratch\light.png"); [Desk]::Keys(0x1B)
  $c = @(Get-Controls); $bar = $c | Where-Object Window -eq 'Top bar'; $dock = $c | Where-Object Window -eq 'Dock'
  Check 'right dock is below the bar' ($dock -and ($dock.Y | Measure-Object -Minimum).Minimum -gt ($bar.Y | Measure-Object -Maximum).Maximum)
} finally { Stop-Shell }
Remove-Item "$d\settings.toml"
$script:Shell = Start-Process $Exe "--no-setup --split --data `"$d`"" -PassThru; Start-Sleep -Milliseconds 600; [void][Desk]::Calm(8000)
try {
  $m = @(Get-Controls | Where-Object Name -eq 'Main menu')
  Check 'one bar per monitor' ($m.Count -eq 2) $m.Count
  $r = $m | Sort-Object X | Select-Object -Last 1
  Click-On $r
  Click-On (Get-Controls | Where-Object Name -eq 'Restart...' | Select-Object -First 1)
  $q = Get-Controls | Where-Object Name -eq 'Cancel' | Select-Object -First 1
  Check 'restart question opens on the monitor you used' ($q -and $q.X -gt 960) $q.X
  [Desk]::Shot(0, 0, 1920, 400, "$Root\scratch\split.png"); [Desk]::Keys(0x1B)
} finally { Stop-Shell }
# High contrast colours without animations. Windows' own theme isn't touched.
$script:Shell = Start-Process $Exe "--no-setup --look contrast,still --data `"$d`"" -PassThru; Start-Sleep -Milliseconds 600; [void][Desk]::Calm(8000)
try {
  $r = Get-Controls | Where-Object Name -like 'Recycle Bin*' | Select-Object -First 1
  [Desk]::Glide(960, 500, $r.X, $r.Y, 12); Start-Sleep -Milliseconds 300
  Click-On (Get-Controls | Where-Object Name -eq 'Main menu' | Select-Object -First 1)
  Check 'menu opens in high contrast' ([bool](Get-Controls | Where-Object Name -eq 'Lock'))
  $lock = Get-Controls | Where-Object Name -eq 'Lock'; [Desk]::Glide(100, 100, $lock.X, ($lock.Y - 54), 8); Start-Sleep -Milliseconds 200
  [Desk]::Shot(0, 0, 1920, 1080, "$Root\scratch\contrast.png"); [Desk]::Keys(0x1B)
} finally { Stop-Shell }
[void][Desk]::Calm(8000)
Check 'space is given back' ([Desk]::Work() -eq $work0) ([Desk]::Work())
Check 'nothing was logged' (-not (Test-Path "$d\logs\shell.log")) (Get-Content "$d\logs\shell.log" -ErrorAction SilentlyContinue)
"$fail failed"
