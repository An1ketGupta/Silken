# Animation smoothness while hovering, and memory after heavy use. Takes over the mouse for about a minute.
. "$PSScriptRoot\desk.ps1"
Add-Type -TypeDefinition @'
using System;using System.Collections.Generic;using System.Diagnostics;using System.Runtime.InteropServices;using System.Threading;
public class Frames{
 [DllImport("dwmapi.dll")]static extern int DwmFlush();
 static volatile bool on;static Thread t;static List<double> ms;
 public static void Start(){ms=new List<double>();on=true;t=new Thread(()=>{var w=Stopwatch.StartNew();DwmFlush();double a=w.Elapsed.TotalMilliseconds;while(on){DwmFlush();double b=w.Elapsed.TotalMilliseconds;ms.Add(b-a);a=b;}});t.Priority=ThreadPriority.Highest;t.Start();}
 public static string Stop(){on=false;t.Join();ms.Sort();int n=ms.Count;double m=ms[n/2];int late=0;foreach(var x in ms)if(x>1.5*m)late++;return string.Format("{0} frames, typical {1:0.0} ms, 99% within {2:0.0} ms, late {3} ({4:0.00}%)",n,m,ms[(int)(n*.99)],late,100.0*late/n);}
}
'@ -ErrorAction SilentlyContinue
Start-Shell "$Root\scratch\stress"
try {
  Start-Sleep 2; [Frames]::Start(); Start-Sleep 6; "still:    $([Frames]::Stop())"
  $c = Get-Controls | Where-Object { $_.Window -eq 'Dock' -and $_.Type -eq 'Button' }; $l = $c[0].X; $r = $c[-1].X; $y = $c[0].Y
  [Desk]::Glide(960, 500, $l, $y, 10); [Frames]::Start()
  1..5 | ForEach-Object { [Desk]::Glide($l, $y, $r, $y, 60); [Desk]::Glide($r, $y, $l, $y, 60) }
  "hovering: $([Frames]::Stop())"
  # Equal rounds: a leak keeps climbing, a cache levels off.
  $m = foreach ($k in 1..4) {
    1..3 | ForEach-Object { [Desk]::Glide($l, $y, $r, $y, 20); [Desk]::Click($true); Start-Sleep -Milliseconds 250; [Desk]::Keys(0x1B); Start-Sleep -Milliseconds 150; foreach ($i in $c[0..3]) { [Desk]::Glide($r, $y, $i.X, $y, 6); Start-Sleep -Milliseconds 550 }; [Desk]::Glide($l, $y, $l, 500, 6) }
    $u = Get-Usage; "$($u.PrivateMB) MB/$($u.Handles) handles"
  }
  "rounds:   $($m -join ', ')"
} finally { Stop-Shell }
