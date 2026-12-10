// Редактор формулы ячейки, как в Keynote: плашка на верхнем крае ячейки, правым краем
// поля по правому краю ячейки, — слева «fx», в поле ссылки таблетками, функции белыми
// плашками «ИМЯ ▾» без скобок и знаки × ÷, сразу за ячейкой ✕ (отмена) и ✓ (принять).
// Ячейка тем временем показывает своё значение в синей рамке, ячейки из ссылок
// подсвечены. Щелчок или протяжка по ячейкам вставляет ссылку в место курсора.
// Каждая ссылка — свой цвет (таблетка и её ячейки), таблетка у курсора — сплошная.
// Ссылки на другие таблицы слайда («Цены::B1») — тоже таблетки, их ячейки обведены
// на той таблице; щелчок по другой таблице вставляет ссылку с её именем.
import { useEffect, useRef, useState } from "react";

import type { SlideObject } from "../../bindings/SlideObject";
import type { TableObject } from "../../bindings/TableObject";
import { commitCellText } from "../actions";
import { cellEditingDone } from "../cellActions";
import { useFormulaInsert } from "../formulaInsert";
import { rangeRect } from "../logic/cellSelection";
import { cellName, fieldToFormula, formulaParts, refAtCaret, refColor } from "../logic/formulaField";
import { pinInFormula, refPins, type RefEnd, type RefPins } from "../logic/formulaPins";
import type { NamedTable } from "../logic/slideTables";
import { center, type Rect } from "../logic/geometry";
import { cellAt, cellAtGrid, cellPlainText, setCellText } from "../logic/table";
import type { CellRange } from "../logic/tableLook";

/** Наименьшая плашка с «fx» и полем, без кнопок, в точках экрана: с кнопками (52) — около 250, как у Keynote.
 *  Длинная формула растит её вправо. */
const BAR_WIDTH = 198;
/** Зона «fx» слева в плашке (как в editor.css): в широкой ячейке она левее ячейки, поле — во всю ячейку. */
const ZONE_WIDTH = 46;
/** Плашка чуть ниже верхнего края ячейки, как у Keynote. */
const BAR_DROP = 1.5;
/** Зона треугольника ▾ у правого края таблетки: щелчок туда открывает меню закрепления. */
const PIN_ZONE = 12;
/** Середина ▾ от правого края таблетки: поле 7 и половина треугольника (как в editor.css). */
const PIN_TRIANGLE = 10.5;
/** Меню закрепления шириной как у Keynote (замер 01.12, без тени): у ссылки 255 точек,
 *  у диапазона — 354, колонки «Начало» и «Конец» рядом, вторая с 202-й точки. */
const PIN_MENU_WIDTH = 255;
const PIN_MENU_RANGE_WIDTH = 354;

export interface FormulaEditorProps {
  object: SlideObject;
  row: number;
  col: number;
  scale: number;
  /** Набрали «=» у выбранной ячейки: формула с чистого листа. */
  fresh?: boolean;
  /** Таблицы слайда с именами (и эта): для ссылок «Имя::B1». */
  tables?: NamedTable[];
  /** Фон ячейки: под «…» старое значение не видно. */
  background?: string;
}

export function FormulaEditor({ object, row, col, scale, fresh, tables = [], background }: FormulaEditorProps) {
  const table = object.content.type === "table" ? object.content : null;
  const at = table ? cellAtGrid(table, row, col) : null;
  const start = useRef(fresh || !at ? "" : cellPlainText(at.cell).replace(/^=/, ""));
  const [body, setBody] = useState(start.current);
  const field = useRef<HTMLDivElement>(null);
  const caret = useRef(start.current.length);
  const done = useRef(false);
  const pick = useRef<{ from: number; len: number; row: number; col: number; prefix: string; target: SlideObject } | null>(null);
  const [caretAt, setCaretAt] = useState(start.current.length);
  // Открытое меню ▾ таблетки: номер ссылки и где у плашки треугольник.
  const [pin, setPin] = useState<{ index: number; x: number; y: number; min: number; max: number } | null>(null);
  const latest = useRef({ body, table });
  latest.current = { body, table };
  const names = tables.map((t) => t.name);
  const namesRef = useRef(names);
  namesRef.current = names;

  // Писать нечего: формула не менялась, или «=» у ячейки так и осталось пустым —
  // старый текст ячейки остаётся.
  function changed(b: string) {
    return b !== start.current && !(fresh && !b.trim());
  }

  const finish = (save: boolean) => {
    if (done.current) return;
    done.current = true;
    const { body: b, table: t } = latest.current;
    if (save && t && changed(b)) void saveFormula(object.id, t, row, col, b);
    cellEditingDone(object.id, row, col);
  };

  // Поле — своя разметка (таблетки), её строит не React: так курсор не прыгает.
  useEffect(() => {
    const el = field.current;
    if (!el) return;
    renderField(el, start.current, namesRef.current, start.current.length);
    el.focus();
    placeCaret(el, start.current.length);
  }, []);

  // Обзор функций в инспекторе вставляет «ИМЯ()» в место курсора, курсор — в скобки.
  useEffect(() => {
    const insert = (name: string) => {
      const b = latest.current.body;
      const at = Math.min(caret.current, b.length);
      field.current?.focus();
      update(b.slice(0, at) + `${name}()` + b.slice(at), at + name.length + 1);
    };
    useFormulaInsert.setState({ insert });
    return () => {
      if (useFormulaInsert.getState().insert === insert) useFormulaInsert.setState({ insert: null });
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Таблетка с открытым меню — сплошная и с ▾, как у Keynote; поле перерисовывается мимо React.
  useEffect(() => {
    field.current?.querySelectorAll(".formula-pill").forEach((p, i) => p.classList.toggle("formula-pill--menu", i === pin?.index));
  });

  // Щелчок мимо (поле закрыли не ✕ и не ✓) — формула принимается, как в Keynote.
  useEffect(() => {
    // Пробный размонтаж StrictMode не закрывает редактор: при новом монтаже он снова открыт.
    done.current = false;
    return () => {
      if (done.current) return;
      done.current = true;
      const { body: b, table: t } = latest.current;
      if (t && changed(b)) void saveFormula(object.id, t, row, col, b);
    };
  },
    [object.id, row, col],
  );

  if (!table || !at) return null;

  const update = (next: string, place: number) => {
    caret.current = place;
    // Принять могут раньше, чем React перерисует: свежий текст — сразу.
    latest.current.body = next;
    setBody(next);
    setCaretAt(place);
    if (field.current) {
      renderField(field.current, next, namesRef.current, place);
      placeCaret(field.current, place);
    }
  };

  const onInput = (e: React.FormEvent<HTMLDivElement>) => {
    if ((e.nativeEvent as InputEvent).isComposing) return;
    const read = readField(e.currentTarget);
    update(read.body, read.caret);
  };
  const rememberCaret = () => {
    if (!field.current) return;
    caret.current = readField(field.current).caret;
    setCaretAt(caret.current);
    markActive(field.current, refAtCaret(formulaParts(latest.current.body, namesRef.current), caret.current));
  };
  const onKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === "Enter") {
      e.preventDefault();
      finish(true);
    } else if (e.key === "Escape") {
      e.preventDefault();
      if (pin) setPin(null);
      else finish(false);
    }
    e.stopPropagation();
  };

  // ▾ таблетки — меню «Сохранить строку / столбец»; щелчок мимо него меню закрывает.
  const onFieldDown = (e: React.MouseEvent<HTMLDivElement>) => {
    const pill = (e.target as HTMLElement).closest?.(".formula-pill");
    const bar = e.currentTarget.closest(".formula-bar");
    if (!pill || !bar || pill.classList.contains("formula-pill--on")) return setPin(null);
    const r = pill.getBoundingClientRect();
    if (e.clientX < r.right - PIN_ZONE) return setPin(null);
    e.preventDefault();
    const b = bar.getBoundingClientRect();
    const index = [...e.currentTarget.querySelectorAll(".formula-pill")].indexOf(pill);
    // Повторный щелчок по ▾ той же таблетки меню закрывает, как у Keynote.
    if (pin?.index === index) return setPin(null);
    // Меню не уходит за край холста: окно сдвигается, стрелка остаётся под ▾.
    const view = clipOf(bar).getBoundingClientRect();
    setPin({ index, x: r.right - PIN_TRIANGLE - b.left, y: r.bottom - b.top, min: view.left + 4 - b.left, max: view.right - 4 - b.left });
  };
  const setPinned = (index: number, end: RefEnd, part: keyof RefPins, on: boolean) => {
    const b = latest.current.body;
    const next = pinInFormula(b, namesRef.current, index, end, part, on);
    // Курсор за правленой ссылкой сдвигается на знак $.
    let start = 0;
    let k = 0;
    for (const p of formulaParts(b, namesRef.current)) {
      if (p.kind === "ref" && k++ === index) break;
      start += p.text.length;
    }
    const place = caret.current > start ? caret.current + next.length - b.length : caret.current;
    update(next, place);
  };

  // Ссылка щелчком или протяжкой: вставка в место курсора, протяжка растит диапазон.
  // По другой таблице — с её именем: «Цены::B1».
  const cellUnder = (e: React.PointerEvent<HTMLDivElement>, target: SlideObject) => {
    if (target.content.type !== "table") return null;
    const r = e.currentTarget.getBoundingClientRect();
    const a = ((target.frame.rotation ?? 0) * Math.PI) / 180;
    const dx = e.clientX - (r.left + r.width / 2);
    const dy = e.clientY - (r.top + r.height / 2);
    const x = (dx * Math.cos(a) + dy * Math.sin(a)) / scale + target.frame.width / 2;
    const y = (-dx * Math.sin(a) + dy * Math.cos(a)) / scale + target.frame.height / 2;
    return cellAt(target.content, { x, y });
  };
  const putRef = (text: string) => {
    const p = pick.current!;
    const b = latest.current.body;
    const next = b.slice(0, p.from) + text + b.slice(p.from + p.len);
    p.len = text.length;
    update(next, p.from + text.length);
  };
  const onPickDown = (e: React.PointerEvent<HTMLDivElement>, target: SlideObject, prefix: string) => {
    e.stopPropagation();
    e.preventDefault();
    const c = cellUnder(e, target);
    if (!c) return;
    e.currentTarget.setPointerCapture?.(e.pointerId);
    pick.current = { from: Math.min(caret.current, latest.current.body.length), len: 0, row: c.row, col: c.col, prefix, target };
    putRef(prefix + cellName(c.row, c.col));
  };
  const onPickMove = (e: React.PointerEvent<HTMLDivElement>) => {
    const p = pick.current;
    if (!p) return;
    const c = cellUnder(e, p.target);
    if (!c) return;
    const a = cellName(p.row, p.col);
    putRef(p.prefix + (c.row === p.row && c.col === p.col ? a : `${a}:${cellName(c.row, c.col)}`));
  };
  const onPickUp = () => {
    pick.current = null;
    field.current?.focus();
  };

  const f = object.frame;
  const layerOf = (o: SlideObject) => {
    const c = center(o.frame);
    return { transform: o.frame.rotation ? `rotate(${o.frame.rotation}deg)` : undefined, transformOrigin: `${c.x * scale}px ${c.y * scale}px` };
  };
  const boxIn = (o: SlideObject, r: Rect) => ({ left: (o.frame.x + r.x) * scale, top: (o.frame.y + r.y) * scale, width: r.width * scale, height: r.height * scale });
  const box = (r: Rect) => boxIn(object, r);
  const cell = box(at.rect);
  const barWidth = Math.max(BAR_WIDTH, cell.width + ZONE_WIDTH);
  const parts = formulaParts(body, names);
  const active = refAtCaret(parts, caretAt);
  const byName = (n: string) => tables.find((t) => t.name.toLowerCase() === n.toLowerCase())?.object;
  // Ячейки ссылок: на какой таблице, где и каким цветом.
  const refs = parts
    .filter((p) => p.kind === "ref")
    .map((p, i) => {
      const target = p.table ? byName(p.table) : object;
      const range = target?.content.type === "table" ? clampRange(target.content, p.range) : null;
      return target && range ? { target, range, color: refColor(i).strong, on: i === active } : null;
    })
    .filter((r) => r !== null);
  const refBoxes = (o: SlideObject) =>
    refs.flatMap((r, i) => {
      if (r.target.id !== o.id || r.target.content.type !== "table") return [];
      const style = { ...boxIn(o, rangeRect(r.target.content, r.range)), "--ref": r.color } as React.CSSProperties;
      return [
        <div key={i} className={r.on ? "formula-ref-cells formula-ref-cells--on" : "formula-ref-cells"} style={style}>
          <span className="formula-ref-cells__handle" style={{ left: 0, top: 0 }} />
          <span className="formula-ref-cells__handle" style={{ left: "100%", top: "100%" }} />
        </div>,
      ];
    });
  const others = tables.filter((t) => t.id !== object.id && t.object.content.type === "table");
  const keep = (e: React.MouseEvent | React.PointerEvent) => {
    e.preventDefault();
    e.stopPropagation();
  };

  return (
    <>
    {others.map((t) => (
      <div key={t.id} className="cell-controls formula-editor" style={layerOf(t.object)}>
        <div
          className="formula-pick"
          style={boxIn(t.object, { x: 0, y: 0, width: t.object.frame.width, height: t.object.frame.height })}
          onPointerDown={(e) => onPickDown(e, t.object, `${t.name}::`)}
          onPointerMove={onPickMove}
          onPointerUp={onPickUp}
          onMouseDown={keep}
        />
        {refBoxes(t.object)}
      </div>
    ))}
    <div className="cell-controls formula-editor" style={layerOf(object)}>
      <div className="formula-pick" style={box({ x: 0, y: 0, width: f.width, height: f.height })} onPointerDown={(e) => onPickDown(e, object, "")} onPointerMove={onPickMove} onPointerUp={onPickUp} onMouseDown={keep} />
      {refBoxes(object)}
      {/* Пока правится формула, в ячейке — «…», как у Keynote. */}
      <div className="cell-edit-frame cell-edit-frame--formula" style={{ ...cell, background, fontSize: 24 * scale }} />
      <div className="formula-bar" style={{ left: cell.left + cell.width - barWidth, top: cell.top + BAR_DROP, minWidth: barWidth }} onPointerDown={(e) => e.stopPropagation()}>
        <span className="formula-bar__zone" aria-hidden="true">
          • <i>f<sub>x</sub></i> ⌄
        </span>
        <div
          ref={field}
          className="formula-bar__field"
          role="textbox"
          aria-label="Формула"
          contentEditable
          suppressContentEditableWarning
          spellCheck={false}
          onInput={onInput}
          onKeyDown={onKeyDown}
          onKeyUp={rememberCaret}
          onMouseUp={rememberCaret}
          onMouseDown={onFieldDown}
        />
        {pin && pinnedRef(parts, pin.index) && (
          <PinMenu
            text={pinnedRef(parts, pin.index)!}
            x={pin.x}
            min={pin.min}
            max={pin.max}
            top={pin.y}
            onPin={(end, part, on) => setPinned(pin.index, end, part, on)}
            onClose={() => {
              setPin(null);
              field.current?.focus();
            }}
            keep={keep}
          />
        )}
        <span className="formula-bar__buttons">
          <button type="button" className="formula-bar__cancel" aria-label="Отменить" onMouseDown={keep} onClick={() => finish(false)}>
            <svg viewBox="0 0 10 10" aria-hidden="true">
              <path d="M2.5 2.5l5 5M7.5 2.5l-5 5" />
            </svg>
          </button>
          <button type="button" className="formula-bar__accept" aria-label="Принять" onMouseDown={keep} onClick={() => finish(true)}>
            <svg viewBox="0 0 10 10" aria-hidden="true">
              <path d="M2.2 5.3l1.9 1.9 3.8-4.2" />
            </svg>
          </button>
        </span>
      </div>
    </div>
    </>
  );
}

/** Ближайший предок, который обрезает содержимое (холст); нет такого — окно. */
function clipOf(el: Element): Element {
  for (let p = el.parentElement; p; p = p.parentElement) {
    const o = getComputedStyle(p);
    if (o.overflowX !== "visible" || o.overflowY !== "visible") return p;
  }
  return document.documentElement;
}

/** Текст ссылки номер `index` среди кусков формулы. */
function pinnedRef(parts: ReturnType<typeof formulaParts>, index: number): string | undefined {
  return parts.filter((p) => p.kind === "ref")[index]?.text;
}

/** Меню ▾ таблетки, как у Keynote: флажки закрепления строки и столбца (у диапазона — для
 *  начала и конца) и пояснение под чертой. Флажок ставит или снимает $ в ссылке. */
function PinMenu({ text, x, min, max, top, onPin, onClose, keep }: {
  text: string;
  /** Видимые края холста: меню между ними. */
  min: number;
  max: number;
  /** Где треугольник таблетки: середина меню со стрелкой. */
  x: number;
  top: number;
  onPin: (end: RefEnd, part: keyof RefPins, on: boolean) => void;
  onClose: () => void;
  keep: (e: React.MouseEvent) => void;
}) {
  const pins = refPins(text);
  const ends: [RefEnd, RefPins, string | null][] = pins.end
    ? [["start", pins.start, "Начало"], ["end", pins.end, "Конец"]]
    : [["start", pins.start, null]];
  const width = pins.end ? PIN_MENU_RANGE_WIDTH : PIN_MENU_WIDTH;
  const left = Math.max(min, Math.min(x - width / 2, max - width));
  return (
    <div
      className="formula-pin-menu"
      role="dialog"
      aria-label="Закрепление ссылки"
      style={{ left, top, width, "--arrow": `${x - left}px` } as React.CSSProperties}
      onMouseDown={keep}
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          e.preventDefault();
          onClose();
        }
        e.stopPropagation();
      }}
    >
      <div className="formula-pin-menu__ends">
      {ends.map(([end, p, title]) => (
        <div key={end} className="formula-pin-menu__group">
          {title && <div className="formula-pin-menu__title">{title}</div>}
          <label>
            <input type="checkbox" checked={p.row} onChange={(e) => onPin(end, "row", e.currentTarget.checked)} />
            Сохранить строку
          </label>
          <label>
            <input type="checkbox" checked={p.col} onChange={(e) => onPin(end, "col", e.currentTarget.checked)} />
            Сохранить столбец
          </label>
        </div>
      ))}
      </div>
      <hr />
      <p>Сохранять адреса строк и столбцов при вставке или заливке</p>
    </div>
  );
}

/** Ссылка за край таблицы подсвечивает только то, что в ней есть. */
function clampRange(t: TableObject, r: CellRange): CellRange | null {
  const rows = t.rows.length - 1;
  const cols = t.columns.length - 1;
  if (r.row > rows || r.col > cols) return null;
  return { row: r.row, col: r.col, rowEnd: Math.min(r.rowEnd, rows), colEnd: Math.min(r.colEnd, cols) };
}

function saveFormula(id: string, t: TableObject, row: number, col: number, body: string) {
  const text = body.trim() ? `=${body}` : "";
  const at = cellAtGrid(setCellText(t, row, col, text), row, col);
  return at ? commitCellText(id, row, col, at.cell.text, true) : Promise.resolve();
}

/** Разметка поля: текст, таблетки ссылок (каждая своего цвета; у курсора `caret` — сплошная)
 *  и плашки функций «ИМЯ ▾», внутри которых их аргументы; скобки — края плашки. */
function renderField(el: HTMLElement, body: string, names: string[], caret: number) {
  const parts = formulaParts(body, names);
  let k = 0;
  // Стопка открытых плашек: куда класть следующий кусок.
  const levels: Node[][] = [[]];
  const calls: HTMLElement[] = [];
  const fixed = (className: string, ref: string, text: string) => {
    const span = document.createElement("span");
    span.className = className;
    span.contentEditable = "false";
    span.dataset.ref = ref;
    span.textContent = text;
    return span;
  };
  const closeCall = (end: HTMLElement | null) => {
    const kids = levels.pop()!;
    if (end) kids.push(end);
    calls.pop()!.replaceChildren(...withCaretSpots(kids, true));
  };
  for (const p of parts) {
    const here = levels[levels.length - 1];
    if (p.kind === "text") here.push(document.createTextNode(p.text));
    else if (p.kind === "ref") {
      const color = refColor(k++);
      const pill = fixed("formula-pill", p.text, p.text);
      pill.style.setProperty("--ref", color.strong);
      pill.style.setProperty("--ref-light", color.light);
      here.push(pill);
    } else if (p.kind === "fn") {
      const call = document.createElement("span");
      call.className = "formula-fn";
      here.push(call);
      calls.push(call);
      levels.push([fixed("formula-fn__name", p.text, p.name)]);
    } else closeCall(fixed("formula-fn__end", p.text, ""));
  }
  // Незакрытая функция (скобку ещё не набрали) — плашка без правого края.
  while (calls.length) closeCall(null);
  el.replaceChildren(...withCaretSpots(levels[0]));
  markActive(el, refAtCaret(parts, caret));
}

/** Курсору нужен текст рядом с таблеткой и плашкой: без него в начале, между ними и в конце
 *  браузер ставит набранное мимо (WebKit — перед таблеткой). Там — невидимый пустой знак. */
function withCaretSpots(nodes: Node[], inCall = false): Node[] {
  const out: Node[] = [];
  const isText = (n: Node | undefined) => n?.nodeType === Node.TEXT_NODE;
  const isEnd = (n: Node) => n instanceof HTMLElement && n.classList.contains("formula-fn__end");
  nodes.forEach((n, i) => {
    // В плашке перед именем места нет: начало плашки — место перед ней снаружи.
    if (!isText(n) && !isText(nodes[i - 1]) && !(inCall && i === 0)) out.push(document.createTextNode(CARET_SPOT));
    out.push(n);
    // За правым краем плашки места внутри нет: оно снаружи, за плашкой.
    if (!isText(n) && i === nodes.length - 1 && !isEnd(n)) out.push(document.createTextNode(CARET_SPOT));
  });
  return out;
}

/** Таблетка номер `active` — сплошная, остальные светлые. */
function markActive(el: HTMLElement, active: number) {
  el.querySelectorAll(".formula-pill").forEach((p, i) => p.classList.toggle("formula-pill--on", i === active));
}

/** Невидимое место для курсора у таблетки; в формулу не попадает. */
const CARET_SPOT = "\u200b";
const withoutSpots = (t: string) => t.replaceAll(CARET_SPOT, "");

/** Формула из поля и место курсора в ней. */
function readField(el: HTMLElement): { body: string; caret: number } {
  const sel = window.getSelection();
  const anchor = sel && sel.rangeCount ? sel.getRangeAt(0) : null;
  let body = "";
  let caret = -1;
  const visit = (n: Node) => {
    if (anchor && caret < 0 && n === anchor.startContainer && n.nodeType !== Node.TEXT_NODE) {
      // Курсор между узлами: считаем узлы до него.
      const kids = [...n.childNodes].slice(0, anchor.startOffset);
      caret = body.length + kids.reduce((s, k) => s + nodeText(k).length, 0);
    }
    if (n.nodeType === Node.TEXT_NODE) {
      const v = n.nodeValue ?? "";
      if (anchor && caret < 0 && n === anchor.startContainer) caret = body.length + withoutSpots(v.slice(0, anchor.startOffset)).length;
      body += withoutSpots(v);
    } else if (n instanceof HTMLElement && n.dataset.ref) body += n.dataset.ref;
    else if (isHeadless(n)) n.childNodes.forEach((k) => !isCallEnd(k) && visit(k));
    else n.childNodes.forEach(visit);
  };
  el.childNodes.forEach(visit);
  if (anchor && caret < 0 && anchor.startContainer === el) caret = [...el.childNodes].slice(0, anchor.startOffset).reduce((s, k) => s + nodeText(k).length, 0);
  // Текст в поле показан знаками × ÷ — длина та же, курсор на месте.
  return { body: fieldToFormula(body), caret: caret < 0 ? body.length : caret };
}

const isCallEnd = (n: Node) => n instanceof HTMLElement && n.classList.contains("formula-fn__end");
/** Плашка функции, у которой стёрли имя: её «)» тоже уходит, аргументы остаются. */
const isHeadless = (n: Node) =>
  n instanceof HTMLElement && n.classList.contains("formula-fn") && ![...n.children].some((k) => k.classList.contains("formula-fn__name"));

const nodeText = (n: Node): string =>
  n instanceof HTMLElement && n.dataset.ref
    ? n.dataset.ref
    : n.nodeType === Node.TEXT_NODE
      ? withoutSpots(n.nodeValue ?? "")
      : [...n.childNodes].filter((k) => !(isHeadless(n) && isCallEnd(k))).map(nodeText).join("");

/** Место в тексте узла после `left` видимых знаков (невидимые места для курсора не считаются). */
function rawOffset(value: string, left: number): number {
  let i = 0;
  for (let seen = 0; i < value.length && seen < left; i++) if (value[i] !== CARET_SPOT) seen++;
  return i;
}

/** Курсор на `at`-й знак формулы; внутрь таблетки нельзя — за неё. В плашку функции —
 *  только между её краями: курсор сразу за «)» стоит снаружи, за плашкой. */
function placeCaret(el: HTMLElement, at: number) {
  const sel = window.getSelection();
  if (!sel) return;
  const range = document.createRange();
  let left = at;
  const put = (parent: Node): boolean => {
    for (const n of parent.childNodes) {
      const len = nodeText(n).length;
      if (n.nodeType === Node.TEXT_NODE) {
        if (left <= len) {
          range.setStart(n, rawOffset(n.nodeValue ?? "", left));
          return true;
        }
      } else if (n instanceof HTMLElement && !n.dataset.ref) {
        const open = ![...n.children].some(isCallEnd);
        if (left < len || (left === len && open)) return put(n);
      } else if (left < len) {
        // У таблетки всегда есть текст за ней: курсор сразу за таблеткой — в начале того текста.
        if (left === 0) range.setStartBefore(n);
        else range.setStartAfter(n);
        return true;
      }
      left -= len;
    }
    return false;
  };
  if (!put(el)) {
    range.selectNodeContents(el);
    range.collapse(false);
  }
  range.collapse(true);
  sel.removeAllRanges();
  sel.addRange(range);
}
