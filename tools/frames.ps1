# How evenly Windows draws the screen. A frame is late when it takes more than one and a half times as long as usual.
Add-Type -TypeDefinition @'
using System;using System.Collections.Generic;using System.Diagnostics;using System.Runtime.InteropServices;using System.Threading;
public class Frames{
 [DllImport("dwmapi.dll")]static extern int DwmFlush();
 static volatile bool on;static Thread t;static List<double> ms;
 public static void Start(){ms=new List<double>();on=true;t=new Thread(()=>{var w=Stopwatch.StartNew();DwmFlush();double a=w.Elapsed.TotalMilliseconds;while(on){DwmFlush();double b=w.Elapsed.TotalMilliseconds;ms.Add(b-a);a=b;}});t.Priority=ThreadPriority.Highest;t.Start();}
 public static string Stop(){on=false;t.Join();ms.Sort();int n=ms.Count;double m=ms[n/2];int late=0;foreach(var x in ms)if(x>1.5*m)late++;return string.Format("{0} frames, typical {1:0.0} ms, 99% within {2:0.0} ms, late {3} ({4:0.00}%), longest {5:0.0} ms",n,m,ms[(int)(n*.99)],late,100.0*late/n,ms[n-1]);}
}
'@ -ErrorAction SilentlyContinue
