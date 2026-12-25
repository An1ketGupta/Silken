# Builds a local test package with the same files as the one for the Store, installs it, runs the desktop tests from it, then uninstalls it.
# Needs Developer Mode. Takes over the mouse.
param([string[]]$Tests = @('test-dock', 'test-bar', 'test-looks', 'test-safety'))
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot; $name = 'ShellLayer.LocalTest'
& "$PSScriptRoot\package.ps1" -Test
Add-AppxPackage -Register "$root\target\package\files\AppxManifest.xml"
$ErrorActionPreference = 'Continue'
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
