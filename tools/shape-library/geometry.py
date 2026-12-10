"""Контуры раздела «Геометрия» окна фигур: свои рисунки, без файлов Keynote.

Многогранники — проекция видимых граней; грани разделены зазором, как у
объёмных фигур Keynote. Вывод — JSON {имя: d} в долях рамки (0..1).

    python3 tools/shape-library/geometry.py > /tmp/geometry.json
"""
import itertools
import json
import math
import sys

GAP = 0.018  # зазор между гранями в долях большей стороны фигуры
PHI = (1 + 5 ** 0.5) / 2


def sub(a, b): return tuple(x - y for x, y in zip(a, b))
def dot(a, b): return sum(x * y for x, y in zip(a, b))
def cross(a, b): return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])
def norm(a):
    n = math.sqrt(dot(a, a))
    return tuple(x / n for x in a)


def hull_faces(pts):
    """Грани выпуклого многогранника: списки индексов вершин и внешние нормали."""
    faces, seen = [], set()
    for i, j, k in itertools.combinations(range(len(pts)), 3):
        n = cross(sub(pts[j], pts[i]), sub(pts[k], pts[i]))
        if dot(n, n) < 1e-12:
            continue
        n = norm(n)
        side = [dot(n, sub(p, pts[i])) for p in pts]
        if all(s <= 1e-9 for s in side):
            pass
        elif all(s >= -1e-9 for s in side):
            n = tuple(-x for x in n)
        else:
            continue
        on = frozenset(m for m, p in enumerate(pts) if abs(dot(n, sub(p, pts[i]))) < 1e-9)
        if on in seen:
            continue
        seen.add(on)
        c = tuple(sum(pts[m][a] for m in on) / len(on) for a in range(3))
        u = norm(sub(pts[next(iter(on))], c))
        v = cross(n, u)
        order = sorted(on, key=lambda m: math.atan2(dot(sub(pts[m], c), v), dot(sub(pts[m], c), u)))
        faces.append((order, n))
    return faces


def rotate(p, yaw, pitch):
    x, y, z = p
    cy, sy = math.cos(yaw), math.sin(yaw)
    x, z = x * cy + z * sy, -x * sy + z * cy
    cp, sp = math.cos(pitch), math.sin(pitch)
    y, z = y * cp - z * sp, y * sp + z * cp
    return (x, y, z)


def inset(poly, d):
    """Сдвиг сторон выпуклого многоугольника внутрь на d (обход против часовой в экранных координатах)."""
    n = len(poly)
    area = sum(poly[i][0] * poly[(i + 1) % n][1] - poly[(i + 1) % n][0] * poly[i][1] for i in range(n))
    s = 1 if area > 0 else -1
    lines = []
    for i in range(n):
        (x1, y1), (x2, y2) = poly[i], poly[(i + 1) % n]
        dx, dy = x2 - x1, y2 - y1
        L = math.hypot(dx, dy)
        nx, ny = -dy / L * s, dx / L * s
        lines.append(((x1 + nx * d, y1 + ny * d), (dx, dy)))
    out = []
    for i in range(n):
        (p, r), (q, t) = lines[i - 1], lines[i]
        den = r[0] * t[1] - r[1] * t[0]
        if abs(den) < 1e-12:
            out.append(q)
            continue
        u = ((q[0] - p[0]) * t[1] - (q[1] - p[1]) * t[0]) / den
        out.append((p[0] + r[0] * u, p[1] + r[1] * u))
    return out


def solid(pts, yaw, pitch):
    """Видимые грани многогранника, вписанные в рамку 0..1 с сохранением пропорций."""
    rp = [rotate(p, yaw, pitch) for p in pts]
    faces = [[(rp[m][0], -rp[m][1]) for m in f] for f, n in hull_faces(rp) if n[2] < -1e-6]
    xs = [x for f in faces for x, _ in f]
    ys = [y for f in faces for _, y in f]
    x0, y0 = min(xs), min(ys)
    k = 1 / max(max(xs) - x0, max(ys) - y0)
    w, h = (max(xs) - x0) * k, (max(ys) - y0) * k
    faces = [[((x - x0) * k / w, (y - y0) * k / h) for x, y in f] for f in faces]
    # Зазор в долях каждой стороны рамки, чтобы после растяжения он был ровным.
    out = []
    for f in faces:
        sq = [(x * w, y * h) for x, y in f]
        out.append([(x / w, y / h) for x, y in inset(sq, GAP / 2)])
    return out, (w, h)


def poly_d(polys):
    return " ".join("M" + " L".join(f"{x:.4f} {y:.4f}" for x, y in p) + " Z" for p in polys)


def ell(cx, cy, rx, ry, start, end, steps=24):
    return [(cx + rx * math.cos(start + (end - start) * i / steps), cy + ry * math.sin(start + (end - start) * i / steps)) for i in range(steps + 1)]


def cylinder():
    ry = 0.13
    top = ell(0.5, ry, 0.5, ry, 0, 2 * math.pi, 48)[:-1]
    # Тело: сверху нижняя дуга крышки, опущенная на зазор, снизу — дно.
    body = ell(0.5, ry + GAP, 0.5, ry, math.pi, 0, 24)[::-1] + ell(0.5, 1 - ry, 0.5, ry, 0, math.pi, 24)
    body = body[:25][::-1] + body[25:]
    return poly_d([top, body]), (1, 1.25)


def cone(base_visible):
    ry = 0.12
    if base_visible:
        # Вершиной вниз, сверху видно основание.
        top = ell(0.5, ry, 0.5, ry, 0, 2 * math.pi, 48)[:-1]
        body = ell(0.5, ry + GAP, 0.5, ry, 0, math.pi, 24) + [(0.5, 1.0)]
        return poly_d([top, body]), (1, 1.2)
    body = [(0.5, 0.0)] + ell(0.5, 1 - ry, 0.5, ry, 0, math.pi, 24)[::-1]
    return poly_d([body]), (1, 1.2)


def flat():
    """Плоские фигуры раздела: d и пропорции рамки."""
    return {
        "Трапеция": (poly_d([[(0.2, 0), (0.8, 0), (1, 1), (0, 1)]]), (1, 0.7)),
        "Параллелограмм": (poly_d([[(0.25, 0), (1, 0), (0.75, 1), (0, 1)]]), (1, 0.6)),
        "Ромб": (poly_d([[(0.5, 0), (1, 0.5), (0.5, 1), (0, 0.5)]]), (0.7, 1)),
        "Логический завершитель": (
            "M0.25 0 L0.75 0 C0.888 0 1 0.224 1 0.5 C1 0.776 0.888 1 0.75 1 L0.25 1 C0.112 1 0 0.776 0 0.5 C0 0.224 0.112 0 0.25 0 Z",
            (1, 0.5),
        ),
    }


def shapes():
    """Рисунки раздела по названиям: {название: {geometry, aspect}}."""
    yaw, pitch = math.radians(-35), math.radians(-22)
    cube = [(x, y, z) for x in (-1, 1) for y in (-1, 1) for z in (-1, 1)]
    cuboid = [(x * 1.6, y, z * 0.8) for x, y, z in cube]
    prism = [(x, y, z) for z in (-1.2, 1.2) for x, y in ((-1, -0.8), (1, -0.8), (0, 0.93))]
    pyramid = [(-1, -1, -1), (1, -1, -1), (1, -1, 1), (-1, -1, 1), (0, 1.1, 0)]
    tetra = [(1, 1, 1), (1, -1, -1), (-1, 1, -1), (-1, -1, 1)]
    octa = [(1, 0, 0), (-1, 0, 0), (0, 1.3, 0), (0, -1.3, 0), (0, 0, 1), (0, 0, -1)]
    deca = [(math.cos(2 * math.pi * i / 5), 0, math.sin(2 * math.pi * i / 5)) for i in range(5)] + [(0, 1.1, 0), (0, -1.1, 0)]
    ico = [p for a in (-1, 1) for b in (-PHI, PHI) for p in ((0, a, b), (a, b, 0), (b, 0, a))]
    dodeca = cube + [p for a in (-1 / PHI, 1 / PHI) for b in (-PHI, PHI) for p in ((0, a, b), (a, b, 0), (b, 0, a))]
    art = {name: v for name, v in flat().items()}
    for name, pts, yw, pt in [
        ("Куб", cube, yaw, pitch),
        ("Прямоугольный параллелепипед", cuboid, yaw, pitch),
        ("Призма", prism, math.radians(-25), math.radians(-18)),
        ("Пирамида", pyramid, math.radians(-30), math.radians(-14)),
        ("Тетраэдр", tetra, math.radians(-15), math.radians(20)),
        ("Октаэдр", octa, math.radians(-25), math.radians(-12)),
        ("Декаэдр", deca, math.radians(-10), math.radians(-14)),
        ("Додекаэдр", dodeca, math.radians(-20), math.radians(-16)),
        ("Икосаэдр", ico, math.radians(-12), math.radians(-14)),
    ]:
        faces, size = solid(pts, yw, pt)
        art[name] = (poly_d(faces), size)
    art.update({"Цилиндр": cylinder(), "Конус\u00a01": cone(False), "Конус\u00a02": cone(True)})
    return {n: {"geometry": {"type": "path", "d": d}, "aspect": [round(w, 4), round(h, 4)]} for n, (d, (w, h)) in art.items()}


if __name__ == "__main__":
    json.dump(shapes(), sys.stdout, ensure_ascii=False, indent=1)
