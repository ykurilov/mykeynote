// Этап A — редактор в стиле Keynote. Здесь пункты меню редактора,
// клавиши, буфер обмена и перетаскивание файлов в окно.
import { core } from "../core/api";
import { registerMenuHandler } from "../core/menu";
import { useDocument } from "../core/store";
import { groupHidden } from "./logic/slideGroups";
import {
  addSlide,
  indentSlides,
  copySelection,
  currentSlide,
  cutSelection,
  deleteSelection,
  enterLayoutEditing,
  exitLayoutEditing,
  groupSelection,
  duplicateSelection,
  goToSlide,
  layer,
  nudge,
  pasteFromEvent,
  pasteText,
  seal,
  selectAllObjects,
  selectedObjects,
  ungroupSelection,
  whenTextSaved,
} from "./actions";
import { installCellSelectionGuard } from "./cellSelectionGuard";
import { clearSelectedCells, editActiveCell, leaveCells, startCellFormula, stepCells } from "./cellActions";
import { deleteSelectedReferenceLine } from "./ui/ChartReferenceLines";
import { editorApi } from "./editorApi";
import { registerEditViewMenu } from "./editViewMenu";
import { useEditor } from "./editorState";
import { listenFileDrops } from "./fileDrops";
import { registerSlideFormatArrangeMenu, toggleChar } from "./menuCommands";
import { registerInsertMenu } from "./insertMenu";
import { startFindSync } from "./findSync";
import { penAfterHistory, penBeforeHistory } from "./penActions";
import { startFontPanelSync } from "./fontPanel";
import { startMenuStateSync } from "./menuSync";
import { startToolbarSync } from "./toolbarStore";
import { flushNotes } from "./notesView";
import { lightTableArrowTarget } from "./lightTableView";
import { setZoom, stepZoom } from "./zoom";
import { shortcutKeyOf } from "./logic/styleShortcuts";
import { applyStyleShortcut } from "./styleShortcutActions";
import { handleMediaEscape } from "./mediaActions";
import { typingTarget } from "./logic/typeIntoTitle";

export { EditorWindow } from "./EditorWindow";

const ed = () => useEditor.getState();

/** Закончить ввод текста и дождаться, пока он сохранится. */
async function finishEditing() {
  if (ed().editing) {
    (document.activeElement as HTMLElement | null)?.blur();
    useEditor.setState({ editing: null });
  }
  await flushNotes();
  await whenTextSaved();
  await seal();
}

const typingInField = (t: EventTarget | null) => {
  const el = t as HTMLElement | null;
  return !!el && (el.isContentEditable || el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.tagName === "SELECT");
};

function stepSlide(delta: number) {
  const { presentation, currentSlide: cur } = useDocument.getState();
  if (!presentation) return;
  // Слайды в свёрнутых группах лента не показывает — стрелки их минуют.
  const hidden = groupHidden(presentation.slides);
  const visible = presentation.slides.filter((s) => !hidden.has(s.id) || s.id === cur);
  const i = visible.findIndex((s) => s.id === cur);
  const next = visible[Math.max(0, Math.min(visible.length - 1, i + delta))];
  if (next) {
    goToSlide(next.id);
    useEditor.setState({ focus: "navigator" });
  }
}

/** Клавиши редактора (вне полей ввода); экспорт — для тестов веток. */
export function onKeyDown(e: KeyboardEvent) {
  if (typingInField(e.target) || e.defaultPrevented || ed().layoutDialog) return;
  const { focus, selectedObjects: sel } = ed();
  const cmd = e.metaKey || e.ctrlKey;
  const k = e.key;

  // Выбраны ячейки таблицы: Delete стирает их текст, стрелки и Tab двигают выбор, Return — ввод, Esc — вся таблица.
  if (ed().activeCell && focus === "canvas" && !cmd) {
    const step: Record<string, [number, number]> = { ArrowUp: [-1, 0], ArrowDown: [1, 0], ArrowLeft: [0, -1], ArrowRight: [0, 1] };
    const handled =
      k === "Backspace" || k === "Delete"
        ? (void clearSelectedCells(), true)
        : step[k]
          ? stepCells(step[k][0], step[k][1], e.shiftKey)
          : k === "Tab"
            ? stepCells(0, e.shiftKey ? -1 : 1, false)
            : k === "Enter"
              ? editActiveCell()
              : k === "="
                ? startCellFormula()
              : k === "Escape"
                ? leaveCells()
                : false;
    if (handled) {
      e.preventDefault();
      return;
    }
  }

  const styleKey = focus === "canvas" ? shortcutKeyOf(e) : null;
  if (styleKey !== null) {
    // F1–F8 у выбранного блока — стиль с этой клавишей, как у Keynote.
    if (applyStyleShortcut(styleKey)) e.preventDefault();
  } else if ((k === "Backspace" || k === "Delete") && !cmd) {
    e.preventDefault();
    // Выделена базовая линия диаграммы — удаляется она, а не диаграмма.
    void deleteSelectedReferenceLine().then((done) => (done ? undefined : deleteSelection()));
  } else if (k.startsWith("Arrow") && !cmd) {
    e.preventDefault();
    if (focus === "navigator" || !sel.length) {
      const onTable = lightTableArrowTarget(k);
      if (onTable !== undefined) {
        if (onTable) {
          goToSlide(onTable);
          useEditor.setState({ focus: "navigator" });
        }
        return;
      }
      if (k === "ArrowUp" || k === "ArrowLeft") stepSlide(-1);
      else stepSlide(1);
      return;
    }
    const step = e.shiftKey ? 10 : 1;
    void nudge(k === "ArrowLeft" ? -step : k === "ArrowRight" ? step : 0, k === "ArrowUp" ? -step : k === "ArrowDown" ? step : 0);
  } else if (k === "Tab" && !cmd && !e.altKey && focus === "navigator" && !useDocument.getState().layoutMode) {
    e.preventDefault();
    void indentSlides(e.shiftKey ? -1 : 1);
  } else if (k === "Escape") {
    if (handleMediaEscape()) {
      e.preventDefault();
      return;
    }
    // В режиме макетов Esc без выбора — как «Готово».
    if (useDocument.getState().layoutMode && !sel.length && !ed().activeCell) void exitLayoutEditing();
    useEditor.setState({ selectedObjects: [], activeCell: null, selectedReferenceLine: null });
  } else if ((k === "Enter" || (k.length === 1 && !e.isComposing)) && !cmd && focus === "canvas" && sel.length === 1 && !ed().editing) {
    // Как в Keynote: Return у выбранного блока — правка со всем текстом выделенным, а набранная буква заменяет его текст.
    const o = selectedObjects()[0];
    if (o && !o.locked && (o.content.type === "text" || (o.content.type === "shape" && o.content.geometry.type !== "line"))) {
      e.preventDefault();
      useEditor.setState({ editing: { kind: "text", object: o.id, selectAll: true, ...(k === "Enter" ? {} : { typed: k }) } });
    }
  } else if (k.length === 1 && !e.isComposing && !cmd && !e.altKey && focus === "canvas" && !sel.length && !ed().editing && !ed().activeCell && !useDocument.getState().layoutMode) {
    // Как в Keynote: без выделения набранная буква уходит в заголовок слайда и заменяет его текст.
    const target = typingTarget(currentSlide()?.objects ?? []);
    if (target) {
      e.preventDefault();
      useEditor.setState({ selectedObjects: [target], editing: { kind: "text", object: target, selectAll: true, typed: k } });
    }
  } else if (cmd && !e.altKey && k.toLowerCase() === "a" && !e.shiftKey) {
    e.preventDefault();
    if (focus === "navigator") {
      const ids = useDocument.getState().presentation?.slides.map((s) => s.id) ?? [];
      useEditor.setState({ selectedSlides: ids });
    } else selectAllObjects();
  } else if (cmd && !e.shiftKey && !e.altKey && ["b", "i", "u"].includes(k.toLowerCase()) && sel.length) {
    e.preventDefault();
    toggleChar(k.toLowerCase() === "b" ? "bold" : k.toLowerCase() === "i" ? "italic" : "underline");
  } else if (cmd && e.shiftKey && (e.code === "KeyF" || e.code === "KeyB") && sel.length) {
    e.preventDefault();
    const front = e.code === "KeyF";
    void layer(e.altKey ? (front ? "forward" : "backward") : front ? "front" : "back");
  } else if (cmd && e.altKey && e.code === "KeyG" && sel.length) {
    // ⌥⌘G — сгруппировать, ⇧⌥⌘G — разгруппировать (на маке с ⌥ буква меняется, поэтому по коду клавиши).
    e.preventDefault();
    void (e.shiftKey ? ungroupSelection() : groupSelection());
  } else if (cmd && !e.shiftKey && !e.altKey && e.code === "KeyC") {
    // Если система не пришлёт событие copy, хватит и своего буфера.
    copySelection(null);
  } else if (cmd && !e.shiftKey && !e.altKey && (e.code === "KeyV" || e.code === "KeyX")) {
    // Ждём событие paste/cut от меню; не пришло — действуем сами.
    const kind = e.code === "KeyV" ? "paste" : "cut";
    pendingClipboard = kind;
    window.setTimeout(() => {
      if (pendingClipboard !== kind) return;
      pendingClipboard = null;
      void (kind === "paste" ? pasteText(null) : cutSelection());
    }, 80);
  }
}

let pendingClipboard: "paste" | "cut" | null = null;

function onCopy(e: ClipboardEvent) {
  if (typingInField(e.target) || ed().editing) return;
  if (copySelection(e.clipboardData)) e.preventDefault();
}
function onCut(e: ClipboardEvent) {
  if (typingInField(e.target) || ed().editing) return;
  pendingClipboard = null;
  e.preventDefault();
  void cutSelection(e.clipboardData);
}
function onPaste(e: ClipboardEvent) {
  if (typingInField(e.target) || ed().editing) return;
  pendingClipboard = null;
  e.preventDefault();
  void pasteFromEvent(e.clipboardData);
}

async function loadLibraries() {
  try {
    const [themes, fonts] = await Promise.all([editorApi.themes(), core.fonts()]);
    useEditor.setState({ themes, fonts });
  } catch (e) {
    console.warn("Не удалось загрузить темы и шрифты", e);
  }
}

let registered = false;
/** Отписка сторожа выбора ячеек: ставится один раз, снимается при горячей замене модуля. */
let stopCellSelectionGuard: (() => void) | null = null;
import.meta.hot?.dispose(() => stopCellSelectionGuard?.());

export function registerEditorMenu(): void {
  // Сторож — раньше всех слушателей, которые читают выбор ячеек (меню, панель шрифтов, поиск).
  // Подписаны раньше него только слушатели при загрузке модулей (imageActions, penActions),
  // а они смотрят на выбранные объекты, не на ячейки.
  stopCellSelectionGuard ??= installCellSelectionGuard(useEditor);
  registerMenuHandler("edit.undo", async () => {
    await penBeforeHistory();
    await finishEditing();
    await useDocument.getState().undo();
    penAfterHistory();
  });
  registerMenuHandler("edit.redo", async () => {
    await penBeforeHistory();
    await finishEditing();
    await useDocument.getState().redo();
    penAfterHistory();
  });
  registerMenuHandler("edit.duplicate", () => (ed().editing ? undefined : duplicateSelection()));
  // Как у Keynote: при выбранных ячейках «Удалить» стирает их текст.
  registerMenuHandler("edit.delete", () =>
    ed().editing ? undefined : ed().activeCell ? clearSelectedCells().then(() => undefined) : deleteSelectedReferenceLine().then((done) => (done ? undefined : deleteSelection())),
  );
  registerMenuHandler("insert.slide", () => addSlide());
  registerInsertMenu();
  registerSlideFormatArrangeMenu();
  registerEditViewMenu();
  startMenuStateSync();
  startToolbarSync();
  startFontPanelSync();
  startFindSync();
  registerMenuHandler("view.editLayouts", async () => {
    await finishEditing();
    await enterLayoutEditing();
  });
  registerMenuHandler("view.zoomIn", () => stepZoom(1).then(() => undefined));
  registerMenuHandler("view.zoomOut", () => stepZoom(-1).then(() => undefined));
  registerMenuHandler("view.actualSize", () => setZoom(1).then(() => undefined));
  registerMenuHandler("view.fitSlide", () => setZoom("fit").then(() => undefined));
  registerMenuHandler("view.autoCenter", () => useEditor.setState((s) => ({ autoCenter: !s.autoCenter })));

  if (registered) return;
  registered = true;
  window.addEventListener("keydown", onKeyDown);
  document.addEventListener("copy", onCopy);
  document.addEventListener("cut", onCut);
  document.addEventListener("paste", onPaste);
  void listenFileDrops();
  void loadLibraries();
}
