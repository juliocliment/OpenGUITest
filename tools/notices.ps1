<#
.SYNOPSIS
  Writes the licenses of the libraries that go inside of the programs, that have to go with them: THIRD-PARTY.txt.
.DESCRIPTION
  The list is that of Cargo, without what is only used to build. It stops when a library has a license that is not known to go with the GPL 3, or none.
  Those of the standard library of Rust come from the page that it has for it. Each text goes once, with all that use it: that page repeats them.
  The texts are those of each library or, when it does not have them inside, the usual ones of tools\licenses, with its authors.
#>
param([Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$known = 'MIT', 'Apache-2.0', 'Apache-2.0 WITH LLVM-exception', 'BSD-2-Clause', 'BSD-3-Clause', 'ISC', 'Zlib', 'BSL-1.0', '0BSD', 'Unlicense', 'CC0-1.0', 'Unicode-3.0', 'OFL-1.1', 'Ubuntu-font-1.0', 'LGPL-2.1-or-later', 'GPL-3.0-only'

# Whether one can choose among its licenses so that all are known: `(MIT OR Apache-2.0) AND OFL-1.1`.
function Test-License([string]$text) {
    $names = '[A-Za-z0-9.+-]+(?: WITH [A-Za-z0-9.-]+)?'
    $said = [regex]::Replace($text.Replace('/', ' OR '), "\b(?!(?:AND|OR)\b)$names", { param($m) if ($known -contains $m.Value) { 'true' } else { 'false' } })
    if ($said -notmatch '^(?:true|false|AND|OR|[() ])+$') { return $false }
    [bool](New-Object Data.DataTable).Compute($said, '')
}

# What is linked in each program: the libraries of the libraries, but not those that only write code while it is compiled.
$all = @{}
foreach ($part in @{ folder = $root; target = 'x86_64-pc-windows-gnu' }, @{ folder = "$root\agent"; target = 'i686-pc-windows-msvc' }) {
    Push-Location $part.folder
    try { $data = cargo metadata --offline --locked --format-version 1 --filter-platform $part.target | ConvertFrom-Json } finally { Pop-Location }
    if ($LASTEXITCODE) { throw 'cargo metadata has failed' }
    $packages = @{}; foreach ($p in $data.packages) { $packages[$p.id] = $p }
    $nodes = @{}; foreach ($n in $data.resolve.nodes) { $nodes[$n.id] = $n }
    $left = [Collections.Generic.Stack[string]]::new([string[]]$data.workspace_members)
    $seen = @{}
    while ($left.Count) {
        $id = $left.Pop()
        if ($seen[$id]) { continue }
        $seen[$id] = $true
        $p = $packages[$id]
        if ($p.targets.kind -contains 'proc-macro') { continue }
        if ($p.source) { $all["$($p.name) $($p.version)"] = $p }
        foreach ($d in $nodes[$id].deps) { if ($d.dep_kinds | Where-Object { -not $_.kind }) { $left.Push($d.pkg) } }
    }
}

# Each text once, with those that have it.
$texts = [ordered]@{}
function Add-Text([string]$who, [string]$text) {
    $text = ($text -replace "`r", '').Trim()
    $key = $text -replace '\s+', ' '
    if (-not $texts.Contains($key)) { $texts[$key] = @{ text = $text; who = [Collections.Generic.List[string]]::new() } }
    if (-not $texts[$key].who.Contains($who)) { $texts[$key].who.Add($who) }
}
$wrong = @()
$names = [string[]]$all.Keys; [Array]::Sort($names, [StringComparer]::OrdinalIgnoreCase)
foreach ($name in $names) {
    $p = $all[$name]
    if (-not $p.license -or -not (Test-License $p.license)) { $wrong += "${name}: $($p.license)"; continue }
    $folder = Split-Path $p.manifest_path
    $own = @(Get-ChildItem $folder -File | Where-Object Name -match '^(licen[sc]e|copying|copyright|unlicense|notice)') + @(Get-ChildItem "$folder\fonts" -File -Filter *.txt -ErrorAction SilentlyContinue)
    foreach ($f in $own) { Add-Text $name (Get-Content $f.FullName -Raw -Encoding utf8) }
    if (-not ($own | Where-Object DirectoryName -eq $folder)) {
        $usual = 'MIT', 'Apache-2.0', 'BSL-1.0' | Where-Object { $p.license -match "\b$([regex]::Escape($_))" } | Select-Object -First 1
        if (-not $usual) { $wrong += "${name}: without its text, $($p.license)"; continue }
        $authors = ($p.authors -replace '\s*<[^>]*>') -join ', '
        Add-Text $name "Copyright (c) $(if ($authors) { $authors } else { "The authors of $($p.name)" })`n`n$(Get-Content "$PSScriptRoot\licenses\$usual.txt" -Raw -Encoding utf8)"
    }
    if ($name -like 'accesskit*') { Add-Text "$name, in part" (Get-Content "$PSScriptRoot\licenses\chromium.txt" -Raw -Encoding utf8) }
}
if ($wrong) { throw "Licenses to be looked at, in tools\notices.ps1:`n$($wrong -join "`n")" }

# The standard library of Rust: first its own files and then the libraries that it uses.
$page = Get-Content "$(rustc --print sysroot)\share\doc\rust\COPYRIGHT-library.html" -Raw -Encoding utf8
function Get-Plain([string]$html) { [Net.WebUtility]::HtmlDecode(($html -replace '(?s)<style.*?</style>|<[^>]+>')) -replace "`r" -replace '(?m)^[ \t]+$' -replace "\n{3,}", "`n`n" }
$own, $others = $page -split '<h2[^>]*>\s*Out-of-tree dependencies\s*</h2>', 2
$parts = @(if ($others) { $others -split '(?=<h3>)' | Where-Object { $_ -match '^<h3>' } })
if (-not $parts) { throw 'The page of licenses of Rust has another form: tools\notices.ps1 has to be changed' }
Add-Text 'Standard library of Rust' (Get-Plain ($own -replace '(?s)^.*?<body[^>]*>'))
foreach ($usual in 'MIT', 'Apache-2.0') { Add-Text 'Standard library of Rust' "Copyright (c) The Rust Project Developers`n`n$(Get-Content "$PSScriptRoot\licenses\$usual.txt" -Raw -Encoding utf8)" }
$inside = foreach ($part in $parts) {
    $name = (Get-Plain ([regex]::Match($part, '(?s)<h3>(.*?)</h3>').Groups[1].Value)) -replace '^[^A-Za-z0-9_]+' -replace '-(?=\d+\.\d)', ' '
    $license = (Get-Plain ([regex]::Match($part, '(?s)<b>License:</b>(.*?)</p>').Groups[1].Value)).Trim()
    foreach ($text in [regex]::Matches($part, '(?s)<pre>(.*?)</pre>')) { Add-Text "$($name.Trim()), of Rust" ([Net.WebUtility]::HtmlDecode($text.Groups[1].Value)) }
    "  $($name.Trim()) - $license"
}
Add-Text 'MinGW-w64 and GCC' (Get-Content "$PSScriptRoot\licenses\mingw.txt" -Raw -Encoding utf8)

$line = '=' * 100
$list = ($names | ForEach-Object { "  $_ - $($all[$_].license)$(if ($all[$_].repository) { " - $($all[$_].repository)" })" }) -join "`n"
$body = ($texts.Values | ForEach-Object { "$line`n$($_.who -join "`n")`n$line`n`n$($_.text)`n" }) -join "`n"
$text = "OpenGUITest is under the GNU General Public License, version 3: LICENSE.txt.`n`nIts programs have inside the libraries of this list. Their licenses go after it.`n`n$list`n`nThe standard library of Rust, that also goes in, is made with these ones, though not all of them are in the programs:`n`n$($inside -join "`n")`n`n$body"
[IO.File]::WriteAllText((Join-Path $Out 'THIRD-PARTY.txt'), $text.Replace("`n", "`r`n"), [Text.UTF8Encoding]::new($false))
"$($names.Count) libraries and $($parts.Count) of Rust, $($texts.Count) texts"
