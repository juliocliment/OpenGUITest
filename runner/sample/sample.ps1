# Compiles Sample.cs with the compiler that Windows brings: of 64 bits, of 32 and as the modern .NET takes it, that is the same one with another ending. Without parameters, next to the runner.
param([string]$Out = (Join-Path $PSScriptRoot '..\..\target\release\openguitest-sample.exe'))
$net = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319"
$small = $Out -replace '\.exe$', '32.exe'
foreach ($to in @($Out, 'anycpu'), @($small, 'x86')) {
    & "$net\csc.exe" /nologo /codepage:65001 /target:winexe "/platform:$($to[1])" "/out:$($to[0])" "/lib:$net\WPF" /r:PresentationFramework.dll /r:PresentationCore.dll /r:WindowsBase.dll /r:System.Xaml.dll /r:System.Windows.Forms.dll /r:System.Drawing.dll /r:UIAutomationTypes.dll "$PSScriptRoot\Sample.cs"
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
$modern = $Out -replace '\.exe$', '.dll'
Copy-Item $Out $modern
Set-Content ($Out -replace '\.exe$', '.runtimeconfig.json') '{ "runtimeOptions": { "tfm": "net8.0", "rollForward": "Major", "framework": { "name": "Microsoft.WindowsDesktop.App", "version": "8.0.0" } } }'
exit 0
