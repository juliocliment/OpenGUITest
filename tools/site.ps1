# Makes the web site in target\site: the pages of site\pages, and the guides from their .md files, so that nothing is written twice.
#   .\tools\site.ps1
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$from = Join-Path $root 'site'
$to = Join-Path $root 'target\site'
$github = 'https://github.com/juliocliment/OpenGUITest'

# The files that have a page here. Any other one is linked in GitHub.
$guides = [ordered]@{
    'docs/studio.md'                = 'docs/studio'
    'docs/runner.md'                = 'docs/runner'
    'docs/mcp.md'                   = 'docs/mcp'
    'docs/comparison.md'            = 'docs/comparison'
    'examples/CoffeeShop/README.md' = 'docs/coffeeshop'
    'CHANGELOG.md'                  = 'changes'
}
$places = @{ 'README.md' = '' }
foreach ($g in $guides.GetEnumerator()) { $places[$g.Key] = $g.Value + '/' }

# What is inside, and not the folder: a server that shows it may have it open.
if (Test-Path $to) { Get-ChildItem $to | Remove-Item -Recurse -Force }
$null = New-Item -ItemType Directory "$to\img" -Force
Copy-Item "$from\site.css" $to
$layout = Get-Content "$from\layout.html" -Raw

function Get-Up([string]$place) { if ($place) { '../' * $place.Split('/').Count } else { './' } }

# The HTML of some Markdown of the file $file, with its links going to the pages of here.
function ConvertTo-Page([string]$text, [string]$file) {
    $html = ($text | ConvertFrom-Markdown).Html
    $html = [regex]::Replace($html, '(href|src)="([^"#:]+)(#[^"]*)?"', {
        param($m)
        $path = [uri]::new([uri]::new("http://x/$file"), $m.Groups[2].Value).AbsolutePath.TrimStart('/')
        if ($m.Groups[1].Value -eq 'src') {
            Copy-Item (Join-Path $root $path) "$to\img"
            return 'src="{{root}}img/' + (Split-Path $path -Leaf) + '"'
        }
        $target = if ($places.ContainsKey($path)) { '{{root}}' + $places[$path] } else { "$github/blob/main/$path" }
        'href="' + $target + $m.Groups[3].Value + '"'
    })
    $html.Replace('<table>', '<div class="table"><table>').Replace('</table>', '</table></div>')
}

function Write-Page([string]$place, [string]$title, [string]$description, [string]$body) {
    $html = $layout.Replace('{{body}}', $body).Replace('{{title}}', $title).Replace('{{description}}', $description)
    # In the menu, the page where one is.
    if ($place) { $html = $html.Replace("<a href=`"{{root}}$($place.Split('/')[0])/`">", "<a aria-current=`"page`" href=`"{{root}}$($place.Split('/')[0])/`">") }
    $folder = Join-Path $to $place
    $null = New-Item -ItemType Directory $folder -Force
    Set-Content (Join-Path $folder 'index.html') $html.Replace('{{root}}', (Get-Up $place)) -NoNewline
}

$readme = Get-Content "$root\README.md" -Raw
foreach ($page in Get-ChildItem "$from\pages\*.html") {
    $text = Get-Content $page -Raw
    if ($text -notmatch '^<!-- (.+?) \| (.+?) -->') { throw "$($page.Name) does not begin with its title and its description" }
    $title, $description = $Matches[1], $Matches[2]
    # {{readme:A section}} is that section of README.md, without its title.
    $text = [regex]::Replace($text.Substring($Matches[0].Length), '\{\{readme:(.+?)\}\}', {
        param($m)
        $found = [regex]::Match($readme, "(?ms)^## $([regex]::Escape($m.Groups[1].Value))\r?\n(.*?)(?=^## |\z)")
        if (-not $found.Success) { throw "README.md has no section $($m.Groups[1].Value)" }
        ConvertTo-Page $found.Groups[1].Value 'README.md'
    })
    foreach ($m in [regex]::Matches($text, '\{\{root\}\}img/([\w.-]+)')) { Copy-Item "$root\images\$($m.Groups[1].Value)" "$to\img" }
    $place = if ($page.BaseName -eq 'index') { '' } else { $page.BaseName }
    Write-Page $place $title $description $text
}

foreach ($g in $guides.GetEnumerator()) {
    $html = ConvertTo-Page (Get-Content (Join-Path $root $g.Key) -Raw) $g.Key
    $title = [regex]::Match($html, '<h1[^>]*>(.*?)</h1>').Groups[1].Value -replace '<[^>]+>'
    $list = foreach ($m in [regex]::Matches($html, '<h([23]) id="([^"]+)">(.*?)</h[23]>')) {
        $class = if ($m.Groups[1].Value -eq '3') { ' class="sub"' }
        "<li$class><a href=`"#$($m.Groups[2].Value)`">$($m.Groups[3].Value -replace '<[^>]+>')</a></li>"
    }
    $body = "<div class=`"guide`"><nav class=`"toc`" aria-label=`"In this page`"><details open><summary>In this page</summary><ul>$($list -join "`n")</ul></details></nav>`n<article class=`"paper prose`">$html</article></div>"
    Write-Page $g.Value "$title - OpenGUITest" "$title, of OpenGUITest: TestComplete projects without TestComplete." $body
}

# A link to a page, a picture or a heading that is not there stops it.
$wrong = foreach ($file in Get-ChildItem $to -Recurse -Filter index.html) {
    $html = (Get-Content $file -Raw) -replace '(?s)<script>.*?</script>'
    foreach ($m in [regex]::Matches($html, '(?:href|src)="([^":?#]*)(?:\?[^"#]*)?(#[^"]+)?"')) {
        $path, $id = $m.Groups[1].Value, $m.Groups[2].Value.TrimStart('#')
        $target = if ($path) { Join-Path $file.DirectoryName $path } else { $file.FullName }
        if (Test-Path $target -PathType Container) { $target = Join-Path $target 'index.html' }
        if (-not (Test-Path $target)) { "$($file.FullName): $($m.Value)" }
        elseif ($id -and (Get-Content $target -Raw) -notmatch "id=`"$([regex]::Escape($id))`"") { "$($file.FullName): $($m.Value)" }
    }
    if ($html -match '\{\{') { "$($file.FullName): something without filling" }
}
if ($wrong) { throw "Links that go nowhere:`n$($wrong -join "`n")" }
"$((Get-ChildItem $to -Recurse -Filter index.html).Count) pages in $to"
