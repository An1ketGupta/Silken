# Draws the logo for the program and its setup, tools\setup\app.ico, and for the README, docs\pictures\logo.png.
# The files are kept in the repository, so run this only after changing the drawing.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$dir = "$(Split-Path $PSScriptRoot)\docs\pictures"; New-Item -ItemType Directory $dir -Force | Out-Null

# A wave over a shoreline of three dots: the bar's menu mark above, the dock below.
function New-Logo([int]$Width, [int]$Height, [double]$Part) {
  $b = New-Object System.Drawing.Bitmap $Width, $Height
  $g = [System.Drawing.Graphics]::FromImage($b); $g.SmoothingMode = 'AntiAlias'; $g.PixelOffsetMode = 'HighQuality'
  $s = [math]::Min($Width, $Height) * $Part; $x = ($Width - $s) / 2; $y = ($Height - $s) / 2
  $path = New-Object System.Drawing.Drawing2D.GraphicsPath; $r = $s * 0.46
  $path.AddArc($x, $y, $r, $r, 180, 90); $path.AddArc($x + $s - $r, $y, $r, $r, 270, 90); $path.AddArc($x + $s - $r, $y + $s - $r, $r, $r, 0, 90); $path.AddArc($x, $y + $s - $r, $r, $r, 90, 90); $path.CloseFigure()
  $box = New-Object System.Drawing.RectangleF ($x - 1), ($y - 1), ($s + 2), ($s + 2)
  $fill = New-Object System.Drawing.Drawing2D.LinearGradientBrush $box, ([System.Drawing.Color]::FromArgb(255, 20, 158, 150)), ([System.Drawing.Color]::FromArgb(255, 12, 74, 110)), 60.0
  $g.FillPath($fill, $path)
  # Thicker lines when small, or they would fade away.
  $w = $s * $(if ($s -lt 40) { 0.125 } else { 0.095 })
  $pen = New-Object System.Drawing.Pen ([System.Drawing.Color]::White), $w; $pen.StartCap = 'Round'; $pen.EndCap = 'Round'; $pen.LineJoin = 'Round'
  $points = [System.Drawing.PointF[]](0..48 | ForEach-Object { $u = $_ / 48.0; New-Object System.Drawing.PointF ($x + $s * (0.22 + 0.56 * $u)), ($y + $s * (0.42 - 0.085 * [math]::Sin($u * 3 * [math]::PI))) })
  $g.DrawLines($pen, $points)
  $d = $s * $(if ($s -lt 40) { 0.15 } else { 0.125 })
  foreach ($i in 0..2) {
    $soft = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb($(if ($i -eq 1) { 255 } else { 175 }), 255, 255, 255))
    $g.FillEllipse($soft, [single]($x + $s * (0.29 + 0.21 * $i) - $d / 2), [single]($y + $s * 0.70 - $d / 2), [single]$d, [single]$d)
  }
  $g.Dispose(); $b
}
function Save($bitmap, $name) { $bitmap.Save("$dir\$name.png", [System.Drawing.Imaging.ImageFormat]::Png); $bitmap.Dispose() }

Save (New-Logo 300 300 1.0) 'logo'

# The program's own icon, with one picture for each size.
$sizes = 16, 20, 24, 32, 40, 48, 64, 256
$pictures = foreach ($n in $sizes) { $m = New-Object IO.MemoryStream; $b = New-Logo $n $n 1.0; $b.Save($m, [System.Drawing.Imaging.ImageFormat]::Png); $b.Dispose(); , $m.ToArray() }
$o = New-Object IO.MemoryStream; $w = New-Object IO.BinaryWriter $o
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$sizes.Count); $at = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
  $n = [byte]($sizes[$i] % 256); $w.Write($n); $w.Write($n); $w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]32); $w.Write([uint32]$pictures[$i].Length); $w.Write([uint32]$at); $at += $pictures[$i].Length
}
foreach ($p in $pictures) { $w.Write($p) }
[IO.File]::WriteAllBytes("$PSScriptRoot\setup\app.ico", $o.ToArray())
"icon $([math]::Round($o.Length / 1KB)) KB"
