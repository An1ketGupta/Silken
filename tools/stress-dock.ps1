# Looks for leaks and measures cost. Phase 1 idle, phase 2 constant hovering, phase 3 windows opening and closing.
. "$PSScriptRoot\desk.ps1"
$t = [Diagnostics.Stopwatch]::StartNew()
$script:Shell = Start-Process $Exe "--no-setup --data `"$Root\scratch\stress`"" -PassThru
[void][Desk]::WaitVisible('Dock picture', 5000)
"dock visible $($t.ElapsedMilliseconds) ms after starting the process"
try {
  Start-Sleep 4; $a = Get-Usage; Start-Sleep 12; $b = Get-Usage
  "idle: $($b.PrivateMB) MB private, $($b.CpuMs - $a.CpuMs) ms CPU in 12 s"
  $c = Get-Controls | Where-Object Type -eq Button; $l = $c[0].X; $r = $c[-1].X; $y = $c[0].Y
  [Desk]::Glide(960, 500, $l, $y, 10)
  1..2 | ForEach-Object { [Desk]::Glide($l, $y, $r, $y, 80); [Desk]::Glide($r, $y, $l, $y, 80) }
  $a = Get-Usage; $t.Restart()
  1..6 | ForEach-Object { [Desk]::Glide($l, $y, $r, $y, 80); [Desk]::Glide($r, $y, $l, $y, 80) }
  $s = $t.Elapsed.TotalSeconds; $b = Get-Usage
  "hovering: {0:n1}% of one core, memory {1} -> {2} MB, handles {3} -> {4}" -f (($b.CpuMs - $a.CpuMs) / $s / 10), $a.PrivateMB, $b.PrivateMB, $a.Handles, $b.Handles
  [Desk]::Glide($l, $y, 960, 500, 10)
  $a = Get-Usage
  1..3 | ForEach-Object { $p = Start-Process charmap -PassThru; Start-Sleep -Milliseconds 700; Stop-Process -Id $p.Id; Start-Sleep -Milliseconds 400 }
  Start-Sleep 2; $b = Get-Usage
  "3 apps opened and closed: memory $($a.PrivateMB) -> $($b.PrivateMB) MB, handles $($a.Handles) -> $($b.Handles)"
} finally { Stop-Shell }
