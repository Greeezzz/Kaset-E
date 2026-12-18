#!/usr/bin/env python3
"""Generator spek Profile Border Kaset (Desktop GPUI + Android Compose).

Satu sumber geometri untuk 8 border (6 event musiman + dev Voyager + dev Kaori).
Hasilnya dua berkas yang isinya identik angka demi angka:

    crates/kaset-desktop/src/border_spec.rs
    android-native/app/src/main/java/app/kaset/mobile/ui/BorderSpec.kt

Jalankan dari root repo:  python3 scripts/gen_border_spec.py
Pratinjau (SVG per frame, tanpa dependensi):  python3 scripts/gen_border_spec.py --preview out_dir

Ruang gambar 120x120, pusat (60,60), cakram avatar r=40. Dekorasi boleh keluar
sampai ~r66. Semua bentuk hanya lingkaran, busur, garis, dan poligon, supaya
gampang dilukis di GPUI `PathBuilder` maupun Compose `DrawScope`.

Gerak (Motion), dihitung sama di Rust, Kotlin, dan pratinjau ini:
    SPIN  putar terus mengelilingi (px,py); a = arah (+1 searah jarum jam)
    PULSE kedip: alpha 0.35..1 dan skala 1 ± a/2 di sekitar (px,py)
    SWAY  ayun ± a derajat di sekitar (px,py)
    DRIFT geser (a,b) selama satu siklus, putar c derajat, alpha masuk-keluar
Semua periode dipilih pembagi 120 detik, jadi jam 0..120 detik berulang mulus.
Pose diam (animasi dimatikan / reduced motion) = rancangan aslinya.
"""
import math
import subprocess
import sys
from pathlib import Path

CX = CY = 60.0
NONE, SPIN, PULSE, SWAY, DRIFT = 0, 1, 2, 3, 4
CLOCK_WRAP = 120.0


# ── util geometri ────────────────────────────────────────────────────────────
def pt(r, a, cx=CX, cy=CY):
    return (cx + r * math.cos(math.radians(a)), cy + r * math.sin(math.radians(a)))


def rot(p, deg, c=(CX, CY)):
    a = math.radians(deg)
    x, y = p[0] - c[0], p[1] - c[1]
    return (c[0] + x * math.cos(a) - y * math.sin(a), c[1] + x * math.sin(a) + y * math.cos(a))


def bez(p0, p1, p2, p3, n=10):
    out = []
    for i in range(1, n + 1):
        t = i / n
        u = 1 - t
        out.append((
            u**3 * p0[0] + 3 * u * u * t * p1[0] + 3 * u * t * t * p2[0] + t**3 * p3[0],
            u**3 * p0[1] + 3 * u * u * t * p1[1] + 3 * u * t * t * p2[1] + t**3 * p3[1],
        ))
    return out


def ellipse_poly(cx, cy, rx, ry, rot_deg=0.0, rot_c=None, n=20):
    pts = []
    for i in range(n):
        a = 2 * math.pi * i / n
        pts.append((cx + rx * math.cos(a), cy + ry * math.sin(a)))
    if rot_deg:
        c = rot_c or (cx, cy)
        pts = [rot(p, rot_deg, c) for p in pts]
    return pts


def svg_arc(p0, p1, rx, ry, large, sweep, n=14):
    """Titik-titik busur SVG (rx==ry) dari p0 ke p1, tanpa p0."""
    x1, y1 = p0
    x2, y2 = p1
    dx, dy = (x1 - x2) / 2, (y1 - y2) / 2
    lam = (dx * dx) / (rx * rx) + (dy * dy) / (ry * ry)
    if lam > 1:
        rx *= math.sqrt(lam)
        ry = rx
    num = rx * rx * ry * ry - rx * rx * dy * dy - ry * ry * dx * dx
    den = rx * rx * dy * dy + ry * ry * dx * dx
    co = math.sqrt(max(0.0, num / den)) if den else 0.0
    if large == sweep:
        co = -co
    cxp, cyp = co * (rx * dy / ry), co * -(ry * dx / rx)
    cx, cy = cxp + (x1 + x2) / 2, cyp + (y1 + y2) / 2
    th1 = math.atan2((y1 - cy) / ry, (x1 - cx) / rx)
    th2 = math.atan2((y2 - cy) / ry, (x2 - cx) / rx)
    dth = th2 - th1
    if sweep and dth < 0:
        dth += 2 * math.pi
    if not sweep and dth > 0:
        dth -= 2 * math.pi
    return [(cx + rx * math.cos(th1 + dth * i / n), cy + ry * math.sin(th1 + dth * i / n)) for i in range(1, n + 1)]


def star(cx, cy, rv, rh, ri, rot_deg):
    pts = [(0, -rv), (ri, -ri), (rh, 0), (ri, ri), (0, rv), (-ri, ri), (-rh, 0), (-ri, -ri)]
    c, s = math.cos(math.radians(rot_deg)), math.sin(math.radians(rot_deg))
    return [(cx + x * c - y * s, cy + x * s + y * c) for x, y in pts]


# ── model ────────────────────────────────────────────────────────────────────
def motion(kind=NONE, period=0.0, phase=0.0, a=0.0, b=0.0, c=0.0, px=CX, py=CY):
    return dict(kind=kind, period=period, phase=phase, a=a, b=b, c=c, px=px, py=py)


class Group:
    def __init__(self, mo):
        self.motion = mo
        self.ops = []

    def ring(self, r, w, col, a=1.0, start=0.0, sweep=360.0, dash=None):
        on, off = dash or (0.0, 0.0)
        self.ops.append(dict(t="ring", r=r, w=w, col=col, a=a, start=start, sweep=sweep, don=on, doff=off))

    def poly(self, pts, fill=None, fa=1.0, stroke=None, sw=0.0, sa=1.0, closed=True):
        self.ops.append(dict(t="poly", pts=list(pts), fill=fill or "#000000", fa=(fa if fill else 0.0),
                             stroke=stroke or "#000000", sw=(sw if stroke else 0.0), sa=sa, closed=closed))

    def dot(self, x, y, r, col=None, a=1.0, stroke=None, sw=0.0):
        self.ops.append(dict(t="dot", x=x, y=y, r=r, col=col or "#000000", a=(a if col else 0.0),
                             stroke=stroke or "#000000", sw=(sw if stroke else 0.0)))

    def line(self, x1, y1, x2, y2, w, col, a=1.0):
        self.ops.append(dict(t="line", x1=x1, y1=y1, x2=x2, y2=y2, w=w, col=col, a=a))


class Spec:
    def __init__(self, sid):
        self.id = sid
        self.groups = []

    def group(self, mo=None):
        g = Group(mo or motion())
        self.groups.append(g)
        return g


BG = "#14171C"


# ── 6 border event ───────────────────────────────────────────────────────────
def winter():
    c1, c2 = "#7DD3FC", "#BAE6FD"
    s = Spec("winter")
    s.group(motion(SPIN, 60, 0, a=1)).ring(46, 1, c1, a=0.6, dash=(1, 3.2))
    s.group().ring(55, 1.5, c1)
    base = [(60, 1), (64, 9.5), (60, 18), (56, 9.5)]
    for k in range(4):
        piv = rot((60, 9.5), k * 90)
        g = s.group(motion(PULSE, 4, k * 0.25, a=0.3, px=piv[0], py=piv[1]))
        g.poly([rot(p, k * 90) for p in base], fill=c1, fa=0.22, stroke=c1, sw=1.2)
        a, b = rot((60, 3), k * 90), rot((60, 16), k * 90)
        g.line(a[0], a[1], b[0], b[1], 1, c2)
    g = s.group(motion(PULSE, 4, 0.5, a=0))
    for k in range(4):
        a, b = rot((60, 5), 45 + k * 90), rot((60, 10), 45 + k * 90)
        g.line(a[0], a[1], b[0], b[1], 1, c2)
    return s


def spring():
    c1, c2 = "#86EFAC", "#F9A8D4"
    s = Spec("spring")
    s.group().ring(55, 1.6, c1)
    s.group(motion(SPIN, 15, 0, a=1)).ring(55, 3, c2, start=-92, sweep=80 / (2 * math.pi * 55) * 360)
    s.group(motion(SPIN, 60, 0, a=-1)).ring(46.5, 1, c1, a=0.5, dash=(38, 7))
    g = s.group(motion(SWAY, 5, 0, a=10, px=98.9, py=21.1))
    for k in range(5):
        g.poly(ellipse_poly(98.9, 15.6, 3, 5, k * 72, (98.9, 21.1)), fill=c2)
    g.dot(98.9, 21.1, 2, BG)
    g.dot(98.9, 21.1, 1, c1)
    g = s.group(motion(SWAY, 6, 0.3, a=7, px=21.1, py=98.9))
    for r_ in (-35, 35):
        g.poly(ellipse_poly(21.1, 97, 2.2, 5.5, r_, (21.1, 98.9)), fill=c1)
    return s


def summer():
    c1, c2 = "#F59E0B", "#FCD34D"
    s = Spec("summer")
    g = s.group(motion(PULSE, 4, 0, a=0))
    g.ring(50, 12, c1, a=0.09)
    g.ring(50, 6.5, c1, a=0.18)
    g = s.group()
    g.ring(50, 2.6, c1)
    g.ring(44.5, 0.9, c2, a=0.7)
    s.group(motion(SPIN, 30, 0, a=1)).ring(56.5, 5, c1, dash=(1.6, 13.19))
    return s


def fall():
    c1, c2 = "#EA580C", "#FDBA74"
    s = Spec("fall")
    s.group().ring(56, 1.5, c1)
    s.group(motion(SPIN, 60, 0, a=-1)).ring(51, 3.6, c1, start=-41, dash=(74, 6.1))
    s.group().ring(45.5, 0.8, c2, a=0.6)
    for k, (x, y) in enumerate([(96.1, 23.9), (96.1, 96.1), (23.9, 96.1), (23.9, 23.9)]):
        s.group(motion(PULSE, 5, k * 0.25, a=0.4, px=x, py=y)).dot(x, y, 2.1, c2)
    return s


def ramadhan():
    c1, c2 = "#10B981", "#D4A94B"
    s = Spec("ramadhan")
    g = s.group()
    g.ring(54, 3, c1, start=-69.2, sweep=300 / (2 * math.pi * 54) * 360)
    g.ring(48.5, 1, c2, start=-75, sweep=279 / (2 * math.pi * 48.5) * 360)
    # bulan sabit: M60.24 1 A8 8 0 1 0 67.48 11.85 A6.6 6.6 0 1 1 60.24 1 Z, digeser -6
    p0, p1 = (60.24, 1.0), (67.48, 11.85)
    moon = [p0] + svg_arc(p0, p1, 8, 8, 1, 0) + svg_arc(p1, p0, 6.6, 6.6, 1, 1)
    moon = [(x - 6, y) for x, y in moon]
    s.group(motion(PULSE, 6, 0, a=0.08, px=58, py=8)).poly(moon, fill=c2)
    star4 = [(72, 4.5), (73.1, 7.9), (76.5, 9), (73.1, 10.1), (72, 13.5), (70.9, 10.1), (67.5, 9), (70.9, 7.9)]
    s.group(motion(PULSE, 3, 0.3, a=0.5, px=72, py=9)).poly(star4, fill=c2)
    for k, (x, y, pts) in enumerate([
        (114, 60, [(114, 56.5), (117.5, 60), (114, 63.5), (110.5, 60)]),
        (6, 60, [(6, 56.5), (9.5, 60), (6, 63.5), (2.5, 60)]),
        (60, 114, [(56.5, 114), (60, 117.5), (63.5, 114), (60, 110.5)]),
    ]):
        s.group(motion(PULSE, 4, 0.2 + k * 0.3, a=0.4, px=x, py=y)).poly(pts, fill=c2)
    return s


def lebaran():
    c1, c2 = "#EAB308", "#F3E3A3"
    s = Spec("lebaran")
    s.group().ring(54, 1.8, c1)
    s.group(motion(SPIN, 60, 0, a=1)).ring(47, 1.1, c2, a=0.85, dash=(1, 3.4))
    sq = [(-4.2, -4.2), (4.2, -4.2), (4.2, 4.2), (-4.2, 4.2)]
    for k, (x, y) in enumerate([(60, 7), (113, 60), (60, 113), (7, 60)]):
        g = s.group(motion(SPIN, 20, 0, a=(1 if k % 2 == 0 else -1), px=x, py=y))
        g.poly([(x + a, y + b) for a, b in sq], fill=BG, stroke=c1, sw=1.2)
        g.poly([rot((x + a, y + b), 45, (x, y)) for a, b in sq], fill=BG, stroke=c1, sw=1.2)
    for k, (pts, l1, l2) in enumerate([
        ([(98.2, 15.6), (101.4, 21.8), (98.2, 28), (95, 21.8)], (96.4, 21.8, 100, 21.8), (98.2, 19.2, 98.2, 24.4)),
        ([(98.2, 92), (101.4, 98.2), (98.2, 104.4), (95, 98.2)], (96.4, 98.2, 100, 98.2), (98.2, 95.6, 98.2, 100.8)),
        ([(21.8, 92), (25, 98.2), (21.8, 104.4), (18.6, 98.2)], (20, 98.2, 23.6, 98.2), (21.8, 95.6, 21.8, 100.8)),
        ([(21.8, 15.6), (25, 21.8), (21.8, 28), (18.6, 21.8)], (20, 21.8, 23.6, 21.8), (21.8, 19.2, 21.8, 24.4)),
    ]):
        cxx = sum(p[0] for p in pts) / 4
        cyy = sum(p[1] for p in pts) / 4
        g = s.group(motion(PULSE, 5, k * 0.25, a=0.3, px=cxx, py=cyy))
        g.poly(pts, fill=BG, stroke=c1, sw=1)
        g.line(*l1, 0.8, c2)
        g.line(*l2, 0.8, c2)
    return s


# ── dev Voyager ──────────────────────────────────────────────────────────────
def voyager():
    peri, gold, cream, indigo, bronze = "#7C82D6", "#E8B84A", "#F3E6CC", "#1B1F4A", "#A07A3A"
    s = Spec("dev_voyager")
    g = s.group()
    g.ring(51, 8, indigo)
    g.ring(55.2, 1.6, peri)
    g.ring(46.8, 0.9, gold, a=0.85)
    s.group(motion(SPIN, 120, 0, a=1)).ring(58.8, 2.2, peri, a=0.6, dash=(1.2, 29.5))
    # renda krem: 11 busur menggantung r41.8, 26..154 derajat
    lace = []
    n, a0, a1, r = 11, 26.0, 154.0, 41.8
    step = (a1 - a0) / n
    for i in range(n):
        p1, p2 = pt(r, a0 + i * step), pt(r, a0 + (i + 1) * step)
        m = ((p1[0] + p2[0]) / 2, (p1[1] + p2[1]) / 2)
        rr = math.hypot(p2[0] - p1[0], p2[1] - p1[1]) / 2
        mid = a0 + (i + 0.5) * step
        u = (math.cos(math.radians(mid)), math.sin(math.radians(mid)))
        e1 = ((p1[0] - m[0]) / rr, (p1[1] - m[1]) / rr)
        if i == 0:
            lace.append(p1)
        for j in range(1, 9):
            t = math.pi * j / 8
            lace.append((m[0] + rr * (math.cos(t) * e1[0] + math.sin(t) * u[0]),
                         m[1] + rr * (math.cos(t) * e1[1] + math.sin(t) * u[1])))
    s.group().poly(lace, stroke=cream, sw=1.1, closed=False)
    sat = pt(55.2, 24)
    g = s.group(motion(SPIN, 24, 0, a=1))
    g.dot(sat[0], sat[1], 5, None, stroke=gold, sw=0.8)
    g.ops[-1]["sa"] = 0.55
    g.dot(sat[0], sat[1], 2.5, gold)
    big, small = pt(56, -52), pt(56, -138)
    g = s.group(motion(PULSE, 4, 0, a=0.3, px=big[0], py=big[1]))
    g.poly(star(big[0], big[1], 11, 6.8, 1.8, 14), fill=gold)
    g.dot(big[0], big[1], 1.5, cream)
    s.group(motion(PULSE, 3, 0.4, a=0.35, px=small[0], py=small[1])).poly(star(small[0], small[1], 6.2, 4, 1.2, -12), fill=gold)
    s.group(motion(PULSE, 2, 0.7, a=0.4, px=103, py=40)).poly(star(103, 40, 3.6, 2.4, 0.8, 8), fill=cream)
    for k, (x, y) in enumerate([pt(51, 205), (pt(51, -85)[0] + 14, pt(51, -85)[1] + 1), pt(51, -160)]):
        s.group(motion(PULSE, 3, 0.2 + k * 0.3, a=0.2, px=x, py=y)).dot(x, y, 0.9 - 0.05 * (k > 0), cream)
    g = s.group()
    g.dot(60, 111.4, 4.7, indigo, stroke=bronze, sw=1.3)
    g.line(57.7, 109.1, 62.3, 113.7, 1, bronze)
    g.line(62.3, 109.1, 57.7, 113.7, 1, bronze)
    g.dot(60, 111.4, 1, gold)
    return s


# ── dev Kaori ────────────────────────────────────────────────────────────────
def kaori():
    wood, sheen, dark, gold, cream = "#C9772F", "#F0A94F", "#3A1C0A", "#F5C451", "#FBE9B0"
    coral, pink, sky, mint = "#F2547D", "#F9B4CA", "#6FD3EE", "#8BDDA0"
    s = Spec("dev_kaori")
    g = s.group()
    g.ring(50.5, 6.6, wood)
    g.ring(48.4, 0.7, dark)
    g.ring(52.6, 0.7, dark)
    s.group(motion(SPIN, 8, 0, a=1)).ring(50.5, 1.8, sheen, start=-140, sweep=86.4)
    s.group().ring(45.6, 0.9, gold, a=0.85)
    # busur biola: ayun pelan di sepanjang cincin
    g = s.group(motion(SWAY, 5, 0, a=5))
    g.ring(58, 2, sheen, start=112, sweep=100)
    g.ring(55.9, 1.1, cream, a=0.9, start=128, sweep=78)
    g.ring(58, 4.4, wood, start=112, sweep=10)
    g.ring(58, 1.2, dark, start=113, sweep=8)
    fp = pt(58, 123.2)
    g.dot(fp[0], fp[1], 1.5, gold)
    # kelopak sakura jatuh
    sak = ([(0, 3.8)] + bez((0, 3.8), (-3.4, 1.8), (-3.9, -2.8), (-1.5, -4.2)) + [(0, -2.9), (1.5, -4.2)]
           + bez((1.5, -4.2), (3.9, -2.8), (3.4, 1.8), (0, 3.8)))
    for k, (r_, ang, rt, sc, per, ph) in enumerate([(54, 32, 28, 1.55, 10, 0.0), (60.5, 58, -38, 1.25, 8, 0.35),
                                                    (62, 6, 72, 1.1, 12, 0.6), (58, 84, 150, 0.95, 6, 0.8)]):
        x, y = pt(r_, ang)
        poly = []
        for px_, py_ in sak:
            px_, py_ = px_ * sc, py_ * sc
            a_ = math.radians(rt)
            poly.append((x + px_ * math.cos(a_) - py_ * math.sin(a_), y + px_ * math.sin(a_) + py_ * math.cos(a_)))
        s.group(motion(DRIFT, per, ph, a=3.5, b=7, c=50, px=x, py=y)).poly(poly, fill=pink, stroke="#0D0F12", sw=0.7)
    # confetti cat air
    for k, (r_, ang, rr, col) in enumerate([(58.5, -14, 1.3, sky), (57.5, -70, 1.1, mint), (58.5, -95, 1.4, pink),
                                            (58, -118, 1.0, sky), (57, -165, 1.2, mint), (58.5, 160, 1.1, pink),
                                            (58.8, 96, 1.2, sky), (58, -60, 0.9, gold)]):
        x, y = pt(r_, ang)
        s.group(motion(PULSE, [2, 3, 4, 5][k % 4], (k * 0.37) % 1, a=0.5, px=x, py=y)).dot(x, y, rr, col)
    # kilau cahaya senja kiri atas
    sx, sy = pt(55, -140)
    g = s.group(motion(PULSE, 3, 0, a=0.15, px=sx, py=sy))
    g.dot(sx, sy, 5.6, None, stroke=gold, sw=0.8)
    g.ops[-1]["sa"] = 0.55
    g.poly(star(sx, sy, 10.5, 10.5, 1.4, 0), fill=gold)
    g.poly(star(sx, sy, 6, 6, 1, 45), fill=gold, fa=0.75)
    g.dot(sx, sy, 2.3, cream)
    # jepit bunga koral kanan atas
    fx, fy = pt(54, -42)
    g = s.group(motion(SWAY, 5, 0.2, a=7, px=fx, py=fy))
    petal = [(0, 0)] + bez((0, 0), (-4.4, -2.2), (-4.8, -8.6), (0, -9.4)) + bez((0, -9.4), (4.8, -8.6), (4.4, -2.2), (0, 0))
    for k in range(5):
        a_ = math.radians(10 + 72 * k)
        g.poly([(fx + x * math.cos(a_) - y * math.sin(a_), fy + x * math.sin(a_) + y * math.cos(a_)) for x, y in petal],
               fill=coral, stroke="#0D0F12", sw=0.7)
    g.dot(fx, fy, 2.6, gold, stroke="#0D0F12", sw=0.6)
    g.dot(fx, fy, 0.9, dark)
    return s


def padlock():
    s = Spec("lock")
    g = s.group()
    g.dot(98, 98, 14, "#0D0F12", stroke="#4B5563", sw=1.5)
    g.poly([(91, 97), (105, 97), (105, 107), (91, 107)], fill="#9AA3AF")
    sh = [(94, 97), (94, 93.5)] + svg_arc((94, 93.5), (102, 93.5), 4, 4, 0, 1, 10) + [(102, 97)]
    g.poly(sh, stroke="#9AA3AF", sw=2, closed=False)
    return s


SPECS = [winter(), spring(), summer(), fall(), ramadhan(), lebaran(), voyager(), kaori()]
LOCK = padlock()
ALIASES = {"dev": "dev_voyager", "dev_plate": "dev_voyager"}


# ── tint & pose (harus sama dengan Rust/Kotlin) ──────────────────────────────
def hex_rgb(h):
    h = h.lstrip("#")
    return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4))


def tint(h):
    r, g, b = hex_rgb(h)
    luma = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255.0
    lo, hi = (0x2E, 0x34, 0x3D), (0x7A, 0x84, 0x91)
    return "#%02X%02X%02X" % tuple(round(lo[i] + (hi[i] - lo[i]) * luma) for i in range(3))


def pose(m, t, animated):
    """(angle, scale, dx, dy, alpha_mul) — identik dengan border_spec.rs / BorderSpec.kt."""
    k = m["kind"]
    if k == NONE:
        return 0.0, 1.0, 0.0, 0.0, 1.0
    cyc = (t / m["period"] + m["phase"]) if animated else None
    if k == SPIN:
        ang = 360.0 * (m["a"] * (t / m["period"] if animated else 0.0) + m["phase"])
        return ang, 1.0, 0.0, 0.0, 1.0
    if k == PULSE:
        s = 0.5 + 0.5 * math.sin(2 * math.pi * cyc) if animated else 1.0
        return 0.0, 1.0 + m["a"] * (s - 0.5), 0.0, 0.0, 0.35 + 0.65 * s
    if k == SWAY:
        return (m["a"] * math.sin(2 * math.pi * cyc) if animated else 0.0), 1.0, 0.0, 0.0, 1.0
    u = (cyc - math.floor(cyc)) if animated else 0.5
    env = math.sin(math.pi * u) ** 0.5
    return m["c"] * (u - 0.5), 1.0, m["a"] * (u - 0.5), m["b"] * (u - 0.5), env


# ── emit Rust ────────────────────────────────────────────────────────────────
def fl(v):
    s = ("%.2f" % v).rstrip("0")
    return s + "0" if s.endswith(".") else s


def hx(c):
    return "0x" + c.lstrip("#").upper()


def rust_motion(m):
    return (f"Motion {{ kind: {m['kind']}, period: {fl(m['period'])}, phase: {fl(m['phase'])}, a: {fl(m['a'])}, "
            f"b: {fl(m['b'])}, c: {fl(m['c'])}, px: {fl(m['px'])}, py: {fl(m['py'])} }}")


def rust_op(o):
    if o["t"] == "ring":
        return (f"Op::Ring {{ r: {fl(o['r'])}, w: {fl(o['w'])}, color: {hx(o['col'])}, alpha: {fl(o['a'])}, "
                f"start: {fl(o['start'])}, sweep: {fl(o['sweep'])}, dash_on: {fl(o['don'])}, dash_off: {fl(o['doff'])} }}")
    if o["t"] == "poly":
        pts = ", ".join(f"({fl(x)}, {fl(y)})" for x, y in o["pts"])
        return (f"Op::Poly {{ pts: &[{pts}], fill: {hx(o['fill'])}, fill_a: {fl(o['fa'])}, stroke: {hx(o['stroke'])}, "
                f"stroke_w: {fl(o['sw'])}, stroke_a: {fl(o['sa'])}, closed: {'true' if o['closed'] else 'false'} }}")
    if o["t"] == "dot":
        return (f"Op::Dot {{ x: {fl(o['x'])}, y: {fl(o['y'])}, r: {fl(o['r'])}, color: {hx(o['col'])}, alpha: {fl(o['a'])}, "
                f"stroke: {hx(o['stroke'])}, stroke_w: {fl(o['sw'])}, stroke_a: {fl(o.get('sa', 1.0))} }}")
    return (f"Op::Line {{ x1: {fl(o['x1'])}, y1: {fl(o['y1'])}, x2: {fl(o['x2'])}, y2: {fl(o['y2'])}, "
            f"w: {fl(o['w'])}, color: {hx(o['col'])}, alpha: {fl(o['a'])} }}")


def emit_rust():
    out = ['''//! Spek geometri Profile Border (DIHASILKAN oleh `scripts/gen_border_spec.py`, jangan diedit tangan).
//!
//! Ruang 120×120, pusat (60,60), cakram avatar r=40. Angka yang sama persis
//! dipakai `BorderSpec.kt` (Android), jadi kedua platform menggambar border yang sama.
#![allow(clippy::excessive_precision, clippy::approx_constant)]

use std::f32::consts::{PI, TAU};

pub const KIND_NONE: u8 = 0;
pub const KIND_SPIN: u8 = 1;
pub const KIND_PULSE: u8 = 2;
pub const KIND_SWAY: u8 = 3;
pub const KIND_DRIFT: u8 = 4;
/// Jam animasi berputar tiap 120 detik; semua periode adalah pembagi 120.
pub const CLOCK_WRAP: f32 = 120.0;

#[derive(Clone, Copy, Debug)]
pub struct Motion {
    pub kind: u8,
    pub period: f32,
    pub phase: f32,
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub px: f32,
    pub py: f32,
}

#[derive(Clone, Copy, Debug)]
pub enum Op {
    Ring { r: f32, w: f32, color: u32, alpha: f32, start: f32, sweep: f32, dash_on: f32, dash_off: f32 },
    Poly { pts: &'static [(f32, f32)], fill: u32, fill_a: f32, stroke: u32, stroke_w: f32, stroke_a: f32, closed: bool },
    Dot { x: f32, y: f32, r: f32, color: u32, alpha: f32, stroke: u32, stroke_w: f32, stroke_a: f32 },
    Line { x1: f32, y1: f32, x2: f32, y2: f32, w: f32, color: u32, alpha: f32 },
}

#[derive(Clone, Copy, Debug)]
pub struct Group {
    pub motion: Motion,
    pub ops: &'static [Op],
}

#[derive(Debug)]
pub struct BorderSpec {
    pub id: &'static str,
    pub groups: &'static [Group],
}

/// Pose satu grup pada waktu `t` detik.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub angle: f32,
    pub scale: f32,
    pub dx: f32,
    pub dy: f32,
    pub alpha: f32,
}

/// Hitung pose. `animated == false` memberi pose diam = rancangan aslinya.
pub fn pose(m: &Motion, t: f32, animated: bool) -> Pose {
    let id = Pose { angle: 0.0, scale: 1.0, dx: 0.0, dy: 0.0, alpha: 1.0 };
    if m.kind == KIND_NONE || m.period <= 0.0 {
        return id;
    }
    let cyc = t / m.period + m.phase;
    match m.kind {
        KIND_SPIN => {
            let turns = if animated { m.a * (t / m.period) + m.phase } else { m.phase };
            Pose { angle: 360.0 * turns, ..id }
        }
        KIND_PULSE => {
            let s = if animated { 0.5 + 0.5 * (TAU * cyc).sin() } else { 1.0 };
            Pose { scale: 1.0 + m.a * (s - 0.5), alpha: 0.35 + 0.65 * s, ..id }
        }
        KIND_SWAY => Pose { angle: if animated { m.a * (TAU * cyc).sin() } else { 0.0 }, ..id },
        _ => {
            let u = if animated { cyc - cyc.floor() } else { 0.5 };
            let env = (PI * u).sin().max(0.0).sqrt();
            Pose { angle: m.c * (u - 0.5), dx: m.a * (u - 0.5), dy: m.b * (u - 0.5), alpha: env, ..id }
        }
    }
}

/// Warna abu-abu untuk border terkunci (luma → ramp #2E343D..#7A8491).
pub fn tint_locked(rgb: u32) -> u32 {
    let r = ((rgb >> 16) & 0xFF) as f32;
    let g = ((rgb >> 8) & 0xFF) as f32;
    let b = (rgb & 0xFF) as f32;
    let luma = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255.0;
    let lerp = |lo: f32, hi: f32| (lo + (hi - lo) * luma).round() as u32;
    (lerp(46.0, 122.0) << 16) | (lerp(52.0, 132.0) << 8) | lerp(61.0, 145.0)
}
''']
    for sp in SPECS + [LOCK]:
        name = ("BORDER_" + sp.id.upper()) if sp.id != "lock" else "PADLOCK"
        out.append(f"\npub static {name}: BorderSpec = BorderSpec {{\n    id: \"{sp.id}\",\n    groups: &[")
        for g in sp.groups:
            out.append(f"        Group {{\n            motion: {rust_motion(g.motion)},\n            ops: &[")
            for o in g.ops:
                out.append("                " + rust_op(o) + ",")
            out.append("            ],\n        },")
        out.append("    ],\n};")
    out.append("\n/// Spek border dari kunci `kind` hasil `parse_reward_id` (mis. `winter`, `dev_voyager`).")
    out.append("pub fn spec_for(kind: &str) -> Option<&'static BorderSpec> {\n    match kind {")
    for sp in SPECS:
        names = [sp.id] + [a for a, b in ALIASES.items() if b == sp.id]
        pat = " | ".join(f'"{n}"' for n in names)
        out.append(f"        {pat} => Some(&BORDER_{sp.id.upper()}),")
    out.append("        _ => None,\n    }\n}\n")
    out.append('''#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pose_diam_sama_dengan_rancangan() {
        let spin = Motion { kind: KIND_SPIN, period: 10.0, phase: 0.25, a: 1.0, b: 0.0, c: 0.0, px: 60.0, py: 60.0 };
        assert_eq!(pose(&spin, 33.0, false).angle, 90.0);
        let drift = Motion { kind: KIND_DRIFT, period: 8.0, phase: 0.0, a: 3.0, b: 6.0, c: 40.0, px: 0.0, py: 0.0 };
        let p = pose(&drift, 5.0, false);
        assert_eq!((p.dx, p.dy, p.angle, p.alpha), (0.0, 0.0, 0.0, 1.0));
        let pulse = Motion { kind: KIND_PULSE, period: 4.0, phase: 0.0, a: 0.4, b: 0.0, c: 0.0, px: 0.0, py: 0.0 };
        let p = pose(&pulse, 1.0, false);
        assert!((p.alpha - 1.0).abs() < 1e-6 && (p.scale - 1.2).abs() < 1e-6);
    }

    #[test]
    fn pose_bergerak_dan_berulang_tiap_periode() {
        let m = Motion { kind: KIND_SWAY, period: 5.0, phase: 0.2, a: 8.0, b: 0.0, c: 0.0, px: 0.0, py: 0.0 };
        let a = pose(&m, 1.3, true).angle;
        let b = pose(&m, 6.3, true).angle;
        assert!((a - b).abs() < 1e-3);
        assert!(pose(&m, 2.0, true).angle != pose(&m, 3.0, true).angle);
        let d = Motion { kind: KIND_DRIFT, period: 6.0, phase: 0.0, a: 3.0, b: 6.0, c: 40.0, px: 0.0, py: 0.0 };
        assert!(pose(&d, 0.0, true).alpha < 0.01);
        assert!(pose(&d, 3.0, true).alpha > 0.99);
    }

    #[test]
    fn tint_terkunci_abu_dan_monoton() {
        assert_eq!(tint_locked(0x000000), 0x2E343D);
        assert_eq!(tint_locked(0xFFFFFF), 0x7A8491);
        assert!(tint_locked(0xF5C451) & 0xFF > tint_locked(0x1B1F4A) & 0xFF);
    }

    #[test]
    fn semua_kind_punya_spek_dan_alias_dev() {
        for k in ["winter", "spring", "summer", "fall", "ramadhan", "lebaran", "dev_voyager", "dev_kaori", "dev", "dev_plate"] {
            let s = spec_for(k).expect(k);
            assert!(!s.groups.is_empty());
        }
        assert!(spec_for("nope").is_none());
    }
}
''')
    return "\n".join(out)


# ── emit Kotlin ──────────────────────────────────────────────────────────────
def kt_color(c):
    return "0xFF" + c.lstrip("#").upper()


def kt_motion(m):
    return (f"BMotion({m['kind']}, {fl(m['period'])}f, {fl(m['phase'])}f, {fl(m['a'])}f, {fl(m['b'])}f, "
            f"{fl(m['c'])}f, {fl(m['px'])}f, {fl(m['py'])}f)")


def kt_op(o):
    if o["t"] == "ring":
        return (f"BRing({fl(o['r'])}f, {fl(o['w'])}f, {kt_color(o['col'])}, {fl(o['a'])}f, {fl(o['start'])}f, "
                f"{fl(o['sweep'])}f, {fl(o['don'])}f, {fl(o['doff'])}f)")
    if o["t"] == "poly":
        pts = ", ".join(f"{fl(x)}f, {fl(y)}f" for x, y in o["pts"])
        return (f"BPoly(floatArrayOf({pts}), {kt_color(o['fill'])}, {fl(o['fa'])}f, {kt_color(o['stroke'])}, "
                f"{fl(o['sw'])}f, {fl(o['sa'])}f, {'true' if o['closed'] else 'false'})")
    if o["t"] == "dot":
        return (f"BDot({fl(o['x'])}f, {fl(o['y'])}f, {fl(o['r'])}f, {kt_color(o['col'])}, {fl(o['a'])}f, "
                f"{kt_color(o['stroke'])}, {fl(o['sw'])}f, {fl(o.get('sa', 1.0))}f)")
    return (f"BLine({fl(o['x1'])}f, {fl(o['y1'])}f, {fl(o['x2'])}f, {fl(o['y2'])}f, {fl(o['w'])}f, "
            f"{kt_color(o['col'])}, {fl(o['a'])}f)")


def emit_kotlin():
    out = ['''package app.kaset.mobile.ui

// DIHASILKAN oleh `scripts/gen_border_spec.py` — jangan diedit tangan.
//
// Ruang 120x120, pusat (60,60), cakram avatar r=40. Angka yang sama persis
// dipakai `border_spec.rs` (Desktop), jadi kedua platform menggambar border yang sama.

const val BORDER_KIND_NONE = 0
const val BORDER_KIND_SPIN = 1
const val BORDER_KIND_PULSE = 2
const val BORDER_KIND_SWAY = 3
const val BORDER_KIND_DRIFT = 4

/** Jam animasi berputar tiap 120 detik; semua periode adalah pembagi 120. */
const val BORDER_CLOCK_WRAP = 120f

class BMotion(
    val kind: Int,
    val period: Float,
    val phase: Float,
    val a: Float,
    val b: Float,
    val c: Float,
    val px: Float,
    val py: Float,
)

sealed interface BOp

class BRing(
    val r: Float, val w: Float, val color: Long, val alpha: Float,
    val start: Float, val sweep: Float, val dashOn: Float, val dashOff: Float,
) : BOp

class BPoly(
    val pts: FloatArray, val fill: Long, val fillA: Float, val stroke: Long,
    val strokeW: Float, val strokeA: Float, val closed: Boolean,
) : BOp

class BDot(
    val x: Float, val y: Float, val r: Float, val color: Long, val alpha: Float,
    val stroke: Long, val strokeW: Float, val strokeA: Float,
) : BOp

class BLine(
    val x1: Float, val y1: Float, val x2: Float, val y2: Float,
    val w: Float, val color: Long, val alpha: Float,
) : BOp

class BGroup(val motion: BMotion, val ops: List<BOp>)

class BorderSpec(val id: String, val groups: List<BGroup>)

/** Pose satu grup pada waktu `t` detik. */
class BPose(val angle: Float, val scale: Float, val dx: Float, val dy: Float, val alpha: Float)

private val BPOSE_ID = BPose(0f, 1f, 0f, 0f, 1f)

/** Hitung pose. `animated == false` memberi pose diam = rancangan aslinya. */
fun borderPose(m: BMotion, t: Float, animated: Boolean): BPose {
    if (m.kind == BORDER_KIND_NONE || m.period <= 0f) return BPOSE_ID
    val cyc = t / m.period + m.phase
    return when (m.kind) {
        BORDER_KIND_SPIN -> {
            val turns = if (animated) m.a * (t / m.period) + m.phase else m.phase
            BPose(360f * turns, 1f, 0f, 0f, 1f)
        }
        BORDER_KIND_PULSE -> {
            val s = if (animated) 0.5f + 0.5f * kotlin.math.sin(2f * Math.PI.toFloat() * cyc) else 1f
            BPose(0f, 1f + m.a * (s - 0.5f), 0f, 0f, 0.35f + 0.65f * s)
        }
        BORDER_KIND_SWAY -> BPose(
            if (animated) m.a * kotlin.math.sin(2f * Math.PI.toFloat() * cyc) else 0f,
            1f, 0f, 0f, 1f,
        )
        else -> {
            val u = if (animated) cyc - kotlin.math.floor(cyc) else 0.5f
            val env = kotlin.math.sqrt(kotlin.math.max(0f, kotlin.math.sin(Math.PI.toFloat() * u)))
            BPose(m.c * (u - 0.5f), 1f, m.a * (u - 0.5f), m.b * (u - 0.5f), env)
        }
    }
}

/** Warna abu-abu untuk border terkunci (luma → ramp #2E343D..#7A8491). */
fun borderTintLocked(argb: Long): Long {
    val r = ((argb shr 16) and 0xFF).toFloat()
    val g = ((argb shr 8) and 0xFF).toFloat()
    val b = (argb and 0xFF).toFloat()
    val luma = (0.2126f * r + 0.7152f * g + 0.0722f * b) / 255f
    fun lerp(lo: Float, hi: Float): Long = Math.round(lo + (hi - lo) * luma).toLong()
    return 0xFF000000L or (lerp(46f, 122f) shl 16) or (lerp(52f, 132f) shl 8) or lerp(61f, 145f)
}

object BorderSpecs {
''']
    names = []
    for sp in SPECS + [LOCK]:
        fn = "build" + "".join(w.capitalize() for w in sp.id.split("_"))
        names.append((sp.id, fn))
    for sp in SPECS + [LOCK]:
        fn = dict(names)[sp.id]
        out.append(f"    private fun {fn}(): BorderSpec = BorderSpec(\n        \"{sp.id}\",\n        listOf(")
        for g in sp.groups:
            out.append(f"            BGroup(\n                {kt_motion(g.motion)},\n                listOf(")
            for o in g.ops:
                out.append("                    " + kt_op(o) + ",")
            out.append("                ),\n            ),")
        out.append("        ),\n    )\n")
    out.append("    private val porsi: Map<String, BorderSpec> by lazy {\n        mapOf(")
    for sp in SPECS:
        out.append(f"            \"{sp.id}\" to {dict(names)[sp.id]}(),")
    for a, b in ALIASES.items():
        out.append(f"            \"{a}\" to {dict(names)[b]}(),")
    out.append("        )\n    }\n")
    out.append(f"    val padlock: BorderSpec by lazy {{ {dict(names)['lock']}() }}\n")
    out.append("    /** Spek border dari kunci `kind` hasil `parseRewardId` (mis. `winter`, `dev_voyager`). */")
    out.append("    fun forKind(kind: String): BorderSpec? = porsi[kind.lowercase()]\n}\n")
    return "\n".join(out)


# ── pratinjau SVG (dari spek yang sama) ──────────────────────────────────────
def preview_svg(spec, t=0.0, animated=True, locked=False, size=480, disc=True, lock_overlay=True, initial="D", bg="#14171C"):
    c = (lambda h: tint(h)) if locked else (lambda h: h)

    def op_svg(o):
        if o["t"] == "ring":
            if o["sweep"] >= 359.9 and not o["don"]:
                return (f'<circle cx="60" cy="60" r="{o["r"]}" fill="none" stroke="{c(o["col"])}" stroke-width="{o["w"]}" '
                        f'stroke-opacity="{o["a"]}"/>')
            circ = 2 * math.pi * o["r"]
            if o["don"]:
                dash = f' stroke-dasharray="{o["don"]} {o["doff"]}"'
                return (f'<circle cx="60" cy="60" r="{o["r"]}" fill="none" stroke="{c(o["col"])}" stroke-width="{o["w"]}" '
                        f'stroke-opacity="{o["a"]}"{dash} transform="rotate({o["start"]} 60 60)"/>')
            p0, p1 = pt(o["r"], o["start"]), pt(o["r"], o["start"] + o["sweep"])
            large = 1 if o["sweep"] > 180 else 0
            return (f'<path d="M{p0[0]:.2f} {p0[1]:.2f}A{o["r"]} {o["r"]} 0 {large} 1 {p1[0]:.2f} {p1[1]:.2f}" fill="none" '
                    f'stroke="{c(o["col"])}" stroke-width="{o["w"]}" stroke-opacity="{o["a"]}"/>')
        if o["t"] == "poly":
            pts = " ".join(f"{x:.2f},{y:.2f}" for x, y in o["pts"])
            fill = f'fill="{c(o["fill"])}" fill-opacity="{o["fa"]}"' if o["fa"] > 0 else 'fill="none"'
            strk = (f' stroke="{c(o["stroke"])}" stroke-width="{o["sw"]}" stroke-opacity="{o["sa"]}" stroke-linejoin="round"'
                    if o["sw"] > 0 else "")
            tag = "polygon" if o["closed"] else "polyline"
            return f'<{tag} points="{pts}" {fill}{strk}/>'
        if o["t"] == "dot":
            fill = f'fill="{c(o["col"])}" fill-opacity="{o["a"]}"' if o["a"] > 0 else 'fill="none"'
            strk = f' stroke="{c(o["stroke"])}" stroke-width="{o["sw"]}" stroke-opacity="{o.get("sa", 1.0)}"' if o["sw"] > 0 else ""
            return f'<circle cx="{o["x"]:.2f}" cy="{o["y"]:.2f}" r="{o["r"]}" {fill}{strk}/>'
        return (f'<line x1="{o["x1"]}" y1="{o["y1"]}" x2="{o["x2"]}" y2="{o["y2"]}" stroke="{c(o["col"])}" '
                f'stroke-width="{o["w"]}" stroke-opacity="{o["a"]}"/>')

    body = []
    for g in spec.groups:
        ang, sc, dx, dy, al = pose(g.motion, t, animated)
        m = g.motion
        tf = (f'translate({dx:.3f} {dy:.3f}) translate({m["px"]} {m["py"]}) rotate({ang:.3f}) scale({sc:.4f}) '
              f'translate({-m["px"]} {-m["py"]})')
        body.append(f'<g transform="{tf}" opacity="{al:.3f}">' + "".join(op_svg(o) for o in g.ops) + "</g>")
    lock = ""
    if locked and lock_overlay:
        lock = "".join(f'<g>{op_svg(o)}</g>' for g in LOCK.groups for o in g.ops)
    base = ""
    if disc:
        base = (f'<rect x="-30" y="-30" width="180" height="180" fill="{bg}"/><circle cx="60" cy="60" r="40" fill="#1A1E25"/>'
                f'<circle cx="60" cy="60" r="40" fill="none" stroke="#2B313A"/>'
                f'<text x="60" y="69.5" text-anchor="middle" font-family="JetBrains Mono, monospace" font-size="26" '
                f'font-weight="700" fill="#E6E9EE">{initial}</text>')
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="-30 -30 180 180">'
            f'{base}{"".join(body)}{lock}</svg>')


def main(argv):
    root = Path(__file__).resolve().parent.parent
    if len(argv) >= 3 and argv[1] == "--preview":
        outd = Path(argv[2])
        outd.mkdir(parents=True, exist_ok=True)
        for sp in SPECS:
            for name, kw in (("pose", dict(animated=False)), ("t0", dict(t=0.0)), ("t1", dict(t=1.7)), ("lock", dict(locked=True, animated=False))):
                (outd / f"{sp.id}_{name}.svg").write_text(preview_svg(sp, **kw))
        print("pratinjau ->", outd)
        return 0
    rs = root / "crates/kaset-desktop/src/border_spec.rs"
    kt = root / "android-native/app/src/main/java/app/kaset/mobile/ui/BorderSpec.kt"
    rs.write_text(emit_rust(), newline="\n")
    kt.write_text(emit_kotlin(), newline="\n")
    try:  # rapikan hasil Rust supaya `cargo fmt --all --check` tetap hijau
        subprocess.run(["rustfmt", "--edition", "2021", str(rs)], check=False)
    except FileNotFoundError:
        print("rustfmt tidak ditemukan: jalankan `cargo fmt --all` setelah ini")
    print("ditulis:", rs, kt)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
