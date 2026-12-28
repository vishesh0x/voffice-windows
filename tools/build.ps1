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
dotnet publish app\Voffice.csproj -c Release -r "win-$Arch" "-p:Platform=$Arch" "-p:VofficeNative=$lib\voffice_native.dll" -o $out
if ($LASTEXITCODE) { throw 'dotnet' }
Copy-Item "$lib\voffice-cli.exe" $out
# The index of the resources of WinUI. A publish can leave it behind.
if (-not (Test-Path "$out\Voffice.pri")) {
    $pri = Get-ChildItem -Recurse app\bin, app\obj -Include Voffice.pri, resources.pri | Select-Object -First 1
    if (-not $pri) { throw 'no Voffice.pri' }
    Copy-Item $pri.FullName "$out\Voffice.pri"
}
Get-ChildItem $out -Filter *.pri | ForEach-Object { "$($_.Name) $($_.Length)" }
# The licences of Voffice and of everything in it.
Copy-Item LICENSE "$out\LICENSE.txt"
$l = New-Item -ItemType Directory "$out\licenses"
Copy-Item docs\licenses\*.txt $l
$py = (Get-Command python, python3 -ErrorAction SilentlyContinue | Select-Object -First 1).Source
$env:PYTHONUTF8 = '1'
& $py tools\licenses.py | Set-Content -Encoding utf8 "$l\rust-libraries.txt"
if ($LASTEXITCODE) { throw 'licenses.py' }
$packs = if ($env:NUGET_PACKAGES) { $env:NUGET_PACKAGES } else { Join-Path $HOME '.nuget\packages' }
foreach ($p in Get-ChildItem $packs -Directory -Filter 'microsoft.*') {
    # The build tools and the parts of the desktop that is not used stay out.
    if ($p.Name -notmatch '^microsoft\.(windowsappsdk\.|web\.webview2$|netcore\.app\.runtime\.win-)') { continue }
    $v = Get-ChildItem $p.FullName -Directory | Sort-Object LastWriteTime | Select-Object -Last 1
    foreach ($f in Get-ChildItem $v.FullName -File | Where-Object { $_.Name -match '^(license|notice|third)' }) { Copy-Item $f.FullName "$l\$($p.Name)-$($f.Name)" }
}
Get-ChildItem $out -Recurse -Filter *.pdb | Remove-Item
$size = [math]::Round((Get-ChildItem -Recurse $out | Measure-Object Length -Sum).Sum / 1MB)
Get-ChildItem -Recurse -File $out | Sort-Object Length -Descending | Select-Object -First 14 | ForEach-Object { '{0,6:0.0} MB  {1}' -f ($_.Length / 1MB), $_.FullName.Substring($out.Length + 1) }
Write-Output "$out has $size MB"
