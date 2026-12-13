#!/usr/bin/env python3
"""Compare a C# PNG with a Rust premul-BGRA BMP of the same scene.

Prints mean CIE76 delta-E and a global SSIM on the luma, after both images are
composited over the same dark bar colour. Writes a stacked PNG (C# on top).
"""

import argparse
import math
import struct
import zlib
from pathlib import Path


def load_csharp_png(path: Path):
    from PIL import Image

    im = Image.open(path).convert("RGBA")
    return im.size, list(im.getdata())


def load_rust_bmp(path: Path):
    data = path.read_bytes()
    w, h = struct.unpack_from("<ii", data, 18)
    h = abs(h)
    off = struct.unpack_from("<I", data, 10)[0]
    raw = data[off:]
    # Bottom-up premultiplied BGRA. Un-premultiply so it matches a PNG viewer.
    px = []
    row = w * 4
    for y in range(h - 1, -1, -1):
        s = y * row
        for x in range(w):
            i = s + x * 4
            b, g, r, a = raw[i], raw[i + 1], raw[i + 2], raw[i + 3]
            if 0 < a < 255:
                r = min(255, r * 255 // a)
                g = min(255, g * 255 // a)
                b = min(255, b * 255 // a)
            px.append((r, g, b, a))
    return (w, h), px


def composite(px, bg=(12, 18, 32)):
    out = []
    br, bgc, bb = bg
    for r, g, b, a in px:
        t = a / 255.0
        out.append((r * t + br * (1 - t), g * t + bgc * (1 - t), b * t + bb * (1 - t)))
    return out


def lin(u):
    u = u / 255.0
    return u / 12.92 if u <= 0.04045 else ((u + 0.055) / 1.055) ** 2.4


def lab(r, g, b):
    R, G, B = lin(r), lin(g), lin(b)
    X = (R * 0.4124564 + G * 0.3575761 + B * 0.1804375) / 0.95047
    Y = R * 0.2126729 + G * 0.7151522 + B * 0.0721750
    Z = (R * 0.0193339 + G * 0.1191920 + B * 0.9503041) / 1.08883

    def f(t):
        return t ** (1 / 3) if t > 0.008856 else 7.787 * t + 16 / 116

    L = 116 * f(Y) - 16
    A = 500 * (f(X) - f(Y))
    B = 200 * (f(Y) - f(Z))
    return L, A, B


def delta_e(a, b):
    s = 0.0
    for (r1, g1, b1), (r2, g2, b2) in zip(a, b):
        L1, A1, B1 = lab(r1, g1, b1)
        L2, A2, B2 = lab(r2, g2, b2)
        s += math.sqrt((L1 - L2) ** 2 + (A1 - A2) ** 2 + (B1 - B2) ** 2)
    return s / len(a)


def ssim_luma(a, b):
    def y(p):
        return 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]

    ya = [y(p) for p in a]
    yb = [y(p) for p in b]
    n = len(ya)
    ma = sum(ya) / n
    mb = sum(yb) / n
    va = sum((v - ma) ** 2 for v in ya) / n
    vb = sum((v - mb) ** 2 for v in yb) / n
    cov = sum((p - ma) * (q - mb) for p, q in zip(ya, yb)) / n
    c1 = (0.01 * 255) ** 2
    c2 = (0.03 * 255) ** 2
    return ((2 * ma * mb + c1) * (2 * cov + c2)) / ((ma * ma + mb * mb + c1) * (va + vb + c2))


def write_png(path: Path, w: int, h: int, rgb):
    rows = []
    for y in range(h):
        row = bytearray([0])
        for x in range(w):
            r, g, b = rgb[y * w + x]
            row += bytes((int(r), int(g), int(b)))
        rows.append(bytes(row))

    def chunk(tag, payload):
        return struct.pack(">I", len(payload)) + tag + payload + struct.pack(">I", zlib.crc32(tag + payload) & 0xFFFFFFFF)

    ihdr = struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(b"".join(rows), 9)) + chunk(b"IEND", b"")
    path.write_bytes(png)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--csharp", required=True)
    ap.add_argument("--rust", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--label", required=True)
    ap.add_argument("--min-ssim", type=float, default=0.0)
    ap.add_argument("--max-delta", type=float, default=1e9)
    args = ap.parse_args()
    (cw, ch), cpx = load_csharp_png(Path(args.csharp))
    (rw, rh), rpx = load_rust_bmp(Path(args.rust))
    if (cw, ch) != (rw, rh):
        raise SystemExit(f"size {cw}x{ch} vs {rw}x{rh}")
    ca = composite(cpx)
    ra = composite(rpx)
    de = delta_e(ca, ra)
    sm = ssim_luma(ca, ra)
    gap = [(18, 22, 32)] * cw
    stacked = ca + gap * 4 + ra
    write_png(Path(args.out), cw, ch * 2 + 4, stacked)
    print(f"{args.label}\t{cw}x{ch}\tdeltaE={de:.2f}\tSSIM={sm:.4f}")
    if de > args.max_delta or sm < args.min_ssim:
        raise SystemExit(f"{args.label} missed the target (deltaE<={args.max_delta}, SSIM>={args.min_ssim})")


if __name__ == "__main__":
    main()
