$ErrorActionPreference = 'Continue'
$here = Split-Path $MyInvocation.MyCommand.Path
$seen = "$here\out"
$apps = "\\host.lan\Data\apps"
$at = "C:\apps"
function Say($w) { Write-Output $w }
function Check($what, $good) { Write-Output "$(if ($good) { 'ok   ' } else { 'WRONG' }) $what" }
Add-Type -AssemblyName System.Drawing, System.Windows.Forms, UIAutomationClient, UIAutomationTypes
Add-Type -Namespace Made -Name Up -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string kind, string title);
[DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr window, uint message, IntPtr w, IntPtr l);
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
[DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
'@
[Made.Up]::SetProcessDPIAware() | Out-Null
function Photo($name) {
    $all = [Windows.Forms.SystemInformation]::VirtualScreen
    $picture = New-Object Drawing.Bitmap($all.Width, $all.Height)
    $g = [Drawing.Graphics]::FromImage($picture)
    $g.CopyFromScreen($all.Location, [Drawing.Point]::Empty, $all.Size)
    $picture.Save("$seen\$name.png"); $g.Dispose(); $picture.Dispose()
}
function PartsOf($program) {
    foreach ($id in @((Get-Process $program -ErrorAction Ignore).Id)) {
        if (-not $id) { continue }
        $mine = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ProcessIdProperty, $id)
        [Windows.Automation.AutomationElement]::RootElement.FindAll('Descendants', $mine)
    }
}
function Names($program) { (PartsOf $program | ForEach-Object { $_.Current.Name } | Where-Object { $_ }) -join ' | ' }
function Press($program, $name) {
    for ($i = 0; $i -lt 10; $i++) {
        $part = PartsOf $program | Where-Object { $_.Current.Name -eq $name } | Select-Object -First 1
        if ($part) {
            $how = $null
            if ($part.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern, [ref]$how)) { $how.Invoke() }
            elseif ($part.TryGetCurrentPattern([Windows.Automation.TogglePattern]::Pattern, [ref]$how)) { $how.Toggle() }
            elseif ($part.TryGetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern, [ref]$how)) { $how.Select() }
            else { break }
            Start-Sleep -Milliseconds 1200
            return $true
        }
        Start-Sleep -Milliseconds 300
    }
    $script:none = "nothing to press called $name. There is: $(Names $program)"
    $false
}
function Icon($program, $what) { [Made.Up]::PostMessageW([Made.Up]::FindWindowW("${program}Tray", [NullString]::Value), 0x8001, [IntPtr]::Zero, [IntPtr]$what) | Out-Null; Start-Sleep -Milliseconds 1500 }
function Click($x, $y, $right) {
    [Made.Up]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 250
    $d = 2; $u = 4; if ($right) { $d = 8; $u = 16 }
    [Made.Up]::mouse_event($d, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 60; [Made.Up]::mouse_event($u, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 900
}
function Keys($codes) { foreach ($k in $codes) { [Made.Up]::keybd_event($k, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 40 }; [array]::Reverse($codes); foreach ($k in $codes) { [Made.Up]::keybd_event($k, 0, 2, [IntPtr]::Zero); Start-Sleep -Milliseconds 40 }; Start-Sleep 1 }
function Letters($words) { [Windows.Forms.SendKeys]::SendWait($words); Start-Sleep 1 }
function Begin($a, $wait = 6) { New-Item $at\$a -ItemType Directory -Force | Out-Null; if (-not (Test-Path $at\$a\$a.exe)) { Copy-Item "$apps\$a.exe" "$at\$a\$a.exe" }; Start-Process "$at\$a\$a.exe"; Start-Sleep $wait }
function End($a) { Get-Process $a -ErrorAction Ignore | Stop-Process -Force; Start-Sleep 1 }
function Top($n = 14) { Get-Process | Where-Object { $_.MainWindowTitle } | ForEach-Object { "    window: $($_.ProcessName) - $($_.MainWindowTitle)" } }
