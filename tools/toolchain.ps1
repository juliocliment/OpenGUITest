<#
.SYNOPSIS
  Installs the version of Rust of rust-toolchain.toml, once in each computer. Rustup only finds one with that name when it is already there.
#>
$ErrorActionPreference = 'Stop'
$name = [regex]::Match((Get-Content "$PSScriptRoot\..\rust-toolchain.toml" -Raw), '(?m)^channel = "([^"]+)"').Groups[1].Value
rustup toolchain install $name --profile minimal --target i686-pc-windows-msvc --no-self-update
if ($LASTEXITCODE) { throw "Rust $name has not been installed" }
