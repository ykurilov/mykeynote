// Действия объекта (вкладка «Действие»): список эффектов, значения по умолчанию
// как в Keynote, добавление в цепочку, призрак конца пути, части поворота.
import type { Build } from "../../bindings/Build";
import type { BuildEffect } from "../../bindings/BuildEffect";
import type { Emphasis } from "../../bindings/Emphasis";
import { newBuildId } from "./objects";

export type ActionChoice = "move" | "rotate" | "resize" | "opacity" | Emphasis;

export const ACTION_GROUPS: { title: string; items: { value: ActionChoice; label: string }[] }[] = [
  {
    title: "Основные",
    items: [
      { value: "resize", label: "Масштаб" },
      { value: "opacity", label: "Непрозрачность" },
      { value: "move", label: "Переместить" },
      { value: "rotate", label: "Повернуть" },
    ],
  },
  {
    title: "Выразительность",
    items: [
      { value: "flip", label: "Зеркально" },
      { value: "pulse", label: "Импульсный" },
      { value: "blink", label: "Мигание" },
      { value: "bounce", label: "Отскок" },
      { value: "pop", label: "Расширение" },
      { value: "jiggle", label: "Сдвиг" },
    ],
  },
];

const ACTIONS = ACTION_GROUPS.flatMap((g) => g.items);

/** Сдвиг призрака по умолчанию: Keynote ставит конец пути на 150 pt правее. */
export const DEFAULT_MOVE_PT = 150;

export function makeActionEffect(choice: ActionChoice): BuildEffect {
  switch (choice) {
    case "move":
      return { type: "move", points: [{ x: DEFAULT_MOVE_PT, y: 0 }], curved: false, alignToPath: false, acceleration: "easeInOut" };
    case "rotate":
      return { type: "rotate", degrees: -45, acceleration: "easeInOut" };
    case "resize":
      return { type: "resize", percent: 150, acceleration: "easeInOut" };
    case "opacity":
      return { type: "opacity", opacity: 0.5, acceleration: "easeInOut" };
    default:
      return { type: "emphasis", kind: choice };
  }
}

export function actionChoiceOf(effect: BuildEffect): ActionChoice | null {
  switch (effect.type) {
    case "move":
    case "rotate":
    case "resize":
    case "opacity":
      return effect.type;
    case "emphasis":
      return effect.kind;
    default:
      return null;
  }
}

export function actionLabel(effect: BuildEffect): string | null {
  const choice = actionChoiceOf(effect);
  return choice ? (ACTIONS.find((a) => a.value === choice)?.label ?? choice) : null;
}

/** Добавить действие объекту: сразу за `afterId` (или в конец), по нажатию. */
export function addAction(builds: Build[], object: string, afterId: string | null, effect: BuildEffect): { builds: Build[]; added: Build } {
  const added: Build = { id: newBuildId(), object, phase: "action", effect, trigger: { type: "onClick" }, durationMs: 1000, delivery: "allAtOnce" };
  const at = afterId ? builds.findIndex((b) => b.id === afterId) : -1;
  const next = builds.slice();
  next.splice(at >= 0 ? at + 1 : next.length, 0, added);
  return { builds: next, added };
}

/** Где начинается путь действия `buildId`: сумма концов прежних перемещений того же объекта. */
export function ghostOffset(builds: Build[], buildId: string): { x: number; y: number } {
  const self = builds.find((b) => b.id === buildId);
  const off = { x: 0, y: 0 };
  if (!self) return off;
  for (const b of builds) {
    if (b.id === buildId) break;
    if (b.object !== self.object || b.phase !== "action" || b.effect.type !== "move") continue;
    const end = b.effect.points[b.effect.points.length - 1];
    off.x += end?.x ?? 0;
    off.y += end?.y ?? 0;
  }
  return off;
}

export interface RotationParts {
  clockwise: boolean;
  /** Угол сверх полных оборотов, 0–359°. */
  angle: number;
  turns: number;
}

export function rotationParts(degrees: number): RotationParts {
  const abs = Math.abs(degrees);
  const turns = Math.floor(abs / 360 + 1e-9);
  return { clockwise: degrees >= 0, angle: Math.round((abs - turns * 360) * 1000) / 1000, turns };
}

export function rotationDegrees(p: RotationParts): number {
  const abs = p.turns * 360 + p.angle;
  return p.clockwise || abs === 0 ? abs : -abs;
}
