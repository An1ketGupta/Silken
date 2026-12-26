# Live previews, dropping files on icons, and the app name in the bar. Takes over the mouse.
. "$PSScriptRoot\desk.ps1"
$data = "$Root\scratch\test-extras"; Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $data | Out-Null
$script:fail = 0
$script:last = 'start'
function Check($n, $ok, $d = '') { $script:last = $n; if ($ok) { "PASS $n" } else { $script:fail++; "FAIL $n $d" } }
function Wait-For([scriptblock]$t, [int]$ms = 5000) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.ElapsedMilliseconds -lt $ms) { if (& $t) { return $true }; Start-Sleep -Milliseconds 80 }; $false }
# Listing our controls takes milliseconds. A stall outlives the windows this test opens, so say where the time went.
function Listed { $w = [Diagnostics.Stopwatch]::StartNew(); $c = @(Get-Controls); if ($w.ElapsedMilliseconds -gt 2000) { Write-Host "NOTE: listing our controls took $($w.ElapsedMilliseconds) ms, after '$last'" }; $c }
function Find($like, $win = '*', $type = '*') { Listed | Where-Object { $_.Name -like $like -and $_.Window -like $win -and $_.Type -like $type } | Select-Object -First 1 }
# An icon's place once it has stopped moving. The dock re-centres when an app opens or closes.
function Need($like) {
  $w = [Diagnostics.Stopwatch]::StartNew(); $x = $null; $since = 0
  while ($w.ElapsedMilliseconds -lt 6000) {
    $c = Find $like 'Dock'
    if (-not $c -or $c.X -ne $x) { $x = $c.X; $since = $w.ElapsedMilliseconds } elseif ($w.ElapsedMilliseconds - $since -gt 700) { return $c }
    Start-Sleep -Milliseconds 80
  }
  Write-Host "NOTE: $like missing or still moving, front '$([Desk]::Front())', seen: $((Get-Controls | ForEach-Object { "$($_.Window):$($_.Name)" }) -join ' / ')"
}
$script:at = @(960, 500)
function Go($x, $y) { [Desk]::Glide($at[0], $at[1], $x, $y, 16); $script:at = @($x, $y); Start-Sleep -Milliseconds 150 }
# Without the drag source, the button would go down in whatever window lies there.
function Drag-To($x, $y) { if ($s.HasExited) { throw 'NOT FOUND: the drag source has closed. Only this test ends' }; Go 350 330; [Desk]::Button($true); Start-Sleep -Milliseconds 150; Go 380 420; Go $x $y; Start-Sleep -Milliseconds 300 }
function Open-Script($s, $a) { Start-Process "$PSHOME\powershell.exe" "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$PSScriptRoot\$s`" $a" -PassThru }

# A program that shows what it was given, and a picture to give it.
$receiver = "$Root\scratch\Receiver.exe"
if (-not (Test-Path $receiver)) { Add-Type -TypeDefinition 'public class P{[System.STAThread]public static void Main(string[] a){var f=new System.Windows.Forms.Form();f.Text="Got "+string.Join("|",a);f.Width=500;System.Windows.Forms.Application.Run(f);}}' -ReferencedAssemblies System.Windows.Forms -OutputAssembly $receiver -OutputType WindowsApplication }
$file = "$data\my test picture.png"; $b = New-Object System.Drawing.Bitmap 64, 64; $b.Save($file); $b.Dispose()
$paint = Get-AppxPackage Microsoft.Paint; $paintFree = $paint -and -not (Get-Process mspaint -ErrorAction SilentlyContinue)
$pins = "chosen = true`n[[pins]]`nkey = '$($receiver.ToLower())'`nname = 'Receiver'`nexe = '$receiver'`n"
if ($paintFree) { $id = "$($paint.PackageFamilyName)!App"; $pins += "[[pins]]`nkey = '$($id.ToLower())'`nname = 'Paint'`naumid = '$id'`n" }
$pins | Set-Content "$data\pins.toml" -Encoding ascii
$mine = @(); $before = @(Get-Process Receiver, mspaint -ErrorAction SilentlyContinue).Id
Start-Shell $data
try {
  # Previews
  $w = Open-Script 'window.ps1' '-Titles "Peek one,Peek two" -Seconds 50'; $mine += $w
  Check 'test windows open' (Wait-For { Find '*PowerShell*' 'Dock' } 8000)
  Go 960 420; Start-Sleep -Milliseconds 300
  $i = Find '*PowerShell*' 'Dock'; Go $i.X $i.Y
  Check 'resting on an icon shows both windows' (Wait-For { (Find 'Peek one' '* windows') -and (Find 'Peek two' '* windows') } 2500)
  Start-Sleep -Milliseconds 300; [Desk]::Shot(400, 600, 1120, 480, "$Root\scratch\peek.png")
  $t = Find 'Peek one' '* windows'; Go $t.X $t.Y; Start-Sleep -Milliseconds 700
  Check 'previews stay while the pointer is on them' ([bool](Find 'Peek one' '* windows'))
  [Desk]::Click($false)
  Check 'clicking one brings it forward' (Wait-For { [Desk]::Front() -eq 'Peek one' }) ([Desk]::Front())
  Check 'and closes the previews' (-not (Find 'Peek*' '* windows'))
  $i = Find '*PowerShell*' 'Dock'; Go $i.X $i.Y; [void](Wait-For { Find 'Peek one' '* windows' } 2500); Go 960 420
  Check 'moving away closes them' (Wait-For { -not (Find 'Peek*' '* windows') } 1500)

  # The bar keeps the app's name while our panel or a Windows one is open
  function Name-Place { (Get-Controls | Where-Object { $_.Window -eq 'Top bar' -and $_.Type -eq 'Text' }).Rect }
  $name = Name-Place
  $n = Find '*onnected*' 'Top bar'; Go $n.X $n.Y; [Desk]::Click($false)
  $open = Wait-For { [Desk]::Front() -eq 'Control Center' }; Start-Sleep -Milliseconds 400; $now = Name-Place
  Check 'app name stays under the Control Center' ($open -and $now -eq $name) "$name -> $now, front $([Desk]::Front())"
  if ($open) { [Desk]::Keys(0x1B) }; Check 'and Esc gives the app the keyboard back' (Wait-For { [Desk]::Front() -eq 'Peek one' }) ([Desk]::Front())
  $n = Find "*$((Get-Date).ToString('d MMM'))*" 'Top bar'; Go $n.X $n.Y; [Desk]::Click($false)
  [void](Wait-For { Find 'Notification center in Windows' 'Today' }); Start-Sleep -Milliseconds 400
  $n = Find 'Notification center in Windows' 'Today'; Go $n.X $n.Y; [Desk]::Click($false)
  $open = Wait-For { [Desk]::Front() -like 'Notification Cent*' }; Start-Sleep -Milliseconds 400; $now = Name-Place
  Check 'app name stays under a Windows panel' ($open -and $now -eq $name) "$name -> $now, front $([Desk]::Front())"
  [Desk]::EscPanel(); Start-Sleep -Milliseconds 500
  Stop-Process -Id $w.Id

  # Dropping files
  $s = Open-Script 'drag.ps1' "-File `"$file`" -Seconds 120"; $mine += $s
  Check 'drag source opens' (Wait-For { [Desk]::Front() -eq 'Drag source' } 8000)
  $i = Need 'Receiver*'; Drag-To $i.X $i.Y
  [Desk]::Shot(400, 780, 1120, 300, "$Root\scratch\drop.png"); [Desk]::Button($false)
  Check 'dropped file opens in the app, name intact' (Wait-For { Get-Process Receiver -ErrorAction SilentlyContinue | Where-Object MainWindowTitle -eq "Got $file" }) ((Get-Process Receiver -ErrorAction SilentlyContinue).MainWindowTitle)
  Get-Process Receiver -ErrorAction SilentlyContinue | Where-Object Id -notin $before | Stop-Process
  if ($paintFree) {
    Get-Process mspaint -ErrorAction SilentlyContinue | Where-Object Id -notin $before | Stop-Process # Only this drop may count.
    $i = Need 'Paint*'; Drag-To $i.X $i.Y; [Desk]::Button($false)
    Check 'dropped file opens in a Store app' (Wait-For { Get-Process mspaint -ErrorAction SilentlyContinue | Where-Object MainWindowTitle -like 'my test picture*' } 9000) ((Get-Process mspaint -ErrorAction SilentlyContinue).MainWindowTitle)
    Get-Process mspaint -ErrorAction SilentlyContinue | Where-Object Id -notin $before | Stop-Process
  } else { 'SKIPPED Store app: Paint is missing or already open' }
  $i = Need 'Recycle Bin*'; Drag-To $i.X $i.Y; [Desk]::Button($false); Start-Sleep -Milliseconds 400
  Check 'the bin refuses files' (Test-Path $file)
} finally {
  [Desk]::Button($false); Stop-Shell
  foreach ($p in $mine) { if ($p -and -not $p.HasExited) { Stop-Process -Id $p.Id -ErrorAction SilentlyContinue } }
}
Check 'nothing was logged' (-not (Test-Path "$data\logs\shell.log")) (Get-Content "$data\logs\shell.log" -ErrorAction SilentlyContinue)
"$fail failed"
