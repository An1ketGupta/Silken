# Reads and sets the wallpaper of the first monitor, for tests. Dot-source this file.
Add-Type -TypeDefinition @'
using System;using System.Runtime.InteropServices;
[ComImport,Guid("B92B56A9-8B55-4E14-9A89-0199BBB6F93B"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IWall{void SetWallpaper([MarshalAs(UnmanagedType.LPWStr)]string m,[MarshalAs(UnmanagedType.LPWStr)]string p);[return:MarshalAs(UnmanagedType.LPWStr)]string GetWallpaper([MarshalAs(UnmanagedType.LPWStr)]string m);
[return:MarshalAs(UnmanagedType.LPWStr)]string GetMonitorDevicePathAt(uint i);uint GetMonitorDevicePathCount();void GetMonitorRECT([MarshalAs(UnmanagedType.LPWStr)]string m,out RC r);void SetBackgroundColor(uint c);uint GetBackgroundColor();
void SetPosition(int p);int GetPosition();void SetSlideshow(IntPtr i);IntPtr GetSlideshow();void SetSlideshowOptions(int o,uint t);void GetSlideshowOptions(out int o,out uint t);void AdvanceSlideshow(string m,int d);int GetStatus();}
[StructLayout(LayoutKind.Sequential)]public struct RC{public int l,t,r,b;}
[ComImport,Guid("C2CF3110-460E-4fc1-B9D0-8A1C0C9CC4BD")]public class WallClass{}
public static class Walls{static IWall W(){return (IWall)new WallClass();}static string M(){return W().GetMonitorDevicePathAt(0);}
public static string Get(){return W().GetWallpaper(M());}public static int Place(){return W().GetPosition();}public static int Status(){return W().GetStatus();}public static void Set(string p,int at){var w=W();w.SetPosition(at);w.SetWallpaper(M(),p);}}
'@
