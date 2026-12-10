// Панель инструментов — копия шапки Keynote: строка заголовка (28 точек)
// и ряд кнопок (42 точки). Набор и порядок кнопок — из настроек программы
// («Вид › Настроить панель инструментов…», editor/toolbarStore.ts); ширина кнопок
// набора по умолчанию и значки сняты с Keynote. В узком окне кнопки прячутся по
// очереди Keynote, справа — ».
import { invoke } from "@tauri-apps/api/core";
import { Fragment, useEffect, useRef, useState, type ReactNode } from "react";

import type { MenuId } from "../../core/menu";
import { useDocument } from "../../core/store";
import { startSlideshow, useBehindWindowedShow } from "../../show";
import { addComment, setCommentsHidden } from "../commentActions";
import { chartPalette } from "../logic/chart";
import { chartSubmenu, shapeSubmenu } from "./overflowSubmenus";
import { canComment } from "../logic/comments";
import { addSlide, insertChart, selectedObjects, insertLibraryShape, insertShape, insertTable, insertTextBox, insertUserShape, setSlidesLayout } from "../actions";
import { editorApi } from "../editorApi";
import { insertAnyMediaFromDialog, insertImageGallery, insertLiveVideo, openPhotosPicker, openRecordAudio, openWebVideoModal, runMediaMenuAction, type MediaButtonRect } from "../mediaActions";
import { useEditor, type InspectorTab } from "../editorState";
import { toggleAdjustWindow } from "../imageActions";
import { currentMenuState } from "../menuSync";
import { startPenDrawing } from "../penActions";
import { toggleGuides } from "../guideActions";
import { hiddenToolbarSlots, type ToolbarSlot } from "../logic/toolbarFit";
import { DEFAULT_TOOLBAR, guidesButtonLabel, playStartSlide, toolbarHint, toolbarLabel, type ToolbarDisplay, type ToolbarItemId } from "../logic/toolbarSet";
import { saveToolbarSetup, setCustomizing, useToolbarSetup } from "../toolbarStore";
import { ToolbarIcon } from "./Icons";
import { LayoutThumbnails } from "./LayoutThumbnails";
import { Popover, popupMenu, type MenuEntry } from "./Popover";
import { ShapePicker } from "./ShapePicker";
import { TableInsertPicker } from "./TableInsertPicker";
import { baseItems, startToolbarDrag, useToolbarDrag } from "./toolbarDrag";
import { toolbarIcon, toolbarItemWidth } from "./toolbarFaces";
import { ChartPicker } from "./inspector/ChartPicker";
import { useNavigatorView } from "../navigatorView";
import { saveLightTable, showNavigator, showSlideView, useLightTableOn } from "../lightTableView";
import { LIGHT_TABLE, lightTableScaleOf } from "../logic/lightTable";
import { setZoom, useZoom, ZOOM_STEPS } from "../zoom";

const percent = (scale: number) => `${Math.round(scale * 100)}\u00a0%`;

/** Насколько раздвигается ряд под несомую кнопку — по кадру Keynote. */
const DROP_GAP_WIDTH = 44;

function ToolButton({ icon, label, hint, width, onClick, active, disabled, buttonRef, iconShift }: { icon: ReactNode; label: string; hint?: string; width: number; onClick: (e: React.MouseEvent<HTMLButtonElement>) => void; active?: boolean; disabled?: boolean; buttonRef?: React.Ref<HTMLButtonElement>; iconShift?: number }) {
  const tab = iconShift !== undefined;
  return (
    <button ref={buttonRef} className={`tool${tab ? " tool--tab" : ""}${active ? " tool--active" : ""}`} style={tab ? { width, ["--icon-dx" as string]: `${iconShift}px` } : { width }} onClick={onClick} aria-pressed={active} disabled={disabled} title={hint}>
      <span className="tool__icon">{icon}</span>
      <span className="tool__label">{label}</span>
    </button>
  );
}

/** Состав и порядок пунктов меню кнопки «Медиа» — как у Keynote 14.5 (замер 03.12; «Музыка…» вынесена до замера Keynote). */
export function buildMediaMenuItems(layoutMode: boolean): MenuEntry[] {
  return [
    { label: "Фото или видео…", onSelect: () => void openPhotosPicker() },
    { label: "Галерея изображений", onSelect: () => void insertImageGallery(), disabled: layoutMode },
    { label: "Видео из интернета…", onSelect: () => openWebVideoModal(), disabled: layoutMode },
    { label: "Запись звука", onSelect: () => openRecordAudio(), disabled: layoutMode },
    { label: "Видеотрансляция", onSelect: () => void insertLiveVideo(), disabled: layoutMode },
    "separator",
    { label: "Выбрать…", onSelect: () => void insertAnyMediaFromDialog() },
  ];
}

/** Меню под кнопкой — в той же точке, где его открывает Keynote. */
function menuUnder(e: React.MouseEvent<HTMLElement>, items: MenuEntry[], dx = 3, dy = 23) {
  const r = e.currentTarget.getBoundingClientRect();
  void popupMenu(items, r.left + dx, r.top + dy);
}

type Open = "slide" | "layouts" | "shape" | "table" | "chart" | null;

/** Кнопка » Keynote — 23 пт; вместе с зазором она забирает у ряда 26 пт (замер порогов). */
const OVERFLOW_WIDTH = 23;
const OVERFLOW_RESERVE = 26;
/** Меню » у Keynote — правее кнопки на 20 пт и выше нашего прежнего на 16 (замер s24c по первому пункту). */
const OVERFLOW_MENU_DX = 20;
const OVERFLOW_MENU_DY = 7;
/**
 * Справа от «Документа» у Keynote 5 пт до края окна, а ряд начинается в 139 пт от левого края.
 * Наш ряд начинается в 137 пт (навигатор 140 с заходом на 3), поэтому справа берём 7:
 * кнопкам остаётся окно − 144 пт, как у Keynote (замер s24: «Фигура» видна при 811, уходит при 810).
 */
const ROW_RIGHT_MARGIN = 7;
/** Пробел постоянной ширины. */
const SPACE_WIDTH = 32;
/** «Формат», «Анимация», «Документ» по замеру Keynote. */
const INSPECTOR_WIDTH = 66 + 65 + 65;

/**
 * Очередь на скрытие кнопок набора по умолчанию (замер окна от 1440 до 600 пт:
 * Комментарий 1040, Масштаб 980, Доступ 910, Медиа 860, Фигура 810, Текст 750,
 * Диаграмма 700, Таблица 630). Добавленные сверх набора кнопки уходят раньше них,
 * правые первыми. Не прячутся пробелы и «Формат».
 */
const DEFAULT_RANK: Partial<Record<ToolbarItemId, number>> = { comment: 1, zoom: 2, share: 3, media: 4, shape: 5, text: 6, chart: 7, table: 8, play: 9, addSlide: 10, view: 11 };

/** Кнопки, которые запускают пункт меню: доступность — как у пункта. */
const MENU_BUTTONS: Partial<Record<ToolbarItemId, MenuId>> = {
  rehearse: "play.rehearse",
  skip: "slide.skip",
  record: "play.record",
  forward: "arrange.forward",
  backward: "arrange.backward",
  front: "arrange.front",
  back: "arrange.back",
  flipH: "arrange.flipH",
  flipV: "arrange.flipV",
  group: "arrange.group",
  ungroup: "arrange.ungroup",
  fontBigger: "format.fontBigger",
  fontSmaller: "format.fontSmaller",
  superscript: "format.baseline.super",
  subscript: "format.baseline.sub",
  outdent: "format.indentLess",
  indent: "format.indentMore",
  copyStyle: "format.copyStyle",
  removeBackground: "format.removeBackground",
  pasteStyle: "format.pasteStyle",
  lock: "arrange.lock",
  unlock: "arrange.unlock",
  fonts: "format.showFonts",
  colors: "view.showColors",
  find: "edit.find",
  print: "file.print",
};

/** Кнопки Keynote, для которых у нас ещё нет функции: серые. Задачи — список отличий от Keynote. */
export const NOT_YET: readonly ToolbarItemId[] = ["share", "objectList", "connect", "mask", "link"];

/** Ряд кнопок: ширина каждой и очередь на скрытие; id места — его номер в ряду. */
export function toolbarSlots(items: readonly ToolbarItemId[], display: ToolbarDisplay, zoomWidth: number, guidesHidden = false): ToolbarSlot[] {
  return items.map((id, i): ToolbarSlot => {
    const slot = String(i);
    if (id === "flexSpace") return { id: slot, width: 0 };
    if (id === "space") return { id: slot, width: SPACE_WIDTH };
    if (id === "inspector") return { id: slot, width: display === "iconAndText" ? INSPECTOR_WIDTH : 3 * toolbarItemWidth(id, display) };
    const width = id === "zoom" && display === "iconAndText" ? zoomWidth : id === "guides" ? toolbarItemWidth(id, display, guidesButtonLabel(guidesHidden)) : toolbarItemWidth(id, display);
    return { id: slot, width, hideRank: DEFAULT_RANK[id] ?? -i };
  });
}

/** Ширина ряда кнопок; 0 — ещё не измерена (тогда ничего не прячем). */
function useWidth(ref: React.RefObject<HTMLElement | null>): number {
  const [width, setWidth] = useState(0);
  useEffect(() => {
    const el = ref.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(() => setWidth(el.clientWidth));
    ro.observe(el);
    setWidth(el.clientWidth);
    return () => ro.disconnect();
  }, [ref]);
  return width;
}

export function Toolbar() {
  const { doc, presentation, currentSlide, layoutMode } = useDocument();
  const hideComments = useDocument((s) => s.documentPresentation?.view.commentsHidden ?? false);
  const guidesHidden = useDocument((s) => s.documentPresentation?.view.guidesHidden ?? false);
  const guidesLabel = guidesButtonLabel(guidesHidden);
  const { viewZoom, inspector, set, toolbarHidden } = useEditor();
  const { setup, customizing } = useToolbarSetup();
  const drag = useToolbarDrag((s) => s.drag);
  const zoom = useZoom();
  const navigator = useNavigatorView();
  const lightTable = useLightTableOn();
  const lightTableScale = useDocument((s) => lightTableScaleOf(s.documentPresentation?.view));
  const navigatorVisible = !navigator.hidden;
  const behindShow = useBehindWindowedShow();
  const [open, setOpen] = useState<Open>(null);
  const zoomRef = useRef<HTMLSpanElement>(null);
  const close = () => setOpen(null);
  const toggle = (o: Open) => () => setOpen((cur) => (cur === o ? null : o));
  const tab = (t: InspectorTab) => () => set({ inspector: inspector === t ? null : t });
  const noDoc = !presentation;
  // Как у Keynote: на световом столе вставлять некуда — кнопки вставки бледные.
  const noInsert = noDoc || lightTable;
  const display = setup.display;

  // Пока тащат кнопку из ряда, её место пусто; над рядом — место под неё.
  const items = baseItems(setup.items, drag);
  const dropAt = drag && drag.id !== "default" ? drag.at : null;
  const commentOpen = useEditor((s) => s.openComment !== null);
  const recordAudioOpen = useEditor((s) => s.recordAudioOpen);

  const rowRef = useRef<HTMLDivElement>(null);
  const rowWidth = useWidth(rowRef);
  const zoomWidth = Math.round((lightTable ? lightTableScale : viewZoom) * 100) >= 100 ? 73 : 66;
  const hiddenSlots = rowWidth > 0 && !customizing ? hiddenToolbarSlots(toolbarSlots(items, display, zoomWidth, guidesHidden), rowWidth - ROW_RIGHT_MARGIN, OVERFLOW_RESERVE) : [];
  const hidden = hiddenSlots.map((slot) => items[Number(slot)]);
  const enabled = items.some((id) => MENU_BUTTONS[id]) ? currentMenuState().enabled : {};
  const menuOn = (id: ToolbarItemId) => {
    const menu = MENU_BUTTONS[id];
    return menu !== undefined && !noDoc && enabled[menu] !== false;
  };
  const runMenu = (id: ToolbarItemId) => () => void invoke("window_menu_run", { id: MENU_BUTTONS[id] }).catch((e) => console.error(e));

  const viewItems = (): MenuEntry[] => [
    { label: "Навигатор", checked: !lightTable && navigatorVisible, onSelect: () => void showNavigator() },
    { label: "Только слайд", checked: !lightTable && !navigatorVisible, onSelect: () => void showSlideView(true) },
    { label: "Световой стол", checked: lightTable, onSelect: () => void saveLightTable({ on: true }), disabled: noDoc },
    "separator",
    { label: inspector ? "Скрыть инспектор" : "Показать инспектор", onSelect: () => set({ inspector: inspector ? null : "format" }) },
    { label: hideComments ? "Показать комментарии" : "Скрыть комментарии", onSelect: () => void setCommentsHidden(!hideComments), disabled: noDoc },
  ];
  // На световом столе «Масштаб» — размер миниатюр (50–200 %), как у Keynote.
  const zoomItems = (): MenuEntry[] => lightTable ? ZOOM_STEPS.filter((z) => z >= LIGHT_TABLE.scaleMin && z <= LIGHT_TABLE.scaleMax).map((z): MenuEntry => ({ label: percent(z), checked: Math.abs(lightTableScale - z) < 1e-6, onSelect: () => void saveLightTable({ scale: z }) })) : [
    ...ZOOM_STEPS.map((z): MenuEntry => ({ label: percent(z), checked: zoom === z, onSelect: () => void setZoom(z) })),
    "separator",
    { label: "По размеру окна", checked: zoom === "fit", onSelect: () => void setZoom("fit") },
  ];
  const mediaItems = (): MenuEntry[] => buildMediaMenuItems(layoutMode);
  const play = (e?: { altKey: boolean }) => void startSlideshow(playStartSlide(e?.altKey ?? false, currentSlide, presentation?.slides[0]?.id));
  const playInWindow = () => void startSlideshow(currentSlide ?? undefined, undefined, undefined, true);

  const viewMenu = (e: React.MouseEvent<HTMLButtonElement>) => menuUnder(e, viewItems());
  const zoomMenu = () => {
    const r = zoomRef.current!.getBoundingClientRect();
    void popupMenu(zoomItems(), r.left, r.bottom + 4);
  };
  const mediaMenu = (e: React.MouseEvent<HTMLButtonElement>) => {
    if (!("__TAURI_INTERNALS__" in window)) {
      menuUnder(e, mediaItems());
      return;
    }
    const r = e.currentTarget.getBoundingClientRect();
    const rect: MediaButtonRect = { x: r.left, y: r.top, width: r.width, height: r.height };
    void invoke<string | null>("window_media_menu", { rect, layoutMode })
      .then((action) => {
        if (action) return runMediaMenuAction(action, rect);
      })
      .catch(() => menuUnder(e, mediaItems()));
  };

  /** Пункт меню » для спрятанной кнопки; кнопки без функции у нас — серым пунктом. */
  const overflowItem = (id: ToolbarItemId): MenuEntry | null => {
    const label = toolbarLabel(id);
    switch (id) {
      case "view":
        return { label, items: viewItems() };
      case "zoom":
        return { label, items: zoomItems(), disabled: noDoc };
      case "addSlide":
      case "layouts":
        return { label, onSelect: () => setOpen(id === "addSlide" ? "slide" : id), disabled: noDoc };
      case "table":
        return { label, onSelect: () => setOpen(id), disabled: noInsert };
      case "play":
        return { label, onSelect: () => play(), disabled: noDoc || recordAudioOpen };
      case "playWindow":
        return { label, onSelect: playInWindow, disabled: noDoc || recordAudioOpen };
      case "chart":
        return { label, items: chartSubmenu((kind) => void insertChart(kind)), disabled: noInsert };
      case "shape":
        return { label, items: shapeSubmenu((kind) => void insertShape(kind)), disabled: noInsert };
      case "comment":
        return { label, onSelect: () => void addComment(), disabled: noInsert || layoutMode || commentOpen || !canComment(selectedObjects()) };
      case "text":
        return { label, onSelect: () => void insertTextBox(), disabled: noInsert };
      case "media":
        return { label, items: mediaItems(), disabled: noInsert };
      case "imageAdjust":
        return { label, onSelect: () => toggleAdjustWindow(), disabled: noDoc };
      case "guides":
        return { label: guidesLabel, onSelect: () => void toggleGuides(), disabled: noDoc };
      case "space":
      case "flexSpace":
      case "inspector":
        return null;
      default:
        return MENU_BUTTONS[id] ? { label, onSelect: runMenu(id), disabled: !menuOn(id) } : { label, disabled: true };
    }
  };
  const overflowItems = (): MenuEntry[] => hidden.map(overflowItem).filter((m): m is MenuEntry => m !== null);

  const popovers: Record<Exclude<Open, null>, ReactNode> = {
    slide: presentation ? (
      <Popover onClose={close} className="layout-picker">
        <div className="popover__title">Добавление слайда</div>
        {doc ? <LayoutThumbnails doc={doc} theme={presentation.theme} onPick={(layout) => (close(), void addSlide(layout))} /> : null}
      </Popover>
    ) : null,
    layouts: presentation ? (
      <Popover onClose={close} className="layout-picker">
        <div className="popover__title">Макет слайда</div>
        {doc ? <LayoutThumbnails doc={doc} theme={presentation.theme} onPick={(layout) => (close(), void setSlidesLayout(layout))} /> : null}
      </Popover>
    ) : null,
    table: (
      <Popover onClose={close} className="table-picker">
        <TableInsertPicker
          styles={presentation?.theme.tableStyles ?? []}
          onPick={(style, kind) => {
            close();
            void insertTable(style, kind);
          }}
        />
      </Popover>
    ),
    chart: presentation ? (
      <Popover onClose={close} className="chart-picker">
        <ChartPicker accents={chartPalette(presentation.theme.palette)} onPick={(kind, colors) => (close(), void insertChart(kind, colors))} />
      </Popover>
    ) : null,
    shape: presentation ? (
      <Popover onClose={close} className="shape-picker">
        <ShapePicker
          onPick={(shape) => (close(), void insertLibraryShape(shape))}
          onPen={() => (close(), startPenDrawing())}
          mine={{ list: editorApi.userShapes, insert: (id) => (close(), void insertUserShape(id)), rename: editorApi.renameUserShape, remove: editorApi.deleteUserShape }}
        />
      </Popover>
    ) : null,
  };
  const OPEN_OF: Partial<Record<ToolbarItemId, Exclude<Open, null>>> = { addSlide: "slide", layouts: "layouts", table: "table", shape: "shape", chart: "chart" };
  /** Окно выбора у своей кнопки, а у спрятанной — под ». */
  const popoverAt = (o: Exclude<Open, null>, inOverflow: boolean) => {
    const owner = (Object.keys(OPEN_OF) as ToolbarItemId[]).find((k) => OPEN_OF[k] === o)!;
    return open === o && hidden.includes(owner) === inOverflow ? popovers[o] : null;
  };

  const width = (id: ToolbarItemId) => toolbarItemWidth(id, display);
  const button = (id: ToolbarItemId, onClick: (e: React.MouseEvent<HTMLButtonElement>) => void, disabled = false, active = false) => (
    <ToolButton icon={toolbarIcon(id)} label={toolbarLabel(id)} hint={toolbarHint(id)} width={width(id)} onClick={onClick} disabled={disabled} active={active} />
  );
  const withPopover = (id: ToolbarItemId, o: Exclude<Open, null>, disabled = noDoc) => (
    <div className="tool-wrap">
      {/* Как у Keynote: кнопка нажата, пока её окно открыто. */}
      {button(id, toggle(o), disabled, open === o)}
      {popoverAt(o, false)}
    </div>
  );

  const renderItem = (id: ToolbarItemId): ReactNode => {
    switch (id) {
      case "view":
        return button(id, viewMenu);
      case "zoom":
        // Как Keynote: 66 пт при двух цифрах масштаба, 73 при трёх — кнопки правее сдвигаются.
        return (
          <button className="tool tool--zoom" style={{ width: display === "iconAndText" ? zoomWidth : width(id) }} onClick={zoomMenu} disabled={noDoc}>
            <span className="tool__zoom-box" ref={zoomRef}>
              <span>{percent(lightTable ? lightTableScale : viewZoom)}</span>
              {ToolbarIcon.chevron()}
            </span>
            <span className="tool__label">Масштаб</span>
          </button>
        );
      case "addSlide":
        return withPopover(id, "slide");
      case "layouts":
        return withPopover(id, "layouts");
      case "table":
        return withPopover(id, "table", noInsert);
      case "shape":
        return withPopover(id, "shape", noInsert);
      case "chart":
        return withPopover(id, "chart", noInsert);
      case "comment":
        // Как у Keynote: пока открыта наклейка комментария, «Комментарий» бледный.
        return button(id, () => void addComment(), noInsert || layoutMode || commentOpen || !canComment(selectedObjects()));
      case "play":
        return button(id, play, noDoc || recordAudioOpen);
      case "playWindow":
        return button(id, playInWindow, noDoc || recordAudioOpen);
      case "text":
        return button(id, () => void insertTextBox(), noInsert);
      case "media":
        return button(id, mediaMenu, noInsert);
      case "imageAdjust":
        return button(id, () => toggleAdjustWindow(), noDoc);
      case "guides":
        // Как у Keynote (k107): переключатель «Вид › Скрыть/Показать направляющие», подпись — название пункта.
        return <ToolButton icon={toolbarIcon(id)} label={guidesLabel} hint={`${guidesLabel}.`} width={toolbarItemWidth(id, display, guidesLabel)} onClick={() => void toggleGuides()} disabled={noDoc} />;
      case "flexSpace":
        return <span className="toolbar__space" data-tauri-drag-region />;
      case "space":
        return <span className="toolbar__fixed-space" style={{ width: SPACE_WIDTH }} data-tauri-drag-region />;
      case "inspector": {
        const full = display === "iconAndText";
        return (
          // Вкладки инспектора — одна группа с общей плашкой при наведении; сдвиг значков — замер fz26 (только «Значок и текст»).
          <span className="toolbar__inspector tool-group">
            <ToolButton icon={ToolbarIcon.format()} label="Формат" width={full ? 66 : width(id)} hint={toolbarHint("format")} active={inspector === "format"} iconShift={full ? 4 : undefined} onClick={tab("format")} />
            {/* Разделитель — между двумя невыбранными кнопками; у выбранной «Анимации» его нет. */}
            <span className={inspector === "document" ? "toolbar__gap toolbar__separator toolbar__separator--first" : "toolbar__gap"} data-tauri-drag-region />
            <ToolButton icon={ToolbarIcon.animate()} label="Анимация" width={full ? 65 : width(id)} hint={toolbarHint("animate")} active={inspector === "animate"} iconShift={full ? 1.25 : undefined} onClick={tab("animate")} />
            <span className={inspector === "animate" || inspector === "document" ? "toolbar__separator toolbar__separator--off" : "toolbar__separator"} />
            <ToolButton icon={ToolbarIcon.document()} label="Документ" width={full ? 65 : width(id)} hint={toolbarHint("document")} active={inspector === "document"} iconShift={full ? -1.25 : undefined} onClick={tab("document")} />
          </span>
        );
      }
      default:
        return MENU_BUTTONS[id] ? button(id, runMenu(id), !menuOn(id)) : button(id, () => {}, true);
    }
  };

  /** Место под кнопку, которую несут над рядом: у Keynote ряд раздвигается на ширину призрака (значок в подложке), полная ширина — после того как отпустят. */
  const placeholder = (id: ToolbarItemId) => (
    <span key="drop" className={`toolbar__drop ${id === "flexSpace" ? "toolbar__drop--flex" : ""}`} style={id === "flexSpace" ? undefined : { width: id === "inspector" ? INSPECTOR_WIDTH : id === "space" ? SPACE_WIDTH : DROP_GAP_WIDTH }} />
  );

  const row: ReactNode[] = [];
  items.forEach((id, i) => {
    if (dropAt === i && drag) row.push(placeholder(drag.id as ToolbarItemId));
    if (hiddenSlots.includes(String(i))) return;
    row.push(
      customizing ? (
        <div key={`${id}-${i}`} className={`tb-slot ${id === "flexSpace" ? "tb-slot--flex" : ""}`} data-tb-slot={i} onPointerDown={(e) => startToolbarDrag(e, { kind: "toolbar", index: i }, DEFAULT_TOOLBAR.items)}>
          {renderItem(id)}
        </div>
      ) : (
        <Fragment key={`${id}-${i}`}>{renderItem(id)}</Fragment>
      ),
    );
  });
  if (dropAt !== null && dropAt >= items.length && drag) row.push(placeholder(drag.id as ToolbarItemId));

  const headerClass = [
    "toolbar",
    `toolbar--${display}`,
    toolbarHidden && !customizing ? "toolbar--hidden" : "",
    behindShow ? "toolbar--behind-show" : "",
    customizing ? "toolbar--customizing" : "",
    drag?.id === "default" && drag.at !== null ? "toolbar--drop-default" : "",
  ].filter(Boolean).join(" ");

  /** Правый щелчок по панели, как у панелей macOS: вид кнопок и настройка. */
  const contextMenu = (e: React.MouseEvent) => {
    e.preventDefault();
    const shows: [ToolbarDisplay, string][] = [["iconAndText", "Значок и текст"], ["icon", "Только значок"]];
    void popupMenu(
      [
        ...shows.map(([d, label]): MenuEntry => ({ label, checked: display === d, onSelect: () => saveToolbarSetup({ ...setup, display: d }) })),
        "separator",
        { label: "Настроить панель инструментов…", onSelect: () => setCustomizing(true) },
      ],
      e.clientX,
      e.clientY,
    );
  };

  return (
    <header className={headerClass} data-tauri-drag-region onContextMenu={customizing ? undefined : contextMenu}>
      {/* Строка заголовка: имя, значок документа и «— Изменено ⌄» рисует macOS (windows/document_title.rs). */}
      <div className="toolbar__titlebar" data-tauri-drag-region />
      <div className="toolbar__row" ref={rowRef} data-tauri-drag-region>
        {row}
        {hidden.length > 0 && (
          <div className="tool-wrap">
            <button className="tool tool--overflow" style={{ width: OVERFLOW_WIDTH }} aria-label="Другие кнопки" onClick={(e) => menuUnder(e, overflowItems(), OVERFLOW_MENU_DX, OVERFLOW_MENU_DY)}>
              <span className="tool__icon">{ToolbarIcon.overflow()}</span>
            </button>
            {popoverAt("slide", true)}
            {popoverAt("layouts", true)}
            {popoverAt("table", true)}
          </div>
        )}
      </div>
    </header>
  );
}
