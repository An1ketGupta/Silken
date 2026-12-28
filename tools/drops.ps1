# A window for tests. Its upper half takes files and notes them in -Out. Its lower half hands out the file -Drag.
param([string]$Out, [string]$Drag, [int]$Seconds = 60, [int]$Top = 460)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -Name D -Namespace S -MemberDefinition '[DllImport("user32.dll")]public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr v);[DllImport("user32.dll")]public static extern int GetSystemMetrics(int i);'
[void][S.D]::SetThreadDpiAwarenessContext([IntPtr](-4))
$f = New-Object Windows.Forms.Form; $f.Text = 'Drop here'; $f.StartPosition = 'Manual'; $f.FormBorderStyle = 'None'; $f.TopMost = $true
$f.Bounds = New-Object Drawing.Rectangle ([int]([S.D]::GetSystemMetrics(0) / 2) - 200), $Top, 400, 260
$take = New-Object Windows.Forms.Label; $take.Text = 'Takes files'; $take.Dock = 'Top'; $take.Height = 130; $take.BackColor = 'LightSteelBlue'; $take.AllowDrop = $true
$give = New-Object Windows.Forms.Label; $give.Text = 'Hands out a file'; $give.Dock = 'Fill'; $give.BackColor = 'Wheat'
$f.Controls.Add($give); $f.Controls.Add($take)
$take.Add_DragEnter({ $_.Effect = if ($_.AllowedEffect -band [Windows.Forms.DragDropEffects]::Copy) { 'Copy' } else { 'None' } })
$take.Add_DragDrop({ [IO.File]::WriteAllText($Out, "$($_.Data.GetData('FileDrop') -join '|') $($_.Effect) of $($_.AllowedEffect)") })
$give.Add_MouseDown({ $d = New-Object Windows.Forms.DataObject; $l = New-Object Collections.Specialized.StringCollection; [void]$l.Add($Drag); $d.SetFileDropList($l); [void]$give.DoDragDrop($d, 'Copy, Link, Move') })
$t = New-Object Windows.Forms.Timer; $t.Interval = $Seconds * 1000; $t.Add_Tick({ $f.Close() }); $t.Start()
[void]$f.ShowDialog()
