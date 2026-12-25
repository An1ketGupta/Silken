# Builds the package for the Store: target\package\<name>-<version>.msix, not signed, because the Store signs it.
# -Test makes a local one with a made-up identity, which tools\test-package.ps1 can install without the Store.
# Keeps the .pdb of each version in target\symbols. Back that folder up: without it, crash reports can't be read.
param([switch]$Test)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\product.ps1"
$root = Split-Path $PSScriptRoot; $out = "$root\target\package"; $dir = "$out\files"
if ($Test) { $Info.store_identity = 'ShellLayer.LocalTest'; $Info.store_publisher = 'CN=ShellLayerTest'; $Info.seller = 'Local test'; $Info.name += ' (local test)' }
elseif ($missing = 'store_identity', 'store_publisher', 'seller' | Where-Object { -not $Info[$_] }) { throw "product.toml still needs: $($missing -join ', '). They come from Partner Center (docs/08-launch-guide.md). For a local package, use -Test." }
elseif ($Info.version.StartsWith('0.')) { throw 'The Store refuses versions that start with 0. Set the version in Cargo.toml to 1.0.0 or later.' }

# Paths of this PC would otherwise be part of the program. The folder is separate, so other builds stay quick.
# The encoded form, because this folder's path may have spaces.
$env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE\.cargo\registry\src=crates", "--remap-path-prefix=$(rustc --print sysroot)=rust", "--remap-path-prefix=$root=." -join [char]0x1f
Push-Location $root; try { cargo build -q --release --locked --target-dir target\store; if ($LASTEXITCODE) { throw 'the build failed' } } finally { Pop-Location; Remove-Item Env:CARGO_ENCODED_RUSTFLAGS }
$exe = "$root\target\store\release\shell-layer.exe"
$text = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($exe))
foreach ($private in $env:USERPROFILE, $root) { if ($text.Contains($private)) { throw "The program contains the path $private" } }
if ($text.Contains('pdt_test')) { throw 'This is a test build, which accepts a pretend shop' }

if (Test-Path $dir) { Remove-Item $dir -Recurse -Force }; New-Item -ItemType Directory "$dir\assets" -Force | Out-Null
Copy-Item $exe, "$root\crates\app\licences.txt" $dir
Copy-Item "$PSScriptRoot\package\assets\S*.png" "$dir\assets" # Not the picture for the Store page
$manifest = [IO.File]::ReadAllText("$PSScriptRoot\package\AppxManifest.xml")
$manifest = $manifest -replace '<!-- A template.*?-->\r?\n', '' -replace $(if ($Test) { '<!-- test only -->' } else { ' *<!-- test only -->.*\r?\n' }), ''
$fill = @{ identity = $Info.store_identity; publisher = $Info.store_publisher; version = $Info.version; name = $Info.name; seller = $Info.seller; tagline = $Info.tagline }
foreach ($k in $fill.Keys) { $manifest = $manifest.Replace("{$k}", [Security.SecurityElement]::Escape($fill[$k])) }
if ($manifest -match '="\{|>\{') { throw 'The manifest still has an empty name in braces' }
[IO.File]::WriteAllText("$dir\AppxManifest.xml", $manifest)

$sdk = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\makeappx.exe" | Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
if (-not $sdk) { throw 'makeappx.exe not found. Install the Windows SDK' }
function Tool($name) { $o = & "$($sdk.DirectoryName)\$name" @args 2>&1 | Out-String; if ($LASTEXITCODE) { throw "$name failed:`n$o" } }
# Tells Windows which picture is for which size.
$ErrorActionPreference = 'Continue'
Tool makepri.exe createconfig /cf "$out\pri.xml" /dq en-US /pv 10.0.0 /o
Tool makepri.exe new /pr $dir /cf "$out\pri.xml" /mn "$dir\AppxManifest.xml" /of "$dir\resources.pri" /o
$file = "$out\$(($Info.name -replace '\W+', '-').Trim('-'))-$($Info.version).msix"
Tool makeappx.exe pack /d $dir /p $file /o
$ErrorActionPreference = 'Stop'

$symbols = "$root\target\symbols\$($Info.version)"; New-Item -ItemType Directory $symbols -Force | Out-Null
Copy-Item "$root\target\store\release\shell_layer.pdb" $symbols -Force
"{0}: {1:n1} MB, program {2:n1} MB. Symbols are in {3}" -f $file, ((Get-Item $file).Length / 1MB), ((Get-Item $exe).Length / 1MB), $symbols
