<#
.SYNOPSIS
  Says what is new in a version, for its page in GitHub: its part of CHANGELOG.md. One of develop, as 0.3.0-dev.2.1a2b3c4, has that of the one it goes to.
#>
param([Parameter(Mandatory)][string]$Version)
$root = Split-Path $PSScriptRoot
$parts = (Get-Content "$root\CHANGELOG.md" -Raw -Encoding utf8) -replace "`r" -split '(?m)^(?=## )'
$of = { param($name) $parts | Where-Object { $_ -match "^## $([regex]::Escape($name))(\s|$)" } | Select-Object -First 1 }
$part = & $of $Version.Split('-')[0]
$said = if ($part) { ($part -replace '^## .*').Trim() }
$last = git -C $root tag --merged HEAD | Where-Object { $_ -match '^v\d+\.\d+\.\d+$' -and $_ -ne "v$Version" } | Sort-Object { [version]$_.Substring(1) } | Select-Object -Last 1
if ($said) { "$said`n" } else { "Without anything to notice for who uses it.`n" }
if ($last) { "**All the changes**: https://github.com/juliocliment/OpenGUITest/compare/$last...v$Version" }
