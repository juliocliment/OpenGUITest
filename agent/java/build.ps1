# Compiles the agent for JavaFX, Swing, AWT and SWT, and what reaches the classes of JavaClasses, in agent\target\agent.jar. It needs any JDK from the 8 on: that of JAVA_HOME or the one of the PATH. Without one, only
# the programs with Java cannot be tested.
$ErrorActionPreference = 'Stop'
$tool = { param($name) if ($env:JAVA_HOME -and (Test-Path "$env:JAVA_HOME\bin\$name.exe")) { "$env:JAVA_HOME\bin\$name.exe" } else { (Get-Command $name -ErrorAction SilentlyContinue).Source } }
$javac, $jar = (& $tool javac), (& $tool jar)
$out = "$PSScriptRoot\..\target\agent.jar"
if (-not $javac -or -not $jar) {
    Write-Warning 'without javac: the agent for JavaFX is not compiled'
    return
}
$sources = "$PSScriptRoot\Agent.java", "$PSScriptRoot\Swing.java", "$PSScriptRoot\Swt.java", "$PSScriptRoot\Classes.java", "$PSScriptRoot\manifest.txt"
if ((Test-Path $out) -and -not ($sources | Where-Object { (Get-Item $_).LastWriteTime -gt (Get-Item $out).LastWriteTime })) { return }
$classes = "$PSScriptRoot\..\target\java"
if (Test-Path $classes) { Remove-Item -Recurse -Force $classes }
New-Item -ItemType Directory -Force $classes | Out-Null
# For Java 8, that is the oldest with JavaFX as it is now. The new compilers warn about it.
$old = if ((& $javac -version 2>&1) -match '1\.8') { '-source', '8', '-target', '8' } else { '--release', '8' }
& $javac @old -Xlint:-options -encoding UTF-8 -d $classes "$PSScriptRoot\Agent.java" "$PSScriptRoot\Swing.java" "$PSScriptRoot\Swt.java" "$PSScriptRoot\Classes.java"
if ($LASTEXITCODE -ne 0) { throw 'the agent for JavaFX does not compile' }
& $jar cfm $out "$PSScriptRoot\manifest.txt" -C $classes .
if ($LASTEXITCODE -ne 0) { throw 'the .jar of the agent could not be made' }
