using System.Text.Json;
using System.Text.Json.Nodes;
using Microsoft.UI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Animation;

namespace Voffice;

/// <summary>A dialog over the window: the window goes dim, the card is in the middle, and the focus stays in it.</summary>
abstract partial class DialogBase : Node
{
    /// <summary>The layer. It is a control, so that a screen reader says that a dialog came.</summary>
    protected sealed partial class Layer : UserControl
    {
        public string Title = "";
        protected override AutomationPeer OnCreateAutomationPeer() => new Peer(this);
        sealed partial class Peer(Layer owner) : FrameworkElementAutomationPeer(owner)
        {
            protected override AutomationControlType GetAutomationControlTypeCore() => AutomationControlType.Window;
            protected override string GetNameCore() => ((Layer)Owner).Title;
            protected override bool IsDialogCore() => true;
        }
    }

    protected Layer Cover = null!;
    protected Border Card = null!;
    public Control? Before;

    /// <summary>What is in the card.</summary>
    protected abstract FrameworkElement Body();
    protected virtual double Width => Num("width", 480);

    protected override FrameworkElement Make()
    {
        Card = new Border { CornerRadius = new CornerRadius(8), BorderThickness = new Thickness(1), HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(16, 56, 16, 24), Shadow = new ThemeShadow(), Translation = new global::System.Numerics.Vector3(0, 0, 48) };
        var dim = new Border();
        var g = new Grid();
        g.Children.Add(dim);
        g.Children.Add(Card);
        Cover = new Layer { Content = g, IsTabStop = false, TabFocusNavigation = KeyboardNavigationMode.Cycle, Title = Text("title") ?? Text("heading") ?? "" };
        Cover.LosingFocus += (_, e) =>
        {
            // The window under the dialog gets no focus while the dialog is there. A menu of the dialog can have it.
            if (e.NewFocusedElement is DependencyObject to && Cover.IsLoaded && Under(to)) e.TryCancel();
        };
        Card.Child = Body();
        dim.Background = Look.System("SmokeFillColorDefaultBrush", dim) ?? new SolidColorBrush(Look.Hex(0, 77));
        dim.Tapped += (_, _) => { };
        return Cover;
    }

    /// <summary>In the window but not in a dialog.</summary>
    bool Under(DependencyObject to)
    {
        for (var d = to; d is not null; d = VisualTreeHelper.GetParent(d))
        {
            if (d is Layer) return false;
            if (d is FrameworkElement f && Parent is { Shown: true } w && ReferenceEquals(f, w.El)) return true;
        }
        return false;
    }

    public Button CloseButton()
    {
        var x = new Button { Content = Icons.Make("window-close-symbolic", 12), Style = Look.Own<Style>("FlatButton"), VerticalAlignment = VerticalAlignment.Center };
        AutomationProperties.SetName(x, "Close");
        ToolTipService.SetToolTip(x, "Close (Esc)");
        x.Click += (_, _) => Send("close");
        return x;
    }

    protected override void Style()
    {
        Card.Background = Look.System("SolidBackgroundFillColorBaseBrush", Card);
        Card.BorderBrush = Look.System("SurfaceStrokeColorDefaultBrush", Card);
    }

    protected override void Layout()
    {
        Cover.Visibility = Visible ? Visibility.Visible : Visibility.Collapsed;
        Card.Width = double.NaN;
        Card.MaxWidth = Width;
        Card.HorizontalAlignment = HorizontalAlignment.Center;
        // As wide as it wants to be, but never wider than the window.
        void Fit()
        {
            var room = Cover.ActualWidth - 32;
            if (Flag("natural"))
            {
                if (room > 0) (Card.MaxWidth, Card.MaxHeight) = (room, Math.Max(80, Cover.ActualHeight - 80));
                return;
            }
            if (room > 0) Card.Width = Math.Min(Width, room);
            if (Num("height") > 0 && Cover.ActualHeight > 0) Card.Height = Math.Min(Num("height"), Cover.ActualHeight - 80);
        }
        Cover.SizeChanged += (_, e) =>
        {
            Fit();
            Send("size", new JsonObject { ["w"] = Card.Width is > 0 and var w ? w : e.NewSize.Width - 32, ["h"] = e.NewSize.Height - 80 });
        };
        Fit();
    }

    protected override void Set(string name)
    {
        if (name is "title" or "heading") Cover.Title = Text(name) ?? "";
        else if (name is not ("width" or "height" or "can-close" or "natural" or "first-focus" or "default-widget" or "default" or "close")) Common(name);
    }

    /// <summary>It is on the screen now: the first field or the button that Enter presses gets the focus.</summary>
    public void Came()
    {
        Later.Loaded(Cover, () =>
        {
            if (Ref("first-focus") is { } f && f.Shown) f.Focus();
            else if (First() is { } c) c.Focus(FocusState.Programmatic);
            else (FocusManager.FindFirstFocusableElement(Card) as Control)?.Focus(FocusState.Programmatic);
        });
        if (!Answers.Animations) return;
        var t = new ScaleTransform { ScaleX = 1.04, ScaleY = 1.04 };
        Card.RenderTransform = t;
        Card.RenderTransformOrigin = new global::Windows.Foundation.Point(0.5, 0.5);
        var s = new Storyboard();
        void Add(DependencyObject o, string p, double from, double to)
        {
            var a = new DoubleAnimation { From = from, To = to, Duration = TimeSpan.FromMilliseconds(170), EasingFunction = new CubicEase { EasingMode = EasingMode.EaseOut } };
            Storyboard.SetTarget(a, o);
            Storyboard.SetTargetProperty(a, p);
            s.Children.Add(a);
        }
        Add(t, "ScaleX", 1.04, 1);
        Add(t, "ScaleY", 1.04, 1);
        Add(Cover, "Opacity", 0, 1);
        s.Begin();
    }

    protected virtual Control? First() => null;

    public void Back()
    {
        if (Before is { IsLoaded: true } b) b.Focus(FocusState.Programmatic);
        Before = null;
    }
}

sealed class DialogNode : DialogBase
{
    Border inner = null!;

    protected override FrameworkElement Body() => inner = new Border();

    protected override void Place()
    {
        var k = Kid("child");
        if (k is null) return;
        if (k is BarsNode)
        {
            Put(inner, k);
            return;
        }
        // Without a bar of its own it gets the title and the way out.
        var head = new Grid { Height = 48, Padding = new Thickness(20, 0, 8, 0) };
        head.Children.Add(new TextBlock { Text = Text("title") ?? "", FontWeight = new global::Windows.UI.Text.FontWeight(600), FontSize = 16, VerticalAlignment = VerticalAlignment.Center });
        var x = CloseButton();
        x.HorizontalAlignment = HorizontalAlignment.Right;
        head.Children.Add(x);
        Detach(k.El);
        var all = new Grid();
        all.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        all.RowDefinitions.Add(new RowDefinition());
        Grid.SetRow(k.El, 1);
        all.Children.Add(head);
        all.Children.Add(k.El);
        inner.Child = all;
    }
}

/// <summary>A question with its answers in a row at the bottom, as the dialogs of Windows have them.</summary>
sealed class AlertNode : DialogBase
{
    TextBlock title = null!, words = null!;
    Border extra = null!;
    Grid answers = null!;

    protected override double Width => Kid("extra") is null ? 440 : 520;

    protected override FrameworkElement Body()
    {
        title = new TextBlock { FontSize = 20, FontWeight = new global::Windows.UI.Text.FontWeight(600), TextWrapping = TextWrapping.Wrap };
        AutomationProperties.SetHeadingLevel(title, AutomationHeadingLevel.Level1);
        words = new TextBlock { TextWrapping = TextWrapping.Wrap, IsTextSelectionEnabled = false };
        extra = new Border();
        var top = new StackPanel { Spacing = 12, Margin = new Thickness(24, 22, 24, 22) };
        foreach (var e in new FrameworkElement[] { title, words, extra }) top.Children.Add(e);
        answers = new Grid { ColumnSpacing = 8, Padding = new Thickness(24, 20, 24, 24), BorderThickness = new Thickness(0, 1, 0, 0) };
        var all = new Grid();
        all.RowDefinitions.Add(new RowDefinition());
        all.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        var s = new ScrollViewer { Content = top, VerticalScrollBarVisibility = ScrollBarVisibility.Auto };
        Grid.SetRow(answers, 1);
        all.Children.Add(s);
        all.Children.Add(answers);
        return all;
    }

    protected override void Style()
    {
        base.Style();
        // The upper part is lighter than the row of the buttons.
        ((Grid)Card.Child).Background = Look.System("LayerFillColorAltBrush", Card);
        answers.Background = Look.System("SolidBackgroundFillColorBaseBrush", Card);
        answers.BorderBrush = Look.System("CardStrokeColorDefaultBrush", Card);
        ((Grid)Card.Child).CornerRadius = new CornerRadius(7);
    }

    protected override void Set(string name)
    {
        if (name == "heading")
        {
            title.Text = Text(name) ?? "";
            Cover.Title = title.Text;
        }
        else if (name == "body") (words.Text, words.Visibility) = (Text(name) ?? "", string.IsNullOrEmpty(Text(name)) ? Visibility.Collapsed : Visibility.Visible);
        else if (name == "default") Buttons();
        else base.Set(name);
    }

    readonly Dictionary<Node, Button> made = [];

    protected override void Place()
    {
        Put(extra, Kid("extra"));
        extra.Visibility = Kid("extra") is null ? Visibility.Collapsed : Visibility.Visible;
        Buttons();
    }

    void Buttons()
    {
        var l = KidsAt("answer").ToList();
        answers.Children.Clear();
        answers.ColumnDefinitions.Clear();
        answers.RowDefinitions.Clear();
        // Long words, or many answers: under each other.
        var under = l.Count > 3 || l.Any(a => (a.Text("label") ?? "").Length > 22 && l.Count > 1);
        for (var i = 0; i < l.Count; i++)
        {
            var a = l[i];
            var b = new Button { Content = new TextBlock { Text = a.Text("label") ?? "", TextTrimming = TextTrimming.CharacterEllipsis }, HorizontalAlignment = HorizontalAlignment.Stretch, IsEnabled = a.Flag("sensitive", true) };
            if (a.Text("look") == "destructive") b.Style = Look.Own<Style>("DangerButton");
            else if (a.Text("look") == "suggested" || a.Text("answer") == Text("default") && !l.Any(x => x.Text("look") is "suggested" or "destructive")) b.Style = (Style)Application.Current.Resources["AccentButtonStyle"];
            b.HorizontalAlignment = HorizontalAlignment.Stretch;
            b.Click += (_, _) => a.Send("click");
            made[a] = b;
            if (under)
            {
                answers.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
                answers.RowSpacing = 8;
                Grid.SetRow(b, l.Count - 1 - i);
            }
            else
            {
                answers.ColumnDefinitions.Add(new ColumnDefinition());
                // The usual order of Windows: the thing to do first, then the way out.
                Grid.SetColumn(b, l.Count - 1 - i);
            }
            b.TabIndex = l.Count - i;
            answers.Children.Add(b);
        }
        if (l.Count == 1 && !under)
        {
            answers.ColumnDefinitions.Insert(0, new ColumnDefinition());
            Grid.SetColumn(made[l[0]], 1);
        }
    }

    /// <summary>An answer that is now allowed, or not any more.</summary>
    public override void PartChanged(Node part)
    {
        if (made.TryGetValue(part, out var b)) b.IsEnabled = part.Flag("sensitive", true);
    }

    protected override Control? First()
    {
        if (Kid("extra") is not null && FocusManager.FindFirstFocusableElement(extra) is Control c) return c;
        return KidsAt("answer").Where(a => a.Text("answer") == Text("default")).Select(a => made.GetValueOrDefault(a)).FirstOrDefault();
    }
}

/// <summary>Pages of settings, with a field to find a line.</summary>
sealed class PreferencesNode : DialogBase
{
    Grid pages = null!;

    protected override double Width => Num("width", 640);

    protected override FrameworkElement Body()
    {
        var head = new Grid { Height = 52, Padding = new Thickness(24, 0, 8, 0), ColumnSpacing = 12 };
        foreach (var w in new[] { GridLength.Auto, new GridLength(1, GridUnitType.Star), GridLength.Auto }) head.ColumnDefinitions.Add(new ColumnDefinition { Width = w });
        head.Children.Add(new TextBlock { Text = Text("title") ?? "", FontWeight = new global::Windows.UI.Text.FontWeight(600), FontSize = 18, VerticalAlignment = VerticalAlignment.Center });
        if (Flag("search"))
        {
            var f = new AutoSuggestBox { QueryIcon = new SymbolIcon(Symbol.Find), PlaceholderText = "Find", VerticalAlignment = VerticalAlignment.Center, HorizontalAlignment = HorizontalAlignment.Right, Width = 220 };
            AutomationProperties.SetName(f, "Find");
            f.TextChanged += (_, _) =>
            {
                foreach (var p in KidsAt("page").OfType<PageNode>()) p.Find(f.Text.Trim());
            };
            Grid.SetColumn(f, 1);
            head.Children.Add(f);
        }
        var x = CloseButton();
        Grid.SetColumn(x, 2);
        head.Children.Add(x);
        pages = new Grid();
        var all = new Grid();
        all.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        all.RowDefinitions.Add(new RowDefinition());
        Grid.SetRow(pages, 1);
        all.Children.Add(head);
        all.Children.Add(pages);
        return all;
    }

    protected override void Place() => Fill(pages, KidsAt("page").Select(k => k.El));
}

/// <summary>The program, its version, and the licences of what is in it.</summary>
sealed class AboutNode : DialogBase
{
    protected override double Width => 460;

    protected override FrameworkElement Body()
    {
        var p = new StackPanel { Spacing = 6, Margin = new Thickness(24) };
        void Say(string? t, double size = 14, bool bold = false, bool soft = false)
        {
            if (string.IsNullOrEmpty(t)) return;
            var b = new TextBlock { Text = t, FontSize = size, TextWrapping = TextWrapping.Wrap, TextAlignment = TextAlignment.Center, FontWeight = new global::Windows.UI.Text.FontWeight((ushort)(bold ? 600 : 400)) };
            if (soft) b.Foreground = Look.Brush("ink2");
            p.Children.Add(b);
        }
        p.Children.Add(new Image { Source = new Microsoft.UI.Xaml.Media.Imaging.BitmapImage(new Uri(Path.Combine(AppContext.BaseDirectory, "Voffice.ico"))) { DecodePixelWidth = 128 }, Width = 96, Height = 96, HorizontalAlignment = HorizontalAlignment.Center });
        Say(Text("title") ?? "Voffice", 26, true);
        Say(Text("developer"), 14, false, true);
        Say(Text("version"), 13, true);
        Say(Text("comments"));
        Say(Text("license"), 12, false, true);
        if (Raw("legal") is { ValueKind: JsonValueKind.Array } l)
        {
            var parts = new BoxPanel { Down = true, Gap = 3, Margin = new Thickness(0, 14, 0, 0) };
            foreach (var x in l.EnumerateArray())
            {
                string? S(int i) => x[i].ValueKind == JsonValueKind.String ? x[i].GetString() : null;
                parts.Children.Add(new Expander { Header = S(0) ?? "", HorizontalAlignment = HorizontalAlignment.Stretch, Content = new TextBlock { Text = $"{S(1)}\n\n{S(2)}".Trim(), TextWrapping = TextWrapping.Wrap, FontSize = 12, IsTextSelectionEnabled = true } });
            }
            p.Children.Add(parts);
        }
        var g = new Grid();
        g.Children.Add(new ScrollViewer { Content = p, VerticalScrollBarVisibility = ScrollBarVisibility.Auto });
        var c = CloseButton();
        (c.HorizontalAlignment, c.VerticalAlignment, c.Margin) = (HorizontalAlignment.Right, VerticalAlignment.Top, new Thickness(8));
        g.Children.Add(c);
        return g;
    }
}

/// <summary>The picker for a colour that no list has.</summary>
static class Colours
{
    public static async Task<uint?> Ask(WindowNode w, string title, string? first, bool alpha)
    {
        var p = new ColorPicker { IsAlphaEnabled = alpha, IsMoreButtonVisible = false, IsColorSpectrumVisible = true };
        if (first is { Length: 9 }) p.Color = Look.Hex(Convert.ToUInt32(first[3..], 16), Convert.ToByte(first[1..3], 16));
        var d = new ContentDialog { XamlRoot = w.El.XamlRoot, Title = title, Content = p, PrimaryButtonText = "Use this colour", CloseButtonText = "Cancel", DefaultButton = ContentDialogButton.Primary, RequestedTheme = Look.Dark ? ElementTheme.Dark : ElementTheme.Light };
        if (await d.ShowAsync() != ContentDialogResult.Primary) return null;
        var c = p.Color;
        return (uint)(c.A << 24 | c.R << 16 | c.G << 8 | c.B);
    }
}
