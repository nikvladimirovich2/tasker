#!/usr/bin/env python3
"""Microsoft Store assets: the same picture as crates/app/src/icon.rs (blue tile, white check).

    python tools/msstore_assets.py package
        packaging/msix/Assets/*.png - MSIX logos (Start menu, taskbar, tiles, Store logo, splash).
        Pure Python, like tools/make_icons.py; the files are committed and used by build-msix.ps1.

    python tools/msstore_assets.py listing <screenshots-dir>
        docs/store/msstore/images/ - box art 1080x1080 and poster 720x1080 (language-neutral, the
        product name "Tasks schedule" is the same in every listing), and the store screenshots
        docs/store/msstore/screenshots/<lang>/<n>-<view>.png from the CI artifact `store-screenshots`
        (<lang>-<view>.png, 1920x1080, rendered by `tasker --size 1920x1080 --zoom 1.5`).
        Needs Pillow and a font with Latin (Segoe UI / Arial / DejaVu).
"""
import math
import pathlib
import struct
import sys
import zlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
ASSETS = ROOT / "packaging" / "msix" / "Assets"
LISTING = ROOT / "docs" / "store" / "msstore"
BLUE = (0x2F, 0x6F, 0xEB)
NAME = "Tasks schedule"
# store language -> tasker --lang
LANGS = {"en-US": "en", "ru-RU": "ru", "sr-Latn-RS": "sr", "sr-Cyrl-RS": "sr-cyrl", "zh-Hans-CN": "zh"}
VIEWS = ["today", "editor", "upcoming", "settings"]


def seg(px, py, ax, ay, bx, by):
    vx, vy, wx, wy = bx - ax, by - ay, px - ax, py - ay
    t = max(0.0, min(1.0, (wx * vx + wy * vy) / (vx * vx + vy * vy)))
    return math.hypot(wx - t * vx, wy - t * vy)


def icon(size):
    """RGBA bytes of the app icon, size x size (identical to tools/make_icons.py)."""
    s = float(size)
    r = s * 0.22
    out = bytearray(size * size * 4)
    for y in range(size):
        for x in range(size):
            fx, fy = x + 0.5, y + 0.5
            dx = abs(fx - s / 2) - (s / 2 - r)
            dy = abs(fy - s / 2) - (s / 2 - r)
            outside = math.hypot(max(dx, 0.0), max(dy, 0.0)) - r
            a_box = max(0.0, min(1.0, 0.5 - outside))
            if a_box <= 0:
                continue
            d = min(seg(fx / s, fy / s, 0.26, 0.52, 0.43, 0.69), seg(fx / s, fy / s, 0.43, 0.69, 0.76, 0.33))
            a_check = max(0.0, min(1.0, (0.075 - d) * s + 0.5))
            c = [round(b + (255 - b) * a_check) for b in BLUE]
            o = (y * size + x) * 4
            out[o:o + 4] = bytes([c[0], c[1], c[2], int(a_box * 255)])
    return bytes(out)


def png(w, h, rgba):
    raw = b"".join(b"\x00" + rgba[y * w * 4:(y + 1) * w * 4] for y in range(h))

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)

    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def canvas(w, h, frac):
    """Transparent w x h canvas with the icon centred, its side = frac * min(w, h)."""
    s = max(1, round(min(w, h) * frac))
    ico = icon(s)
    out = bytearray(w * h * 4)
    ox, oy = (w - s) // 2, (h - s) // 2
    for y in range(s):
        o = ((oy + y) * w + ox) * 4
        out[o:o + s * 4] = ico[y * s * 4:(y + 1) * s * 4]
    return png(w, h, bytes(out))


# (file stem, base width, base height, icon fraction); MSIX picks the scale / target size itself
TILES = [
    ("Square150x150Logo", 150, 150, 0.6),
    ("Wide310x150Logo", 310, 150, 0.6),
    ("SmallTile", 71, 71, 0.7),
    ("LargeTile", 310, 310, 0.5),
    ("SplashScreen", 620, 300, 0.5),
    ("StoreLogo", 50, 50, 1.0),
    ("Square44x44Logo", 44, 44, 1.0),
]


def package():
    ASSETS.mkdir(parents=True, exist_ok=True)
    for old in ASSETS.glob("*.png"):
        old.unlink()
    n = 0
    for stem, w, h, frac in TILES:
        for scale in (100, 125, 150, 200, 400):
            (ASSETS / f"{stem}.scale-{scale}.png").write_bytes(canvas(w * scale // 100, h * scale // 100, frac))
            n += 1
    # taskbar / Start list / Explorer: exact pixel sizes, plated and unplated (no backplate)
    for t in (16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 256):
        data = canvas(t, t, 1.0)
        for suffix in ("", "_altform-unplated", "_altform-lightunplated"):
            (ASSETS / f"Square44x44Logo.targetsize-{t}{suffix}.png").write_bytes(data)
            n += 1
    print(f"{n} files written to {ASSETS}")


def listing(shots_dir):
    from PIL import Image, ImageDraw, ImageFont

    def font(size):
        for f in ["C:/Windows/Fonts/segoeuib.ttf", "C:/Windows/Fonts/arialbd.ttf",
                  "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"]:
            if pathlib.Path(f).exists():
                return ImageFont.truetype(f, size)
        sys.exit("no font with Latin glyphs found")

    def art(w, h, icon_side, text_size):
        img = Image.new("RGB", (w, h), (0xF4, 0xF7, 0xFE))
        ico = Image.frombytes("RGBA", (icon_side, icon_side), icon(icon_side))
        top = (h - icon_side) // 2 - text_size
        img.paste(ico, ((w - icon_side) // 2, top), ico)
        d = ImageDraw.Draw(img)
        f = font(text_size)
        tw = d.textlength(NAME, font=f)
        d.text(((w - tw) / 2, top + icon_side + text_size * 0.8), NAME, font=f, fill=(0x1F, 0x2A, 0x44))
        return img

    out = LISTING / "images"
    out.mkdir(parents=True, exist_ok=True)
    art(1080, 1080, 520, 96).save(out / "box-art-1080x1080.png", optimize=True)
    art(720, 1080, 400, 72).save(out / "poster-720x1080.png", optimize=True)
    art(300, 300, 150, 28).save(out / "store-logo-300x300.png", optimize=True)

    src = pathlib.Path(shots_dir)
    missing = []
    for store_lang, lang in LANGS.items():
        dst = LISTING / "screenshots" / store_lang
        dst.mkdir(parents=True, exist_ok=True)
        for old in dst.glob("*.png"):
            old.unlink()
        for n, view in enumerate(VIEWS, 1):
            f = src / f"{lang}-{view}.png"
            if not f.exists():
                missing.append(f.name)
                continue
            im = Image.open(f).convert("RGB")  # Store: PNG without transparency
            assert im.size[0] >= 1366 and im.size[1] >= 768, (f, im.size)
            im.save(dst / f"{n}-{view}.png", optimize=True)
    for p in sorted(LISTING.rglob("*.png")):
        with Image.open(p) as im:
            print(f"{p.relative_to(ROOT).as_posix():64} {im.size[0]}x{im.size[1]} {p.stat().st_size // 1024} KB")
    if missing:
        sys.exit(f"missing screenshots: {missing}")


if __name__ == "__main__":
    if sys.argv[1:2] == ["package"]:
        package()
    elif sys.argv[1:2] == ["listing"] and len(sys.argv) == 3:
        listing(sys.argv[2])
    else:
        sys.exit(__doc__)
