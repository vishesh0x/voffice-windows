using Microsoft.UI;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.Media;
using Windows.UI;
using Windows.UI.Text;

namespace Voffice;

/// <summary>What the classes of a widget say about its look, as controls of Windows. The colours are the ones of the paper look.</summary>
static class Look
{
    public static bool Dark { get; private set; }
    public static bool Contrast { get; private set; }

    public static readonly FontFamily Mono = new("ms-appx:///fonts/PaperMono.ttf#Paper Mono,Cascadia Mono,Consolas");
    public static readonly FontFamily Words = new("ms-appx:///fonts/AtkinsonHyperlegibleNext.ttf#Atkinson Hyperlegible Next,Segoe UI Variable,Segoe UI");
    public static readonly FontFamily Serif = new("Cambria Math,Cambria");

    static readonly Dictionary<string, (uint Light, uint Dark)> colours = new()
    {
        ["paper"] = (0xF7F5F0, 0x141311), ["ink"] = (0x1A1917, 0xEDEAE3), ["ink2"] = (0x5C5850, 0xB3AEA4), ["rule"] = (0xC9C3B6, 0x45423D), ["rule-strong"] = (0x8C877D, 0x85807A),
        ["desk"] = (0xE7E3DA, 0x0F0E0D), ["card"] = (0xFFFFFF, 0x1B1A18), ["red"] = (0xC4421A, 0xC94E22), ["red-text"] = (0xC4421A, 0xFF8F66), ["red-wash"] = (0xF9DCD0, 0x5C1E08),
        ["doc"] = (0x2B5BA6, 0x9DB8E8), ["sheet"] = (0x2B7148, 0x8FCBA4), ["slides"] = (0xB9531E, 0xF0A57E), ["pdf"] = (0xAF2A22, 0xEFA39C), ["text"] = (0x5C5850, 0xB3AEA4), ["pic"] = (0x6E4C9A, 0xC6B0E6),
        ["on-sticker"] = (0xFFFFFF, 0x141311), ["error"] = (0xB3261E, 0xFF9A8F),
    };
    static readonly Dictionary<string, SolidColorBrush> made = [];

    /// <summary>The colours that the library works out, which are other ones when the person wants more contrast.</summary>
    public static void Palette(string name, string hex)
    {
        var c = Convert.ToUInt32(hex.TrimStart('#'), 16);
        if (colours.TryGetValue(name, out var old)) colours[name] = Dark ? (old.Light, c) : (c, old.Dark);
        made.Clear();
    }

    public static Color Hex(uint c, byte alpha = 255) => Color.FromArgb(alpha, (byte)(c >> 16), (byte)(c >> 8), (byte)c);

    public static SolidColorBrush Brush(string name)
    {
        if (made.TryGetValue(name, out var b)) return b;
        var (l, d) = colours[name];
        return made[name] = new SolidColorBrush(Hex(Dark ? d : l));
    }

    static ResourceDictionary? own;

    public static void Start(Application app)
    {
        using var s = typeof(Look).Assembly.GetManifestResourceStream("Look.xml")!;
        own = (ResourceDictionary)XamlReader.Load(new StreamReader(s).ReadToEnd());
        app.Resources.MergedDictionaries.Add(own);
    }

    public static T Own<T>(string key) where T : class => (T)own![key];

    /// <summary>A resource of Windows, such as the brush of a card.</summary>
    public static Brush? System(string key, FrameworkElement at) => Application.Current.Resources.TryGetValue(key, out var v) ? v as Brush : null;

    public static void Theme(bool dark, bool contrast)
    {
        (Dark, Contrast) = (dark, contrast);
        made.Clear();
    }

    /// <summary>The pictures and texts that take their colours from here get them again.</summary>
    public static void Again()
    {
        foreach (var n in Link.All.Where(n => n.Shown).ToArray()) n.Again();
    }

    static Thickness T(double x, double y) => new(x, y, x, y);

    public static void Apply(Node n, FrameworkElement e)
    {
        switch (e)
        {
            case TextBlock t:
                Words_(n, t);
                break;
            case Border b:
                Box(n, b);
                break;
            case ButtonBase b:
                Button(n, b);
                break;
            case TextBox t:
                Field(n, t);
                break;
        }
    }

    static void Words_(Node n, TextBlock t)
    {
        t.ClearValue(TextBlock.ForegroundProperty);
        t.FontSize = 14;
        t.FontWeight = new FontWeight(400);
        t.CharacterSpacing = 0;
        if (n.Has("mono") || n.Has("folio") || n.Has("data") || n.Has("function-name") || n.Has("call-tip")) t.FontFamily = Mono;
        if (n.Has("name") || n.Has("words")) t.FontFamily = Words;
        if (n.Has("name")) t.FontWeight = new FontWeight(500);
        if (n.Has("words") || n.Has("data") || n.Has("call-tip") || n.Has("dim-label")) t.Foreground = Brush("ink2");
        if (n.Has("folio") || n.Has("data") || n.Has("call-tip") || n.Has("caption")) t.FontSize = 12;
        if (n.Has("heading1"))
        {
            (t.FontFamily, t.FontSize, t.FontWeight, t.CharacterSpacing) = (Mono, 26, new FontWeight(600), -20);
            t.Foreground = Brush("ink");
        }
        if (n.Has("heading2") || n.Has("title-4"))
        {
            (t.FontFamily, t.FontSize, t.FontWeight) = (Mono, 16, new FontWeight(600));
            t.Foreground = Brush("ink");
        }
        if (n.Has("label-caps"))
        {
            (t.FontFamily, t.FontSize, t.FontWeight, t.CharacterSpacing) = (Mono, 11, new FontWeight(600), 50);
            t.Foreground = Brush("ink2");
        }
        if (n.Has("keys"))
        {
            (t.FontFamily, t.FontSize) = (Mono, 12.5);
            t.Foreground = Brush("ink2");
        }
        if (n.Has("error")) t.Foreground = Brush("error");
        if (n.Has("function-name")) t.FontWeight = new FontWeight(600);
        if (n.Has("presenter-time")) (t.FontFamily, t.FontSize, t.FontWeight) = (Mono, 27, new FontWeight(600));
        if (n.Has("presenter-count") || n.Has("presenter-clock")) (t.FontFamily, t.FontSize) = (Mono, 16);
        if (Up(n, "presenter")) t.Foreground = new SolidColorBrush(Hex(n.Has("presenter-count") || n.Has("presenter-clock") || n.Has("label-caps") ? 0xC9C2B6u : 0xF4F0E8u));
        if (n.Num("text-scale") is > 0 and var k && Math.Abs(k - 1) > 0.01) t.FontSize *= k;
        if (n.Text("family") is { } f) t.FontFamily = new FontFamily(f);
        if (n.Raw("bold") is not null) t.FontWeight = new FontWeight((ushort)(n.Flag("bold") ? 700 : 400));
        if (n.Raw("italic") is not null) t.FontStyle = n.Flag("italic") ? global::Windows.UI.Text.FontStyle.Italic : global::Windows.UI.Text.FontStyle.Normal;
        if (n.Raw("ink") is not null) t.Foreground = new SolidColorBrush(Hex((uint)n.Num("ink")));
    }

    /// <summary>The coloured label of a kind of file.</summary>
    public static void Sticker(Node n, Border b, TextBlock t)
    {
        b.Background = Brush(new[] { "doc", "sheet", "slides", "pdf", "pic" }.FirstOrDefault(n.Has) ?? "text");
        (t.FontFamily, t.FontSize, t.FontWeight, t.CharacterSpacing, t.Foreground) = (Mono, 9, new FontWeight(700), 90, Brush("on-sticker"));
    }

    public static bool Up(Node? n, string c)
    {
        for (; n is not null; n = n.Parent)
            if (n.Has(c)) return true;
        return false;
    }

    static void Box(Node n, Border b)
    {
        // Without a colour a border does not feel the pointer.
        b.Background = n.Raw("input") is null ? null : new SolidColorBrush(Colors.Transparent);
        b.BorderBrush = null;
        b.BorderThickness = new Thickness(0);
        b.Padding = new Thickness(0);
        b.CornerRadius = new CornerRadius(0);
        void Card(double pad, double round)
        {
            (b.Background, b.BorderBrush, b.BorderThickness, b.Padding, b.CornerRadius) = (Brush("card"), Brush("rule"), new Thickness(1), new Thickness(pad), new CornerRadius(round));
        }
        if (n.Has("paper")) b.Background = Brush("paper");
        if (n.Has("desk") || n.Has("letters") || n.Has("tile-desk")) b.Background = Brush("desk");
        if (n.Has("comment-card")) Card(12, 6);
        if (n.Has("card")) Card(0, 8);
        if (n.Has("floating-bar"))
        {
            Card(12, 8);
            b.Shadow = new ThemeShadow();
            b.Translation = new global::System.Numerics.Vector3(0, 0, 24);
        }
        if (n.Has("formula-hint"))
        {
            Card(4, 6);
            b.Shadow = new ThemeShadow();
            b.Translation = new global::System.Numerics.Vector3(0, 0, 16);
        }
        if (n.Has("side-list")) (b.BorderBrush, b.BorderThickness) = (Brush("rule"), new Thickness(0, 0, 1, 0));
        if (n.Has("format-bar")) b.Padding = T(8, Up(n, "low") ? 1 : 4);
        if (n.Has("left-bar")) (b.Background, b.Padding, b.BorderBrush, b.BorderThickness) = (Brush("red-wash"), T(12, 6), Brush("rule"), new Thickness(0, 0, 0, 1));
        if (n.Has("folio-bar")) (b.Padding, b.BorderBrush, b.BorderThickness, b.MinHeight) = (T(10, 2), Brush("rule"), new Thickness(0, 1, 0, 0), 34);
        if (n.Has("sheet-tabs")) (b.Padding, b.BorderBrush, b.BorderThickness) = (T(6, 0), Brush("rule"), new Thickness(0, 1, 0, 0));
        if (n.Has("formula-bar")) (b.Padding, b.BorderBrush, b.BorderThickness) = (T(8, 4), Brush("rule"), new Thickness(0, 0, 0, 1));
        if (n.Has("formula-box")) (b.Background, b.BorderBrush, b.BorderThickness, b.CornerRadius, b.Padding) = (Brush("card"), Brush("rule"), new Thickness(1), new CornerRadius(4), T(4, 2));
        if (n.Has("help-row")) b.Padding = T(16, 8);
        if (n.Has("file-row")) b.Padding = T(10, 6);
        if (n.Has("thumb") || n.Has("sign-pad") || n.Has("equation-paper"))
            (b.Background, b.BorderBrush, b.BorderThickness, b.CornerRadius) = (new SolidColorBrush(Hex(n.Has("sign-pad") ? 0xFFFEFAu : 0xFFFFFFu)), Brush("rule"), new Thickness(1), new CornerRadius(n.Has("thumb") ? 2 : 6));
        if (n.Has("tile-page")) b.Background = new SolidColorBrush(Colors.White);
        if (n.Has("page-thumb")) (b.Padding, b.CornerRadius) = (new Thickness(6), new CornerRadius(6));
        if (n.Has("scan-list")) b.Padding = new Thickness(6);
        if (n.Has("show")) b.Background = new SolidColorBrush(Colors.Black);
        if (n.Has("presenter")) b.Background = new SolidColorBrush(Hex(0x1C1A18));
        if (n.Has("slide-notes")) b.Background = Brush("card");
        // Files over the window: they can go here.
        if (n.Has("drop-here")) (b.BorderBrush, b.BorderThickness) = (Brush("red"), new Thickness(3));
    }

    static void Button(Node n, ButtonBase b)
    {
        var s = n.Has("suggested-action") ? "AccentButtonStyle" : null;
        var flat = n.Has("flat") || n.Has("sheet-tab") || n.Has("fx") || n.Has("swatch") || n.Has("math-button") || n.Has("shape-pick") || n.Has("file-row") || n.Has("page-thumb") || n.Parent is { Class: "HeaderBar" };
        if (b is Button)
        {
            if (n.Has("destructive-action")) b.Style = Own<Style>("DangerButton");
            else if (s is not null) b.Style = (Style)Application.Current.Resources[s];
            else if (n.Has("sheet-card")) b.Style = Own<Style>("CardButton");
            else if (flat) b.Style = Own<Style>("FlatButton");
        }
        else if (b is ToggleButton and not CheckBox and not RadioButton && flat) b.Style = Own<Style>("FlatToggle");
        if (n.Has("mono") || n.Has("fx") || n.Has("folio") || n.Has("sheet-tab")) b.FontFamily = Mono;
        if (n.Has("folio") || n.Has("folio-bar") || Up(n.Parent, "folio-bar")) (b.FontSize, b.MinHeight, b.Padding) = (12, 26, T(8, 2));
        if (n.Has("math-button")) (b.FontFamily, b.FontSize) = (Serif, 16);
        if (n.Has("fx")) b.FontStyle = FontStyle.Italic;
        if (n.Has("pill")) (b.CornerRadius, b.Padding) = (new CornerRadius(17), T(22, 6));
        if (n.Has("swatch")) (b.Padding, b.MinWidth, b.MinHeight, b.BorderThickness, b.BorderBrush) = (new Thickness(0), 24, 24, new Thickness(1), Brush("rule-strong"));
        if (n.Has("shape-pick") || n.Has("math-button")) b.Padding = new Thickness(4);
        if (n.Has("sheet-tab"))
        {
            var now = n.Has("current");
            (b.CornerRadius, b.Padding, b.BorderThickness, b.MinHeight) = (new CornerRadius(0), T(14, 4), new Thickness(0, 0, 0, now ? 2 : 0), 30);
            b.BorderBrush = Brush("red");
            b.FontWeight = new FontWeight((ushort)(now ? 700 : 400));
        }
        if (n.Has("more-tools")) (b.Foreground, b.MinWidth, b.Padding) = (Brush("red-text"), 26, T(4, 4));
        if (n.Has("on")) b.Background = Brush("red-wash");
        if (Up(n, "presenter") && flat) b.Foreground = new SolidColorBrush(Hex(0xF4F0E8));
    }

    static void Field(Node n, TextBox t)
    {
        if (n.Has("mono") || n.Has("cell-name") || n.Has("formula-text")) t.FontFamily = Mono;
        if (n.Has("words")) t.FontFamily = Words;
        if (n.Has("error")) t.BorderBrush = Brush("error");
        else t.ClearValue(Control.BorderBrushProperty);
        var white = new SolidColorBrush(Colors.White);
        var black = new SolidColorBrush(Colors.Black);
        if (n.Has("cell-entry") || n.Has("pdf-field"))
        {
            // On paper: black on white in the dark too, with the red edge of the active cell.
            t.RequestedTheme = ElementTheme.Light;
            foreach (var k in new[] { "TextControlBackground", "TextControlBackgroundPointerOver", "TextControlBackgroundFocused" }) t.Resources[k] = white;
            foreach (var k in new[] { "TextControlForeground", "TextControlForegroundPointerOver", "TextControlForegroundFocused" }) t.Resources[k] = black;
            foreach (var k in new[] { "TextControlBorderBrush", "TextControlBorderBrushPointerOver", "TextControlBorderBrushFocused" }) t.Resources[k] = Brush("red");
            t.Resources["TextControlBorderThemeThicknessFocused"] = new Thickness(2);
            (t.BorderThickness, t.CornerRadius, t.Padding, t.MinHeight, t.MinWidth) = (new Thickness(2), new CornerRadius(0), new Thickness(2, 0, 2, 0), 0, 0);
            if (n.Has("pdf-field-s")) t.FontSize = 10.5;
            if (n.Has("pdf-field-l")) t.FontSize = 15.5;
        }
        if (n.Has("formula-text") || n.Has("slide-notes"))
        {
            var none = new SolidColorBrush(Colors.Transparent);
            foreach (var k in new[] { "TextControlBackground", "TextControlBackgroundPointerOver", "TextControlBackgroundFocused", "TextControlBorderBrush", "TextControlBorderBrushPointerOver", "TextControlBorderBrushFocused" }) t.Resources[k] = none;
            t.Resources["TextControlBorderThemeThicknessFocused"] = new Thickness(0);
            (t.BorderThickness, t.MinHeight) = (new Thickness(0), 24);
            if (n.Has("formula-text")) (t.Padding, t.FontSize) = (new Thickness(4, 2, 4, 2), 13);
            if (n.Has("slide-notes")) t.Background = Brush("card");
        }
    }

    /// <summary>The pointer over a control. WinUI lets a control set it for itself only, so this goes a longer way.</summary>
    public static void Cursor(UIElement e, string? name)
    {
        var shape = name switch
        {
            null or "default" => InputSystemCursorShape.Arrow,
            "text" => InputSystemCursorShape.IBeam,
            "pointer" => InputSystemCursorShape.Hand,
            "cell" or "crosshair" => InputSystemCursorShape.Cross,
            "move" or "grab" or "grabbing" or "all-scroll" => InputSystemCursorShape.SizeAll,
            "col-resize" or "ew-resize" or "w-resize" or "e-resize" => InputSystemCursorShape.SizeWestEast,
            "row-resize" or "ns-resize" or "n-resize" or "s-resize" => InputSystemCursorShape.SizeNorthSouth,
            "nwse-resize" or "nw-resize" or "se-resize" => InputSystemCursorShape.SizeNorthwestSoutheast,
            "nesw-resize" or "ne-resize" or "sw-resize" => InputSystemCursorShape.SizeNortheastSouthwest,
            "not-allowed" or "no-drop" => InputSystemCursorShape.UniversalNo,
            "wait" or "progress" => InputSystemCursorShape.Wait,
            _ => InputSystemCursorShape.Arrow,
        };
        SetCursor(e, InputSystemCursor.Create(shape));
    }

    [global::System.Runtime.CompilerServices.UnsafeAccessor(global::System.Runtime.CompilerServices.UnsafeAccessorKind.Method, Name = "set_ProtectedCursor")]
    static extern void SetCursor(UIElement e, InputCursor c);
}
