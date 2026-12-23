# Run before every commit: lints, unit tests and a release build. Doesn't touch the desktop.
Set-Location (Split-Path $PSScriptRoot)
foreach ($step in @('clippy', '-q', '--workspace', '--all-targets', '--', '-D', 'warnings'), @('test', '-q', '--workspace'), @('build', '-q', '--release')) {
  & cargo $step
  if ($LASTEXITCODE) { "FAILED: cargo $($step -join ' ')"; exit 1 }
}
$mb = (Get-Item target\release\shell-layer.exe).Length / 1MB
"All checks passed. shell-layer.exe is {0:n1} MB" -f $mb
