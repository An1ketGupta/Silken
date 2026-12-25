# Does opening Settings leave memory behind? Opens and closes it 15 times with everything on, without the Control Center, and without the dock.
# Uses neither the mouse nor the keyboard, but its windows take the focus. About two minutes.
# -Times 50 -Without nothing shows whether growth levels off, in about three minutes.
param([int]$Times = 15, [string[]]$Without = @('nothing', 'control_center', 'dock'))
. "$PSScriptRoot\desk.ps1"
Add-Type -Name Post -Namespace L -MemberDefinition '[DllImport("user32.dll")]public static extern bool PostMessageW(IntPtr h,uint m,IntPtr w,IntPtr l);' -ErrorAction SilentlyContinue
function Win { [Desk]::FindWindowW('ShellLayer.Surface', "$Product Settings") }
function Until([scriptblock]$t) { $w = [Diagnostics.Stopwatch]::StartNew(); while (-not (& $t)) { if ($w.ElapsedMilliseconds -gt 5000) { throw 'Settings did not open or close in time' }; Start-Sleep -Milliseconds 30 } }
foreach ($off in $Without) {
  $data = "$Root\scratch\leak-$off"; Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $data | Out-Null
  [IO.File]::WriteAllText("$data\settings.toml", "welcomed = true`n$(if ($off -ne 'nothing') { "[$off]`nenabled = false`n" })")
  # Waits for the bar, because the dock may be off.
  $script:Shell = Start-Process $Exe "--no-setup --data `"$data`"" -PassThru; [void][Desk]::WaitVisible('Top bar', 5000); [void][Desk]::Calm(8000)
  try {
    Start-Sleep 4; $seen = @((Get-Usage).PrivateMB)
    foreach ($n in 1..$Times) {
      Start-Process $Exe "--data `"$data`""; Until { (Win) -ne 0 }; Start-Sleep -Milliseconds 250
      1..7 | ForEach-Object { [void][L.Post]::PostMessageW((Win), 0x100, 0x28, 0); Start-Sleep -Milliseconds 40 } # Down, to every page
      [void][L.Post]::PostMessageW((Win), 0x10, 0, 0); Until { (Win) -eq 0 }; Start-Sleep -Milliseconds 900
      $seen += (Get-Usage).PrivateMB
    }
    $u = Get-Usage; Start-Sleep 5
    # The average of three readings, because a single one can be off by a megabyte.
    $early = ($seen[3..5] | Measure-Object -Average).Average; $late = ($seen[($Times - 2)..$Times] | Measure-Object -Average).Average
    "Off: $off. $($seen -join ' ') MB; grew {0:n2} MB each time after the third; {1} handles; $((Get-Usage).PrivateMB) MB after 5 s" -f (($late - $early) / ($Times - 5)), $u.Handles
  } finally { Stop-Shell }
}
