# Builds Voffice for Windows into dist\Voffice-ARCH: the library in Rust, then the WinUI 3 program around it.
param([ValidateSet('x64', 'arm64')][string]$Arch = 'x64', [string]$Profile = 'release')
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Set-Location $root
$target = @{ x64 = 'x86_64-pc-windows-msvc'; arm64 = 'aarch64-pc-windows-msvc' }[$Arch]
rustup target add $target
if ($LASTEXITCODE) { throw 'rustup' }
cargo build --locked --profile $Profile --target $target -p voffice-bridge -p voffice-app
if ($LASTEXITCODE) { throw 'cargo' }
$out = Join-Path $root "dist\Voffice-$Arch"
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
$lib = Join-Path $root "target\$target\$Profile"
dotnet publish app\Voffice.csproj -c Release -r "win-$Arch" "-p:Platform=$Arch" "-p:VofficeNative=$lib\voffice.dll" -o $out
if ($LASTEXITCODE) { throw 'dotnet' }
Copy-Item "$lib\voffice-cli.exe" $out
Copy-Item LICENSE $out
$size = [math]::Round((Get-ChildItem -Recurse $out | Measure-Object Length -Sum).Sum / 1MB)
Write-Output "$out has $size MB"
