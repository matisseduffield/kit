. "$PSScriptRoot\lib.ps1"
. "$PSScriptRoot\sound.ps1"
$d = "$PSScriptRoot\tools"
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
Say "outputs: $(([Sound]::Outputs() | ForEach-Object { NameOf $_ }) -join ', ')"
Say '=== switching the output, and one program''s volume, as Mixer does it'
$p = Start-Process "$d\player.exe" -ArgumentList '60', 'High' -PassThru -WindowStyle Hidden; Start-Sleep 2
Start-Process "$d\real.exe" -ArgumentList 'switch' -Wait -NoNewWindow -RedirectStandardOutput "$seen\real.txt" -RedirectStandardError "$seen\real-wrong.txt"
$p.Kill()
Get-Content "$seen\real.txt" | Where-Object { $_ -match '^(at|while|put|to|back)|current|refused|volume|muted' } | ForEach-Object { Say "    $_" }
Say '=== an output for one program'
Start-Process "$d\own.exe" -ArgumentList "`"$d\player.exe`"", '40', '--', '40', 'USB' -Wait -NoNewWindow -RedirectStandardOutput "$seen\own.txt" -RedirectStandardError "$seen\own-wrong.txt"
Get-Content "$seen\own.txt", "$seen\own-wrong.txt" | ForEach-Object { Say "    $_" }
Say '=== Mixer itself'
$first = [Sound]::Chosen()
$p = Start-Process "$d\player.exe" -ArgumentList '90' -PassThru -WindowStyle Hidden
Begin 'Mixer' 5; Letters '{ESC}'; Click 1000 100; Icon 'Mixer' 0x202; Photo 'popup'; Say "    there: $(Names 'Mixer')"
$o = (PartsOf 'Mixer' | Where-Object { $_.Current.Name -like 'Output:*' } | Select-Object -First 1).Current.Name
if (Press 'Mixer' $o) { Photo 'list'; Say "    list: $(Names 'Mixer')" }
$other = (PartsOf 'Mixer' | Where-Object { $_.Current.Name -like '*High Definition*' -or $_.Current.Name -like '*USB*' } | Where-Object { $_.Current.Name -notlike 'Output:*' } | Select-Object -Last 1).Current.Name
Say "    choosing $other"; Press 'Mixer' $other; Start-Sleep 1; Photo 'chosen'
Say "    before $(NameOf $first), now $(NameOf ([Sound]::Chosen())) $([Sound]::Level())"
Icon 'Mixer' 0x202; if (-not (Names 'Mixer')) { Icon 'Mixer' 0x202 }
Check 'mutes everything' (Press 'Mixer' 'Mute the sound'); Say "    $([Sound]::Level())"; Photo 'muted'
Press 'Mixer' 'Mute the sound' | Out-Null; Press 'Mixer' 'Turn the sound on' | Out-Null; Say "    $([Sound]::Level())"
End 'Mixer'; if (-not $p.HasExited) { $p.Kill() }
