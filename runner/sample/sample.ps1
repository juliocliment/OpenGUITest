# Compiles Sample.cs with the compiler that Windows brings. Without parameters, next to the runner.
param([string]$Out = (Join-Path $PSScriptRoot '..\..\target\release\openguitest-sample.exe'))
$net = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319"
& "$net\csc.exe" /nologo /codepage:65001 /target:winexe "/out:$Out" "/lib:$net\WPF" /r:PresentationFramework.dll /r:PresentationCore.dll /r:WindowsBase.dll /r:System.Xaml.dll /r:System.Windows.Forms.dll /r:System.Drawing.dll /r:UIAutomationTypes.dll "$PSScriptRoot\Sample.cs"
exit $LASTEXITCODE
