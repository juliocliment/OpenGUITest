<#
Compiles the runner and the editor (64 bits) and the agent (32 bits) without internet, and leaves them in dist\, with their .ini files in dist\conf\ and the languages in dist\lang\.
  .\build.ps1 [-App <folder of apps>]    with the settings of the runner of apps\<folder>
#>
param([string]$App)
$ErrorActionPreference = 'Stop'
$dist = "$PSScriptRoot\dist"
$env:OPENGUITEST_BUILD = & "$PSScriptRoot\tools\version.ps1"
New-Item -ItemType Directory -Force $dist | Out-Null
# The agent goes first: the build of the runner puts it next to the program.
foreach ($part in "$PSScriptRoot\agent", $PSScriptRoot) {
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
$built = 'runner.exe', 'agent.dll', 'OpenGUITestStudio.exe' | ForEach-Object { "$PSScriptRoot\target\release\$_" }
foreach ($f in $built + "$PSScriptRoot\LICENSE.txt") {
    $target = Join-Path $dist (Split-Path $f -Leaf)
    if ((Test-Path $target) -and (Get-FileHash $f).Hash -eq (Get-FileHash $target).Hash) { continue }
    # What is open cannot be replaced, but it can be moved: it goes on until it is closed.
    try { Copy-Item $f $target } catch {
        Move-Item $target "$target.$(Get-Date -Format HHmmss).old"
        Copy-Item $f $target
    }
}
# As the properties of the programs say it.
$of = (Get-Item "$dist\OpenGUITestStudio.exe").VersionInfo
Set-Content "$dist\version.txt" "$($of.ProductName) $($of.ProductVersion)"
# The settings that are already there stay.
New-Item -ItemType Directory -Force "$dist\conf" | Out-Null
$runner = if ($App) { "$PSScriptRoot\apps\$App\runner.ini" } else { "$PSScriptRoot\runner\runner.ini" }
foreach ($f in $runner, "$PSScriptRoot\studio\OpenGUITestStudio.ini") {
    $target = Join-Path "$dist\conf" (Split-Path $f -Leaf)
    if (-not (Test-Path $target)) { Copy-Item $f $target }
}
# The languages of the editor. Those of others stay.
New-Item -ItemType Directory -Force "$dist\lang" | Out-Null
Copy-Item "$PSScriptRoot\lang\*.tsv" "$dist\lang"
Write-Output "Done: $dist"
