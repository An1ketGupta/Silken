"""Puts the drawn panels on our wallpaper for the README: docs/pictures/panels-light.png and panels-dark.png.
First: cargo test -p bar -p notch -p control-center -p dock -p start -p ui pictures -- --ignored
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
