. "$PSScriptRoot\lib.ps1"
. "$PSScriptRoot\probe.ps1"
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
foreach ($a in 'Charge', 'Snap', 'Clips') { Begin $a 4; Letters '{ESC}' }
foreach ($a in 'Charge', 'Snap', 'Clips') { Say "$a $([Tray]::Of($a))" }
Say ([Tray]::Win('NotifyIconOverflowWindow')); Say ([Tray]::Win('Shell_TrayWnd'))
$bar = [Windows.Automation.AutomationElement]::FromHandle([Tray]::FindWindowW('Shell_TrayWnd', $null))
$all = $bar.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition)
$all | ForEach-Object { Say "  bar: $($_.Current.ClassName) / $($_.Current.Name) / $($_.Current.BoundingRectangle)" }
$r0 = New-Object Tray+R; $id = New-Object Tray+Id; $id.cb = [Runtime.InteropServices.Marshal]::SizeOf($id); $id.hWnd = [Tray]::FindWindowW('ChargeTray', $null); $id.uID = 1; [Tray]::Shell_NotifyIconGetRect([ref]$id, [ref]$r0) | Out-Null
$r = New-Object Drawing.Rectangle($r0.l, $r0.t, ($r0.r - $r0.l), ($r0.b - $r0.t))
if ($true) {
    Click ($r.X + $r.Width / 2) ($r.Y + $r.Height / 2)
    Photo 'arrow open'
    foreach ($a in 'Charge', 'Snap', 'Clips') { Say "arrow open: $a $([Tray]::Of($a))" }
    Say ([Tray]::Win('NotifyIconOverflowWindow'))
    $over = [Windows.Automation.AutomationElement]::FromHandle([Tray]::FindWindowW('NotifyIconOverflowWindow', $null))
    $icons = $over.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition)
    $icons | ForEach-Object { Say "  over: $($_.Current.ClassName) / $($_.Current.Name) / $($_.Current.BoundingRectangle)" }
    foreach ($a in 'Charge', 'Snap', 'Clips') {
        $i = $icons | Where-Object { $_.Current.Name -like "*$a*" } | Select-Object -First 1
        if (-not $i) { Say "no icon called $a"; continue }
        $q = $i.Current.BoundingRectangle
        Click ($q.X + $q.Width / 2) ($q.Y + $q.Height / 2)
        Start-Sleep 1; Photo "$a by a real click"
        Click 500 300
        Click ($r.X + $r.Width / 2) ($r.Y + $r.Height / 2)
        Click ($q.X + $q.Width / 2) ($q.Y + $q.Height / 2) $true
        Start-Sleep 1; Photo "$a by a real right-click"
        Click 500 300
        Click ($r.X + $r.Width / 2) ($r.Y + $r.Height / 2)
    }
    Click 500 300
}
foreach ($a in 'Charge', 'Snap', 'Clips') { End $a }
