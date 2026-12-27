# Says what still stands between this code and a release. Changes nothing and shows nothing on screen.
# Needs the internet: it asks osv.dev, which holds the RustSec list, about known holes in the crates we use.
# It can't replace the checklist in docs/05-test-and-release.md, only the parts a script can see.
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\product.ps1"
$root = Split-Path $PSScriptRoot; $script:open = 0
function Check($what, $problem) { if ($problem) { $script:open++; "OPEN $what`: $problem" } else { "OK   $what" } }

$need = 'source', 'author' | Where-Object { -not $Info[$_] }
Check 'product.toml is filled in' $(if ($need) { "missing $($need -join ', ')" })
Check 'the name is final' $(if ($Info.name_final -ne 'yes') { "check the trademarks for $($Info.name) first (docs\08-launch-guide.md)" })
Check 'the version is a release' $(if ($Info.version.StartsWith('0.')) { "$($Info.version) starts with 0" })
Check 'the pages use the name' $((Get-ChildItem "$root\HELP.md", "$root\PRIVACY.md", "$root\README.md" | Where-Object { [IO.File]::ReadAllText($_) -notmatch [regex]::Escape($Info.name) }).Name -join ', ')
Check 'there are release notes' $(if (-not (Test-Path "$root\docs\releases\$($Info.version).md")) { "write docs\releases\$($Info.version).md" })

[Net.ServicePointManager]::SecurityProtocol = 'Tls12'
# Without signing in, as anyone else would see it.
Check 'the source code is public' $(try { [void](Invoke-WebRequest "$($Info.source)/blob/main/LICENSE" -Method Head -UseBasicParsing -TimeoutSec 30) } catch { "$($Info.source) has no LICENSE that anyone can open" })

$out = & "$PSScriptRoot\make-licences.ps1" -Check *>&1 | Out-String
Check 'the licence list in the app is up to date' $(if ($LASTEXITCODE -or $out -match 'out of date|differ') { $out.Trim() })

Push-Location $root
try { $meta = cargo metadata --format-version 1 --locked --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json; $changed = git status --porcelain } finally { Pop-Location }
$others = @($meta.packages | Where-Object { $_.source })
# Licences that ask for no more than our own does: keep the notice. Each crate needs at least one of them.
$fine = 'MIT', 'MIT-0', 'Apache-2.0', 'BSD-2-Clause', 'BSD-3-Clause', 'ISC', 'Zlib', 'Unlicense', 'CC0-1.0', 'BSL-1.0', '0BSD'
$also = 'Unicode-3.0', 'LLVM-exception' # Only ever joined to one of the others with AND or WITH
$odd = @($others | Where-Object { $c = $_; -not ($c.license -split '\s+OR\s+|/' | Where-Object { -not (($_ -replace '[()]', '') -split '\s+(?:AND|WITH)\s+' | Where-Object { $_.Trim() -notin $fine + $also }) }) } | ForEach-Object { "$($_.name) ($($_.license))" })
Check "$($others.Count) crates have licences we may use" ($odd -join ', ')

$ask = @{ queries = @($others | ForEach-Object { @{ package = @{ name = $_.name; ecosystem = 'crates.io' }; version = $_.version } }) } | ConvertTo-Json -Depth 5 -Compress
try {
  $answer = (Invoke-RestMethod 'https://api.osv.dev/v1/querybatch' -Method Post -Body $ask -ContentType 'application/json' -TimeoutSec 30).results
  if (@($answer).Count -ne $others.Count) { throw 'the answer is incomplete' }
  $holes = @(for ($i = 0; $i -lt $others.Count; $i++) { foreach ($v in $answer[$i].vulns) { "$($others[$i].name) $($others[$i].version) has $($v.id)" } })
  Check 'no crate has a known hole or warning' ($holes -join ', ')
} catch { Check 'no crate has a known hole or warning' "could not ask: $_" }

# Only to test it. GitHub builds the one that people get (.github\workflows\release.yml).
$file = "$root\target\setup\$(($Info.name -replace '\W+', '-').Trim('-'))-$($Info.version)-setup.exe"
Check 'the setup program builds' $(if (-not (Test-Path $file)) { 'run tools\setup.ps1' } elseif ((Get-Item $file).LastWriteTime -lt (Get-ChildItem "$root\crates", "$root\product.toml", "$root\Cargo.toml" -Recurse -File | Measure-Object LastWriteTime -Maximum).Maximum) { 'it is older than the code' })
# The public repository must not show it, and git keeps it in every commit.
$mails = @(git -C $root log --all --format='%ae%n%ce' | Sort-Object -Unique | Where-Object { $_ -notlike '*noreply*' })
Check 'no private email address is in the history' $(if ($mails) { "$($mails.Count) in this repository. Publish it with tools\make-public.ps1" })
Check 'everything is committed' $(if ($changed) { "$(@($changed).Count) changed files" })
"`n$open open. The rest of the checklist is in docs\05-test-and-release.md"
exit [int]($open -gt 0)
