#!/usr/bin/env python3
"""Writes a synthetic music library: generated sound, generated covers.

    make-library.py FOLDER

FLAC at 16/44.1 and 24/96, WAV at 24/48 and DSF at DSD64, all tagged. One
cover is not square and one is a PNG; one album has none.
"""
import math, os, struct, subprocess, sys
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from mutagen.dsf import DSF
from mutagen.flac import FLAC, Picture
from mutagen.id3 import APIC, TALB, TCON, TDRC, TIT2, TPE1, TPE2, TRCK
from mutagen.wave import WAVE

ROOT = sys.argv[1]
SECONDS = 40
FONT = "/usr/share/fonts/dejavu-sans-mono-fonts/DejaVuSansMono-Bold.ttf"

ALBUMS = [
    ("Tideline Quartet", "Harbour Lights", 2021, "Jazz", "flac16", "waves"),
    ("Tideline Quartet", "Low Water", 2024, "Jazz", "flac24", "contours"),
    ("Mirela Costin", "Études for Empty Rooms", 2019, "Classical", "flac24", "arches"),
    ("Mirela Costin", "Glass Weather", 2023, "Classical", "dsf", "sun"),
    ("Orbit Parade", "Slow Satellites", 2020, "Electronic", "flac16", "rings"),
    ("Orbit Parade", "Perihelion", 2025, "Electronic", "wav", "stars"),
    ("The Paper Foxes", "Fold Here", 2018, "Folk", "flac16", "facets"),
    ("The Paper Foxes", "No Cover At All", 2022, "Folk", "flac16", None),
    ("Kaito Minamoto", "夜の庭", 2022, "Ambient", "flac24", "garden"),
    ("Kaito Minamoto", "Postcards (Wide)", 2026, "Ambient", "flac16", "wide"),
]
TITLES = ["First Light", "The Long Way Round", "Copper Wire", "Interval", "What the Lamp Saw", "Homeward"]


def cover(kind, title, artist, seed):
    rng = np.random.default_rng(seed)
    w, h = (1500, 1000) if kind == "wide" else (1400, 1400)
    y, x = np.mgrid[0:h, 0:w].astype(np.float32)
    u, v = x / w, y / h
    def mix(a, b, t):
        t = np.clip(t, 0, 1)[..., None]
        return np.array(a, np.float32) * (1 - t) + np.array(b, np.float32) * t
    if kind == "waves":
        img = mix((12, 26, 54), (242, 145, 84), v ** 1.4)
        for i in range(14):
            line = 0.45 + i * 0.042 + 0.018 * np.sin(u * (9 + i) + i * 1.7) + 0.008 * np.sin(u * 41 + i)
            shade = np.array([16 + i * 3, 44 + i * 9, 78 + i * 9], np.float32)
            m = np.clip((v - line) * h / 1.5, 0, 1)[..., None]
            img = img * (1 - m) + shade * m
    elif kind == "contours":
        f = np.zeros_like(u)
        for _ in range(9):
            cx, cy, s, a = rng.random(), rng.random(), 0.08 + rng.random() * .22, rng.random() * 2 - .7
            f += a * np.exp(-((u - cx) ** 2 + (v - cy) ** 2) / (2 * s * s))
        img = mix((8, 58, 62), (228, 214, 170), (f - f.min()) / (f.max() - f.min()))
        lines = np.abs(((f * 16) % 1) - .5) > .455
        img[lines] = img[lines] * .35
    elif kind == "arches":
        img = mix((236, 226, 208), (212, 172, 140), v)
        for i in range(8, 0, -1):
            r = .055 * i
            m = ((u - .5) ** 2 + (np.minimum(v - .55, 0)) ** 2 < r * r) & (v < .95) & (np.abs(u - .5) < r)
            img[m] = np.array([(150, 60, 48), (236, 206, 176)][i % 2], np.float32) - i * 5
    elif kind == "sun":
        d = np.hypot(u - .5, v - .46)
        img = mix((255, 214, 140), (58, 20, 86), d * 1.35)
        img[(d < .26)] = mix((255, 246, 214), (240, 88, 70), (v - .2) / .52)[d < .26]
        for i in range(9):
            img[(d < .26) & (np.abs(v - (.48 + i * .029)) < .002 + i * .0011)] = (74, 26, 92)
    elif kind == "rings":
        d = np.hypot(u - .62, (v - .4))
        img = mix((10, 10, 26), (30, 60, 110), 1 - d)
        for i in range(30):
            m = np.abs(d - .1 - i * .024) < .0016 + .0004 * (i % 5)
            img[m] = np.array([120 + i * 4, 210 - i * 4, 220], np.float32)
        img[d < .075] = (250, 190, 90)
    elif kind == "stars":
        img = mix((4, 6, 18), (70, 24, 78), (u + v) / 2 + .1 * np.sin(u * 7) * np.cos(v * 5))
        for _ in range(1500):
            cx, cy, b = rng.integers(0, w), rng.integers(0, h), rng.integers(120, 255)
            r = 1 + int(rng.random() ** 6 * 5)
            img[max(cy - r, 0):cy + r, max(cx - r, 0):cx + r] = b
    elif kind == "facets":
        im = Image.new("RGB", (w, h)); d = ImageDraw.Draw(im)
        pts = [[(i * w / 7 + rng.integers(-70, 70), j * h / 7 + rng.integers(-70, 70)) for i in range(8)] for j in range(8)]
        for j in range(8):
            pts[j][0] = (0, pts[j][0][1]); pts[j][7] = (w, pts[j][7][1])
        for i in range(8):
            pts[0][i] = (pts[0][i][0], 0); pts[7][i] = (pts[7][i][0], h)
        for j in range(7):
            for i in range(7):
                for tri in ((pts[j][i], pts[j][i + 1], pts[j + 1][i]), (pts[j + 1][i + 1], pts[j][i + 1], pts[j + 1][i])):
                    t = rng.random()
                    d.polygon(tri, fill=tuple(int(a * (1 - t) + b * t) for a, b in zip((206, 70, 36), (252, 196, 96))))
        img = np.asarray(im, np.float32).copy()
    elif kind == "garden":
        img = mix((6, 18, 34), (24, 84, 74), v)
        for _ in range(420):
            cx, top, lean = rng.random(), .35 + rng.random() * .5, (rng.random() - .5) * .3
            m = (np.abs(u - cx - lean * (1 - v) ** 2) < .0022) & (v > top)
            img[m] = np.array([40 + rng.integers(0, 90), 120 + rng.integers(0, 110), 90], np.float32)
        d = np.hypot(u - .72, v - .22); img[d < .1] = (238, 236, 214)
        img += np.exp(-(d / .2) ** 2)[..., None] * 60
    else:
        img = mix((240, 120, 90), (60, 90, 160), v) + 24 * np.sin(u * 60)[..., None] * (v > .6)[..., None]
        d = np.hypot((u - .25) * 1.5, v - .4); img[d < .16] = (252, 236, 190)
    im = Image.fromarray(np.clip(img, 0, 255).astype(np.uint8))
    d = ImageDraw.Draw(im)
    label = title if title.isascii() else title.encode("ascii", "ignore").decode() or "YORU NO NIWA"
    d.text((70, h - 190), label.upper(), font=ImageFont.truetype(FONT, 62), fill=(255, 255, 255), stroke_width=3, stroke_fill=(0, 0, 0))
    d.text((70, h - 105), artist.upper(), font=ImageFont.truetype(FONT, 38), fill=(255, 255, 255), stroke_width=2, stroke_fill=(0, 0, 0))
    return im


def notes(seed, rate, seconds):
    t = np.arange(rate * seconds) / rate
    out = np.zeros((len(t), 2))
    for i, n in enumerate((0, 4, 7, 11)):
        f = 110 * 2 ** ((n + seed % 12) / 12)
        out[:, i % 2] += .12 * np.sin(2 * np.pi * f * t) * (1 + .3 * np.sin(2 * np.pi * (.13 + i * .05) * t))
        out[:, 1 - i % 2] += .06 * np.sin(2 * np.pi * f * 2 * t)
    return out


def wav(path, samples, rate, bits):
    top = 2 ** (bits - 1) - 1
    data = np.round(samples * top).astype("<i4")
    raw = data.astype("<i2").tobytes() if bits == 16 else data.reshape(-1, 1).view(np.uint8)[:, :3].tobytes()
    frame = 2 * bits // 8
    with open(path, "wb") as f:
        f.write(b"RIFF" + struct.pack("<I", 36 + len(raw)) + b"WAVEfmt " + struct.pack("<IHHIIHH", 16, 1, 2, rate, rate * frame, frame, bits) + b"data" + struct.pack("<I", len(raw)) + raw)


def dsf(path, seed, seconds):
    """DSD64: a tenth of a second from a second-order modulator, repeated."""
    rate, n = 2822400, 282240
    blocks = []
    for ch in range(2):
        f = 10 * round(11 * 2 ** ((seed % 12 + ch * 7) / 12))
        a = b = 0.0
        bits = np.empty(n, np.uint8)
        for i in range(n):
            x = .4 * math.sin(2 * math.pi * f * i / rate)
            q = 1.0 if b >= 0 else -1.0
            a += x - q
            b += a - q
            bits[i] = q > 0
        blocks.append(np.packbits(np.tile(bits, seconds * 10), bitorder="little"))
    size = len(blocks[0]); pad = -size % 4096
    both = np.stack([np.pad(b, (0, pad), constant_values=0x69).reshape(-1, 4096) for b in blocks], 1).tobytes()
    with open(path, "wb") as f:
        f.write(b"DSD " + struct.pack("<QQQ", 28, 28 + 52 + 12 + len(both), 0))
        f.write(b"fmt " + struct.pack("<QIIIIIIQII", 52, 1, 0, 2, 2, rate, 1, size * 8, 4096, 0))
        f.write(b"data" + struct.pack("<Q", 12 + len(both)) + both)


for a, (artist, album, year, genre, kind, art) in enumerate(ALBUMS):
    folder = os.path.join(ROOT, artist, f"{year} - {album}")
    os.makedirs(folder, exist_ok=True)
    picture = None
    if art:
        im = cover(art, album, artist, a + 7)
        name, mime = ("cover.png", "image/png") if art == "sun" else ("cover.jpg", "image/jpeg")
        im.save(os.path.join(folder, name), **({} if art == "sun" else {"quality": 93, "subsampling": 0}))
        picture = (open(os.path.join(folder, name), "rb").read(), mime, im.size)
    for n in range(3 if kind == "dsf" else 6):
        title = f"{TITLES[(n + a) % 6]}"
        stem = os.path.join(folder, f"{n + 1:02d} - {title}")
        seconds = SECONDS + (a * 7 + n * 13) % 30
        tags = dict(title=title, artist=artist, album=album, albumartist=artist, date=str(year), genre=genre, tracknumber=str(n + 1))
        id3 = lambda t: [t.add(x) for x in (TIT2(3, title), TPE1(3, artist), TPE2(3, artist), TALB(3, album), TDRC(3, str(year)), TCON(3, genre), TRCK(3, str(n + 1)))]
        if kind.startswith("flac"):
            rate, bits = (44100, 16) if kind == "flac16" else (96000, 24)
            wav(stem + ".wav", notes(a * 5 + n, rate, seconds), rate, bits)
            subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-i", stem + ".wav", "-c:a", "flac", stem + ".flac"], check=True)
            os.remove(stem + ".wav")
            f = FLAC(stem + ".flac"); f.update(tags)
            if picture:
                p = Picture(); p.data, p.mime, (p.width, p.height) = picture; p.type = 3
                f.add_picture(p)
            f.save()
        else:
            if kind == "wav":
                wav(stem + ".wav", notes(a * 5 + n, 48000, seconds), 48000, 24); f = WAVE(stem + ".wav")
            else:
                dsf(stem + ".dsf", n, seconds); f = DSF(stem + ".dsf")
            f.add_tags(); id3(f.tags)
            if picture:
                f.tags.add(APIC(3, picture[1], 3, "", picture[0]))
            f.save()
print("written", ROOT)
