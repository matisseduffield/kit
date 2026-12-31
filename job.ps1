. "$PSScriptRoot\lib.ps1"
. "$PSScriptRoot\probe.ps1"
$apps = "$PSScriptRoot\exes"; $at = "C:\$(Split-Path $PSScriptRoot -Leaf)"; $n = 0
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
Add-Type -Namespace Real -Name Board -MemberDefinition '[DllImport("user32.dll")] public static extern uint MapVirtualKeyW(uint a, uint b); [DllImport("user32.dll")] public static extern short VkKeyScanW(char c); [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow(); [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr w, out uint p);'
# As a keyboard sends it: every key with its own place on the board, down and up.
function Key($k) { $s = [Real.Board]::MapVirtualKeyW($k, 0); [Made.Up]::keybd_event($k, $s, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 30; [Made.Up]::keybd_event($k, $s, 2, [IntPtr]::Zero); Start-Sleep -Milliseconds 30 }
function Hand($words) { foreach ($c in $words.ToCharArray()) { Key ([Real.Board]::VkKeyScanW($c) -band 255) } }
function Front { $p = 0; [Real.Board]::GetWindowThreadProcessId([Real.Board]::GetForegroundWindow(), [ref]$p) | Out-Null; (Get-Process -Id $p -ErrorAction Ignore).ProcessName }
function Open($a) { if ((Front) -ne $a) { Icon $a 0x202 } }
function Away { Click 300 300 }
function Shade { [Tray]::Win('Shade') }
function Drag($x, $y, $a, $b) {
    [Made.Up]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 300
    [Made.Up]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 120
    1..10 | ForEach-Object { [Made.Up]::SetCursorPos($x + ($a - $x) * $_ / 10, $y + ($b - $y) * $_ / 10) | Out-Null; Start-Sleep -Milliseconds 40 }
    [Made.Up]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep 1
}
foreach ($a in (Get-ChildItem $apps\*.exe).BaseName) {
    Say "=== $a"
    Get-Process $a -ErrorAction Ignore | Stop-Process -Force
    # From nothing, so that it asks.
    Remove-Item "$env:APPDATA\$a" -Recurse -ErrorAction Ignore
    Begin $a 5; Open $a; Photo "$a 1 first"
    if ($a -in 'Stash', 'Swap') { foreach ($i in 1, 2) { Hand 'made up for this test'; Key 13; Start-Sleep 1 }; Start-Sleep 4; Open $a }
    Photo "$a 1 asks"; Say "    asks: $(Names $a)"; Say "    shade: $(Shade)"
    $which = @('Just tell me', 'No', 'Automatically')[$n++ % 3]
    Check "$which can be pressed" (Press $a $which)
    Photo "$a 2 answered with $which"; Say "    after ${which}: $(Names $a)"
    Away; Say "    clicked away: in front is $(Front), $(Shade)"; Open $a; Photo "$a 2 opened again"
    Check 'it does not ask again' ((Names $a) -notmatch 'Automatically')
    Away; Say "    closed: $(Shade)"
    Icon $a 0x205; Photo "$a 3 menu"
    if (-not (Press $a 'Settings')) { Say "    $none"; if ($a -eq 'Tidy') { Press $a 'Open Tidy' } }
    Start-Sleep 1; Photo "$a 4 settings"; Say "    settings: $(Shade)"
    if (Press $a 'About') { Start-Sleep 1; Photo "$a 4 about"; Say "    about: $(Names $a)" }
    $w = Get-Process $a | Select-Object -First 1; $w.Refresh(); $r = New-Object Tray+R; [Tray]::GetWindowRect($w.MainWindowHandle, [ref]$r) | Out-Null; Say "    window $r"
    Drag ($r.l + 500) ($r.t + 14) ($r.l + 320) ($r.t - 60); Photo "$a 5 dragged"; Say "    dragged: $(Shade)"
    # Another desktop, and back.
    Keys @(0x5B, 0x11, 0x44); Start-Sleep 1; Say "    other desktop: $(Shade)"; Photo "$a 6 other desktop"
    Keys @(0x5B, 0x11, 0x73); Start-Sleep 1; Say "    back: $(Shade)"
    $c = $w.CPU; Start-Sleep 5; $w.Refresh(); Say "    own memory $([math]::Round($w.PrivateMemorySize64 / 1MB, 1)) MB, busy $([math]::Round($w.CPU - $c, 2)) s of 5"
    [Made.Up]::PostMessageW($w.MainWindowHandle, 0x112, [IntPtr]0xF020, [IntPtr]::Zero) | Out-Null; Start-Sleep 1; Say "    minimised: $(Shade)"
    [Made.Up]::PostMessageW($w.MainWindowHandle, 0x112, [IntPtr]0xF120, [IntPtr]::Zero) | Out-Null; Start-Sleep 1; Say "    restored: $(Shade)"; Photo "$a 7 restored"
    [Made.Up]::PostMessageW($w.MainWindowHandle, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 1; Say "    closed: $(Shade)"
    Check 'still runs' ($null -ne (Get-Process $a -ErrorAction Ignore))
    Away; Open $a; Photo "$a 8 popup again"; Away; Say "    closed: $(Shade)"
    End $a
}
