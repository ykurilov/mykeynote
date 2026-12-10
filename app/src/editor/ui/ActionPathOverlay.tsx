// Путь перемещения на холсте, как в Keynote: серый призрак в конце, красная
// линия от центра к центру, белые точки. Призрак и точки тянутся мышью;
// двойной щелчок по линии добавляет точку и делает путь кривым.
import { useState } from "react";
import type { Build } from "../../bindings/Build";
import type { PathPoint } from "../../bindings/PathPoint";
import type { Slide } from "../../core/types";
import { pathSamples } from "../../show/actionMotion";
import { useActionEditing } from "../actionEditing";
import { execute } from "../actions";
import { useEditor } from "../editorState";
import { ghostOffset } from "../logic/buildActions";
import { center, frameCorners, moveFrame } from "../logic/geometry";

type MoveEffect = Extract<Build["effect"], { type: "move" }>;

/** Ближайший к точке `p` отрезок ломаной `pts`: номер его конца. */
function nearestSegment(pts: PathPoint[], p: PathPoint): number {
  let best = 1;
  let bestD = Infinity;
  for (let i = 1; i < pts.length; i++) {
    const a = pts[i - 1];
    const b = pts[i];
    const len2 = (b.x - a.x) ** 2 + (b.y - a.y) ** 2 || 1;
    const t = Math.max(0, Math.min(1, ((p.x - a.x) * (b.x - a.x) + (p.y - a.y) * (b.y - a.y)) / len2));
    const d = Math.hypot(a.x + (b.x - a.x) * t - p.x, a.y + (b.y - a.y) * t - p.y);
    if (d < bestD) {
      bestD = d;
      best = i;
    }
  }
  return best;
}

export function ActionPathOverlay({ slide, scale, toSlide }: { slide: Slide; scale: number; toSlide: (e: { clientX: number; clientY: number }) => PathPoint }) {
  const buildId = useActionEditing((s) => s.buildId);
  const selected = useEditor((s) => s.selectedObjects);
  const editing = useEditor((s) => s.editing);
  const [drag, setDrag] = useState<{ index: number; from: PathPoint; start: PathPoint; points: PathPoint[] } | null>(null);
  const build = slide.builds.find((b) => b.id === buildId);
  const object = build ? slide.objects.find((o) => o.id === build.object) : undefined;
  if (!build || !object || build.effect.type !== "move" || editing || selected.length !== 1 || selected[0] !== object.id) return null;
  const effect: MoveEffect = build.effect;
  const points = drag?.points ?? effect.points;
  const off = ghostOffset(slide.builds, build.id);
  const c0 = center(object.frame);
  const origin = { x: c0.x + off.x, y: c0.y + off.y };
  const at = (p: PathPoint) => ({ x: (origin.x + p.x) * scale, y: (origin.y + p.y) * scale });
  const end = points[points.length - 1];
  const ghost = moveFrame(object.frame, off.x + end.x, off.y + end.y);
  const line = pathSamples(points, effect.curved).map(at);

  const commit = (next: PathPoint[], curved = effect.curved) =>
    void execute({
      type: "setBuilds",
      slide: slide.id,
      builds: slide.builds.map((b) => (b.id === build.id ? { ...b, effect: { ...effect, points: next, curved } } : b)),
    });
  const begin = (e: React.PointerEvent, index: number) => {
    e.stopPropagation();
    (e.currentTarget as Element).setPointerCapture(e.pointerId);
    setDrag({ index, from: toSlide(e), start: points[index], points });
  };
  const move = (e: React.PointerEvent) => {
    if (!drag) return;
    const p = toSlide(e);
    const next = drag.points.slice();
    next[drag.index] = { x: Math.round(drag.start.x + p.x - drag.from.x), y: Math.round(drag.start.y + p.y - drag.from.y) };
    setDrag({ ...drag, points: next });
  };
  const end_ = () => {
    if (!drag) return;
    const moved = drag.points[drag.index];
    if (moved.x !== drag.start.x || moved.y !== drag.start.y) commit(drag.points);
    setDrag(null);
  };
  const addPoint = (e: React.MouseEvent) => {
    e.stopPropagation();
    const p = toSlide(e);
    const local = { x: Math.round(p.x - origin.x), y: Math.round(p.y - origin.y) };
    const all = [{ x: 0, y: 0 }, ...points];
    const i = nearestSegment(all, local);
    const next = points.slice();
    next.splice(i - 1, 0, local);
    commit(next, true);
  };
  const handlers = { onPointerMove: move, onPointerUp: end_, onPointerCancel: end_ };
  const marker = (p: PathPoint, key: string, index?: number) => {
    const s = at(p);
    return (
      <rect
        key={key}
        className={`action-path__point ${index !== undefined ? "action-path__point--drag" : ""}`}
        x={s.x - 4}
        y={s.y - 4}
        width={8}
        height={8}
        onPointerDown={index !== undefined ? (e) => begin(e, index) : undefined}
        {...(index !== undefined ? handlers : {})}
      />
    );
  };
  return (
    <g className="action-path">
      <polygon
        className="action-path__ghost"
        points={frameCorners(ghost)
          .map((p) => `${p.x * scale},${p.y * scale}`)
          .join(" ")}
        onPointerDown={(e) => begin(e, points.length - 1)}
        {...handlers}
      />
      <polyline className="action-path__hit" points={line.map((p) => `${p.x},${p.y}`).join(" ")} onDoubleClick={addPoint} onPointerDown={(e) => e.stopPropagation()} />
      <polyline className="action-path__line" points={line.map((p) => `${p.x},${p.y}`).join(" ")} />
      {marker({ x: 0, y: 0 }, "start")}
      {points.map((p, i) => marker(p, `p${i}`, i))}
    </g>
  );
}
