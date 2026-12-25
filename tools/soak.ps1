# Watches memory and processor time while the app just runs, for example overnight or through a day's work. Never touches the mouse or keyboard.
#   tools\soak.ps1 -Hours 24            starts the release build with test settings, and stops it afterwards
#   tools\soak.ps1 -Hours 24 -Exe <path> uses another copy, so that building can go on
#   tools\soak.ps1 -Hours 24 -Running   watches the copy that is already running, and leaves it running
# The limits are 5 MB of growth in 24 hours and 0.1% of the processor. Numbers go to scratch\soak.csv as well.
param([double]$Hours = 24, [double]$EveryMinutes = 10, [switch]$Running, [string]$Exe)
$root = Split-Path $PSScriptRoot; if (-not $Exe) { $Exe = "$root\target\release\shell-layer.exe" }; $csv = "$root\scratch\soak.csv"
if ($Running) { $p = Get-Process shell-layer -ErrorAction Stop | Select-Object -First 1 } else { $p = Start-Process $exe "--no-setup --data `"$root\scratch\soak`"" -PassThru }
function Read-Now { $q = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$($p.Id)"; $h = Get-Process -Id $p.Id; [pscustomobject]@{ Time = Get-Date -Format s; MB = [math]::Round($q.WorkingSetPrivate / 1MB, 2); CpuMs = [int]$h.TotalProcessorTime.TotalMilliseconds; Handles = $h.HandleCount } }
try {
  if ($p.WaitForExit(300000)) { 'FAIL: the app ended before the first measurement, or someone closed it'; exit 1 } # The limits count from five minutes after starting.
  $w = [Diagnostics.Stopwatch]::StartNew(); $all = @(Read-Now); $all[0] | Export-Csv $csv -NoTypeInformation
  while ($w.Elapsed.TotalHours -lt $Hours) { Start-Sleep -Seconds ([math]::Max(1, [math]::Min($EveryMinutes * 60, ($Hours - $w.Elapsed.TotalHours) * 3600))); if ($p.HasExited) { 'FAIL: the app ended by itself'; exit 1 }; $all += Read-Now; $all[-1] | Export-Csv $csv -NoTypeInformation -Append }
  $a, $b = $all[0], $all[-1]
  "{0:n2} hours: memory {1} -> {2} MB, highest {3}; handles {4} -> {5}; processor {6:n4}% of the whole PC, {7} ms in total since starting" -f $w.Elapsed.TotalHours, $a.MB, $b.MB, ($all.MB | Measure-Object -Maximum).Maximum, $a.Handles, $b.Handles, (($b.CpuMs - $a.CpuMs) / $w.ElapsedMilliseconds * 100 / [Environment]::ProcessorCount), $b.CpuMs
  if ($Hours -ge 24) { if ($b.MB - $a.MB -lt 5) { 'PASS: under 5 MB of growth' } else { 'FAIL: 5 MB of growth or more' } }
} finally { if (-not $Running -and -not $p.HasExited) { Start-Process $exe '--quit' -Wait; if (-not $p.WaitForExit(5000)) { Stop-Process -Id $p.Id } } }
