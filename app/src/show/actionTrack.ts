// Где стоят объекты с действиями: после N щелчков и в любой момент шага.
// Чистые функции поверх расписания и actionMotion.
import type { ObjectId } from "../core/types";
import { objectPose, type Pose } from "./actionMotion";
import type { SlideSchedule } from "./schedule";

/** Сколько действий каждого объекта сыграно целиком к началу шага `step`. */
function doneBefore(schedule: SlideSchedule, step: number): Map<ObjectId, number> {
  const done = new Map<ObjectId, number>();
  for (const s of schedule.steps.slice(0, step)) {
    for (const a of s.animations) {
      if (a.actionIndex !== undefined) done.set(a.target.object, Math.max(done.get(a.target.object) ?? 0, a.actionIndex + 1));
    }
  }
  return done;
}

function poseOf(schedule: SlideSchedule, object: ObjectId, progress: (index: number) => number): Pose {
  const actor = schedule.actors.get(object)!;
  return objectPose(
    actor.actions.map((effect, i) => ({ effect, progress: progress(i) })),
    actor.baseOpacity,
  );
}

/** Состояние объектов с действиями, когда сыграно `stepsDone` шагов. */
export function actionPosesAfter(schedule: SlideSchedule, stepsDone: number): Map<ObjectId, Pose> {
  const done = doneBefore(schedule, stepsDone);
  return new Map([...done].map(([object, n]) => [object, poseOf(schedule, object, (i) => (i < n ? 1 : 0))]));
}

/** Состояние объектов, у которых в шаге `step` есть действия, через `elapsedMs` от его начала. */
export function actionPosesInStep(schedule: SlideSchedule, step: number, elapsedMs: number): Map<ObjectId, Pose> {
  const done = doneBefore(schedule, step);
  const running = new Map<ObjectId, Map<number, number>>();
  for (const a of schedule.steps[step]?.animations ?? []) {
    if (a.actionIndex === undefined) continue;
    const t = a.durationMs > 0 ? (elapsedMs - a.startMs) / a.durationMs : elapsedMs >= a.startMs ? 1 : 0;
    const byIndex = running.get(a.target.object) ?? new Map<number, number>();
    byIndex.set(a.actionIndex, Math.min(1, Math.max(0, t)));
    running.set(a.target.object, byIndex);
  }
  return new Map(
    [...running].map(([object, byIndex]) => {
      const n = done.get(object) ?? 0;
      return [object, poseOf(schedule, object, (i) => (i < n ? 1 : (byIndex.get(i) ?? 0)))];
    }),
  );
}
