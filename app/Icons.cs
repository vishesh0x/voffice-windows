using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.Media;

namespace Voffice;

/// <summary>The signs on the buttons: those of the icon font of Windows, and our own for what it does not have.</summary>
static class Icons
{
    static readonly Dictionary<string, char> Glyphs = new()
    {
        ["dialog-warning-symbolic"] = '\uE7BA',
        ["display-brightness-symbolic"] = '\uE706',
        ["document-edit-symbolic"] = '\uE70F',
        ["document-new-symbolic"] = '\uE8A5',
        ["document-open-recent-symbolic"] = '\uE823',
        ["edit-clear-all-symbolic"] = '\uE894',
        ["edit-copy-symbolic"] = '\uE8C8',
        ["edit-find-replace-symbolic"] = '\uE8AB',
        ["edit-find-symbolic"] = '\uE721',
        ["edit-redo-symbolic"] = '\uE7A6',
        ["edit-undo-symbolic"] = '\uE7A7',
        ["emblem-ok-symbolic"] = '\uE73E',
        ["format-justify-center-symbolic"] = '\uE8E3',
        ["format-justify-left-symbolic"] = '\uE8E4',
        ["format-justify-right-symbolic"] = '\uE8E2',
        ["format-text-bold-symbolic"] = '\uE8DD',
        ["format-text-italic-symbolic"] = '\uE8DB',
        ["format-text-rich-symbolic"] = '\uE8D3',
        ["format-text-strikethrough-symbolic"] = '\uEDE0',
        ["format-text-underline-symbolic"] = '\uE8DC',
        ["go-down-symbolic"] = '\uE70D',
        ["go-home-symbolic"] = '\uE80F',
        ["go-next-symbolic"] = '\uE76C',
        ["go-previous-symbolic"] = '\uE76B',
        ["go-up-symbolic"] = '\uE70E',
        ["insert-image-symbolic"] = '\uE8B9',
        ["list-add-symbolic"] = '\uE710',
        ["media-playback-pause-symbolic"] = '\uE769',
        ["media-playback-start-symbolic"] = '\uE768',
        ["non-starred-symbolic"] = '\uE734',
        ["object-rotate-right-symbolic"] = '\uE7AD',
        ["object-select-symbolic"] = '\uE73E',
        ["open-menu-symbolic"] = '\uE700',
        ["pan-down-symbolic"] = '\uE70D',
        ["scanner-symbolic"] = '\uE8FE',
        ["starred-symbolic"] = '\uE735',
        ["user-trash-symbolic"] = '\uE74D',
        ["view-list-bullet-symbolic"] = '\uE8FD',
        ["view-more-horizontal-symbolic"] = '\uE712',
        ["view-more-symbolic"] = '\uE712',
        ["view-refresh-symbolic"] = '\uE72C',
        ["window-close-symbolic"] = '\uE711',
        ["zoom-in-symbolic"] = '\uE8A3',
        ["zoom-out-symbolic"] = '\uE71F',
    };

    /// <summary>Paths on a field of 16 by 16.</summary>
    static readonly Dictionary<string, string> Paths = new()
    {
        ["voffice-borders-symbolic"] = "F0 M1 1h14v14H1zM3 3v4h4V3zM9 3v4h4V3zM3 9v4h4V9zM9 9v4h4V9z",
        ["voffice-break-symbolic"] = "F0 M3 1h10v5h-1.500V2.500h-7V6H3zM3 10h1.500v3.500h7V10H13v5H3zM1 7.250h3v1.500H1zM6.500 7.250h3v1.500h-3zM12 7.250h3v1.500h-3z",
        ["voffice-chart-symbolic"] = "F0 M1 14h14v1H1zM2 8h3v5H2zM6.500 2h3v11h-3zM11 5h3v8h-3z",
        ["voffice-comment-symbolic"] = "F0 M2.500 1h11c.8 0 1.500.7 1.500 1.500v7c0 .8-.7 1.500-1.500 1.500H8l-4 4v-4H2.500C1.700 11 1 10.300 1 9.500v-7C1 1.700 1.700 1 2.500 1zM4 4v1.500h8V4zM4 7v1.500h5V7z",
        ["voffice-digits-less-symbolic"] = "F0 M4 1h5v7H4zM5.500 2.500v4h2v-4zM.750 6.250h2V8h-2zM14 11.250H5.800L7.500 9.500l-1.100-1L2.500 12l3.900 3.500 1.100-1-1.700-1.750H14z",
        ["voffice-digits-more-symbolic"] = "F0 M4 1h5v7H4zM5.500 2.500v4h2v-4zM10.500 1h5v7h-5zM12 2.500v4h2v-4zM.750 6.250h2V8h-2zM2 11.250h8.200L8.500 9.500l1.100-1 3.900 3.500-3.900 3.500-1.100-1 1.700-1.750H2z",
        ["voffice-erase-symbolic"] = "F0 M9 2l5.500 5.500L8.500 13.500h-4L1.500 10.500zM3.200 10.500l1.900 1.700h2.600l1.400-1.400-3.200-3.200zM8 14h7v1.200H8z",
        ["voffice-fill-symbolic"] = "F0 M8 1l5.500 7A5.500 5.500 0 1 1 2.500 8z",
        ["voffice-filter-symbolic"] = "F0 M1 2h14l-5.500 7v5l-3-1.500V9z",
        ["voffice-form-symbolic"] = "F0 M1 2h6v5H1zM2.500 3.500v2h3v-2zM9 3h6v1.500H9zM1 9h6v5H1zM9 11h6v1.500H9z",
        ["voffice-freeze-symbolic"] = "F0 M1 1h14v14H1zM6 6v7h7V6z",
        ["voffice-group-symbolic"] = "F0 M1 1h7v7H1zM8 8h7v7H8zM10 1h5v5h-1.500V2.500H10zM1 10h1.500v3.500H6V15H1z",
        ["voffice-highlight-symbolic"] = "F0 M1 2h14v12H1zM8 3.500L4.500 12.500h1.900L7 10.700h2l.6 1.800h1.900zM8 6.500l.7 2.600H7.300z",
        ["voffice-layout-symbolic"] = "F0 M1 2.5C1 1.7 1.7 1 2.5 1h11c.8 0 1.5.7 1.5 1.5v11c0 .8-.7 1.5-1.5 1.5h-11C1.7 15 1 14.3 1 13.5zM3 3v3h10V3zM3 8v5h4V8zM9 8v5h4V8z",
        ["voffice-marker-symbolic"] = "F0 M10.500 1l4.500 4.500-6 6-4.500-4.500zM4 8l4 4-1.500 1.500H4L2.500 12zM1 14h7v1.500H1z",
        ["voffice-merge-symbolic"] = "F0 M1 1h14v14H1zM3 3v10h10V3zM4 7h3V5l3 3-3 3V9H4z",
        ["voffice-notes-symbolic"] = "F0 M2 1h12v14H2zM4 4v1.500h8V4zM4 7v1.500h8V7zM4 10v1.500h5V10z",
        ["voffice-order-symbolic"] = "F0 M1 1h9v9H1zM11.500 5H15v10H5v-3.500h6.500z",
        ["voffice-page-setup-symbolic"] = "F0 M2 1h12v14H2zM4 3v10h8V3zM6 5h4v6H6z",
        ["voffice-pen-symbolic"] = "F0 M12 1l3 3-9 9-4 1 1-4z",
        ["voffice-select-symbolic"] = "F0 M3 1l10.500 9.500H9l2.300 4.300-2 1L7 11.500l-4 3.300z",
        ["voffice-shape-symbolic"] = "F0 M1 1h8v3.1A5.5 5.5 0 0 0 4.1 9H1zM9.500 5a5 5 0 1 0 0 10a5 5 0 0 0 0-10z",
        ["voffice-sign-symbolic"] = "F0 M1 13h14v1.500H1zM2 11c1-4 3-9 5-9 1.500 0 1 3-1.500 6 2-1.500 3-1 3 .2 1.500-1.500 2.500-1.200 3 0h2V10h-3c-.6 0-.8-.8-1.200-.8-.6 0-1.500 1.300-2.500 1.300-.8 0-.9-.8-1.300-.8C4.700 9.700 3.500 11 3 11z",
        ["voffice-spacing-symbolic"] = "F0 M7 2h8v1.500H7zM7 7.250h8v1.500H7zM7 12.500h8V14H7zM3 1l2.500 3H3.750v8H5.500L3 15 .5 12h1.750V4H.5z",
        ["voffice-table-symbolic"] = "F0 M1 2.5C1 1.7 1.7 1 2.5 1h11c.8 0 1.5.7 1.5 1.5v11c0 .8-.7 1.5-1.5 1.5h-11C1.7 15 1 14.3 1 13.5zM3 3v2h4V3zM9 3v2h4V3zM3 7v2h4V7zM9 7v2h4V7zM3 11v2h4v-2zM9 11v2h4v-2z",
        ["voffice-textbox-symbolic"] = "F0 M1 2.5C1 1.7 1.7 1 2.5 1h11c.8 0 1.5.7 1.5 1.5v11c0 .8-.7 1.5-1.5 1.5h-11C1.7 15 1 14.3 1 13.5zM3 3v10h10V3zM5 4.500h6v2h-2V12H7V6.500H5z",
        ["voffice-transition-symbolic"] = "F0 M1 3h7v10H1zM2.500 4.500v7h4v-7zM9 7h2V4.500L15 8l-4 3.500V9H9z",
        ["object-rotate-left-symbolic"] = "F1 M8 2.5a5.5 5.5 0 1 1-5.5 5.5H1a7 7 0 1 0 2.300-5.200L1 .5V6h5.500L4.400 3.900A5.500 5.500 0 0 1 8 2.500z",
        ["sidebar-show-symbolic"] = "F0 M1 2.500C1 1.700 1.700 1 2.500 1h11c.8 0 1.500.7 1.500 1.500v11c0 .8-.7 1.500-1.500 1.500h-11C1.700 15 1 14.300 1 13.500zM2.500 2.500v11H5v-11zM6.500 2.500v11h7v-11z",
        ["view-list-ordered-symbolic"] = "F1 M6 2.500h9V4H6zM6 7.250h9v1.500H6zM6 12h9v1.500H6zM1.500 1.500H3V6H2V2.700h-.7zM1 7h3v2.300L2.300 10H4v1H1V9.200L3 8.200V8H1zM1 12h3v4H1v-1h2v-.6H1.500v-.8H3V13H1z",
        ["format-justify-fill-symbolic"] = "F1 M1 2.500h14V4H1zM1 6h14v1.500H1zM1 9.500h14V11H1zM1 13h14v1.500H1z",
        ["format-indent-less-symbolic"] = "F1 M1 2h14v1.500H1zM7 6h8v1.500H7zM7 9.500h8V11H7zM1 13h14v1.500H1zM5 5.500v6L1.500 8.500z",
        ["format-indent-more-symbolic"] = "F1 M1 2h14v1.500H1zM7 6h8v1.500H7zM7 9.500h8V11H7zM1 13h14v1.500H1zM1.500 5.500v6L5 8.500z",
        ["object-flip-horizontal-symbolic"] = "F1 M7.250 1h1.500v14h-1.500zM6 3v10H.5zM10 3v10h5.500z",
    };

    public static IconElement? Make(string? name, double size = 16)
    {
        if (name is null) return null;
        if (Glyphs.TryGetValue(name, out var g)) return new FontIcon { Glyph = g.ToString(), FontSize = size, FontFamily = new FontFamily("Segoe Fluent Icons,Segoe MDL2 Assets") };
        if (!Paths.TryGetValue(name, out var p)) return null;
        var i = new PathIcon { Data = (Geometry)XamlBindingHelper.ConvertValue(typeof(Geometry), p), Width = 16, Height = 16 };
        if (Math.Abs(size - 16) > 0.5)
        {
            i.RenderTransform = new ScaleTransform { ScaleX = size / 16, ScaleY = size / 16 };
            i.Margin = new Thickness(0, 0, size - 16, size - 16);
        }
        return i;
    }
}
