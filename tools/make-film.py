"""Makes the film of the notch for the README: docs/pictures/notch.webp. 22 seconds.
First, with $env:SHELL_THEME set to each theme below in turn (tide needs none): cargo test -p notch pictures -- --ignored
and once: cargo test -p ui wallpapers -- --ignored
Everything in it is made up. Needs Python with Pillow."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter, ImageFont, ImageOps

root = Path(__file__).parent.parent
drawn = root / "target/pictures"
W, H = 1200, 675
STILL, MOVES, STEP = 2300, 11, 45  # Milliseconds a page stays, pictures from one to the next, and milliseconds for each.
SCENES = [
    ("home", "tokyo-night", "dark", "Everything at a glance", "What's playing, your focus and your next tasks"),
    ("music", "neon", "dark", "It takes the color of the cover", "A click goes to the app, or to the right tab"),
    ("tasks", "blossom", "light", "Just type your tasks", "It knows the day and the length"),
    ("notes", "dune", "light", "Notes that save themselves", "Headings, lists and boxes to tick"),
    ("clips", "eclipse", "dark", "Copy anything, find it again", "Texts, links, colors, files and pictures"),
    ("files-select", "solarized", "light", "Drop files, drag them out", "Or pack them into a ZIP on the spot"),
    ("timer", "gruvbox", "dark", "Drag to set your focus", "With breaks and a stopwatch"),
    ("agents-asks", "tide", "dark", "Answer Claude Code and Codex", "Without changing windows"),
]
# In the pictures: the page begins here, and is this large. Then the buttons below it, and the flares at the edge of the screen.
LEFT, WIDE, HIGH, RAIL, EAR, ROUND = 60, 894, 402, (249, 414, 765, 468), 13, 48

def font(name, px): return ImageFont.truetype(rf"C:\Windows\Fonts\{name}", px)
LARGE, SMALL = font("seguisb.ttf", 46), font("segoeui.ttf", 24)

def shape(size, draw):
    m = Image.new("L", (size[0] * 4, size[1] * 4))
    draw(ImageDraw.Draw(m), 4)
    return m.resize(size, Image.LANCZOS)

def notch(name, theme, look):
    """The page and its buttons, cut out."""
    own = "" if theme == "tide" else f"-{theme}"
    pic = Image.open(drawn / f"Notch-{name}{own}-{look}.bmp").convert("RGB")
    w, h = WIDE + 2 * EAR, RAIL[3]
    def cut(d, k):
        d.rectangle((0, 0, w * k, EAR * k), fill=255)
        for x in (-EAR, w - EAR): d.ellipse((x * k, 0, (x + 2 * EAR) * k, 2 * EAR * k), fill=0)
        d.rounded_rectangle((EAR * k, -90 * k, (EAR + WIDE) * k - 1, HIGH * k - 1), ROUND * k, fill=255)
        l, t, r, b = RAIL
        d.rounded_rectangle(((l - LEFT + EAR) * k, t * k, (r - LEFT + EAR) * k - 1, b * k - 1), (b - t) / 2 * k, fill=255)
    out = pic.crop((LEFT - EAR, 0, LEFT - EAR + w, h))
    # What the picture has behind its flares isn't ours.
    flat, d = pic.getpixel((LEFT + WIDE // 2, 2)), ImageDraw.Draw(out)
    for x in (0, w - EAR): d.rectangle((x, 0, x + EAR, 2 * EAR), fill=flat)
    out.putalpha(shape((w, h), cut))
    k = 0.86
    return out.resize((round(w * k), round(h * k)), Image.LANCZOS)

def wall(theme, look):
    own = root / f"crates/ui/src/wall/tide-{look}.jpg" if theme == "tide" else drawn / f"wall-{theme}-{look}.jpg"
    return ImageOps.fit(Image.open(own).convert("RGB"), (W, H), Image.LANCZOS)

def words(large, small, look):
    out = Image.new("RGBA", (W, 130))
    ink, back = ((255, 255, 255), (8, 8, 20)) if look == "dark" else ((28, 24, 34), (255, 255, 255))
    glow = Image.new("RGBA", out.size, back + (0,))
    for d, tone in (ImageDraw.Draw(glow), back + (210,)), (None, None):
        if d: d.text((W / 2, 8), large, tone, LARGE, "ma"); d.text((W / 2, 74), small, tone, SMALL, "ma")
    out = Image.alpha_composite(out, glow.filter(ImageFilter.GaussianBlur(9)))
    d = ImageDraw.Draw(out)
    d.text((W / 2, 8), large, ink + (255,), LARGE, "ma")
    d.text((W / 2, 74), small, ink + (225,), SMALL, "ma")
    return out

def faded(picture, a):
    out = picture.copy()
    out.putalpha(picture.getchannel("A").point(lambda v: int(v * a)))
    return out

class Scene:
    def __init__(self, name, theme, look, large, small):
        self.wall, self.notch, self.words = wall(theme, look), notch(name, theme, look), words(large, small, look)
        self.x = (W - self.notch.width) // 2
        room = Image.new("L", (W, H))
        room.paste(self.notch.getchannel("A").point(lambda v: v * 110 // 255), (self.x, 14))
        self.shade = room.filter(ImageFilter.GaussianBlur(20))
    def put(self, page, up, seen):
        """`up` is how far the notch is still above the edge, and `seen` how much of the words can be read."""
        y = -round(up * (self.notch.height + 60))
        shade = Image.new("L", (W, H))
        shade.paste(self.shade, (0, y))
        page.paste((4, 6, 16), (0, 0), shade)
        page.paste(self.notch, (self.x, y), self.notch)
        if seen > 0:
            w = faded(self.words, seen)
            page.paste(w, (0, 478 + round((1 - seen) * 14)), w)

scenes = [Scene(*s) for s in SCENES]
frames, times = [], []
for n, new in enumerate(scenes):
    old = scenes[n - 1]
    for i in range(1, MOVES + 1):
        p = i / MOVES
        page = Image.blend(old.wall, new.wall, p * p * (3 - 2 * p))
        # The old one leaves in the first part, and the new one comes a little past its place.
        if p < 0.4: old.put(page, (p / 0.4) ** 2, 1 - p / 0.4)
        else:
            q = (p - 0.4) / 0.6
            new.put(page, (1 - q) ** 3, q)
        frames.append(page)
        times.append(STILL if i == MOVES else STEP)
# The first picture is what stands there while the film loads, and where nothing moves.
frames, times = frames[MOVES - 1:] + frames[:MOVES - 1], times[MOVES - 1:] + times[:MOVES - 1]
out = root / "docs/pictures/notch.webp"
frames[0].save(out, save_all=True, append_images=frames[1:], duration=times, loop=0, quality=76, method=5)
print(f"{out.name}: {len(frames)} pictures, {sum(times) / 1000:.1f} s, {out.stat().st_size // 1024} KB")
