# Compiles SwtSample.java and leaves how to open it next to the runner, as swing.ps1 does with that of Swing. SWT does not come with Java: its .jar is that of Windows of 64 bits, as
# org.eclipse.swt.win32.win32.x86_64, from https://repo1.maven.org/maven2/org/eclipse/platform.
param([Parameter(Mandatory)][string]$Java, [Parameter(Mandatory)][string]$Swt, [string]$Out = (Join-Path $PSScriptRoot '..\..\target\testing'))
$classes = Join-Path $Out 'openguitest-swt'
if (Test-Path $classes) { Remove-Item -Recurse -Force $classes }
$null = New-Item -ItemType Directory $classes
$classes = (Resolve-Path $classes).Path
Copy-Item $Swt (Join-Path $classes 'swt.jar')
& "$Java\bin\javac.exe" -encoding UTF-8 -cp "$classes\swt.jar" -d $classes "$PSScriptRoot\SwtSample.java"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
Set-Content (Join-Path $Out 'openguitest-swt.args') ('-cp', "$classes;$classes\swt.jar", 'SwtSample')
Set-Content (Join-Path $Out 'openguitest-swt.java') "$Java\bin\javaw.exe" -NoNewline
