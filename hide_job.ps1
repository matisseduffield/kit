. "$PSScriptRoot\lib.ps1"
. "$PSScriptRoot\probe.ps1"
Add-Type -Namespace Real -Name Board -MemberDefinition '[DllImport("user32.dll")] public static extern uint MapVirtualKeyW(uint a, uint b); [DllImport("user32.dll")] public static extern short VkKeyScanW(char c); [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow(); [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr w, out uint p);'
function Key($k) { $s = [Real.Board]::MapVirtualKeyW($k, 0); [Made.Up]::keybd_event($k, $s, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 30; [Made.Up]::keybd_event($k, $s, 2, [IntPtr]::Zero); Start-Sleep -Milliseconds 30 }
function Hand($words) { foreach ($c in $words.ToCharArray()) { Key ([Real.Board]::VkKeyScanW($c) -band 255) } }
function Front { $p = 0; [Real.Board]::GetWindowThreadProcessId([Real.Board]::GetForegroundWindow(), [ref]$p) | Out-Null; (Get-Process -Id $p -ErrorAction Ignore).ProcessName }
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms -TypeDefinition @'
using System; using System.Collections.Generic; using System.Drawing; using System.Drawing.Imaging; using System.Runtime.InteropServices; using System.Windows.Forms;
public class Lay : Form {
  [DllImport("user32.dll", SetLastError = true)] public static extern bool SetWindowDisplayAffinity(IntPtr w, uint a);
  [DllImport("user32.dll")] public static extern bool GetWindowDisplayAffinity(IntPtr w, out uint a);
  [DllImport("user32.dll")] static extern bool UpdateLayeredWindow(IntPtr w, IntPtr d, IntPtr p, ref Size s, IntPtr sd, ref Point sp, int k, ref int b, int f);
  [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr w); [DllImport("gdi32.dll")] static extern IntPtr CreateCompatibleDC(IntPtr d); [DllImport("gdi32.dll")] static extern IntPtr SelectObject(IntPtr d, IntPtr o);
  delegate bool Each(IntPtr w, IntPtr l); [DllImport("user32.dll")] static extern bool EnumWindows(Each e, IntPtr l); [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr w, out uint p); [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr w); [DllImport("user32.dll")] static extern int GetWindowLongW(IntPtr w, int i); [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr w, System.Text.StringBuilder s, int n);
  protected override CreateParams CreateParams { get { var c = base.CreateParams; c.ExStyle |= 0x80000 | 0x20 | 0x80 | 0x08000000 | 8; return c; } }
  public Lay(int x, bool alpha) { FormBorderStyle = FormBorderStyle.None; StartPosition = FormStartPosition.Manual; Location = new Point(x, 100); Size = new Size(200, 200); var w = Handle;
    var b = new Bitmap(200, 200, PixelFormat.Format32bppPArgb); using (var g = Graphics.FromImage(b)) g.Clear(Color.FromArgb(alpha ? 128 : 255, 200, 0, 0));
    var s = GetDC(IntPtr.Zero); var m = CreateCompatibleDC(s); SelectObject(m, b.GetHbitmap(Color.FromArgb(0))); var z = new Size(200, 200); var o = new Point(0, 0); int blend = 0x01FF0000; UpdateLayeredWindow(w, s, IntPtr.Zero, ref z, m, ref o, 0, ref blend, 2); }
  public string Unseen(uint a) { bool ok = SetWindowDisplayAffinity(Handle, a); int e = Marshal.GetLastWin32Error(); uint now; GetWindowDisplayAffinity(Handle, out now); return "set " + a + " " + ok + " error " + (ok ? 0 : e) + " now " + now; }
  public static string Of(int pid) { var all = new List<string>(); EnumWindows((w, l) => { uint p; GetWindowThreadProcessId(w, out p); if (p == pid && IsWindowVisible(w)) { uint a; bool ok = GetWindowDisplayAffinity(w, out a); var c = new System.Text.StringBuilder(99); GetClassNameW(w, c, 99); all.Add(c + " unseen " + ok + " " + a + " style " + GetWindowLongW(w, -16).ToString("X") + " ex " + GetWindowLongW(w, -20).ToString("X")); } return true; }, IntPtr.Zero); return string.Join("; ", all); }
}
'@
Say '=== A see-through window of our own'
$one = New-Object Lay(100, $true); $two = New-Object Lay(400, $true); $three = New-Object Lay(700, $false)
Say "    before it shows: $($one.Unseen(17))"
$one.Show(); $two.Show(); $three.Show(); [Windows.Forms.Application]::DoEvents(); Start-Sleep 1
Say "    while it shows: $($two.Unseen(17))"; Say "    solid: $($three.Unseen(17))"; [Windows.Forms.Application]::DoEvents(); Start-Sleep 1; Photo 'layered'
$one.Close(); $two.Close(); $three.Close()
foreach ($from in "\\host.lan\Data\apps", "$PSScriptRoot\exes") {
    $apps = $from; $n = if ($from -match 'host') { 'public' } else { 'new' }; $at = "C:\$(Split-Path $PSScriptRoot -Leaf)-$n"
    Say "=== Stash, $n"
    Get-Process Stash -ErrorAction Ignore | Stop-Process -Force; Remove-Item "$env:APPDATA\Stash" -Recurse -ErrorAction Ignore
    Begin Stash 5; if ((Front) -ne 'Stash') { Icon Stash 0x202 }
    foreach ($i in 1, 2) { Hand 'made up for this test'; Key 13; Start-Sleep 1 }; Start-Sleep 4
    Press Stash 'No' | Out-Null; Click 300 300; Icon Stash 0x205; Press Stash 'Settings' | Out-Null; Start-Sleep 1; Press Stash 'Security' | Out-Null; Start-Sleep 1
    $id = (Get-Process Stash).Id
    Say "    pressed: $(Press Stash 'Hide from screenshots')"; Start-Sleep 1; Photo "$n settings"; Say "    $([Lay]::Of($id))"
    Press Stash 'Close settings' | Out-Null; Start-Sleep 1; if ((Front) -ne 'Stash') { Icon Stash 0x202 }; Photo "$n popup"; Say "    $([Lay]::Of($id))"
    Start-Sleep 3; Photo "$n popup later"
    Click 300 300; Start-Sleep 1; Icon Stash 0x202; Photo "$n popup again"; Say "    $([Lay]::Of($id))"
    Click 300 300; Icon Stash 0x205; Press Stash 'Settings' | Out-Null; Start-Sleep 1; Photo "$n settings again"; Say "    $([Lay]::Of($id))"
    End Stash
}
