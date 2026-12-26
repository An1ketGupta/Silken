# Makes the public version of this repository in a folder of its own: the files of the current commit, as one new commit without any earlier history.
# The commit has GitHub's no-reply address, so no private email address becomes public. Nothing is uploaded.
#   tools\make-public.ps1 -To <folder>
param([Parameter(Mandatory)][string]$To, [string]$Name = 'An1ket Gupta', [string]$Mail = '159170816+An1ketGupta@users.noreply.github.com')
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
if (git -C $root status --porcelain) { throw 'commit your changes first' }
if ((Test-Path $To) -and (Get-ChildItem $To -Force)) { throw "$To is not empty" }
$private = @(git -C $root log --all --format='%ae%n%ce' | Sort-Object -Unique | Where-Object { $_ -notlike '*noreply*' }) + $env:USERPROFILE
New-Item -ItemType Directory $To -Force | Out-Null
$zip = Join-Path $To 'files.zip'; git -C $root archive --format=zip -o $zip HEAD; Expand-Archive $zip $To; Remove-Item $zip
foreach ($p in $private) { $in = @(Get-ChildItem $To -Recurse -File | Where-Object { [Text.Encoding]::UTF8.GetString([IO.File]::ReadAllBytes($_.FullName)).Contains($p) }); if ($in) { throw "a private address or path is in $($in.Name -join ', ')" } }
git -C $To init -q -b main; git -C $To config user.name $Name; git -C $To config user.email $Mail
$ErrorActionPreference = 'Continue'; git -C $To add -A 2>$null; git -C $To commit -q -m 'First public version'; $ErrorActionPreference = 'Stop'
$seen = @(git -C $To log --format='%ae%n%ce' | Sort-Object -Unique)
if ("$seen" -ne $Mail) { throw "the commit shows $seen" }
"$To`: $(@(git -C $To ls-files).Count) files, one commit by $Name <$Mail>"
"Create an empty public repository on GitHub, then: git -C `"$To`" remote add origin <address>; git -C `"$To`" push -u origin main"
