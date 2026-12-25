# Animation smoothness while hovering, and memory after heavy use. Takes over the mouse for about a minute.
. "$PSScriptRoot\desk.ps1"
. "$PSScriptRoot\frames.ps1"
Start-Shell "$Root\scratch\stress"
try {
  Start-Sleep 2; [Frames]::Start(); Start-Sleep 6; "still:    $([Frames]::Stop())"
  $c = Get-Controls | Where-Object { $_.Window -eq 'Dock' -and $_.Type -eq 'Button' }; $l = $c[0].X; $r = $c[-1].X; $y = $c[0].Y
  [Desk]::Glide(960, 500, $l, $y, 10); [Frames]::Start()
  $u = Get-Usage; $w = [Diagnostics.Stopwatch]::StartNew()
  1..5 | ForEach-Object { [Desk]::Glide($l, $y, $r, $y, 60); [Desk]::Glide($r, $y, $l, $y, 60) }
  "hovering: $([Frames]::Stop()), {0:n1}% of one core" -f (((Get-Usage).CpuMs - $u.CpuMs) / $w.ElapsedMilliseconds * 100)
  # Equal rounds: a leak keeps climbing, a cache levels off.
  $m = foreach ($k in 1..4) {
    1..3 | ForEach-Object { [Desk]::Glide($l, $y, $r, $y, 20); [Desk]::Click($true); Start-Sleep -Milliseconds 250; [Desk]::Keys(0x1B); Start-Sleep -Milliseconds 150; foreach ($i in $c[0..3]) { [Desk]::Glide($r, $y, $i.X, $y, 6); Start-Sleep -Milliseconds 550 }; [Desk]::Glide($l, $y, $l, 500, 6) }
    $u = Get-Usage; "$($u.PrivateMB) MB/$($u.Handles) handles"
  }
  "rounds:   $($m -join ', ')"
} finally { Stop-Shell }
