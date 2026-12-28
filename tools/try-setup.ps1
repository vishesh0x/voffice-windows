# Installs Voffice on this computer, looks at what is there, and removes it again. For the checks, not for a person's computer.
param([string]$Setup, [string]$Zip)
$ErrorActionPreference = 'Stop'
$script:bad = 0
function Check([string]$what, $ok) { if ($ok) { Write-Output "ok: $what" } else { Write-Output "FAIL: $what"; $script:bad++ } }
function Value([string]$key, [string]$name = '(default)') { (Get-ItemProperty -LiteralPath "HKCU:\$key" -ErrorAction SilentlyContinue).$name }
$to = Join-Path $env:LOCALAPPDATA 'Programs\Voffice'
$menu = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Voffice.lnk'
$gone = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\Voffice'

$w = [Diagnostics.Stopwatch]::StartNew()
$p = Start-Process (Resolve-Path $Setup).Path -ArgumentList '/S' -Wait -PassThru
Check ('the setup ends well, in {0:0} s' -f $w.Elapsed.TotalSeconds) ($p.ExitCode -eq 0)
Check 'the program is there' (Test-Path "$to\Voffice.exe")
Check 'the Start menu has it' (Test-Path $menu)
Check 'Windows can remove it' ((Value $gone 'DisplayName') -eq 'Voffice')
Check 'docx has Voffice in Open with' ($null -ne (Value 'Software\Classes\.docx\OpenWithProgids' 'Voffice.Document'))
Check 'the command has the program' ((Value 'Software\Classes\Voffice.Sheet\shell\open\command') -eq "`"$to\Voffice.exe`" `"%1`"")
Check 'the icon is a file' (Test-Path (Value 'Software\Classes\Voffice.Pdf\DefaultIcon'))
$v = & "$to\voffice-cli.exe" --version
Check "the console tool says $v" ($v -match '^voffice \d')

$a = Start-Process "$to\Voffice.exe" -PassThru
for ($k = 0; $k -lt 60 -and $a.MainWindowHandle -eq 0 -and -not $a.HasExited; $k++) { Start-Sleep -Milliseconds 500; $a.Refresh() }
Check 'the installed program opens a window' ($a.MainWindowHandle -ne 0)
$p = Start-Process (Resolve-Path $Setup).Path -ArgumentList '/S' -Wait -PassThru
Check 'the setup does not write over a program that runs' ($p.ExitCode -ne 0)
$a.Kill(); [void]$a.WaitForExit(5000); Start-Sleep 1
$p = Start-Process (Resolve-Path $Setup).Path -ArgumentList '/S', '/D' -Wait -PassThru
Check 'an update goes over it' ($p.ExitCode -eq 0)
$icon = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Voffice.lnk'
Check 'the desktop has an icon when it is asked for' (Test-Path $icon)

Set-Content "$to\mine.txt" 'a file of the person'
[void](Start-Process "$to\Uninstall.exe" -ArgumentList '/S' -Wait -PassThru)
for ($k = 0; $k -lt 60 -and (Value $gone 'DisplayName'); $k++) { Start-Sleep -Milliseconds 500 }
Start-Sleep 1
$left = @(Get-ChildItem -Recurse -File $to -ErrorAction SilentlyContinue | ForEach-Object { $_.Name })
Check "only the file of the person is left: $left" (($left -join ' ') -eq 'mine.txt')
Check 'the Start menu is clean' (-not (Test-Path $menu) -and -not (Test-Path $icon))
Check 'the registry is clean' (-not (Test-Path "HKCU:\$gone") -and -not (Test-Path 'HKCU:\Software\Classes\Voffice.Document') -and $null -eq (Value 'Software\Classes\.docx\OpenWithProgids' 'Voffice.Document') -and $null -eq (Value 'Software\RegisteredApplications' 'Voffice'))
Remove-Item -Recurse -Force $to

if ($Zip) {
    $t = Join-Path $env:TEMP 'voffice-portable'
    if (Test-Path $t) { Remove-Item -Recurse -Force $t }
    Expand-Archive (Resolve-Path $Zip).Path $t
    Set-Content "$t\a note.txt" 'one line'
    $a = Start-Process "$t\Voffice\Voffice.exe" -ArgumentList "`"$t\a note.txt`"" -PassThru
    for ($k = 0; $k -lt 60 -and $a.MainWindowHandle -eq 0 -and -not $a.HasExited; $k++) { Start-Sleep -Milliseconds 500; $a.Refresh() }
    Check 'the portable program opens a window' ($a.MainWindowHandle -ne 0)
    Start-Sleep 2
    $a.Kill(); [void]$a.WaitForExit(5000)
    Check 'its settings are beside it' (@(Get-ChildItem "$t\Voffice\data").Count -gt 1)
}
exit [int]($script:bad -gt 0)
