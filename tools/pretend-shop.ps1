# A pretend shop on this PC, for testing licences: http://127.0.0.1:<Port>. Ends by itself after -Seconds.
# Keys: GOOD-KEY-1 works on one PC at a time. USED-KEY-1, REFUNDED-KEY-1 and OTHER-KEY-1 (another product) fail. Anything else is unknown.
# Writes what it was asked to -Log. While the file "<Log>.refunded" exists, checks say that every key was refunded.
param([int]$Port = 8791, [int]$Seconds = 60, [string]$Log = "$env:TEMP\pretend-shop.log")
$l = New-Object System.Net.Sockets.TcpListener ([System.Net.IPAddress]::Loopback), $Port; $l.Start()
$end = (Get-Date).AddSeconds($Seconds); $active = $null
while ((Get-Date) -lt $end) {
  if (-not $l.Pending()) { Start-Sleep -Milliseconds 30; continue }
  $c = $l.AcceptTcpClient(); $s = $c.GetStream(); $s.ReadTimeout = 3000; $text = ''; $b = New-Object byte[] 4096
  try {
    do { $n = $s.Read($b, 0, 4096); $text += [Text.Encoding]::UTF8.GetString($b, 0, $n); $head, $body = $text -split "`r`n`r`n", 2 } while ($n -and $body.Length -lt [int]([regex]::Match($text, '(?i)content-length: (\d+)').Groups[1].Value))
    $what = [regex]::Match($head, '^POST /licenses/(\w+)').Groups[1].Value; $q = $body | ConvertFrom-Json; $key = $q.license_key
    "$what $body" | Add-Content $Log
    $no = { param($code) "{`"code`":`"$code`",`"message`":`"`"}" }
    $status, $answer = switch ($what) {
      'activate' {
        if ($key -eq 'GOOD-KEY-1' -and -not $active) { $active = "lki_$(Get-Random)"; 201, "{`"id`":`"$active`",`"business_id`":`"bus_test`",`"product`":{`"product_id`":`"pdt_test`"}}" }
        elseif ($key -in 'GOOD-KEY-1', 'USED-KEY-1') { 422, (& $no 'LICENSE_KEY_LIMIT_REACHED') }
        elseif ($key -eq 'REFUNDED-KEY-1') { 403, (& $no 'LICENSE_KEY_INACTIVE') }
        elseif ($key -eq 'OTHER-KEY-1') { 201, '{"id":"lki_other","business_id":"bus_else","product":{"product_id":"pdt_else"}}' }
        else { 404, (& $no 'NOT_FOUND') }
      }
      'validate' { 200, "{`"valid`":$(if ((Test-Path "$Log.refunded") -or $q.license_key_instance_id -ne $active) { 'false' } else { 'true' })}" }
      'deactivate' { if ($q.license_key_instance_id -eq $active) { $active = $null; 200, '' } else { 404, (& $no 'NOT_FOUND') } }
      default { 404, '' }
    }
    $out = [Text.Encoding]::UTF8.GetBytes("HTTP/1.1 $status X`r`nContent-Type: application/json`r`nContent-Length: $($answer.Length)`r`nConnection: close`r`n`r`n$answer"); $s.Write($out, 0, $out.Length)
  } catch { "error $_" | Add-Content $Log } finally { $c.Close() }
}
$l.Stop()
