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
foreach ($a in 'Stash', 'Swap') {
    Say "=== $a"
    $file = "$env:APPDATA\$a\$(if ($a -eq 'Stash') { 'vault.dat' } else { 'accounts.dat' })"
    Remove-Item "$env:APPDATA\$a" -Recurse -ErrorAction Ignore
    Begin $a 5
    Say "    there: $(Names $a)"
    Letters 'made up for this test{ENTER}'; Letters 'made up for this test{ENTER}'; Start-Sleep 4
    Photo "$a after choosing"; Say "    there: $(Names $a)"
    Check 'its file is there' (Test-Path $file)
    End $a; Begin $a 5; Photo "$a locked"
    Letters 'wrong one{ENTER}'; Start-Sleep 4; Photo "$a wrong password"; Say "    wrong: $(Names $a)"
    Letters '^a'; Letters 'made up for this test{ENTER}'; Start-Sleep 4; Photo "$a unlocked"; Say "    right: $(Names $a)"
    Icon $a 0x205; Photo "$a menu"; if (Press $a 'Settings') { Start-Sleep 1; Photo "$a settings"; Say "    there: $(Names $a)" } else { Say "    $none" }
    End $a
}
