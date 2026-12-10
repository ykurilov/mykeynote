// «Автоматически воспроизводить при открытии»: показ начинается сам,
// когда документ только что открылся в окне редактора.
import { useEffect } from "react";

import { useDocument } from "../core/store";
import { startSlideshow } from "./index";
import { isPreview } from "../core/preview";

/** Документы, которые окно уже проверило при открытии: позже включённый флажок показ не запускает. */
const checked = new Set<string>();

export function useAutoplayOnOpen(): void {
  const doc = useDocument((s) => s.doc);
  const presentation = useDocument((s) => s.presentation);
  const loaded = presentation !== null;
  useEffect(() => {
    if (isPreview || !doc || !presentation || checked.has(doc)) return;
    checked.add(doc);
    if (presentation.show.autoplayOnOpen && presentation.slides.length > 0) void startSlideshow();
    // Проверяем один раз, когда документ загрузился.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [doc, loaded]);
}
