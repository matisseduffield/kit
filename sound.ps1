# The outputs that Windows knows, and which one is chosen, asked from Windows itself.
Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices;
[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class En { }
[Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IEn { int EnumAudioEndpoints(int f, int m, out ICol c); int GetDefaultAudioEndpoint(int f, int r, out IDev d); }
[Guid("0BD7A1BE-7A1A-44DB-8397-CC5392387B5E"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface ICol { int GetCount(out int n); int Item(int i, out IDev d); }
[Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IDev { int Activate(ref Guid i, int c, IntPtr p, [MarshalAs(UnmanagedType.IUnknown)] out object o); int OpenPropertyStore(int a, out IntPtr s); int GetId([MarshalAs(UnmanagedType.LPWStr)] out string s); }
[Guid("5CDF2C82-841E-4546-9722-0CF74078229A"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IVol { int a(IntPtr p); int b(IntPtr p); int c(out int n); int d(float f, ref Guid g); int e(float f, ref Guid g); int f(out float v); int GetMasterVolumeLevelScalar(out float v); int h(int n, float f, ref Guid g); int i(int n, float f, ref Guid g); int j(int n, out float f); int k(int n, out float f); int SetMute(int m, ref Guid g); int GetMute(out int m); }
public static class Sound {
  public static string[] Outputs() { ICol c; ((IEn)new En()).EnumAudioEndpoints(0, 1, out c); int n; c.GetCount(out n); var l = new List<string>(); for (int i = 0; i < n; i++) { IDev d; c.Item(i, out d); string s; d.GetId(out s); l.Add(s); } return l.ToArray(); }
  public static string Chosen() { IDev d; if (((IEn)new En()).GetDefaultAudioEndpoint(0, 1, out d) != 0) return "none"; string s; d.GetId(out s); return s; }
  public static string Level() { IDev d; if (((IEn)new En()).GetDefaultAudioEndpoint(0, 1, out d) != 0) return "none"; var g = typeof(IVol).GUID; object o; d.Activate(ref g, 23, IntPtr.Zero, out o); float v; int m; ((IVol)o).GetMasterVolumeLevelScalar(out v); ((IVol)o).GetMute(out m); return Math.Round(v * 100) + "% muted " + m; }
}
'@
function NameOf($id) { $k = ($id -split '\.')[-1]; $p = Get-ItemProperty "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render\$k\Properties" -ErrorAction Ignore; "$($p.'{a45c254e-df1c-4efd-8020-67d146a850e0},2') ($($p.'{b3f8fa53-0004-438e-9003-51a46e139bfc},6'))" }
