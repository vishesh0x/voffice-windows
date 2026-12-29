# Starts Voffice with a file of each type, uses it as a person does, and writes pictures of the window to the log as text.
# The pictures come back with tools/shots.py. Only the test files of voffice-core are used here, because the log is public.
#   tools/look.ps1 -App dist\Voffice-x64\Voffice.exe [-Only sheet,slides]
param([string]$App, [string[]]$Only = @())
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing, System.Windows.Forms, UIAutomationClient, UIAutomationTypes, WindowsBase
Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class Win {
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr w);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr w, int how);
    [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr w, int x, int y, int cx, int cy, bool again);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, UIntPtr e);
    [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr w, StringBuilder t, int n);
    [DllImport("user32.dll", CharSet = CharSet.Ansi)] public static extern int ChangeDisplaySettingsA(byte[] mode, uint how);
    [DllImport("user32.dll", CharSet = CharSet.Ansi)] public static extern bool EnumDisplaySettingsA(string dev, int n, byte[] mode);
    // The size of everything on the first screen, in percent. Windows has no documented call for it; Settings uses these two.
    [StructLayout(LayoutKind.Sequential)] struct Head { public int type, size; public uint low; public int high; public uint id; }
    [StructLayout(LayoutKind.Sequential)] struct Get { public Head h; public int min, now, max; }
    [StructLayout(LayoutKind.Sequential)] struct Set { public Head h; public int to; }
    [DllImport("user32.dll")] static extern int DisplayConfigGetDeviceInfo(ref Get g);
    [DllImport("user32.dll")] static extern int DisplayConfigSetDeviceInfo(ref Set s);
    [DllImport("user32.dll")] static extern int GetDisplayConfigBufferSizes(uint flags, out uint paths, out uint modes);
    [DllImport("user32.dll")] static extern int QueryDisplayConfig(uint flags, ref uint paths, byte[] p, ref uint modes, byte[] m, IntPtr none);
    public static string Percent(int want) {
        int[] steps = { 100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500 };
        uint np, nm; GetDisplayConfigBufferSizes(2, out np, out nm);
        var p = new byte[np * 72]; var m = new byte[nm * 64];
        int r = QueryDisplayConfig(2, ref np, p, ref nm, m, IntPtr.Zero);
        if (r != 0 || np == 0) return "no screens: " + r;
        var h = new Head { low = BitConverter.ToUInt32(p, 0), high = BitConverter.ToInt32(p, 4), id = BitConverter.ToUInt32(p, 8) };
        var g = new Get { h = h }; g.h.type = -3; g.h.size = Marshal.SizeOf(typeof(Get));
        r = DisplayConfigGetDeviceInfo(ref g);
        if (r != 0) return "cannot read: " + r;
        // The numbers count from the size that Windows recommends.
        var s = new Set { h = h, to = Array.IndexOf(steps, want) + g.min }; s.h.type = -4; s.h.size = Marshal.SizeOf(typeof(Set));
        if (s.to > g.max) return "the largest is " + steps[g.max - g.min];
        r = DisplayConfigSetDeviceInfo(ref s);
        return r == 0 ? "ok" : "cannot set: " + r;
    }
    public static string Title(IntPtr w) { var t = new StringBuilder(300); GetWindowText(w, t, 300); return t.ToString(); }
    // The largest screen up to a size. The fields of DEVMODEA: size at 36, width at 108, height at 112.
    public static string Screen(int w, int h) {
        byte[] best = null; int bw = 0, bh = 0; string all = "";
        for (int n = 0; ; n++) {
            var m = new byte[156]; BitConverter.GetBytes((short)156).CopyTo(m, 36);
            if (!EnumDisplaySettingsA(null, n, m)) break;
            int x = BitConverter.ToInt32(m, 108), y = BitConverter.ToInt32(m, 112);
            all += x + "x" + y + " ";
            if (x <= w && y <= h && x * y > bw * bh) { best = m; bw = x; bh = y; }
        }
        return best == null ? "no screen sizes" : bw + "x" + bh + " gives " + ChangeDisplaySettingsA(best, 0) + "; there are " + all;
    }
}
'@
[void][Win]::SetProcessDPIAware()
Write-Output ('screen: ' + [Win]::Screen(1600, 1000))
Start-Sleep 1
$app = (Resolve-Path $App).Path
$cli = Join-Path (Split-Path $app) 'voffice-cli.exe'
$env:VOFFICE_HOME = Join-Path $env:TEMP 'voffice-look'
$fixtures = (Resolve-Path "$PSScriptRoot\..\core\rust\core\tests\fixtures").Path
$work = Join-Path $env:TEMP 'voffice-files'
if (Test-Path $work) { Remove-Item -Recurse -Force $work }
[void](New-Item -ItemType Directory $work)
$script:bad = 0
$AE = [System.Windows.Automation.AutomationElement]
$All = [System.Windows.Automation.TreeScope]::Descendants

function Fail([string]$why) { Write-Output "FAIL: $why"; $script:bad++ }
function Check([string]$what, $ok) { if ($ok) { Write-Output "ok: $what" } else { Fail $what } }

# ---------------------------------------------------------------- pictures

function Shot([string]$name, [switch]$Whole) {
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    if (-not $Whole -and $script:rect) { $b = [System.Drawing.Rectangle]::Intersect($b, $script:rect) }
    $i = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    $g = [System.Drawing.Graphics]::FromImage($i)
    $g.CopyFromScreen($b.X, $b.Y, 0, 0, $i.Size)
    $m = New-Object System.IO.MemoryStream
    $jpeg = [System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq 'image/jpeg' }
    $p = New-Object System.Drawing.Imaging.EncoderParameters 1
    $p.Param[0] = New-Object System.Drawing.Imaging.EncoderParameter ([System.Drawing.Imaging.Encoder]::Quality), 70L
    $i.Save($m, $jpeg, $p)
    $t = [Convert]::ToBase64String($m.ToArray())
    $out = New-Object System.Text.StringBuilder
    [void]$out.AppendLine("SHOT $name $($b.Width)x$($b.Height)")
    for ($k = 0; $k -lt $t.Length; $k += 4000) { [void]$out.AppendLine('PIC ' + $t.Substring($k, [Math]::Min(4000, $t.Length - $k))) }
    [void]$out.Append("END $name")
    Write-Output $out.ToString()
    $g.Dispose(); $i.Dispose()
}

# ---------------------------------------------------------------- the program

function Size([int]$x, [int]$y, [int]$w, [int]$h) {
    [void][Win]::MoveWindow($script:p.MainWindowHandle, $x, $y, $w, $h, $true)
    $script:rect = New-Object System.Drawing.Rectangle $x, $y, $w, $h
    Start-Sleep -Milliseconds 700
}
function Start-Voffice([string[]]$files, [int]$w = 1180, [int]$h = 800) {
    $script:p = if ($files) { Start-Process $app -ArgumentList ($files | ForEach-Object { "`"$_`"" }) -PassThru } else { Start-Process $app -PassThru }
    $null = $script:p.Handle
    for ($k = 0; $k -lt 80; $k++) {
        Start-Sleep -Milliseconds 400
        $script:p.Refresh()
        if ($script:p.HasExited) {
            Fail ('the program ended with 0x{0:X8}' -f $script:p.ExitCode)
            Get-WinEvent -LogName Application -MaxEvents 6 -ErrorAction SilentlyContinue | Where-Object { $_.ProviderName -match 'Error|Runtime' } | ForEach-Object { $_.Message }
            throw 'no program to look at'
        }
        if ($script:p.MainWindowHandle -ne 0) { break }
    }
    if ($script:p.MainWindowHandle -eq 0) { throw 'no window came' }
    [void][Win]::SetForegroundWindow($script:p.MainWindowHandle)
    Size 10 10 $w $h
    Start-Sleep -Milliseconds 1500
}
function Stop-Voffice {
    if ($script:p -and -not $script:p.HasExited) { $script:p.Kill(); [void]$script:p.WaitForExit(5000) }
    $script:p = $null
    Start-Sleep -Milliseconds 300
}
function Faults {
    $f = Join-Path $env:VOFFICE_HOME 'state\faults.txt'
    if (Test-Path $f) { Fail 'the program wrote faults'; Get-Content $f | Select-Object -First 80; Remove-Item $f }
}

# ---------------------------------------------------------------- controls

# What the program does at this moment. For a program that is busy and should not be.
function Stack {
    $cdb = 'C:\Program Files (x86)\Windows Kits\10\Debuggers\x64\cdb.exe'
    if (-not (Test-Path $cdb)) { Write-Output 'no debugger here'; return }
    Write-Output 'STACK'
    $y = "$PWD\target\ci;$PWD\target\ci\deps;$PWD\target\x86_64-pc-windows-msvc\ci;$PWD\target\x86_64-pc-windows-msvc\ci\deps"
    Get-ChildItem target -Recurse -Filter voffice_native.pdb | ForEach-Object { Write-Output $_.FullName; $y += ";$($_.DirectoryName)" }
    & $cdb -pv -p $script:p.Id -lines -y $y -c '.symopt+0x10;.reload /f voffice_native.dll;~0kn 45;qd' 2>&1 | Select-String '^[0-9a-f]{2} |rror' | Select-Object -First 80 | ForEach-Object { "$_" }
}

function Trace {
    $f = Join-Path $env:VOFFICE_HOME 'state\trace.txt'
    if (Test-Path $f) { Write-Output 'TRACE'; Get-Content $f | Select-Object -Last 70; Remove-Item $f }
}

function Root { $AE::FromHandle($script:p.MainWindowHandle) }
# All windows of the program: menus and lists are windows of their own.
function Roots { $AE::RootElement.FindAll([System.Windows.Automation.TreeScope]::Children, (New-Object System.Windows.Automation.PropertyCondition ($AE::ProcessIdProperty), $script:p.Id)) }
function Find([string]$name, [string]$type = '') {
    $c = New-Object System.Windows.Automation.PropertyCondition ($AE::NameProperty), $name
    foreach ($r in Roots) {
        foreach ($e in $r.FindAll($All, $c)) {
            if ($e.Current.IsOffscreen) { continue }
            if ($type -and $e.Current.ControlType.ProgrammaticName -ne "ControlType.$type") { continue }
            return $e
        }
    }
}
function Press([string]$name, [string]$type = '') {
    $e = $null
    for ($k = 0; $k -lt 10 -and -not $e; $k++) { $e = Find $name $type; if (-not $e) { Start-Sleep -Milliseconds 200 } }
    if (-not $e) { Fail "no control has the name '$name' $type"; return }
    $r = $e.Current.BoundingRectangle
    Click ($r.X + $r.Width / 2) ($r.Y + $r.Height / 2)
}
function Mouse([uint32]$f, [int]$d = 0) { [Win]::mouse_event($f, 0, 0, $d, [UIntPtr]::Zero) }
# A real movement of the mouse, as the hand makes it. The place counts in 65536 parts of the screen.
function To([double]$x, [double]$y) {
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    [Win]::mouse_event(0x8001, [int](($x + 0.5) * 65536 / $b.Width), [int](($y + 0.5) * 65536 / $b.Height), 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 60
}
function Click([double]$x, [double]$y, [switch]$Right, [int]$Times = 1) {
    To $x $y
    for ($k = 0; $k -lt $Times; $k++) {
        if ($Right) { Mouse 8; Mouse 16 } else { Mouse 2; Mouse 4 }
        Start-Sleep -Milliseconds 80
    }
    Start-Sleep -Milliseconds 500
}
function Drag([double]$x, [double]$y, [double]$x2, [double]$y2) {
    To $x $y; Mouse 2; Start-Sleep -Milliseconds 80
    for ($k = 1; $k -le 12; $k++) { To ($x + ($x2 - $x) * $k / 12) ($y + ($y2 - $y) * $k / 12) }
    Mouse 4; Start-Sleep -Milliseconds 500
}
function Wheel([int]$d) { Mouse 0x800 $d; Start-Sleep -Milliseconds 700 }
# Ctrl, Shift and Alt are ^ + %, as in SendKeys.
function Keys([string]$k, [int]$wait = 500) { [System.Windows.Forms.SendKeys]::SendWait($k); Start-Sleep -Milliseconds $wait }
# The page, the cells or the slide.
function View {
    $c = New-Object System.Windows.Automation.PropertyCondition ($AE::ClassNameProperty), 'VofficeView'
    $best = $null; $size = 0
    foreach ($e in (Root).FindAll($All, $c)) {
        $r = $e.Current.BoundingRectangle
        if (-not $r.IsEmpty -and $r.Width * $r.Height -gt $size) { $best = $e; $size = $r.Width * $r.Height }
    }
    $best
}
function Reads { $v = View; if ($v) { $t = $null; if ($v.TryGetCurrentPattern([System.Windows.Automation.TextPattern]::Pattern, [ref]$t)) { $t.DocumentRange.GetText(200000) } } }
function Tree([int]$most = 120) {
    # The names that a screen reader finds in the window.
    $l = (Root).FindAll($All, [System.Windows.Automation.Condition]::TrueCondition)
    Write-Output "TREE $($l.Count)"
    foreach ($e in ($l | Select-Object -First $most)) {
        $r = $e.Current.BoundingRectangle
        $where = if ($r.IsEmpty) { '-' } else { '{0:0},{1:0} {2:0}x{3:0}' -f $r.X, $r.Y, $r.Width, $r.Height }
        Write-Output ('  {0}: {1} [{2}]' -f $e.Current.ControlType.ProgrammaticName.Replace('ControlType.', ''), $e.Current.Name, $where)
    }
}
# Buttons and fields that have no name say nothing to a screen reader.
function Nameless {
    foreach ($e in (Root).FindAll($All, [System.Windows.Automation.Condition]::TrueCondition)) {
        $t = $e.Current.ControlType.ProgrammaticName.Replace('ControlType.', '')
        if ($e.Current.IsKeyboardFocusable -and -not $e.Current.IsOffscreen -and -not $e.Current.Name) { Fail "a $t has no name: $($e.Current.ClassName) $($e.Current.BoundingRectangle)" }
    }
}
# A copy of a test file that the program can write to.
function Copy-File([string]$from, [string]$name) { $to = Join-Path $work $name; Copy-Item (Join-Path $fixtures $from) $to; $to }
# The text of a file, read by the console tool.
function Text-Of([string]$file, [string]$as = 'txt') {
    $out = Join-Path $work ('out-' + [Guid]::NewGuid().ToString('N'))
    [void](New-Item -ItemType Directory $out)
    # PowerShell 5 makes an error of every line on the error output.
    $was = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
    & $cli --convert-to $as --out-dir $out $file 2>&1 | ForEach-Object { "$_" } | Out-Null
    $ErrorActionPreference = $was
    $f = Get-ChildItem $out | Select-Object -First 1
    if ($f) { [System.IO.File]::ReadAllText($f.FullName) } else { '' }
}
# Looks for words in the parts of a docx, xlsx or pptx file.
function Zip-Has([string]$file, [string]$words) {
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $z = [System.IO.Compression.ZipFile]::OpenRead($file)
    try {
        foreach ($e in $z.Entries) {
            if ($e.FullName -notmatch '\.xml$') { continue }
            $r = New-Object System.IO.StreamReader $e.Open()
            $t = $r.ReadToEnd() -replace '<[^>]+>', ''
            $r.Dispose()
            if ($t.Contains($words)) { return $true }
        }
    } finally { $z.Dispose() }
    $false
}
function Focused([string]$when) {
    $e = $AE::FocusedElement
    if ($e) { Write-Output "focus $when`: $($e.Current.ControlType.ProgrammaticName) $($e.Current.ClassName) '$($e.Current.Name)' $($e.Current.BoundingRectangle)" } else { Write-Output "focus $when`: none" }
}
function Part([string]$name, [scriptblock]$do) {
    if ($Only.Count -and $Only -notcontains $name) { return }
    Write-Output "PART $name"
    $w = [Diagnostics.Stopwatch]::StartNew()
    try { & $do } catch { Fail "$name stopped: $_ $($_.InvocationInfo.PositionMessage)"; try { Shot "$name-stopped" -Whole } catch { } }
    Faults
    Stop-Voffice
    Write-Output ('PART {0} took {1:0} s' -f $name, $w.Elapsed.TotalSeconds)
}

. "$PSScriptRoot\look-steps.ps1"
Write-Output "faults: $script:bad"
exit [int]($script:bad -gt 0)
