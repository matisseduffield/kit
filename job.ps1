. "$PSScriptRoot\lib.ps1"
. "$PSScriptRoot\probe.ps1"
function Shots($like) { @(Get-ChildItem $env:USERPROFILE\Pictures, $env:USERPROFILE\Videos -Recurse -File -Include $like -ErrorAction Ignore) }
function Drag($x, $y, $a, $b) {
    [Made.Up]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 300
    [Made.Up]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 120
    1..10 | ForEach-Object { [Made.Up]::SetCursorPos($x + ($a - $x) * $_ / 10, $y + ($b - $y) * $_ / 10) | Out-Null; Start-Sleep -Milliseconds 40 }
    [Made.Up]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep 2
}
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
Set-Content C:\agent\note.txt "Table for four at seven`r`nThe good camera and sunscreen`r`nTrain leaves platform nine at noon"
$note = Start-Process notepad C:\agent\note.txt -PassThru; Start-Sleep 3
Add-Type -Namespace Made -Name Move -MemberDefinition '[DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr w, int x, int y, int a, int b, bool r); [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr w);'
$note.Refresh(); [Made.Move]::MoveWindow($note.MainWindowHandle, 120, 120, 620, 300, $true) | Out-Null

Say '=== Snap'
Begin 'Snap' 5; Letters '{ESC}'
Icon 'Snap' 0x202; Photo 'snap popup'
Check 'takes the screen' (Press 'Snap' 'Screen'); Start-Sleep 3; Photo 'snap after screen'
Shots '*.png' | ForEach-Object { Say "    $($_.FullName) $($_.Length)" }
Check 'the picture is there' ((Shots '*.png').Count -ge 1)
Click 1000 100
Set-Clipboard 'nothing yet'
Keys @(0x2C); Start-Sleep 2; Photo 'snap print screen'
Drag 100 100 760 440; Photo 'snap area taken'
Say "    there: $(Names 'Snap')"
$n = (Shots '*.png').Count; Say "    pictures: $n; picture on the clipboard: $([Windows.Forms.Clipboard]::ContainsImage())"
Letters '{ESC}'; Click 1000 100
Keys @(0x2C); Start-Sleep 1; [Made.Up]::SetCursorPos(400, 300) | Out-Null; Start-Sleep 1; Photo 'snap window under the pointer'; Click 400 300; Start-Sleep 2; Photo 'snap window taken'
Letters '{ESC}'; Click 1000 100
Icon 'Snap' 0x202
Check 'reads text' (Press 'Snap' 'Text'); Start-Sleep 1; Drag 125 165 600 260; Start-Sleep 3; Photo 'snap text'
Say "    read: $(Get-Clipboard -Raw)"
Click 1000 100
foreach ($kind in 'Video', 'GIF') {
    Icon 'Snap' 0x202
    Check "starts a $kind" (Press 'Snap' $kind); Start-Sleep 1; Drag 100 100 760 440; Start-Sleep 1; Photo "snap $kind chosen"
    Say "    there: $(Names 'Snap')"
    Start-Sleep 4; Photo "snap $kind running"
    foreach ($word in 'Stop', 'Stop recording', 'Done') { if (Press 'Snap' $word) { Say "    pressed $word"; break } }
    Start-Sleep 5; Photo "snap $kind done"
    Say "    there: $(Names 'Snap')"
    Letters '{ESC}'; Click 1000 100
}
Shots @('*.mp4', '*.gif', '*.png') | ForEach-Object { Say "    $($_.FullName) $($_.Length)"; if ($_.Extension -ne '.png') { Copy-Item $_.FullName $seen } }
End 'Snap'

Say '=== Clips'
Set-Clipboard 'Table for four at seven'
Begin 'Clips' 5; Letters '{ESC}'
Set-Clipboard 'The good camera and sunscreen'; Start-Sleep 2
$b = New-Object Drawing.Bitmap(300, 180); $g = [Drawing.Graphics]::FromImage($b); $g.Clear([Drawing.Color]::SteelBlue); $g.FillEllipse([Drawing.Brushes]::Gold, 100, 40, 100, 100); [Windows.Forms.Clipboard]::SetImage($b); Start-Sleep 2
[Windows.Forms.Clipboard]::SetText('Train leaves at noon'); Start-Sleep 2
[Made.Move]::SetForegroundWindow($note.MainWindowHandle) | Out-Null; Click 400 220; Letters '^{END}{ENTER}'
Keys @(0x5B, 0x56); Start-Sleep 1; Photo 'clips windows v'
Say "    there: $(Names 'Clips')"
Letters '{ENTER}'; Start-Sleep 1; Photo 'clips pasted'
$edit = [Windows.Automation.AutomationElement]::FromHandle($note.MainWindowHandle).FindFirst('Descendants', (New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ClassNameProperty, 'Edit')))
$text = $edit.GetCurrentPattern([Windows.Automation.TextPattern]::Pattern).DocumentRange.GetText(-1)
Check 'Windows + V and Enter paste the newest' ($text -like '*Train leaves at noon*')
End 'Clips'
Stop-Process $note -Force

foreach ($a in 'Stash', 'Swap') {
    Say "=== $a"
    $file = "$env:APPDATA\$a\$(if ($a -eq 'Stash') { 'vault.dat' } else { 'accounts.dat' })"
    Begin $a 5; Icon $a 0x202
    Say "    there: $(Names $a)"
    Letters 'made up for this test{ENTER}'; Letters 'made up for this test{ENTER}'; Start-Sleep 4
    Photo "$a after choosing"; Say "    there: $(Names $a)"
    Check 'its file is there' (Test-Path $file)
    End $a; Begin $a 5; Icon $a 0x202; Photo "$a locked"
    Letters 'wrong one{ENTER}'; Start-Sleep 4; Photo "$a wrong password"; Say "    wrong: $(Names $a)"
    Letters '^a'; Letters 'made up for this test{ENTER}'; Start-Sleep 4; Photo "$a unlocked"; Say "    right: $(Names $a)"
    Icon $a 0x205; Photo "$a menu"; if (Press $a 'Settings') { Start-Sleep 1; Photo "$a settings"; Say "    there: $(Names $a)" } else { Say "    $none" }
    End $a
}
