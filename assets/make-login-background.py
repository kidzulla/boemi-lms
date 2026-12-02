"""Original abstract login background, drawn entirely by this script (no source image)."""
import math, random, struct, sys, zlib
W, H = 1920, 1280
random.seed(20261203)
# corner colours (cool neutrals): top-left, top-right, bottom-left, bottom-right
TL, TR, BL, BR = (236, 240, 247), (222, 229, 242), (244, 243, 240), (214, 224, 238)
px = [[0.0] * (W * 3) for _ in range(H)]
for y in range(H):
    v = y / (H - 1); row = px[y]
    for x in range(W):
        u = x / (W - 1)
        w = 6.0 * math.sin(u * 3.1 + v * 2.3) * math.cos(v * 2.7 - u * 1.4)
        i = x * 3
        for c in range(3):
            top = TL[c] + (TR[c] - TL[c]) * u
            bot = BL[c] + (BR[c] - BL[c]) * u
            row[i + c] = top + (bot - top) * v + w
def blend(cx, cy, r, col, alpha, ring=0.0, soft=1.5):
    """Filled disc (ring=0) or ring of given width, anti-aliased, optional soft edge."""
    x0, x1 = max(0, int(cx - r - soft - 2)), min(W, int(cx + r + soft + 2))
    y0, y1 = max(0, int(cy - r - soft - 2)), min(H, int(cy + r + soft + 2))
    for y in range(y0, y1):
        row = px[y]; dy = y - cy
        for x in range(x0, x1):
            d = math.hypot(x - cx, dy)
            e = abs(d - r) - ring / 2 if ring else d - r
            cov = min(1.0, max(0.0, 0.5 - e / soft))
            if cov <= 0: continue
            a = alpha * cov; i = x * 3
            row[i] += (col[0] - row[i]) * a; row[i+1] += (col[1] - row[i+1]) * a; row[i+2] += (col[2] - row[i+2]) * a
WHITE, INK, BLUE = (255, 255, 255), (120, 134, 158), (150, 176, 226)
# large soft glows
blend(380, 300, 520, WHITE, 0.38, soft=420)
blend(1560, 1040, 600, BLUE, 0.22, soft=520)
blend(1500, 180, 340, WHITE, 0.30, soft=300)
# concentric rings, bottom-left
for k, r in enumerate(range(140, 760, 88)):
    blend(250, 1180, r, INK, 0.20 - k * 0.02, ring=2.2)
# concentric rings, top-right
for k, r in enumerate(range(90, 520, 72)):
    blend(1700, 150, r, INK, 0.18 - k * 0.022, ring=2.0)
# scattered translucent discs and outlined dots
for cx, cy, r, a in [(1180, 420, 86, .34), (760, 900, 54, .30), (1010, 1080, 30, .36), (560, 250, 24, .40), (1420, 700, 40, .28)]:
    blend(cx, cy, r, WHITE, a); blend(cx, cy, r, INK, 0.22, ring=1.8)
# dotted diagonal band
for n in range(34):
    t = n / 33
    blend(520 + t * 980, 760 - t * 430 + 26 * math.sin(t * 9), 3.2 + 2.2 * math.sin(t * 3.14), INK, 0.34)
raw = bytearray()
for y in range(H):
    raw.append(0); row = px[y]
    raw.extend(max(0, min(255, int(v + random.random()))) for v in row)  # light dither against banding
def chunk(t, d): return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
open(sys.argv[1], "wb").write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", W, H, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(bytes(raw), 6)) + chunk(b"IEND", b""))
