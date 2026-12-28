using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.Foundation;

namespace Voffice;

/// <summary>Parts beside each other or under each other. Those that grow share the room that is left; when there is too little
/// room, those that can be shorter give some.</summary>
sealed partial class BoxPanel : Panel
{
    public bool Down, Even;
    public double Gap;
    /// <summary>Takes the room that is left.</summary>
    public Func<UIElement, bool> Grows = _ => false;
    /// <summary>Can be shorter than it wants: a text that ends in dots, a field, a part that scrolls.</summary>
    public Func<UIElement, double> Least = _ => double.PositiveInfinity;

    double Along(Size s) => Down ? s.Height : s.Width;
    double Across(Size s) => Down ? s.Width : s.Height;
    Size Make(double along, double across) => Down ? new Size(Math.Max(0, across), Math.Max(0, along)) : new Size(Math.Max(0, along), Math.Max(0, across));

    List<UIElement> Seen() => [.. Children.Where(c => c.Visibility == Visibility.Visible)];

    /// <summary>The lengths of the parts for this room.</summary>
    double[] Lengths(List<UIElement> l, double room, double across, bool measure)
    {
        var free = room - Gap * Math.Max(0, l.Count - 1);
        var n = new double[l.Count];
        for (var i = 0; i < l.Count; i++)
        {
            // A part that grows and scrolls would want all of its content, so it gets the room and no more.
            if (measure) l[i].Measure(Make(double.PositiveInfinity, across));
            n[i] = Along(l[i].DesiredSize);
        }
        if (Even && l.Count > 0)
        {
            var most = double.IsInfinity(free) ? n.Max() : free / l.Count;
            Array.Fill(n, Math.Max(0, most));
            return n;
        }
        if (double.IsInfinity(free)) return n;
        var over = n.Sum() - free;
        if (over > 0.5)
        {
            var give = l.Select((c, i) => Math.Max(0, n[i] - Math.Min(n[i], Least(c)))).ToArray();
            var all = give.Sum();
            if (all > 0)
            {
                var part = Math.Min(1, over / all);
                for (var i = 0; i < n.Length; i++) n[i] -= give[i] * part;
            }
        }
        else
        {
            var grow = l.Select(Grows).ToArray();
            var k = grow.Count(g => g);
            if (k > 0)
                for (var i = 0; i < n.Length; i++)
                    if (grow[i]) n[i] += -over / k;
        }
        return n;
    }

    double[] last = [];

    protected override Size MeasureOverride(Size room)
    {
        // A part that is not seen must be measured once too, or nobody says when it comes back.
        foreach (var c in Children)
            if (c.Visibility != Visibility.Visible) c.Measure(room);
        var l = Seen();
        last = Lengths(l, Along(room), Across(room), true);
        double along = Gap * Math.Max(0, l.Count - 1), across = 0;
        for (var i = 0; i < l.Count; i++)
        {
            if (Math.Abs(last[i] - Along(l[i].DesiredSize)) > 0.01) l[i].Measure(Make(last[i], Across(room)));
            along += Math.Min(last[i], double.IsInfinity(Along(room)) ? double.MaxValue : Math.Max(Along(l[i].DesiredSize), 0));
            across = Math.Max(across, Across(l[i].DesiredSize));
        }
        return Make(along, across);
    }

    protected override Size ArrangeOverride(Size room)
    {
        var l = Seen();
        // The place can be larger than the last measure thought.
        var n = last.Length == l.Count && Math.Abs(last.Sum() + Gap * Math.Max(0, l.Count - 1) - Along(room)) < 0.5 ? last : Lengths(l, Along(room), Across(room), false);
        double at = 0;
        for (var i = 0; i < l.Count; i++)
        {
            var s = Make(n[i], Across(room));
            l[i].Arrange(Down ? new Rect(0, at, s.Width, s.Height) : new Rect(at, 0, s.Width, s.Height));
            at += n[i] + Gap;
        }
        return room;
    }
}

/// <summary>Parts of the same size in lines, as many in a line as fit.</summary>
sealed partial class FlowPanel : Panel
{
    public int Least = 1, Most = 7;
    public double GapX, GapY;
    int cols = 1;
    double cell, line;

    protected override Size MeasureOverride(Size room)
    {
        foreach (var c in Children)
            if (c.Visibility != Visibility.Visible) c.Measure(room);
        var l = Children.Where(c => c.Visibility == Visibility.Visible).ToList();
        if (l.Count == 0) return new Size(0, 0);
        foreach (var c in l) c.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
        var want = Math.Max(1, l.Max(c => c.DesiredSize.Width));
        var width = double.IsInfinity(room.Width) ? want * Math.Min(l.Count, Most) + GapX * (Math.Min(l.Count, Most) - 1) : room.Width;
        cols = Math.Clamp((int)((width + GapX) / (want + GapX)), Math.Max(1, Math.Min(Least, Most)), Math.Max(1, Most));
        cell = Math.Max(1, (width - GapX * (cols - 1)) / cols);
        foreach (var c in l) c.Measure(new Size(cell, double.PositiveInfinity));
        line = l.Max(c => c.DesiredSize.Height);
        var rows = (l.Count + cols - 1) / cols;
        return new Size(width, rows * line + (rows - 1) * GapY);
    }

    protected override Size ArrangeOverride(Size room)
    {
        cell = Math.Max(1, (room.Width - GapX * (cols - 1)) / cols);
        var i = 0;
        foreach (var c in Children.Where(c => c.Visibility == Visibility.Visible))
        {
            c.Arrange(new Rect(i % cols * (cell + GapX), i / cols * (line + GapY), cell, line));
            i++;
        }
        return room;
    }
}

/// <summary>One part that is not wider than a limit, in the middle.</summary>
sealed partial class ClampPanel : Panel
{
    public double Most = double.PositiveInfinity;

    protected override Size MeasureOverride(Size room)
    {
        var s = new Size(0, 0);
        foreach (var c in Children)
        {
            c.Measure(new Size(Math.Min(room.Width, Most), room.Height));
            s = c.DesiredSize;
        }
        return s;
    }

    protected override Size ArrangeOverride(Size room)
    {
        var w = Math.Min(room.Width, Most);
        foreach (var c in Children) c.Arrange(new Rect((room.Width - w) / 2, 0, w, room.Height));
        return room;
    }
}

/// <summary>A picture that is as large as its place, and asks for no room by itself.</summary>
sealed partial class BackPanel : Panel
{
    protected override Size MeasureOverride(Size room)
    {
        foreach (var c in Children) c.Measure(new Size(0, 0));
        return new Size(0, 0);
    }

    protected override Size ArrangeOverride(Size room)
    {
        foreach (FrameworkElement c in Children)
        {
            (c.Width, c.Height) = (room.Width, room.Height);
            c.Arrange(new Rect(0, 0, room.Width, room.Height));
        }
        return room;
    }
}

/// <summary>One part that fills the panel, and others over it at places that the library gives.</summary>
sealed partial class OverPanel : Panel
{
    /// <summary>The place of a part for its own size and the size of all; null: it says its place by its alignment.</summary>
    public Func<UIElement, Size, Size, Rect?> At = (_, _, _) => null;
    readonly Dictionary<UIElement, Rect> places = [];

    protected override Size MeasureOverride(Size room)
    {
        var s = new Size(0, 0);
        for (var i = 0; i < Children.Count; i++)
        {
            var c = Children[i];
            c.Measure(i == 0 ? room : new Size(room.Width, double.PositiveInfinity));
            if (i == 0) s = c.DesiredSize;
            // The place is asked for here: a new measure while the parts get their places would start all of it again.
            else if (c.Visibility == Visibility.Visible && !double.IsInfinity(room.Width) && !double.IsInfinity(room.Height) && At(c, c.DesiredSize, room) is { } p)
            {
                c.Measure(new Size(p.Width, p.Height));
                places[c] = p;
            }
            else places.Remove(c);
        }
        return s;
    }

    protected override Size ArrangeOverride(Size room)
    {
        for (var i = 0; i < Children.Count; i++)
        {
            var c = Children[i];
            Rect? r = i > 0 && c.Visibility == Visibility.Visible ? places.TryGetValue(c, out var p) ? p : At(c, c.DesiredSize, room) : null;
            c.Arrange(r ?? new Rect(0, 0, room.Width, room.Height));
        }
        return room;
    }
}

/// <summary>A side beside the content, or over it in a narrow window.</summary>
sealed partial class SidePanel : Panel
{
    public double Part = 0.25, LeastSide = 180, MostSide = 280;
    public bool Open = true, Over, Whole;

    double Side(double w) => Whole ? w : Math.Min(Math.Clamp(w * Part, LeastSide, MostSide), Math.Max(0, w - 40));

    protected override Size MeasureOverride(Size room)
    {
        // First the content, then the dim layer, then the side.
        var w = double.IsInfinity(room.Width) ? 900 : room.Width;
        var side = Open ? Side(w) : 0;
        Children[0].Measure(new Size(Math.Max(0, w - (Over ? 0 : side)), room.Height));
        Children[1].Measure(room);
        Children[2].Measure(new Size(Side(w), room.Height));
        return new Size(Children[0].DesiredSize.Width + (Over ? 0 : side), Math.Max(Children[0].DesiredSize.Height, 0));
    }

    protected override Size ArrangeOverride(Size room)
    {
        var side = Open ? Side(room.Width) : 0;
        var left = Over ? 0 : side;
        Children[0].Arrange(new Rect(left, 0, Math.Max(0, room.Width - left), room.Height));
        Children[1].Arrange(new Rect(0, 0, room.Width, room.Height));
        Children[2].Arrange(new Rect(0, 0, Side(room.Width), room.Height));
        return room;
    }
}
