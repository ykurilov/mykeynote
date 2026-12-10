// Сетка окна «Добавление слайда»: миниатюры макетов — настоящие мини-слайды,
// как у Keynote. Их рисует ядро тем же рендером, что и слайды: фон, декор и
// текст заполнителей. Пока картинки нет — белая плашка.
import { useEffect, useState } from "react";

import type { Theme } from "../../bindings/Theme";
import { core } from "../../core/api";
import { SlideSvg } from "../../core/SlideSvg";
import type { DocId } from "../../core/types";
import { layoutSurface } from "../logic/layouts";

type Pictures = Record<string, string>;

/** Последние картинки макетов документа и тема, по которой они нарисованы. */
const drawn = new Map<DocId, { theme: Theme; pictures: Pictures }>();

function useLayoutPictures(doc: DocId, theme: Theme): Pictures {
  const cached = drawn.get(doc);
  const [pictures, setPictures] = useState<Pictures>(cached?.pictures ?? {});
  useEffect(() => {
    if (drawn.get(doc)?.theme === theme) return;
    let cancelled = false;
    const ids = theme.layouts.map((l) => l.id);
    // Номер слайда «#» на миниатюрах Keynote не показывает.
    const numbers = theme.layouts.map((l) => l.objects.filter((o) => o.placeholder === "slideNumber").map((o) => o.id));
    Promise.all(ids.map((id, i) => core.renderSlideSvg(doc, layoutSurface(id), `layout-pick-${id}-`, numbers[i], true)))
      .then((svgs) => {
        const fresh = Object.fromEntries(ids.map((id, i) => [id, svgs[i]]));
        drawn.set(doc, { theme, pictures: fresh });
        if (!cancelled) setPictures(fresh);
      })
      .catch(console.error);
    return () => {
      cancelled = true;
    };
  }, [doc, theme]);
  return pictures;
}

/** Миниатюра одного макета — та же, что в окне «Добавление слайда» (карточка «Макет слайда» в инспекторе). */
export function LayoutPicture({ doc, theme, layout, className }: { doc: DocId; theme: Theme; layout: string; className?: string }) {
  return <SlideSvg svg={useLayoutPictures(doc, theme)[layout]} className={className} />;
}

export function LayoutThumbnails({ doc, theme, onPick }: { doc: DocId; theme: Theme; onPick: (layout: string) => void }) {
  const pictures = useLayoutPictures(doc, theme);
  return (
    <div className="layout-picker__grid">
      {theme.layouts.map((l) => (
        <button key={l.id} className="layout-picker__item" aria-label={l.name} onClick={() => onPick(l.id)}>
          <SlideSvg svg={pictures[l.id]} className="layout-icon" />
          <span>{l.name}</span>
        </button>
      ))}
    </div>
  );
}
