using System.Text.Json;
using System.Text.Json.Nodes;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;

namespace Voffice;

/// <summary>The view of a document. The library draws it with Direct2D on a panel; here are the bars, the pointer, the
/// keyboard with its way to write any language, and the text for screen readers.</summary>
sealed partial class CanvasNode : Node
{
    /// <summary>Has the focus when the view takes no text.</summary>
    sealed partial class Host(CanvasNode node) : UserControl
    {
        protected override AutomationPeer OnCreateAutomationPeer() => new ReaderPeer(this, node);
    }

    /// <summary>A field that nobody sees, at the place of the caret. Windows writes into it, and its text goes to the library.</summary>
    sealed partial class Ink : TextBox
    {
        readonly CanvasNode node;
        public Ink(CanvasNode n)
        {
            node = n;
            DefaultStyleKey = typeof(TextBox);
        }
        protected override AutomationPeer OnCreateAutomationPeer() => new ReaderPeer(this, node);
    }

    Host host = null!;
    Grid grid = null!;
    SwapChainPanel panel = null!;
    Image? soft;
    ScrollBar right = null!, bottom = null!;
    Ink? ink;
    bool dirty, composing;
    static readonly bool Soft = Environment.GetEnvironmentVariable("VOFFICE_SOFT") == "1";
    static bool broken = Soft;

    public bool Writes => Flag("writes");

    protected override FrameworkElement Make()
    {
        panel = new SwapChainPanel();
        right = new ScrollBar { Orientation = Orientation.Vertical, HorizontalAlignment = HorizontalAlignment.Right, IndicatorMode = ScrollingIndicatorMode.MouseIndicator, IsTabStop = false, Visibility = Visibility.Collapsed };
        bottom = new ScrollBar { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Bottom, IndicatorMode = ScrollingIndicatorMode.MouseIndicator, IsTabStop = false, Visibility = Visibility.Collapsed };
        right.Scroll += (_, e) => Send("scroll", new JsonObject { ["y"] = e.NewValue });
        bottom.Scroll += (_, e) => Send("scroll", new JsonObject { ["x"] = e.NewValue });
        foreach (var b in new[] { right, bottom })
        {
            AutomationProperties.SetAccessibilityView(b, AccessibilityView.Raw);
            Look.Cursor(b, "default");
        }
        grid = new Grid();
        foreach (var e in new UIElement[] { panel, right, bottom }) grid.Children.Add(e);
        host = new Host(this) { Content = grid, IsTabStop = false, UseSystemFocusVisuals = false };
        panel.SizeChanged += (_, e) =>
        {
            Send("size", new JsonObject { ["w"] = e.NewSize.Width, ["h"] = e.NewSize.Height });
            Now();
        };
        host.Loaded += (_, _) => Redraw();
        host.Unloaded += (_, _) => Stop();
        Listen();
        return host;
    }

    /// <summary>The desk under the pages.</summary>
    protected override void Style()
    {
        var c = Look.Up(this, "show") ? Microsoft.UI.Colors.Black : Look.Up(this, "presenter") ? Look.Hex(0x1C1A18) : Look.Brush("desk").Color;
        // What lies under a view of Direct3D does not show through it, so the view draws the colour.
        Core.Event(Id, "desk", new JsonObject { ["to"] = (uint)(c.A << 24 | c.R << 16 | c.G << 8 | c.B) });
        Redraw();
    }

    // ------------------------------------------------------------ drawing

    public override void Redraw()
    {
        if (dirty || !Shown) return;
        dirty = true;
        CompositionTarget.Rendering += Frame;
    }

    void Frame(object? _, object e)
    {
        CompositionTarget.Rendering -= Frame;
        dirty = false;
        Now();
    }

    void Now()
    {
        if (!host.IsLoaded || panel.ActualWidth < 1 || panel.ActualHeight < 1 || host.XamlRoot is null) return;
        var k = host.XamlRoot.RasterizationScale;
        var t0 = Environment.TickCount64;
        using var end = new Slow(t0);
        if (!broken && Core.Show(Id, ((WinRT.IWinRTObject)panel).NativeObject.ThisPtr, k)) return;
        // No Direct3D here: a picture that the processor draws.
        broken = true;
        if (soft is null)
        {
            soft = new Image { Stretch = Stretch.Fill, IsHitTestVisible = false };
            grid.Children.Insert(1, soft);
        }
        soft.Source = Kinds.Source(Core.Canvas(Id, k));
    }

    readonly struct Slow(long from) : IDisposable
    {
        public void Dispose()
        {
            if (Environment.TickCount64 - from > 100) Log.Trace($"slow: {Environment.TickCount64 - from} ms for a frame");
        }
    }

    void Stop()
    {
        if (dirty) CompositionTarget.Rendering -= Frame;
        dirty = false;
        if (gliding) CompositionTarget.Rendering -= Glide;
        gliding = false;
        Core.Forget(Id);
    }

    public override void Gone()
    {
        if (Shown) Stop();
    }

    protected override void Set(string name)
    {
        switch (name)
        {
            case "bars":
                Bars();
                break;
            case "writes" when Writes && ink is null:
                MakeInk();
                break;
            case "focusable":
                host.IsTabStop = Flag("focusable") && !Writes;
                break;
            case "cursor":
                Look.Cursor(panel, Text("cursor"));
                break;
            case "a-label":
                AutomationProperties.SetName(host, Text("a-label") ?? "");
                if (ink is not null) AutomationProperties.SetName(ink, Text("a-label") ?? "");
                break;
            case "role" or "reads" or "a-lines" or "a-read-only" or "scrolls":
                break;
            default:
                Common(name);
                break;
        }
    }

    // ------------------------------------------------------------ scrolling

    (double At, double All, double Page) Bar(int i)
    {
        if (Raw("bars") is not { ValueKind: JsonValueKind.Array } b || b.GetArrayLength() <= i || b[i].ValueKind != JsonValueKind.Array) return (0, 0, 0);
        return (b[i][0].GetDouble(), b[i][1].GetDouble(), b[i][2].GetDouble());
    }

    void Bars()
    {
        void One(ScrollBar s, int i, bool never)
        {
            var (at, all, page) = Bar(i);
            var need = !never && all > page + 0.5;
            s.Visibility = need ? Visibility.Visible : Visibility.Collapsed;
            s.Maximum = Math.Max(0, all - page);
            s.ViewportSize = page;
            s.LargeChange = Math.Max(1, page - 40);
            s.SmallChange = 40;
            s.Value = at;
        }
        One(right, 1, Parent?.Text("v-policy") == "never");
        One(bottom, 0, Parent?.Text("h-policy") == "never");
        bottom.Margin = new Thickness(0, 0, right.Visibility == Visibility.Visible ? 14 : 0, 0);
    }

    double toX, toY;
    bool gliding;

    void ScrollBy(double dx, double dy, bool smooth)
    {
        var (x, allX, pageX) = Bar(0);
        var (y, allY, pageY) = Bar(1);
        if (!gliding) (toX, toY) = (x, y);
        toX = Math.Clamp(toX + dx, 0, Math.Max(0, allX - pageX));
        toY = Math.Clamp(toY + dy, 0, Math.Max(0, allY - pageY));
        if (!smooth || !Answers.Animations)
        {
            Send("scroll", new JsonObject { ["x"] = toX, ["y"] = toY });
            return;
        }
        if (gliding) return;
        gliding = true;
        CompositionTarget.Rendering += Glide;
    }

    void Glide(object? _, object e)
    {
        double x = Bar(0).At, y = Bar(1).At;
        double nx = x + (toX - x) * 0.34, ny = y + (toY - y) * 0.34;
        if (Math.Abs(toX - nx) < 1 && Math.Abs(toY - ny) < 1)
        {
            (nx, ny) = (toX, toY);
            CompositionTarget.Rendering -= Glide;
            gliding = false;
        }
        Send("scroll", new JsonObject { ["x"] = nx, ["y"] = ny });
    }

    // ------------------------------------------------------------ the pointer

    protected override void Inputs() { }

    bool touch;
    double pinch;

    void Listen()
    {
        panel.PointerPressed += (_, e) =>
        {
            touch = e.Pointer.PointerDeviceType == PointerDeviceType.Touch;
            // A finger scrolls; its tap comes below.
            if (touch) return;
            var p = e.GetCurrentPoint(panel);
            panel.CapturePointer(e.Pointer);
            Pointer.Press(this, p, e.KeyModifiers);
            e.Handled = true;
        };
        panel.PointerMoved += (_, e) =>
        {
            if (e.Pointer.PointerDeviceType == PointerDeviceType.Touch) return;
            var p = e.GetCurrentPoint(panel).Position;
            Send("move", Pointer.At(p, e.KeyModifiers));
        };
        // Only a finger moves the page itself. With this on for a mouse, WinUI would take the pointer away in the middle of a drag.
        panel.AddHandler(UIElement.PointerEnteredEvent, new PointerEventHandler((_, e) => panel.ManipulationMode = e.Pointer.PointerDeviceType == PointerDeviceType.Touch ? ManipulationModes.TranslateX | ManipulationModes.TranslateY | ManipulationModes.Scale | ManipulationModes.TranslateInertia : ManipulationModes.None), true);
        panel.PointerEntered += (_, e) => Send("enter-pointer", Pointer.At(e.GetCurrentPoint(panel).Position, e.KeyModifiers));
        panel.PointerExited += (_, _) => Send("leave");
        panel.PointerReleased += (_, e) =>
        {
            if (e.Pointer.PointerDeviceType == PointerDeviceType.Touch) return;
            Send("release", Pointer.At(e.GetCurrentPoint(panel).Position, e.KeyModifiers));
            panel.ReleasePointerCapture(e.Pointer);
            // WinUI gives the focus to another control when the one under the pointer cannot have it.
            if (Link.Wants == this && !HasFocus) panel.DispatcherQueue.TryEnqueue(Focus);
        };
        panel.PointerCaptureLost += (_, e) =>
        {
            if (e.Pointer.PointerDeviceType != PointerDeviceType.Touch) Send("release", Pointer.At(e.GetCurrentPoint(panel).Position, e.KeyModifiers));
        };
        panel.Tapped += (_, e) =>
        {
            if (e.PointerDeviceType == PointerDeviceType.Touch) Tap(e.GetPosition(panel), 1, 1);
        };
        panel.DoubleTapped += (_, e) =>
        {
            if (e.PointerDeviceType == PointerDeviceType.Touch) Tap(e.GetPosition(panel), 1, 2);
        };
        panel.RightTapped += (_, e) =>
        {
            if (e.PointerDeviceType == PointerDeviceType.Touch) Tap(e.GetPosition(panel), 3, 1);
        };
        panel.ManipulationStarted += (_, _) => pinch = 1;
        panel.ManipulationDelta += (_, e) =>
        {
            if (!touch) return;
            if (Math.Abs(e.Delta.Scale - 1) > 0.0001)
            {
                var first = Math.Abs(pinch - 1) < 1e-9;
                pinch *= e.Delta.Scale;
                Send("zoom", new JsonObject { ["scale"] = pinch, ["x"] = e.Position.X, ["y"] = e.Position.Y, ["first"] = first });
            }
            ScrollBy(-e.Delta.Translation.X, -e.Delta.Translation.Y, false);
        };
        panel.PointerWheelChanged += (_, e) =>
        {
            var p = e.GetCurrentPoint(panel);
            double d = p.Properties.MouseWheelDelta;
            // A wheel turns in whole steps; a touchpad gives small ones.
            var fine = d % 120 != 0;
            var side = p.Properties.IsHorizontalMouseWheel;
            var shift = e.KeyModifiers.HasFlag(global::Windows.System.VirtualKeyModifiers.Shift);
            double dx = side ? d : shift ? -d : 0, dy = side || shift ? 0 : -d;
            var v = Pointer.At(p.Position, e.KeyModifiers);
            (v["dx"], v["dy"], v["fine"]) = (fine ? dx : dx / 120, fine ? dy : dy / 120, fine);
            e.Handled = true;
            if (Send("wheel", v)) return;
            var step = fine ? 1 : Answers.WheelStep / 120.0;
            ScrollBy(dx * step, dy * step, !fine);
        };
    }

    void Tap(global::Windows.Foundation.Point p, int button, int clicks)
    {
        var v = Pointer.At(p, 0);
        (v["button"], v["clicks"]) = (button, clicks);
        Send("press", v);
        Send("release", Pointer.At(p, 0));
    }

    // ------------------------------------------------------------ the keyboard

    void MakeInk()
    {
        host.IsTabStop = false;
        ink = new Ink(this) { Opacity = 0.01, HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Top, Width = 24, MinWidth = 0, MinHeight = 0, Height = 24, Padding = new Thickness(0), BorderThickness = new Thickness(0), IsSpellCheckEnabled = false, IsTextPredictionEnabled = false, AcceptsReturn = false, ContextFlyout = null, UseSystemFocusVisuals = false };
        AutomationProperties.SetName(ink, Text("a-label") ?? "");
        ink.TextCompositionStarted += (_, _) =>
        {
            Log.Trace("ink composition");
            composing = true;
        };
        ink.TextCompositionChanged += (_, _) => Later();
        ink.TextCompositionEnded += (_, _) =>
        {
            composing = false;
            Later();
        };
        ink.TextChanged += (_, _) => Written();
        ink.LostFocus += (_, _) => Empty();
        ink.AddHandler(UIElement.CharacterReceivedEvent, new TypedEventHandler<UIElement, CharacterReceivedRoutedEventArgs>((_, e) => Letter(e.Character)), true);
        grid.Children.Insert(0, ink);
        void Later() => ink.DispatcherQueue.TryEnqueue(Written);
    }

    /// <summary>The text of the field that the library has already. The field keeps its text, because input methods look back at it.</summary>
    string held = "", before = "";
    /// <summary>Letters of keys that the field did not write yet.</summary>
    readonly List<Waits> waiting = [];
    sealed class Waits(char c) { public readonly char C = c; }
    int given;
    long gave;

    void Written()
    {
        if (ink is null) return;
        var t = ink.Text;
        var same = 0;
        while (same < t.Length && same < held.Length && t[same] == held[same]) same++;
        var add = t[same..];
        if (composing)
        {
            if (add != before) Send("preedit", new JsonObject { ["text"] = before = add });
            return;
        }
        foreach (var c in add)
            if (waiting.FirstOrDefault(w => w.C == c) is { } w) waiting.Remove(w);
        (before, held) = ("", t);
        // Letters that went on their own way are not new.
        var skip = Math.Min(given, add.Length);
        given -= skip;
        add = Chars.Plain(add[skip..]);
        if (add.Length > 0) Commit(add);
    }

    void Commit(string t)
    {
        Log.Trace($"text '{t}'");
        Send("commit", new JsonObject { ["text"] = t });
    }

    /// <summary>A key gave a letter. The field writes it a moment later; when it does not, the letter goes to the library on its own.</summary>
    void Letter(char c)
    {
        if (c < ' ' || c == 127 || ink is null) return;
        if (Environment.TickCount64 - gave > 300) given = 0;
        if (held.Length > 400 && !composing) Empty();
        var letter = new Waits(c);
        typing = this;
        waiting.Add(letter);
        var wait = ink.DispatcherQueue.CreateTimer();
        wait.Interval = TimeSpan.FromMilliseconds(60);
        wait.IsRepeating = false;
        wait.Tick += (_, _) =>
        {
            if (!waiting.Remove(letter) || composing) return;
            Log.Trace("the field did not write");
            given++;
            gave = Environment.TickCount64;
            Commit(c.ToString());
        };
        wait.Start();
    }

    /// <summary>
    /// Gives all letters that were typed until now to the library. A key or a click after them must not come first, also when the
    /// program was busy and all of them came at once.
    /// </summary>
    public static void FlushAll() => typing?.Flush();
    static CanvasNode? typing;

    void Flush()
    {
        if (ink is null || composing) return;
        Written();
        if (waiting.Count == 0) return;
        var t = string.Concat(waiting.Select(w => w.C));
        waiting.Clear();
        if (Environment.TickCount64 - gave > 300) given = 0;
        given += t.Length;
        gave = Environment.TickCount64;
        Commit(t);
    }

    void Empty()
    {
        Flush();
        if (Environment.TickCount64 - gave > 300) given = 0;
        (held, before, composing) = ("", "", false);
        if (ink is not null && ink.Text.Length > 0) ink.Text = "";
    }

    public override Control? Keys => (Control?)ink ?? host;
    public override void Focus()
    {
        // A menu that is open over the view keeps the focus. It gives it back when it closes.
        if (host.XamlRoot is { } r && VisualTreeHelper.GetOpenPopupsForXamlRoot(r).Any(p => p.Child is not ToolTip)) return;
        base.Focus();
    }
    public bool HasFocus => (Keys?.FocusState ?? FocusState.Unfocused) != FocusState.Unfocused;

    public override void Call(string name, JsonElement v)
    {
        switch (name)
        {
            case "caret" when ink is not null:
                {
                    var r = v.GetProperty("v");
                    double x = r[0].GetDouble(), y = r[1].GetDouble();
                    // It stays in the view, so that the window does not scroll to it.
                    ink.Margin = new Thickness(Math.Clamp(x, 0, Math.Max(0, panel.ActualWidth - 30)), Math.Clamp(y, 0, Math.Max(0, panel.ActualHeight - 30)), 0, 0);
                    ink.Height = Math.Clamp(r[3].GetDouble(), 10, 60);
                    break;
                }
            case "im-reset" when ink is not null:
                Empty();
                break;
            case "read":
                ReaderPeer.Changed(this);
                break;
            case "scroll":
                {
                    var o = new JsonObject { [v.GetProperty("h").GetBoolean() ? "x" : "y"] = v.GetProperty("to").GetDouble() };
                    Send("scroll", o);
                    break;
                }
        }
    }

    /// <summary>The caret of the library on the screen, for screen readers.</summary>
    public global::Windows.Foundation.Rect Caret => ink is null ? default : new(ink.Margin.Left, ink.Margin.Top, 2, ink.Height);
}
