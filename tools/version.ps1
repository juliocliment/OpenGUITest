<#
.SYNOPSIS
  Says the version of what is going to be built. Nothing has to be written for each one: it comes from the tags of Git.
.DESCRIPTION
  In main, the second number goes up: after v0.1.0, 0.2.0. In any other branch, the third one, by the commits since the last version, with `-dev`
  and the commit: 0.1.3-dev.1a2b3c4. The one of Cargo.toml is that of the first time, and that of a bigger change, such as 1.0.0.
#>
$root = Split-Path $PSScriptRoot
$first = [regex]::Match((Get-Content "$root\Cargo.toml" -Raw), '(?m)^version = "([\d.]+)"').Groups[1].Value
$branch = if ($env:GITHUB_REF_NAME) { $env:GITHUB_REF_NAME } else { git -C $root branch --show-current }
$versions = { $input | Where-Object { $_ -match '^v\d+\.\d+\.\d+$' } | ForEach-Object { [version]$_.Substring(1) } | Sort-Object -Descending }
$last = git -C $root tag --list | & $versions | Select-Object -First 1
if ($branch -eq 'main') {
    # It is built again.
    $same = git -C $root tag --points-at HEAD | & $versions | Select-Object -First 1
    if ($same) { return "$same" }
    $next = if ($last) { [version]::new($last.Major, $last.Minor + 1, 0) }
    return "$(if ($next -and $next -gt [version]$first) { $next } else { $first })"
}
$next = if ($last) { [version]::new($last.Major, $last.Minor, $last.Build + [int](git -C $root rev-list --count "v$last..HEAD")) }
$commit = git -C $root rev-parse --short=7 HEAD
"$(if ($next -and $next -gt [version]$first) { $next } else { $first })-dev$(if ($commit) { ".$commit" })"
