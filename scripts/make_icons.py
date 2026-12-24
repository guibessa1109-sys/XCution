#!/usr/bin/env python3
"""Gera os ícones do XCution (PNG) sem dependências externas.

Uso: python3 scripts/make_icons.py
Saída: android/res/mipmap-*/ic_launcher.png e branding/icon-512.png
"""
import math
import os
import struct
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

BG = (10, 10, 12)
CRIMSON = (255, 46, 77)
CRIMSON_LIGHT = (255, 107, 129)


def write_png(path, w, h, rgba):
    raw = b"".join(
        b"\x00" + bytes(rgba[y * w * 4:(y + 1) * w * 4]) for y in range(h)
    )

    def chunk(tag, data):
        c = struct.pack(">I", len(data)) + tag + data
        return c + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n")
        f.write(chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)))
        f.write(chunk(b"IDAT", zlib.compress(raw, 9)))
        f.write(chunk(b"IEND", b""))


def seg_dist(px, py, ax, ay, bx, by):
    vx, vy = bx - ax, by - ay
    wx, wy = px - ax, py - ay
    t = (wx * vx + wy * vy) / (vx * vx + vy * vy)
    t = max(0.0, min(1.0, t))
    dx, dy = px - (ax + t * vx), py - (ay + t * vy)
    return math.hypot(dx, dy)


def mix(a, b, t):
    t = max(0.0, min(1.0, t))
    return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(3))


def sample(x, y):
    # x, y em [-1, 1]
    # fundo com glow crimson vindo de baixo
    glow = math.exp(-((x * x + (y - 0.85) ** 2) / 0.55))
    col = mix(BG, (28, 8, 14), glow * 0.9)

    # X principal
    d1 = seg_dist(x, y, -0.62, -0.62, 0.62, 0.62)
    d2 = seg_dist(x, y, 0.62, -0.62, -0.62, 0.62)
    if d1 <= 0.15:
        col = CRIMSON
    if d2 <= 0.15:
        col = CRIMSON_LIGHT

    # losango externo
    dl = abs(abs(x) + abs(y) - 0.88) / math.sqrt(2.0)
    if dl <= 0.028:
        col = mix(col, CRIMSON, 0.65)

    # centro: anel crimson com miolo escuro
    r = math.hypot(x, y)
    if r <= 0.135:
        col = mix(col, BG, 0.92)
    if 0.085 <= r <= 0.135:
        col = CRIMSON

    return col


def render(size, ss=3):
    out = bytearray(size * size * 4)
    inv = 1.0 / (size * ss)
    for oy in range(size):
        for ox in range(size):
            r = g = b = 0.0
            for sy in range(ss):
                for sx in range(ss):
                    x = (ox * ss + sx + 0.5) * inv * 2.0 - 1.0
                    y = (oy * ss + sy + 0.5) * inv * 2.0 - 1.0
                    cr, cg, cb = sample(x, y)
                    r += cr
                    g += cg
                    b += cb
            n = ss * ss
            i = (oy * size + ox) * 4
            out[i] = int(r / n)
            out[i + 1] = int(g / n)
            out[i + 2] = int(b / n)
            out[i + 3] = 255
    return out


def main():
    densities = {
        "mdpi": 48,
        "hdpi": 72,
        "xhdpi": 96,
        "xxhdpi": 144,
        "xxxhdpi": 192,
    }
    # Bug corrigido aqui: este script já gerava o tamanho certo por densidade
    # (48/72/96/144/192), mas só escrevia `ic_launcher.png` — o
    # `ic_launcher_round.png` de cada pasta era sobrescrito depois, por fora
    # deste script, sempre com a MESMA imagem de 1254x1254 em todas as
    # densidades (confirmado: os 10 PNGs em `android/res/mipmap-*/` tinham o
    # mesmo md5). Agora as duas variantes saem daqui, do mesmo render já
    # redimensionado para a densidade certa.
    cache = {}
    for name, size in densities.items():
        rgba = render(size)
        cache[size] = rgba
        base_dir = os.path.join(ROOT, "android", "res", f"mipmap-{name}")
        for fname in ("ic_launcher.png", "ic_launcher_round.png"):
            path = os.path.join(base_dir, fname)
            write_png(path, size, size, rgba)
            print("wrote", path)

    big = render(512, ss=2)
    path = os.path.join(ROOT, "branding", "icon-512.png")
    write_png(path, 512, 512, big)
    print("wrote", path)


if __name__ == "__main__":
    main()
