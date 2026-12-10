// Режим «Редактировать макеты слайдов», как в Keynote: синяя полоса
// «Редактирование макета слайда: …» с кнопкой «Готово» под холстом,
// панель «Макет слайда» справа и окна удаления и переименования макета.
import { useEffect, useRef, useState } from "react";

import { SlideSvg } from "../../core/SlideSvg";
import { useDocument } from "../../core/store";
import { deleteLayout, exitLayoutEditing, renameLayout, setLayoutPlaceholder } from "../actions";
import { useEditor } from "../editorState";
import { defaultReplacement, deleteLayoutTitle, LAYOUT_PLACEHOLDERS, layoutSurface, slidesOnLayout, surfaceLayout } from "../logic/layouts";
import { Checkbox, Section } from "./controls";
import { Body, Heading, useSelection } from "./inspector/common";
import { SlideBackground } from "./inspector/SlideBackground";
import "./inspector/slide-animate-document.css";

/** Макет на холсте (в режиме макетов). */
function useCurrentLayout() {
  const { documentPresentation, currentSlide } = useDocument();
  const id = surfaceLayout(currentSlide);
  return documentPresentation?.theme.layouts.find((l) => l.id === id) ?? null;
}

export function LayoutBar() {
  const layout = useCurrentLayout();
  return (
    <div className="layout-bar" role="status">
      <span className="layout-bar__text">
        Редактирование макета слайда: <b>{layout?.name ?? ""}</b>
      </span>
      <button className="layout-bar__done" onClick={() => void exitLayoutEditing()}>
        Готово
      </button>
    </div>
  );
}

/** Формат, когда в режиме макетов ничего не выбрано. */
export function LayoutPanel() {
  const { presentation, slide } = useSelection();
  const layout = useCurrentLayout();
  if (!presentation || !slide || !layout) return null;
  const has = (kind: string) => layout.objects.some((o) => o.placeholder === kind);
  return (
    <>
      <Heading>Макет слайда</Heading>
      <Body>
        <Section title="Оформление">
          <div className="insp-checks">
            {LAYOUT_PLACEHOLDERS.map(({ kind, label }) => (
              <Checkbox key={kind} checked={has(kind)} onChange={(v) => void setLayoutPlaceholder(kind, v)}>
                {label}
              </Checkbox>
            ))}
            {/* В модели нет заполнителя для объектов (картинки, видео) — флажок есть, как в Keynote, но неактивен. */}
            <Checkbox checked={false} disabled onChange={() => undefined}>
              Заполнитель для объектов
            </Checkbox>
          </div>
        </Section>
        <Section>
          {/* Наслоения (объекты слайда поверх объектов макета) модель не хранит. */}
          <Checkbox checked={false} disabled onChange={() => undefined}>
            <b>Разрешить наслоения</b>
          </Checkbox>
          <p className="layout-panel__hint">Разрешить объектам на слайдах взаимодействовать с объектами на макетах слайдов.</p>
        </Section>
        <SlideBackground presentation={presentation} slide={slide} />
      </Body>
    </>
  );
}

/** Окна «Удалить макет» (с выбором замены) и «Переименовать». */
export function LayoutDialog() {
  const dialog = useEditor((s) => s.layoutDialog);
  const p = useDocument((s) => s.documentPresentation);
  const layout = p?.theme.layouts.find((l) => l.id === dialog?.layout) ?? null;
  if (!dialog || !p || !layout) return null;
  const close = () => useEditor.setState({ layoutDialog: null });
  return (
    <div className="layout-dialog__backdrop" onPointerDown={(e) => e.target === e.currentTarget && close()}>
      <div className={`layout-dialog layout-dialog--${dialog.kind}`} role="dialog" aria-modal="true" aria-label={dialog.kind === "delete" ? "Удалить макет" : "Переименовать макет"} onKeyDown={(e) => e.key === "Escape" && (e.stopPropagation(), close())}>
        {dialog.kind === "delete" ? (
          <DeleteForm layout={layout.id} name={layout.name} onClose={close} />
        ) : (
          <RenameForm layout={layout.id} name={layout.name} onClose={close} />
        )}
      </div>
    </div>
  );
}

/** Как в Keynote: «N слайдов используют этот макет слайда», замена — щелчком по миниатюре. */
function DeleteForm({ layout, name, onClose }: { layout: string; name: string; onClose: () => void }) {
  const p = useDocument((s) => s.documentPresentation)!;
  const svgs = useDocument((s) => s.svgs);
  const [replacement, setReplacement] = useState(defaultReplacement(p, layout) ?? "");
  const others = p.theme.layouts.filter((l) => l.id !== layout);
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        if (replacement) void deleteLayout(layout, replacement);
      }}
    >
      <div className="layout-dialog__head">
        <p className="layout-dialog__title">{deleteLayoutTitle(slidesOnLayout(p, layout))}</p>
        <p className="layout-dialog__subtitle">Выберите замену для макета «{name}».</p>
      </div>
      <div className="layout-dialog__choices" role="listbox" aria-label="Замена">
        {others.map((l) => (
          <button
            type="button"
            key={l.id}
            role="option"
            aria-selected={l.id === replacement}
            className={`layout-dialog__choice${l.id === replacement ? " layout-dialog__choice--selected" : ""}`}
            onClick={() => setReplacement(l.id)}
            onDoubleClick={() => void deleteLayout(layout, l.id)}
          >
            <SlideSvg svg={svgs[layoutSurface(l.id)]} className="layout-dialog__thumb" />
            <span>{l.name}</span>
          </button>
        ))}
      </div>
      <div className="layout-dialog__buttons">
        <button type="button" onClick={onClose}>
          Отменить
        </button>
        <button type="submit" className="layout-dialog__primary" autoFocus>
          Выбрать
        </button>
      </div>
    </form>
  );
}

function RenameForm({ layout, name, onClose }: { layout: string; name: string; onClose: () => void }) {
  const [value, setValue] = useState(name);
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => input.current?.select(), []);
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        onClose();
        void renameLayout(layout, value);
      }}
    >
      <label className="layout-dialog__field">
        <span>Имя макета</span>
        <input ref={input} value={value} onChange={(e) => setValue(e.target.value)} />
      </label>
      <div className="layout-dialog__buttons">
        <button type="button" onClick={onClose}>
          Отменить
        </button>
        <button type="submit" className="layout-dialog__primary" disabled={!value.trim()}>
          Готово
        </button>
      </div>
    </form>
  );
}
