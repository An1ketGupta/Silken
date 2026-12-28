# Builds the package for the Microsoft Store: target\package\<name>-<version>.msix. It isn't signed, because the Store signs it.
# -Test makes the files of a local one from the `fast` build, with a made-up identity. tools\test-package.ps1 installs it.
# Keeps the .pdb of each version in target\symbols\store-<version>. Without it, crash reports can't be read.
param([switch]$Test)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\product.ps1"
$root = Split-Path $PSScriptRoot; $out = "$root\target\package"; $dir = "$out\$(if ($Test) { 'test' } else { 'files' })"
if ($Test) {
  $Info.store_identity = 'ShellLayer.LocalTest'; $Info.store_publisher = 'CN=ShellLayerTest'; $Info.store_author = 'Local test'; $Info.store_name += ' (local test)'
  Push-Location $root; try { cargo build -q --profile fast --locked; if ($LASTEXITCODE) { throw 'the build failed' } } finally { Pop-Location }
  $exe = "$root\target\fast\shell-layer.exe"
} else {
  if ($missing = 'store_name', 'store_identity', 'store_publisher', 'store_author' | Where-Object { -not $Info[$_] }) { throw "product.toml still needs: $($missing -join ', '). They come from Partner Center (docs\08-launch-guide.md). For a local package, use -Test." }
  if ($Info.version.StartsWith('0.')) { throw 'The Store refuses versions that start with 0.' }
  # As in setup.ps1: paths of this PC would otherwise be part of the program.
  $env:CARGO_ENCODED_RUSTFLAGS = '-Ctarget-feature=+crt-static', "--remap-path-prefix=$env:USERPROFILE\.cargo\registry\src=crates", "--remap-path-prefix=$(rustc --print sysroot)=rust", "--remap-path-prefix=$root=." -join [char]0x1f
  Push-Location $root; try { cargo build -q --release --locked --target-dir target\store; if ($LASTEXITCODE) { throw 'the build failed' } } finally { Pop-Location; Remove-Item Env:CARGO_ENCODED_RUSTFLAGS }
  $exe = "$root\target\store\release\shell-layer.exe"
  $text = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($exe))
  foreach ($private in $env:USERPROFILE, $root) { if ($text.Contains($private)) { throw "The program contains the path $private" } }
  if ($text -match '(?i)vcruntime\d+\.dll') { throw "The program needs $($Matches[0])" }
}

if (Test-Path $dir) { Remove-Item $dir -Recurse -Force }; New-Item -ItemType Directory "$dir\assets" -Force | Out-Null
Copy-Item $exe, "$root\crates\app\licences.txt" $dir
Copy-Item "$root\LICENSE" "$dir\LICENSE.txt"
& "$PSScriptRoot\make-icons.ps1" -Package "$dir\assets"
$manifest = [IO.File]::ReadAllText("$PSScriptRoot\package\AppxManifest.xml") -replace '<!--.*?-->\s*', ''
$fill = @{ identity = $Info.store_identity; publisher = $Info.store_publisher; version = $Info.version; name = $Info.store_name; author = $Info.store_author; tagline = $Info.tagline }
foreach ($k in $fill.Keys) { $manifest = $manifest.Replace("{$k}", [Security.SecurityElement]::Escape($fill[$k])) }
if ($manifest -match '="\{|>\{') { throw 'The manifest still has an empty name in braces' }
[IO.File]::WriteAllText("$dir\AppxManifest.xml", $manifest)

$sdk = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\makeappx.exe" | Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
if (-not $sdk) { throw 'makeappx.exe not found. Install the Windows SDK' }
function Invoke-Sdk($name) { $o = & "$($sdk.DirectoryName)\$name" @args 2>&1 | Out-String; if ($LASTEXITCODE) { throw "$name failed:`n$o" } }
$ErrorActionPreference = 'Continue' # They write to where PowerShell would stop at the first line.
# Tells Windows which picture is for which size.
Invoke-Sdk makepri.exe createconfig /cf "$out\pri.xml" /dq en-US /pv 10.0.0 /o
Invoke-Sdk makepri.exe new /pr $dir /cf "$out\pri.xml" /mn "$dir\AppxManifest.xml" /of "$dir\resources.pri" /o
$file = "$out\$(($Info.store_name -replace '\W+', '-').Trim('-'))-$($Info.version).msix"
Invoke-Sdk makeappx.exe pack /d $dir /p $file /o
$ErrorActionPreference = 'Stop'
if (-not $Test) {
  $symbols = "$root\target\symbols\store-$($Info.version)"; New-Item -ItemType Directory $symbols -Force | Out-Null
  Copy-Item "$root\target\store\release\shell_layer.pdb" $symbols -Force
}
"{0}: {1:n1} MB, program {2:n1} MB" -f $file, ((Get-Item $file).Length / 1MB), ((Get-Item $exe).Length / 1MB)
