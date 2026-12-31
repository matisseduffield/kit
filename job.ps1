. "$PSScriptRoot\lib.ps1"
. "$PSScriptRoot\probe.ps1"
# Whether the once-only tip about the ^ arrow comes, for an app that this PC has never seen.
$apps = "$PSScriptRoot\exes"; $at = "C:\$(Split-Path $PSScriptRoot -Leaf)"; $a = 'Mixer'
Get-Process $a -ErrorAction Ignore | Stop-Process -Force
Remove-Item "$env:APPDATA\$a" -Recurse -ErrorAction Ignore
Begin $a 4; Click 300 300
$t = 4; foreach ($to in 7, 17, 48, 124) { while ($t -lt $to) { Start-Sleep 1; $t++; if ($to -gt 20 -and -not (Test-Path "$env:APPDATA\$a\tip-shown")) { continue } }; Photo "tip at $to"; Say "    at ${to}: $([Tray]::Of($a)), written down: $(Test-Path "$env:APPDATA\$a\tip-shown")" }
End $a
