# Compiles the application of the example with the compiler that Windows brings. Without parameters, next to its code, where the suite looks for it.
param([string]$Out = (Join-Path $PSScriptRoot 'CoffeeShop.exe'))
& "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /codepage:65001 /optimize /target:winexe "/out:$Out" /r:System.Windows.Forms.dll /r:System.Drawing.dll "$PSScriptRoot\CoffeeShop.cs"
exit $LASTEXITCODE
