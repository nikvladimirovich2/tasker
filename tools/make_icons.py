#!/usr/bin/env python3
"""Writes packaging/icons (hicolor PNGs + tasker.ico) — the same picture as crates/app/src/icon.rs.

`tasker --write-icons packaging/icons` produces identical files; this script exists so the icons
can be committed (the Windows build embeds tasker.ico) without building the app first.
"""
import math
import pathlib
import struct
import zlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "packaging" / "icons"
BLUE = (0x2F, 0x6F, 0xEB)


def seg(px, py, ax, ay, bx, by):
    vx, vy, wx, wy = bx - ax, by - ay, px - ax, py - ay
    t = max(0.0, min(1.0, (wx * vx + wy * vy) / (vx * vx + vy * vy)))
    return math.hypot(wx - t * vx, wy - t * vy)


def rgba(size):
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


def png(size):
    raw = b"".join(b"\x00" + rgba_cache[size][y * size * 4:(y + 1) * size * 4] for y in range(size))

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)

    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


rgba_cache = {}
if __name__ == "__main__":
    sizes = [16, 24, 32, 48, 64, 128, 256]
    for s in sizes:
        rgba_cache[s] = rgba(s)
    for s in [16, 32, 48, 64, 128, 256]:
        d = OUT / "hicolor" / f"{s}x{s}" / "apps"
        d.mkdir(parents=True, exist_ok=True)
        (d / "tasker.png").write_bytes(png(s))
    ico_sizes = [16, 24, 32, 48, 64, 256]
    pngs = [png(s) for s in ico_sizes]
    header = struct.pack("<HHH", 0, 1, len(ico_sizes))
    offset = 6 + 16 * len(ico_sizes)
    entries = b""
    for s, p in zip(ico_sizes, pngs):
        d = 0 if s >= 256 else s
        entries += struct.pack("<BBBBHHII", d, d, 0, 0, 1, 32, len(p), offset)
        offset += len(p)
    (OUT / "tasker.ico").write_bytes(header + entries + b"".join(pngs))
    print("icons written to", OUT)
