using System.Text.Json;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Automation.Provider;
using Microsoft.UI.Xaml.Automation.Text;

namespace Voffice;

/// <summary>Gives Narrator and other screen readers the text of a view, its caret and its selection.</summary>
sealed partial class ReaderPeer(FrameworkElement owner, CanvasNode node) : FrameworkElementAutomationPeer(owner), ITextProvider
{
    string text = "";
    int from, to;
    bool old = true;

    void Read()
    {
        if (!old) return;
        old = false;
        if (Core.Ask(node.Id, "text") is not { ValueKind: JsonValueKind.Object } v) return;
        text = v.GetProperty("text").GetString() ?? "";
        from = to = Chars.ToUnits(text, v.GetProperty("caret").GetInt32());
        if (v.GetProperty("selection") is { ValueKind: JsonValueKind.Array } s) (from, to) = (Chars.ToUnits(text, s[0].GetInt32()), Chars.ToUnits(text, s[1].GetInt32()));
        if (from > to) (from, to) = (to, from);
    }

    public static void Changed(CanvasNode n)
    {
        if (n.Keys is not { } k || FromElement(k) is not ReaderPeer p) return;
        var (t, a, b) = (p.text, p.from, p.to);
        p.old = true;
        if (!ListenerExists(AutomationEvents.TextPatternOnTextSelectionChanged) && !ListenerExists(AutomationEvents.TextPatternOnTextChanged)) return;
        p.Read();
        if (t != p.text) p.RaiseAutomationEvent(AutomationEvents.TextPatternOnTextChanged);
        if ((a, b) != (p.from, p.to)) p.RaiseAutomationEvent(AutomationEvents.TextPatternOnTextSelectionChanged);
    }

    protected override object? GetPatternCore(PatternInterface p) => p == PatternInterface.Text && node.Flag("reads") ? this : null;
    protected override AutomationControlType GetAutomationControlTypeCore() => node.Text("role") switch { "list" => AutomationControlType.List, "grid" => AutomationControlType.DataGrid, "image" => AutomationControlType.Image, _ => AutomationControlType.Document };
    protected override string GetClassNameCore() => "VofficeView";
    protected override string GetNameCore() => node.Text("a-label") ?? "";
    protected override string GetFullDescriptionCore() => node.Text("a-description") ?? "";
    protected override bool IsKeyboardFocusableCore() => true;
    protected override bool HasKeyboardFocusCore() => node.HasFocus;

    public ITextRangeProvider DocumentRange => new Range(this, 0, Text.Length);
    public SupportedTextSelection SupportedTextSelection => SupportedTextSelection.Single;
    string Text
    {
        get
        {
            Read();
            return text;
        }
    }

    public ITextRangeProvider[] GetSelection()
    {
        Read();
        return [new Range(this, from, to)];
    }
    public ITextRangeProvider[] GetVisibleRanges() => [DocumentRange];
    public ITextRangeProvider RangeFromChild(IRawElementProviderSimple child) => DocumentRange;
    public ITextRangeProvider RangeFromPoint(global::Windows.Foundation.Point p) => GetSelection()[0];
    IRawElementProviderSimple Me => ProviderFromPeer(this);

    /// <summary>A part of the text, in units of UTF-16.</summary>
    sealed partial class Range(ReaderPeer peer, int a, int b) : ITextRangeProvider
    {
        int a = a, b = b;
        string T => peer.Text;

        public ITextRangeProvider Clone() => new Range(peer, a, b);
        public bool Compare(ITextRangeProvider o) => o is Range r && r.a == a && r.b == b;
        int End(TextPatternRangeEndpoint e) => e == TextPatternRangeEndpoint.Start ? a : b;
        public int CompareEndpoints(TextPatternRangeEndpoint e, ITextRangeProvider o, TextPatternRangeEndpoint f) => End(e) - ((Range)o).End(f);
        public void MoveEndpointByRange(TextPatternRangeEndpoint e, ITextRangeProvider o, TextPatternRangeEndpoint f) => To(e, ((Range)o).End(f));
        void To(TextPatternRangeEndpoint e, int at)
        {
            at = Math.Clamp(at, 0, T.Length);
            if (e == TextPatternRangeEndpoint.Start) (a, b) = (at, Math.Max(at, b));
            else (a, b) = (Math.Min(a, at), at);
        }

        static bool Word(char c) => char.IsLetterOrDigit(c) || c is '\'' or '’' or '_';

        /// <summary>The start of the unit that has this place.</summary>
        int Start(TextUnit u, int at)
        {
            var t = T;
            at = Math.Clamp(at, 0, t.Length);
            switch (u)
            {
                case TextUnit.Character:
                    return at > 0 && at < t.Length && char.IsLowSurrogate(t[at]) ? at - 1 : at;
                case TextUnit.Format or TextUnit.Word:
                    while (at > 0 && !(at < t.Length && Word(t[at]) && !Word(t[at - 1])) && t[at - 1] != '\n' && !(at < t.Length && t[at] == '\n')) at--;
                    return at;
                case TextUnit.Line or TextUnit.Paragraph:
                    return at == 0 ? 0 : t.LastIndexOf('\n', at - 1) + 1;
                default:
                    return 0;
            }
        }

        /// <summary>The start of the next unit.</summary>
        int Next(TextUnit u, int at)
        {
            var t = T;
            if (at >= t.Length) return t.Length;
            switch (u)
            {
                case TextUnit.Character:
                    return at + (char.IsHighSurrogate(t[at]) && at + 1 < t.Length ? 2 : 1);
                case TextUnit.Format or TextUnit.Word:
                    if (t[at] == '\n') return at + 1;
                    while (at < t.Length && Word(t[at])) at++;
                    while (at < t.Length && !Word(t[at]) && t[at] != '\n') at++;
                    return at;
                case TextUnit.Line or TextUnit.Paragraph:
                    return t.IndexOf('\n', at) is >= 0 and var i ? i + 1 : t.Length;
                default:
                    return t.Length;
            }
        }

        public void ExpandToEnclosingUnit(TextUnit u)
        {
            a = Start(u, a);
            b = Next(u, a);
        }

        int Step(TextUnit u, int at, int n, out int moved)
        {
            moved = 0;
            for (; n > 0 && at < T.Length; n--, moved++) at = Next(u, at);
            for (; n < 0 && at > 0; n++, moved--) at = Start(u, at - 1);
            return at;
        }

        public int Move(TextUnit u, int n)
        {
            var empty = a == b;
            var at = Step(u, Start(u, a), n, out var moved);
            if (at >= T.Length && moved > 0 && !empty)
            {
                at = Start(u, Math.Max(0, T.Length - 1));
                moved--;
            }
            (a, b) = (at, empty ? at : Next(u, at));
            return moved;
        }

        public int MoveEndpointByUnit(TextPatternRangeEndpoint e, TextUnit u, int n)
        {
            var at = Step(u, End(e), n, out var moved);
            To(e, at);
            return moved;
        }

        public string GetText(int most) => most < 0 || most > b - a ? T[a..b] : T.Substring(a, most);
        public ITextRangeProvider? FindText(string what, bool back, bool noCase)
        {
            var part = T[a..b];
            var c = noCase ? StringComparison.CurrentCultureIgnoreCase : StringComparison.CurrentCulture;
            var i = back ? part.LastIndexOf(what, c) : part.IndexOf(what, c);
            return i < 0 ? null : new Range(peer, a + i, a + i + what.Length);
        }
        public ITextRangeProvider? FindAttribute(int id, object value, bool back) => null;
        public object? GetAttributeValue(int id) => null;

        public void GetBoundingRectangles(out double[] r)
        {
            // Only the caret has a known place; that is enough for the frame of Narrator and for a magnifier.
            var (x, k) = (peer.GetBoundingRectangle(), 1.0);
            r = a == peer.from ? [x.X, x.Y, Math.Max(2 * k, 2), x.Height] : [];
        }
        public IRawElementProviderSimple GetEnclosingElement() => peer.Me;
        public IRawElementProviderSimple[] GetChildren() => [];
        public void Select() { }
        public void AddToSelection() { }
        public void RemoveFromSelection() { }
        public void ScrollIntoView(bool top) { }
    }
}
