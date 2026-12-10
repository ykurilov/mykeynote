import { describe, expect, it } from "vitest";

import type { Build } from "../bindings/Build";
import cases from "./chartSteps.cases.json";
import { chartSteps } from "./schedule";
import { build, chartObject } from "./testSlides";

// Те же случаи проверяет mk-model (crates/model/tests/build_chart.rs): шаги в редакторе, показе и модели одни.
describe("шаги сборки диаграммы как у Keynote", () => {
  for (const c of cases.cases) {
    it(c.name, () => {
      const over: Partial<Build> = { delivery: c.delivery as Build["delivery"], ...("range" in c ? { range: c.range } : {}) };
      expect(chartSteps(build("o", over), chartObject("o", c.kind, c.values, c.categories))).toEqual(c.steps);
    });
  }
});
