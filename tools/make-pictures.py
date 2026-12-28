"""Puts the drawn panels on our wallpaper for the README: docs/pictures/panels-light.png and panels-dark.png,
and ambient mode and the companion beside each other: ambient.webp and companion.webp.
First: cargo test -p bar -p notch -p control-center -p dock -p start -p settings -p ui -p ambient -p companion pictures -- --ignored
The panels show made-up data. Needs Python with Pillow."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter, ImageOps

root = Path(__file__).parent.parent
size, scale = (1920, 1080), 4

def rounded(picture, radius):
    mask = Image.new("L", (picture.width * scale, picture.height * scale))
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, mask.width - 1, mask.height - 1), radius * scale, fill=255)
    return mask.resize(picture.size, Image.LANCZOS)

for look in "light", "dark":
    page = ImageOps.fit(Image.open(root / f"crates/ui/src/wall/tide-{look}.jpg").convert("RGB"), size, Image.LANCZOS)
    x = 150
    for name, width in ("Panel", 520), ("Music", 500), ("Today", 500):
        panel = Image.open(root / f"target/pictures/{name}-{look}.bmp").convert("RGB")
        panel = panel.resize((width, round(panel.height * width / panel.width)), Image.LANCZOS)
        y = (size[1] - panel.height) // 2
        mask = rounded(panel, 32)
        shade = Image.new("L", size)
        shade.paste(mask.point(lambda v: v * 90 // 255), (x, y + 18))
        page.paste((4, 24, 32), (0, 0), shade.filter(ImageFilter.GaussianBlur(26)))
        page.paste(panel, (x, y), mask)
        x += width + 50
    page.resize((1600, 900), Image.LANCZOS).save(root / f"docs/pictures/panels-{look}.png", optimize=True)

# Ambient mode as a board, and beside it the quiet layout in two other themes.
def seen(name, w, h): return ImageOps.fit(Image.open(root / f"target/pictures/{name}.jpg").convert("RGB"), (w, h), Image.LANCZOS)
page = Image.new("RGBA", (1600, 594))
for name, box in ("ambient-board", (0, 0, 1056, 594)), ("ambient-tokyo-night", (1072, 0, 1600, 289)), ("ambient-dune", (1072, 305, 1600, 594)):
    one = seen(name, box[2] - box[0], box[3] - box[1])
    page.paste(one, box[:2], rounded(one, 20))
page.save(root / "docs/pictures/ambient.webp", quality=88, method=6)
one = seen("companion-says-dark", 1240, 560)
one.putalpha(rounded(one, 24))
one.save(root / "docs/pictures/companion.webp", quality=88, method=6)

# For the Microsoft Store: target/store-pictures. It wants PNG files of at least 1366 x 768, and a tile of 300 x 300.
out = root / "target/store-pictures"
out.mkdir(parents=True, exist_ok=True)
def wall(look): return ImageOps.fit(Image.open(root / f"crates/ui/src/wall/tide-{look}.jpg").convert("RGB"), size, Image.LANCZOS)
def put(page, picture, x, y, radius):
    mask, shade = rounded(picture, radius), Image.new("L", size)
    shade.paste(mask.point(lambda v: v * 90 // 255), (x, y + 18))
    page.paste((4, 24, 32), (0, 0), shade.filter(ImageFilter.GaussianBlur(26)))
    page.paste(picture, (x, y), mask)
def drawn(name): return Image.open(root / f"target/pictures/{name}").convert("RGB")

ImageOps.fit(Image.open(root / "docs/pictures/desktop.jpg").convert("RGB"), size, Image.LANCZOS).save(out / "1-desktop.png")
page = wall("light")
for i, name in enumerate(("home", "music", "files", "clips", "tasks", "agents-asks")):
    # Without the desktop around it, which the pictures have for its corners.
    card = drawn(f"Notch-{name}-dark.bmp").crop((60, 0, 954, 402)).resize((570, 256), Image.LANCZOS)
    rail = drawn(f"Notch-{name}-dark.bmp").crop((249, 414, 765, 468)).resize((329, 34), Image.LANCZOS)
    x, y = 65 + i % 3 * 610, 170 + i // 3 * 400
    put(page, card, x, y, 26)
    put(page, rail, x + 121, y + 264, 17)
page.save(out / "2-notch.png")
for n, look in (3, "dark"), (6, "light"):
    page, x = wall(look), 150
    for name, width in ("Panel", 520), ("Music", 500), ("Today", 500):
        card = drawn(f"{name}-{look}.bmp")
        card = card.resize((width, round(card.height * width / card.width)), Image.LANCZOS)
        put(page, card, x, (size[1] - card.height) // 2, 32)
        x += width + 50
    page.save(out / f"{n}-panels-{look}.png")
ImageOps.fit(Image.open(root / "docs/pictures/themes.jpg").convert("RGB"), size, Image.LANCZOS).save(out / "4-themes.png")
page = wall("dark")
for i, theme in enumerate(("tide", "tokyo-night", "blossom")):
    card = drawn(f"settings-Appearance-{theme}.jpg")
    card = card.resize((590, round(card.height * 590 / card.width)), Image.LANCZOS)
    put(page, card, 45 + i * 620, (size[1] - card.height) // 2, 24)
page.save(out / "5-settings.png")
Image.open(root / "docs/pictures/logo.png").save(out / "tile-300.png")
wall("dark").save(out / "hero-1920.png")
logo = Image.open(root / "docs/pictures/logo.png").convert("RGBA")
for name, shape, wide in ("poster-720x1080", (720, 1080), 300), ("box-1080x1080", (1080, 1080), 300):
    art = ImageOps.fit(wall("dark"), shape, Image.LANCZOS)
    art.paste(logo, ((shape[0] - wide) // 2, (shape[1] - wide) // 2), logo)
    art.save(out / f"{name}.png")
