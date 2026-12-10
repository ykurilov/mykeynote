// Контур фигуры как SVG-путь в координатах рамки (0..w, 0..h) — повторяет
// crates/render/src/geometry.rs. Нужен, пока идёт ввод текста в фигуре:
// ядро её прячет, а окно рисует саму фигуру под полем ввода.
import type { ShapeGeometry } from "../../bindings/ShapeGeometry";

const K = 0.5522848;
const n = (v: number) => String(Math.round(v * 100) / 100);
const pts = (list: [number, number][]) =>
  `M${list.map(([x, y]) => `${n(x)} ${n(y)}`).join("L")}Z`;

function starLike(w: number, h: number, radii: number[]): string {
  return pts(
    radii.map((r, i) => {
      const a = -Math.PI / 2 + (2 * Math.PI * i) / radii.length;
      return [
        w / 2 + Math.cos(a) * (w / 2) * r,
        h / 2 + Math.sin(a) * (h / 2) * r,
      ];
    }),
  );
}

function roundedRect(w: number, h: number, radius: number): string {
  const r = Math.max(0, Math.min(radius, Math.min(w, h) / 2));
  if (r === 0)
    return pts([
      [0, 0],
      [w, 0],
      [w, h],
      [0, h],
    ]);
  const k = r * K;
  return [
    `M${n(r)} 0L${n(w - r)} 0`,
    `C${n(w - r + k)} 0 ${n(w)} ${n(r - k)} ${n(w)} ${n(r)}`,
    `L${n(w)} ${n(h - r)}`,
    `C${n(w)} ${n(h - r + k)} ${n(w - r + k)} ${n(h)} ${n(w - r)} ${n(h)}`,
    `L${n(r)} ${n(h)}`,
    `C${n(r - k)} ${n(h)} 0 ${n(h - r + k)} 0 ${n(h - r)}`,
    `L0 ${n(r)}`,
    `C0 ${n(r - k)} ${n(r - k)} 0 ${n(r)} 0Z`,
  ].join("");
}

function ellipse(w: number, h: number): string {
  const [cx, cy, rx, ry] = [w / 2, h / 2, w / 2, h / 2];
  const [kx, ky] = [rx * K, ry * K];
  return [
    `M${n(cx + rx)} ${n(cy)}`,
    `C${n(cx + rx)} ${n(cy + ky)} ${n(cx + kx)} ${n(cy + ry)} ${n(cx)} ${n(cy + ry)}`,
    `C${n(cx - kx)} ${n(cy + ry)} ${n(cx - rx)} ${n(cy + ky)} ${n(cx - rx)} ${n(cy)}`,
    `C${n(cx - rx)} ${n(cy - ky)} ${n(cx - kx)} ${n(cy - ry)} ${n(cx)} ${n(cy - ry)}`,
    `C${n(cx + kx)} ${n(cy - ry)} ${n(cx + rx)} ${n(cy - ky)} ${n(cx + rx)} ${n(cy)}Z`,
  ].join("");
}

/** Путь в долях рамки (0..1) → координаты рамки: числа по очереди x, y. */
function customPath(d: string, w: number, h: number): string {
  let i = 0;
  return d.replace(/-?\d*\.?\d+(?:e-?\d+)?/gi, (m) =>
    n(Number(m) * (i++ % 2 === 0 ? w : h)),
  );
}

export function shapeSvgPath(g: ShapeGeometry, w: number, h: number): string {
  switch (g.type) {
    case "rectangle":
      return pts([
        [0, 0],
        [w, 0],
        [w, h],
        [0, h],
      ]);
    case "roundedRectangle":
      return roundedRect(w, h, g.cornerRadius);
    case "ellipse":
      return ellipse(w, h);
    case "triangle":
      return pts([
        [w / 2, 0],
        [w, h],
        [0, h],
      ]);
    case "diamond":
      return pts([
        [w / 2, 0],
        [w, h / 2],
        [w / 2, h],
        [0, h / 2],
      ]);
    case "polygon":
      return starLike(
        w,
        h,
        Array.from({ length: Math.max(3, g.sides) }, () => 1),
      );
    case "star": {
      const inner = Math.max(0.05, Math.min(1, g.innerRatio));
      return starLike(
        w,
        h,
        Array.from({ length: Math.max(3, g.points) * 2 }, (_, i) =>
          i % 2 === 0 ? 1 : inner,
        ),
      );
    }
    case "arrow": {
      const head = Math.min(h * 0.8, w * 0.5);
      const t = h * 0.25;
      return pts([
        [0, t],
        [w - head, t],
        [w - head, 0],
        [w, h / 2],
        [w - head, h],
        [w - head, h - t],
        [0, h - t],
      ]);
    }
    case "line":
      return `M0 ${n(h / 2)}L${n(w)} ${n(h / 2)}`;
    case "path":
      return customPath(g.d, w, h);
    case "rightTriangle":
    case "doubleArrow":
    case "quoteBubble":
    case "callout":
      return customPath(presetOutline(g.type, w, h), w, h);
  }
}

const r4 = (v: number) => Math.round(v * 10_000) / 10_000;

/** Контур заготовок «Основных» в долях рамки — как ShapeGeometry::preset_outline в модели. */
export function presetOutline(type: "rightTriangle" | "doubleArrow" | "quoteBubble" | "callout", w: number, h: number): string {
  switch (type) {
    case "rightTriangle":
      return "M0 0L0 1L1 1Z";
    case "doubleArrow": {
      const head = w > 0 ? Math.max(0, Math.min(0.5, Math.min(h * 0.8, w * 0.4) / w)) : 0.25;
      const [a, b] = [r4(head), r4(1 - head)];
      return `M0 0.5L${a} 0L${a} 0.34L${b} 0.34L${b} 0L1 0.5L${b} 1L${b} 0.66L${a} 0.66L${a} 1Z`;
    }
    case "quoteBubble":
      return "M0.316 0.9649C0.5547 1.0594 0.8262 0.9577 0.9441 0.7297C1.0621 0.5016 0.9881 0.2213 0.773 0.0811C0.5579 -0.0591 0.2716 -0.0136 0.1105 0.1864C-0.0505 0.3864 -0.0339 0.6758 0.149 0.8561L0.005 1.2Z";
    case "callout":
      return "M0 0L1 0L1 1L0 1L0 0.6L-0.2 0.5L0 0.4Z";
  }
}
