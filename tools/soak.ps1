# Watches memory and processor time while the app just runs, for example overnight or through a day's work. Never touches the mouse or keyboard.
#   tools\soak.ps1 -Hours 24            starts the release build with test settings, and stops it afterwards
#   tools\soak.ps1 -Hours 24 -Exe <path> uses another copy, so that building can go on
#   tools\soak.ps1 -Hours 24 -Running   watches the copy that is already running, and leaves it running
# Only hours in which the PC is awake count, so it may sleep in between.
# The limits are 5 MB of growth in 24 hours and 0.1% of the processor. Growth is the difference between the lowest memory in the first and in the last quarter: use makes it go up for a while, but only a leak raises the lowest. Numbers go to scratch\soak.csv as well.
param([double]$Hours = 24, [double]$EveryMinutes = 10, [switch]$Running, [string]$Exe)
$root = Split-Path $PSScriptRoot; if (-not $Exe) { $Exe = "$root\target\release\shell-layer.exe" }; $csv = "$root\scratch\soak.csv"
if ($Running) { $p = Get-Process shell-layer -ErrorAction Stop | Select-Object -First 1 } else { $p = Start-Process $exe "--no-setup --data `"$root\scratch\soak`"" -PassThru }
Add-Type -Name Awake -Namespace Soak -MemberDefinition '[DllImport("kernel32.dll")]public static extern bool QueryUnbiasedInterruptTime(out ulong t);' -ErrorAction SilentlyContinue
# Hours since Windows started, without sleep.
function Get-Awake { [uint64]$t = 0; [void][Soak.Awake]::QueryUnbiasedInterruptTime([ref]$t); $t / 3.6e10 }
function Read-Now { $q = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$($p.Id)"; $h = Get-Process -Id $p.Id; [pscustomobject]@{ Time = Get-Date -Format s; MB = [math]::Round($q.WorkingSetPrivate / 1MB, 2); CpuMs = [int]$h.TotalProcessorTime.TotalMilliseconds; Handles = $h.HandleCount } }
try {
  if ($p.WaitForExit(300000)) { 'FAIL: the app ended before the first measurement, or someone closed it'; exit 1 } # The limits count from five minutes after starting.
  $w = [Diagnostics.Stopwatch]::StartNew(); $from = Get-Awake; $all = @(Read-Now); $all[0] | Export-Csv $csv -NoTypeInformation
  while (($awake = (Get-Awake) - $from) -lt $Hours) { Start-Sleep -Seconds ([math]::Max(1, [math]::Min($EveryMinutes * 60, ($Hours - $awake) * 3600))); if ($p.HasExited) { 'FAIL: the app ended by itself'; exit 1 }; $all += Read-Now; $all[-1] | Export-Csv $csv -NoTypeInformation -Append }
  $a, $b = $all[0], $all[-1]; $part = [math]::Max(1, [int][math]::Floor($all.Count / 4))
  $low = { param($of) ($of.MB | Measure-Object -Minimum).Minimum }; $grew = (& $low $all[-$part..-1]) - (& $low $all[0..($part - 1)])
  "{0:n2} hours awake of {8:n2}: memory {1} -> {2} MB, highest {3}; handles {4} -> {5}; processor {6:n4}% of the whole PC, {7} ms in total since starting" -f $awake, $a.MB, $b.MB, ($all.MB | Measure-Object -Maximum).Maximum, $a.Handles, $b.Handles, (($b.CpuMs - $a.CpuMs) / ($awake * 3.6e6) * 100 / [Environment]::ProcessorCount), $b.CpuMs, $w.Elapsed.TotalHours
  "the lowest memory rose by {0:n2} MB between the first and the last quarter" -f $grew
  if ($Hours -ge 24) { if ($grew -lt 5) { 'PASS: under 5 MB of growth' } else { 'FAIL: 5 MB of growth or more' } }
} finally { if (-not $Running -and -not $p.HasExited) { Start-Process $exe '--quit' -Wait; if (-not $p.WaitForExit(5000)) { Stop-Process -Id $p.Id } } }
