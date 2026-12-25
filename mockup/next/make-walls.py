# Draws the mockup's wallpapers: soft layers of land or water under a glowing sky. Everything here is our own artwork.
import os, sys
from concurrent.futures import ProcessPoolExecutor
import numpy as np
from PIL import Image
W, H, OUT = 2400, 1350, os.path.join(os.path.dirname(os.path.abspath(__file__)), 'wall')
T = {  # kind, seed, glow position, light: sky top, sky bottom, glow, layers; dark: the same
 'tide':  ('wave', 3, (.70,.34), ('#CFE8EA','#FBE9D3','#FFF6E2',['#B4DADA','#82C0C4','#4A9DA8','#267A8B','#124F63']), ('#06111C','#1D4A5E','#A6DEDC',['#22606F','#19495B','#113648','#0B2636','#061722'])),
 'ember': ('dune', 11,(.30,.38), ('#FBE4DA','#FBD0A4','#FFF1D6',['#F4BE96','#EA9A70','#D77350','#B0503E','#7B3431']), ('#160B13','#6B302C','#FFC08A',['#83402F','#66302B','#4A2124','#31161D','#1C0C13'])),
 'moss':  ('hill', 21,(.62,.30), ('#DCEBE0','#F8F0D2','#FFFBE6',['#C9DBB4','#9DBF90','#6C9A70','#457653','#28523D']), ('#08120F','#2C4B3D','#D6E8B0',['#34604B','#274B3B','#1B382D','#122720','#0A1713'])),
 'dusk':  ('fold', 34,(.50,.42), ('#DAD8F8','#FCD5DF','#FFF0EE',['#D2C2F0','#AE9DE3','#8674CF','#6052AB','#3C337B']), ('#0B0A1E','#51366B','#F3B4D8',['#5C4690','#443574','#302658','#1F1A3F','#110F28'])),
 'paper': ('arc',  5, (.50,.30), ('#F8F6F1','#EFEBE3','#FFFFFF',['#E9E4DA','#DDD7CB','#CEC7BA','#BBB3A5','#A0988A']), ('#121215','#2B2B30','#5A5A62',['#35353B','#2C2C32','#232328','#1A1A1E','#121215'])),
 'frost': ('peak', 8, (.36,.32), ('#D3E3F5','#FBF4F1','#FFFFFF',['#D3E1F0','#AFC8E3','#83A7CF','#587FB0','#365884']), ('#070C15','#28415F','#CFE2FF',['#34557C','#274263','#1B314C','#112136','#091422'])),
}
rgb = lambda h: np.array([int(h[i:i+2], 16) for i in (1, 3, 5)], float) / 255
mix = lambda a, b, t: a + (b - a) * t
def edge(kind, i, x, r):
    n = lambda f, p: np.sin(x * f * 2 * np.pi + p)
    a, b, c = r.uniform(0, 6.28, 3); base = .50 + i * .105
    if kind == 'wave': return base + .050 * n(.75 + .1 * i, a) + .022 * n(1.7, b) + .006 * n(3.6, c)
    if kind == 'dune': s = n(.55 + .12 * i, a); return base - .02 + .085 * np.sign(s) * np.abs(s) ** .75 * .8 + .02 * n(1.5, b)
    if kind == 'hill': return base + .035 * n(1.1 + .2 * i, a) + .024 * n(2.3, b) + .012 * n(4.7, c) + .004 * n(11, a)
    if kind == 'fold': return base - .10 + .15 * n(.42 + .05 * i, a * .25 + i * .55) + .03 * n(1.2, b)
    if kind == 'arc':  return base + .16 * (x - (.2 + .17 * i)) ** 2 * (2.2 - .2 * i) - .03
    k = sum(np.abs(((x * f + p) % 1) - .5) * 2 * w for f, p, w in ((2.1 + .4 * i, a, .13), (5.3, b, .045), (11.7, c, .018), (23, a, .008)))
    return base - .10 + k
def draw(job):
    name, dark = job; kind, seed, (gx, gy), *looks = T[name]; top, low, glow, layers = looks[dark]
    r = np.random.default_rng(seed); x = np.linspace(0, 1, W)[None, :]; y = np.linspace(0, 1, H)[:, None]
    im = mix(rgb(top), rgb(low), np.clip(y / .68, 0, 1)[..., None] ** 1.1) * np.ones((H, W, 1))
    d = np.hypot((x - gx) * W / H, y - gy)
    im = mix(im, rgb(glow), (np.exp(-(d / .34) ** 2) * (.38 if dark else .75))[..., None])
    if name != 'paper': im = mix(im, rgb(glow), (1 / (1 + np.exp(np.clip((d - .085) * 900, -50, 50))))[..., None] * (.80 if dark else .9))
    for i, c in enumerate(layers):
        b = edge(kind, i, x, r); t = y - b; c = rgb(c); crest = mix(c, rgb(glow), .30 if not dark else .20)
        im = mix(im, c * (.55 if dark else .8), (np.exp(-np.clip(-t, 0, 1) / .04) * (t < 0) * (.5 if dark else .3))[..., None])
        light = np.exp(-((x - gx) / .42) ** 2)
        col = mix(mix(c, rgb(low), .16 * (4 - i) / 4), crest, (np.exp(-np.clip(t, 0, 1) / .055) * (.35 + .65 * light))[..., None])
        col = col * (1 - .18 * np.clip(t / .5, 0, 1))[..., None]
        im = mix(im, col, np.clip(t * H + .5, 0, 1)[..., None])
    im += r.normal(0, .0075, (H, W, 1))
    Image.fromarray((np.clip(im, 0, 1) * 255).astype('uint8')).save(f'{OUT}/{name}-{"dark" if dark else "light"}.jpg', quality=90)
if __name__ == '__main__':
    with ProcessPoolExecutor(4) as p: list(p.map(draw, [(n, d) for n in T for d in (0, 1)]))
