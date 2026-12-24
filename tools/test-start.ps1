# Where starting time goes, for brand-new copies of the program and for ones that already ran.
. "$PSScriptRoot\desk.ps1"
$source = "$Root\target\release\shell-layer.exe"; $dir = "$Root\scratch\start"
Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $dir | Out-Null
foreach ($n in 1..3) {
  # An extra byte or two makes a file Windows has never seen, like a fresh download or update.
  $Exe = "$dir\new$n.exe"; $bytes = [IO.File]::ReadAllBytes($source); [IO.File]::WriteAllBytes($Exe, $bytes + [byte[]](1..8 | ForEach-Object { Get-Random -Maximum 255 }))
  foreach ($kind in 'new', 'again') {
    $data = "$dir\$kind$n"; [void][Desk]::Calm(8000); $w = [Diagnostics.Stopwatch]::StartNew()
    $script:Shell = Start-Process $Exe "--no-setup --timing --data `"$data`"" -PassThru; $made = $w.ElapsedMilliseconds
    $seen = [Desk]::WaitVisible('Dock picture', 8000); $total = $w.ElapsedMilliseconds
    Start-Sleep -Milliseconds 500; Stop-Shell
    "{0,-5} {1}: visible {2} ms, process made after {3} ms | {4}" -f $kind, $n, $total, $made, ((Get-Content "$data\logs\shell.log" -ErrorAction SilentlyContinue | ForEach-Object Trim) -join ' | ')
  }
}
