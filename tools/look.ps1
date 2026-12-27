# Starts Voffice with a file of each type, uses it a little, and writes pictures of the screen to the log as text.
# The pictures come back with tools/shots.py. Only the test files of voffice-core are used here, because the log is public.
param([string]$App, [string]$Only = '')
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing, System.Windows.Forms, UIAutomationClient, UIAutomationTypes
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Win {
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr w);
    [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr w, int x, int y, int cx, int cy, bool again);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, UIntPtr e);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
}
'@
[void][Win]::SetProcessDPIAware()
try { Set-DisplayResolution -Width 1600 -Height 1000 -Force | Out-Null } catch { Write-Output "resolution: $_" }
$app = (Resolve-Path $App).Path
$env:VOFFICE_HOME = Join-Path $env:TEMP "voffice-look"
$script:bad = 0

function Shot([string]$name) {
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $i = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    $g = [System.Drawing.Graphics]::FromImage($i)
    $g.CopyFromScreen(0, 0, 0, 0, $i.Size)
    $m = New-Object System.IO.MemoryStream
    $jpeg = [System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq 'image/jpeg' }
    $p = New-Object System.Drawing.Imaging.EncoderParameters 1
    $p.Param[0] = New-Object System.Drawing.Imaging.EncoderParameter ([System.Drawing.Imaging.Encoder]::Quality), 62L
    $i.Save($m, $jpeg, $p)
    $t = [Convert]::ToBase64String($m.ToArray())
    # One colour everywhere means that nothing was drawn.
    $seen = @{}
    for ($x = 40; $x -lt $b.Width; $x += 97) { for ($y = 40; $y -lt $b.Height; $y += 61) { $seen[$i.GetPixel($x, $y).ToArgb()] = 1 } }
    Write-Output "SHOT $name colours=$($seen.Count) bytes=$($m.Length)"
    for ($k = 0; $k -lt $t.Length; $k += 4000) { Write-Output ("PIC " + $t.Substring($k, [Math]::Min(4000, $t.Length - $k))) }
    Write-Output "END $name"
    $g.Dispose(); $i.Dispose()
}
function Start-Voffice([string[]]$files) {
    $script:p = if ($files) { Start-Process $app -ArgumentList ($files | ForEach-Object { "`"$_`"" }) -PassThru } else { Start-Process $app -PassThru }
    for ($k = 0; $k -lt 80; $k++) {
        Start-Sleep -Milliseconds 500
        $script:p.Refresh()
        if ($script:p.HasExited) {
            Write-Output ("FAIL: the program ended with 0x{0:X8}" -f $script:p.ExitCode)
            $script:bad++
            Get-WinEvent -LogName Application -MaxEvents 6 -ErrorAction SilentlyContinue | Where-Object { $_.ProviderName -match 'Error|Runtime' } | ForEach-Object { $_.Message }
            Faults
            throw 'no program to look at'
        }
        if ($script:p.MainWindowHandle -ne 0) { break }
    }
    if ($script:p.MainWindowHandle -eq 0) { Write-Output 'FAIL: no window came'; $script:bad++; return }
    [void][Win]::MoveWindow($script:p.MainWindowHandle, 40, 20, 1400, 900, $true)
    [void][Win]::SetForegroundWindow($script:p.MainWindowHandle)
    Start-Sleep -Milliseconds 2500
}
function Stop-Voffice {
    if ($script:p -and -not $script:p.HasExited) { $script:p.Kill(); [void]$script:p.WaitForExit(5000) }
    Start-Sleep -Milliseconds 400
}
function Faults {
    $f = Join-Path $env:VOFFICE_HOME 'state\faults.txt'
    if (Test-Path $f) { Write-Output 'FAULTS'; Get-Content $f | Select-Object -First 80; Remove-Item $f; $script:bad++ }
}
function Root { [System.Windows.Automation.AutomationElement]::FromHandle($script:p.MainWindowHandle) }
function Click-Name([string]$name) {
    $c = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty), $name
    $e = (Root).FindFirst([System.Windows.Automation.TreeScope]::Descendants, $c)
    if (-not $e) { Write-Output "FAIL: no control has the name $name"; $script:bad++; return }
    $r = $e.Current.BoundingRectangle
    Click ($r.X + $r.Width / 2) ($r.Y + $r.Height / 2)
}
function Click([double]$x, [double]$y) {
    [void][Win]::SetCursorPos([int]$x, [int]$y)
    Start-Sleep -Milliseconds 60
    [Win]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)
    [Win]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 700
}
function Keys([string]$k) { [System.Windows.Forms.SendKeys]::SendWait($k); Start-Sleep -Milliseconds 600 }
function Tree {
    # The names that a screen reader finds in the window.
    $l = (Root).FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
    Write-Output "TREE $($l.Count)"
    foreach ($e in ($l | Select-Object -First 90)) { Write-Output ("  {0}: {1}" -f $e.Current.ControlType.ProgrammaticName.Replace('ControlType.', ''), $e.Current.Name) }
}

$fixtures = Resolve-Path "$PSScriptRoot\..\core\rust\core\tests\fixtures\complex"
. "$PSScriptRoot\look-steps.ps1"
Write-Output "faults: $script:bad"
if ($script:bad) { exit 1 }
