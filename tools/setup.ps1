# Builds the setup program that people download: target\setup\<name>-<version>-setup.exe, with its SHA-256 beside it.
# -Test makes a separate one from the `fast` build. It has its own name, its own settings folder and its own lock, so installing it never touches a real copy.
# Keeps the .pdb of each version in target\symbols. Without it, crash reports can't be read.
param([switch]$Test)
$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'
. "$PSScriptRoot\product.ps1"
$root = Split-Path $PSScriptRoot; $out = "$root\target\setup"; $dir = "$out\files"
$id = 'ShellLayer'; $lock = 'Local\ShellLayer.Running'; $programArgs = ''
New-Item -ItemType Directory $out -Force | Out-Null

if ($Test) {
  $Info.name += ' (test)'; $id += '.Test'; $lock += '.setup'; $programArgs = "--no-setup --data $env:TEMP\shell-setup-test"
  if ($env:TEMP -match '\s') { throw "the test needs a temporary folder without spaces, not $env:TEMP" }
  Push-Location $root; try { cargo build -q --profile fast --locked; if ($LASTEXITCODE) { throw 'the build failed' } } finally { Pop-Location }
  $exe = "$root\target\fast\shell-layer.exe"
} else {
  if (-not $Info.author) { throw 'product.toml still needs: author' }
  # Paths of this PC would otherwise be part of the program. The folder is separate, so other builds stay quick.
  # The encoded form, because this folder's path may have spaces. It replaces .cargo\config.toml, so the first flag is repeated here.
  $env:CARGO_ENCODED_RUSTFLAGS = '-Ctarget-feature=+crt-static', "--remap-path-prefix=$env:USERPROFILE\.cargo\registry\src=crates", "--remap-path-prefix=$(rustc --print sysroot)=rust", "--remap-path-prefix=$root=." -join [char]0x1f
  Push-Location $root; try { cargo build -q --release --locked --target-dir target\store; if ($LASTEXITCODE) { throw 'the build failed' } } finally { Pop-Location; Remove-Item Env:CARGO_ENCODED_RUSTFLAGS }
  $exe = "$root\target\store\release\shell-layer.exe"
}
$text = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($exe))
if (-not $Test) { foreach ($private in $env:USERPROFILE, $root) { if ($text.Contains($private)) { throw "The program contains the path $private" } } }
# Windows doesn't bring this one along, so the program wouldn't start on a new PC.
if ($text -match '(?i)vcruntime\d+\.dll') { throw "The program needs $($Matches[0])" }

if (Test-Path $dir) { Remove-Item $dir -Recurse -Force }; New-Item -ItemType Directory $dir | Out-Null
Copy-Item $exe, "$root\crates\app\licences.txt", "$PSScriptRoot\setup\app.ico" $dir
Copy-Item "$root\LICENSE" "$dir\LICENSE.txt"

# Inno Setup makes the setup program. This version, and no other, goes into target\tools without installing anything.
$inno = "$root\target\tools\inno\ISCC.exe"
if (-not (Test-Path $inno)) {
  [Net.ServicePointManager]::SecurityProtocol = 'Tls12'
  $get = "$out\innosetup.exe"; Invoke-WebRequest 'https://github.com/jrsoftware/issrc/releases/download/is-6_7_3/innosetup-6.7.3.exe' -OutFile $get -UseBasicParsing
  if ((Get-FileHash $get).Hash -ne '9C73C3BAE7ED48D44112A0F48E66742C00090BDB5BEF71D9D3C056C66E97B732') { Remove-Item $get; throw 'Inno Setup is not the file we expect' }
  Start-Process $get -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CURRENTUSER', '/PORTABLE=1', "/DIR=`"$(Split-Path $inno)`"" -Wait; Remove-Item $get
}
$file = "$(($Info.name -replace '\W+', '-').Trim('-'))-$($Info.version)-setup"
$ErrorActionPreference = 'Continue' # It writes its errors where PowerShell would stop at the first line.
$o = & $inno /Q "/DName=$($Info.name)" "/DVersion=$($Info.version)" "/DAuthor=$($Info.author)" "/DSource=$($Info.source)" "/DFrom=$dir" "/DTo=$out" "/DMade=$file" "/DId=$id" "/DLock=$lock" "/DArgs=$programArgs" "$PSScriptRoot\setup\setup.iss" 2>&1 | Out-String
if ($LASTEXITCODE) { "Inno Setup failed:`n$o"; exit 1 }
$ErrorActionPreference = 'Stop'
$made = Get-Item "$out\$file.exe"
[IO.File]::WriteAllText("$($made.FullName).sha256", "$((Get-FileHash $made).Hash.ToLower())  $($made.Name)`n")
if (-not $Test) {
  $symbols = "$root\target\symbols\$($Info.version)"; New-Item -ItemType Directory $symbols -Force | Out-Null
  Copy-Item "$root\target\store\release\shell_layer.pdb" $symbols -Force
}
"{0}: {1:n1} MB, program {2:n1} MB" -f $made.FullName, ($made.Length / 1MB), ((Get-Item $exe).Length / 1MB)
