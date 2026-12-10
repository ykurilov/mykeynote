// Панель заметок докладчика под слайдом, как у Keynote: высота хранится в виде
// документа, край над панелью тянут вверх и вниз.
import type { Command } from "../../bindings/Command";
import type { TextBody } from "../../bindings/TextBody";
import type { ViewSettings } from "../../bindings/ViewSettings";

/** Пределы высоты, точки окна (те же, что у агента: NOTES_HEIGHT_MIN в модели). */
export const NOTES_HEIGHT_MIN = 40;
export const NOTES_HEIGHT_DEFAULT = 199; // по снимку Keynote: от края до низа окна
/** Слайду над панелью оставляем хотя бы столько. */
const SLIDE_ROOM_MIN = 120;

export function notesHeightOf(view: ViewSettings | undefined): number {
  return view?.notesHeight ?? NOTES_HEIGHT_DEFAULT;
}

/** Высота при перетаскивании края: вверх (dy < 0) — выше. `room` — высота всей области слайда с панелью. */
export function dragNotesHeight(start: number, dy: number, room: number): number {
  const max = Math.max(NOTES_HEIGHT_MIN, room - SLIDE_ROOM_MIN);
  return Math.round(Math.min(max, Math.max(NOTES_HEIGHT_MIN, start - dy)));
}

/** Поля панели заметок из вида `from` поверх `view` — чтобы другие правки вида их не теряли. */
export function withNotes(view: ViewSettings, from: ViewSettings | undefined): ViewSettings {
  const { notesShown: _s, notesHeight: _h, ...rest } = view;
  return {
    ...rest,
    ...(from?.notesShown ? { notesShown: true } : {}),
    ...(from?.notesHeight !== undefined ? { notesHeight: from.notesHeight } : {}),
  };
}

export interface NotesMark {
  text: string;
  mark: "found" | "current" | null;
}

interface FoundLike {
  matches: readonly { slide: string; place: { kind: string }; start: number; len: number }[];
  current: number | null;
}

/** Текст заметок слайда кусками: найденное панелью поиска отмечено (смещения — UTF-16, как в JS). */
export function notesMarks(text: string, slide: string | null, found: FoundLike | null): NotesMark[] {
  const hits = (found?.matches ?? [])
    .map((m, i) => ({ ...m, current: i === found?.current }))
    .filter((m) => m.slide === slide && m.place.kind === "notes" && m.len > 0 && m.start + m.len <= text.length)
    .sort((a, b) => a.start - b.start);
  const out: NotesMark[] = [];
  let at = 0;
  for (const h of hits) {
    if (h.start < at) continue;
    if (h.start > at) out.push({ text: text.slice(at, h.start), mark: null });
    out.push({ text: text.slice(h.start, h.start + h.len), mark: h.current ? "current" : "found" });
    at = h.start + h.len;
  }
  if (at < text.length || out.length === 0) out.push({ text: text.slice(at), mark: null });
  return out;
}

/** Заметки слайда кусками: с оформлением — как есть, простой текст — абзац на строку. */
export function notesBodyOf(slide: { notes: string; notesBody?: TextBody } | undefined): TextBody {
  if (slide?.notesBody) return slide.notesBody;
  return { paragraphs: (slide?.notes ?? "").split("\n").map((text) => ({ runs: [{ text, style: {} }], style: {}, level: 0 })) };
}

/** Простой текст заметок: абзацы через перевод строки (как `TextBody::text` в ядре). */
export const notesTextOf = (body: TextBody): string => body.paragraphs.map((p) => p.runs.map((r) => r.text).join("")).join("\n");

/** Команда записи заметок: простой текст и куски; куски без оформления ядро не хранит. */
export const setNotesCommand = (slide: string, body: TextBody): Command => ({ type: "setNotes", slide, notes: notesTextOf(body), body });
