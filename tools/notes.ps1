<#
.SYNOPSIS
  Says what is new in a version, for its page in GitHub: its part of CHANGELOG.md. One of develop, as 0.3.0-dev.2.1a2b3c4, says first only what
  the one before it did not have, and below, folded, all that the version it goes to brings.
#>
param([Parameter(Mandatory)][string]$Version)
$root = Split-Path $PSScriptRoot
# What Git gives is read as it is written.
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$parts = (Get-Content "$root\CHANGELOG.md" -Raw -Encoding utf8) -replace "`r" -split '(?m)^(?=## )'
$number = $Version.Split('-')[0]
$part = $parts | Where-Object { $_ -match "^## $([regex]::Escape($number))(\s|$)" } | Select-Object -First 1
$said = if ($part) { ($part -replace '^## .*').Trim() }
$nothing = 'Without anything to notice for who uses it.'
$tags = @(git -C $root tag --merged HEAD | Where-Object { $_ -ne "v$Version" })
$last = $tags | Where-Object { $_ -match '^v\d+\.\d+\.\d+$' } | Sort-Object { [version]$_.Substring(1) } | Select-Object -Last 1
# The nearest one of develop, when there is one after the last version.
$before = if ($Version -match '-dev') {
    $tags | Where-Object { $_ -match '^v\d+\.\d+\.\d+-dev' -and (-not $last -or [int](git -C $root rev-list --count "$last..$_")) } |
        Sort-Object { [int](git -C $root rev-list --count "$_..HEAD") } | Select-Object -First 1
}
if ($before) {
    $known = @(git -C $root show "${before}:CHANGELOG.md" | ForEach-Object { $_.Trim() })
    # Each new line, below the title of its group: without it, what may make a test fail would be one more.
    $title = ''
    $new = @(foreach ($line in "$said" -split "`n" | Where-Object { $_.Trim() }) {
        if ($line -match '^### ') { $title = $line }
        elseif ($known -notcontains $line.Trim()) {
            if ($title) { "`n$title`n"; $title = '' }
            $line
        }
    })
    "**New since $($before.Substring(1))**`n"
    if ($new) { ($new -join "`n") + "`n" } else { "$nothing`n" }
    if ($said) { "<details>`n<summary>All that $number brings</summary>`n`n$said`n`n</details>`n" }
} elseif ($said) { "$said`n" } else { "$nothing`n" }
$from = if ($before) { $before } else { $last }
if ($from) { "**All the changes**: https://github.com/juliocliment/OpenGUITest/compare/$from...v$Version" }
