# Makes what a person downloads, from the folder that tools/build.ps1 made:
#   dist\Voffice-VERSION-ARCH-Setup.exe     installs for one person, with no administrator
#   dist\Voffice-VERSION-ARCH-Portable.zip  runs from any folder and keeps its settings beside itself
param([ValidateSet('x64', 'arm64')][string]$Arch = 'x64', [string]$Profile = 'release')
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Set-Location $root
$target = @{ x64 = 'x86_64-pc-windows-msvc'; arm64 = 'aarch64-pc-windows-msvc' }[$Arch]
$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$from = Join-Path $root "dist\Voffice-$Arch"
if (-not (Test-Path "$from\Voffice.exe")) { throw "build it first: tools\build.ps1 -Arch $Arch" }

# The packer runs here, and the setup program is for the other computer.
cargo build --locked --profile $Profile -p voffice-setup
if ($LASTEXITCODE) { throw 'cargo' }
cargo build --locked --profile $Profile --target $target -p voffice-setup
if ($LASTEXITCODE) { throw 'cargo' }
$setup = Join-Path $root "dist\Voffice-$version-$Arch-Setup.exe"
$p = Start-Process "target\$Profile\voffice-setup.exe" -ArgumentList '--pack', "target\$target\$Profile\voffice-setup.exe", "`"$from`"", "`"$setup`"" -Wait -PassThru -NoNewWindow
if ($p.ExitCode) { throw 'the files did not go into the setup program' }

# The file data\portable tells Voffice to keep its settings in that folder.
$stick = Join-Path $root "dist\Voffice-$version-$Arch-Portable"
if (Test-Path $stick) { Remove-Item -Recurse -Force $stick }
[void](New-Item -ItemType Directory $stick)
Copy-Item -Recurse $from (Join-Path $stick 'Voffice')
[void](New-Item -ItemType Directory "$stick\Voffice\data")
Set-Content "$stick\Voffice\data\portable" 'Voffice keeps its settings, the recent files and unsaved work in this folder. Without this file it uses the folder of your account.'
if (Test-Path "$stick.zip") { Remove-Item "$stick.zip" }
Add-Type -AssemblyName System.IO.Compression.FileSystem
[System.IO.Compression.ZipFile]::CreateFromDirectory($stick, "$stick.zip", [System.IO.Compression.CompressionLevel]::Optimal, $false)
Remove-Item -Recurse -Force $stick
Get-ChildItem dist -File | ForEach-Object { '{0}  {1:0.0} MB  sha256 {2}' -f $_.Name, ($_.Length / 1MB), (Get-FileHash $_.FullName).Hash.ToLower() }
