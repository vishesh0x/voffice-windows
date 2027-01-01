using System.Text.Json;
using System.Text.Json.Nodes;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;

namespace Voffice;

/// <summary>A widget of the library: its properties, its parts, and the WinUI control that shows it. The control is made when
/// something shows it for the first time, so a menu or a dialog that nobody opened costs nothing.</summary>
abstract class Node
{
    public ulong Id { get; init; }
    public string Class { get; init; } = "";
    public Node? Parent { get; private set; }
    public List<(string Slot, Node It)> Kids { get; private set; } = [];
    readonly Dictionary<string, JsonElement> props = [];
    FrameworkElement? el;

    /// <summary>Finds the node of a control.</summary>
    static readonly DependencyProperty NodeProperty = DependencyProperty.RegisterAttached("Node", typeof(object), typeof(Node), new PropertyMetadata(null));

    public static Node? Of(object? e)
    {
        for (var d = e as DependencyObject; d is not null; d = VisualTreeHelper.GetParent(d) ?? (d as FrameworkElement)?.Parent)
            if (d.GetValue(NodeProperty) is Node n) return n;
        return null;
    }

    public FrameworkElement El
    {
        get
        {
            if (el is not null) return el;
            Link.Quiet++;
            try
            {
                el = Make();
                el.SetValue(NodeProperty, this);
                foreach (var p in props.Keys.ToArray()) Set(p);
                Place();
                Style();
                Layout();
                Inputs();
            }
            finally
            {
                Link.Quiet--;
            }
            return el;
        }
    }
    public bool Shown => el is not null;

    // ------------------------------------------------------------ properties

    public JsonElement? Raw(string n) => props.TryGetValue(n, out var v) && v.ValueKind != JsonValueKind.Null ? v : null;
    public string? Text(string n) => Raw(n) is { ValueKind: JsonValueKind.String } v ? v.GetString() : null;
    public double Num(string n, double other = 0) => Raw(n) is { ValueKind: JsonValueKind.Number } v ? v.GetDouble() : other;
    public bool Flag(string n, bool other = false) => Raw(n) is { } v && v.ValueKind is JsonValueKind.True or JsonValueKind.False ? props[n].ValueKind == JsonValueKind.True : other;
    public Node? Ref(string n) => Raw(n) is { ValueKind: JsonValueKind.Object } v && v.TryGetProperty("o", out var o) ? Link.Find(o.GetUInt64()) : null;
    public Node? Kid(string slot) => Kids.FirstOrDefault(k => k.Slot == slot).It;
    public IEnumerable<Node> KidsAt(string slot) => Kids.Where(k => k.Slot == slot).Select(k => k.It);
    public bool Has(string c) => (" " + Text("classes") + " ").Contains(" " + c + " ");
    public bool Visible => Flag("visible", true);
    /// <summary>The words on it. "_" stands before the letter that presses it with Alt.</summary>
    protected string? Label()
    {
        if (Text("label") is not { } t || !Flag("mnemonic")) return Text("label");
        var s = new global::System.Text.StringBuilder();
        for (var i = 0; i < t.Length; i++)
        {
            if (t[i] != '_' || i + 1 == t.Length) s.Append(t[i]);
            else
            {
                if (t[++i] != '_') El0.AccessKey = char.ToUpperInvariant(t[i]).ToString();
                s.Append(t[i]);
            }
        }
        return s.ToString();
    }
    /// <summary>The words in it, for screen readers.</summary>
    public string Words => string.Join(", ", new[] { Text("label") ?? Text("title") }.Concat(Kids.Where(k => k.Slot != "popover").Select(k => k.It.Words)).Where(w => !string.IsNullOrEmpty(w)));

    public void Begin(JsonElement v)
    {
        foreach (var p in v.EnumerateObject()) props[p.Name] = p.Value.Clone();
    }

    public void SetProps(JsonElement v)
    {
        var l = v.EnumerateObject().ToArray();
        foreach (var p in l) props[p.Name] = p.Value.Clone();
        if (el is null)
        {
            if (l.Any(p => p.Name is "visible" or "hexpand" or "vexpand")) Parent?.PartChanged(this);
            return;
        }
        foreach (var p in l)
        {
            Set(p.Name);
            switch (p.Name)
            {
                case "classes":
                    Style();
                    break;
                case "input":
                    Inputs();
                    break;
                case "visible" or "hexpand" or "vexpand" or "halign" or "valign" or "width-request" or "height-request" or "margin-start" or "margin-end" or "margin-top" or "margin-bottom" or "xalign" or "at":
                    Layout();
                    Parent?.PartChanged(this);
                    break;
            }
        }
    }

    public void SetKids(List<(string, Node)> l)
    {
        var old = Kids;
        Kids = l;
        foreach (var (_, k) in old)
            if (k.Parent == this && !l.Any(x => x.Item2 == k))
            {
                k.Parent = null;
                if (k.el is not null) Detach(k.el);
                k.Left();
            }
        foreach (var (_, k) in l) k.Parent = this;
        if (el is not null) Place();
    }

    /// <summary>The control for this node.</summary>
    protected abstract FrameworkElement Make();
    /// <summary>One property is new.</summary>
    protected virtual void Set(string name) => Common(name);
    /// <summary>Puts the parts in their places.</summary>
    protected virtual void Place() { }
    /// <summary>A part shows, hides or grows.</summary>
    public virtual void PartChanged(Node part) => (el as Panel)?.InvalidateMeasure();
    /// <summary>What the classes say about the look.</summary>
    protected virtual void Style() => Look.Apply(this, El0);
    /// <summary>The colours are other ones now.</summary>
    public void Again() => Style();
    public virtual void Redraw() { }
    /// <summary>It is no part of anything now, but it can come back.</summary>
    protected virtual void Left() { }
    public virtual void Gone() { }
    protected FrameworkElement El0 => el!;
    /// <summary>The control that takes the keys.</summary>
    public virtual Control? Keys => el as Control;
    public virtual void Focus()
    {
        if (Keys is { } k)
        {
            if (!k.Focus(FocusState.Programmatic)) Later.Focus(k);
        }
        else if (FocusManager.FindFirstFocusableElement(El) is Control c) c.Focus(FocusState.Programmatic);
    }
    public virtual void Call(string name, JsonElement v) { }

    public bool Send(string name, JsonNode? v = null)
    {
        // What was typed before this comes before it.
        if (name is "key" or "press" or "click" or "menu" or "close") CanvasNode.FlushAll();
        return Link.Send(this, name, v);
    }
    protected static bool Quiet => Link.Quiet > 0;

    // ------------------------------------------------------------ layout

    /// <summary>Takes the room that is left, as itself or for a part.</summary>
    public virtual bool Grows(bool across)
    {
        if (!Visible) return false;
        if (Raw(across ? "hexpand" : "vexpand") is { } v) return v.ValueKind == JsonValueKind.True;
        return Kids.Any(k => k.Slot is not ("popover" or "dialog" or "float" or "placeholder") && k.It.Grows(across));
    }

    protected virtual void Layout()
    {
        var e = El0;
        e.Margin = new Thickness(Num("margin-start"), Num("margin-top"), Num("margin-end"), Num("margin-bottom"));
        e.Visibility = Visible ? Visibility.Visible : Visibility.Collapsed;
        e.HorizontalAlignment = Text("halign") switch { "start" => HorizontalAlignment.Left, "end" => HorizontalAlignment.Right, "center" => HorizontalAlignment.Center, _ => HorizontalAlignment.Stretch };
        e.VerticalAlignment = Text("valign") switch { "start" => VerticalAlignment.Top, "end" => VerticalAlignment.Bottom, "center" or "baseline" => VerticalAlignment.Center, _ => VerticalAlignment.Stretch };
        if (Num("width-request") > 0) e.MinWidth = Num("width-request");
        if (Num("height-request") > 0) e.MinHeight = Num("height-request");
    }

    protected void Common(string name)
    {
        var e = El0;
        switch (name)
        {
            case "sensitive" or "allowed":
                if (e is Control c) c.IsEnabled = Flag("sensitive", true) && Flag("allowed", true);
                else e.Opacity = Flag("sensitive", true) ? 1 : 0.45;
                break;
            case "tooltip":
                ToolTipService.SetToolTip(e, Text("tooltip"));
                break;
            case "a-label":
                AutomationProperties.SetName(e, Text("a-label") ?? "");
                break;
            case "a-description":
                AutomationProperties.SetFullDescription(e, Text("a-description") ?? "");
                break;
            case "role":
                if (Text("role") == "none") AutomationProperties.SetAccessibilityView(e, AccessibilityView.Raw);
                if (Text("role") == "heading") AutomationProperties.SetHeadingLevel(e, AutomationHeadingLevel.Level1);
                break;
            case "can-target":
                e.IsHitTestVisible = Flag("can-target", true);
                break;
            case "focusable":
                if (e is Control f) f.IsTabStop = Flag("focusable", true);
                break;
            case "focus-on-click":
                e.AllowFocusOnInteraction = Flag("focus-on-click", true);
                break;
            case "cursor":
                Look.Cursor(e, Text("cursor"));
                break;
            case "name" when Text("name") is { } id:
                AutomationProperties.SetAutomationId(e, id);
                break;
        }
    }

    // ------------------------------------------------------------ the pointer

    bool listens;

    /// <summary>Sends the input that somebody in the library waits for. Views that draw by themselves do this on their own.</summary>
    protected virtual void Inputs()
    {
        if (listens || Text("input") is not { } wanted) return;
        listens = true;
        Pointer.Listen(this, El0, wanted);
    }

    // ------------------------------------------------------------ the tree of WinUI

    /// <summary>Takes a control out of where it is, because a control can be in one place only.</summary>
    public static void Detach(FrameworkElement e)
    {
        switch (e.Parent)
        {
            case Panel p:
                p.Children.Remove(e);
                break;
            case Border b:
                b.Child = null;
                break;
            case ContentControl c:
                c.Content = null;
                break;
            case UserControl u:
                u.Content = null;
                break;
        }
    }

    protected static void Put(Border b, Node? k)
    {
        var e = k?.El;
        if (ReferenceEquals(b.Child, e)) return;
        if (e is not null) Detach(e);
        b.Child = e;
    }

    /// <summary>Gives a panel these children in this order, and leaves those that are right in place.</summary>
    protected static void Fill(Panel p, IEnumerable<UIElement> want)
    {
        var l = want.ToList();
        for (var i = p.Children.Count - 1; i >= 0; i--)
            if (!l.Contains(p.Children[i])) p.Children.RemoveAt(i);
        for (var i = 0; i < l.Count; i++)
        {
            if (i < p.Children.Count && ReferenceEquals(p.Children[i], l[i])) continue;
            if (l[i] is FrameworkElement f && f.Parent is not null) Detach(f);
            p.Children.Insert(Math.Min(i, p.Children.Count), l[i]);
        }
    }
}

/// <summary>Things that wait until a control is on the screen.</summary>
static class Later
{
    public static void Focus(Control k)
    {
        if (k.IsLoaded)
        {
            k.DispatcherQueue.TryEnqueue(() => k.Focus(FocusState.Programmatic));
            return;
        }
        void Go(object s, RoutedEventArgs e)
        {
            k.Loaded -= Go;
            k.Focus(FocusState.Programmatic);
        }
        k.Loaded += Go;
    }

    public static void Loaded(FrameworkElement e, Action f)
    {
        if (e.IsLoaded)
        {
            f();
            return;
        }
        void Go(object s, RoutedEventArgs _)
        {
            e.Loaded -= Go;
            f();
        }
        e.Loaded += Go;
    }
}
