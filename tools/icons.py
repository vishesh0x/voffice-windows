#!/usr/bin/env python3
"""Draws the icons of the kinds of files into app/icons: a page with a turned corner and the label of its kind.
Needs Pillow. Run it again only when the look changes: tools/icons.py"""
import pathlib
from PIL import Image, ImageDraw, ImageFont

root = pathlib.Path(__file__).resolve().parent.parent
FONT = str(root / "crates/app/data/fonts/PaperMono.ttf")
KINDS = {"document": ("DOC", "#2B5BA6"), "sheet": ("SHEET", "#2B7148"), "slides": ("SLIDES", "#B9531E"), "pdf": ("PDF", "#AF2A22"), "picture": ("PIC", "#6E4C9A")}
PAPER, INK, RULE, TURN = "#FFFFFF", "#1A1917", "#A9A296", "#E7E3DA"


def draw(size, word, colour):
    k = 8
    n = size * k
    im = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    u = n / 32
    left, right, top, foot, turn = 5 * u, 27 * u, 1.5 * u, 30.5 * u, 7 * u
    line = max(k, round(u * 0.8))
    page = [(left, top), (right - turn, top), (right, top + turn), (right, foot), (left, foot)]
    d.polygon(page, fill=PAPER)
    d.line(page + [page[0], page[1]], fill=RULE, width=line, joint="curve")
    d.polygon([(right - turn, top), (right, top + turn), (right - turn, top + turn)], fill=TURN)
    d.line([(right - turn, top), (right - turn, top + turn), (right, top + turn)], fill=RULE, width=line, joint="curve")
    small = size < 40
    if not small:
        for i, w in enumerate((10, 15, 13)):
            y = (11.5 + i * 2.6) * u
            d.rounded_rectangle([left + 3 * u, y, left + (3 + w) * u, y + 0.9 * u], radius=u * 0.4, fill="#CFC9BC")
    # The label stands out of the page a little, as a sticker does.
    box = [2 * u, (17 if small else 19.5) * u, 30 * u, (27 if small else 27.5) * u]
    d.rounded_rectangle(box, radius=2 * u, fill=colour)
    text = word[0] if size < 28 else word
    pt = (9.5 if small else 7.5) * u
    while True:
        f = ImageFont.truetype(FONT, round(pt))
        try:
            f.set_variation_by_axes([700])
        except OSError:
            pass
        a = d.textbbox((0, 0), text, font=f)
        if a[2] - a[0] <= box[2] - box[0] - 3 * u:
            break
        pt *= 0.95
    d.text(((box[0] + box[2]) / 2 - (a[0] + a[2]) / 2, (box[1] + box[3]) / 2 - (a[1] + a[3]) / 2), text, font=f, fill="#FFFFFF")
    return im.resize((size, size), Image.LANCZOS)


out = root / "app/icons"
out.mkdir(exist_ok=True)
for name, (word, colour) in KINDS.items():
    l = [draw(s, word, colour) for s in (256, 64, 48, 40, 32, 24, 20, 16)]
    l[0].save(out / f"{name}.ico", append_images=l[1:], sizes=[i.size for i in l])
