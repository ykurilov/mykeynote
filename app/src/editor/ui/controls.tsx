// Поля инспектора в виде Keynote. Число применяется по Enter, потере фокуса,
// стрелкам клавиатуры и кнопкам-стрелкам; цвет — на лету, и вся серия правок
// цвета — один шаг отмены.
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type MouseEvent as ReactMouseEvent, type PointerEvent as ReactPointerEvent, type ReactNode } from "react";
import { createPortal } from "react-dom";

import { seal } from "../actions";
import { attachColorPanel } from "../colorPanel";
import { colorPanelPlace, PALETTE, paletteIndex, palettePlacement } from "../logic/colorPalette";
import { popoverArea } from "./popoverWindow";
import { Popover } from "./Popover";
import { docColorCss } from "../logic/docColor";

/** Какие сворачиваемые разделы закрыты или открыты вручную: Keynote помнит это, пока открыто окно. */
const collapsedSections = new Set<string>();
const openedSections = new Set<string>();

/** Раздел инспектора: линия снизу, заголовок 13 жирным. Сворачиваемый —
 *  с треугольником слева от заголовка, как «Заливка» и «Интервалы» в Keynote. */
export function Section({
  title,
  aside,
  children,
  collapsible,
  startCollapsed,
  openWhen,
  className,
}: {
  /** Свой класс раздела — для отступов, которые у Keynote в этом месте другие. */
  className?: string;
  title?: string;
  aside?: ReactNode;
  children?: ReactNode;
  collapsible?: boolean;
  /** Раздел, который Keynote показывает свёрнутым, пока его не откроют («Столбцы»). */
  startCollapsed?: boolean;
  /** Раскрыть, когда в разделе появилось что показать (как «Заливка» ячейки с картинкой у Keynote). */
  openWhen?: boolean;
}) {
  const [collapsed, setCollapsed] = useState(
    () => !openWhen && !!title && (collapsedSections.has(title) || (!!startCollapsed && !openedSections.has(title))),
  );
  useEffect(() => {
    if (!openWhen) return;
    setCollapsed(false);
    // Keynote помнит раскрытый раздел и дальше: «Заливка», открытая картинкой, остаётся открытой.
    if (title) {
      collapsedSections.delete(title);
      openedSections.add(title);
    }
  }, [openWhen, title]);
  const toggle = () => {
    if (!title) return;
    if (collapsed) {
      collapsedSections.delete(title);
      openedSections.add(title);
    } else {
      collapsedSections.add(title);
      openedSections.delete(title);
    }
    setCollapsed(!collapsed);
  };
  const open = !collapsible || !collapsed;
  return (
    <section className={`insp-section ${className ?? ""} ${collapsible ? "insp-section--collapsible" : ""} ${open ? "" : "insp-section--collapsed"}`}>
      {title ? (
        <div className="insp-section__head">
          {collapsible ? (
            <button className="insp-disclosure" aria-expanded={open} aria-label={`${open ? "Свернуть" : "Развернуть"} «${title}»`} onMouseDown={(e) => e.preventDefault()} onClick={toggle}>
              <svg width="9" height="9" viewBox="0 0 9 9" aria-hidden>
                <path d="M1.5 3 4.5 6l3-3" fill="none" stroke="currentColor" strokeWidth="1.25" strokeLinecap="round" strokeLinejoin="round" />
              </svg>
            </button>
          ) : null}
          <h3 className="insp-section__title" onClick={collapsible ? toggle : undefined}>
            {title}
          </h3>
          {aside}
        </div>
      ) : null}
      {open ? children : null}
    </section>
  );
}

/** Строка: подпись слева, элементы справа. */
export function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="insp-row">
      <span className="insp-row__label">{label}</span>
      <div className="insp-row__control">{children}</div>
    </div>
  );
}

/** Поле с подписью под ним, как «Ширина» и «Высота» в Keynote. */
export function Captioned({ caption, children }: { caption: string; children: ReactNode }) {
  return (
    <div className="captioned">
      {children}
      <span className="captioned__caption">{caption}</span>
    </div>
  );
}

const showNumber = (v: number) => String(Math.round(v * 100) / 100).replace(".", ",");

export function NumberField({
  value,
  onCommit,
  min,
  max,
  step = 1,
  suffix,
  label,
  disabled,
  width,
  mixedHint,
  autoText,
  decimals,
  onClear,
  stepper = true,
  shownAs,
  readAs,
}: {
  value: number | "mixed";
  /** Своя запись числа, как «Начать с:» Keynote у римских: «III». */
  shownAs?: (v: number) => string;
  /** Обратно из своей записи; undefined — не разобрать. */
  readAs?: (raw: string) => number | undefined;
  /** Без стрелок справа — как поле угла у простого градиента Keynote или «Диапазон» погрешностей. */
  stepper?: boolean;
  /** Сколько знаков после запятой показывать всегда, как Keynote: «0,50 с», «5,0 с». */
  decimals?: number;
  /** У нескольких объектов с разными значениями Keynote показывает значение первого серым курсивом. */
  mixedHint?: number;
  /** Подсказка пустого поля словом, как Keynote: «Авто» у «Макс.», «Мин.», «Десятичные знаки». */
  autoText?: string;
  onCommit: (v: number) => void;
  /** Пустое поле — «авто» (Keynote: «Мин.» и «Макс.» оси); без него пустое поле возвращает значение. */
  onClear?: () => void;
  min?: number;
  max?: number;
  step?: number;
  suffix?: string;
  label: string;
  disabled?: boolean;
  width?: number;
}) {
  const show = (v: number) => (shownAs ? shownAs(v) : decimals === undefined ? showNumber(v) : v.toFixed(decimals).replace(".", ","));
  const withSuffix = (n: string) => (suffix ? (suffix === "°" ? `${n}°` : `${n} ${suffix}`) : n);
  const shown = value === "mixed" ? "" : withSuffix(show(value));
  const [text, setText] = useState(shown);
  useEffect(() => setText(shown), [shown]);
  // После Return запись выделена целиком, как у Keynote (кадры k92), — и после того, как поле перепишет число.
  const input = useRef<HTMLInputElement>(null);
  const selectAll = useRef(false);
  useLayoutEffect(() => {
    if (selectAll.current && document.activeElement === input.current) input.current?.select();
  }, [text]);
  const clamp = (v: number) => Math.min(max ?? Infinity, Math.max(min ?? -Infinity, v));
  const commit = (raw: string) => {
    // Запись не тронута — значение не трогаем: «42,33 см» обратно в пункты — не ровно 1200.
    if (value !== "mixed" && raw === shown) return;
    const v = readAs ? (readAs(raw) ?? NaN) : Number(raw.replace(",", ".").replace(/[^\d.-]/g, ""));
    if (raw.trim() === "" && onClear) {
      if (value !== "mixed") onClear();
      return setText("");
    }
    if (raw.trim() === "" || !Number.isFinite(v)) return setText(shown);
    settle(v);
  };
  const settle = (v: number) => {
    const next = clamp(v);
    setText(withSuffix(show(next)));
    if (value === "mixed" || next !== value) onCommit(next);
  };
  // Шаг — по самому числу, мимо readAs: запись поля бывает в других единицах (см, дюймы), а шаг — в единицах модели.
  const stepFrom = (base: number, dir: 1 | -1, big = false) => {
    const next = clamp(Math.round((base + dir * step * (big ? 10 : 1)) * 100) / 100);
    settle(next);
    return next;
  };
  const stepBy = (dir: 1 | -1, big = false) => stepFrom(value === "mixed" ? (mixedHint ?? 0) : value, dir, big);
  // Кнопка со стрелкой, как у Keynote (замеры k91, k92): шаг сразу; держишь — повторы в 0,6 с, 0,7 с, 0,8 с…
  // от нажатия, включая миг отпускания (1 с — +6). Счёт по меткам времени событий нажатия и отпускания,
  // а не по таймерам и не по мигу, когда событие дошло до страницы: опоздавшее догоняется при отпускании.
  // Миг события по его метке; без метки или с меткой из будущего — сейчас.
  const eventTime = (e: ReactPointerEvent) => Math.min(Number.isFinite(e.nativeEvent.timeStamp) ? e.nativeEvent.timeStamp : Infinity, performance.now());
  const repeat = useRef<{ timer: ReturnType<typeof setTimeout>; catchUp: (at: number) => void } | null>(null);
  const stopRepeat = () => {
    if (repeat.current) clearTimeout(repeat.current.timer);
    repeat.current = null;
  };
  useEffect(() => stopRepeat, []);
  const press = (dir: 1 | -1) => (e: ReactPointerEvent) => {
    if (e.button !== 0) return;
    stopRepeat();
    // Поле в фокусе — новое число выделено целиком, как у Keynote (кадры k92).
    selectAll.current = document.activeElement === input.current;
    let at = stepBy(dir);
    let done = 0;
    const start = eventTime(e);
    const catchUp = (now: number) => {
      const held = now - start;
      const due = held < 600 ? 0 : Math.floor((held - 600) / 100) + 1;
      for (; done < due; done++) at = stepFrom(at, dir);
    };
    const schedule = () => {
      const delay = Math.max(0, start + 600 + 100 * done - performance.now());
      repeat.current = { timer: setTimeout(() => (catchUp(performance.now()), schedule()), delay), catchUp };
    };
    schedule();
  };
  const release = (e: ReactPointerEvent) => {
    repeat.current?.catchUp(eventTime(e));
    stopRepeat();
  };
  const stepButton = (dir: 1 | -1) => ({
    tabIndex: -1,
    disabled,
    onMouseDown: (e: ReactMouseEvent) => e.preventDefault(),
    onPointerDown: press(dir),
    onPointerUp: release,
    onPointerLeave: stopRepeat,
    onPointerCancel: stopRepeat,
    // Нажатие без указателя (клавиатура, доступность) — один шаг.
    onClick: (e: ReactMouseEvent) => e.detail === 0 && stepBy(dir),
  });
  return (
    <span className={`num-field ${stepper ? "" : "num-field--bare"}`} style={width ? { width } : undefined}>
      <input
        ref={input}
        aria-label={label}
        value={text}
        className={value === "mixed" && mixedHint !== undefined ? "num-field__hint" : undefined}
        placeholder={value === "mixed" ? (autoText ?? (mixedHint !== undefined ? withSuffix(show(mixedHint)) : undefined)) : undefined}
        disabled={disabled}
        inputMode="decimal"
        onChange={(e) => ((selectAll.current = false), setText(e.target.value))}
        onBlur={(e) => ((selectAll.current = false), commit(e.target.value))}
        onKeyDown={(e) => {
          e.stopPropagation();
          if (e.key === "Enter") {
            // Return только применяет число: в поле текста на слайде он не попадает.
            e.preventDefault();
            commit(e.currentTarget.value);
            e.currentTarget.select();
            selectAll.current = true;
          }
          if (e.key === "Escape") setText(shown);
          if (e.key === "ArrowUp" || e.key === "ArrowDown") {
            e.preventDefault();
            stepBy(e.key === "ArrowUp" ? 1 : -1, e.shiftKey);
          }
        }}
      />
      {stepper ? (
        <span className="stepper" aria-hidden>
          <button {...stepButton(1)}>
            <svg width="7" height="4" viewBox="0 0 7 4"><path d="M.5 3.5 3.5.7l3 2.8" fill="none" stroke="currentColor" strokeWidth="1.1" /></svg>
          </button>
          <button {...stepButton(-1)}>
            <svg width="7" height="4" viewBox="0 0 7 4"><path d="M.5.5l3 2.8 3-2.8" fill="none" stroke="currentColor" strokeWidth="1.1" /></svg>
          </button>
        </span>
      ) : null}
    </span>
  );
}

/** Поле со списком, как «Тип пункта» Keynote: текст вводится руками, синяя стрелка открывает готовые значения. */
export function ComboField({ value, options, onCommit, label, width }: { value: string | "mixed"; options: string[]; onCommit: (v: string) => void; label: string; width?: number }) {
  const shown = value === "mixed" ? "" : value;
  const [text, setText] = useState(shown);
  useEffect(() => setText(shown), [shown]);
  const commit = (raw: string) => {
    const v = raw.trim();
    if (v === "") return setText(shown);
    if (v !== value) onCommit(v);
  };
  return (
    <span className="combo-field" style={width ? { width } : undefined}>
      <input
        aria-label={label}
        value={text}
        onChange={(e) => setText(e.target.value)}
        onBlur={(e) => commit(e.target.value)}
        onKeyDown={(e) => {
          e.stopPropagation();
          if (e.key === "Enter") {
            e.preventDefault();
            commit((e.target as HTMLInputElement).value);
          }
          if (e.key === "Escape") setText(shown);
        }}
      />
      <span className="combo-field__button">
        <select aria-label={`${label}: список`} value="" onChange={(e) => e.target.value && commit(e.target.value)}>
          <option value="" disabled hidden />
          {options.map((o) => (
            <option key={o} value={o}>{o}</option>
          ))}
        </select>
        <span className="combo-field__arrow" aria-hidden>{pulldownArrow}</span>
      </span>
    </span>
  );
}

/** Цвет, как у Keynote: образец открывает табличку цветов, кружок — системную панель «Цвета». */
/** `panelTitle` — заголовок панели «Цвета», как у Keynote: у колодца заливки это название заливки. */
/** Прозрачность цвета «#rrggbbaa» (у «#rrggbb» — 1). */
const alphaOf = (value: string) => (value.length === 9 ? parseInt(value.slice(7), 16) / 255 : 1);
export function ColorWell({ value, onChange, label, panelTitle, disabled }: { value: string | "mixed"; onChange: (hex: string) => void; label: string; panelTitle?: string; disabled?: boolean }) {
  const hex = value === "mixed" ? "#888888" : value.slice(0, 7);
  const [palette, setPalette] = useState<ReturnType<typeof palettePlacement> | null>(null);
  const well = useRef<HTMLSpanElement>(null);
  // Ещё не закрывалась: первый щелчок открывает табличку и в первые 300 мс после загрузки страницы.
  const closedAt = useRef(-Infinity);
  const pick = useRef(onChange);
  pick.current = onChange;
  const detach = useRef<(() => void) | null>(null);
  const [panelOpen, setPanelOpen] = useState(false);
  const endPanel = useCallback(() => setPanelOpen(false), []);
  useEffect(() => () => detach.current?.(), []);
  const closePalette = useCallback(() => {
    closedAt.current = performance.now();
    setPalette(null);
  }, []);
  const togglePalette = () => {
    // Щелчок по образцу при открытой табличке закрывает её (щелчок мимо уже закрыл).
    if (palette || performance.now() - closedAt.current < 300 || !well.current) return;
    const area = popoverArea();
    setPalette(palettePlacement(well.current.getBoundingClientRect(), area.right, area.left));
  };
  const choose = (c: string) => {
    onChange(c);
    void seal();
    closePalette();
  };
  const openPanel = () => {
    detach.current?.();
    const rect = well.current?.getBoundingClientRect();
    const inspector = well.current?.closest(".inspector")?.getBoundingClientRect();
    const place = rect && inspector ? colorPanelPlace(rect, inspector.left) : undefined;
    detach.current = attachColorPanel(value === "mixed" ? hex : value, (c) => pick.current(c), place, panelTitle, endPanel);
    setPanelOpen(true);
  };
  const current = value === "mixed" ? null : paletteIndex(value);
  return (
    <span ref={well} className={`color-well ${value === "mixed" ? "color-well--mixed" : ""}`} title={label}>
      <button type="button" className="color-well__swatch" aria-label={label} aria-expanded={!!palette} disabled={disabled} onClick={togglePalette}>
        <span style={{ background: value !== "mixed" && alphaOf(value) < 1 ? `linear-gradient(to bottom right, ${docColorCss(hex)} 50%, ${docColorCss(value)} 50%)` : docColorCss(hex) }} />
      </button>
      <button type="button" className="color-well__wheel" aria-label={`${label}: окно «Цвета»`} aria-pressed={panelOpen} disabled={disabled} onClick={openPanel} />
      {palette &&
        createPortal(
          <Popover onClose={closePalette} className="color-palette" style={{ left: palette.left, top: palette.top, ["--arrow-x" as string]: `${palette.arrowX}px` }}>
            <div className="color-palette__grid" role="listbox" aria-label={label}>
              {PALETTE.map((row, r) =>
                row.map((c, i) => (
                  <button
                    key={c}
                    type="button"
                    role="option"
                    aria-selected={current?.[0] === r && current[1] === i}
                    aria-label={c}
                    className="color-palette__cell"
                    style={{ background: docColorCss(c), gridRow: r + 1, gridColumn: i + 1 }}
                    onClick={() => choose(c)}
                  />
                )),
              )}
            </div>
          </Popover>,
          document.body,
        )}
    </span>
  );
}

/** Сегменты: белая полоса, выбранный — синий (выравнивание, B I U S). */
export function Segmented<T extends string>({
  value,
  options,
  onChange,
  label,
  wide,
  plain,
}: {
  value: T | "mixed";
  options: { value: T; label: string; icon?: ReactNode; disabled?: boolean }[];
  onChange: (v: T) => void;
  label: string;
  wide?: boolean;
  plain?: boolean;
}) {
  return (
    <div className={`segmented ${wide ? "segmented--wide" : ""} ${plain ? "segmented--plain" : ""}`} role="radiogroup" aria-label={label}>
      {options.map((o) => (
        <button
          key={o.value}
          role="radio"
          aria-checked={value === o.value}
          disabled={o.disabled}
          title={o.label}
          className={`segmented__item ${value === o.value ? "segmented__item--on" : ""}`}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => onChange(o.value)}
        >
          {o.icon ?? o.label}
        </button>
      ))}
    </div>
  );
}

/** Ряд независимых переключателей в одной полосе (Ж К Ч З).
 *  `ariaLabel` — имя для чтения с экрана, когда подсказка (`label`) не говорит, что кнопка делает. */
export function ToggleGroup({ items, label, wide }: { items: { on: boolean | "mixed"; onChange: (v: boolean) => void; label: string; ariaLabel?: string; icon: ReactNode; disabled?: boolean }[]; label: string; wide?: boolean }) {
  return (
    <div className={`segmented ${wide ? "segmented--wide" : ""}`} role="group" aria-label={label}>
      {items.map((t) => (
        <button
          key={t.label}
          aria-pressed={t.on === true}
          aria-label={t.ariaLabel ?? t.label}
          title={t.label}
          disabled={t.disabled}
          className={`segmented__item ${t.on === true ? "segmented__item--on" : ""}`}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => t.onChange(t.on !== true)}
        >
          {t.icon}
        </button>
      ))}
    </div>
  );
}

/** Вид всплывающего списка, как у кнопок macOS в Keynote:
 *  popup — значение и синяя кнопка с двумя стрелками («Без заливки»);
 *  pulldown — синяя кнопка с одной стрелкой вниз («Выровнять»);
 *  plain — без синей кнопки, простая стрелка вниз («Стили символов»).
 *  Неактивный список любого вида — бледный, стрелка простая и серая. */
export type SelectKind = "popup" | "pulldown" | "plain";

export const popupArrows = (
  <svg width="9" height="12" viewBox="0 0 9 12">
    <path d="M1.5 4.5 4.5 1.5l3 3M1.5 7.5l3 3 3-3" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
  </svg>
);
export const pulldownArrow = (
  <svg width="9" height="6" viewBox="0 0 9 6">
    <path d="M1.5 1.5l3 3 3-3" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
  </svg>
);

/** Всплывающий список: плашка со значением и кнопкой-стрелкой справа. */
export function Select<T extends string>({
  value,
  options,
  onChange,
  label,
  width,
  kind = "popup",
  disabled,
  placeholder,
  mixedLabel,
  face,
}: {
  value: T | "mixed";
  /** icon — значок пункта (стрелка направления): виден рядом со словом, диктор читает только слово. */
  options: { value: T; label: string; icon?: string; disabled?: boolean }[];
  onChange: (v: T) => void;
  label: string;
  width?: number | string;
  kind?: SelectKind;
  disabled?: boolean;
  /** Что показать, если значения нет среди пунктов (например, «Нет»). */
  placeholder?: string;
  /** Подпись смешанного состояния, как в Keynote («Несколько направлений», «Несколько значений»). */
  mixedLabel?: string;
  /** Своё лицо кнопки вместо текста пункта (например, образец линии); список остаётся текстовым. */
  face?: ReactNode;
}) {
  const known = value !== "mixed" && options.some((o) => o.value === value);
  const chosen = known ? options.find((o) => o.value === value) : undefined;
  const withIcons = options.some((o) => o.icon);
  const mixedText = mixedLabel ?? "Несколько";
  if (!face && chosen?.icon)
    face = (
      <>
        <span className="popup__icon">{chosen.icon}</span>
        {chosen.label}
      </>
    );
  else if (!face && withIcons && value === "mixed") face = mixedText;
  return (
    <span className={`popup popup--${kind} ${disabled ? "popup--off" : ""} ${face ? "popup--face" : ""} ${withIcons ? "popup--icons" : ""}`} style={width !== undefined ? { width } : undefined}>
      {face ? <span className="popup__face" aria-hidden>{face}</span> : null}
      <select aria-label={label} value={known ? value : ""} disabled={disabled} onChange={(e) => onChange(e.target.value as T)}>
        {!known ? <option value="">{value === "mixed" ? mixedText : (placeholder ?? "")}</option> : null}
        {options.map((o) => (
          <option key={o.value} value={o.value} disabled={o.disabled} aria-label={o.icon ? o.label : undefined} data-icon={o.icon}>
            {o.icon ? `${o.icon}\u2003${o.label}` : o.label}
          </option>
        ))}
      </select>
      <span className="popup__arrows" aria-hidden>
        {kind === "popup" ? popupArrows : pulldownArrow}
      </span>
    </span>
  );
}

/** Подпись-меню со стрелками ⌃⌄, как «Цвет текста» в Keynote: щелчок открывает список. */
export function MenuLabel<T extends string>({
  value,
  options,
  onChange,
  label,
}: {
  value: T;
  options: readonly { value: T; label: string; disabled?: boolean }[];
  onChange: (v: T) => void;
  label: string;
}) {
  const current = options.find((o) => o.value === value);
  return (
    <span className="menu-label">
      <span className="menu-label__text">{current?.label ?? value}</span>
      <svg className="menu-label__arrows" width="7" height="10" viewBox="0 0 7 10" aria-hidden>
        <path d="M1 3.5 3.5 1 6 3.5M1 6.5 3.5 9 6 6.5" fill="none" stroke="currentColor" strokeWidth="1.2" strokeLinecap="round" strokeLinejoin="round" />
      </svg>
      <select aria-label={label} value={value} onChange={(e) => onChange(e.target.value as T)}>
        {options.map((o) => (
          <option key={o.value} value={o.value} disabled={o.disabled}>
            {o.label}
          </option>
        ))}
      </select>
    </span>
  );
}

/** Флажок macOS с подписью. */
export function Checkbox({ checked, onChange, children, disabled }: { checked: boolean | "mixed"; onChange: (v: boolean) => void; children: ReactNode; disabled?: boolean }) {
  return (
    <label className={`checkbox ${disabled ? "checkbox--off" : ""}`}>
      <input
        type="checkbox"
        checked={checked === true}
        ref={(el) => {
          if (el) el.indeterminate = checked === "mixed";
        }}
        disabled={disabled}
        onChange={(e) => onChange(e.target.checked)}
      />
      <span>{children}</span>
    </label>
  );
}

/** Переключатель macOS (radio) с подписью; `after` — поле справа от подписи, как «Начать с: [1]». */
export function Radio({ checked, onChange, children, after }: { checked: boolean; onChange: () => void; children: ReactNode; after?: ReactNode }) {
  return (
    <div className="radio-line">
      <label className="checkbox radio">
        <input type="radio" checked={checked} onChange={onChange} />
        <span>{children}</span>
      </label>
      {after}
    </div>
  );
}

/** Ползунок; `centered` — от середины (регулировки картинки): без цветной дорожки, ручка-риска, как в Keynote. */
export function Slider({ value, onChange, label, min = 0, max = 100, step, centered = false, disabled }: { value: number; onChange: (v: number, final: boolean) => void; label: string; min?: number; max?: number; step?: number; centered?: boolean; disabled?: boolean }) {
  return (
    <input
      type="range"
      className={centered ? "slider slider--centered" : "slider"}
      style={{ "--fill": `${((value - min) / (max - min || 1)) * 100}%` } as CSSProperties}
      aria-label={label}
      min={min}
      max={max}
      step={step}
      value={value}
      disabled={disabled}
      onChange={(e) => onChange(Number(e.target.value), false)}
      onPointerUp={(e) => onChange(Number((e.target as HTMLInputElement).value), true)}
      onKeyUp={(e) => onChange(Number((e.target as HTMLInputElement).value), true)}
    />
  );
}
