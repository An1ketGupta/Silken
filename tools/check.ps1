# Run before every commit: lints, unit tests and a release build. Doesn't touch the desktop.
Set-Location (Split-Path $PSScriptRoot)
foreach ($step in 'clippy -q --workspace --all-targets -- -D warnings', 'test -q --workspace --no-fail-fast', 'build -q --release') {
  # Through cmd, because Windows PowerShell turns every line of a program's error output into an error of its own.
  cmd /c "cargo $step 2>&1" | Tee-Object -Variable out
  if ($LASTEXITCODE) {
    # GitHub shows its log only to people who are signed in, but this to everyone.
    if ($env:GITHUB_ACTIONS) { $why = ($out | Select-String '^error|panicked at|^---- ' -Context 0, 3 | Select-Object -First 25 | Out-String).Trim(); "::error::$($why -replace '%', '%25' -replace '\r?\n', '%0A')" }
    "FAILED: cargo $step"; exit 1
  }
}
$mb = (Get-Item target\release\shell-layer.exe).Length / 1MB
"All checks passed. shell-layer.exe is {0:n1} MB" -f $mb
