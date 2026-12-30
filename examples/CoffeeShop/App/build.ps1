# Compiles the applications of the example, next to this file, where the suite looks for them: the till, with the compiler that Windows brings, and the roastery, with
# any JDK from the 8 on, that of JAVA_HOME or the one of the PATH. Without one, only the tests of the roastery cannot be run.
param([string]$Out = $PSScriptRoot)
$ErrorActionPreference = 'Stop'
$common = @()
# The build of OpenGUITest says which version it is.
if ($env:OPENGUITEST_BUILD) {
    $version = [IO.Path]::GetTempFileName()
    $number = $env:OPENGUITEST_BUILD.Split('-')[0]
    Set-Content $version "[assembly: System.Reflection.AssemblyFileVersion(`"$number.0`")]", "[assembly: System.Reflection.AssemblyInformationalVersion(`"$env:OPENGUITEST_BUILD`")]"
    $common += $version
}
try {
    foreach ($app in @('CoffeeShop', "$PSScriptRoot\CoffeeShop.cs"), @('Roastery', "$PSScriptRoot\Roastery\Launcher.cs")) {
        & "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /codepage:65001 /optimize /platform:x64 /target:winexe "/win32icon:$PSScriptRoot\$($app[0]).ico" "/out:$Out\$($app[0]).exe" /r:System.Windows.Forms.dll /r:System.Drawing.dll $app[1] $common
        if ($LASTEXITCODE) { throw "$($app[0]) does not compile" }
    }
} finally { if ($version) { Remove-Item $version } }

$tool = { param($name) if ($env:JAVA_HOME -and (Test-Path "$env:JAVA_HOME\bin\$name.exe")) { "$env:JAVA_HOME\bin\$name.exe" } else { (Get-Command $name -ErrorAction SilentlyContinue).Source } }
$javac, $jar = (& $tool javac), (& $tool jar)
if (-not $javac -or -not $jar) {
    Write-Warning 'without javac: Roastery.jar is not made'
    exit 0
}
$classes = Join-Path ([IO.Path]::GetTempPath()) "roastery-$PID"
New-Item -ItemType Directory $classes | Out-Null
try {
    # What the compilers warn about, such as Java 8 being old, is not an error.
    $ErrorActionPreference = 'Continue'
    $old = if ((& $javac -version 2>&1) -match '1\.8') { '-source', '8', '-target', '8' } else { '--release', '8' }
    & $javac @old -Xlint:-options -encoding UTF-8 -d $classes "$PSScriptRoot\Roastery\Roastery.java"
    if ($LASTEXITCODE) { throw 'Roastery does not compile' }
    & $jar cfe "$Out\Roastery.jar" Roastery -C $classes .
    if ($LASTEXITCODE) { throw 'Roastery.jar could not be made' }
} finally { Remove-Item -Recurse $classes }
exit 0
