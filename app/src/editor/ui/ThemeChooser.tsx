// Лист «Изменить тему…», как у Keynote 14.5 (замер 05.12): над документом по центру окна,
// выбор темы — общий с окном новой презентации (ThemeBrowser). Размер сразу показывает размер
// презентации; внизу «Сохранить изменения стиля» — включено при каждом открытии, снятое
// сбрасывает оформление текста заполнителей. Выбор — «Выбрать» или двойным щелчком;
// Esc и «Отменить» закрывают лист.
import { useState } from "react";

import { useDocument } from "../../core/store";
import { useEditor } from "../editorState";

import type { Size } from "../../bindings/Size";
import { editorApi } from "../editorApi";
import { useEscapeKey } from "./Popover";
import { ThemeBrowser } from "./ThemeBrowser";

export { MY_THEMES, ThemeGrid, type ThemeTile } from "./ThemeBrowser";

/** Широкий ли слайд: «Широкие (16:9)» в списке размера, иначе «Стандартные (4:3)». */
const isWide = (size: Size) => size.width / size.height > 1.5;

export function ThemeChooser({ current, size, onClose }: { current: string; size: Size; onClose: () => void }) {
  const [wide, setWide] = useState(isWide(size));
  const [keepStyleChanges, setKeepStyleChanges] = useState(true);
  useEscapeKey(onClose);
  const choose = (id: string) => {
    onClose();
    const doc = useDocument.getState().doc;
    const resized = wide !== isWide(size);
    if (!doc || (id === current && !resized && keepStyleChanges)) return;
    // Как у Keynote 14.5: после смены темы выделение снято, инспектор показывает слайд.
    useEditor.setState({ selectedObjects: [], editing: null, activeCell: null });
    void editorApi.changeTheme(doc, id, { keepStyleChanges, wide: resized ? wide : null });
  };
  return (
    <div className="layout-dialog__backdrop" onPointerDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="theme-sheet" role="dialog" aria-modal="true" aria-label="Выбрать тему">
        <ThemeBrowser
          variant="sheet"
          className="new-theme theme-sheet__browser"
          wide={wide}
          onWide={setWide}
          barStart={
            <label className="theme-sheet__keep">
              <input type="checkbox" checked={keepStyleChanges} onChange={(e) => setKeepStyleChanges(e.target.checked)} />
              Сохранить изменения стиля
            </label>
          }
          submitLabel="Выбрать"
          onCancel={onClose}
          onChoose={choose}
        />
      </div>
    </div>
  );
}

/** Место листа «Изменить тему…» в окне редактора: открывают его меню и инспектор. */
export function ThemeChooserHost() {
  const open = useEditor((s) => s.themeChooserOpen);
  const presentation = useDocument((s) => s.presentation);
  if (!open || !presentation) return null;
  return <ThemeChooser current={presentation.theme.id} size={presentation.slideSize} onClose={() => useEditor.getState().set({ themeChooserOpen: false })} />;
}
