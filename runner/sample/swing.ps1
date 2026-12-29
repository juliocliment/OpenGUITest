# Compiles SwingSample.java and leaves how to open it next to the runner, as fx.ps1 does with that of JavaFX.
param([Parameter(Mandatory)][string]$Java, [string]$Out = (Join-Path $PSScriptRoot '..\..\target\testing'))
$classes = Join-Path $Out 'openguitest-swing'
if (Test-Path $classes) { Remove-Item -Recurse -Force $classes }
$null = New-Item -ItemType Directory $classes
$classes = (Resolve-Path $classes).Path
& "$Java\bin\javac.exe" -encoding UTF-8 -d $classes "$PSScriptRoot\SwingSample.java"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
Set-Content (Join-Path $Out 'openguitest-swing.args') ('-cp', $classes, 'SwingSample', 'awt')
Set-Content (Join-Path $Out 'openguitest-swing.java') "$Java\bin\javaw.exe" -NoNewline
