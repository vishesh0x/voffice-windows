using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace Voffice;

/// <summary>The calls of voffice_native.dll, the library with all of Voffice but the controls.</summary>
static unsafe partial class Core
{
    const string Lib = "voffice_native";

    [StructLayout(LayoutKind.Sequential)]
    struct Bytes { public byte* At; public nuint Len; }

    [StructLayout(LayoutKind.Sequential)]
    struct RawPixels { public Bytes Data; public int W, H; }

    /// <summary>Blue, green, red, alpha, with the alpha in the colours.</summary>
    public sealed record Pixels(byte[] Data, int W, int H);

    [LibraryImport(Lib)] private static partial void vo_start(delegate* unmanaged[Cdecl]<byte*, nuint, byte> ask, delegate* unmanaged[Cdecl]<void> ring, byte* at, nuint len);
    [LibraryImport(Lib)] private static partial void vo_open(byte* at, nuint len);
    [LibraryImport(Lib)] private static partial Bytes vo_pump(byte tick, int* wake, byte* moves);
    [LibraryImport(Lib)] private static partial byte vo_event(ulong id, byte* name, nuint nameLen, byte* at, nuint len);
    [LibraryImport(Lib)] private static partial Bytes vo_ask(ulong id, byte* what, nuint whatLen, byte* at, nuint len);
    [LibraryImport(Lib)] private static partial void vo_say(byte* at, nuint len);
    [LibraryImport(Lib)] private static partial void vo_answer(ulong id, byte* at, nuint len);
    [LibraryImport(Lib)] private static partial void vo_system(byte dark, byte contrast);
    [LibraryImport(Lib)] private static partial RawPixels vo_pixels(ulong id, double w, double h, double scale);
    [LibraryImport(Lib)] private static partial RawPixels vo_picture(ulong id);
    [LibraryImport(Lib)] private static partial RawPixels vo_canvas(ulong id, double scale);
    [LibraryImport(Lib)] private static partial Bytes vo_clipboard(byte* form, nuint len);
    [LibraryImport(Lib)] private static partial Bytes vo_shell(byte* what, nuint whatLen, byte* at, nuint len);
    [LibraryImport(Lib)] private static partial void vo_free(Bytes b);
    [LibraryImport(Lib)] private static partial byte vo_show(ulong id, nint panel, double scale);
    [LibraryImport(Lib)] private static partial void vo_forget(ulong id);

    static byte[] Utf8(string t) => Encoding.UTF8.GetBytes(t);

    static byte[]? Take(Bytes b)
    {
        if (b.At == null) return null;
        var v = new ReadOnlySpan<byte>(b.At, (int)b.Len).ToArray();
        vo_free(b);
        return v;
    }

    static Pixels? Take(RawPixels p) => Take(p.Data) is { } d && p.W > 0 && p.H > 0 ? new Pixels(d, p.W, p.H) : null;

    /// <summary>Answers a question of the library at once: a name and its values in, JSON out.</summary>
    static Func<string, JsonElement, JsonNode?> asked = (_, _) => null;
    static Action rung = () => { };

    [UnmanagedCallersOnly(CallConvs = [typeof(System.Runtime.CompilerServices.CallConvCdecl)])]
    static byte Ask(byte* at, nuint len)
    {
        try
        {
            using var d = JsonDocument.Parse(new ReadOnlyMemory<byte>(new ReadOnlySpan<byte>(at, (int)len).ToArray()));
            var r = asked(d.RootElement[0].GetString() ?? "", d.RootElement[1]);
            if (r is null) return 0;
            var b = Utf8(r.ToJsonString());
            fixed (byte* p = b) vo_say(p, (nuint)b.Length);
            return 1;
        }
        catch (Exception e)
        {
            Log.Write(e);
            return 0;
        }
    }

    [UnmanagedCallersOnly(CallConvs = [typeof(System.Runtime.CompilerServices.CallConvCdecl)])]
    static void Ring() => rung();

    public static void Start(Func<string, JsonElement, JsonNode?> answers, Action ring, JsonNode with)
    {
        (asked, rung) = (answers, ring);
        var b = Utf8(with.ToJsonString());
        fixed (byte* p = b) vo_start(&Ask, &Ring, p, (nuint)b.Length);
    }

    public static void Open(IEnumerable<string> files)
    {
        var b = Utf8(new JsonArray([.. files.Select(f => (JsonNode)f)]).ToJsonString());
        fixed (byte* p = b) vo_open(p, (nuint)b.Length);
    }

    public static byte[]? Pump(bool tick, out int wake, out bool moves)
    {
        int w; byte m;
        var b = vo_pump(tick ? (byte)1 : (byte)0, &w, &m);
        (wake, moves) = (w, m != 0);
        return Take(b);
    }

    public static bool Event(ulong id, string name, JsonNode? v = null)
    {
        byte[] n = Utf8(name), b = Utf8(v?.ToJsonString() ?? "{}");
        fixed (byte* p = n) fixed (byte* q = b) return vo_event(id, p, (nuint)n.Length, q, (nuint)b.Length) != 0;
    }

    public static JsonElement? Ask(ulong id, string what, JsonNode? v = null)
    {
        byte[] n = Utf8(what), b = Utf8(v?.ToJsonString() ?? "{}");
        fixed (byte* p = n) fixed (byte* q = b)
        {
            var r = Take(vo_ask(id, p, (nuint)n.Length, q, (nuint)b.Length));
            if (r is null) return null;
            using var d = JsonDocument.Parse(r);
            return d.RootElement.ValueKind == JsonValueKind.Null ? null : d.RootElement.Clone();
        }
    }

    /// <summary>A service of Windows that the library calls by itself: dialogs for files, the recycle bin, the list of recent files.</summary>
    public static JsonNode? Shell(string what, JsonNode v)
    {
        byte[] n = Utf8(what), b = Utf8(v.ToJsonString());
        fixed (byte* p = n) fixed (byte* q = b)
        {
            var r = Take(vo_shell(p, (nuint)n.Length, q, (nuint)b.Length));
            return r is null ? null : JsonNode.Parse(r);
        }
    }

    public static void Answer(ulong id, JsonNode? v)
    {
        var b = Utf8(v?.ToJsonString() ?? "null");
        fixed (byte* p = b) vo_answer(id, p, (nuint)b.Length);
    }

    public static void System(bool dark, bool contrast) => vo_system(dark ? (byte)1 : (byte)0, contrast ? (byte)1 : (byte)0);
    public static Pixels? Drawing(ulong id, double w, double h, double scale) => Take(vo_pixels(id, w, h, scale));
    public static Pixels? Picture(ulong id) => Take(vo_picture(id));
    public static Pixels? Canvas(ulong id, double scale) => Take(vo_canvas(id, scale));
    public static bool Show(ulong id, nint panel, double scale) => vo_show(id, panel, scale) != 0;
    public static void Forget(ulong id) => vo_forget(id);

    public static byte[]? Clipboard(string form)
    {
        var b = Utf8(form);
        fixed (byte* p = b) return Take(vo_clipboard(p, (nuint)b.Length));
    }
}

/// <summary>A file with what went wrong. It is in the folder of Voffice and never leaves the computer.</summary>
static class Log
{
    static readonly string At = Path.Combine(Environment.GetEnvironmentVariable("VOFFICE_HOME") ?? Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Voffice"), "state", "faults.txt");

    static readonly bool Tells = Environment.GetEnvironmentVariable("VOFFICE_TRACE") == "1";

    /// <summary>What happens, step by step, when a developer asks for it with VOFFICE_TRACE=1.</summary>
    public static void Trace(string what)
    {
        if (!Tells) return;
        Directory.CreateDirectory(Path.GetDirectoryName(At)!);
        File.AppendAllText(Path.Combine(Path.GetDirectoryName(At)!, "trace.txt"), $"{Environment.TickCount64 % 1000000} {what}\n");
    }

    public static void Write(object what)
    {
        try
        {
            Directory.CreateDirectory(Path.GetDirectoryName(At)!);
            File.AppendAllText(At, $"{what}\n");
        }
        catch (IOException) { }
        catch (UnauthorizedAccessException) { }
        Console.Error.WriteLine(what);
    }
}
