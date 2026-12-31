Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class Tray {
  [StructLayout(LayoutKind.Sequential)] public struct Id { public int cb; public IntPtr hWnd; public int uID; public Guid g; }
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; public override string ToString() { return l + "," + t + "," + r + "," + b; } }
  [DllImport("shell32.dll")] public static extern int Shell_NotifyIconGetRect(ref Id id, out R r);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string k, string t);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowExW(IntPtr p, IntPtr a, string k, string t);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr w, out R r);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr w);
  [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(long p);
  public static string Of(string app) { var id = new Id(); id.cb = Marshal.SizeOf(typeof(Id)); id.hWnd = FindWindowW(app + "Tray", null); id.uID = 1; R r; int h = Shell_NotifyIconGetRect(ref id, out r); return "window " + id.hWnd + " said " + h.ToString("X") + " rect " + r; }
  public static string Win(string k) { var w = FindWindowW(k, null); R r; GetWindowRect(w, out r); return k + " " + w + " visible " + IsWindowVisible(w) + " rect " + r; }
}
'@
