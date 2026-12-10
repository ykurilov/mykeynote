"""SVG path → путь фигуры модели: координаты 0..1 по рамке рисунка и пропорции.

Понимает M L H V C S Q T A Z (большие и малые буквы); дуги переводит в кривые
Безье. Пишет только M L C Q Z в абсолютных координатах с тремя знаками —
так короче, а точности хватает (1/1000 стороны).
"""
import math
import re

TOKEN = re.compile(r"[MmLlHhVvCcSsQqTtAaZz]|[-+]?(?:\d*\.\d+|\d+\.?)(?:[eE][-+]?\d+)?")


def _arc(x1, y1, rx, ry, phi, large, sweep, x2, y2):
    """Дуга SVG → список кривых (c1, c2, end)."""
    if rx == 0 or ry == 0 or (x1 == x2 and y1 == y2):
        return [((x1, y1), (x2, y2), (x2, y2))]
    rx, ry = abs(rx), abs(ry)
    cp, sp = math.cos(math.radians(phi)), math.sin(math.radians(phi))
    dx, dy = (x1 - x2) / 2, (y1 - y2) / 2
    x1p, y1p = cp * dx + sp * dy, -sp * dx + cp * dy
    lam = x1p**2 / rx**2 + y1p**2 / ry**2
    if lam > 1:
        rx, ry = rx * math.sqrt(lam), ry * math.sqrt(lam)
    num = rx**2 * ry**2 - rx**2 * y1p**2 - ry**2 * x1p**2
    co = math.sqrt(max(0, num / (rx**2 * y1p**2 + ry**2 * x1p**2)))
    if large == sweep:
        co = -co
    cxp, cyp = co * rx * y1p / ry, -co * ry * x1p / rx
    cx, cy = cp * cxp - sp * cyp + (x1 + x2) / 2, sp * cxp + cp * cyp + (y1 + y2) / 2
    ang = lambda ux, uy, vx, vy: math.atan2(ux * vy - uy * vx, ux * vx + uy * vy)
    t1 = ang(1, 0, (x1p - cxp) / rx, (y1p - cyp) / ry)
    dt = ang((x1p - cxp) / rx, (y1p - cyp) / ry, (-x1p - cxp) / rx, (-y1p - cyp) / ry)
    if not sweep and dt > 0:
        dt -= 2 * math.pi
    elif sweep and dt < 0:
        dt += 2 * math.pi
    n = max(1, math.ceil(abs(dt) / (math.pi / 2) - 1e-9))
    d = dt / n
    k = 4 / 3 * math.tan(d / 4)
    pt = lambda t: (cx + rx * math.cos(t) * cp - ry * math.sin(t) * sp, cy + rx * math.cos(t) * sp + ry * math.sin(t) * cp)
    der = lambda t: (-rx * math.sin(t) * cp - ry * math.cos(t) * sp, -rx * math.sin(t) * sp + ry * math.cos(t) * cp)
    out = []
    for i in range(n):
        a, b = t1 + i * d, t1 + (i + 1) * d
        p0, p3, d0, d3 = pt(a), pt(b), der(a), der(b)
        out.append(((p0[0] + k * d0[0], p0[1] + k * d0[1]), (p3[0] - k * d3[0], p3[1] - k * d3[1]), p3))
    return out


def parse(d):
    """Путь SVG → список сегментов ('M', p) ('L', p) ('C', c1, c2, p) ('Q', c, p) ('Z',) в абсолютных координатах."""
    toks = TOKEN.findall(d)
    i, cmd = 0, None
    x = y = sx = sy = 0.0
    prev_c = prev_q = None
    segs = []

    def num():
        nonlocal i
        v = float(toks[i])
        i += 1
        return v

    while i < len(toks):
        if toks[i].isalpha():
            cmd = toks[i]
            i += 1
            if cmd in "Zz":
                segs.append(("Z",))
                x, y = sx, sy
                prev_c = prev_q = None
                continue
        rel = cmd.islower()
        c = cmd.upper()
        ox, oy = (x, y) if rel else (0, 0)
        last_c, last_q = prev_c, prev_q
        prev_c = prev_q = None
        if c == "M":
            x, y = num() + ox, num() + oy
            sx, sy = x, y
            segs.append(("M", (x, y)))
            cmd = "l" if rel else "L"
        elif c == "L":
            x, y = num() + ox, num() + oy
            segs.append(("L", (x, y)))
        elif c == "H":
            x = num() + (x if rel else 0)
            segs.append(("L", (x, y)))
        elif c == "V":
            y = num() + (y if rel else 0)
            segs.append(("L", (x, y)))
        elif c in "CS":
            if c == "C":
                c1 = (num() + ox, num() + oy)
            else:
                c1 = (2 * x - last_c[0], 2 * y - last_c[1]) if last_c else (x, y)
            c2 = (num() + ox, num() + oy)
            x, y = num() + ox, num() + oy
            segs.append(("C", c1, c2, (x, y)))
            prev_c = c2
        elif c in "QT":
            if c == "Q":
                q = (num() + ox, num() + oy)
            else:
                q = (2 * x - last_q[0], 2 * y - last_q[1]) if last_q else (x, y)
            x, y = num() + ox, num() + oy
            segs.append(("Q", q, (x, y)))
            prev_q = q
        elif c == "A":
            rx, ry, phi, large, sweep = num(), num(), num(), num(), num()
            ex, ey = num() + ox, num() + oy
            for c1, c2, p in _arc(x, y, rx, ry, phi, bool(large), bool(sweep), ex, ey):
                segs.append(("C", c1, c2, p))
            x, y = ex, ey
        else:
            raise ValueError(f"команда {cmd}")
    return segs


def _bbox(segs):
    pts, cur = [], (0, 0)
    for s in segs:
        if s[0] in "ML":
            pts.append(s[1])
        elif s[0] == "C":
            p0 = cur
            for k in range(1, 17):
                t = k / 16
                u = 1 - t
                pts.append(tuple(u**3 * a + 3 * u * u * t * b + 3 * u * t * t * c + t**3 * d for a, b, c, d in zip(p0, s[1], s[2], s[3])))
        elif s[0] == "Q":
            p0 = cur
            for k in range(1, 17):
                t = k / 16
                u = 1 - t
                pts.append(tuple(u * u * a + 2 * u * t * b + t * t * c for a, b, c in zip(p0, s[1], s[2])))
        if s[0] != "Z":
            cur = s[-1]
    xs, ys = [p[0] for p in pts], [p[1] for p in pts]
    return min(xs), min(ys), max(xs), max(ys)


def normalize(d):
    """Путь SVG → (путь в долях рамки рисунка, (ширина, высота) рамки)."""
    segs = parse(d)
    x0, y0, x1, y1 = _bbox(segs)
    w, h = x1 - x0, y1 - y0
    def f(v):
        t = f"{v:.3f}".rstrip("0").rstrip(".")
        t = "0" if t in ("-0", "") else t
        return t.replace("0.", ".", 1) if t.startswith(("0.", "-0.")) else t
    p = lambda q: f"{f((q[0] - x0) / w)} {f((q[1] - y0) / h)}"
    # Каждый контур замкнут явно: заливка и так замыкает его, а без «Z» модель считает путь линией.
    closed, open_ = [], False
    for s in segs:
        if s[0] == "M" and open_:
            closed.append(("Z",))
        open_ = s[0] != "Z"
        closed.append(s)
    if open_:
        closed.append(("Z",))
    out = []
    for s in closed:
        out.append("Z" if s[0] == "Z" else s[0] + " ".join(p(q) for q in s[1:]))
    # Пробел перед минусом не нужен: «.5 -.2» → «.5-.2».
    return "".join(out).replace(" -", "-"), (w, h)
