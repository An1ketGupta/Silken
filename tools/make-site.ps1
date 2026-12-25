# Builds the website from site\ and product.toml into target\site. Upload that folder to any host for static files.
# -Preview builds it even if product.toml isn't complete, and marks what is missing in yellow.
# -Preview -Complete fills the gaps with made-up values instead, to see the finished site.
param([switch]$Preview, [switch]$Complete)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\product.ps1"
$from = "$(Split-Path $PSScriptRoot)\site"; $to = "$(Split-Path $PSScriptRoot)\target\site"
$needed = 'site', 'support', 'seller', 'country'
if ($Complete) {
  if (-not $Preview) { throw '-Complete is only for a preview' }
  $sample = @{ site = 'https://shop.example'; support = 'help@shop.example'; seller = 'Example Seller'; country = 'Exampleland'; shop_business = 'bus_example'; shop_product = 'pdt_example'; store_link = 'https://apps.microsoft.com/detail/example' }
  foreach ($k in $sample.Keys) { if (-not $Info[$k]) { $Info[$k] = $sample[$k] } }
}
$missing = @($needed | Where-Object { -not $Info[$_] })
if ($missing -and -not $Preview) { throw "product.toml still needs: $($missing -join ', '). Use -Preview to look at the site without them." }

$on = @{ site = [bool]$Info.site; store = [bool]$Info.store_link; shop = $Info.site -and $Info.shop_business -and $Info.shop_product }
$Info.checkout = "https://$(if ($Info.shop_mode -eq 'test') { 'test.' })checkout.dodopayments.com/buy/$($Info.shop_product)?quantity=1&redirect_url=$([uri]::EscapeDataString("$($Info.site)/thanks.html"))"

function Choose($text) {
  # Leaves only the parts between {{if x}}, {{else}} and {{end}} that apply, starting with the innermost.
  $part = '((?:(?!\{\{(?:if |else|end)).)*)'
  do {
    $before = $text
    $text = [regex]::Replace($text, "(?s)\{\{if (\w+)\}\}$part(?:\{\{else\}\}$part)?\{\{end\}\}", { param($m) if (-not $on.ContainsKey($m.Groups[1].Value)) { throw "unknown condition $($m.Value)" }; if ($on[$m.Groups[1].Value]) { $m.Groups[2].Value } else { $m.Groups[3].Value } })
  } while ($text -ne $before)
  $text
}
function Fill($text, [switch]$Plain) {
  [regex]::Replace($text, '\{\{(\w+)\}\}', { param($m) $k = $m.Groups[1].Value
    if ($Info[$k]) { [Net.WebUtility]::HtmlEncode($Info[$k]) } elseif ($k -notin $needed) { throw "nothing known as {{$k}}" } elseif ($Plain) { "[$k]" } else { "<span class=""missing"">[$k]</span>" } })
}

if (Test-Path $to) { Remove-Item $to -Recurse -Force }; New-Item -ItemType Directory $to -Force | Out-Null
Copy-Item "$from\*.css", "$from\*.js" $to
Copy-Item "$PSScriptRoot\package\assets\store-listing-300.png" "$to\icon.png"
$layout = [IO.File]::ReadAllText("$from\layout.html")
foreach ($f in Get-ChildItem "$from\*.html" -Exclude layout.html) {
  $text = [IO.File]::ReadAllText($f.FullName)
  if ($text -notmatch '^<!-- (.+?) \| (.+?) \| (\w+) -->\r?\n') { throw "$($f.Name) must start with <!-- title | description | kind -->" }
  $head = $Matches; $page = Choose $layout.Replace('{{content}}', $text.Substring($head[0].Length).TrimEnd())
  # Titles and addresses can't hold the yellow mark.
  $page = $page.Replace('{{title}}', (Fill $head[1] -Plain)).Replace('{{about}}', (Fill $head[2] -Plain)).Replace('{{kind}}', $head[3]).Replace('{{file}}', $f.Name.Replace('index.html', ''))
  $page = [regex]::Replace($page, '(?:href|content)="[^"]*"', { param($m) Fill $m.Value -Plain })
  $page = Fill $page
  if ($page.Contains('{{')) { throw "$($f.Name) still has something in braces" }
  foreach ($a in [regex]::Matches($page, '(?:href|src)="([^":#]*)(?:#([^"]*))?"')) {
    $file = $a.Groups[1].Value; $source = "$from\$(if ($file) { $file } else { $f.Name })"
    if ($file -ne 'icon.png' -and -not (Test-Path $source)) { throw "$($f.Name) links to $file, which doesn't exist" }
    if ($a.Groups[2].Value -and [IO.File]::ReadAllText($(if ($source.EndsWith('.html')) { $source } else { $f.FullName })) -notmatch "id=""$($a.Groups[2].Value)""" -and $a.Groups[2].Value -ne 'main') { throw "$($f.Name) links to a missing place, $($a.Value)" }
  }
  [IO.File]::WriteAllText("$to\$($f.Name)", $page)
}
"$to`: $((Get-ChildItem $to).Count) files, {0:n0} KB$(if ($missing) { ". Still missing: $($missing -join ', ')" })" -f ((Get-ChildItem $to | Measure-Object Length -Sum).Sum / 1KB)
