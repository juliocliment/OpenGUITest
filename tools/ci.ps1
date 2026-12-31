<#
.SYNOPSIS
  Downloads OpenGUITest, runs a suite and says how it went. It is what the action of GitHub does (action.yml), and any other system can call it.
.EXAMPLE
  .\ci.ps1 -Suite Tests\Shop.pjs -Arguments '--project Till --retry' -Version 0.4.1
#>
param(
    [Parameter(Mandatory)][string]$Suite,
    # As they are written in the command line.
    [string]$Arguments = '',
    # Without it, the last one.
    [string]$Version = '',
    # One that is already there, instead of downloading it.
    [string]$Folder = '',
    [string]$Results = 'openguitest-results',
    [ValidateSet('yes', 'no')][string]$Fail = 'yes'
)
$ErrorActionPreference = 'Stop'
# Drawing its progress makes Windows PowerShell download many times slower.
$ProgressPreference = 'SilentlyContinue'
$repository = 'juliocliment/OpenGUITest'

function Get-Release {
    # With the token of the job, when there is one: without it, GitHub answers few times in an hour to each address.
    $headers = @{ 'User-Agent' = 'OpenGUITest'; Accept = 'application/vnd.github+json' }
    if ($env:GH_TOKEN) { $headers.Authorization = "Bearer $env:GH_TOKEN" }
    $which = if ($Version) { "tags/v$($Version -replace '^v')" } else { 'latest' }
    Invoke-RestMethod "https://api.github.com/repos/$repository/releases/$which" -Headers $headers -UseBasicParsing
}

if (-not $Folder) {
    $release = Get-Release
    $zip = $release.assets | Where-Object { $_.name -like 'OpenGUITest-*-windows-x64.zip' } | Select-Object -First 1
    if (-not $zip) { throw "The version $($release.tag_name) has no zip" }
    $temp = if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { [IO.Path]::GetTempPath() }
    $Folder = Join-Path $temp ([IO.Path]::GetFileNameWithoutExtension($zip.name))
    if (-not (Test-Path "$Folder\OpenGUITestRunner.exe")) {
        "Downloading $($zip.name)"
        $file = "$Folder.zip"
        Invoke-WebRequest $zip.browser_download_url -OutFile $file -UseBasicParsing
        $sum = "sha256:$((Get-FileHash $file -Algorithm SHA256).Hash)"
        if ($zip.digest -and $zip.digest -ne $sum) { throw "$($zip.name) is not what was published: $sum instead of $($zip.digest)" }
        # The zip has a folder with its own name.
        Expand-Archive $file $temp -Force
        Remove-Item $file
    }
}
$runner = Join-Path (Resolve-Path $Folder).ProviderPath 'OpenGUITestRunner.exe'
if (-not (Test-Path $runner)) { throw "There is no OpenGUITestRunner.exe in $Folder" }

$Results = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Results).TrimEnd('\', '/')
# What another run left would be taken for what this one says.
Remove-Item "$Results\junit.xml" -ErrorAction SilentlyContinue
# The arguments go as they are. It waits only for the runner: with -Wait, it would also be for the programs that the tests leave open.
$run = Start-Process $runner "run `"$Suite`" --quiet --results `"$Results`" $Arguments" -NoNewWindow -PassThru -WorkingDirectory (Get-Location).ProviderPath
# Without asking for it now, the code is lost when it ends.
$null = $run.Handle
$run.WaitForExit()
$code = $run.ExitCode

if ($env:GITHUB_OUTPUT) { "results=$Results", "code=$code" | Out-File $env:GITHUB_OUTPUT -Append -Encoding utf8 }
$said = $null
if (Test-Path "$Results\junit.xml") {
    $said = [xml]::new()
    $said.Load("$Results\junit.xml")
}
if ($env:GITHUB_STEP_SUMMARY -and $said) {
    $all = $said.testsuite
    # In a table, what is written cannot have bars, lines nor marks.
    $cell = { param($text) $line = ("$text".Trim() -split '\r?\n')[0]; [Net.WebUtility]::HtmlEncode($line.Substring(0, [Math]::Min(300, $line.Length))) -replace '\|', '&#124;' -replace '([\\`*_\[\]])', '\$1' }
    $page = @("### $(& $cell $all.name): $($all.tests) tests, $([int]$all.failures + [int]$all.errors) with errors, $($all.skipped) not run", '')
    $bad = @($said.SelectNodes('//testcase[failure or error]'))
    if ($bad) {
        $page += '| Test | Error |', '|---|---|'
        # A page of GitHub has a limit.
        $page += $bad | Select-Object -First 100 | ForEach-Object { $why = $_.SelectSingleNode('failure|error'); "| $(& $cell $_.name) | $(& $cell $(if ($why.GetAttribute('message')) { $why.GetAttribute('message') } else { $why.InnerText })) |" }
        if ($bad.Count -gt 100) { $page += '', "And $($bad.Count - 100) more." }
    }
    $page + '' | Out-File $env:GITHUB_STEP_SUMMARY -Append -Encoding utf8
}
# The runner says 1 too when nothing has run, or when the run has been cut or stopped by somebody: that is not a test that fails.
$failed = if ($said) { @($said.SelectNodes('//testcase[failure or error]')).Count } else { 0 }
$cut = if ($said) { @($said.SelectNodes("//skipped[contains(@message, 'longest time') or contains(@message, 'aborted')]")).Count } else { 0 }
if ($code -eq 1 -and $Fail -eq 'no' -and $failed -and -not $cut) { $code = 0 }
exit $code
