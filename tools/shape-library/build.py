"""Собирает каталог окна «Фигура»: app/src/editor/data/shapeLibrary.json.

Из Keynote берутся только состав, порядок разделов, названия и слова поиска
(значения, сами файлы Keynote в репозиторий не попадают). Рисунки — свои:
«Основные» — фигуры модели, «Геометрия» — geometry.py, остальные разделы —
значки Phosphor Fill (MIT, docs/THIRD_PARTY_LICENSES.md) по таблице phosphor_map.json:
строка — та же вещь, список — ближайший значок. Контуры одной таблицей
"paths" (значок → [путь, ширина, высота]), фигуры ссылаются на неё "icon".

    python3 tools/shape-library/build.py <папка пакета @phosphor-icons/core> [/Applications/Keynote.app]
"""
import json
import os
import plistlib
import subprocess
import sys

sys.path.insert(0, os.path.dirname(__file__))
import geometry  # noqa: E402
import svgpath  # noqa: E402
import re  # noqa: E402

ROOT = os.path.join(os.path.dirname(__file__), "..", "..")
OUT = os.path.join(ROOT, "app", "src", "editor", "data", "shapeLibrary.json")

# «Основные» — как в окне Keynote: подпись, вид фигуры редактора (ShapeKind) и геометрия модели.
LINE = {"type": "line", "arrowStart": False, "arrowEnd": False}
BASIC = [
    ("Линия", "line", LINE),
    ("Линейная стрелка", "arrowLine", {**LINE, "arrowEnd": True}),
    ("Соединительная линия", "curve", {**LINE, "bend": 60}),
    ("Квадрат", "rectangle", {"type": "rectangle"}),
    ("Закругленный прямоугольник", "roundedRectangle", {"type": "roundedRectangle", "cornerRadius": 32}),
    ("Кружок", "ellipse", {"type": "ellipse"}),
    ("Равносторонний треугольник", "triangle", {"type": "triangle"}),
    ("Прямоугольный треугольник", "rightTriangle", {"type": "rightTriangle"}),
    ("Стрелка", "arrow", {"type": "arrow"}),
    ("Двойная стрелка", "doubleArrow", {"type": "doubleArrow"}),
    ("Ромб", "diamond", {"type": "diamond"}),
    ("Облачко с цитатой", "quoteBubble", {"type": "quoteBubble"}),
    ("Прямоугольный комментарий", "callout", {"type": "callout"}),
    ("Пятиугольник", "pentagon", {"type": "polygon", "sides": 5}),
    ("Звезда", "star", {"type": "star", "points": 5, "innerRatio": 0.38}),
]

# Разделы Keynote, у которых уже есть свои рисунки.
DRAWN = {"Geometry_59": geometry.shapes}


def strings(app, name):
    path = os.path.join(app, "Contents", "Resources", "ru.lproj", name)
    return plistlib.loads(subprocess.check_output(["plutil", "-convert", "xml1", "-o", "-", path]))


def main():
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    phosphor = sys.argv[1]
    app = sys.argv[2] if len(sys.argv) > 2 else "/Applications/Keynote.app"
    icon_map = json.load(open(os.path.join(os.path.dirname(__file__), "phosphor_map.json")))
    paths = {}

    def icon(en):
        entry = icon_map[en]
        name = entry if isinstance(entry, str) else entry[0]
        if name not in paths:
            svg = open(os.path.join(phosphor, "assets", "fill", f"{name}-fill.svg")).read()
            d, (w, h) = svgpath.normalize(" ".join(re.findall(r' d="([^"]+)"', svg)))
            paths[name] = [d, round(w / max(w, h), 3), round(h / max(w, h), 3)]
        return name
    lib = json.load(open(os.path.join(app, "Contents", "Resources", "shape_library.json")))
    cat_names = strings(app, "TSDShapeLibrarianCategoryNames.strings")
    shape_names = strings(app, "TSDShapeLibrarianShapeNames.strings")
    keywords = strings(app, "TSDShapeLibrarianKeywords.strings")
    order = strings(app, "TSDShapeLibraryCategorySort.plist")["TSDShapeLibraryCategorySort"]
    by_key = {c["localizationKey"]: c for c in lib["categories"]}
    delim = lib["keywordDelimiter"]

    categories = [{"id": "basic", "name": "Основные"}]
    shapes = [{"name": n, "category": "basic", "kind": k, "geometry": g} for n, k, g in BASIC]
    for key in order:
        cid = key.rsplit("_", 1)[0].lower()
        categories.append({"id": cid, "name": cat_names[key]})
        drawn = DRAWN.get(key)
        art = drawn() if drawn else None
        for sid in by_key[key]["shapeIDs"]:
            loc = lib["shapesByID"][str(sid)]["localizationKey"]
            name = shape_names[loc]
            words = [w for w in keywords.get(loc, "").split(delim) if w and w != cat_names[key]]
            if art is None:
                shapes.append({"name": name, "category": cid, "keywords": words, "icon": icon(loc.rsplit("_", 1)[0])})
                continue
            if name not in art:
                raise SystemExit(f"нет рисунка для «{name}» ({key})")
            shapes.append({"name": name, "category": cid, "keywords": words, **art[name]})
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    with open(OUT, "w") as f:
        f.write('{"categories":' + json.dumps(categories, ensure_ascii=False) + ',\n"shapes":[\n')
        f.write(",\n".join(json.dumps(s, ensure_ascii=False, separators=(",", ":")) for s in shapes))
        f.write('],\n"paths":{\n')
        f.write(",\n".join(f"{json.dumps(k)}:{json.dumps(v, separators=(',', ':'))}" for k, v in sorted(paths.items())))
        f.write("}}")
        f.write("\n")
    print(f"{len(categories)} разделов, {len(shapes)} фигур, {len(paths)} контуров → {os.path.relpath(OUT, ROOT)}")


if __name__ == "__main__":
    main()
