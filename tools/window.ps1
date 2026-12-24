# Opens plain test windows that belong to one process. Usage: window.ps1 [-Titles a,b] [-Fullscreen] [-Seconds 60]
# -Minimized n minimises the last n windows. -Ask makes closing one ask a question first.
param([string]$Titles = 'Shell test A', [switch]$Fullscreen, [switch]$Maximized, [int]$Minimized = 0, [switch]$Ask, [int]$Seconds = 60)
Add-Type -AssemblyName System.Windows.Forms
$n = 0
$forms = foreach ($t in $Titles -split ',') {
  $f = New-Object System.Windows.Forms.Form
  $f.Text = $t; $f.StartPosition = 'Manual'; $f.Left = 150 + 60 * $n; $f.Top = 120 + 40 * $n; $f.Width = 500; $f.Height = 300; $f.BackColor = 'SteelBlue'
  if ($Fullscreen) { $f.FormBorderStyle = 'None'; $f.Bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds }
  if ($Maximized) { $f.WindowState = 'Maximized' }
  if ($Ask) { $f.Add_FormClosing({ param($s, $e) $e.Cancel = $true; [void][System.Windows.Forms.MessageBox]::Show($s, 'Close it?', 'Ov question') }) }
  $f.Show(); $f.Activate(); $n++; $f
}
if ($Minimized) { @($forms)[-$Minimized..-1] | ForEach-Object { $_.WindowState = 'Minimized' }; @($forms)[-$Minimized - 1].Activate() }
$end = New-Object System.Windows.Forms.Timer; $end.Interval = $Seconds * 1000; $end.Add_Tick({ [System.Windows.Forms.Application]::Exit() }); $end.Start()
$any = New-Object System.Windows.Forms.Timer; $any.Interval = 200; $any.Add_Tick({ if (-not ($forms | Where-Object Visible)) { [System.Windows.Forms.Application]::Exit() } }); $any.Start()
[System.Windows.Forms.Application]::Run()
