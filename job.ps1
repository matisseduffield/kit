. "$PSScriptRoot\lib.ps1"
$v = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
Say "$($v.ProductName) $($v.DisplayVersion) build $($v.CurrentBuild).$($v.UBR)"
Get-CimInstance Win32_VideoController | ForEach-Object { Say "graphics: $($_.Name) $($_.CurrentHorizontalResolution)x$($_.CurrentVerticalResolution)" }
Get-CimInstance Win32_SoundDevice | ForEach-Object { Say "sound: $($_.Name) $($_.Status)" }
Say "NotifyIconSettings there: $(Test-Path 'HKCU:\Control Panel\NotifyIconSettings')"
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 2
Photo '00 desktop'
Set-Clipboard 'Table for four at seven'
foreach ($a in 'Charge', 'Clips', 'Kit', 'Mixer', 'Scenes', 'Snap', 'Stash', 'Swap', 'Tidy') {
    Say "=== $a"
    Begin $a
    $p = Get-Process $a -ErrorAction Ignore
    Check 'runs' ($null -ne $p)
    if (-not $p) { continue }
    Photo "$a 1 first start"
    Say "    there: $(Names $a)"
    Letters '{ESC}'
    Click 700 300
    Start-Sleep 1
    Icon $a 0x202; Photo "$a 2 popup"
    Say "    there: $(Names $a)"
    Click 700 300
    Icon $a 0x205; Photo "$a 3 menu"
    Say "    there: $(Names $a)"
    if (Press $a 'Settings') { Start-Sleep 1; Photo "$a 4 settings"; Say "    there: $(Names $a)" } else { Say "    $none"; Photo "$a 4 no settings" }
    Start-Sleep 3
    $p = Get-Process $a -ErrorAction Ignore
    $c = $p.CPU; Start-Sleep 5; $p = Get-Process $a -ErrorAction Ignore
    Say "    own memory $([math]::Round(($p | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB, 1)) MB, busy $([math]::Round($p.CPU - $c, 2)) s of 5"
    End $a
}
Get-WinEvent -FilterHashtable @{ LogName = 'Application'; Id = 1000, 1001 } -MaxEvents 10 -ErrorAction Ignore | ForEach-Object { Say "event: $($_.Message.Substring(0, [math]::Min(300, $_.Message.Length)))" }
