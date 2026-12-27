using System.Text.Json;
using System.Text.Json.Nodes;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Voffice;

/// <summary>Groups of settings under each other.</summary>
sealed class PageNode : Node
{
    BoxPanel panel = null!;

    protected override FrameworkElement Make()
    {
        panel = new BoxPanel { Down = true, Gap = 22 };
        return new ScrollViewer { Content = new Border { Child = panel, Padding = new Thickness(24, 8, 24, 24), MaxWidth = 720 }, VerticalScrollBarVisibility = ScrollBarVisibility.Auto };
    }

    protected override void Set(string name)
    {
        if (name is not ("title" or "icon")) Common(name);
    }

    protected override void Place() => Fill(panel, KidsAt("item").Select(k => k.El));

    /// <summary>Shows only the lines that have these letters.</summary>
    public void Find(string t)
    {
        foreach (var g in KidsAt("item"))
        {
            var any = false;
            foreach (var r in g.KidsAt("item"))
            {
                var hit = t.Length == 0 || $"{g.Text("title")} {r.Text("title")} {r.Text("subtitle")}".Contains(t, StringComparison.CurrentCultureIgnoreCase);
                r.El.Visibility = hit && r.Visible ? Visibility.Visible : Visibility.Collapsed;
                any |= hit && r.Visible;
            }
            g.El.Visibility = any || t.Length == 0 && g.Visible ? Visibility.Visible : Visibility.Collapsed;
        }
    }
}

/// <summary>A title with lines under it, as in the settings of Windows.</summary>
sealed class GroupNode : Node
{
    TextBlock title = null!, words = null!;
    BoxPanel rows = null!;
    Border more = null!;

    protected override FrameworkElement Make()
    {
        title = new TextBlock { FontWeight = new global::Windows.UI.Text.FontWeight(600), TextWrapping = TextWrapping.Wrap, Visibility = Visibility.Collapsed, VerticalAlignment = VerticalAlignment.Center };
        AutomationProperties.SetHeadingLevel(title, AutomationHeadingLevel.Level2);
        words = new TextBlock { FontSize = 12, TextWrapping = TextWrapping.Wrap, Visibility = Visibility.Collapsed };
        more = new Border { HorizontalAlignment = HorizontalAlignment.Right };
        var head = new Grid();
        head.ColumnDefinitions.Add(new ColumnDefinition());
        head.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        var t = new StackPanel { Spacing = 2, VerticalAlignment = VerticalAlignment.Center };
        t.Children.Add(title);
        t.Children.Add(words);
        Grid.SetColumn(more, 1);
        head.Children.Add(t);
        head.Children.Add(more);
        rows = new BoxPanel { Down = true, Gap = 3 };
        var all = new BoxPanel { Down = true, Gap = 8 };
        all.Children.Add(head);
        all.Children.Add(rows);
        return new Border { Child = all };
    }

    protected override void Style() => words.Foreground = Look.Brush("ink2");

    protected override void Set(string name)
    {
        if (name == "title") (title.Text, title.Visibility) = (Text("title") ?? "", string.IsNullOrEmpty(Text("title")) ? Visibility.Collapsed : Visibility.Visible);
        else if (name == "description") (words.Text, words.Visibility) = (Text("description") ?? "", string.IsNullOrEmpty(Text("description")) ? Visibility.Collapsed : Visibility.Visible);
        else Common(name);
    }

    protected override void Place()
    {
        Fill(rows, KidsAt("item").Select(k => k.El));
        Put(more, Kid("suffix"));
    }

    public override void PartChanged(Node part)
    {
        if (Shown) rows.InvalidateMeasure();
    }
}

/// <summary>A line of a form: what it is on the left, and the control on the right.</summary>
class RowNode : Node
{
    /// <summary>A line that does something is a button for the keyboard and for screen readers.</summary>
    protected Grid Line = null!;
    TextBlock title = null!, words = null!;
    BoxPanel start = null!, end = null!;
    Border main = null!;
    Button? press;

    /// <summary>The control of this kind of line.</summary>
    protected virtual FrameworkElement? Control() => null;
    /// <summary>The control is under the title and as wide as the line.</summary>
    protected virtual bool Wide => false;
    /// <summary>A click on the line goes to the control.</summary>
    protected virtual void Press() => Send("click");

    protected override FrameworkElement Make()
    {
        title = new TextBlock { TextWrapping = TextWrapping.Wrap };
        words = new TextBlock { FontSize = 12, TextWrapping = TextWrapping.Wrap, Visibility = Visibility.Collapsed };
        var t = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 8, 12, 8) };
        t.Children.Add(title);
        t.Children.Add(words);
        (start, end) = (new BoxPanel { Gap = 8, Margin = new Thickness(0, 0, 0, 0), VerticalAlignment = VerticalAlignment.Center }, new BoxPanel { Gap = 8, VerticalAlignment = VerticalAlignment.Center });
        main = new Border { VerticalAlignment = VerticalAlignment.Center };
        if (Control() is { } c)
        {
            AutomationProperties.SetName(c, Text("title") ?? "");
            main.Child = c;
        }
        Line = new Grid { MinHeight = 52, Padding = new Thickness(16, 0, 12, 0), Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent) };
        for (var i = 0; i < 4; i++) Line.ColumnDefinitions.Add(new ColumnDefinition { Width = i == (Wide ? 2 : 1) ? new GridLength(1, GridUnitType.Star) : GridLength.Auto });
        Grid.SetColumn(t, 1);
        Grid.SetColumn(main, 2);
        Grid.SetColumn(end, 3);
        if (Wide)
        {
            t.Width = 170;
            main.Margin = new Thickness(0, 6, 8, 6);
        }
        foreach (var e in new FrameworkElement[] { start, t, main, end }) Line.Children.Add(e);
        return new Border { Child = Line, CornerRadius = new CornerRadius(4), BorderThickness = new Thickness(1) };
    }

    protected Border Card => (Border)El0;

    protected override void Style()
    {
        Card.Background = Look.System("CardBackgroundFillColorDefaultBrush", Card);
        Card.BorderBrush = Look.System("CardStrokeColorDefaultBrush", Card);
        words.Foreground = Look.Brush("ink2");
        title.Foreground = Has("error") ? Look.Brush("error") : Look.Brush("ink");
    }

    protected override void Set(string name)
    {
        switch (name)
        {
            case "title":
                title.Text = Text("title") ?? "";
                if (main.Child is { } c) AutomationProperties.SetName(c, title.Text);
                if (press is not null) AutomationProperties.SetName(press, title.Text);
                break;
            case "subtitle":
                (words.Text, words.Visibility) = (Text("subtitle") ?? "", string.IsNullOrEmpty(Text("subtitle")) ? Visibility.Collapsed : Visibility.Visible);
                break;
            case "selectable":
                words.IsTextSelectionEnabled = Flag("selectable");
                break;
            case "activatable":
                Touch();
                break;
            case "sensitive":
                Line.Opacity = Flag("sensitive", true) ? 1 : 0.5;
                foreach (var k in Line.Children.OfType<Border>().Select(b => b.Child).OfType<Control>()) k.IsEnabled = Flag("sensitive", true);
                break;
            case "markup" or "icon":
                break;
            default:
                Common(name);
                break;
        }
    }

    void Touch()
    {
        var on = Flag("activatable") || Kid("target-widget") is not null;
        if (on && press is null)
        {
            press = new Button { Style = Look.Own<Style>("FlatButton"), HorizontalAlignment = HorizontalAlignment.Stretch, VerticalAlignment = VerticalAlignment.Stretch, Margin = new Thickness(-16, 0, -12, 0) };
            AutomationProperties.SetName(press, Text("title") ?? "");
            press.Click += (_, _) => Press();
            Grid.SetColumnSpan(press, 4);
            Line.Children.Insert(0, press);
            foreach (var e in Line.Children.Skip(1).OfType<StackPanel>()) e.IsHitTestVisible = false;
        }
        if (press is not null) press.Visibility = on ? Visibility.Visible : Visibility.Collapsed;
    }

    protected override void Place()
    {
        Fill(start, KidsAt("start").Select(k => k.El));
        Fill(end, KidsAt("end").Select(k => k.El));
        start.Margin = new Thickness(0, 0, start.Children.Count > 0 ? 12 : 0, 0);
        Touch();
    }

    public override void PartChanged(Node part)
    {
        if (!Shown) return;
        start.InvalidateMeasure();
        end.InvalidateMeasure();
    }

    public override Control? Keys => main.Child as Control ?? press;
}

sealed class SwitchNode : RowNode
{
    ToggleSwitch box = null!;

    protected override FrameworkElement Control()
    {
        box = new ToggleSwitch { OnContent = "", OffContent = "", MinWidth = 0, Margin = new Thickness(0, 0, -6, 0) };
        box.Toggled += (_, _) =>
        {
            if (box.IsOn != Flag("active")) Send("switched", new JsonObject { ["on"] = box.IsOn });
        };
        return box;
    }

    protected override void Set(string name)
    {
        if (name == "active") box.IsOn = Flag("active");
        else base.Set(name);
    }

    protected override void Press() => box.IsOn = !box.IsOn;
}

sealed class ComboNode : RowNode
{
    ComboBox box = null!;

    protected override FrameworkElement Control() => box = ChoiceNode.Choice(this);

    protected override void Set(string name)
    {
        if (!ChoiceNode.Choose(this, box, name)) base.Set(name);
    }

    protected override void Layout()
    {
        base.Layout();
        if (Raw("selected") is null) ChoiceNode.Choose(this, box, "selected");
    }
}

sealed class SpinNode : RowNode
{
    NumberBox box = null!;

    protected override FrameworkElement Control()
    {
        box = new NumberBox { SpinButtonPlacementMode = NumberBoxSpinButtonPlacementMode.Compact, MinWidth = 110, ValidationMode = NumberBoxValidationMode.InvalidInputOverwritten };
        box.ValueChanged += (_, e) =>
        {
            if (!double.IsNaN(e.NewValue) && Math.Abs(e.NewValue - Num("value")) > 1e-9) Send("value", new JsonObject { ["to"] = e.NewValue });
        };
        return box;
    }

    protected override void Set(string name)
    {
        switch (name)
        {
            case "min":
                box.Minimum = Num("min");
                break;
            case "max":
                box.Maximum = Num("max");
                break;
            case "step":
                box.SmallChange = Num("step", 1);
                break;
            case "digits":
                box.NumberFormatter = new global::Windows.Globalization.NumberFormatting.DecimalFormatter { FractionDigits = (int)Num("digits"), IntegerDigits = 1, IsGrouped = false };
                break;
            case "value":
                box.Value = Num("value");
                break;
            default:
                base.Set(name);
                break;
        }
    }
}

/// <summary>A line with a field.</summary>
sealed class EntryRowNode : RowNode
{
    TextBox? box;
    PasswordBox? secret;
    Button? apply;

    protected override bool Wide => true;

    protected override FrameworkElement Control()
    {
        void Keyed(object _, Microsoft.UI.Xaml.Input.KeyRoutedEventArgs e)
        {
            if (e.Key != global::Windows.System.VirtualKey.Enter) return;
            e.Handled = true;
            if (Flag("apply")) Send("apply");
            else Send("enter");
        }
        if (Class == "PasswordEntryRow")
        {
            secret = new PasswordBox();
            secret.PasswordChanged += (_, _) => Told(secret.Password);
            secret.KeyDown += Keyed;
            return secret;
        }
        box = new TextBox();
        box.TextChanged += (_, _) => Told(box.Text);
        box.KeyDown += Keyed;
        if (!Flag("apply")) return box;
        apply = new Button { Content = Icons.Make("object-select-symbolic", 14), Style = Look.Own<Style>("FlatButton"), IsEnabled = false };
        AutomationProperties.SetName(apply, "Use this text");
        apply.Click += (_, _) =>
        {
            Send("apply");
            apply.IsEnabled = false;
        };
        var g = new Grid { ColumnSpacing = 4 };
        g.ColumnDefinitions.Add(new ColumnDefinition());
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        Grid.SetColumn(apply, 1);
        g.Children.Add(box);
        g.Children.Add(apply);
        return g;
    }

    public override Control? Keys => (Control?)box ?? secret;

    void Told(string t)
    {
        if (t == (Text("text") ?? "")) return;
        if (apply is not null) apply.IsEnabled = true;
        Send("text", new JsonObject { ["text"] = t });
    }

    protected override void Set(string name)
    {
        var t = Text("text") ?? "";
        switch (name)
        {
            case "text":
                if (box is not null && box.Text != t) box.Text = t;
                if (secret is not null && secret.Password != t) secret.Password = t;
                break;
            case "title":
                base.Set(name);
                if (Keys is { } k) AutomationProperties.SetName(k, Text("title") ?? "");
                break;
            case "apply" or "default-key" or "purpose" or "peek":
                break;
            default:
                base.Set(name);
                break;
        }
    }

    protected override void Style()
    {
        base.Style();
        foreach (var b in new Control?[] { box, secret })
        {
            if (b is null) continue;
            if (Has("error")) b.BorderBrush = Look.Brush("error");
            else b.ClearValue(Microsoft.UI.Xaml.Controls.Control.BorderBrushProperty);
        }
    }

    public override void Call(string name, JsonElement v)
    {
        if (name == "select" && Shown && box is not null) Chars.Select(box, v);
    }
}

/// <summary>A line that opens to show more lines.</summary>
sealed class ExpanderNode : Node
{
    Expander box = null!;
    BoxPanel rows = null!, ends = null!;
    TextBlock title = null!, words = null!;
    ToggleSwitch? on;

    protected override FrameworkElement Make()
    {
        title = new TextBlock();
        words = new TextBlock { FontSize = 12, TextWrapping = TextWrapping.Wrap, Visibility = Visibility.Collapsed };
        var t = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 8, 8, 8) };
        t.Children.Add(title);
        t.Children.Add(words);
        ends = new BoxPanel { Gap = 8, VerticalAlignment = VerticalAlignment.Center };
        var head = new Grid { MinHeight = 44 };
        head.ColumnDefinitions.Add(new ColumnDefinition());
        head.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        head.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        head.Children.Add(t);
        Grid.SetColumn(ends, 1);
        head.Children.Add(ends);
        if (Flag("switch"))
        {
            on = new ToggleSwitch { OnContent = "", OffContent = "", MinWidth = 0 };
            on.Toggled += (_, _) =>
            {
                if (on.IsOn != Flag("active")) Send("switched", new JsonObject { ["on"] = on.IsOn });
            };
            Grid.SetColumn(on, 2);
            head.Children.Add(on);
        }
        rows = new BoxPanel { Down = true, Gap = 3 };
        box = new Expander { Header = head, Content = rows, HorizontalAlignment = HorizontalAlignment.Stretch, HorizontalContentAlignment = HorizontalAlignment.Stretch };
        box.Expanding += (_, _) => Told(true);
        box.Collapsed += (_, _) => Told(false);
        return box;
    }

    void Told(bool open)
    {
        if (open != Flag("expanded")) Send("expanded", new JsonObject { ["on"] = open });
    }

    protected override void Style() => words.Foreground = Look.Brush("ink2");

    protected override void Set(string name)
    {
        switch (name)
        {
            case "title":
                title.Text = Text("title") ?? "";
                AutomationProperties.SetName(box, title.Text);
                if (on is not null) AutomationProperties.SetName(on, title.Text);
                break;
            case "subtitle":
                (words.Text, words.Visibility) = (Text("subtitle") ?? "", string.IsNullOrEmpty(Text("subtitle")) ? Visibility.Collapsed : Visibility.Visible);
                break;
            case "expanded":
                box.IsExpanded = Flag("expanded");
                break;
            case "active":
                if (on is not null) on.IsOn = Flag("active");
                rows.Opacity = on is null || Flag("active") ? 1 : 0.5;
                break;
            case "switch":
                break;
            default:
                Common(name);
                break;
        }
    }

    protected override void Place()
    {
        Fill(rows, KidsAt("row").Select(k => k.El));
        Fill(ends, KidsAt("end").Select(k => k.El));
    }

    public override void PartChanged(Node part)
    {
        if (Shown) rows.InvalidateMeasure();
    }
}
