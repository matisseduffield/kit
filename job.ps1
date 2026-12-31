. "$PSScriptRoot\lib.ps1"
. "$PSScriptRoot\probe.ps1"
$apps = "$PSScriptRoot\exes"; $at = "C:\$(Split-Path $PSScriptRoot -Leaf)"
Add-Type -Namespace Real -Name Board -MemberDefinition '[DllImport("user32.dll")] public static extern uint MapVirtualKeyW(uint a, uint b); [DllImport("user32.dll")] public static extern short VkKeyScanW(char c); [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow(); [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr w, out uint p);'
# As a keyboard sends it: every key with its own place on the board, down and up.
function Key($k) { $s = [Real.Board]::MapVirtualKeyW($k, 0); [Made.Up]::keybd_event($k, $s, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 30; [Made.Up]::keybd_event($k, $s, 2, [IntPtr]::Zero); Start-Sleep -Milliseconds 30 }
function Hand($words) { foreach ($c in $words.ToCharArray()) { Key ([Real.Board]::VkKeyScanW($c) -band 255) } }
function Front { $p = 0; [Real.Board]::GetWindowThreadProcessId([Real.Board]::GetForegroundWindow(), [ref]$p) | Out-Null; (Get-Process -Id $p -ErrorAction Ignore).ProcessName }
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
foreach ($a in 'Stash') {
    Say "=== $a"
    $file = "$env:APPDATA\$a\$(if ($a -eq 'Stash') { 'vault.dat' } else { 'accounts.dat' })"
    Remove-Item "$env:APPDATA\$a" -Recurse -ErrorAction Ignore
    Begin $a 5; Say "    in front: $(Front)"
    if ((Front) -ne $a) { Icon $a 0x202; Say "    after a click on its icon: $(Front)" }
    # Without this, Stash opens by itself on this PC.
    foreach ($n in 'No', 'Keep codes unlocked on this PC') { if ((Names $a) -match "(^|\| )$n( \||$)") { Say "    $n pressed: $(Press $a $n)" } }
    Click 300 300; Icon $a 0x202; if ((Front) -ne $a) { Icon $a 0x202 }; Photo "$a before"
    Hand 'made up for this test'; Start-Sleep 1; Photo "$a typed once"; Key 13; Start-Sleep 1
    Hand 'made up for this test'; Start-Sleep 1; Photo "$a typed twice"; Key 13; Start-Sleep 5
    Photo "$a chosen"; Say "    there: $(Names $a)"
    Get-ChildItem "$env:APPDATA\$a" -Recurse -ErrorAction Ignore | ForEach-Object { Say "    file $($_.Name) $($_.Length)" }
    End $a; Begin $a 5; Say "    in front: $(Front)"
    if ((Front) -ne $a) { Icon $a 0x202; Say "    after a click on its icon: $(Front)" }
    Photo "$a locked"
    Hand 'wrong one'; Key 13; Start-Sleep 5; Photo "$a wrong"; Say "    wrong: $(Names $a)"
    Hand 'made up for this test'; Key 13; Start-Sleep 5; Photo "$a unlocked"; Say "    right: $(Names $a)"
    Icon $a 0x205; Photo "$a menu"; Say "    menu: $(Names $a)"; if ((Press $a 'Lock now') -or (Press $a 'Lock')) { Start-Sleep 1; Icon $a 0x202; Photo "$a locked again"; Say "    locked again: $(Names $a)" }
    End $a
}
