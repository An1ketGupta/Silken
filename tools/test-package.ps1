# Installs the release build as a local test package, runs the desktop tests from it, then uninstalls it.
# Needs Developer Mode. Takes over the mouse.
param([string[]]$Tests = @('test-dock', 'test-bar', 'test-looks', 'test-safety'))
$root = Split-Path $PSScriptRoot; $dir = "$root\scratch\package"; $name = 'ShellLayer.LocalTest'
New-Item -ItemType Directory $dir -Force | Out-Null
Copy-Item "$PSScriptRoot\package\AppxManifest.xml", "$root\target\release\shell-layer.exe" $dir -Force
Add-Type -AssemblyName System.Drawing
$b = New-Object System.Drawing.Bitmap 150, 150; $g = [System.Drawing.Graphics]::FromImage($b); $g.Clear([System.Drawing.Color]::SlateBlue); $b.Save("$dir\logo.png"); $g.Dispose(); $b.Dispose()
Add-AppxPackage -Register "$dir\AppxManifest.xml" -ErrorAction Stop
try {
  $env:SHELL_EXE = "$env:LOCALAPPDATA\Microsoft\WindowsApps\shell-layer-test.exe"
  . "$PSScriptRoot\desk.ps1"
  Add-Type -Name P -Namespace S -MemberDefinition '[DllImport("kernel32.dll",CharSet=CharSet.Unicode)]public static extern int GetPackageFullName(IntPtr h,ref int n,System.Text.StringBuilder s);' -ErrorAction SilentlyContinue
  Start-Shell "$root\scratch\package-data"
  $s = New-Object Text.StringBuilder 300; $n = 300; $r = [S.P]::GetPackageFullName((Get-Process -Id $Shell.Id).Handle, [ref]$n, $s)
  "$(if ($r -eq 0) { 'PASS' } else { 'FAIL' }) runs with package identity $s"
  "memory $((Get-Usage).PrivateMB) MB"
  Stop-Shell
  foreach ($t in $Tests) { $o = & "$PSScriptRoot\$t.ps1"; "== $t`: $(@($o -like 'PASS*').Count) passed"; $o | Where-Object { $_ -notlike 'PASS*' } }
} finally {
  $env:SHELL_EXE = $null
  Get-AppxPackage $name | Remove-AppxPackage
}
"package left installed: $(@(Get-AppxPackage $name).Count)"
Start-Sleep 1; "taskbar=$([Desk]::Taskbar()) work=$([Desk]::Work())"
