# Shows the Control Center in dark, light and high contrast with a silent track playing, and saves pictures to scratch\panel-<look>.png.
# Left: opened from the keyboard. Right: with the pointer on a tile. Takes over the mouse. Windows' own theme isn't touched.
. "$PSScriptRoot\desk.ps1"
$script:fail = 0
function Check($n, $ok, $d = '') { if ($ok) { "PASS $n" } else { $script:fail++; "FAIL $n $d" } }
function Panel { Get-Controls | Where-Object Window -eq 'Control Center' }
# Reading a window that is just closing can fail, so try again.
function Until([scriptblock]$t, [int]$ms = 4000) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.ElapsedMilliseconds -lt $ms) { try { if (& $t) { return $true } } catch { }; Start-Sleep -Milliseconds 50 }; $false }
# Your own music would be in the pictures.
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$as = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
$mt = [Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager, Windows.Media.Control, ContentType = WindowsRuntime]
$k = $as.MakeGenericMethod($mt).Invoke($null, @($mt::RequestAsync())); [void]$k.Wait(3000)
if (@($k.Result.GetSessions()).Count) { throw 'NOT STARTED: another app has media open. Close it first' }

$d = "$Root\scratch\panel"; New-Item -ItemType Directory $d -Force | Out-Null; Remove-Item "$d\*" -Recurse -Force
$player = Start-Process "$PSHOME\powershell.exe" "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$PSScriptRoot\media.ps1`" -Seconds 45 -Title `"Silent Test with a title that is far too long to fit`"" -PassThru
try {
  foreach ($look in 'dark', 'light', 'contrast') {
    [IO.File]::WriteAllText("$d\settings.toml", "mode = `"$(if ($look -eq 'light') { 'light' } else { 'dark' })`"`n")
    $script:Shell = Start-Process $Exe "--no-setup $(if ($look -eq 'contrast') { '--look contrast' }) --data `"$d`"" -PassThru
    [void][Desk]::WaitVisible('Dock picture', 5000); Start-Sleep -Milliseconds 300; [void][Desk]::Calm(8000)
    try {
      [void](Until { Get-Controls | Where-Object Name -like '*Silent Test*' } 14000)
      [Desk]::Keys(0x11, 0x12, 0x43); Check "$look`: shows the track" (Until { Panel | Where-Object Name -like 'Silent Test*' })
      $c = @(Panel | Where-Object Name -ne ''); $names = $c.Name
      Check "$look`: has the media buttons" (($names -contains 'Previous track') -and ($names -contains 'Pause') -and ($names -contains 'Next track')) ($names -join ', ')
      Start-Sleep -Milliseconds 400 # The opening animation.
      # In the second and third look the pointer still rests on a tile from the look before.
      $on = [System.Windows.Automation.AutomationElement]::FocusedElement.Current.Name; Check "$look`: a resting pointer leaves the keyboard alone" ($on -match '^(Wi-Fi|Network),') $on
      $x = ($c | ForEach-Object { [int]($_.Rect -split '[ ,x]')[0] } | Measure-Object -Minimum).Minimum - 20; $y = 44; $low = ($c.Y | Measure-Object -Maximum).Maximum + 40
      [Desk]::Shot($x, $y, 1920 - $x, $low - $y, "$d\a.png")
      $tile = $c | Where-Object Name -eq 'Show desktop'; [Desk]::Glide(960, 500, $tile.X, $tile.Y, 12); Start-Sleep -Milliseconds 300
      [Desk]::Shot($x, $y, 1920 - $x, $low - $y, "$d\b.png")
      # A panel that stops growing halfway is cut off at the left and the bottom. The card with the track must have its colour at both ends.
      if ($look -ne 'contrast') {
        $m = [Drawing.Bitmap]::FromFile("$d\a.png"); $card = if ($look -eq 'light') { 255, 255, 255 } else { 28, 34, 40 }
        $seen = foreach ($n in 'Silent Test*', 'Next track') { $r = ($c | Where-Object Name -like $n).Rect -split '[ ,x]'; $m.GetPixel([int]$r[0] + [int]([int]$r[2] / 2) - $x, [int]$r[1] + 2 - $y) }; $m.Dispose()
        Check "$look`: the whole panel is there" (-not ($seen | Where-Object { [Math]::Abs($_.R - $card[0]) + [Math]::Abs($_.G - $card[1]) + [Math]::Abs($_.B - $card[2]) -gt 6 })) ($seen -join ', ')
      }
      $a = [Drawing.Image]::FromFile("$d\a.png"); $b = [Drawing.Image]::FromFile("$d\b.png"); $both = New-Object Drawing.Bitmap ($a.Width * 2), $a.Height; $g = [Drawing.Graphics]::FromImage($both)
      $g.DrawImage($a, 0, 0, $a.Width, $a.Height); $g.DrawImage($b, $a.Width, 0, $b.Width, $b.Height); $both.Save("$Root\scratch\panel-$look.png"); $g, $both, $a, $b | ForEach-Object { $_.Dispose() }
      [Desk]::Keys(0x1B); Check "$look`: Esc closes it" (Until { -not (Panel) })
    } finally { Stop-Shell }
  }
  Check 'nothing was logged' (-not (Test-Path "$d\logs\shell.log")) (Get-Content "$d\logs\shell.log" -ErrorAction SilentlyContinue)
} finally { [void]$player.WaitForExit(50000) } # It ends by itself and removes its file.
"$fail failed"
