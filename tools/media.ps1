# Plays a silent track with a title, and a cover if -Cover names a picture, so the bar has something to show.
param([int]$Seconds = 15, [string]$Title = 'Silent Test', [string]$Cover = '')
$wav = "$env:TEMP\shell-test-silence.wav"; $n = 8000 * 30
$m = New-Object IO.MemoryStream; $w = New-Object IO.BinaryWriter $m
$w.Write([Text.Encoding]::ASCII.GetBytes('RIFF')); $w.Write([int](36 + $n)); $w.Write([Text.Encoding]::ASCII.GetBytes('WAVEfmt ')); $w.Write(16); $w.Write([int16]1); $w.Write([int16]1); $w.Write(8000); $w.Write(8000); $w.Write([int16]1); $w.Write([int16]8)
$w.Write([Text.Encoding]::ASCII.GetBytes('data')); $w.Write($n); $b = New-Object byte[] $n; for ($i = 0; $i -lt $n; $i++) { $b[$i] = 128 }; $w.Write($b); [IO.File]::WriteAllBytes($wav, $m.ToArray())
$p = [Activator]::CreateInstance([Windows.Media.Playback.MediaPlayer, Windows.Media, ContentType = WindowsRuntime])
$s = [Windows.Media.Core.MediaSource, Windows.Media, ContentType = WindowsRuntime]::CreateFromUri([Uri]$wav)
$i = [Activator]::CreateInstance([Windows.Media.Playback.MediaPlaybackItem, Windows.Media, ContentType = WindowsRuntime], $s)
$d = $i.GetDisplayProperties(); $d.Type = 'Music'; $d.MusicProperties.Title = $Title; $d.MusicProperties.Artist = 'Shell'
if ($Cover) {
  Add-Type -AssemblyName System.Runtime.WindowsRuntime
  $as = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
  $ft = [Windows.Storage.StorageFile, Windows.Storage, ContentType = WindowsRuntime]
  $k = $as.MakeGenericMethod($ft).Invoke($null, @($ft::GetFileFromPathAsync($Cover))); [void]$k.Wait(5000)
  $d.Thumbnail = [Windows.Storage.Streams.RandomAccessStreamReference, Windows.Storage.Streams, ContentType = WindowsRuntime]::CreateFromFile($k.Result)
}
$i.ApplyDisplayProperties($d)
$p.IsLoopingEnabled = $true; $p.Source = $i; $p.Play(); Start-Sleep $Seconds; $p.Dispose(); Remove-Item $wav -ErrorAction SilentlyContinue
