. "$PSScriptRoot\lib.ps1"
$one = "$PSScriptRoot\tools\follow.exe"
Start-Process "$PSScriptRoot\tools\own.exe" -ArgumentList "$one old -- old" -Wait -NoNewWindow -RedirectStandardOutput "$seen\own.txt" -RedirectStandardError "$seen\own-wrong.txt"
Get-Content "$seen\own.txt", "$seen\own-wrong.txt" | ForEach-Object { Say "    $_" }
