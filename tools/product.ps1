# Reads product.toml and the version into $Info. Dot-source this file.
$Info = @{}
foreach ($m in [regex]::Matches([IO.File]::ReadAllText("$(Split-Path $PSScriptRoot)\product.toml"), '(?m)^(\w+) = "(.*)"\s*$')) { $Info[$m.Groups[1].Value] = $m.Groups[2].Value }
$Info.version = [regex]::Match([IO.File]::ReadAllText("$(Split-Path $PSScriptRoot)\Cargo.toml"), '(?m)^version = "(.+)"').Groups[1].Value
