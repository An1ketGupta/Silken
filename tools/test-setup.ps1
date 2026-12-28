# Installs a test version, updates it while it runs, uninstalls it while it runs, and checks that nothing is left.
# It has its own name, settings folder and lock, and every piece is turned off, so it shows nothing on screen, doesn't use the mouse and never touches a real copy.
# What it can't show this way, the taskbar and the wallpaper going back, is in test-leave.ps1.
param([switch]$NoBuild)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\product.ps1"
$root = Split-Path $PSScriptRoot; $name = "$($Info.name) (test)"
if (-not $NoBuild) { & "$PSScriptRoot\setup.ps1" -Test }
$setup = "$root\target\setup\$(($name -replace '\W+', '-').Trim('-'))-$($Info.version)-setup.exe"
$app = "$env:LOCALAPPDATA\Programs\$name"; $data = "$env:TEMP\shell-setup-test"; $claude = "$env:TEMP\shell-setup-claude"; $codex = "$env:TEMP\shell-setup-codex"
$link = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\$name.lnk"; $entry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\ShellLayer.Test_is1'
$script:failed = 0
function Check($what, $ok, $more) { if ($ok) { "PASS $what" } else { $script:failed++; "FAIL $what $more" } }
function Wait-For([scriptblock]$t, $s = 15) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.Elapsed.TotalSeconds -lt $s) { if (& $t) { return $true }; Start-Sleep -Milliseconds 100 }; $false }
function Ours { @(Get-Process shell-layer -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq "$app\shell-layer.exe" }) }
# Not with -Wait, which would also wait for the program that an update starts again.
function Run($exe) { $p = Start-Process $exe -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -PassThru; [void]$p.Handle; if ($p.WaitForExit(60000)) { $p.ExitCode } else { Stop-Process -Id $p.Id; 'took over a minute' } }
function Run-Setup { Run $setup }
# The uninstaller goes on from a copy of itself, so its end says nothing. Its own file goes last.
function Run-Uninstall { [void](Run "$app\unins000.exe"); [void](Wait-For { -not (Test-Path $entry) -and -not (Test-Path $app) } 40) }
function Fresh {
  foreach ($d in $data, $claude, $codex) { if (Test-Path $d) { Remove-Item $d -Recurse -Force }; New-Item -ItemType Directory $d | Out-Null }
  $off = "welcomed = true`n" + (('dock', 'bar', 'launcher', 'control_center', 'overview', 'start', 'notch' | ForEach-Object { "[$_]`nenabled = false`n" }) -join '')
  [IO.File]::WriteAllText("$data\settings.toml", $off)
}
function Others { Get-Process shell-layer -ErrorAction SilentlyContinue | Where-Object { $_.Path -ne "$app\shell-layer.exe" } | ForEach-Object { "$($_.Id)" } }
function Desktop { $k = Get-ItemProperty 'HKCU:\Control Panel\Desktop'; $r = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StuckRects3').Settings[8]; "$($k.WallPaper)|$($k.WallpaperStyle)|$r" }
if (Test-Path $entry) { throw "An earlier test is still installed. Uninstall $name first" }

$env:SHELL_COPY = 'setup'; $env:CLAUDE_CONFIG_DIR = $claude; $env:CODEX_HOME = $codex
$others = Others; $desktop = Desktop
$run = 'HKCU:\Software\ShellLayerTest'; $theirs = "{`n  `"model`": `"opus`",`n  `"hooks`": {`n    `"Stop`": [`n      {`n        `"hooks`": [`n          {`n            `"type`": `"command`",`n            `"command`": `"mine.exe`"`n          }`n        ]`n      }`n    ]`n  }`n}`n"
try {
  Fresh
  $code = Run-Setup
  Check 'installs without questions' ($code -eq 0 -and (Test-Path "$app\shell-layer.exe") -and (Test-Path "$app\LICENSE.txt")) $code
  Check 'is in Start and in the installed apps' ((Test-Path $link) -and (Get-ItemProperty $entry).DisplayName -eq $name)
  Check 'a quiet installation starts nothing' (-not (Ours))

  Start-Process "$app\shell-layer.exe" "--no-setup --data $data"
  Check 'the installed program runs' (Wait-For { (Ours) -and (Test-Path "$data\runs.toml") })
  Start-Sleep 2; $before = (Ours).Id
  $code = Run-Setup
  Check 'an update closes it and starts the new one' ($code -eq 0 -and (Wait-For { (Ours) -and (Ours).Id -ne $before })) $code
  Check 'an update keeps the settings' ([IO.File]::ReadAllText("$data\settings.toml") -match 'enabled = false')
  Start-Sleep 2

  # As if everything had been used: hooks beside the user's own, starting with Windows, and the notes and pictures.
  [IO.File]::WriteAllText("$claude\settings.json", $theirs)
  $j = $theirs | ConvertFrom-Json
  $j.hooks.Stop += [pscustomobject]@{ hooks = @([pscustomobject]@{ type = 'command'; command = "$app\shell-layer.exe"; args = @('--agent-hook') }) }
  [IO.File]::WriteAllText("$claude\settings.json", ($j | ConvertTo-Json -Depth 9))
  [IO.File]::WriteAllText("$codex\hooks.json", (@{ hooks = @{ Stop = @(@{ hooks = @(@{ type = 'command'; command = "& '$app\shell-layer.exe' --agent-hook codex | Write-Output" }) }) } } | ConvertTo-Json -Depth 9))
  New-Item $run -Force | Out-Null; Set-ItemProperty $run ShellLayer "`"$app\shell-layer.exe`""
  New-Item "$run\Approved" -Force | Out-Null; Set-ItemProperty "$run\Approved" ShellLayer ([byte[]](3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0))
  foreach ($f in 'history.toml', 'last-crash.txt', 'wallpaper-dark.jpg', 'settings.bad') { [IO.File]::WriteAllText("$data\$f", '') }
  Run-Uninstall
  Check 'uninstalling closes it' (-not (Ours))
  Check 'the program is gone' (-not (Test-Path $app)) ((Get-ChildItem $app -ErrorAction SilentlyContinue).Name -join ', ')
  Check 'it is gone from Start and the installed apps' (-not (Test-Path $link) -and -not (Test-Path $entry))
  Check 'everything it stored is gone' (-not (Test-Path $data)) ((Get-ChildItem $data -ErrorAction SilentlyContinue).Name -join ', ')
  Check 'nothing starts it with Windows' (-not (Get-ItemProperty $run).ShellLayer -and -not (Get-ItemProperty "$run\Approved").ShellLayer)
  $now = [IO.File]::ReadAllText("$claude\settings.json")
  Check "Claude Code's settings hold only the user's own hooks" (($now | ConvertFrom-Json | ConvertTo-Json -Depth 9 -Compress) -eq ($theirs | ConvertFrom-Json | ConvertTo-Json -Depth 9 -Compress)) $now

  Check "Codex's file is gone, as it was only there for us" (-not (Test-Path "$codex\hooks.json"))
  Check 'no task of ours is left' (-not (Get-ScheduledTask 'ShellLayerTest.*' -ErrorAction SilentlyContinue))

  Fresh; [void](Run-Setup); [IO.File]::WriteAllText("$data\mine.txt", 'keep')
  Run-Uninstall
  Check "a file that isn't ours stays" (((Get-ChildItem $data).Name -join ',') -eq 'mine.txt') ((Get-ChildItem $data).Name -join ', ')
  Check 'other copies still run' ("$(Others)" -eq "$others") "$others -> $(Others)"
  Check 'the taskbar and wallpaper are as before' ((Desktop) -eq $desktop)
} finally {
  if (Test-Path $entry) { Run-Uninstall }
  $env:SHELL_COPY = $null; $env:CLAUDE_CONFIG_DIR = $null; $env:CODEX_HOME = $null
  foreach ($d in $data, $claude, $codex, $run) { if (Test-Path $d) { Remove-Item $d -Recurse -Force } }
}
"$script:failed failed"; exit [int]($script:failed -gt 0)
