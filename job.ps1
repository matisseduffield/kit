. "$PSScriptRoot\lib.ps1"
. "$PSScriptRoot\sound.ps1"
# Windows 10's own page gives a program its own output. Does an old-style program go there after a restart?
$one = "$PSScriptRoot\tools\follow.exe"; Copy-Item $one C:\oldone.exe -Force
Say "    outputs: $([Sound]::Outputs())"
$p = Start-Process C:\oldone.exe old -PassThru -WindowStyle Hidden; Start-Sleep 2
Start-Process ms-settings:apps-volume; Start-Sleep 5; Photo 'page'
$A = [Windows.Automation.AutomationElement]
$all = { $A::RootElement.FindAll('Children', [Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -eq 'Settings' } | ForEach-Object { $_.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) } }
$boxes = @(& $all | Where-Object { $_.Current.ControlType.ProgrammaticName -eq 'ControlType.ComboBox' })
$boxes | ForEach-Object { Say "    box: $($_.Current.Name) / $($_.Current.AutomationId)" }
$box = $boxes | Where-Object { $_.Current.AutomationId -eq "SystemSettings_Audio_Mixer_App$($p.Id)_ComboBox" -and $_.Current.Name -eq 'Output' } | Select-Object -First 1
if ($box) {
    $how = $null; $box.TryGetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern, [ref]$how) | Out-Null; $how.Expand(); Start-Sleep 2; Photo 'page open'
    $items = @(& $all | Where-Object { $_.Current.ControlType.ProgrammaticName -eq 'ControlType.ListItem' }); $items | ForEach-Object { Say "    item: $($_.Current.Name)" }
    $it = $items | Where-Object { $_.Current.Name -match '^Speakers \(Audio Device|^Audio Device' } | Select-Object -First 1
    if ($it) { $s = $null; $it.TryGetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern, [ref]$s) | Out-Null; $s.Select(); Start-Sleep 3; Photo 'page chosen' }
}
Say "    before the restart, $($p.Id):"; & $one where | ForEach-Object { Say "    $_" }
$p.Kill(); Start-Sleep 2
# real.exe look: where does each program play now?
$p = Start-Process C:\oldone.exe old -PassThru -WindowStyle Hidden; Start-Sleep 4; Photo 'page after a restart'
Say "    the program is $($p.Id), playing:"; & $one where | ForEach-Object { Say "    $_" }
$p.Kill(); Get-Process SystemSettings -ErrorAction Ignore | Stop-Process -Force
