# Plays a silent track with a title, so the bar has something to show.
param([int]$Seconds = 15, [string]$Title = 'Silent Test')
$wav = "$env:TEMP\shell-test-silence.wav"; $n = 8000 * 30
$m = New-Object IO.MemoryStream; $w = New-Object IO.BinaryWriter $m
$w.Write([Text.Encoding]::ASCII.GetBytes('RIFF')); $w.Write([int](36 + $n)); $w.Write([Text.Encoding]::ASCII.GetBytes('WAVEfmt ')); $w.Write(16); $w.Write([int16]1); $w.Write([int16]1); $w.Write(8000); $w.Write(8000); $w.Write([int16]1); $w.Write([int16]8)
$w.Write([Text.Encoding]::ASCII.GetBytes('data')); $w.Write($n); $b = New-Object byte[] $n; for ($i = 0; $i -lt $n; $i++) { $b[$i] = 128 }; $w.Write($b); [IO.File]::WriteAllBytes($wav, $m.ToArray())
$p = [Activator]::CreateInstance([Windows.Media.Playback.MediaPlayer, Windows.Media, ContentType = WindowsRuntime])
$s = [Windows.Media.Core.MediaSource, Windows.Media, ContentType = WindowsRuntime]::CreateFromUri([Uri]$wav)
$i = [Activator]::CreateInstance([Windows.Media.Playback.MediaPlaybackItem, Windows.Media, ContentType = WindowsRuntime], $s)
$d = $i.GetDisplayProperties(); $d.Type = 'Music'; $d.MusicProperties.Title = $Title; $d.MusicProperties.Artist = 'Shell'; $i.ApplyDisplayProperties($d)
$p.IsLoopingEnabled = $true; $p.Source = $i; $p.Play(); Start-Sleep $Seconds; $p.Dispose(); Remove-Item $wav -ErrorAction SilentlyContinue
