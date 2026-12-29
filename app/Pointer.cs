using System.Text.Json.Nodes;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.ApplicationModel.DataTransfer;
using Windows.Foundation;
using Windows.System;

namespace Voffice;

/// <summary>The mouse, the pen and files that somebody drags, in the words of the library.</summary>
static class Pointer
{
    public static int Mods(VirtualKeyModifiers m) => (m.HasFlag(VirtualKeyModifiers.Shift) ? 1 : 0) | (m.HasFlag(VirtualKeyModifiers.Control) ? 4 : 0) | (m.HasFlag(VirtualKeyModifiers.Menu) ? 8 : 0) | (m.HasFlag(VirtualKeyModifiers.Windows) ? 64 : 0);

    public static JsonObject At(Point p, VirtualKeyModifiers m) => new() { ["x"] = p.X, ["y"] = p.Y, ["mods"] = Mods(m) };

    static ulong lastTime;
    static Point lastAt;
    static int clicks, lastButton;
    static Node? lastNode;

    /// <summary>A press with its number in a row of fast clicks.</summary>
    public static bool Press(Node n, PointerPoint p, VirtualKeyModifiers m)
    {
        var q = p.Properties;
        var button = q.IsRightButtonPressed ? 3 : q.IsMiddleButtonPressed ? 2 : q.IsXButton1Pressed ? 8 : q.IsXButton2Pressed ? 9 : 1;
        var fast = p.Timestamp - lastTime < Native.GetDoubleClickTime() * 1000ul && Math.Abs(p.Position.X - lastAt.X) < 5 && Math.Abs(p.Position.Y - lastAt.Y) < 5 && button == lastButton && n == lastNode;
        clicks = fast ? clicks + 1 : 1;
        (lastTime, lastAt, lastButton, lastNode) = (p.Timestamp, p.Position, button, n);
        var v = At(p.Position, m);
        (v["button"], v["clicks"]) = (button, clicks);
        return n.Send("press", v);
    }

    /// <summary>Sends what the library wants to know from a control of WinUI.</summary>
    public static void Listen(Node n, FrameworkElement e, string wanted)
    {
        var l = wanted.Split(' ');
        // Without a colour under it a border does not feel the pointer.
        if (e is Border { Background: null } b) b.Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent);
        if (l.Contains("press"))
        {
            var held = false;
            e.PointerPressed += (_, a) =>
            {
                held = true;
                e.CapturePointer(a.Pointer);
                if (Press(n, a.GetCurrentPoint(e), a.KeyModifiers)) a.Handled = true;
            };
            void Up(object _, PointerRoutedEventArgs a)
            {
                if (!held) return;
                held = false;
                n.Send("release", At(a.GetCurrentPoint(e).Position, a.KeyModifiers));
                e.ReleasePointerCapture(a.Pointer);
            }
            e.PointerReleased += Up;
            e.PointerCaptureLost += Up;
        }
        if (l.Contains("move") || l.Contains("press"))
        {
            e.PointerMoved += (_, a) => n.Send("move", At(a.GetCurrentPoint(e).Position, a.KeyModifiers));
            e.PointerEntered += (_, a) => n.Send("enter-pointer", At(a.GetCurrentPoint(e).Position, a.KeyModifiers));
            e.PointerExited += (_, _) => n.Send("leave");
        }
        if (l.Contains("wheel"))
        {
            e.PointerWheelChanged += (_, a) =>
            {
                var p = a.GetCurrentPoint(e);
                var d = p.Properties.MouseWheelDelta / 120.0;
                var v = At(p.Position, a.KeyModifiers);
                (v["dx"], v["dy"], v["fine"]) = (p.Properties.IsHorizontalMouseWheel ? d : 0, p.Properties.IsHorizontalMouseWheel ? 0 : -d, false);
                if (n.Send("wheel", v)) a.Handled = true;
            };
        }
        if (l.Contains("drop")) Drops(n, e);
    }

    static void Drops(Node n, FrameworkElement e)
    {
        e.AllowDrop = true;
        e.DragOver += (_, a) =>
        {
            if (!a.DataView.Contains(StandardDataFormats.StorageItems)) return;
            a.AcceptedOperation = DataPackageOperation.Copy;
            a.DragUIOverride.IsCaptionVisible = false;
            a.Handled = true;
        };
        e.DragEnter += (_, a) =>
        {
            if (a.DataView.Contains(StandardDataFormats.StorageItems)) n.Send("drag-over", At(a.GetPosition(e), 0));
        };
        e.DragLeave += (_, _) => n.Send("drag-leave");
        e.Drop += async (_, a) =>
        {
            n.Send("drag-leave");
            if (!a.DataView.Contains(StandardDataFormats.StorageItems)) return;
            a.Handled = true;
            var at = At(a.GetPosition(e), 0);
            var items = await a.DataView.GetStorageItemsAsync();
            at["files"] = new JsonArray([.. items.Select(i => (JsonNode)i.Path).Where(p => p is not null)]);
            n.Send("drop", at);
        };
    }
}

/// <summary>The keys of a window. The library sees them first, for its shortcuts; then the control with the focus; then the
/// library again, with what the control did not use.</summary>
static class Keyboard
{
    static readonly Dictionary<VirtualKey, uint> special = new()
    {
        [VirtualKey.Back] = 0xff08, [VirtualKey.Tab] = 0xff09, [VirtualKey.Enter] = 0xff0d, [VirtualKey.Escape] = 0xff1b, [VirtualKey.Home] = 0xff50, [VirtualKey.Left] = 0xff51, [VirtualKey.Up] = 0xff52, [VirtualKey.Right] = 0xff53,
        [VirtualKey.Down] = 0xff54, [VirtualKey.PageUp] = 0xff55, [VirtualKey.PageDown] = 0xff56, [VirtualKey.End] = 0xff57, [VirtualKey.Insert] = 0xff63, [VirtualKey.Delete] = 0xffff, [VirtualKey.Application] = 0xff67,
        [VirtualKey.F1] = 0xffbe, [VirtualKey.F2] = 0xffbf, [VirtualKey.F3] = 0xffc0, [VirtualKey.F4] = 0xffc1, [VirtualKey.F5] = 0xffc2, [VirtualKey.F6] = 0xffc3, [VirtualKey.F7] = 0xffc4, [VirtualKey.F8] = 0xffc5,
        [VirtualKey.F9] = 0xffc6, [VirtualKey.F10] = 0xffc7, [VirtualKey.F11] = 0xffc8, [VirtualKey.F12] = 0xffc9, [VirtualKey.Add] = 0xffab, [VirtualKey.Subtract] = 0xffad,
    };

    static bool Down(VirtualKey k) => InputKeyboardSource.GetKeyStateForCurrentThread(k).HasFlag(global::Windows.UI.Core.CoreVirtualKeyStates.Down);

    public static int Mods() => (Down(VirtualKey.Shift) ? 1 : 0) | (Down(VirtualKey.Control) ? 4 : 0) | (Down(VirtualKey.Menu) ? 8 : 0) | (Down(VirtualKey.LeftWindows) || Down(VirtualKey.RightWindows) ? 64 : 0);

    /// <summary>Gives a key to the library. True: it used the key.</summary>
    static bool Give(WindowNode w, VirtualKey k, bool late)
    {
        var mods = Mods();
        if (special.TryGetValue(k, out var code))
        {
            // The other plus and minus give the signs in a text, and shortcuts with Ctrl.
            if (code is 0xffab or 0xffad && (mods & 12) == 0) return false;
            return w.Send("key", new JsonObject { ["key"] = code, ["mods"] = mods, ["late"] = late });
        }
        // Letters go another way, but not with Ctrl or Alt. The right Alt key writes signs on many keyboards, as Ctrl and Alt together.
        if ((mods & (4 | 8 | 64)) == 0 || (mods & 12) == 12 && Down(VirtualKey.RightMenu)) return false;
        if (Native.Letter((uint)k, false) is not { } plain) return false;
        if (w.Send("key", new JsonObject { ["char"] = plain.ToString(), ["mods"] = mods, ["late"] = late })) return true;
        return (mods & 1) != 0 && Native.Letter((uint)k, true) is { } upper && !char.IsLetterOrDigit(upper) && w.Send("key", new JsonObject { ["char"] = upper.ToString(), ["mods"] = mods, ["late"] = late });
    }

    /// <summary>The control with the focus. A window that closes has no root any more.</summary>
    public static object? Focused(FrameworkElement e) => e.XamlRoot is { } r ? FocusManager.GetFocusedElement(r) : null;

    static bool Alone(VirtualKey k) => k is VirtualKey.Shift or VirtualKey.Control or VirtualKey.Menu or VirtualKey.LeftShift or VirtualKey.RightShift or VirtualKey.LeftControl or VirtualKey.RightControl or VirtualKey.LeftMenu or VirtualKey.RightMenu or VirtualKey.LeftWindows or VirtualKey.RightWindows or VirtualKey.CapitalLock or VirtualKey.NumberKeyLock;

    public static void Listen(WindowNode w, FrameworkElement root)
    {
        root.PreviewKeyDown += (_, e) =>
        {
            if (Alone(e.Key) || (int)e.Key == 229 || e.Key == VirtualKey.F4 && Down(VirtualKey.Menu)) return;
            if (Give(w, e.Key, false)) e.Handled = true;
        };
        root.KeyDown += (_, e) =>
        {
            if (Alone(e.Key) || (int)e.Key == 229) return;
            if (Give(w, e.Key, true)) e.Handled = true;
            else if (e.Key == VirtualKey.Escape && w.Top is { } d)
            {
                e.Handled = true;
                d.Send("close");
            }
        };
        root.CharacterReceived += (_, e) =>
        {
            // Fields write their own letters. A view that takes text has a field too.
            var at = Focused(root);
            if (at is TextBox or PasswordBox or RichEditBox || e.Character < ' ' || e.Character == 127 || (Mods() & 4) != 0 && !Down(VirtualKey.RightMenu)) return;
            if (at is ComboBox or ListViewItem or Button && e.Character == ' ') return;
            if (w.Send("key", new JsonObject { ["char"] = e.Character.ToString(), ["mods"] = Mods() & 1 })) e.Handled = true;
        };
        root.GotFocus += (_, e) => Node.Of(e.OriginalSource)?.Send("focus");
        root.LostFocus += (_, e) =>
        {
            if (Focused(root) is null) Node.Of(e.OriginalSource)?.Send("unfocus");
        };
    }
}
