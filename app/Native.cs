using System.Runtime.InteropServices;

namespace Voffice;

/// <summary>Calls of Windows that WinUI has no name for.</summary>
static partial class Native
{
    [LibraryImport("kernel32", StringMarshalling = StringMarshalling.Utf16)] private static unsafe partial uint GetLongPathNameW(string from, char* to, uint size);
    /// <summary>The whole path of a file, without short names like PROGRA~1, so that each file has one name in the lists.</summary>
    public static unsafe string Long(string p)
    {
        p = Path.GetFullPath(p);
        if (!p.Contains('~')) return p;
        var to = stackalloc char[1024];
        var n = GetLongPathNameW(p, to, 1024);
        return n is > 0 and < 1024 ? new string(to, 0, (int)n) : p;
    }
    [LibraryImport("user32")] public static partial uint GetDpiForWindow(nint w);
    [LibraryImport("user32")] public static partial uint GetDoubleClickTime();
    [LibraryImport("user32")] public static partial uint GetCaretBlinkTime();
    [LibraryImport("user32")] public static partial uint GetClipboardSequenceNumber();
    [LibraryImport("user32")][return: MarshalAs(UnmanagedType.Bool)] public static partial bool SetForegroundWindow(nint w);
    [LibraryImport("user32", EntryPoint = "SystemParametersInfoW")][return: MarshalAs(UnmanagedType.Bool)] private static partial bool Parameter(uint what, uint a, out uint value, uint c);
    [LibraryImport("user32", EntryPoint = "ToUnicode")] private static partial int ToUnicode(uint key, uint scan, byte[] state, [Out] ushort[] text, int len, uint flags);
    [LibraryImport("user32", EntryPoint = "MapVirtualKeyW")] private static partial uint MapVirtualKey(uint code, uint how);
    [LibraryImport("dwmapi")] private static partial int DwmSetWindowAttribute(nint w, uint what, ref int value, uint size);
    [LibraryImport("shell32", StringMarshalling = StringMarshalling.Utf16)] public static partial int SetCurrentProcessExplicitAppUserModelID(string id);

    /// <summary>The frame of the window follows the look of Voffice.</summary>
    public static void Dark(nint w, bool on)
    {
        var v = on ? 1 : 0;
        _ = DwmSetWindowAttribute(w, 20, ref v, 4);
    }

    /// <summary>The lines that a step of the wheel moves.</summary>
    public static uint WheelLines() => Parameter(0x68, 0, out var v, 0) ? v : 3;

    /// <summary>The letter that a key writes without Ctrl and Alt, with or without Shift.</summary>
    public static char? Letter(uint key, bool shift)
    {
        var state = new byte[256];
        if (shift) state[0x10] = 0x80;
        var text = new ushort[8];
        // The flag keeps the state of dead keys as it is.
        var n = ToUnicode(key, MapVirtualKey(key, 0), state, text, text.Length, 4);
        return n == 1 && text[0] >= 32 ? (char)text[0] : null;
    }
}
