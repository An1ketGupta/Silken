# Writes the licences of all crates in the program, and of the palettes behind some themes, to crates\app\licences.txt, which is part of the app.
# Run it after changing dependencies. -Check only says whether the file is up to date.
param([switch]$Check)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot; $file = "$root\crates\app\licences.txt"
Push-Location $root
try {
  $all = (cargo metadata --format-version 1 --locked --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json).packages
  # Only what ends up in the program: not build scripts, tests or macros' own tools.
  $names = cargo tree --locked -p app -e normal --target x86_64-pc-windows-msvc --prefix none --no-dedupe --format '{p}' | ForEach-Object { ($_ -split ' ')[0..1] -join ' ' } | Sort-Object -Unique
} finally { Pop-Location }
$texts = [ordered]@{}; $missing = @()
foreach ($n in $names) {
  $name, $version = $n -split ' '
  $p = $all | Where-Object { $_.name -eq $name -and "v$($_.version)" -eq $version } | Select-Object -First 1
  if (-not $p.source) { continue } # One of ours
  $files = @(Get-ChildItem (Split-Path $p.manifest_path) -File | Where-Object Name -match '^(licen[sc]e|copying|notice|unlicense)' | Sort-Object Name)
  # With a choice of licences, MIT is the shortest and asks the least.
  $mit = @($files | Where-Object Name -match 'mit'); if ($p.license -match 'MIT' -and $mit) { $files = $mit + @($files | Where-Object Name -match 'notice|third|unicode') }
  # Some crates leave their licence out, so we keep a copy from their own repository.
  if (-not $files -and $name -like 'accesskit*') { $files = @(Get-Item "$PSScriptRoot\licences\accesskit.txt") }
  if (-not $files) { $missing += $n }
  $text = ($files | ForEach-Object { ([IO.File]::ReadAllText($_.FullName) -replace "`r", '').Trim() }) -join "`n`n"
  if (-not $texts.Contains($text)) { $texts[$text] = @() }
  $texts[$text] += "$name $($p.version) ($($p.license))"
}
if ($missing) { throw "No licence file found for: $($missing -join ', ')" }
$out = "This program contains the following parts, used under these licences.`n`nThe Rust standard library (MIT OR Apache-2.0), copyright The Rust Project Contributors. https://www.rust-lang.org/policies/licenses`nIts MIT licence has the same terms as the MIT licences below.`n"
# The palettes that some themes are based on aren't crates.
$out += "`n" + ([IO.File]::ReadAllText("$PSScriptRoot\licences\themes.txt") -replace "`r", '').Trim() + "`n"
foreach ($t in $texts.Keys) { $out += "`n$('-' * 78)`n$($texts[$t] -join "`n")`n`n$t`n" }
if ($Check) { if ([IO.File]::ReadAllText($file) -replace "`r", '' -ne $out) { 'licences.txt is out of date. Run tools\make-licences.ps1'; exit 1 }; 'licences.txt is up to date'; exit 0 }
[IO.File]::WriteAllText($file, $out)
"$($names.Count) crates, $($texts.Count) different texts, {0:n0} KB" -f ($out.Length / 1KB)
