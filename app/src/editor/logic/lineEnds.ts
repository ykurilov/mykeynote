// Концы линии, как список «Концы» Keynote. Запись — та же, что `ShapeGeometry::set_line_ends`
// в ядре: стрелка и «нет» — старыми флажками, остальные виды — полем вида рядом с флажком.
import type { LineEnd } from "../../bindings/LineEnd";
import type { ShapeGeometry } from "../../bindings/ShapeGeometry";

export const LINE_ENDS: LineEnd[] = ["none", "arrow", "circle", "diamond", "openArrow", "barbedArrow", "square", "openSquare", "openCircle", "invertedArrow", "bar"];

type Line = Extract<ShapeGeometry, { type: "line" }>;
type Path = Extract<ShapeGeometry, { type: "path" }>;
/** Линия или открытый контур пера — то, у чего есть «Концы». */
export type WithEnds = Line | Path;

export const isOpenPath = (g: ShapeGeometry): g is Path => g.type === "path" && !/z/i.test(g.d);

export function lineEnds(g: ShapeGeometry): [LineEnd, LineEnd] | null {
  if (isOpenPath(g)) return [g.startHead ?? "none", g.endHead ?? "none"];
  if (g.type !== "line") return null;
  return [g.startHead ?? (g.arrowStart ? "arrow" : "none"), g.endHead ?? (g.arrowEnd ? "arrow" : "none")];
}

export function withLineEnds<G extends WithEnds>(g: G, start: LineEnd, end: LineEnd): G {
  if (g.type === "path") {
    // У контура флажков нет: «нет» просто не пишется.
    const { startHead: _s, endHead: _e, ...rest } = g;
    return { ...rest, ...(start !== "none" ? { startHead: start } : {}), ...(end !== "none" ? { endHead: end } : {}) } as G;
  }
  const { startHead: _s, endHead: _e, ...rest } = g;
  const exact = (e: LineEnd) => e !== "none" && e !== "arrow";
  return {
    ...rest,
    arrowStart: start !== "none",
    arrowEnd: end !== "none",
    ...(exact(start) ? { startHead: start } : {}),
    ...(exact(end) ? { endHead: end } : {}),
  } as G;
}
