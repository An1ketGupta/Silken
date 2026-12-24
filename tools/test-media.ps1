# Plays a silent track and checks how soon the bar shows it once Windows knows its title. Doesn't use the mouse.
# The first track after starting is the risky one, so the app restarts before most of them.
# The test player itself can take several seconds to tell Windows about the track; that isn't counted.
. "$PSScriptRoot\desk.ps1"
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$as = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
$mt = [Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager, Windows.Media.Control, ContentType = WindowsRuntime]
$pt = [Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties, Windows.Media.Control, ContentType = WindowsRuntime]
function Await($op, $type) { $k = $as.MakeGenericMethod($type).Invoke($null, @($op)); [void]$k.Wait(3000); $k.Result }
$m = Await ($mt::RequestAsync()) $mt
function Known { try { $s = $m.GetCurrentSession(); $s -and "$($s.GetPlaybackInfo().PlaybackStatus)" -eq 'Playing' -and (Await ($s.TryGetMediaPropertiesAsync()) $pt).Title -eq 'Silent Test' } catch { $false } }
function Shown { [bool](Get-Controls | Where-Object Name -like '*Silent Test*') }
$script:fail = 0; Start-Shell "$Root\scratch\media"
try {
  foreach ($n in 1..7) {
    if ($n -in 2..6) { Stop-Shell; Start-Shell "$Root\scratch\media" }
    $p = Start-Process "$PSHOME\powershell.exe" "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$PSScriptRoot\media.ps1`" -Seconds 6" -PassThru
    $t = [Diagnostics.Stopwatch]::StartNew(); while (-not (Known) -and $t.ElapsedMilliseconds -lt 14000) { Start-Sleep -Milliseconds 20 }
    if ($t.ElapsedMilliseconds -ge 14000) { "SKIPPED track $n`: the test player never told Windows about it"; [void]$p.WaitForExit(9000); continue }
    $start = $t.ElapsedMilliseconds; while (-not ($ok = Shown) -and $t.ElapsedMilliseconds - $start -lt 4000) { Start-Sleep -Milliseconds 20 }; $lag = $t.ElapsedMilliseconds - $start
    [void]$p.WaitForExit(12000); $t.Restart(); while (($left = Shown) -and $t.ElapsedMilliseconds -lt 4000) { Start-Sleep -Milliseconds 100 }
    if ($ok -and $lag -lt 1000 -and -not $left) { "PASS track $n shown $lag ms after Windows had it, and removed when it ended" } else { $script:fail++; "FAIL track $n shown=$ok after $lag ms, still there after ending=$left" }
  }
} finally { Stop-Shell }
"$fail failed"
