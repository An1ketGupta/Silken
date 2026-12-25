# Turns the `app+1a2b` lines of a crash report into functions and source lines.
#   tools\read-crash.ps1 report.txt                       uses target\symbols\<version of the report>
#   tools\read-crash.ps1 report.txt -Symbols <file.pdb>   uses this file, such as target\fast\shell_layer.pdb
param([Parameter(Mandatory)][string]$Report, [string]$Symbols)
$ErrorActionPreference = 'Stop'
Add-Type @'
using System;using System.Runtime.InteropServices;using System.Text;
public class Sym{
 [StructLayout(LayoutKind.Sequential)]public struct Line{public uint size;public IntPtr key;public uint number;public IntPtr file;public ulong at;}
 [DllImport("dbghelp.dll",CharSet=CharSet.Unicode)]static extern bool SymInitializeW(IntPtr p,string path,bool all);
 [DllImport("dbghelp.dll",CharSet=CharSet.Unicode,SetLastError=true)]static extern ulong SymLoadModuleExW(IntPtr p,IntPtr f,string image,string name,ulong at,uint size,IntPtr d,uint flags);
 [DllImport("dbghelp.dll",CharSet=CharSet.Unicode)]static extern bool SymFromAddrW(IntPtr p,ulong at,out ulong past,IntPtr info);
 [DllImport("dbghelp.dll",CharSet=CharSet.Unicode)]static extern bool SymGetLineFromAddrW64(IntPtr p,ulong at,out uint past,ref Line line);
 [DllImport("dbghelp.dll")]static extern uint SymSetOptions(uint o);
 const ulong Base=0x10000000;static IntPtr me=(IntPtr)0x5e11;
 public static void Load(string pdb){SymSetOptions(0x12);if(!SymInitializeW(me,null,false)||SymLoadModuleExW(me,IntPtr.Zero,pdb,"app",Base,0x4000000,IntPtr.Zero,0)==0)throw new Exception("cannot read "+pdb+", error "+Marshal.GetLastWin32Error());}
 public static string Find(ulong offset){IntPtr b=Marshal.AllocHGlobal(4200);try{for(int i=0;i<4200;i+=4)Marshal.WriteInt32(b,i,0);Marshal.WriteInt32(b,88);Marshal.WriteInt32(b,80,2000);ulong past;string name=SymFromAddrW(me,Base+offset,out past,b)?Marshal.PtrToStringUni(b+84):"?";
  var l=new Line();l.size=(uint)Marshal.SizeOf(l);uint d;return name+(SymGetLineFromAddrW64(me,Base+offset,out d,ref l)?"  "+Marshal.PtrToStringUni(l.file)+":"+l.number:"");}finally{Marshal.FreeHGlobal(b);}}
}
'@
$lines = Get-Content $Report
if (-not $Symbols) { $Symbols = "$(Split-Path $PSScriptRoot)\target\symbols\$([regex]::Match($lines -join "`n", 'Version ([\d.]+\d)').Groups[1].Value)\shell_layer.pdb" }
[Sym]::Load((Resolve-Path $Symbols).Path)
$n = 0
foreach ($l in $lines) {
  # Every address but the first is where a call returns to, so the call itself is just before it.
  if ($l -match '^app\+([0-9a-f]+)$') { $at = [Convert]::ToUInt64($Matches[1], 16); "{0,-14} {1}" -f $l, [Sym]::Find($(if ($n++) { $at - 1 } else { $at })) } else { $l }
}
