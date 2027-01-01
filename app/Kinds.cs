using System.Text.Json;
using System.Text.Json.Nodes;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Documents;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.UI.Text;

namespace Voffice;

static class Kinds
{
    public static Node Make(ulong id, string kind, JsonElement props)
    {
        Node n = kind switch
        {
            "Box" => new BoxNode { Id = id, Class = kind },
            "Button" => new ButtonNode { Id = id, Class = kind },
            "ToggleButton" => new ToggleNode { Id = id, Class = kind },
            "CheckButton" => new CheckNode { Id = id, Class = kind },
            "MenuButton" or "SplitButton" => new MenuNode { Id = id, Class = kind },
            "Label" => new LabelNode { Id = id, Class = kind },
            "Image" or "Picture" => new ImageNode { Id = id, Class = kind },
            "DrawingArea" => new DrawingNode { Id = id, Class = kind },
            // The letters of a field that hides them.
            "Entry" when props.TryGetProperty("shows-text", out var shows) && shows.ValueKind == JsonValueKind.False => new PasswordNode { Id = id, Class = kind },
            "Entry" or "SearchEntry" => new EntryNode { Id = id, Class = kind },
            "PasswordEntry" => new PasswordNode { Id = id, Class = kind },
            "TextView" => new TextNode { Id = id, Class = kind },
            "Fixed" => new FixedNode { Id = id, Class = kind },
            "PickList" => new PickNode { Id = id, Class = kind },
            "Scale" => new SliderNode { Id = id, Class = kind },
            "ProgressBar" => new ProgressNode { Id = id, Class = kind },
            "Frame" => new FrameNode { Id = id, Class = kind },
            "DropDown" => new ChoiceNode { Id = id, Class = kind },
            "FontBox" => new FontNode { Id = id, Class = kind },
            "ScrolledWindow" => new ScrollNode { Id = id, Class = kind },
            "ListBox" => new ListNode { Id = id, Class = kind },
            "FlowBox" => new FlowNode { Id = id, Class = kind },
            "Grid" => new GridNode { Id = id, Class = kind },
            "Overlay" => new OverNode { Id = id, Class = kind },
            "Stack" => new StackNode { Id = id, Class = kind },
            "StackSwitcher" => new SwitcherNode { Id = id, Class = kind },
            "Paned" => new PanedNode { Id = id, Class = kind },
            "Popover" or "PopoverMenu" => new PopNode { Id = id, Class = kind },
            "Revealer" => new RevealNode { Id = id, Class = kind },
            "Separator" => new LineNode { Id = id, Class = kind },
            "Spinner" => new SpinnerNode { Id = id, Class = kind },
            "CenterBox" => new CenterNode { Id = id, Class = kind },
            "Clamp" or "BreakpointBin" => new ClampNode { Id = id, Class = kind },
            "ButtonContent" => new ButtonContentNode { Id = id, Class = kind },
            "Canvas" => new CanvasNode { Id = id, Class = kind },
            "Window" or "ApplicationWindow" => new WindowNode { Id = id, Class = kind },
            "HeaderBar" => new HeaderNode { Id = id, Class = kind },
            "WindowTitle" => new TitleNode { Id = id, Class = kind },
            "ToolbarView" => new BarsNode { Id = id, Class = kind },
            "OverlaySplitView" => new SideNode { Id = id, Class = kind },
            "NavigationSplitView" => new NavigationNode { Id = id, Class = kind },
            "Banner" => new BannerNode { Id = id, Class = kind },
            "StatusPage" => new StatusNode { Id = id, Class = kind },
            "PreferencesPage" => new PageNode { Id = id, Class = kind },
            "PreferencesGroup" => new GroupNode { Id = id, Class = kind },
            "ActionRow" or "PreferencesRow" => new RowNode { Id = id, Class = kind },
            "SwitchRow" => new SwitchNode { Id = id, Class = kind },
            "ComboRow" => new ComboNode { Id = id, Class = kind },
            "SpinRow" => new SpinNode { Id = id, Class = kind },
            "EntryRow" or "PasswordEntryRow" => new EntryRowNode { Id = id, Class = kind },
            "ExpanderRow" => new ExpanderNode { Id = id, Class = kind },
            "Dialog" => new DialogNode { Id = id, Class = kind },
            "AlertDialog" => new AlertNode { Id = id, Class = kind },
            "PreferencesDialog" => new PreferencesNode { Id = id, Class = kind },
            "AboutDialog" => new AboutNode { Id = id, Class = kind },
            // A row of a list, a page, a frame, an answer, and objects that nobody sees.
            _ => new OneNode { Id = id, Class = kind },
        };
        n.Begin(props);
        return n;
    }

    public static ImageSource? Source(Core.Pixels? p)
    {
        if (p is null) return null;
        var b = new WriteableBitmap(p.W, p.H);
        using (var s = global::System.Runtime.InteropServices.WindowsRuntime.WindowsRuntimeBufferExtensions.AsStream(b.PixelBuffer)) s.Write(p.Data);
        b.Invalidate();
        return b;
    }
}

/// <summary>A border around one part: a row, a frame, a page.</summary>
class OneNode : Node
{
    protected override FrameworkElement Make() => new Border();
    protected override void Place() => Put((Border)El0, Kid("child"));
}

sealed class BoxNode : Node
{
    BoxPanel panel = null!;

    protected override FrameworkElement Make()
    {
        panel = new BoxPanel();
        panel.Grows = e => Kids.Any(k => k.It.Shown && ReferenceEquals(k.It.El, e) && k.It.Grows(!panel.Down));
        panel.Least = e => Kids.Where(k => k.It.Shown && ReferenceEquals(k.It.El, e)).Select(k => Least(k.It, panel.Down)).FirstOrDefault(double.PositiveInfinity);
        return new Border { Child = panel };
    }

    /// <summary>How short a part can be along a row or a column.</summary>
    public static double Least(Node n, bool down)
    {
        var asked = n.Num(down ? "height-request" : "width-request");
        if (n.Class == "ScrolledWindow") return Math.Max(asked, down ? Math.Max(n.Num("min-height"), 40) : 40);
        if (n.Class == "Canvas" || n.Class == "Overlay" || n.Class == "Stack" || n.Class == "Paned" || n.Class is "Clamp" or "BreakpointBin") return Math.Max(asked, 40);
        if (!down)
        {
            if (n.Class == "Label" && (n.Text("ellipsize") is not (null or "none") || n.Flag("wrap"))) return 30;
            if (n.Class is "Entry" or "SearchEntry" or "WindowTitle") return Math.Max(asked, 60);
            if (n.Class is "MenuButton" or "DropDown" && n.Text("label") is not null) return Math.Max(asked, 60);
        }
        if (n.Class == "Box" && n.Kids.Count > 0)
        {
            var along = (n.Text("orientation") == "v") == down;
            var l = n.Kids.Where(k => k.It.Visible).Select(k => k.It.Shown ? Math.Min(Least(k.It, down), down ? k.It.El.DesiredSize.Height : k.It.El.DesiredSize.Width) : 0).ToList();
            if (l.Count > 0) return along ? l.Sum() + n.Num("spacing") * (l.Count - 1) : l.Max();
        }
        return double.PositiveInfinity;
    }

    protected override void Set(string name)
    {
        switch (name)
        {
            case "orientation":
                panel.Down = Text(name) == "v";
                panel.InvalidateMeasure();
                break;
            case "spacing":
                panel.Gap = Num(name);
                panel.InvalidateMeasure();
                break;
            case "homogeneous":
                panel.Even = Flag(name);
                panel.InvalidateMeasure();
                break;
            default:
                Common(name);
                break;
        }
    }

    protected override void Place()
    {
        Fill(panel, Kids.Where(k => k.Slot == "item").Select(k => k.It.El));
        panel.InvalidateMeasure();
    }

    public override void PartChanged(Node part)
    {
        if (!Shown) return;
        panel.InvalidateMeasure();
        Parent?.PartChanged(this);
    }
}

class ButtonNode : Node
{
    protected override FrameworkElement Make()
    {
        var b = new Button();
        b.Click += (_, _) => Send("click");
        return b;
    }

    protected virtual ContentControl Host => (ContentControl)El0;

    protected override void Set(string name)
    {
        switch (name)
        {
            case "label" or "icon":
                Fill();
                break;
            default:
                Common(name);
                break;
        }
    }

    protected virtual void Fill()
    {
        if (Kid("child") is { } k)
        {
            // Without this a screen reader says only "button".
            if (Raw("a-label") is null && k.Words is { Length: > 0 } w) AutomationProperties.SetName(El0, w);
            if (!ReferenceEquals(Host.Content, k.El))
            {
                Detach(k.El);
                Host.Content = k.El;
            }
            return;
        }
        Host.Content = Text("icon") is { } i && Icons.Make(i) is { } sign ? sign : Label() is { } t ? new TextBlock { Text = t, TextTrimming = TextTrimming.CharacterEllipsis } : null;
    }

    protected override void Place() => Fill();
}

/// <summary>Each part at a place of its own, as in the dialogs of macros.</summary>
sealed class FixedNode : Node
{
    readonly Microsoft.UI.Xaml.Controls.Canvas panel = new();

    protected override FrameworkElement Make() => new Border { Child = panel };

    protected override void Place()
    {
        Fill(panel, KidsAt("item").Select(k => (UIElement)k.El));
        foreach (var k in KidsAt("item")) At(k);
    }

    public override void PartChanged(Node part) => At(part);

    static void At(Node k)
    {
        var e = k.El;
        if (k.Raw("at") is { ValueKind: JsonValueKind.Array } p && p.GetArrayLength() == 2)
        {
            Microsoft.UI.Xaml.Controls.Canvas.SetLeft(e, p[0].GetDouble());
            Microsoft.UI.Xaml.Controls.Canvas.SetTop(e, p[1].GetDouble());
        }
        // The macro gave the size, and the controls of WinUI want more room than that.
        if (k.Num("width-request") > 0) (e.MinWidth, e.Width) = (0, k.Num("width-request"));
        if (k.Num("height-request") > 0) (e.MinHeight, e.Height) = (0, k.Num("height-request"));
        if (e is Control { Padding: { Left: > 6 } } c) c.Padding = new Thickness(6, 2, 6, 2);
    }
}

/// <summary>A list of texts where the person selects one or several.</summary>
sealed class PickNode : Node
{
    ListView list = null!;

    protected override FrameworkElement Make()
    {
        list = new ListView { SelectionMode = Flag("many") ? ListViewSelectionMode.Extended : ListViewSelectionMode.Single, BorderThickness = new Thickness(1), CornerRadius = new CornerRadius(4), BorderBrush = Look.Brush("rule") };
        list.SelectionChanged += (_, _) =>
        {
            var l = Picked();
            if (!l.SequenceEqual(Wanted())) Send("picked", new JsonObject { ["rows"] = new JsonArray(l.Select(n => (JsonNode)n).ToArray()) });
        };
        list.DoubleTapped += (_, _) => Send("activate");
        list.KeyDown += (_, e) =>
        {
            if (e.Key != global::Windows.System.VirtualKey.Enter) return;
            e.Handled = true;
            Send("activate");
        };
        return list;
    }

    List<int> Picked() => list.SelectedRanges.SelectMany(r => Enumerable.Range(r.FirstIndex, (int)r.Length)).Order().ToList();
    List<int> Wanted() => Raw("picked") is { ValueKind: JsonValueKind.Array } l ? l.EnumerateArray().Select(n => (int)n.GetDouble()).Order().ToList() : [];

    protected override void Set(string name)
    {
        switch (name)
        {
            case "items":
                list.ItemsSource = Raw("items") is { ValueKind: JsonValueKind.Array } l ? l.EnumerateArray().Select(x => x.GetString() ?? "").ToList() : new List<string>();
                goto case "picked";
            case "picked":
                if (Picked().SequenceEqual(Wanted())) break;
                list.DeselectRange(new Microsoft.UI.Xaml.Data.ItemIndexRange(0, (uint)Math.Max(1, list.Items.Count)));
                foreach (var i in Wanted().Where(i => i < list.Items.Count))
                    if (Flag("many")) list.SelectRange(new Microsoft.UI.Xaml.Data.ItemIndexRange(i, 1));
                    else list.SelectedIndex = i;
                break;
            case "many":
                break;
            default:
                Common(name);
                break;
        }
    }
}

sealed class SliderNode : Node
{
    Slider bar = null!;

    protected override FrameworkElement Make()
    {
        bar = new Slider { Orientation = Text("orientation") == "v" ? Orientation.Vertical : Orientation.Horizontal };
        // The top is the start, as for the scroll bars that macros have.
        bar.IsDirectionReversed = bar.Orientation == Orientation.Vertical;
        bar.ValueChanged += (_, e) =>
        {
            if (Math.Abs(e.NewValue - Num("value")) > 1e-9) Send("value", new JsonObject { ["to"] = e.NewValue });
        };
        return bar;
    }

    protected override void Set(string name)
    {
        if (name is "least" or "most" or "value" or "step" or "page")
        {
            // All at once, because a new end can move the value.
            Link.Quiet++;
            (bar.Minimum, bar.Maximum) = (Num("least"), Math.Max(Num("least"), Num("most")));
            (bar.StepFrequency, bar.SmallChange, bar.LargeChange) = (Math.Max(Num("step"), 0.001), Math.Max(Num("step"), 0.001), Math.Max(Num("page"), 0.001));
            bar.Value = Num("value");
            Link.Quiet--;
        }
        else if (name != "orientation") Common(name);
    }
}

sealed class ProgressNode : Node
{
    protected override FrameworkElement Make() => new ProgressBar { Minimum = 0, Maximum = 1 };

    protected override void Set(string name)
    {
        if (name == "value") ((ProgressBar)El0).Value = Num("value");
        else Common(name);
    }
}

/// <summary>A line around a part, with a title on it.</summary>
sealed class FrameNode : Node
{
    readonly Border line = new() { BorderThickness = new Thickness(1), CornerRadius = new CornerRadius(4) };
    readonly TextBlock title = new() { FontSize = 12, Visibility = Visibility.Collapsed, Padding = new Thickness(4, 0, 4, 0) };
    readonly Border back = new() { HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(8, 0, 0, 0) };

    protected override FrameworkElement Make()
    {
        var g = new Grid();
        back.Child = title;
        g.Children.Add(line);
        g.Children.Add(back);
        return g;
    }

    protected override void Set(string name)
    {
        if (name != "label")
        {
            Common(name);
            return;
        }
        title.Text = Text("label") ?? "";
        title.Visibility = title.Text == "" ? Visibility.Collapsed : Visibility.Visible;
        // The line goes through the middle of the title.
        line.Margin = new Thickness(0, title.Text == "" ? 0 : 8, 0, 0);
    }

    protected override void Style()
    {
        base.Style();
        line.BorderBrush = Look.Brush("rule");
        back.Background = Look.System("SolidBackgroundFillColorBaseBrush", back);
    }

    protected override void Place() => Put(line, Kid("child"));
}

sealed class ToggleNode : ButtonNode
{
    protected override FrameworkElement Make()
    {
        var b = new ToggleButton();
        b.Click += (_, _) =>
        {
            Send("click");
            // What it shows is the state of the library, not that somebody clicked.
            b.IsChecked = Flag("active");
        };
        return b;
    }

    protected override void Set(string name)
    {
        if (name == "active") ((ToggleButton)El0).IsChecked = Flag("active");
        else base.Set(name);
    }
}

sealed class CheckNode : Node
{
    bool One => Raw("group") is not null || Link.All.Any(n => n.Class == "CheckButton" && n.Ref("group") == this);

    protected override FrameworkElement Make()
    {
        ToggleButton b = One ? new RadioButton { GroupName = $"g{(Ref("group") ?? this).Id}" } : new CheckBox { MinWidth = 0 };
        b.Click += (_, _) =>
        {
            Send("click");
            b.IsChecked = Flag("mixed") ? null : Flag("active");
        };
        return b;
    }

    protected override void Set(string name)
    {
        var b = (ToggleButton)El0;
        switch (name)
        {
            case "active" or "mixed":
                b.IsChecked = Flag("mixed") ? null : Flag("active");
                break;
            case "label":
                if (Kid("child") is null) b.Content = new TextBlock { Text = Label() ?? "", TextWrapping = TextWrapping.Wrap };
                break;
            default:
                Common(name);
                break;
        }
    }

    protected override void Place()
    {
        if (Kid("child") is { } k)
        {
            Detach(k.El);
            ((ContentControl)El0).Content = k.El;
        }
    }
}

sealed class ButtonContentNode : Node
{
    protected override FrameworkElement Make() => new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };

    protected override void Set(string name)
    {
        if (name is not ("label" or "icon"))
        {
            Common(name);
            return;
        }
        var p = (StackPanel)El0;
        p.Children.Clear();
        if (Icons.Make(Text("icon")) is { } i) p.Children.Add(i);
        if (Text("label") is { } t) p.Children.Add(new TextBlock { Text = t });
    }
}

/// <summary>A button that opens a menu, or a panel with its own controls.</summary>
sealed class MenuNode : ButtonNode
{
    Button button = null!;
    FlyoutBase? open;

    protected override FrameworkElement Make()
    {
        if (Class == "SplitButton")
        {
            var s = new SplitButton();
            s.Click += (_, _) => Send("click");
            var f = new MenuFlyout();
            f.Opening += (_, _) => Menus.Fill(f, this);
            s.Flyout = f;
            return s;
        }
        button = new Button();
        button.Click += (_, _) => Open();
        return button;
    }

    protected override void Set(string name)
    {
        if (name is "active" or "arrow" or "primary" or "has-menu" or "makes-popover") return;
        base.Set(name);
    }

    protected override void Fill()
    {
        if (Class == "SplitButton" || Text("label") is not { } t || Kid("child") is not null)
        {
            base.Fill();
            return;
        }
        // A word with a small arrow, as on the drop-down buttons of Windows.
        var g = new Grid { ColumnSpacing = 8 };
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        g.Children.Add(new TextBlock { Text = t, TextTrimming = TextTrimming.CharacterEllipsis });
        if (Raw("arrow") is null || Flag("arrow"))
        {
            var a = new FontIcon { Glyph = "\uE70D", FontSize = 9, FontFamily = new FontFamily("Segoe Fluent Icons,Segoe MDL2 Assets"), VerticalAlignment = VerticalAlignment.Center };
            Grid.SetColumn(a, 1);
            g.Children.Add(a);
        }
        button.HorizontalContentAlignment = HorizontalAlignment.Stretch;
        button.Content = g;
    }

    void Open()
    {
        if (open is not null)
        {
            open.Hide();
            return;
        }
        // It can get a new page just before it opens.
        if (Flag("makes-popover")) Send("make-popover");
        Send("opened");
        if (Kid("popover") is PopNode p && !p.IsMenu) open = p.Flyout;
        else
        {
            var m = new MenuFlyout();
            Menus.Fill(m, this);
            open = m;
        }
        var f = open;
        f.Placement = Text("direction") == "up" ? FlyoutPlacementMode.TopEdgeAlignedLeft : FlyoutPlacementMode.BottomEdgeAlignedLeft;
        void Closed(object? s, object e)
        {
            f.Closed -= Closed;
            open = null;
            Send("active", new JsonObject { ["on"] = false });
        }
        f.Closed += Closed;
        f.ShowAt(El0);
    }

    public override void Call(string name, JsonElement v)
    {
        if (name == "open" && open is null) Later.Loaded(El, Open);
        if (name == "close") open?.Hide();
    }
}

sealed class LabelNode : Node
{
    TextBlock text = null!;

    protected override FrameworkElement Make()
    {
        text = new TextBlock { TextAlignment = TextAlignment.Center };
        // The coloured label of a kind of file.
        return Has("sticker") ? new Border { Child = text, CornerRadius = new CornerRadius(4), Padding = new Thickness(6, 2, 6, 2) } : text;
    }

    protected override void Style()
    {
        if (El0 is Border b) Look.Sticker(this, b, text);
        else base.Style();
    }

    protected override void Set(string name)
    {
        switch (name)
        {
            case "label" or "markup":
                if (Flag("markup")) Markup.Fill(text, Text("label") ?? "");
                else text.Text = Text("label") ?? "";
                break;
            case "xalign" or "justify":
                text.TextAlignment = Num("xalign", Text("justify") switch { "start" => 0, "end" => 1, _ => 0.5 }) switch { < 0.3 => TextAlignment.Left, > 0.7 => TextAlignment.Right, _ => TextAlignment.Center };
                break;
            case "wrap":
                text.TextWrapping = Flag("wrap") ? TextWrapping.Wrap : TextWrapping.NoWrap;
                break;
            case "ellipsize":
                text.TextTrimming = Text("ellipsize") is null or "none" ? TextTrimming.None : TextTrimming.CharacterEllipsis;
                break;
            case "lines":
                if (Num("lines") > 0) text.MaxLines = (int)Num("lines");
                break;
            case "selectable":
                text.IsTextSelectionEnabled = Flag("selectable");
                break;
            case "max-chars" when Num("max-chars") > 0:
                text.MaxWidth = Num("max-chars") * 7.4;
                break;
            case "chars" when Num("chars") > 0:
                text.MinWidth = Num("chars") * 7.4;
                break;
            case "text-scale" or "family" or "bold" or "italic" or "ink":
                Style();
                break;
            default:
                Common(name);
                break;
        }
    }

    protected override void Layout()
    {
        base.Layout();
        // The text of WinUI starts at the top of its place, and that of the library is in the middle.
        if (Raw("valign") is null && El0 == text) text.VerticalAlignment = Num("yalign", 0.5) < 0.3 ? VerticalAlignment.Top : VerticalAlignment.Center;
    }
}

/// <summary>The small markup of the library: b, i, tt, u and span with a weight, a size or a colour.</summary>
static class Markup
{
    public static void Fill(TextBlock t, string s)
    {
        t.Inlines.Clear();
        try
        {
            var x = global::System.Xml.Linq.XElement.Parse($"<x>{s}</x>", global::System.Xml.Linq.LoadOptions.PreserveWhitespace);
            foreach (var n in x.Nodes()) Add(t.Inlines, n);
        }
        catch (global::System.Xml.XmlException)
        {
            t.Text = s;
        }
    }

    static void Add(InlineCollection to, global::System.Xml.Linq.XNode n)
    {
        if (n is global::System.Xml.Linq.XText x)
        {
            to.Add(new Run { Text = x.Value });
            return;
        }
        if (n is not global::System.Xml.Linq.XElement e) return;
        var s = new Span();
        switch (e.Name.LocalName)
        {
            case "b":
                s.FontWeight = new FontWeight(700);
                break;
            case "i":
                s.FontStyle = FontStyle.Italic;
                break;
            case "tt":
                s.FontFamily = Look.Mono;
                break;
            case "u":
                s.TextDecorations = TextDecorations.Underline;
                break;
            case "span":
                if (e.Attribute("weight")?.Value is "bold" or "600" or "700") s.FontWeight = new FontWeight(700);
                if (e.Attribute("style")?.Value is "italic") s.FontStyle = FontStyle.Italic;
                break;
        }
        foreach (var k in e.Nodes()) Add(s.Inlines, k);
        to.Add(s);
    }
}

sealed class ImageNode : Node
{
    Border frame = null!;

    protected override FrameworkElement Make() => frame = new Border();

    protected override void Set(string name)
    {
        switch (name)
        {
            case "picture" when Raw("picture") is { ValueKind: JsonValueKind.Object } v:
                {
                    // The pixels come once, so they stay in the control.
                    var i = new Image { Source = Kinds.Source(Core.Picture(v.GetProperty("t").GetUInt64())), Stretch = Class == "Picture" && Text("fit") == "cover" ? Stretch.UniformToFill : Text("fit") == "fill" ? Stretch.Fill : Stretch.Uniform };
                    if (Text("fit") == "down") (i.MaxWidth, i.MaxHeight) = (v.GetProperty("w").GetDouble(), v.GetProperty("h").GetDouble());
                    frame.Child = i;
                    Size();
                    break;
                }
            case "icon":
                if (Text("icon") is { } n) frame.Child = Icons.Make(n, Num("pixel-size") > 0 ? Num("pixel-size") : 16);
                break;
            case "pixel-size":
                if (Raw("picture") is null) Set("icon");
                Size();
                break;
            case "fit" or "shrink":
                break;
            default:
                Common(name);
                break;
        }
    }

    protected override void Layout()
    {
        base.Layout();
        Size();
    }

    void Size()
    {
        // The library asks for the height of a picture of a file; the picture can be larger.
        if (Class == "Picture" && Num("height-request") is > 0 and var h && Raw("picture") is { ValueKind: JsonValueKind.Object } p)
        {
            double pw = Math.Max(1, p.GetProperty("w").GetDouble()), ph = Math.Max(1, p.GetProperty("h").GetDouble());
            if (Text("fit") == "cover")
            {
                var k = Math.Min(64 / pw, h / ph);
                (frame.MinWidth, frame.MinHeight, frame.Width, frame.Height) = (0, 0, pw * k, ph * k);
            }
            else frame.Height = h;
        }
        if (Num("pixel-size") is > 0 and var s && frame.Child is Image i) (i.Width, i.Height) = (s, s);
    }
}

/// <summary>A small drawing of the library.</summary>
sealed partial class DrawingNode : Node
{
    /// <summary>It can have the focus, so it is a control.</summary>
    sealed partial class Field : UserControl { }

    Field field = null!;
    Image image = null!;
    bool waits;

    protected override FrameworkElement Make()
    {
        image = new Image { Stretch = Stretch.Fill };
        field = new Field { Content = new BackPanel { Children = { image } }, HorizontalContentAlignment = HorizontalAlignment.Stretch, VerticalContentAlignment = VerticalAlignment.Stretch, IsTabStop = false, UseSystemFocusVisuals = true };
        field.SizeChanged += (_, e) =>
        {
            Send("size", new JsonObject { ["w"] = e.NewSize.Width, ["h"] = e.NewSize.Height });
            Redraw();
        };
        field.Loaded += (_, _) => Redraw();
        return field;
    }

    protected override void Set(string name)
    {
        switch (name)
        {
            case "width":
                if (Num("width") > 0) field.MinWidth = Num("width");
                break;
            case "height":
                if (Num("height") > 0) field.MinHeight = Num("height");
                break;
            default:
                Common(name);
                break;
        }
    }

    protected override void Layout()
    {
        base.Layout();
        if (!Grows(true) && Num("width") > 0 && Raw("halign") is null && Parent?.Class is not "Button") field.HorizontalAlignment = HorizontalAlignment.Center;
    }

    public override void Redraw()
    {
        if (waits || !Shown) return;
        waits = true;
        field.DispatcherQueue.TryEnqueue(() =>
        {
            waits = false;
            double w = field.ActualWidth, h = field.ActualHeight;
            if (w < 1 || h < 1 || field.XamlRoot is null) return;
            image.Source = Kinds.Source(Core.Drawing(Id, w, h, field.XamlRoot.RasterizationScale));
        });
    }
}

class EntryNode : Node
{
    protected TextBox Box = null!;

    protected override FrameworkElement Make()
    {
        Box = new TextBox { TextWrapping = TextWrapping.NoWrap };
        Box.TextChanged += (_, _) => Told();
        Box.KeyDown += (_, e) =>
        {
            if (e.Key == global::Windows.System.VirtualKey.Enter)
            {
                e.Handled = true;
                Send("enter");
            }
            else if (e.Key == global::Windows.System.VirtualKey.Escape && Class == "SearchEntry")
            {
                e.Handled = true;
                Send("stop");
            }
        };
        if (Class == "SearchEntry") Box.PlaceholderText = "";
        if (Text("purpose") is "number" or "digits") Box.InputScope = new InputScope { Names = { new InputScopeName(InputScopeNameValue.Number) } };
        return Box;
    }

    void Told()
    {
        if (Box.Text != (Text("text") ?? "")) Send("text", new JsonObject { ["text"] = Box.Text });
    }

    protected override void Set(string name)
    {
        switch (name)
        {
            case "text":
                if (Box.Text != (Text("text") ?? "")) Box.Text = Text("text") ?? "";
                break;
            case "placeholder":
                Box.PlaceholderText = Text("placeholder") ?? "";
                break;
            case "chars":
                if (Num("chars") > 0) Box.MinWidth = Num("chars") * 8 + 22;
                break;
            case "max-chars":
                // A hint for the width, not a limit for the text.
                if (Num("max-chars") > 0 && !Grows(true)) Box.Width = Num("max-chars") * 8 + 24;
                break;
            case "editable":
                Box.IsReadOnly = !Flag("editable", true);
                break;
            case "most":
                Box.MaxLength = Math.Max(0, (int)Num("most"));
                break;
            case "xalign":
                Box.TextAlignment = Num("xalign") > 0.7 ? TextAlignment.Right : Num("xalign") > 0.3 ? TextAlignment.Center : TextAlignment.Left;
                break;
            default:
                Common(name);
                break;
        }
    }

    public override void Call(string name, JsonElement v)
    {
        if (name == "select" && Shown) Chars.Select(Box, v);
    }
}

/// <summary>The library counts characters, and WinUI counts units of UTF-16 with one sign for the end of a line.</summary>
static class Chars
{
    public static string Plain(string t) => t.Replace("\r\n", "\n").Replace('\r', '\n');

    public static int ToUnits(string t, int chars)
    {
        if (chars < 0) return t.Length;
        var at = 0;
        for (; chars > 0 && at < t.Length; chars--) at += char.IsHighSurrogate(t[at]) && at + 1 < t.Length ? 2 : 1;
        return at;
    }

    public static int FromUnits(string t, int at)
    {
        var n = 0;
        for (var i = 0; i < at && i < t.Length; i++)
            if (!char.IsLowSurrogate(t[i])) n++;
        return n;
    }

    public static void Select(TextBox b, JsonElement v)
    {
        var t = b.Text;
        int from = ToUnits(t, v.GetProperty("from").GetInt32()), to = ToUnits(t, v.GetProperty("to").GetInt32());
        b.Select(Math.Min(from, to), Math.Abs(to - from));
    }
}

sealed class PasswordNode : Node
{
    PasswordBox box = null!;

    protected override FrameworkElement Make()
    {
        box = new PasswordBox();
        box.PasswordChanged += (_, _) =>
        {
            if (box.Password != (Text("text") ?? "")) Send("text", new JsonObject { ["text"] = box.Password });
        };
        box.KeyDown += (_, e) =>
        {
            if (e.Key != global::Windows.System.VirtualKey.Enter) return;
            e.Handled = true;
            Send("enter");
        };
        return box;
    }

    protected override void Set(string name)
    {
        if (name == "text")
        {
            if (box.Password != (Text("text") ?? "")) box.Password = Text("text") ?? "";
        }
        else if (name == "most") box.MaxLength = Math.Max(0, (int)Num("most"));
        else if (name == "placeholder") box.PlaceholderText = Text("placeholder") ?? "";
        else Common(name);
    }
}

/// <summary>A text with many lines.</summary>
sealed class TextNode : Node
{
    TextBox box = null!;

    protected override FrameworkElement Make()
    {
        box = new TextBox { AcceptsReturn = true, TextWrapping = TextWrapping.Wrap };
        box.TextChanged += (_, _) => Told();
        box.SelectionChanged += (_, _) => Told();
        return box;
    }

    void Told()
    {
        var t = Chars.Plain(box.Text);
        int a = Chars.FromUnits(t, box.SelectionStart), b = Chars.FromUnits(t, box.SelectionStart + box.SelectionLength);
        var v = new JsonObject { ["from"] = a, ["to"] = b };
        if (t != (Text("text") ?? "")) v["text"] = t;
        Send("text", v);
    }

    protected override void Set(string name)
    {
        switch (name)
        {
            case "text":
                if (Chars.Plain(box.Text) != (Text("text") ?? "")) box.Text = Text("text") ?? "";
                break;
            case "editable":
                box.IsReadOnly = !Flag("editable", true);
                break;
            case "wrap-mode":
                box.TextWrapping = Text("wrap-mode") is null or "none" ? TextWrapping.NoWrap : TextWrapping.Wrap;
                break;
            case "mono":
                if (Flag("mono")) box.FontFamily = Look.Mono;
                break;
            case "font" when Text("font") is { } f:
                box.FontFamily = new FontFamily(f);
                break;
            case "font-size" when Num("font-size") > 0:
                box.FontSize = Num("font-size");
                break;
            case "bold":
                box.FontWeight = new FontWeight((ushort)(Flag("bold") ? 700 : 400));
                break;
            case "italic":
                box.FontStyle = Flag("italic") ? FontStyle.Italic : FontStyle.Normal;
                break;
            case "pad-top" or "pad-left" or "pad-right" or "pad-bottom":
                box.Padding = new Thickness(Num("pad-left"), Num("pad-top"), Num("pad-right"), Num("pad-bottom"));
                break;
            case "looks" or "tagged" or "tab":
                break;
            case "no-undo":
                box.ClearUndoRedoHistory();
                break;
            default:
                Common(name);
                break;
        }
    }

    public override void Call(string name, JsonElement v)
    {
        if (name == "select" && Shown) Chars.Select(box, v);
        if (name == "scroll-to" && Shown && v.TryGetProperty("at", out var at))
        {
            // Only the view moves here; the marked words stay.
            var i = Math.Min(Chars.ToUnits(box.Text, at.GetInt32()), box.Text.Length);
            if (i > 0 && Scroller(box) is { } s) s.ChangeView(null, Math.Max(0, box.GetRectFromCharacterIndex(i - 1, true).Top + s.VerticalOffset - s.ViewportHeight / 3), null, true);
        }
    }

    static ScrollViewer? Scroller(DependencyObject o)
    {
        for (var i = 0; i < VisualTreeHelper.GetChildrenCount(o); i++)
        {
            var c = VisualTreeHelper.GetChild(o, i);
            if ((c as ScrollViewer ?? Scroller(c)) is { } s) return s;
        }
        return null;
    }
}

class ChoiceNode : Node
{
    protected ComboBox Box = null!;

    protected override FrameworkElement Make() => Box = Choice(this);

    public static ComboBox Choice(Node n)
    {
        var b = new ComboBox { MinWidth = 90 };
        b.SelectionChanged += (_, _) =>
        {
            if (b.SelectedIndex >= 0 && b.SelectedIndex != n.Num("selected")) n.Send("selected", new JsonObject { ["at"] = b.SelectedIndex });
        };
        return b;
    }

    public static bool Choose(Node n, ComboBox b, string name)
    {
        switch (name)
        {
            case "items":
                b.ItemsSource = n.Raw("items") is { ValueKind: JsonValueKind.Array } l ? l.EnumerateArray().Select(x => x.GetString() ?? "").ToList() : new List<string>();
                goto case "selected";
            case "selected":
                // The largest number of 32 bits: nothing is selected.
                b.SelectedIndex = b.Items.Count == 0 || n.Num("selected") >= uint.MaxValue ? -1 : (int)Math.Min(n.Num("selected"), b.Items.Count - 1);
                return true;
            default:
                return false;
        }
    }

    protected override void Set(string name)
    {
        if (!Choose(this, Box, name)) Common(name);
    }

    protected override void Layout()
    {
        base.Layout();
        if (Raw("items") is { } && Raw("selected") is null) Choose(this, Box, "selected");
    }
}

/// <summary>All fonts, each in its own letters.</summary>
sealed class FontNode : Node
{
    ComboBox box = null!;

    protected override FrameworkElement Make()
    {
        box = new ComboBox { IsEditable = true, Width = 170, MaxDropDownHeight = 420, ItemTemplate = Look.Own<DataTemplate>("FontLine") };
        box.SelectionChanged += (_, _) =>
        {
            if (box.SelectedItem is string s && s != Text("text")) Pick(s);
        };
        box.TextSubmitted += (_, e) =>
        {
            // A name that this computer does not have stays in the document as a name.
            e.Handled = true;
            if (e.Text.Trim() is { Length: > 0 } t && t != Text("text")) Pick(t);
        };
        return box;
    }

    void Pick(string t)
    {
        if (Send("picked", new JsonObject { ["text"] = t }) || Quiet) return;
    }

    protected override void Set(string name)
    {
        switch (name)
        {
            case "items":
                box.ItemsSource = Raw("items") is { ValueKind: JsonValueKind.Array } l ? l.EnumerateArray().Select(x => x.GetString() ?? "").ToList() : new List<string>();
                break;
            case "text":
                {
                    var t = Text("text") ?? "";
                    var i = (box.ItemsSource as List<string>)?.IndexOf(t) ?? -1;
                    box.SelectedIndex = i;
                    if (i < 0) box.Text = t;
                    break;
                }
            default:
                Common(name);
                break;
        }
    }
}

sealed class SpinnerNode : Node
{
    protected override FrameworkElement Make() => new ProgressRing { Width = 20, Height = 20, IsActive = Flag("spinning") };

    protected override void Set(string name)
    {
        if (name == "spinning") ((ProgressRing)El0).IsActive = Flag("spinning");
        else Common(name);
    }
}

sealed class LineNode : Node
{
    protected override FrameworkElement Make()
    {
        var down = Text("orientation") == "v";
        return new Border { Width = down ? 1 : double.NaN, Height = down ? double.NaN : 1 };
    }

    protected override void Style() => ((Border)El0).Background = Look.Brush("rule");

    protected override void Layout()
    {
        base.Layout();
        if (Text("orientation") == "v" && El0.Margin == default) El0.Margin = new Thickness(4, 6, 4, 6);
    }
}
