// Окно «Настроить панель инструментов…», как у Keynote: шторка под панелью со
// всеми объектами (стоящие в панели — бледные), набором по умолчанию, выбором
// «Показывать» и кнопкой «Готово». Перетаскивание — ./toolbarDrag.ts.
import { useEffect } from "react";

import "./toolbar-customize.css";

import { DEFAULT_TOOLBAR, isInToolbar, TOOLBAR_CATALOG, type ToolbarDisplay } from "../logic/toolbarSet";
import { saveToolbarSetup, setCustomizing, useToolbarSetup } from "../toolbarStore";
import { popupMenu, type MenuEntry } from "./Popover";
import { startToolbarDrag, useToolbarDrag } from "./toolbarDrag";
import { FlexArrows, PaletteFace } from "./toolbarFaces";

/** Шторка висит от нижнего края панели: её высота зависит от «Показывать» (toolbar-customize.css). */
const TOOLBAR_HEIGHT: Record<ToolbarDisplay, number> = { iconAndText: 70, icon: 56 };

const DISPLAY_LABELS: Record<ToolbarDisplay, string> = { iconAndText: "Значок и текст", icon: "Только значок" };

/** «Формат» в окне стоит одним объектом с «Анимацией» и «Документом», как у Keynote. */
const PALETTE = TOOLBAR_CATALOG.map((i) => i.id);

export function ToolbarCustomizer() {
  const { setup, customizing } = useToolbarSetup();
  const drag = useToolbarDrag((s) => s.drag);

  useEffect(() => {
    if (!customizing) return;
    const key = (e: KeyboardEvent) => {
      if (e.key === "Enter" || e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        setCustomizing(false);
      }
    };
    window.addEventListener("keydown", key, true);
    return () => window.removeEventListener("keydown", key, true);
  }, [customizing]);

  if (!customizing) return null;

  const displayMenu = (e: React.MouseEvent<HTMLButtonElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    const items: MenuEntry[] = (Object.keys(DISPLAY_LABELS) as ToolbarDisplay[]).map((d) => ({
      label: DISPLAY_LABELS[d],
      checked: setup.display === d,
      onSelect: () => saveToolbarSetup({ ...setup, display: d }),
    }));
    void popupMenu(items, r.left, r.top);
  };

  return (
    <>
      {/* Как у шторки macOS: окно под ней не отвечает, пока она открыта. */}
      <div className="tb-sheet-veil" style={{ top: TOOLBAR_HEIGHT[setup.display] }} />
      <div className="tb-sheet" style={{ top: TOOLBAR_HEIGHT[setup.display] }} role="dialog" aria-label="Настроить панель инструментов">
        <div className="tb-sheet__title">Перетяните нужные объекты в панель инструментов…</div>
        <div className="tb-sheet__palette">
          {PALETTE.map((id) => {
            const used = isInToolbar(setup.items, id);
            return (
              <div
                key={id}
                className={`tb-sheet__item ${id === "inspector" ? "tb-sheet__item--wide" : ""} ${id === "front" || id === "back" ? "tb-sheet__item--layer" : ""} ${used ? "tb-sheet__item--used" : ""}`}
                data-tb-item={id}
                onPointerDown={used ? undefined : (e) => startToolbarDrag(e, { kind: "palette", id }, DEFAULT_TOOLBAR.items)}
              >
                <PaletteFace id={id} />
              </div>
            );
          })}
        </div>
        <div className="tb-sheet__title tb-sheet__title--default">…или перетяните набор по умолчанию.</div>
        <div className="tb-sheet__default" onPointerDown={(e) => startToolbarDrag(e, { kind: "default" }, DEFAULT_TOOLBAR.items)}>
          {DEFAULT_TOOLBAR.items.map((id, i) =>
            id === "flexSpace" ? (
              <span key={i} className="tb-sheet__default-space">
                <span className="tb-face__space tb-face__space--flex">
                  <FlexArrows />
                </span>
                <span className="tb-face__label">Адаптивный пробел</span>
              </span>
            ) : (
              <PaletteFace key={i} id={id} />
            ),
          )}
        </div>
        <div className="tb-sheet__footer">
          <span className="tb-sheet__show">
            Показывать
            <button className="tb-sheet__popup" onClick={displayMenu}>
              {DISPLAY_LABELS[setup.display]}
              <span className="tb-sheet__popup-arrows">
                <svg width="8" height="11" viewBox="0 0 8 11" fill="none" stroke="currentColor" strokeWidth={1.4} strokeLinecap="round" strokeLinejoin="round" aria-hidden>
                  <path d="M1.5 4 4 1.5 6.5 4M1.5 7 4 9.5 6.5 7" />
                </svg>
              </span>
            </button>
          </span>
          <button className="push-btn push-btn--default tb-sheet__done" onClick={() => setCustomizing(false)}>
            Готово
          </button>
        </div>
      </div>
      {drag ? (
        <div className={drag.id === "default" ? "tb-ghost tb-ghost--set" : "tb-ghost"} style={{ left: drag.x - drag.grab.dx, top: drag.y - drag.grab.dy, width: drag.grab.width }}>
          {drag.id === "default" ? <span className="tb-ghost__set">Набор по умолчанию</span> : <PaletteFace id={drag.id} />}
        </div>
      ) : null}
    </>
  );
}
