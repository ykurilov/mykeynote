// Найденное панелью «Найти и заменить» на холсте, как у Keynote: серые плашки
// на всех совпадениях слайда, жёлтая — на текущем. Ввод текста не начинается.
// Место букв ядро не отдаёт (текст — контуры), поэтому меряем невидимую копию
// поля ввода: она раскладывает текст так же, как поле правки.
import { useLayoutEffect, useRef, useState } from "react";

import type { Frame } from "../../bindings/Frame";
import type { SlideObject } from "../../bindings/SlideObject";
import type { TextContent } from "../../bindings/TextContent";
import type { TextMatch } from "../../bindings/TextMatch";
import type { Theme } from "../../bindings/Theme";
import { objectText } from "../actions";
import { useEditor } from "../editorState";
import type { Rect } from "../logic/geometry";
import { layoutField } from "../logic/paragraphLayout";
import { useLineBoxesVersion } from "../logic/lineBoxes";
import { useTextDirectionsVersion } from "../logic/textDirections";
import type { TableObject } from "../../bindings/TableObject";
import { cellAtGrid } from "../logic/table";
import { cellPlaces } from "../logic/tableLook";
import { bodyToHtml } from "../logic/textHtml";
import { rangeOfText } from "../logic/textRange";
import { fieldTextStyle, TextFieldFrame } from "./TextEditor";

interface Props {
  slide: string;
  objects: SlideObject[];
  frameOf(o: SlideObject): Frame;
  theme: Theme;
  scale: number;
}

export function FindHighlights({ slide, objects, frameOf, theme, scale }: Props) {
  const results = useEditor((s) => s.findResults);
  if (!results) return null;
  const current = results.current === null ? null : results.matches[results.current];
  // Совпадения слайда по текстам: объект + ячейка.
  const groups = new Map<string, TextMatch[]>();
  for (const m of results.matches) {
    if (m.slide !== slide || !m.object || (m.place.kind !== "body" && m.place.kind !== "cell")) continue;
    const key = m.place.kind === "cell" ? `${m.object}:${m.place.row}:${m.place.col}` : m.object;
    groups.set(key, [...(groups.get(key) ?? []), m]);
  }
  return (
    <div className="find-highlights" aria-hidden>
      {[...groups].map(([key, matches]) => {
        const o = objects.find((x) => x.id === matches[0].object);
        if (!o) return null;
        const place = matches[0].place;
        const field =
          place.kind === "cell" && o.content.type === "table"
            ? cellField(o.content, place.row, place.col)
            : { content: objectText(o) ?? undefined, inner: undefined, header: false };
        if (!field.content) return null;
        return (
          <TextHighlights
            key={key}
            frame={frameOf(o)}
            inner={field.inner}
            header={field.header}
            content={field.content}
            theme={theme}
            scale={scale}
            ranges={matches.map((m) => ({ start: m.start, len: m.len, current: m === current }))}
          />
        );
      })}
    </div>
  );
}

interface Mark {
  start: number;
  len: number;
  current: boolean;
}

function TextHighlights({ frame, inner, header, content, theme, scale, ranges }: { frame: Frame; inner?: Rect; header: boolean; content: TextContent; theme: Theme; scale: number; ranges: Mark[] }) {
  const ghost = useRef<HTMLDivElement>(null);
  const [boxes, setBoxes] = useState<(Rect & { current: boolean })[]>([]);
  const key = JSON.stringify(ranges);
  // Строки абзацев приходят от ядра: по ответу поле-копия раскладывается заново.
  const lines = useLineBoxesVersion();
  const directions = useTextDirectionsVersion();
  useLayoutEffect(() => {
    const el = ghost.current;
    if (!el) return;
    el.innerHTML = bodyToHtml(content, scale, theme);
    layoutField(el, content, theme, scale);
    const origin = el.closest(".text-editor-frame")!.getBoundingClientRect();
    setBoxes(
      ranges.flatMap((r) => {
        const range = rangeOfText(el, r);
        if (!range) return [];
        return Array.from(range.getClientRects())
          .filter((b) => b.width > 0)
          .map((b) => ({ x: b.left - origin.left, y: b.top - origin.top, width: b.width, height: b.height, current: r.current }));
      }),
    );
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [content, theme, scale, key, lines, directions, frame.width, frame.height, inner?.x, inner?.y, inner?.width, inner?.height]);

  return (
    <>
      {/* Копия поля без поворота — только чтобы измерить. */}
      <div className="find-highlights__ghost">
        <TextFieldFrame frame={{ ...frame, rotation: 0 }} inner={inner} content={content} scale={scale}>
          <div ref={ghost} className="text-editor" style={fieldTextStyle(content, theme, scale, scale, header)} />
        </TextFieldFrame>
      </div>
      <div
        className="find-highlights__frame"
        style={{ left: frame.x * scale, top: frame.y * scale, width: frame.width * scale, height: frame.height * scale, transform: frame.rotation ? `rotate(${frame.rotation}deg)` : undefined }}
      >
        {boxes.map((b, i) => (
          <div key={i} className={`find-highlight${b.current ? " find-highlight--current" : ""}`} style={{ left: b.x, top: b.y, width: b.width, height: b.height }} />
        ))}
      </div>
    </>
  );
}

/** Ячейка находки: `index` — номер в массиве строки (так считает поиск), рамка — по сетке с объединением. */
function cellField(t: TableObject, row: number, index: number): { content: TextContent | undefined; inner: Rect | undefined; header: boolean } {
  const place = cellPlaces(t).find((p) => p.row === row && p.index === index);
  const at = place ? cellAtGrid(t, place.row, place.col) : null;
  return { content: at?.cell.text, inner: at?.rect, header: row < t.headerRows };
}
