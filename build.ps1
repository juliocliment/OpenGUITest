<#
Compiles the runner and the editor (64 bits) and what is of 32 bits, the agent and what loads the libraries of the scripts, without internet, and leaves the programs in dist\, with what they need in dist\libs\, an example of their .ini files in dist\conf\, the languages in dist\lang\, the examples in dist\examples\ and the licenses in dist\docs\.
  .\build.ps1 [-App <folder>]    with the runner.ini of that folder, for an application
  .\build.ps1 -Installer         also makes the installer, in target\installer\ (tools\installer.ps1): it needs Inno Setup 6
#>
param([string]$App, [switch]$Installer)
$ErrorActionPreference = 'Stop'
$dist = "$PSScriptRoot\dist"
$env:OPENGUITEST_BUILD = & "$PSScriptRoot\tools\version.ps1"
New-Item -ItemType Directory -Force $dist | Out-Null
# The agents go first: the build of the runner puts them next to the program.
& "$PSScriptRoot\agent\java\build.ps1"
foreach ($part in "$PSScriptRoot\agent", "$PSScriptRoot\library", $PSScriptRoot) {
    Push-Location $part
    try {
        # Cargo writes its progress as if it were errors.
        $ErrorActionPreference = 'Continue'
        cargo build --release --offline
        $ErrorActionPreference = 'Stop'
        if ($LASTEXITCODE -ne 0) { throw "$part does not compile" }
    } finally { Pop-Location }
}
Get-ChildItem "$dist\*.old" | Remove-Item -ErrorAction SilentlyContinue
$built = 'OpenGUITestRunner.exe', 'library32.exe', 'net.dll', 'agent.dll', 'agent.jar', 'OpenGUITestStudio.exe', 'OpenGUITestMcp.exe' | ForEach-Object { "$PSScriptRoot\target\release\$_" } | Where-Object { $_ -notlike '*.jar' -or (Test-Path $_) }
$programs = 'OpenGUITestStudio.exe', 'OpenGUITestRunner.exe', 'OpenGUITestMcp.exe'
New-Item -ItemType Directory -Force "$dist\libs", "$dist\docs" | Out-Null
Get-ChildItem "$dist\libs\*.old" | Remove-Item -ErrorAction SilentlyContinue
foreach ($f in $built + "$PSScriptRoot\LICENSE.txt", "$PSScriptRoot\CHANGELOG.md") {
    $name = Split-Path $f -Leaf
    $part = if ($name -in $programs) { '' } elseif ($name -like '*.txt' -or $name -like '*.md') { 'docs' } else { 'libs' }
    $target = Join-Path (Join-Path $dist $part) $name
    if ((Test-Path $target) -and (Get-FileHash $f).Hash -eq (Get-FileHash $target).Hash) { continue }
    # What is open cannot be replaced, but it can be moved: it goes on until it is closed.
    try { Copy-Item $f $target } catch {
        Move-Item $target "$target.$(Get-Date -Format HHmmss).old"
        Copy-Item $f $target
    }
}
# The licenses of the libraries that go inside, that have to go with them.
& "$PSScriptRoot\tools\notices.ps1" "$dist\docs"
# As the properties of the programs say it.
$of = (Get-Item "$dist\OpenGUITestStudio.exe").VersionInfo
Set-Content "$dist\docs\version.txt" "$($of.ProductName) $($of.ProductVersion)"
# Of the settings, only the examples: those that are used are made with the first change, and a new version over the old one leaves them.
New-Item -ItemType Directory -Force "$dist\conf" | Out-Null
foreach ($f in "$PSScriptRoot\runner\runner.ini", "$PSScriptRoot\studio\OpenGUITestStudio.ini") {
    Copy-Item $f (Join-Path "$dist\conf" "$((Get-Item $f).BaseName).example.ini")
}
if ($App -and -not (Test-Path "$dist\conf\runner.ini")) { Copy-Item (Join-Path $App runner.ini) "$dist\conf" }
# The languages of the editor. Those of others stay.
New-Item -ItemType Directory -Force "$dist\lang" | Out-Null
Copy-Item "$PSScriptRoot\lang\*.tsv" "$dist\lang"
# The examples, with their application, and without what running them here has left.
foreach ($example in Get-ChildItem "$PSScriptRoot\examples" -Directory) {
    & "$($example.FullName)\App\build.ps1"
    if ($LASTEXITCODE -ne 0) { throw "The application of $($example.Name) does not compile" }
    New-Item -ItemType Directory -Force "$dist\examples\$($example.Name)" | Out-Null
    Get-ChildItem $example.FullName | Where-Object { $_.Name -ne 'Log' -and $_.Name -notlike '*.tcLogs' } | Copy-Item -Destination "$dist\examples\$($example.Name)" -Recurse -Force
}
# Up to the version 0.3.0 all of it was next to the programs.
foreach ($f in 'runner.exe', 'agent.dll', 'agent.jar', 'library32.exe', 'net.dll', 'LICENSE.txt', 'CHANGELOG.md', 'THIRD-PARTY.txt', 'version.txt') { Remove-Item "$dist\$f" -ErrorAction SilentlyContinue }
# The first time that Windows sees a program, its antivirus looks at it before letting it begin, and that takes some seconds: now, and not when it is opened.
foreach ($f in $programs) {
    $t = [Diagnostics.Stopwatch]::StartNew()
    Start-Process "$dist\$f" '--version' -Wait -WindowStyle Hidden
    Write-Output "$f begins in $($t.ElapsedMilliseconds) ms"
}
Write-Output "Done: $dist"
if ($Installer) { Write-Output "Done: $(& "$PSScriptRoot\tools\installer.ps1")" }
