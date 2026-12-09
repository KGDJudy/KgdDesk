using System;
using System.Runtime.InteropServices;

class ExtractRes
{
    [DllImport("kernel32", CharSet = CharSet.Unicode)]
    static extern IntPtr LoadLibraryExW(string f, IntPtr h, uint flags);
    [DllImport("kernel32")]
    static extern IntPtr FindResourceW(IntPtr h, IntPtr name, IntPtr type);
    [DllImport("kernel32")]
    static extern IntPtr LoadResource(IntPtr h, IntPtr res);
    [DllImport("kernel32")]
    static extern IntPtr LockResource(IntPtr res);
    [DllImport("kernel32")]
    static extern uint SizeofResource(IntPtr h, IntPtr res);

    static void Main(string[] args)
    {
        var h = LoadLibraryExW(args[0], IntPtr.Zero, 0x2);
        var res = FindResourceW(h, (IntPtr)101, (IntPtr)10);
        if (res == IntPtr.Zero) { Console.WriteLine("resource not found"); return; }
        uint size = SizeofResource(h, res);
        var ptr = LockResource(LoadResource(h, res));
        var buf = new byte[size];
        Marshal.Copy(ptr, buf, 0, (int)size);
        System.IO.File.WriteAllBytes(args[1], buf);
        Console.WriteLine("extracted " + size + " bytes");
    }
}
