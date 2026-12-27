using System.Text.Json;
using System.Text.Json.Nodes;
using Microsoft.UI;
using Microsoft.UI.Input;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.Graphics;

namespace Voffice;

/// <summary>A window of Voffice: Mica, a title bar with controls in it, and a layer for dialogs.</summary>
sealed class WindowNode : Node
{
    public static readonly List<WindowNode> Open = [];
    public Window Win { get; private set; } = null!;
    Grid root = null!;
    Border body = null!, extra = null!;
    readonly List<DialogBase> dialogs = [];
    bool closing;

    protected override FrameworkElement Make()
    {
        body = new Border();
        extra = new Border();
        root = new Grid { Background = new SolidColorBrush(Colors.Transparent) };
        root.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        root.RowDefinitions.Add(new RowDefinition());
        Grid.SetRow(body, 1);
        root.Children.Add(extra);
        root.Children.Add(body);
        return root;
    }

    public nint Handle => WinRT.Interop.WindowNative.GetWindowHandle(Win);
    public double Scale => root.XamlRoot?.RasterizationScale ?? Native.GetDpiForWindow(Handle) / 96.0;

    void Create()
    {
        _ = El;
        Win = new Window { ExtendsContentIntoTitleBar = true, Title = Text("title") ?? "Voffice", Content = root };
        if (Microsoft.UI.Composition.SystemBackdrops.MicaController.IsSupported()) Win.SystemBackdrop = new MicaBackdrop();
        else root.Background = Look.Brush("paper");
        var a = Win.AppWindow;
        a.SetIcon(Path.Combine(AppContext.BaseDirectory, "Voffice.ico"));
        a.TitleBar.PreferredHeightOption = TitleBarHeightOption.Tall;
        Theme();
        var k = Native.GetDpiForWindow(Handle) / 96.0;
        if (a.Presenter is OverlappedPresenter p)
        {
            p.PreferredMinimumWidth = (int)(Math.Max(320, Num("width-request")) * k);
            p.PreferredMinimumHeight = (int)(Math.Max(300, Num("height-request")) * k);
            p.IsResizable = Flag("resizable", true);
        }
        var room = DisplayArea.GetFromWindowId(a.Id, DisplayAreaFallback.Nearest).WorkArea;
        int w = Math.Min((int)(Num("default-width", 1000) * k), room.Width), h = Math.Min((int)(Num("default-height", 700) * k), room.Height);
        // A new window comes a little to the side of the last one.
        var at = Open.Count > 0 ? Open[^1].Win.AppWindow.Position : new PointInt32(room.X + (room.Width - w) / 2 - 32, room.Y + (room.Height - h) / 2 - 32);
        a.MoveAndResize(new RectInt32(Math.Clamp(at.X + 32, room.X, Math.Max(room.X, room.X + room.Width - w)), Math.Clamp(at.Y + 32, room.Y, Math.Max(room.Y, room.Y + room.Height - h)), w, h));
        a.Closing += (_, e) =>
        {
            if (closing) return;
            // The library asks first when there is work that is not saved.
            e.Cancel = true;
            root.DispatcherQueue.TryEnqueue(() => Send("close"));
        };
        Win.Activated += (_, e) =>
        {
            if (e.WindowActivationState != WindowActivationState.Deactivated) Send("window-active");
        };
        root.SizeChanged += (_, e) => Send("size", new JsonObject { ["w"] = e.NewSize.Width, ["h"] = e.NewSize.Height });
        root.Loaded += (_, _) =>
        {
            Tell();
            root.XamlRoot.Changed += (_, _) => Tell();
        };
        Keyboard.Listen(this, root);
        a.Changed += (_, e) =>
        {
            if (e.DidPresenterChange) Inset();
            if (e.DidSizeChange || e.DidPresenterChange) Header()?.Regions();
        };
    }

    double told;
    void Tell()
    {
        if (root.XamlRoot is null || Math.Abs(told - root.XamlRoot.RasterizationScale) < 0.001) return;
        told = root.XamlRoot.RasterizationScale;
        Send("scale", new JsonObject { ["to"] = told });
        Inset();
    }

    /// <summary>The bar at the top of the window that has the buttons of the window beside it.</summary>
    HeaderNode? Header() => headers.LastOrDefault(h => h.Shown && h.El.IsLoaded);
    readonly List<HeaderNode> headers = [];
    public void Add(HeaderNode h)
    {
        if (!headers.Contains(h)) headers.Add(h);
        Inset();
    }
    public void Remove(HeaderNode h) => headers.Remove(h);
    public double Right => Win is null || Win.AppWindow.Presenter.Kind == AppWindowPresenterKind.FullScreen ? 0 : Win.AppWindow.TitleBar.RightInset / Scale;
    void Inset()
    {
        foreach (var h in headers) h.Inset();
    }

    public void Theme()
    {
        if (Win is null) return;
        root.RequestedTheme = Look.Dark ? ElementTheme.Dark : ElementTheme.Light;
        var t = Win.AppWindow.TitleBar;
        t.ButtonBackgroundColor = t.ButtonInactiveBackgroundColor = Colors.Transparent;
        t.ButtonForegroundColor = Look.Hex(Look.Dark ? 0xEDEAE3u : 0x1A1917u);
        t.ButtonInactiveForegroundColor = Look.Hex(Look.Dark ? 0x85807Au : 0x8C877Du);
        t.ButtonHoverBackgroundColor = Look.Hex(Look.Dark ? 0xFFFFFFu : 0x000000u, 20);
        t.ButtonHoverForegroundColor = t.ButtonForegroundColor;
        t.ButtonPressedBackgroundColor = Look.Hex(Look.Dark ? 0xFFFFFFu : 0x000000u, 32);
        t.ButtonPressedForegroundColor = t.ButtonForegroundColor;
        Native.Dark(Handle, Look.Dark);
    }

    protected override void Set(string name)
    {
        switch (name)
        {
            case "title":
                if (Win is not null) Win.Title = Text("title") ?? "Voffice";
                break;
            case "fullscreen":
                Full();
                break;
            case "default-width" or "default-height" or "shown" or "destroyed" or "in-app" or "over" or "typing-to" or "break" or "scale" or "modal" or "decorated" or "resizable" or "screen" or "width-request" or "height-request":
                break;
            default:
                Common(name);
                break;
        }
    }

    protected override void Style()
    {
        base.Style();
        if (Has("show") || Has("presenter")) root.Background = new SolidColorBrush(Has("show") ? Colors.Black : Look.Hex(0x1C1A18));
        root.BorderBrush = Look.Brush("red");
        root.BorderThickness = new Thickness(Has("drop-here") ? 3 : 0);
    }

    protected override void Layout() { }

    void Full()
    {
        if (Win is null) return;
        var a = Win.AppWindow;
        if (Flag("fullscreen"))
        {
            if (Text("screen") is { } id && Answers.Screen(id) is { } d) a.Move(new PointInt32(d.WorkArea.X + 40, d.WorkArea.Y + 40));
            if (a.Presenter.Kind != AppWindowPresenterKind.FullScreen) a.SetPresenter(AppWindowPresenterKind.FullScreen);
        }
        else if (a.Presenter.Kind == AppWindowPresenterKind.FullScreen) a.SetPresenter(AppWindowPresenterKind.Overlapped);
        Inset();
    }

    protected override void Place()
    {
        Put(body, Kid("child"));
        Put(extra, Kid("titlebar"));
        var want = KidsAt("dialog").Cast<DialogBase>().ToList();
        foreach (var d in dialogs.Where(d => !want.Contains(d)).ToArray())
        {
            root.Children.Remove(d.El);
            dialogs.Remove(d);
            // The control that had the focus before gets it again.
            d.Back();
        }
        foreach (var d in want.Where(d => !dialogs.Contains(d)))
        {
            dialogs.Add(d);
            d.Before = root.XamlRoot is null ? null : FocusManager.GetFocusedElement(root.XamlRoot) as Control;
            Grid.SetRowSpan(d.El, 2);
            root.Children.Add(d.El);
            d.Came();
        }
        body.IsHitTestVisible = extra.IsHitTestVisible = dialogs.Count == 0;
    }

    /// <summary>The dialog on top, which keeps the focus.</summary>
    public DialogBase? Top => dialogs.LastOrDefault();

    public override void Call(string name, JsonElement v)
    {
        switch (name)
        {
            case "present":
                if (Win is null)
                {
                    Create();
                    Open.Add(this);
                    Full();
                }
                Win!.Activate();
                Native.SetForegroundWindow(Handle);
                break;
            case "destroy" when Win is not null:
                closing = true;
                Open.Remove(this);
                Win.Close();
                break;
        }
    }
}

/// <summary>The bar at the top: buttons at both ends, the name in the middle, and room for the buttons of the window.</summary>
sealed class HeaderNode : Node
{
    Grid grid = null!;
    BoxPanel start = null!, end = null!;
    Border title = null!;
    ColumnDefinition gap = null!;

    protected override FrameworkElement Make()
    {
        (start, end) = (new BoxPanel { Gap = 4 }, new BoxPanel { Gap = 4 });
        title = new Border { VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(8, 0, 8, 0) };
        gap = new ColumnDefinition { Width = new GridLength(0) };
        grid = new Grid { Height = 48, Padding = new Thickness(8, 0, 8, 0), Background = new SolidColorBrush(Colors.Transparent) };
        foreach (var c in new[] { new ColumnDefinition { Width = GridLength.Auto }, new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) }, new ColumnDefinition { Width = GridLength.Auto }, gap }) grid.ColumnDefinitions.Add(c);
        Grid.SetColumn(title, 1);
        Grid.SetColumn(end, 2);
        foreach (var e in new FrameworkElement[] { start, title, end }) grid.Children.Add(e);
        start.VerticalAlignment = end.VerticalAlignment = VerticalAlignment.Center;
        grid.Loaded += (_, _) =>
        {
            if (Dialog() is not null) return;
            Window()?.Add(this);
            Regions();
        };
        grid.Unloaded += (_, _) => Window()?.Remove(this);
        grid.LayoutUpdated += (_, _) => Regions();
        return grid;
    }

    WindowNode? Window()
    {
        for (Node? n = this; n is not null; n = n.Parent)
            if (n is WindowNode w) return w;
        return null;
    }

    /// <summary>The dialog that this bar belongs to: then it has the way out of the dialog, and no buttons of the window.</summary>
    DialogBase? Dialog()
    {
        for (Node? n = this; n is not null; n = n.Parent)
            if (n is DialogBase d) return d;
        return null;
    }

    void Close()
    {
        if (Dialog() is not { } d) return;
        if (Kid("title") is null) title.Child = new TextBlock { Text = d.Text("title") ?? "", FontWeight = new global::Windows.UI.Text.FontWeight(600), HorizontalAlignment = HorizontalAlignment.Center, TextTrimming = TextTrimming.CharacterEllipsis };
        if (!Flag("end-buttons", true)) return;
        gap.Width = new GridLength(36);
        if (grid.Children.Count > 3) return;
        var x = d.CloseButton();
        Grid.SetColumn(x, 3);
        grid.Children.Add(x);
    }

    public void Inset() => gap.Width = new GridLength(Flag("end-buttons", true) && Window() is { } w ? w.Right : 0);

    string last = "";

    /// <summary>Tells Windows where the window moves with the pointer, and where controls are.</summary>
    public void Regions()
    {
        if (Dialog() is not null || Window() is not { Win: { } win } w || !grid.IsLoaded || w.Top is not null) return;
        var k = grid.XamlRoot.RasterizationScale;
        RectInt32 Of(FrameworkElement e)
        {
            var r = e.TransformToVisual(null).TransformBounds(new global::Windows.Foundation.Rect(0, 0, e.ActualWidth, e.ActualHeight));
            return new RectInt32((int)(r.X * k), (int)(r.Y * k), (int)(r.Width * k), (int)(r.Height * k));
        }
        var free = new List<RectInt32>();
        foreach (var h in w.El.IsLoaded ? AllHeaders(w) : [])
            foreach (var n in h.Kids.Where(x => x.It.Shown && x.It is not TitleNode && x.It.Visible))
                if (n.It.El.IsLoaded) free.Add(Of(n.It.El is Panel or Border && n.It.Kid("child") is { Shown: true } c ? c.El : n.It.El));
        foreach (var h in AllHeaders(w))
            if (h.back is { Visibility: Visibility.Visible, IsLoaded: true } b) free.Add(Of(b));
        var now = string.Join(';', free.Select(r => $"{r.X},{r.Y},{r.Width},{r.Height}")) + "|" + win.AppWindow.Size.Width;
        if (now == last) return;
        last = now;
        var src = InputNonClientPointerSource.GetForWindowId(win.AppWindow.Id);
        src.SetRegionRects(NonClientRegionKind.Caption, [new RectInt32(0, 0, win.AppWindow.Size.Width, (int)(48 * k))]);
        src.SetRegionRects(NonClientRegionKind.Passthrough, [.. free]);
    }

    static IEnumerable<HeaderNode> AllHeaders(WindowNode w) => Link.All.OfType<HeaderNode>().Where(h => h.Shown && h.El.IsLoaded && h.Dialog() is null && h.Window() == w);

    Button? back;

    /// <summary>In a narrow window the content has a way back to the sections.</summary>
    public void Way()
    {
        if (!Shown) return;
        Node? page = this;
        while (page is not null and not WindowNode && page.Parent is not NavigationNode) page = page.Parent;
        var need = page?.Parent is NavigationNode n && n.Flag("collapsed") && n.Kid("child") == page;
        if (need && back is null)
        {
            back = new Button { Content = Icons.Make("go-previous-symbolic", 14), Style = Look.Own<Style>("FlatButton"), VerticalAlignment = VerticalAlignment.Center, HorizontalAlignment = HorizontalAlignment.Left };
            AutomationProperties.SetName(back, "Back to the sections");
            ToolTipService.SetToolTip(back, "Back to the sections");
            back.Click += (_, _) =>
            {
                for (Node? p = this; p is not null; p = p.Parent)
                    if (p is NavigationNode v) v.Send("back");
            };
        }
        if (back is null) return;
        back.Visibility = need ? Visibility.Visible : Visibility.Collapsed;
        if (!start.Children.Contains(back)) start.Children.Insert(0, back);
    }

    protected override void Set(string name)
    {
        if (name == "end-buttons") Inset();
        else if (name != "start-buttons") Common(name);
    }

    protected override void Place()
    {
        Fill(start, KidsAt("start").Select(k => k.El));
        Fill(end, KidsAt("end").Reverse().Select(k => k.El));
        Put(title, Kid("title"));
        Way();
        Close();
    }

    public override void PartChanged(Node part)
    {
        if (!Shown) return;
        start.InvalidateMeasure();
        end.InvalidateMeasure();
    }
}

/// <summary>The name of the file, with its folder under it.</summary>
sealed class TitleNode : Node
{
    TextBlock title = null!, folder = null!;

    protected override FrameworkElement Make()
    {
        title = new TextBlock { FontSize = 13, FontWeight = new global::Windows.UI.Text.FontWeight(600), TextTrimming = TextTrimming.CharacterEllipsis, TextAlignment = TextAlignment.Center };
        folder = new TextBlock { FontSize = 11, TextTrimming = TextTrimming.CharacterEllipsis, TextAlignment = TextAlignment.Center, Visibility = Visibility.Collapsed };
        var p = new StackPanel { VerticalAlignment = VerticalAlignment.Center };
        p.Children.Add(title);
        p.Children.Add(folder);
        return p;
    }

    protected override void Style()
    {
        title.Foreground = Look.Brush("ink");
        folder.Foreground = Look.Brush("ink2");
    }

    protected override void Set(string name)
    {
        if (name == "title") title.Text = Text("title") ?? "";
        else if (name == "subtitle") (folder.Text, folder.Visibility) = (Text("subtitle") ?? "", string.IsNullOrEmpty(Text("subtitle")) ? Visibility.Collapsed : Visibility.Visible);
        else Common(name);
    }
}

/// <summary>Bars over and under the content.</summary>
sealed class BarsNode : Node
{
    BoxPanel all = null!;
    Border body = null!;

    protected override FrameworkElement Make()
    {
        body = new Border();
        all = new BoxPanel { Down = true };
        all.Grows = e => ReferenceEquals(e, body);
        all.Least = e => ReferenceEquals(e, body) ? 40 : double.PositiveInfinity;
        return new Border { Child = all };
    }

    public override bool Grows(bool across) => Visible;

    protected override void Set(string name)
    {
        if (name != "style") Common(name);
    }

    protected override void Place()
    {
        Put(body, Kid("child"));
        Fill(all, KidsAt("top").Select(k => (UIElement)k.El).Append(body).Concat(KidsAt("bottom").Reverse().Select(k => k.El)));
    }

    public override void PartChanged(Node part)
    {
        if (Shown) all.InvalidateMeasure();
    }
}

/// <summary>A side beside the document.</summary>
sealed class SideNode : Node
{
    SidePanel panel = null!;
    Border body = null!, side = null!;
    Grid dim = null!;

    protected override FrameworkElement Make()
    {
        (body, side) = (new Border(), new Border());
        dim = new Grid { Background = Look.System("SmokeFillColorDefaultBrush", body) };
        dim.Tapped += (_, _) => Send("side", new JsonObject { ["on"] = false });
        panel = new SidePanel();
        foreach (var e in new UIElement[] { body, dim, side }) panel.Children.Add(e);
        return panel;
    }

    public override bool Grows(bool across) => Visible;

    protected override void Style()
    {
        (side.BorderBrush, side.BorderThickness) = (Look.Brush("rule"), new Thickness(0, 0, 1, 0));
        side.Background = Flag("collapsed") ? Look.Brush("card") : null;
    }

    protected override void Set(string name)
    {
        switch (name)
        {
            case "side-part":
                panel.Part = Num(name, 0.25);
                break;
            case "side-min":
                panel.LeastSide = Num(name, 180);
                break;
            case "side-max":
                panel.MostSide = Num(name, 280);
                break;
            case "side-shown" or "collapsed":
                Turn();
                break;
            default:
                Common(name);
                return;
        }
        panel.InvalidateMeasure();
    }

    void Turn()
    {
        panel.Open = Flag("side-shown", true) && Kid("side") is not null;
        panel.Over = Flag("collapsed");
        side.Visibility = panel.Open ? Visibility.Visible : Visibility.Collapsed;
        dim.Visibility = panel.Open && panel.Over ? Visibility.Visible : Visibility.Collapsed;
        Style();
        panel.InvalidateMeasure();
    }

    protected override void Place()
    {
        Put(body, Kid("child"));
        Put(side, Kid("side"));
        Turn();
    }
}

/// <summary>The sections of the start window beside their content. A narrow window shows one of the two.</summary>
sealed class NavigationNode : Node
{
    SidePanel panel = null!;
    Border body = null!, side = null!;

    protected override FrameworkElement Make()
    {
        (body, side) = (new Border(), new Border());
        panel = new SidePanel { Part = 0.25 };
        foreach (var e in new UIElement[] { body, new Border { Visibility = Visibility.Collapsed }, side }) panel.Children.Add(e);
        return panel;
    }

    protected override void Set(string name)
    {
        switch (name)
        {
            case "side-min":
                panel.LeastSide = Num(name, 180);
                break;
            case "side-max":
                panel.MostSide = Num(name, 280);
                break;
            case "side-part":
                panel.Part = Num(name, 0.25);
                break;
            case "collapsed" or "content-shown":
                Turn();
                break;
            default:
                Common(name);
                return;
        }
        panel.InvalidateMeasure();
    }

    void Turn()
    {
        var one = Flag("collapsed");
        var content = Flag("content-shown", true);
        panel.Open = !one;
        side.Visibility = !one || !content ? Visibility.Visible : Visibility.Collapsed;
        body.Visibility = !one || content ? Visibility.Visible : Visibility.Collapsed;
        // On its own the side has the whole window.
        panel.Whole = one && !content;
        foreach (var h in Link.All.OfType<HeaderNode>()) h.Way();
        panel.InvalidateMeasure();
    }

    protected override void Place()
    {
        Put(body, Kid("child"));
        Put(side, Kid("side"));
        Turn();
    }
}

/// <summary>A line of news over the document, with one button.</summary>
sealed class BannerNode : Node
{
    InfoBar bar = null!;
    Button button = null!;

    protected override FrameworkElement Make()
    {
        button = new Button();
        button.Click += (_, _) => Send("click");
        return bar = new InfoBar { IsClosable = false, Severity = InfoBarSeverity.Informational, CornerRadius = new CornerRadius(0), IsOpen = false };
    }

    protected override void Set(string name)
    {
        switch (name)
        {
            case "title":
                bar.Message = Text("title") ?? "";
                break;
            case "button":
                button.Content = Text("button");
                bar.ActionButton = Text("button") is null ? null : button;
                break;
            case "revealed":
                bar.IsOpen = Flag("revealed");
                break;
            default:
                Common(name);
                break;
        }
    }
}

/// <summary>A page that says what is here when there is nothing else.</summary>
sealed class StatusNode : Node
{
    Border sign = null!, extra = null!;
    TextBlock title = null!, words = null!;

    protected override FrameworkElement Make()
    {
        sign = new Border { HorizontalAlignment = HorizontalAlignment.Center };
        title = new TextBlock { FontFamily = Look.Mono, FontSize = 22, FontWeight = new global::Windows.UI.Text.FontWeight(600), TextAlignment = TextAlignment.Center, TextWrapping = TextWrapping.Wrap };
        AutomationProperties.SetHeadingLevel(title, AutomationHeadingLevel.Level1);
        words = new TextBlock { FontFamily = Look.Words, FontSize = 14, TextAlignment = TextAlignment.Center, TextWrapping = TextWrapping.Wrap, MaxWidth = 460 };
        extra = new Border { HorizontalAlignment = HorizontalAlignment.Center };
        var p = new StackPanel { Spacing = 14, VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(24) };
        foreach (var e in new FrameworkElement[] { sign, title, words, extra }) p.Children.Add(e);
        return new ScrollViewer { Content = p, VerticalScrollBarVisibility = ScrollBarVisibility.Auto };
    }

    protected override void Style()
    {
        title.Foreground = Look.Brush("ink");
        words.Foreground = Look.Brush("ink2");
    }

    protected override void Set(string name)
    {
        switch (name)
        {
            case "title":
                title.Text = Text("title") ?? "";
                break;
            case "description":
                words.Text = Text("description") ?? "";
                break;
            case "icon":
                sign.Child = Icons.Make(Text("icon"), 64);
                break;
            case "picture" when Raw("picture") is { ValueKind: JsonValueKind.Object } v:
                sign.Child = new Image { Source = Kinds.Source(Core.Picture(v.GetProperty("t").GetUInt64())), MaxHeight = 128 };
                break;
            default:
                Common(name);
                break;
        }
    }

    protected override void Place() => Put(extra, Kid("child"));
}
