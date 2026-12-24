# A small window that starts dragging a file as soon as it is pressed.
param([string]$File, [int]$Seconds = 40)
Add-Type -AssemblyName System.Windows.Forms
$f = New-Object System.Windows.Forms.Form
$f.Text = 'Drag source'; $f.StartPosition = 'Manual'; $f.Left = 150; $f.Top = 200; $f.Width = 400; $f.Height = 250; $f.BackColor = 'SeaGreen'; $f.TopMost = $true
$f.Add_MouseDown({ $d = New-Object System.Windows.Forms.DataObject; $l = New-Object System.Collections.Specialized.StringCollection; [void]$l.Add($File); $d.SetFileDropList($l); [void]$f.DoDragDrop($d, 'Copy,Link') })
$t = New-Object System.Windows.Forms.Timer; $t.Interval = $Seconds * 1000; $t.Add_Tick({ $f.Close() }); $t.Start()
[System.Windows.Forms.Application]::Run($f)
