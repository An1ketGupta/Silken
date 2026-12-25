# What our glass costs: graphics and power with the app off, with glass and with solid colour. Doesn't use the mouse. About five minutes.
# Windows draws the blur in its own process, so this looks at that process and at the whole PC. Run it plugged in or not, but leave the PC alone.
. "$PSScriptRoot\desk.ps1"
Add-Type -AssemblyName System.Windows.Forms
$data = "$Root\scratch\measure-glass"; New-Item -ItemType Directory $data -Force | Out-Null
$dwm = (Get-Process dwm | Sort-Object Id | Select-Object -First 1).Id
# Something that never stops moving behind the bar and the dock, which is the worst case. It is a little smaller than the screen, or our pieces would hide.
$moving = {
  Add-Type -AssemblyName System.Windows.Forms
  Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition 'public class Mv : System.Windows.Forms.Form { int n; public Mv() { DoubleBuffered = true; FormBorderStyle = System.Windows.Forms.FormBorderStyle.None; StartPosition = System.Windows.Forms.FormStartPosition.Manual; var t = new System.Windows.Forms.Timer { Interval = 15 }; t.Tick += (a, b) => { n += 8; Invalidate(); }; t.Start(); } protected override void OnPaint(System.Windows.Forms.PaintEventArgs e) { for (int x = -200; x < Width; x += 200) e.Graphics.FillRectangle(System.Drawing.Brushes.Teal, x + n % 200, 0, 100, Height); } }'
  $f = New-Object Mv; $s = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $f.Bounds = [System.Drawing.Rectangle]::new(10, 10, $s.Width - 20, $s.Height - 20); $f.BackColor = 'White'; [System.Windows.Forms.Application]::Run($f)
}
function Sample([int]$n) {
  $c = Get-Counter -Counter "\GPU Engine(pid_$($dwm)_*engtype_3D)\Utilization Percentage", '\Process(dwm)\% Processor Time', '\Energy Meter(RAPL_Package0_PKG)\Power', '\Energy Meter(RAPL_Package0_PP1)\Power' -SampleInterval 1 -MaxSamples $n -ErrorAction SilentlyContinue
  $sum = { param($like) $v = @($c | ForEach-Object { ($_.CounterSamples | Where-Object Path -like $like | Measure-Object CookedValue -Sum).Sum } | Sort-Object); $v[[int][math]::Floor($v.Count / 2)] }
  [pscustomobject]@{ Gpu = & $sum '*utilization*'; Cpu = & $sum '*processor time*'; Watts = (& $sum '*pkg*') / 1000; Graphics = (& $sum '*pp1*') / 1000 }
}
$all = foreach ($round in 1..3) { foreach ($how in 'off', 'glass', 'solid') {
  if ($how -ne 'off') { $script:Shell = Start-Process $Exe "--no-setup --data `"$data`" $(if ($how -eq 'solid') { '--look solid' })" -PassThru; [void][Desk]::WaitVisible('Dock picture', 5000) }
  try {
    [void][Desk]::Calm(8000); Start-Sleep 3
    foreach ($scene in 'still', 'moving') {
      if ($scene -eq 'moving') { $m = Start-Process "$PSHOME\powershell.exe" "-NoProfile -WindowStyle Hidden -EncodedCommand $([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($moving.ToString())))" -PassThru; Start-Sleep 4 }
      $s = Sample 8; $s | Add-Member How $how; $s | Add-Member Scene $scene; $s
      if ($scene -eq 'moving') { [Desk]::Shot(0, 0, 1920, 1080, "$Root\scratch\glass-$how.png"); Stop-Process -Id $m.Id }
    }
  } finally { if ($how -ne 'off') { Stop-Shell } }
} }
foreach ($scene in 'still', 'moving') { foreach ($how in 'off', 'glass', 'solid') {
  $s = $all | Where-Object { $_.How -eq $how -and $_.Scene -eq $scene }
  $f = { param($k) ($s.$k | ForEach-Object { '{0:n1}' -f $_ }) -join ' ' }
  "{0,-6} {1,-5}: Windows' graphics {2} %, its processor {3} % of one core, processor chip {4} W, its graphics part {5} W" -f $scene, $how, (& $f 'Gpu'), (& $f 'Cpu'), (& $f 'Watts'), (& $f 'Graphics')
} }
