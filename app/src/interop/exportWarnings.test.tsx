// @vitest-environment happy-dom
// Окно «Предупреждения» после экспорта в PowerPoint, как у Keynote:
// заголовок «Предупреждения — <имя>», жирная строка сверху и список ниже.
import { act } from "react";
import { afterEach, describe, expect, it } from "vitest";

import { closeExportWarnings, groupWarnings, showExportWarnings } from "./exportWarnings";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const dialog = () => document.querySelector('[role="dialog"][aria-label="Предупреждения"]') as HTMLElement | null;

afterEach(() => act(() => closeExportWarnings()));

describe("окно «Предупреждения»", () => {
  it("как у Keynote: жирная строка и серая под ней в шапке, у пункта — сообщение и серая строка со слайдами", async () => {
    const warnings = ["Слайд 2: Конец линии «Квадрат» в PowerPoint заменён на «Ромб».", "Слайд 3: Переход «Качели» в PowerPoint заменён «Растворением».", "Слайд 4: Конец линии «Квадрат» в PowerPoint заменён на «Ромб»."];
    await act(async () => showExportWarnings("Доклад", warnings));
    const w = dialog()!;
    expect(w.textContent).toContain("Предупреждения — Доклад");
    expect(w.querySelector(".export-warnings__lead")?.textContent).toBe("Эта презентация может выглядеть в PowerPoint иначе.");
    expect(w.querySelector(".export-warnings__sub")?.textContent).toBe("Вот список изменений, произошедших при экспорте в PowerPoint.");
    const items = [...w.querySelectorAll("li")].map((li) => [li.querySelector(".export-warnings__what")?.textContent, li.querySelector(".export-warnings__where")?.textContent]);
    expect(items).toEqual([
      ["Конец линии «Квадрат» в PowerPoint заменён на «Ромб».", "Слайд(ы): 2, 4"],
      ["Переход «Качели» в PowerPoint заменён «Растворением».", "Слайд(ы): 3"],
    ]);
  });

  it("строки без номера слайда идут пунктом без серой строки", () => {
    expect(groupWarnings(["Слайд 1: А.", "Б.", "Слайд 2: А."])).toEqual([
      { message: "А.", slides: [1, 2] },
      { message: "Б.", slides: [] },
    ]);
  });

  it("без предупреждений окно, как у Keynote, говорит «нет предупреждений» и пустое ниже; кнопка закрытия убирает окно", async () => {
    await act(async () => showExportWarnings("Доклад", []));
    expect(dialog()!.querySelector(".export-warnings__lead")?.textContent).toBe("Для этой презентации нет предупреждений.");
    expect(dialog()!.querySelectorAll("li")).toHaveLength(0);
    expect(dialog()!.querySelector(".export-warnings__sub")).toBeNull();
    await act(async () => showExportWarnings("Доклад", ["Слайд 1: x"]));
    expect(dialog()!.querySelector(".export-warnings__lead")?.textContent).toBe("Эта презентация может выглядеть в PowerPoint иначе.");
    act(() => (dialog()!.querySelector('[aria-label="Закрыть"]') as HTMLElement).click());
    expect(dialog()).toBeNull();
  });

  it("поддерживает свой заголовок для предупреждений экспорта фильма", async () => {
    await act(async () =>
      showExportWarnings("Фильм", ["Не удалось декодировать аудиообъект на слайде 2"], {
        lead: "При экспорте фильма возникли предупреждения.",
        sub: "Часть медиафайлов могла не попасть в итоговый фильм.",
      }),
    );
    const w = dialog()!;
    expect(w.querySelector(".export-warnings__lead")?.textContent).toBe("При экспорте фильма возникли предупреждения.");
    expect(w.querySelector(".export-warnings__sub")?.textContent).toBe("Часть медиафайлов могла не попасть в итоговый фильм.");
    expect(w.querySelector(".export-warnings__what")?.textContent).toBe("Не удалось декодировать аудиообъект на слайде 2");
  });
});
