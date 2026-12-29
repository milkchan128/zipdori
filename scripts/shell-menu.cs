// Opens the real Explorer context menu of a file, without showing it, for test-installer.ps1.
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

public static class ShellMenu {
    [ComImport, Guid("000214E6-0000-0000-C000-000000000046"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IShellFolder {
        void a(); void b(); void c(); void d(); void e(); void f(); void g();
        [PreserveSig] int GetUIObjectOf(IntPtr h, uint n, ref IntPtr item, ref Guid iid, IntPtr r, [MarshalAs(UnmanagedType.IUnknown)] out object o);
    }
    [ComImport, Guid("000214F4-0000-0000-C000-000000000046"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IContextMenu2 {
        [PreserveSig] int QueryContextMenu(IntPtr menu, uint index, uint first, uint last, uint flags);
        [PreserveSig] int InvokeCommand(ref Invoke info);
        [PreserveSig] int GetCommandString(UIntPtr id, uint type, IntPtr r, IntPtr name, uint max);
        [PreserveSig] int HandleMenuMsg(uint msg, IntPtr w, IntPtr l);
    }
    [StructLayout(LayoutKind.Sequential)]
    struct Invoke { public int size, mask; public IntPtr hwnd, verb, args, dir; public int show, hotkey; public IntPtr icon; }

    [DllImport("shell32", CharSet = CharSet.Unicode)] static extern int SHParseDisplayName(string n, IntPtr b, out IntPtr p, uint a, out uint o);
    [DllImport("shell32")] static extern int SHBindToParent(IntPtr p, ref Guid g, [MarshalAs(UnmanagedType.IUnknown)] out object o, out IntPtr child);
    [DllImport("user32")] static extern IntPtr CreatePopupMenu();
    [DllImport("user32")] static extern bool DestroyMenu(IntPtr m);
    [DllImport("user32")] static extern int GetMenuItemCount(IntPtr m);
    [DllImport("user32")] static extern uint GetMenuItemID(IntPtr m, int i);
    [DllImport("user32")] static extern IntPtr GetSubMenu(IntPtr m, int i);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetMenuString(IntPtr m, uint i, StringBuilder s, int n, uint f);

    static string Text(IntPtr menu, int i) {
        var s = new StringBuilder(260);
        GetMenuString(menu, (uint)i, s, s.Capacity, 0x400);
        return s.ToString();
    }

    /// Returns the entries under `root`. Runs the entry that contains `run`, if given.
    public static string[] Open(string path, string root, string run) {
        IntPtr id, child; uint attr; object folder, obj;
        Marshal.ThrowExceptionForHR(SHParseDisplayName(path, IntPtr.Zero, out id, 0, out attr));
        var iidFolder = typeof(IShellFolder).GUID;
        Marshal.ThrowExceptionForHR(SHBindToParent(id, ref iidFolder, out folder, out child));
        var iidMenu = new Guid("000214E4-0000-0000-C000-000000000046");
        Marshal.ThrowExceptionForHR(((IShellFolder)folder).GetUIObjectOf(IntPtr.Zero, 1, ref child, ref iidMenu, IntPtr.Zero, out obj));
        var context = (IContextMenu2)obj;
        var menu = CreatePopupMenu();
        var found = new List<string>();
        try {
            context.QueryContextMenu(menu, 0, 1, 30000, 0);
            for (int i = 0; i < GetMenuItemCount(menu); i++) {
                var sub = GetSubMenu(menu, i);
                if (sub == IntPtr.Zero || Text(menu, i) != root) continue;
                context.HandleMenuMsg(0x117, sub, (IntPtr)i); // WM_INITMENUPOPUP fills the sub menu
                for (int j = 0; j < GetMenuItemCount(sub); j++) {
                    found.Add(Text(sub, j));
                    if (run == null || !Text(sub, j).Contains(run)) continue;
                    var info = new Invoke { verb = (IntPtr)(GetMenuItemID(sub, j) - 1), show = 1 };
                    info.size = Marshal.SizeOf(info);
                    Marshal.ThrowExceptionForHR(context.InvokeCommand(ref info));
                }
            }
        } finally { DestroyMenu(menu); }
        return found.ToArray();
    }
}
