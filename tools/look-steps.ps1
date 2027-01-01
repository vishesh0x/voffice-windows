# The steps of tools/look.ps1. Each part starts the program again.

Part 'home' {
    Start-Voffice
    Shot 'home'
    Tree 60
    Nameless
    Press 'Main menu'
    Shot 'home-menu'
    Keys '{ESC}'
    Press 'New' 'ListItem'
    Shot 'home-new'
    Press 'Recent' 'ListItem'
    Keys '^,' 900
    Shot 'settings'
    Keys '{ESC}'
}

Part 'word' {
    $env:VOFFICE_TRACE = '1'
    $f = Copy-File 'complex\complex.docx' 'complex.docx'
    Start-Voffice @($f)
    Shot 'word'
    Tree
    Nameless
    $v = (View).Current.BoundingRectangle
    Click ($v.X + $v.Width / 2) ($v.Y + $v.Height * 0.45)
    Focused 'in the document'
    Keys '{HOME}T' 1500
    Stack
    Keys 'yped-on-Windows {+}1 '
    Check 'a screen reader gets the new text' ((Reads) -match 'Typed-on-Windows \+1')
    Trace
    $env:VOFFICE_TRACE = $null
    Shot 'word-typed'
    Keys '+{HOME}^b'
    Shot 'word-bold'
    Keys '^z^z' 700
    Keys '^y' 700
    Press 'Insert' 'Button'
    Shot 'word-insert'
    Keys '{ESC}'
    Click ($v.X + $v.Width / 2) ($v.Y + $v.Height * 0.45) -Right
    Shot 'word-context'
    Keys '{ESC}'
    Keys '^f' 800
    Keys 'heading' 900
    Shot 'word-find'
    Keys '{ESC}'
    $before = (Get-Item $f).LastWriteTimeUtc
    Keys '^s' 2500
    Check 'the document was written' ((Get-Item $f).LastWriteTimeUtc -ne $before)
    Shot 'word-saved'
    Check 'the typed words are in the file' ((Text-Of $f) -match 'Typed-on-Windows')
    # Work that is not saved: the program asks first.
    Click ($v.X + $v.Width / 2) ($v.Y + $v.Height * 0.45)
    Keys 'more'
    Keys '^w' 1200
    Shot 'word-close'
    Keys '{ESC}' 800
    Check 'the window is still open' (-not $script:p.HasExited)
}

Part 'sheet' {
    $env:VOFFICE_TRACE = '1'
    $f = Copy-File 'complex\complex.xlsx' 'complex.xlsx'
    Start-Voffice @($f)
    Shot 'sheet'
    Nameless
    $v = (View).Current.BoundingRectangle
    Keys '^{HOME}{DOWN}{DOWN}{RIGHT}'
    Focused 'in the sheet'
    Keys 'Windows person' 700
    Focused 'in the cell'
    Shot 'sheet-cell'
    Keys '{ENTER}' 700
    Keys '{RIGHT}{RIGHT}{RIGHT}{RIGHT}'
    Keys '=SUM{(}D2:D' 700
    Shot 'sheet-formula'
    Keys '5{)}{ENTER}' 900
    Shot 'sheet-typed'
    # A block of cells with the mouse, then the menu.
    Drag ($v.X + 120) ($v.Y + 120) ($v.X + 420) ($v.Y + 260)
    Click ($v.X + 300) ($v.Y + 200) -Right
    Shot 'sheet-context'
    Trace
    $env:VOFFICE_TRACE = $null
    Keys '{ESC}'
    Press 'Charts'
    Start-Sleep 1
    Shot 'sheet-charts'
    $before = (Get-Item $f).LastWriteTimeUtc
    Keys '^s' 2500
    Check 'the sheet was written' ((Get-Item $f).LastWriteTimeUtc -ne $before)
    Check 'the typed cell is in the file' (Zip-Has $f 'Windows person')
}

Part 'slides' {
    $env:VOFFICE_TRACE = '1'
    $f = Copy-File 'complex\complex.pptx' 'complex.pptx'
    Start-Voffice @($f)
    Shot 'slides'
    Nameless
    $v = (View).Current.BoundingRectangle
    Click ($v.X + $v.Width / 2) ($v.Y + $v.Height * 0.42) -Times 2
    Keys '{END} on Windows' 700
    Trace
    $env:VOFFICE_TRACE = $null
    Shot 'slides-typed'
    Keys '{ESC}{ESC}'
    Keys '^m' 900
    Shot 'slides-new'
    Keys '^z' 700
    $before = (Get-Item $f).LastWriteTimeUtc
    Keys '^s' 2500
    Check 'the slides were written' ((Get-Item $f).LastWriteTimeUtc -ne $before)
    Check 'the typed words are on the slide' (Zip-Has $f 'on Windows')
    Keys '{F5}' 2500
    Shot 'slides-show' -Whole
    Keys '{RIGHT}{RIGHT}' 1500
    Shot 'slides-show-2' -Whole
    Keys '{ESC}' 1200
}

Part 'pdf' {
    $f = Copy-File 'complex\complex.pdf' 'complex.pdf'
    Start-Voffice @($f)
    Shot 'pdf'
    Nameless
    $v = (View).Current.BoundingRectangle
    Drag ($v.X + 200) ($v.Y + 120) ($v.X + 480) ($v.Y + 240)
    Shot 'pdf-select'
    Press 'Pen'
    Drag ($v.X + 120) ($v.Y + 300) ($v.X + 360) ($v.Y + 420)
    Shot 'pdf-pen'
    To ($v.X + $v.Width / 2) ($v.Y + $v.Height / 2)
    Wheel -1200
    Shot 'pdf-wheel'
    $before = (Get-Item $f).LastWriteTimeUtc
    Keys '^s' 2500
    Check 'the PDF was written' ((Get-Item $f).LastWriteTimeUtc -ne $before)
    Shot 'pdf-saved'
    Keys '^p' 2500
    Shot 'pdf-print' -Whole
}

Part 'dark' {
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
    if (-not (Test-Path $key)) { [void](New-Item -Force $key) }
    Set-ItemProperty $key AppsUseLightTheme 0 -Type DWord
    try {
        Start-Voffice
        Shot 'dark-home'
        Stop-Voffice
        foreach ($t in 'docx', 'xlsx', 'pptx', 'pdf') {
            Start-Voffice @("$fixtures\complex\complex.$t")
            Shot "dark-$t"
            Stop-Voffice
        }
    } finally { Set-ItemProperty $key AppsUseLightTheme 1 -Type DWord }
}

Part 'narrow' {
    foreach ($t in 'docx', 'xlsx', 'pptx', 'pdf') {
        Start-Voffice @("$fixtures\complex\complex.$t") 520 720
        Shot "narrow-$t"
        Stop-Voffice
    }
    Start-Voffice -w 520 -h 720
    Shot 'narrow-home'
}

Part 'files' {
    $f = Copy-File 'corpus\report.docx' 'a report.docx'
    $g = Copy-File 'corpus\sales.xlsx' 'sales.xlsx'
    Start-Voffice @($f)
    # A second start gives its file to the first one.
    $q = Start-Process $app -ArgumentList "`"$(Split-Path $g -Leaf)`"" -WorkingDirectory (Split-Path $g) -PassThru
    Check 'a second start ends by itself' ($q.WaitForExit(15000))
    Start-Sleep 2
    Check 'both files have a window' (@(Roots | Where-Object { $_.Current.Name -match 'report|sales' }).Count -eq 2)
    Shot 'files-two' -Whole
    Stop-Voffice
    Start-Voffice
    Shot 'files-recent'
    Press 'sales.xlsx' 'Text'
    Start-Sleep 2
    Check 'a recent file opens' (@(Roots | Where-Object { $_.Current.Name -match 'sales' }).Count -eq 1)
    Stop-Voffice
    Start-Voffice
    Keys '^o' 2500
    Shot 'files-open' -Whole
    Keys (($f -replace '~', '{~}') + '{ENTER}') 2500
    Check 'the open dialog opens a file' (@(Roots | Where-Object { $_.Current.Name -match 'report' }).Count -eq 1)
    Shot 'files-opened' -Whole
}

Part 'clipboard' {
    $g = Copy-File 'corpus\sales.xlsx' 'clip.xlsx'
    Start-Voffice @($g)
    Keys '^{HOME}+{DOWN}+{DOWN}+{RIGHT}'
    Keys '^c' 900
    $d = [System.Windows.Forms.Clipboard]::GetDataObject()
    Write-Output "forms: $($d.GetFormats() -join ', ')"
    $t = [System.Windows.Forms.Clipboard]::GetText()
    Check "cells come as text with tabs: $($t.Length) letters" ($t -match "`t")
    Check 'cells come as a table' ([System.Windows.Forms.Clipboard]::GetText('Html') -match '<table')
    [System.Windows.Forms.Clipboard]::SetText("from outside`tnext cell")
    Keys '{RIGHT}{RIGHT}{RIGHT}{RIGHT}{RIGHT}^v' 900
    Shot 'clipboard'
    Keys '^s' 2000
    Check 'text from another program goes into cells' ((Zip-Has $g 'from outside') -and (Zip-Has $g 'next cell'))
}

Part 'large' {
    # A screen where everything is at 150 %, as on most small computers.
    $r = [Win]::Percent(150)
    Write-Output "150 %: $r"
    if ($r -ne 'ok') { return }
    Start-Sleep 2
    try {
        foreach ($t in 'docx', 'xlsx', 'pptx', 'pdf') {
            Start-Voffice @("$fixtures\complex\complex.$t") 1500 860
            Shot "large-$t"
            Stop-Voffice
        }
        Start-Voffice -w 1500 -h 860
        Shot 'large-home'
        # The size changes while the program runs.
        [void][Win]::Percent(100)
        Start-Sleep 3
        Shot 'large-back'
    } finally { [void][Win]::Percent(100) }
}

Part 'spelling' {
    $f = Join-Path $work 'letter.md'
    Set-Content $f "wroong words are in this leter, and the right ones are not marked." -Encoding utf8
    Start-Voffice @($f)
    Start-Sleep 1
    Shot 'spelling'
    Keys '^{HOME}'
    Keys '+{F10}' 900
    Shot 'spelling-menu'
    Check 'Windows gives a better word' ([bool](Find 'wrong'))
    Keys '{ESC}'
}

Part 'macros' {
    $f = Join-Path $work 'dialog.odt'
    Copy-Item "$PSScriptRoot\..\crates\app\tests\files\dialog.odt" $f
    Start-Voffice @($f)
    Shot 'macros-note'
    # This PowerShell reads the file with the old letters of Windows.
    Press ('Macros' + [char]0x2026) 'Button'
    Start-Sleep 1
    Shot 'macros-list'
    Press 'Run' 'Button'
    Start-Sleep 1
    Shot 'macros-question'
    Press 'Allow until the file closes' 'Button'
    Start-Sleep 1
    Shot 'macros-dialog'
    Check 'the dialog of the macro is there' ([bool](Find 'OK' 'Button'))
    Check 'OK waits for a name' (-not (Find 'OK' 'Button').Current.IsEnabled)
    $c = New-Object System.Windows.Automation.PropertyCondition ($AE::ControlTypeProperty), ([System.Windows.Automation.ControlType]::Edit)
    $e = Roots | ForEach-Object { $_.FindAll($All, $c) } | Where-Object { -not $_.Current.IsOffscreen -and $_.Current.ClassName -eq 'TextBox' } | Select-Object -Last 1
    $r = $e.Current.BoundingRectangle
    Click ($r.X + $r.Width / 2) ($r.Y + $r.Height / 2)
    Keys 'Ravi' 900
    Press 'By post' 'RadioButton'
    Shot 'macros-filled'
    Press 'OK' 'Button'
    Start-Sleep 1
    Check 'the macro wrote the order' ((Reads) -match 'Order: Ravi')
    Shot 'macros-done'
}

Part 'drag' {
    # A small window of another program gives a file, as Explorer does.
    $f = Copy-File 'corpus\report.docx' 'dragged.docx'
    $s = Join-Path $work 'giver.ps1'
    Set-Content $s -Encoding utf8 @'
param([string]$File)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$w = New-Object System.Windows.Forms.Form -Property @{ Text = 'Giver'; StartPosition = 'Manual'; Left = 1000; Top = 200; Width = 240; Height = 240; TopMost = $true }
$w.Add_MouseDown({
    $d = New-Object System.Windows.Forms.DataObject
    $l = New-Object System.Collections.Specialized.StringCollection
    [void]$l.Add($File)
    $d.SetFileDropList($l)
    [void]$w.DoDragDrop($d, 'Copy')
})
[void]$w.ShowDialog()
'@
    Start-Voffice -w 900 -h 700
    $g = Start-Process powershell -ArgumentList '-NoProfile', '-Sta', '-ExecutionPolicy', 'Bypass', '-File', "`"$s`"", "`"$f`"" -PassThru -WindowStyle Hidden
    try {
        Start-Sleep 4
        To 1120 340; Mouse 2; Start-Sleep -Milliseconds 300
        for ($k = 1; $k -le 15; $k++) { To (1120 - 44 * $k) (340 + 6 * $k); Start-Sleep -Milliseconds 40 }
        Start-Sleep -Milliseconds 500
        Shot 'drag-over' -Whole
        Mouse 4
        Start-Sleep 3
        Shot 'drag-done' -Whole
        Check 'a file that is dragged in opens' (@(Roots | Where-Object { $_.Current.Name -match 'dragged' }).Count -eq 1)
    } finally { if (-not $g.HasExited) { $g.Kill() } }
}
