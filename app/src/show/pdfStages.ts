// «Включать каждую стадию анимаций» в PDF: состояние слайда до щелчков и после
// каждого щелчка — по тому же расписанию, что показ. Картинку стадии рисует
// экспорт PDF (`mk_render::stage_scene`).
import type { BuildStage } from "../bindings/BuildStage";
import type { StagePose } from "../bindings/StagePose";
import type { Slide } from "../core/types";
import { actionPosesAfter } from "./actionTrack";
import { buildSchedule, dimmedAfter, hiddenAfter, restingStep, type SlideSchedule } from "./schedule";

/** Стадии слайдов, у которых есть щелчки; остальные слайды — одна страница. */
export function pdfBuildStages(slides: Slide[]): Record<string, BuildStage[]> {
  const out: Record<string, BuildStage[]> = {};
  for (const slide of slides) {
    const schedule = buildSchedule(slide);
    const first = restingStep(schedule);
    if (schedule.steps.length <= first) continue;
    const stages: BuildStage[] = [];
    for (let done = first; done <= schedule.steps.length; done++) {
      stages.push({ hidden: [...hiddenAfter(schedule, done)], dimmed: [...dimmedAfter(schedule, done)], poses: posesAfter(schedule, done) });
    }
    out[slide.id] = stages;
  }
  return out;
}

function posesAfter(schedule: SlideSchedule, done: number): StagePose[] {
  return [...actionPosesAfter(schedule, done)].map(([object, pose]) => {
    const actor = schedule.actors.get(object)!;
    // Своя непрозрачность объекта уже в картинке: стадия даёт только множитель.
    const opacity = actor.baseOpacity > 0 ? pose.opacity / actor.baseOpacity : 1;
    return { object, dx: pose.dx, dy: pose.dy, rotation: pose.rotation, sx: pose.sx, sy: pose.sy, cx: actor.center.x, cy: actor.center.y, opacity };
  });
}
