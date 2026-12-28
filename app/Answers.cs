using System.Diagnostics;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Windows.ApplicationModel.DataTransfer;
using Windows.Storage.Streams;

namespace Voffice;

/// <summary>What the library asks of Windows: some things at once, and some with an answer later.</summary>
static class Answers
{
    static readonly global::Windows.UI.ViewManagement.UISettings settings = new();
    static readonly global::Windows.UI.ViewManagement.AccessibilitySettings access = new();
    static uint own;
    static string scheme = "default";

    public static bool Animations => settings.AnimationsEnabled;
    public static double WheelStep => Math.Clamp(Native.WheelLines(), 1, 20) * 36.0;

    public static bool SystemDark
    {
        get
        {
            var c = settings.GetColorValue(global::Windows.UI.ViewManagement.UIColorType.Background);
            return c.R + c.G + c.B < 384;
        }
    }
    public static bool SystemContrast => access.HighContrast;

    /// <summary>Follows the light and dark setting of Windows.</summary>
    public static void Watch(Microsoft.UI.Dispatching.DispatcherQueue q)
    {
        settings.ColorValuesChanged += (_, _) => q.TryEnqueue(() =>
        {
            Turn();
            Core.System(SystemDark, SystemContrast);
            Link.Pump();
        });
    }

    static void Turn()
    {
        Look.Theme(scheme switch { "light" => false, "dark" => true, _ => SystemDark }, SystemContrast);
        foreach (var w in WindowNode.Open) w.Theme();
        Look.Again();
    }

    static JsonObject Json(DisplayArea d) => new() { ["id"] = d.DisplayId.Value.ToString(), ["x"] = d.OuterBounds.X, ["y"] = d.OuterBounds.Y, ["w"] = d.OuterBounds.Width, ["h"] = d.OuterBounds.Height };

    static IEnumerable<DisplayArea> Screens()
    {
        var l = DisplayArea.FindAll();
        for (var i = 0; i < l.Count; i++) yield return l[i];
    }
    public static DisplayArea? Screen(string id) => Screens().FirstOrDefault(d => d.DisplayId.Value.ToString() == id);

    static readonly Dictionary<string, string> forms = new() { [StandardDataFormats.Text] = "text", [StandardDataFormats.Bitmap] = "picture", [StandardDataFormats.Html] = "text/html", [StandardDataFormats.Rtf] = "text/rtf" };

    public static JsonNode? Now(string name, JsonElement v)
    {
        Node? N(string k = "id") => Link.Find(v.GetProperty(k).GetUInt64());
        switch (name)
        {
            case "here":
                return true;
            case "setting":
                return v.GetProperty("name").GetString() == "animations" ? Animations : Native.GetCaretBlinkTime() is var t && t is 0 or uint.MaxValue ? 0 : (int)t * 2;
            case "bounds":
                {
                    if (N() is not { Shown: true } a || N("to") is not { Shown: true } b || !a.El.IsLoaded || !b.El.IsLoaded || a.El.XamlRoot != b.El.XamlRoot) return null;
                    var r = a.El.TransformToVisual(b.El).TransformBounds(new global::Windows.Foundation.Rect(0, 0, a.El.ActualWidth, a.El.ActualHeight));
                    return new JsonArray(r.X, r.Y, r.Width, r.Height);
                }
            case "screens":
                return new JsonArray([.. Screens().Select(d => (JsonNode)Json(d))]);
            case "screen-of":
                return N() is WindowNode { Win: { } w } ? new JsonArray(Json(DisplayArea.GetFromWindowId(w.AppWindow.Id, DisplayAreaFallback.Nearest))) : null;
            case "hwnd":
                return N() is WindowNode { Win: not null } x ? (long)x.Handle : null;
            case "clipboard-own":
                return own != 0 && own == Native.GetClipboardSequenceNumber();
            case "clipboard-forms":
                try
                {
                    return new JsonArray([.. Clipboard.GetContent().AvailableFormats.Select(f => (JsonNode)(forms.GetValueOrDefault(f) ?? f))]);
                }
                catch (Exception)
                {
                    // Another program holds the clipboard.
                    return new JsonArray();
                }
        }
        return null;
    }

    static WindowNode? Window(JsonElement v) => (v.TryGetProperty("window", out var w) ? Link.Find(w.GetUInt64()) as WindowNode : null) ?? WindowNode.Open.LastOrDefault();

    public static void Call(string name, JsonElement v, ulong ask)
    {
        var n = v.ValueKind == JsonValueKind.Object && v.TryGetProperty("id", out var id) ? Link.Find(id.GetUInt64()) : null;
        switch (name)
        {
            case "palette":
                foreach (var p in v.EnumerateObject()) Look.Palette(p.Name, p.Value.GetString()!);
                Look.Again();
                break;
            case "scheme":
                scheme = v.GetProperty("to").GetString() ?? "default";
                Turn();
                break;
            case "quit":
                App.Quit();
                break;
            case "focus":
                // The control can be in a page or a dialog that is still on its way.
                Link.Wants = n;
                if (n is not null) App.Queue.TryEnqueue(() =>
                {
                    if (n.Shown) n.Focus();
                });
                break;
            case "move-focus":
                {
                    var to = v.GetProperty("to").GetString() switch { "back" => FocusNavigationDirection.Previous, "up" => FocusNavigationDirection.Up, "down" => FocusNavigationDirection.Down, "left" => FocusNavigationDirection.Left, "right" => FocusNavigationDirection.Right, _ => FocusNavigationDirection.Next };
                    if (n is { Shown: true }) FocusManager.TryMoveFocus(to, new FindNextElementOptions { SearchRoot = n.El.XamlRoot?.Content });
                    break;
                }
            case "say":
                if (n is { Shown: true } && FrameworkElementAutomationPeer.CreatePeerForElement(n.Keys ?? n.El) is { } peer) peer.RaiseNotificationEvent(AutomationNotificationKind.ActionCompleted, AutomationNotificationProcessing.ImportantMostRecent, v.GetProperty("text").GetString(), "voffice");
                break;
            case "clipboard":
                Put([.. v.GetProperty("forms").EnumerateArray().Select(f => f.GetString()!)]);
                break;
            case "clipboard-read":
                Later(ask, () => Read(v.GetProperty("form").GetString()!));
                break;
            case "files":
                {
                    var w = Window(v);
                    var q = JsonNode.Parse(v.GetRawText())!;
                    q["hwnd"] = w?.Win is null ? 0 : (long)w.Handle;
                    // The dialog has a loop of its own, so it starts when this turn is over.
                    App.Queue.TryEnqueue(() => Core_Answer(ask, Core.Shell("files", q)));
                    break;
                }
            case "color":
                Later(ask, async () => Window(v) is { } w && await Colours.Ask(w, v.GetProperty("title").ValueKind == JsonValueKind.String ? v.GetProperty("title").GetString()! : "Colour", v.GetProperty("first").ValueKind == JsonValueKind.String ? v.GetProperty("first").GetString() : null, v.GetProperty("alpha").GetBoolean()) is { } c ? c : null);
                break;
            case "open-link":
                {
                    // Only the kinds of addresses that cannot start a program.
                    var to = v.GetProperty("to").GetString() ?? "";
                    var good = Uri.TryCreate(to, UriKind.Absolute, out var u) && u.Scheme is "http" or "https" or "mailto";
                    Core_Answer(ask, good && Start(to));
                    break;
                }
            case "open-file":
                Core_Answer(ask, Start(v.GetProperty("path").GetString() ?? ""));
                break;
            case "recent" or "recent-clear":
                {
                    // Explorer can take long to answer, and nobody waits for this.
                    var q = JsonNode.Parse(v.GetRawText())!;
                    _ = Task.Run(() => Core.Shell(name, q));
                    break;
                }
            case "show-in-folder" or "trash":
                {
                    var r = Core.Shell(name, JsonNode.Parse(v.GetRawText())!);
                    if (ask != 0) Core_Answer(ask, r);
                    break;
                }
            case "present" or "destroy" or "open" or "close" or "select" or "scroll" or "layout" or "read" or "caret" or "im-reset":
                if (n is not null) n.Call(name, v);
                break;
            default:
                Log.Write($"no way to do: {name}");
                break;
        }
    }

    static bool Start(string what)
    {
        try
        {
            using var p = Process.Start(new ProcessStartInfo(what) { UseShellExecute = true });
            return true;
        }
        catch (Exception e) when (e is global::System.ComponentModel.Win32Exception or FileNotFoundException)
        {
            return false;
        }
    }

    static void Core_Answer(ulong ask, JsonNode? v)
    {
        Core.Answer(ask, v);
        Link.Soon();
    }

    static async void Later(ulong ask, Func<Task<JsonNode?>> f)
    {
        JsonNode? r = null;
        try
        {
            r = await f();
        }
        catch (Exception e)
        {
            Log.Write(e);
        }
        Core_Answer(ask, r);
    }

    static IRandomAccessStream Stream(byte[] b)
    {
        var s = new InMemoryRandomAccessStream();
        using (var o = global::System.IO.WindowsRuntimeStreamExtensions.AsStreamForWrite(s.GetOutputStreamAt(0))) o.Write(b);
        return s;
    }

    static void Put(string[] kinds)
    {
        var d = new DataPackage { RequestedOperation = DataPackageOperation.Copy };
        foreach (var k in kinds)
        {
            if (Core.Clipboard(k) is not { } b) continue;
            switch (k)
            {
                case "text":
                    d.SetText(Encoding.UTF8.GetString(b).Replace("\r\n", "\n").Replace("\n", "\r\n"));
                    break;
                case "picture":
                    d.SetBitmap(RandomAccessStreamReference.CreateFromStream(Stream(b)));
                    break;
                case "text/html":
                    d.SetHtmlFormat(HtmlFormatHelper.CreateHtmlFormat(Encoding.UTF8.GetString(b)));
                    break;
                case "text/rtf":
                    d.SetRtf(Encoding.UTF8.GetString(b));
                    break;
                default:
                    d.SetData(k, Stream(b));
                    break;
            }
        }
        // Another program can hold the clipboard for a moment.
        for (var i = 0; i < 5; i++)
        {
            try
            {
                Clipboard.SetContent(d);
                Clipboard.Flush();
                own = Native.GetClipboardSequenceNumber();
                return;
            }
            catch (global::System.Runtime.InteropServices.COMException)
            {
                Thread.Sleep(20);
            }
        }
    }

    static async Task<JsonNode?> Read(string kind)
    {
        var d = Clipboard.GetContent();
        switch (kind)
        {
            case "text":
                return d.Contains(StandardDataFormats.Text) ? Chars.Plain(await d.GetTextAsync()) : null;
            case "picture":
                {
                    if (!d.Contains(StandardDataFormats.Bitmap)) return null;
                    var r = await d.GetBitmapAsync();
                    using var s = await r.OpenReadAsync();
                    return Convert.ToBase64String(await All(s));
                }
            case "text/html":
                return d.Contains(StandardDataFormats.Html) ? HtmlFormatHelper.GetStaticFragment(await d.GetHtmlFormatAsync()) : null;
            case "text/rtf":
                return d.Contains(StandardDataFormats.Rtf) ? await d.GetRtfAsync() : null;
            default:
                if (!d.Contains(kind)) return null;
                return await d.GetDataAsync(kind) switch { IRandomAccessStream s => Encoding.UTF8.GetString(await All(s)), string t => t, _ => null };
        }
    }

    static async Task<byte[]> All(IRandomAccessStream s)
    {
        s.Seek(0);
        var m = new MemoryStream();
        await global::System.IO.WindowsRuntimeStreamExtensions.AsStreamForRead(s).CopyToAsync(m);
        return m.ToArray();
    }
}
