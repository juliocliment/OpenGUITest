<#
.SYNOPSIS
  Makes the installer from what build.ps1 has left in dist, and says where it is.
.DESCRIPTION
  It needs Inno Setup 6 (winget install JRSoftware.InnoSetup). What it does is in installer.iss.
#>
param([string]$Out = "$(Split-Path $PSScriptRoot)\target\installer")
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$compiler = @(
    (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source
    foreach ($folder in ${env:ProgramFiles(x86)}, $env:ProgramFiles, "$env:LOCALAPPDATA\Programs") { "$folder\Inno Setup 6\ISCC.exe" }
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $compiler) { throw 'Inno Setup 6 is missing: winget install JRSoftware.InnoSetup' }
$version = (Get-Content "$root\dist\docs\version.txt").Split(' ')[-1]
# Windows only takes numbers in the properties of a file.
$number = $version.Split('-')[0]
$Out = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Out)
& $compiler /Qp "/DVersion=$version" "/DNumber=$number" "/DOut=$Out" "$PSScriptRoot\installer.iss" | Out-Host
if ($LASTEXITCODE) { throw 'The installer was not made' }
Join-Path $Out "OpenGUITest-$version-windows-x64-setup.exe"
