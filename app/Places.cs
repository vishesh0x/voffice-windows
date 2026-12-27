using System.Text.Json;
using System.Text.Json.Nodes;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;

namespace Voffice;

/// <summary>A part that scrolls. A bar of tools gets a small arrow at each end where more of it is.</summary>
sealed class ScrollNode : Node
{
    Border frame = null!;
    ScrollViewer? view;
    RepeatButton? less, more;
    bool Tools => Text("h-policy") == "external";

    protected override FrameworkElement Make() => frame = new Border();

    public ScrollViewer? View => view;

    protected override void Place()
    {
        var k = Kid("child");
        if (k is CanvasNode or TextNode)
        {
            // These two scroll by themselves.
            view = null;
            Put(frame, k);
            return;
        }
        if (view is null)
        {
            view = new ScrollViewer { HorizontalContentAlignment = HorizontalAlignment.Stretch, VerticalContentAlignment = VerticalAlignment.Stretch, IsTabStop = false };
            view.ViewChanged += (_, _) => Tell();
            view.SizeChanged += (_, _) => Tell();
            Bars();
            if (Tools) frame.Child = Arrows();
            else frame.Child = view;
        }
        if (!ReferenceEquals(view.Content, k?.El))
        {
            if (k is not null) Detach(k.El);
            view.Content = k?.El;
            if (k is not null) k.El.SizeChanged += (_, _) => Tell();
        }
    }

    Grid Arrows()
    {
        RepeatButton One(string glyph, double by, HorizontalAlignment at)
        {
            var b = new RepeatButton
            {
                Content = new FontIcon { Glyph = glyph, FontSize = 9, FontFamily = new FontFamily("Segoe Fluent Icons,Segoe MDL2 Assets") }, HorizontalAlignment = at, VerticalAlignment = VerticalAlignment.Stretch, Width = 22, Padding = new Thickness(0),
                BorderThickness = new Thickness(0), CornerRadius = new CornerRadius(4), Visibility = Visibility.Collapsed, IsTabStop = false, AllowFocusOnInteraction = false, Background = Look.Brush("card"),
            };
            AutomationProperties.SetAccessibilityView(b, Microsoft.UI.Xaml.Automation.Peers.AccessibilityView.Raw);
            b.Click += (_, _) => view!.ChangeView(view.HorizontalOffset + by, null, null);
            return b;
        }
        (less, more) = (One("\uE76B", -140, HorizontalAlignment.Left), One("\uE76C", 140, HorizontalAlignment.Right));
        var g = new Grid();
        g.Children.Add(view);
        g.Children.Add(less);
        g.Children.Add(more);
        view!.AddHandler(UIElement.PointerWheelChangedEvent, new PointerEventHandler((_, e) =>
        {
            if (view.ScrollableWidth <= 0) return;
            view.ChangeView(view.HorizontalOffset - e.GetCurrentPoint(view).Properties.MouseWheelDelta, null, null);
            e.Handled = true;
        }), true);
        // The control with the focus is always in view.
        view.BringIntoViewOnFocusChange = true;
        return g;
    }

    void Tell()
    {
        if (view is null) return;
        if (less is not null) less.Visibility = view.HorizontalOffset > 1 ? Visibility.Visible : Visibility.Collapsed;
        if (more is not null) more.Visibility = view.HorizontalOffset < view.ScrollableWidth - 1 ? Visibility.Visible : Visibility.Collapsed;
        Send("scroll", new JsonObject { ["x"] = view.HorizontalOffset, ["y"] = view.VerticalOffset, ["aw"] = view.ExtentWidth, ["ah"] = view.ExtentHeight, ["w"] = view.ViewportWidth, ["h"] = view.ViewportHeight });
    }

    void Bars()
    {
        if (view is null) return;
        static ScrollBarVisibility V(string? p, bool room) => p switch { "never" => room ? ScrollBarVisibility.Disabled : ScrollBarVisibility.Disabled, "external" => ScrollBarVisibility.Hidden, "always" => ScrollBarVisibility.Visible, _ => ScrollBarVisibility.Auto };
        view.HorizontalScrollBarVisibility = V(Text("h-policy"), true);
        view.VerticalScrollBarVisibility = V(Text("v-policy"), false);
        view.HorizontalScrollMode = Text("h-policy") == "never" ? ScrollMode.Disabled : ScrollMode.Auto;
        view.VerticalScrollMode = Text("v-policy") == "never" ? ScrollMode.Disabled : ScrollMode.Auto;
    }

    protected override void Set(string name)
    {
        switch (name)
        {
            case "h-policy" or "v-policy":
                Bars();
                break;
            case "min-height" when Num("min-height") > 0:
                frame.MinHeight = Num("min-height");
                break;
            case "max-height" when Num("max-height") > 0:
                frame.MaxHeight = Num("max-height");
                break;
            case "min-width" when Num("min-width") > 0:
                frame.MinWidth = Num("min-width");
                break;
            case "natural-height" or "natural-width":
                break;
            default:
                Common(name);
                break;
        }
    }

    protected override void Inputs()
    {
        if (!Tools) base.Inputs();
    }

    public override void Call(string name, JsonElement v)
    {
        if (name != "scroll" || view is null) return;
        var to = v.GetProperty("to").GetDouble();
        if (v.GetProperty("h").GetBoolean()) view.ChangeView(to, null, null, true);
        else view.ChangeView(null, to, null, true);
    }
}

/// <summary>A list: rows to pick from, or a card with the lines of a form.</summary>
sealed class ListNode : Node
{
    ListView? list;
    BoxPanel? card;
    Border? empty;
    bool Card => Has("boxed-list");

    protected override FrameworkElement Make()
    {
        if (Card)
        {
            card = new BoxPanel { Down = true, Gap = 2 };
            return new Border { Child = card };
        }
        list = new ListView { SelectionMode = Text("selection") is "single" or "browse" ? ListViewSelectionMode.Single : ListViewSelectionMode.None, IsItemClickEnabled = true, Padding = new Thickness(Has("navigation-sidebar") || Has("functions") ? 4 : 0) };
        list.ItemContainerTransitions = [];
        list.ItemClick += (_, e) =>
        {
            // The row is chosen first, as with a click in the library.
            if (Row(e.ClickedItem) is { } r) r.Send("click");
        };
        list.SelectionChanged += (_, _) =>
        {
            if (Row(list.SelectedItem) is { } r && Ref("selected") != r) Send("select-row", new JsonObject { ["at"] = Rows.ToList().IndexOf(r) });
        };
        empty = new Border { Visibility = Visibility.Collapsed, IsHitTestVisible = false };
        var g = new Grid();
        g.Children.Add(list);
        g.Children.Add(empty);
        return g;
    }

    IEnumerable<Node> Rows => Kids.Where(k => k.Slot == "row").Select(k => k.It);
    static Node? Row(object? item) => (item as FrameworkElement)?.Tag as Node;

    public override Control? Keys => list;

    protected override void Place()
    {
        if (card is not null)
        {
            var l = new List<UIElement>();
            foreach (var r in Rows.Where(r => !r.Flag("filtered")))
            {
                // A plain row gets the card of a settings line.
                if (r is OneNode && r.El is Border b && r.Kid("child") is not RowNode)
                    (b.Background, b.BorderBrush, b.BorderThickness, b.CornerRadius, b.Padding) = (Look.System("CardBackgroundFillColorDefaultBrush", b), Look.System("CardStrokeColorDefaultBrush", b), new Thickness(1), new CornerRadius(4), new Thickness(12, 4, 12, 4));
                l.Add(r.El);
            }
            Fill(card, l);
            return;
        }
        var want = Rows.ToList();
        for (var i = list!.Items.Count - 1; i >= 0; i--)
            if (Row(list.Items[i]) is not { } r || !want.Contains(r)) list.Items.RemoveAt(i);
        for (var i = 0; i < want.Count; i++)
        {
            if (i < list.Items.Count && Row(list.Items[i]) == want[i]) continue;
            var old = list.Items.FirstOrDefault(x => Row(x) == want[i]);
            if (old is not null) list.Items.Remove(old);
            list.Items.Insert(i, old ?? Line(want[i]));
        }
        Filter();
        if (Kid("placeholder") is { } p)
        {
            Put(empty!, p);
            empty!.Visibility = want.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
        }
        Pick();
    }

    ListViewItem Line(Node r)
    {
        var tight = Has("functions") || Has("file-list");
        var i = new ListViewItem { Tag = r, HorizontalContentAlignment = HorizontalAlignment.Stretch, VerticalContentAlignment = VerticalAlignment.Center, MinHeight = tight ? 30 : 36, Padding = tight ? new Thickness(8, 2, 8, 2) : new Thickness(12, 2, 12, 2) };
        Detach(r.El);
        i.Content = r.El;
        i.IsEnabled = r.Flag("sensitive", true);
        if (r.Text("a-label") is { } n) AutomationProperties.SetName(i, n);
        if (r.Text("tooltip") is { } t) ToolTipService.SetToolTip(i, t);
        return i;
    }

    void Filter()
    {
        if (list is null) return;
        foreach (var i in list.Items.OfType<ListViewItem>())
        {
            var r = Row(i)!;
            i.Visibility = r.Flag("filtered") || !r.Visible ? Visibility.Collapsed : Visibility.Visible;
        }
    }

    public override void PartChanged(Node part)
    {
        if (!Shown) return;
        if (card is not null) Place();
        else Filter();
    }

    void Pick()
    {
        if (list is null || list.SelectionMode == ListViewSelectionMode.None) return;
        var r = Ref("selected");
        var i = list.Items.FirstOrDefault(x => Row(x) == r);
        if (!ReferenceEquals(list.SelectedItem, i))
        {
            list.SelectedItem = i;
            if (i is not null && list.IsLoaded) list.ScrollIntoView(i);
        }
    }

    protected override void Set(string name)
    {
        if (name == "selected") Pick();
        else if (name is not ("selection" or "filtered")) Common(name);
    }

    public override void Focus()
    {
        if (list?.SelectedItem is ListViewItem i) i.Focus(FocusState.Programmatic);
        else base.Focus();
    }
}

sealed class FlowNode : Node
{
    FlowPanel panel = null!;

    protected override FrameworkElement Make() => new Border { Child = panel = new FlowPanel() };

    protected override void Set(string name)
    {
        switch (name)
        {
            case "column-spacing":
                panel.GapX = Num(name);
                break;
            case "row-spacing":
                panel.GapY = Num(name);
                break;
            case "most":
                panel.Most = (int)Num(name);
                break;
            case "least":
                panel.Least = (int)Num(name);
                break;
            case "selection" or "homogeneous":
                break;
            default:
                Common(name);
                return;
        }
        panel.InvalidateMeasure();
    }

    protected override void Place() => Fill(panel, KidsAt("item").Select(k => k.El));
}

sealed class GridNode : Node
{
    Grid grid = null!;

    protected override FrameworkElement Make() => grid = new Grid();

    protected override void Set(string name)
    {
        if (name == "column-spacing") grid.ColumnSpacing = Num(name);
        else if (name == "row-spacing") grid.RowSpacing = Num(name);
        else Common(name);
    }

    protected override void Place()
    {
        Fill(grid, KidsAt("item").Select(k => k.El));
        int cols = 0, rows = 0;
        var wide = new HashSet<int>();
        var tall = new HashSet<int>();
        foreach (var k in KidsAt("item"))
        {
            if (k.Raw("cell") is not { ValueKind: JsonValueKind.Array } c) continue;
            int x = c[0].GetInt32(), y = c[1].GetInt32(), w = Math.Max(1, c[2].GetInt32()), h = Math.Max(1, c[3].GetInt32());
            Grid.SetColumn(k.El, Math.Max(0, x));
            Grid.SetRow(k.El, Math.Max(0, y));
            Grid.SetColumnSpan(k.El, w);
            Grid.SetRowSpan(k.El, h);
            (cols, rows) = (Math.Max(cols, x + w), Math.Max(rows, y + h));
            if (k.Grows(true)) wide.Add(x);
            if (k.Grows(false)) tall.Add(y);
        }
        grid.ColumnDefinitions.Clear();
        grid.RowDefinitions.Clear();
        for (var i = 0; i < cols; i++) grid.ColumnDefinitions.Add(new ColumnDefinition { Width = wide.Contains(i) || Flag("column-homogeneous") ? new GridLength(1, GridUnitType.Star) : GridLength.Auto });
        for (var i = 0; i < rows; i++) grid.RowDefinitions.Add(new RowDefinition { Height = tall.Contains(i) ? new GridLength(1, GridUnitType.Star) : GridLength.Auto });
    }
}

sealed class OverNode : Node
{
    OverPanel panel = null!;

    protected override FrameworkElement Make()
    {
        panel = new OverPanel();
        panel.At = (e, own, all) =>
        {
            if (!Flag("places")) return null;
            var k = Kids.FirstOrDefault(k => k.It.Shown && ReferenceEquals(k.It.El, e)).It;
            var r = k is null ? null : Core.Ask(Id, "place", new JsonObject { ["id"] = k.Id, ["w"] = own.Width, ["h"] = own.Height, ["all-w"] = all.Width, ["all-h"] = all.Height });
            return r is { ValueKind: JsonValueKind.Array } v ? new Rect(v[0].GetDouble(), v[1].GetDouble(), Math.Max(0, v[2].GetDouble()), Math.Max(0, v[3].GetDouble())) : null;
        };
        return new Border { Child = panel };
    }

    protected override void Set(string name)
    {
        if (name != "places") Common(name);
    }

    protected override void Place() => Fill(panel, Kids.Where(k => k.Slot is "child").Concat(Kids.Where(k => k.Slot is "over")).Select(k => k.It.El));

    public override void PartChanged(Node part)
    {
        if (Shown) panel.InvalidateMeasure();
    }

    public override void Call(string name, JsonElement v)
    {
        if (name != "layout" || !Shown) return;
        panel.InvalidateMeasure();
        panel.InvalidateArrange();
    }
}

sealed class StackNode : Node
{
    Grid grid = null!;

    protected override FrameworkElement Make() => grid = new Grid();

    protected override void Set(string name)
    {
        if (name == "shown-child") Turn();
        else if (name != "switched") Common(name);
    }

    protected override void Place()
    {
        // Only the page that shows has controls.
        Turn();
    }

    void Turn()
    {
        var now = Text("shown-child");
        var page = Kids.FirstOrDefault(k => k.Slot == "page" && k.It.Text("page") == now).It ?? Kids.FirstOrDefault(k => k.Slot == "page").It;
        var l = Kids.Where(k => k.It.Shown || k.It == page).Select(k => k.It).ToList();
        Fill(grid, l.Select(k => k.El));
        foreach (var k in l) k.El.Visibility = k == page ? Visibility.Visible : Visibility.Collapsed;
    }

    public override bool Grows(bool across) => Raw(across ? "hexpand" : "vexpand") is null ? Kids.Any(k => k.It.Grows(across)) : base.Grows(across);
}

sealed class SwitcherNode : Node
{
    SelectorBar bar = null!;
    Node? stack;

    protected override FrameworkElement Make()
    {
        bar = new SelectorBar { HorizontalAlignment = HorizontalAlignment.Center };
        bar.SelectionChanged += (_, _) =>
        {
            if (bar.SelectedItem?.Tag is string to && stack is not null && stack.Text("shown-child") != to) stack.Send("page", new JsonObject { ["to"] = to });
        };
        bar.Loaded += (_, _) => Items();
        return bar;
    }

    void Items()
    {
        stack = Ref("stack");
        if (stack is null) return;
        Link.Quiet++;
        bar.Items.Clear();
        foreach (var k in stack.KidsAt("page").Where(k => k.Visible))
        {
            var i = new SelectorBarItem { Text = k.Text("page-title") ?? "", Tag = k.Text("page") };
            bar.Items.Add(i);
            if (k.Text("page") == stack.Text("shown-child")) bar.SelectedItem = i;
        }
        Link.Quiet--;
    }

    protected override void Set(string name)
    {
        if (name == "stack") Items();
        else Common(name);
    }
}

/// <summary>Two parts with a line between them that the person can move.</summary>
sealed partial class PanedNode : Node
{
    /// <summary>The line. The arrow keys move it too.</summary>
    sealed partial class Grip : UserControl { }

    Grid grid = null!;
    Border start = null!, end = null!;
    Grip grip = null!;
    bool Down => Text("orientation") == "v";
    double from, size;

    protected override FrameworkElement Make()
    {
        (start, end) = (new Border(), new Border());
        grip = new Grip { Content = new Border { Background = Look.Brush("rule") }, IsTabStop = true, UseSystemFocusVisuals = true };
        AutomationProperties.SetName(grip, "Size of the two parts");
        Look.Cursor(grip, Down ? "row-resize" : "col-resize");
        ((Border)grip.Content).Margin = Down ? new Thickness(0, 3, 0, 3) : new Thickness(3, 0, 3, 0);
        grip.ManipulationMode = Down ? ManipulationModes.TranslateY : ManipulationModes.TranslateX;
        grip.ManipulationStarted += (_, _) => (from, size) = (Now, 0);
        grip.ManipulationDelta += (_, e) => Move(from + (size += Down ? e.Delta.Translation.Y : e.Delta.Translation.X));
        grip.KeyDown += (_, e) =>
        {
            var by = e.Key switch { global::Windows.System.VirtualKey.Left or global::Windows.System.VirtualKey.Up => -16, global::Windows.System.VirtualKey.Right or global::Windows.System.VirtualKey.Down => 16, _ => 0 };
            if (by == 0) return;
            e.Handled = true;
            Move(Now + by);
        };
        grid = new Grid();
        if (Down)
        {
            for (var i = 0; i < 3; i++) grid.RowDefinitions.Add(new RowDefinition());
            grid.RowDefinitions[1].Height = new GridLength(7);
            Grid.SetRow(grip, 1);
            Grid.SetRow(end, 2);
        }
        else
        {
            for (var i = 0; i < 3; i++) grid.ColumnDefinitions.Add(new ColumnDefinition());
            grid.ColumnDefinitions[1].Width = new GridLength(7);
            Grid.SetColumn(grip, 1);
            Grid.SetColumn(end, 2);
        }
        grid.Children.Add(start);
        grid.Children.Add(end);
        grid.Children.Add(grip);
        grid.SizeChanged += (_, _) => Lengths();
        return grid;
    }

    double All => Math.Max(0, (Down ? grid.ActualHeight : grid.ActualWidth) - 7);
    double Now => Down ? start.ActualHeight : start.ActualWidth;
    bool wasMoved;
    double endSize;

    void Move(double to)
    {
        var least = 60.0;
        to = Math.Clamp(to, least, Math.Max(least, All - least));
        wasMoved = true;
        endSize = All - to;
        Send("position", new JsonObject { ["to"] = to });
        Lengths();
    }

    void Lengths()
    {
        var both = Kid("start") is { Visible: true } && Kid("end") is { Visible: true };
        grip.Visibility = both ? Visibility.Visible : Visibility.Collapsed;
        GridLength a, b, star = new(1, GridUnitType.Star), none = new(0);
        var at = Num("position", -1);
        if (!both) (a, b) = (Kid("start") is { Visible: true } ? star : none, Kid("end") is { Visible: true } ? star : none);
        else if (Raw("end-grows") is not null && !Flag("end-grows"))
        {
            // The end keeps its size when the window changes.
            if (!wasMoved && at > 0 && All > 0) endSize = Math.Max(60, All - at);
            (a, b) = (star, endSize > 0 ? new GridLength(Math.Min(endSize, Math.Max(0, All - 60))) : GridLength.Auto);
        }
        else (a, b) = (at > 0 ? new GridLength(Math.Min(at, Math.Max(60, All - 60))) : star, star);
        if (Down) (grid.RowDefinitions[0].Height, grid.RowDefinitions[1].Height, grid.RowDefinitions[2].Height) = (a, new GridLength(both ? 7 : 0), b);
        else (grid.ColumnDefinitions[0].Width, grid.ColumnDefinitions[1].Width, grid.ColumnDefinitions[2].Width) = (a, new GridLength(both ? 7 : 0), b);
    }

    protected override void Set(string name)
    {
        if (name == "position") Lengths();
        else if (name is not ("orientation" or "start-grows" or "end-grows" or "start-shrinks" or "end-shrinks" or "wide")) Common(name);
    }

    protected override void Place()
    {
        Put(start, Kid("start"));
        Put(end, Kid("end"));
        Lengths();
    }

    public override void PartChanged(Node part)
    {
        if (Shown) Lengths();
    }
}

/// <summary>A panel over the window that goes away with a click beside it.</summary>
sealed class PopNode : Node
{
    Flyout? flyout;
    MenuFlyout? menu;
    Border? body;

    public bool IsMenu => Class == "PopoverMenu";

    public Flyout Flyout
    {
        get
        {
            if (flyout is null)
            {
                body = new Border();
                flyout = new Flyout { Content = body, ShouldConstrainToRootBounds = false };
                var s = new Style(typeof(FlyoutPresenter));
                s.Setters.Add(new Setter(Control.PaddingProperty, new Thickness(8)));
                s.Setters.Add(new Setter(FrameworkElement.MinWidthProperty, 0.0));
                s.Setters.Add(new Setter(FrameworkElement.MaxWidthProperty, 640.0));
                s.Setters.Add(new Setter(FrameworkElement.MaxHeightProperty, 640.0));
                flyout.FlyoutPresenterStyle = s;
            }
            Place();
            return flyout;
        }
    }

    protected override FrameworkElement Make() => new Border();

    public override void PartChanged(Node part) { }

    protected override void Place()
    {
        if (body is null) return;
        Put(body, Kid("child"));
    }

    /// <summary>Shows it at a widget that it hangs on, and not on a button.</summary>
    void ShowAt()
    {
        if (Parent is not { Shown: true } p) return;
        FlyoutBase f;
        if (IsMenu)
        {
            menu = new MenuFlyout();
            Menus.Fill(menu, this);
            f = menu;
        }
        else f = Flyout;
        void Closed(object? s, object e)
        {
            f.Closed -= Closed;
            Send("closed");
        }
        f.Closed += Closed;
        var o = new FlyoutShowOptions();
        if (Raw("at") is { ValueKind: JsonValueKind.Array } r)
        {
            o.Position = new Point(r[0].GetDouble(), r[1].GetDouble() + r[3].GetDouble());
            o.ExclusionRect = new Rect(r[0].GetDouble(), r[1].GetDouble(), r[2].GetDouble(), r[3].GetDouble());
        }
        o.Placement = Text("side") == "top" ? FlyoutPlacementMode.TopEdgeAlignedLeft : FlyoutPlacementMode.BottomEdgeAlignedLeft;
        if (!Flag("autohide", true)) o.ShowMode = FlyoutShowMode.Transient;
        f.ShowAt(p.El, o);
    }

    public override void Call(string name, JsonElement v)
    {
        if (name == "open") ShowAt();
        if (name == "close")
        {
            flyout?.Hide();
            menu?.Hide();
        }
    }

    protected override void Left() => Call("close", default);
}

sealed class RevealNode : Node
{
    Border frame = null!;

    protected override FrameworkElement Make() => frame = new Border { Visibility = Visibility.Collapsed };

    protected override void Layout()
    {
        base.Layout();
        frame.Visibility = Flag("reveal") && Visible ? Visibility.Visible : Visibility.Collapsed;
    }

    protected override void Set(string name)
    {
        if (name == "reveal") Layout();
        else if (name != "transition") Common(name);
    }

    protected override void Place() => Put(frame, Kid("child"));
}

sealed class CenterNode : Node
{
    Grid grid = null!;

    protected override FrameworkElement Make()
    {
        grid = new Grid();
        foreach (var w in new[] { new GridLength(1, GridUnitType.Star), GridLength.Auto, new GridLength(1, GridUnitType.Star) }) grid.ColumnDefinitions.Add(new ColumnDefinition { Width = w });
        return new Border { Child = grid };
    }

    protected override void Place()
    {
        Fill(grid, Kids.Select(k => k.It.El));
        foreach (var (slot, k) in Kids)
        {
            Grid.SetColumn(k.El, slot switch { "start" => 0, "center" => 1, _ => 2 });
            k.El.HorizontalAlignment = slot switch { "start" => HorizontalAlignment.Left, "center" => HorizontalAlignment.Center, _ => HorizontalAlignment.Right };
        }
    }
}

sealed class ClampNode : Node
{
    ClampPanel panel = null!;

    protected override FrameworkElement Make() => panel = new ClampPanel();

    protected override void Set(string name)
    {
        if (name == "most")
        {
            panel.Most = Num("most", double.PositiveInfinity);
            panel.InvalidateMeasure();
        }
        else if (name != "tight") Common(name);
    }

    protected override void Place() => Fill(panel, KidsAt("child").Select(k => k.El));
}
