using System.Text.Json;
using System.Text.Json.Nodes;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Voffice;

/// <summary>The menus of Windows with the lines that the library gives when they open.</summary>
static class Menus
{
    public static void Fill(MenuFlyout to, Node from)
    {
        to.Items.Clear();
        if (Core.Ask(from.Id, "menu") is { ValueKind: JsonValueKind.Array } l) Add(to.Items, from, l);
    }

    static void Add(IList<MenuFlyoutItemBase> to, Node from, JsonElement l)
    {
        foreach (var e in l.EnumerateArray())
        {
            if (e.TryGetProperty("items", out var items))
            {
                var title = e.GetProperty("title").ValueKind == JsonValueKind.String ? e.GetProperty("title").GetString() : null;
                if (e.GetProperty("sub").GetBoolean())
                {
                    var s = new MenuFlyoutSubItem { Text = title ?? "" };
                    Add(s.Items, from, items);
                    to.Add(s);
                    continue;
                }
                if (items.GetArrayLength() == 0) continue;
                if (to.Count > 0 && to[^1] is not MenuFlyoutSeparator) to.Add(new MenuFlyoutSeparator());
                if (!string.IsNullOrEmpty(title)) to.Add(new MenuFlyoutItem { Text = title, IsEnabled = false, FontSize = 12 });
                Add(to, from, items);
                continue;
            }
            var label = e.GetProperty("label").GetString() ?? "";
            var on = e.GetProperty("on");
            MenuFlyoutItem i;
            if (on.ValueKind == JsonValueKind.Null) i = new MenuFlyoutItem();
            else if (e.GetProperty("one").GetBoolean()) i = new RadioMenuFlyoutItem { GroupName = e.GetProperty("action").GetString() ?? "", IsChecked = on.GetBoolean() };
            else i = new ToggleMenuFlyoutItem { IsChecked = on.GetBoolean() };
            i.Text = label;
            i.IsEnabled = e.GetProperty("enabled").GetBoolean();
            if (e.GetProperty("keys").ValueKind == JsonValueKind.String) i.KeyboardAcceleratorTextOverride = e.GetProperty("keys").GetString();
            var v = new JsonObject { ["action"] = e.GetProperty("action").GetString(), ["target"] = e.GetProperty("target").ValueKind == JsonValueKind.String ? e.GetProperty("target").GetString() : null };
            // The menu closes first, so that a dialog that comes next gets the focus.
            i.Click += (_, _) => from.El.DispatcherQueue.TryEnqueue(() => from.Send("menu", v));
            to.Add(i);
        }
    }
}
