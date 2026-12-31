. "$PSScriptRoot\lib.ps1"
. "$PSScriptRoot\sound.ps1"
$apps = "$PSScriptRoot\exes"; $at = "C:\$(Split-Path $PSScriptRoot -Leaf)"
Add-Type -Namespace Real -Name Board -MemberDefinition '[DllImport("user32.dll")] public static extern uint MapVirtualKeyW(uint a, uint b); [DllImport("user32.dll")] public static extern short VkKeyScanW(char c); [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow(); [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr w, out uint p);'
# As a keyboard sends it: every key with its own place on the board, down and up.
function Key($k) { $s = [Real.Board]::MapVirtualKeyW($k, 0); [Made.Up]::keybd_event($k, $s, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 30; [Made.Up]::keybd_event($k, $s, 2, [IntPtr]::Zero); Start-Sleep -Milliseconds 30 }
function Hand($words) { foreach ($c in $words.ToCharArray()) { Key ([Real.Board]::VkKeyScanW($c) -band 255) } }
function Front { $p = 0; [Real.Board]::GetWindowThreadProcessId([Real.Board]::GetForegroundWindow(), [ref]$p) | Out-Null; (Get-Process -Id $p -ErrorAction Ignore).ProcessName }
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
Say '=== Scenes switches the sound'
Get-Process Scenes -ErrorAction Ignore | Stop-Process -Force; Remove-Item "$env:APPDATA\Scenes" -Recurse -ErrorAction Ignore
Begin Scenes 5; if ((Front) -eq 'Scenes') { Press Scenes 'No' | Out-Null; Click 300 300 }
Icon Scenes 0x205; Press Scenes 'Settings' | Out-Null; Start-Sleep 1; Press Scenes 'General' | Out-Null; Start-Sleep 1; Photo 'scenes general'; Say "    general: $(Names Scenes)"
$row = (PartsOf Scenes | Where-Object { $_.Current.Name -match '^Speakers' } | Select-Object -First 1).Current.Name; Say "    row $row pressed: $(Press Scenes $row)"; Start-Sleep 1; Photo 'scenes list'; Say "    list: $(Names Scenes)"
$to = if ((NameOf ([Sound]::Chosen())) -match 'High') { '^(Speakers \()?Audio Device' } else { 'High Definition' }
$one = (PartsOf Scenes | Where-Object { $_.Current.Name -match $to -and $_.Current.Name -ne $row } | Select-Object -First 1).Current.Name; Say "    device $one pressed: $(Press Scenes $one)"; Start-Sleep 1; Photo 'scenes picked'
Press Scenes 'Night' | Out-Null; Start-Sleep 1
Say "    there: $(Names Scenes)"
Say "    pressed: $(Press Scenes 'Speakers')"; Start-Sleep 1; Photo 'scenes speakers'; Say "    there: $(Names Scenes)"
Start-Sleep 1; Photo 'scenes chosen'
Say "    before: $(NameOf ([Sound]::Chosen())) $([Sound]::Level())"
Say "    pressed: $(Press Scenes 'Switch to Night')"; Start-Sleep 4; Photo 'scenes night'
Say "    after: $(NameOf ([Sound]::Chosen())) $([Sound]::Level())"
End Scenes
