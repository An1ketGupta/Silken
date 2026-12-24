# With the Control Center off, clicks each status item and checks that Windows opens something. Changes no setting. Takes over the mouse.
. "$PSScriptRoot\desk.ps1"
$script:fail = 0
function Check($n, $ok, $d = '') { if ($ok) { "PASS $n" } else { $script:fail++; "FAIL $n $d" } }
function FrontName { $p = Get-Process -Id ([Desk]::FrontPid()) -ErrorAction SilentlyContinue; "$($p.ProcessName): $([Desk]::Front())" }
New-Item -ItemType Directory "$Root\scratch\status" -Force | Out-Null
[IO.File]::WriteAllText("$Root\scratch\status\settings.toml", "[control_center]`nenabled = false`n")
Start-Shell "$Root\scratch\status"
# A Settings window that is already open isn't ours to change or close. Windows also keeps a
# sleeping copy after it is closed, so go by whether the dock sees a window.
$theirs = [bool](Get-Controls | Where-Object { $_.Window -eq 'Dock' -and $_.Name -match '^Settings, (running|active)' })
try {
  foreach ($i in @(@('*onnected*', 'network'), @('Volume*', 'volume'), @('Battery*', 'battery'), @("*$((Get-Date).ToString('d MMM'))*", 'clock'))) {
    $c = Get-Controls | Where-Object { $_.Type -eq 'Button' -and $_.Name -like $i[0] } | Select-Object -First 1
    if (-not $c) { "SKIPPED $($i[1]): not shown on this PC"; continue }
    if ($theirs -and $i[1] -in 'volume', 'battery') { "SKIPPED $($i[1]): Windows Settings is already open"; continue }
    [Desk]::Glide(960, 500, $c.X, $c.Y, 12); Start-Sleep -Milliseconds 200
    $before = FrontName; [Desk]::Click($false)
    $w = [Diagnostics.Stopwatch]::StartNew(); while ((FrontName) -eq $before -and $w.ElapsedMilliseconds -lt 5000) { Start-Sleep -Milliseconds 100 }
    Start-Sleep -Milliseconds 900; $now = FrontName
    Check "$($i[1]) opens a Windows control" ($now -ne $before) "still $now"
    "     $before -> $now"
    if ($now -like 'ApplicationFrameHost: Settings*' -and -not $theirs) { [void](Get-Process ApplicationFrameHost | Where-Object MainWindowTitle -eq 'Settings').CloseMainWindow() } elseif ($now -ne $before) { [Desk]::Keys(0x1B) }
    Start-Sleep -Milliseconds 700
  }
} finally { Stop-Shell }
"$fail failed"
