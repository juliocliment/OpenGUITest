<#
Compiles the runner and the editor (64 bits) and what is of 32 bits, the agent and what loads the libraries of the scripts, without internet, and leaves them in dist\, with an example of their .ini files in dist\conf\ and the languages in dist\lang\.
  .\build.ps1 [-App <folder>]    with the runner.ini of that folder, for an application
#>
param([string]$App)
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
$built = 'runner.exe', 'library32.exe', 'net.dll', 'agent.dll', 'agent.jar', 'OpenGUITestStudio.exe' | ForEach-Object { "$PSScriptRoot\target\release\$_" } | Where-Object { $_ -notlike '*.jar' -or (Test-Path $_) }
foreach ($f in $built + "$PSScriptRoot\LICENSE.txt", "$PSScriptRoot\CHANGELOG.md") {
    $target = Join-Path $dist (Split-Path $f -Leaf)
    if ((Test-Path $target) -and (Get-FileHash $f).Hash -eq (Get-FileHash $target).Hash) { continue }
    # What is open cannot be replaced, but it can be moved: it goes on until it is closed.
    try { Copy-Item $f $target } catch {
        Move-Item $target "$target.$(Get-Date -Format HHmmss).old"
        Copy-Item $f $target
    }
}
# The licenses of the libraries that go inside, that have to go with them.
& "$PSScriptRoot\tools\notices.ps1" $dist
# As the properties of the programs say it.
$of = (Get-Item "$dist\OpenGUITestStudio.exe").VersionInfo
Set-Content "$dist\version.txt" "$($of.ProductName) $($of.ProductVersion)"
# Of the settings, only the examples: those that are used are made with the first change, and a new version over the old one leaves them.
New-Item -ItemType Directory -Force "$dist\conf" | Out-Null
foreach ($f in "$PSScriptRoot\runner\runner.ini", "$PSScriptRoot\studio\OpenGUITestStudio.ini") {
    Copy-Item $f (Join-Path "$dist\conf" "$((Get-Item $f).BaseName).example.ini")
}
if ($App -and -not (Test-Path "$dist\conf\runner.ini")) { Copy-Item (Join-Path $App runner.ini) "$dist\conf" }
# The languages of the editor. Those of others stay.
New-Item -ItemType Directory -Force "$dist\lang" | Out-Null
Copy-Item "$PSScriptRoot\lang\*.tsv" "$dist\lang"
# The first time that Windows sees a program, its antivirus looks at it before letting it begin, and that takes some seconds: now, and not when it is opened.
foreach ($f in 'OpenGUITestStudio.exe', 'runner.exe') {
    $t = [Diagnostics.Stopwatch]::StartNew()
    Start-Process "$dist\$f" '--version' -Wait -WindowStyle Hidden
    Write-Output "$f begins in $($t.ElapsedMilliseconds) ms"
}
Write-Output "Done: $dist"
