<#
.SYNOPSIS
  Says the version of what is going to be built. Nothing has to be written for each one: it comes from the tags of Git and from the commits.
.DESCRIPTION
  The next one after v0.2.0 is 0.2.1 when all the commits since then only fix or tidy (`Fix`, `Doc`, `Test`, `Refactor`, `Chore`), and 0.3.0 when any of
  them does more. The one of Cargo.toml is that of the first time, and that of a bigger change, such as 1.0.0.
  In main, that is the version. In any other branch it is on its way to it: 0.2.1-dev.3.1a2b3c4, with the commits since the last one and the last of them.
  -Next says the number that main would have.
#>
param([switch]$Next)
$root = Split-Path $PSScriptRoot
$first = [regex]::Match((Get-Content "$root\Cargo.toml" -Raw), '(?m)^version = "([\d.]+)"').Groups[1].Value
$branch = if ($env:GITHUB_REF_NAME) { $env:GITHUB_REF_NAME } else { git -C $root branch --show-current }
$versions = { $input | Where-Object { $_ -match '^v\d+\.\d+\.\d+$' } | ForEach-Object { [version]$_.Substring(1) } | Sort-Object -Descending }
$last = git -C $root tag --merged HEAD | & $versions | Select-Object -First 1
if ($branch -eq 'main' -and -not $Next) {
    # It is built again.
    $same = git -C $root tag --points-at HEAD | & $versions | Select-Object -First 1
    if ($same) { return "$same" }
}
$commits = @(if ($last) { git -C $root log --format=%s "v$last..HEAD" } else { git -C $root log --format=%s })
$small = -not ($commits | Where-Object { $_ -notmatch '^(\S+ - )?(Fix|Doc|Test|Refactor|Chore) - ' })
$number = if ($last) { if ($small) { [version]::new($last.Major, $last.Minor, $last.Build + 1) } else { [version]::new($last.Major, $last.Minor + 1, 0) } }
if (-not $number -or $number -lt [version]$first) { $number = $first }
if ($branch -eq 'main' -or $Next) { return "$number" }
$commit = git -C $root rev-parse --short=7 HEAD
"$number-dev$(if ($commit) { ".$($commits.Count).$commit" })"
