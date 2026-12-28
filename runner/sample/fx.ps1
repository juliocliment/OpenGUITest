# Compiles FxSample.java and leaves how to open it next to the runner: in openguitest-fx.java, the program, and in openguitest-fx.args, one argument in each line.
# JavaFX does not come with most Javas: it is the folder with its .jar files. Those that have it inside do not need it.
param([Parameter(Mandatory)][string]$Java, [string]$JavaFX, [string]$Out = (Join-Path $PSScriptRoot '..\..\target\testing'))
$classes = Join-Path $Out 'openguitest-fx'
if (Test-Path $classes) { Remove-Item -Recurse -Force $classes }
$null = New-Item -ItemType Directory $classes
$classes = (Resolve-Path $classes).Path
# Java 8 knows nothing of modules.
$old = Test-Path "$Java\jre\lib\rt.jar"
$modules = if ($old) { @() } else { @(if ($JavaFX) { '--module-path', $JavaFX }) + '--add-modules', 'javafx.controls' }
& "$Java\bin\javac.exe" @modules -encoding UTF-8 -d $classes "$PSScriptRoot\FxSample.java"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
Set-Content (Join-Path $Out 'openguitest-fx.args') ($modules + '-cp', $classes, 'FxSample')
Set-Content (Join-Path $Out 'openguitest-fx.java') "$Java\bin\javaw.exe" -NoNewline
