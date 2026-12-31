. "$PSScriptRoot\lib.ps1"
. "$PSScriptRoot\sound.ps1"
function Show($a) { Icon $a 0x202; if (-not (Names $a)) { Icon $a 0x202 } }
Get-Process SystemSettings, ApplicationFrameHost -ErrorAction Ignore | Stop-Process -Force
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
Say "outputs: $(([Sound]::Outputs() | ForEach-Object { NameOf $_ }) -join ', ')"
Say "chosen: $(NameOf ([Sound]::Chosen())) $([Sound]::Level())"
# Something that plays, very softly: a long tone.
$rate = 8000; $long = 600; $m = New-Object IO.MemoryStream; $w = New-Object IO.BinaryWriter($m)
$w.Write([Text.Encoding]::ASCII.GetBytes('RIFF')); $w.Write([int](36 + $rate * $long)); $w.Write([Text.Encoding]::ASCII.GetBytes('WAVEfmt ')); $w.Write(16); $w.Write([int16]1); $w.Write([int16]1); $w.Write($rate); $w.Write($rate); $w.Write([int16]1); $w.Write([int16]8); $w.Write([Text.Encoding]::ASCII.GetBytes('data')); $w.Write([int]($rate * $long))
$tone = New-Object byte[] ($rate); for ($i = 0; $i -lt $rate; $i++) { $tone[$i] = 128 + [math]::Round(6 * [math]::Sin($i * 0.35)) }; 1..$long | ForEach-Object { $w.Write($tone) }
[IO.File]::WriteAllBytes('C:\agent\tone.wav', $m.ToArray())
$plays = Start-Process powershell -ArgumentList '-WindowStyle Hidden -Command "(New-Object Media.SoundPlayer C:\agent\tone.wav).PlaySync()"' -PassThru; Start-Sleep 4

Say '=== Mixer'
Begin 'Mixer' 5; Letters '{ESC}'
Show 'Mixer'; Photo 'mixer popup'; Say "    there: $(Names 'Mixer')"
Icon 'Mixer' 0x205; Photo 'mixer menu'; if (Press 'Mixer' 'Settings') { Photo 'mixer settings'; Say "    there: $(Names 'Mixer')"; foreach ($p in 'Sound', 'Outputs', 'Apps', 'Keys', 'About') { if (Press 'Mixer' $p) { Photo "mixer $p"; Say "    ${p}: $(Names 'Mixer')" } } }
End 'Mixer'

Say '=== Scenes'
Begin 'Scenes' 5; Letters '{ESC}'
Show 'Scenes'; Photo 'scenes popup'; Say "    there: $(Names 'Scenes')"
Say "    before: $(NameOf ([Sound]::Chosen())) $([Sound]::Level())"
$pressed = $false; foreach ($n in 'Work', 'Switch to Work') { if (Press 'Scenes' $n) { $pressed = $true; break } }; Check 'Work can be pressed' $pressed
Start-Sleep 7; Photo 'scenes work'; Say "    after: $(NameOf ([Sound]::Chosen())) $([Sound]::Level())"; Top
Get-Content $env:APPDATA\Scenes\scenes.json -ErrorAction Ignore | Select-Object -First 1 | ForEach-Object { Say "    $($_.Substring(0, [math]::Min(900, $_.Length)))" }
Get-Process msedge -ErrorAction Ignore | Stop-Process -Force; End 'Scenes'

Say '=== Charge'
Begin 'Charge' 5; Show 'Charge'; Photo 'charge popup'; Say "    there: $(Names 'Charge')"; End 'Charge'

Say '=== Tidy'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion'
New-ItemProperty "$run\Run" -Name 'Made up' -Value "$env:SystemRoot\System32\charmap.exe" -Force | Out-Null
Begin 'Tidy' 6; Show 'Tidy'; Start-Sleep 2; Photo 'tidy popup'; Say "    there: $(Names 'Tidy')"
Icon 'Tidy' 0x205; Photo 'tidy menu'; Say "    menu: $(Names 'Tidy')"
$open = $false; foreach ($n in 'Settings', 'Open Tidy') { if (Press 'Tidy' $n) { $open = $true; break } }; Start-Sleep 2; Photo 'tidy window'; Say "    there: $(Names 'Tidy')"
foreach ($p in 'Drives', 'Apps', 'Clean up', 'Startup') { if (Press 'Tidy' $p) { Start-Sleep 4; Photo "tidy $p"; Say "    ${p}: $(Names 'Tidy')" } }
$name = (PartsOf 'Tidy' | Where-Object { $_.Current.Name -like '*Character Map*' -or $_.Current.Name -like 'charmap*' -or $_.Current.Name -eq 'Made up' } | Select-Object -First 1).Current.Name
Check 'finds a program that starts with Windows' ($name -and (Press 'Tidy' $name)); Photo 'tidy startup one'
Check 'turns it off' (Press 'Tidy' 'Turn off')
$state = (Get-ItemProperty "$run\Explorer\StartupApproved\Run" -ErrorAction Ignore).'Made up'
Check 'where Windows sees it' ($state -and $state[0] -eq 3)

Icon 'Tidy' 0x202; Keys @(0x5B, 0x12, 0x20); Start-Sleep 2; Photo 'tidy find'; Letters 'notepad'; Start-Sleep 3; Photo 'tidy find notepad'; Say "    find: $(Names 'Tidy')"
End 'Tidy'
Say '=== Kit'
Begin 'Kit' 8; Photo 'kit first'; Say "    there: $(Names 'Kit')"
foreach ($n in 'Stash: Passwords','Swap: Steam accounts','Charge: Battery','Mixer: Sound','Clips: Copied things','Scenes: Play, Work, Night','Tidy: Drives, clean up') { Press 'Kit' $n | Out-Null }
Photo 'kit one'; $g = (PartsOf 'Kit' | Where-Object { $_.Current.Name -like 'Get *' } | Select-Object -First 1).Current.Name; Check "$g" (Press 'Kit' $g); Start-Sleep 25; Photo 'kit got'; Say "    there: $(Names 'Kit')"; Get-Process Snap -ErrorAction Ignore | ForEach-Object { Say "    Snap runs from $($_.Path)"; $_ | Stop-Process -Force }
End 'Kit'
if (-not $plays.HasExited) { $plays.Kill() }
