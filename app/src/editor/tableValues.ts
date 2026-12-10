// Результаты формул выбранной таблицы: копирование идёт в событии copy синхронно, а
// считает формулы ядро. Поэтому значения берутся заранее, как только выбраны ячейки
// таблицы с формулами, и хранятся для последней такой таблицы. Вместе с ними — почему
// формула не посчиталась: подсказка у значка ошибки в ячейке.
import { useSyncExternalStore } from "react";

import type { TableObject } from "../bindings/TableObject";
import { useDocument } from "../core/store";
import { editorApi, type TableValuesView } from "./editorApi";
import { useEditor } from "./editorState";
import { cellPlainText } from "./logic/table";
import { tableTarget } from "./tableTarget";
import type { SlideObject } from "../bindings/SlideObject";

/** Таблицы слайда, в том числе в группах. */
function slideTables(objects: SlideObject[]): SlideObject[] {
  return objects.flatMap((o) => (o.content.type === "table" ? [o] : o.content.type === "group" ? slideTables(o.content.objects) : []));
}

// `context` — другие таблицы слайда: формулы видят их ячейки («Таблица 2::B1»).
let last: ({ key: string; context: string } & TableValuesView) | null = null;
let pending: string | null = null;
const listeners = new Set<() => void>();

// Ключ — содержимое таблицы: та же таблица, заново пришедшая из ядра, — те же значения.
const keys = new WeakMap<TableObject, string>();
function keyOf(t: TableObject): string {
  let k = keys.get(t);
  if (k === undefined) {
    // Содержимое объекта на слайде несёт ещё и `type` — та же таблица.
    const { type: _type, ...table } = t as TableObject & { type?: string };
    keys.set(t, (k = JSON.stringify(table)));
  }
  return k;
}

const hasFormula = (t: TableObject) => t.rows.some((r) => r.cells.some((c) => cellPlainText(c).startsWith("=")));

const cached = (t: TableObject) => (last && last.key === keyOf(t) ? last : null);

/** Посчитанные значения таблицы; ещё не готовы или формул нет — null. */
export function cachedTableValues(t: TableObject): string[][] | null {
  return cached(t)?.values ?? null;
}

/** Почему формула клетки не посчиталась; посчиталась или ещё не известно — null. */
export function cachedCellError(t: TableObject, row: number, col: number): string | null {
  return cached(t)?.errors[row]?.[col] ?? null;
}

/** То же для интерфейса: перерисовка, когда ядро посчитало значения. */
export function useCellError(t: TableObject | null, row: number, col: number): string | null {
  return useSyncExternalStore(
    (f) => {
      listeners.add(f);
      return () => listeners.delete(f);
    },
    () => (t ? cachedCellError(t, row, col) : null),
  );
}

/** Заранее посчитать значения таблицы, если в ней есть формулы; `context` — другие таблицы
 *  слайда: изменились — значения считаются заново. */
export function prefetchTableValues(t: TableObject, fetch: (t: TableObject) => Promise<TableValuesView> = editorApi.tableValues, context = ""): Promise<void> {
  if (!hasFormula(t)) return Promise.resolve();
  const key = keyOf(t);
  const asked = `${key}\u0000${context}`;
  if ((last?.key === key && last.context === context) || pending === asked) return Promise.resolve();
  pending = asked;
  return fetch(t)
    .then((v) => {
      // Пока ядро считало, выбрали другую таблицу: старый ответ не годится.
      if (pending !== asked) return;
      last = { key, context, ...v };
      listeners.forEach((f) => f());
    })
    // Ядро не ответило — копирование отдаст текст формулы, значок останется без подсказки.
    .catch(() => {})
    .finally(() => {
      if (pending === asked) pending = null;
    });
}

// Магазины меняются часто (указатель, ввод): считать заново, только когда сменилась
// сама выбранная таблица или другая таблица её слайда.
let watched: unknown[] | null = null;
function prefetchSelected() {
  if (!useEditor.getState().activeCell) {
    watched = null;
    return;
  }
  const t = tableTarget();
  const { doc, presentation } = useDocument.getState();
  const slide = presentation?.slides.find((s) => s.id === t?.slide);
  if (!t?.cells || !doc || !slide) return;
  const others = slideTables(slide.objects).filter((o) => o.id !== t.object.id);
  // Заголовки — имена таблиц для «Имя::B1»: переименование тоже меняет значения.
  const seen = [t.object.content, t.object.title?.text, ...others.flatMap((o) => [o.content, o.title?.text])];
  const was = watched;
  if (was && was.length === seen.length && seen.every((x, i) => x === was[i])) return;
  watched = seen;
  const context = JSON.stringify([t.object.title?.text, ...others.map((o) => [o.id, o.title?.text, o.content])]);
  void prefetchTableValues(t.table, (table) => editorApi.tableValues(table, doc, t.object.id), context);
}

/** Пришли данные из интернета для формул (котировки АКЦИЯ): значения выбранной таблицы — заново. */
export function forgetTableValues() {
  last = null;
  watched = null;
  listeners.forEach((f) => f());
  prefetchSelected();
}

useEditor.subscribe(prefetchSelected);
useDocument.subscribe(prefetchSelected);
