# Draws the logo for the program and its setup, tools\setup\app.ico, and for the README, docs\pictures\logo.png.
# The files are kept in the repository, so run this only after changing the drawing.
# -Package draws the ones for the Microsoft Store into that folder instead. tools\package.ps1 does that each time.
param([string]$Package)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$dir = "$(Split-Path $PSScriptRoot)\docs\pictures"; New-Item -ItemType Directory $dir -Force | Out-Null

# A low sun over still water, as in our wallpaper. Drawn on a field of 100 by 100, large, and then made smaller.
$big = 1024; $k = $big / 100
function New-Points([double[]]$Numbers) { , [System.Drawing.PointF[]](0..($Numbers.Count / 2 - 1) | ForEach-Object { New-Object System.Drawing.PointF ($Numbers[2 * $_] * $k), ($Numbers[2 * $_ + 1] * $k) }) }
function New-Color([string]$Hex) { [System.Drawing.ColorTranslator]::FromHtml($Hex) }
function New-Large {
  $all = New-Object System.Drawing.Bitmap $big, $big
  $g = [System.Drawing.Graphics]::FromImage($all); $g.SmoothingMode = 'AntiAlias'; $g.PixelOffsetMode = 'HighQuality'
  $ends = New-Points 10, 0, 80, 100
  $sky = New-Object System.Drawing.Drawing2D.LinearGradientBrush $ends[0], $ends[1], (New-Color '#bfe8e4'), (New-Color '#f6e6c4'); $sky.WrapMode = 'TileFlipXY'
  $g.FillRectangle($sky, 0, 0, $big, $big)
  $g.FillEllipse((New-Object System.Drawing.SolidBrush (New-Color '#ff9d5c')), [single](38 * $k), [single](23 * $k), [single](38 * $k), [single](38 * $k))
  $waves = @{ Color = '#2f9c9f'; Line = 0, 57, 20, 46, 36, 62, 56, 55, 76, 48, 86, 46, 100, 54 }, @{ Color = '#0f5a70'; Line = 0, 76, 22, 67, 40, 82, 62, 75, 84, 68, 88, 68, 100, 73 }
  foreach ($wave in $waves) {
    $water = New-Object System.Drawing.Drawing2D.GraphicsPath
    $water.AddBeziers((New-Points $wave.Line)); $water.AddLines((New-Points 100, 101, 0, 101)); $water.CloseFigure()
    $g.FillPath((New-Object System.Drawing.SolidBrush (New-Color $wave.Color)), $water)
  }
  $g.Dispose()
  # The picture fills the tile as a brush, because a clipped edge would be jagged.
  $b = New-Object System.Drawing.Bitmap $big, $big
  $g = [System.Drawing.Graphics]::FromImage($b); $g.SmoothingMode = 'AntiAlias'; $g.PixelOffsetMode = 'HighQuality'
  $r = 46 * $k; $tile = New-Object System.Drawing.Drawing2D.GraphicsPath
  $tile.AddArc(0, 0, $r, $r, 180, 90); $tile.AddArc($big - $r, 0, $r, $r, 270, 90); $tile.AddArc($big - $r, $big - $r, $r, $r, 0, 90); $tile.AddArc(0, $big - $r, $r, $r, 90, 90); $tile.CloseFigure()
  $g.FillPath((New-Object System.Drawing.TextureBrush $all), $tile)
  $g.Dispose(); $all.Dispose(); $b
}
$large = New-Large
function New-Logo([int]$Size) {
  $b = New-Object System.Drawing.Bitmap $Size, $Size
  $g = [System.Drawing.Graphics]::FromImage($b); $g.InterpolationMode = 'HighQualityBicubic'; $g.PixelOffsetMode = 'HighQuality'
  $edge = New-Object System.Drawing.Imaging.ImageAttributes; $edge.SetWrapMode('TileFlipXY')
  $g.DrawImage($large, (New-Object System.Drawing.Rectangle 0, 0, $Size, $Size), 0, 0, $big, $big, 'Pixel', $edge)
  $g.Dispose(); $b
}
function Save($bitmap, $name) { $bitmap.Save("$dir\$name.png", [System.Drawing.Imaging.ImageFormat]::Png); $bitmap.Dispose() }

# The logo in the middle of a clear square, as large as that part of it.
function New-Tile([int]$Size, [double]$Part) {
  $b = New-Object System.Drawing.Bitmap $Size, $Size; $n = [int]($Size * $Part); $l = New-Logo $n
  $g = [System.Drawing.Graphics]::FromImage($b); $g.DrawImage($l, [int](($Size - $n) / 2), [int](($Size - $n) / 2), $n, $n); $g.Dispose(); $l.Dispose(); $b
}
if ($Package) {
  $dir = $Package
  foreach ($scale in 100, 125, 150, 200, 400) {
    $f = $scale / 100
    Save (New-Tile ([int](44 * $f)) 0.92) "Square44x44Logo.scale-$scale"
    Save (New-Tile ([int](150 * $f)) 0.5) "Square150x150Logo.scale-$scale"
    Save (New-Tile ([int](50 * $f)) 0.92) "StoreLogo.scale-$scale"
  }
  # The taskbar and Alt+Tab use these. Without the "unplated" ones, Windows puts a coloured square behind them.
  foreach ($n in 16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 256) {
    foreach ($kind in '', '_altform-unplated', '_altform-lightunplated') { Save (New-Logo $n) "Square44x44Logo.targetsize-$n$kind" }
  }
  return
}
Save (New-Logo 300) 'logo'

# The program's own icon, with one picture for each size.
$sizes = 16, 20, 24, 32, 40, 48, 64, 256
$pictures = foreach ($n in $sizes) { $m = New-Object IO.MemoryStream; $b = New-Logo $n; $b.Save($m, [System.Drawing.Imaging.ImageFormat]::Png); $b.Dispose(); , $m.ToArray() }
$o = New-Object IO.MemoryStream; $w = New-Object IO.BinaryWriter $o
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$sizes.Count); $at = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
  $n = [byte]($sizes[$i] % 256); $w.Write($n); $w.Write($n); $w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]32); $w.Write([uint32]$pictures[$i].Length); $w.Write([uint32]$at); $at += $pictures[$i].Length
}
foreach ($p in $pictures) { $w.Write($p) }
[IO.File]::WriteAllBytes("$PSScriptRoot\setup\app.ico", $o.ToArray())
"icon $([math]::Round($o.Length / 1KB)) KB"
