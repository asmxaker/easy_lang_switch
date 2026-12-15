#!/usr/bin/env python3
"""Draws the easy_lang_switch app icon (two opposing arrows on a blue rounded square).

Writes a 1024x1024 PNG and (optionally) an .icns next to it:

    python3 tools/make-icon.py assets/icons/easy_lang_switch-1024.png
    python3 tools/make-icon.py assets/icons/easy_lang_switch-1024.png --icns assets/AppIcon.icns

Pure standard library; scaling for the iconset is done by macOS `sips`.
"""
import math
import os
import struct
import subprocess
import sys
import tempfile
import zlib

SIZE = 1024


def write_png(path, width, height, pixels):
    def chunk(tag, data):
        return (
            struct.pack(">I", len(data))
            + tag
            + data
            + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
        )

    raw = b"".join(
        b"\x00" + pixels[y * width * 4 : (y + 1) * width * 4] for y in range(height)
    )
    header = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n")
        f.write(chunk(b"IHDR", header))
        f.write(chunk(b"IDAT", zlib.compress(raw, 9)))
        f.write(chunk(b"IEND", b""))


def rounded_rect_sdf(x, y, cx, cy, half, radius):
    qx = abs(x - cx) - (half - radius)
    qy = abs(y - cy) - (half - radius)
    outside = math.hypot(max(qx, 0.0), max(qy, 0.0))
    inside = min(max(qx, qy), 0.0)
    return outside + inside - radius


def segment_sdf(x, y, ax, ay, bx, by, radius):
    px, py = x - ax, y - ay
    dx, dy = bx - ax, by - ay
    t = max(0.0, min(1.0, (px * dx + py * dy) / (dx * dx + dy * dy)))
    return math.hypot(px - t * dx, py - t * dy) - radius


def clamp(v, lo, hi):
    return max(lo, min(hi, v))


def lerp(a, b, t):
    return a + (b - a) * t


def render():
    # Union of capsules: top arrow points right, bottom arrow points left.
    strokes = [
        # Top shaft + head.
        (258, 404, 676, 404, 34),
        (612, 310, 732, 404, 34),
        (612, 498, 732, 404, 34),
        # Bottom shaft + head.
        (766, 620, 348, 620, 34),
        (412, 526, 292, 620, 34),
        (412, 714, 292, 620, 34),
    ]
    top = (86, 170, 255)
    bottom = (58, 84, 235)

    pixels = bytearray(SIZE * SIZE * 4)
    for y in range(SIZE):
        t = y / (SIZE - 1)
        bg_r = lerp(top[0], bottom[0], t)
        bg_g = lerp(top[1], bottom[1], t)
        bg_b = lerp(top[2], bottom[2], t)
        for x in range(SIZE):
            bg_cover = clamp(0.5 - rounded_rect_sdf(x, y, 512, 512, 448, 200), 0.0, 1.0)
            if bg_cover <= 0.0:
                continue
            glyph_dist = min(
                segment_sdf(x, y, ax, ay, bx, by, r) for ax, ay, bx, by, r in strokes
            )
            glyph = clamp(0.5 - glyph_dist, 0.0, 1.0)
            # Subtle drop shadow under the arrows.
            shadow = clamp(0.5 - (glyph_dist - 10), 0.0, 1.0) * 0.14
            r = lerp(bg_r, 20, shadow)
            g = lerp(bg_g, 40, shadow)
            b = lerp(bg_b, 120, shadow)
            r = lerp(r, 255, glyph)
            g = lerp(g, 255, glyph)
            b = lerp(b, 255, glyph)
            offset = (y * SIZE + x) * 4
            pixels[offset] = int(round(r))
            pixels[offset + 1] = int(round(g))
            pixels[offset + 2] = int(round(b))
            pixels[offset + 3] = int(round(bg_cover * 255))
    return bytes(pixels)


def make_icns(master_png, icns_path):
    with tempfile.TemporaryDirectory() as tmp:
        iconset = os.path.join(tmp, "AppIcon.iconset")
        os.mkdir(iconset)
        for size in (16, 32, 128, 256, 512):
            for scale in (1, 2):
                px = size * scale
                name = f"icon_{size}x{size}{'@2x' if scale == 2 else ''}.png"
                subprocess.run(
                    ["sips", "-z", str(px), str(px), master_png, "--out", os.path.join(iconset, name)],
                    check=True,
                    stdout=subprocess.DEVNULL,
                    stderr=subprocess.DEVNULL,
                )
        os.makedirs(os.path.dirname(os.path.abspath(icns_path)), exist_ok=True)
        subprocess.run(
            ["iconutil", "-c", "icns", iconset, "-o", icns_path],
            check=True,
        )


def main():
    if len(sys.argv) < 2:
        print(__doc__)
        raise SystemExit(2)
    out = sys.argv[1]
    os.makedirs(os.path.dirname(os.path.abspath(out)), exist_ok=True)
    write_png(out, SIZE, SIZE, render())
    print(f"wrote {out}")
    if "--icns" in sys.argv:
        icns = sys.argv[sys.argv.index("--icns") + 1]
        make_icns(out, icns)
        print(f"wrote {icns}")


if __name__ == "__main__":
    main()
