// Пункты меню «Слайд», «Формат», «Расстановка», как в Keynote. Каждый пункт —
// действие, которое уже есть в редакторе (лента, панель «Формат», клавиши).
import { fitSelectedToContent, runTableCommand, selectTableCells, setTableHeaderCount } from "./tableCommands";
import { HEADER_COUNTS, HEADER_PARTS, LINE_ITEMS, SELECT_ITEMS, headerItem } from "./logic/tableFormatMenu";
import type { AlignEdge } from "../bindings/AlignEdge";
import type { Build } from "../bindings/Build";
import type { CharStyle } from "../bindings/CharStyle";
import type { ParagraphStyle } from "../bindings/ParagraphStyle";
import type { Command } from "../bindings/Command";
import type { ObjectStyle } from "../bindings/ObjectStyle";
import type { TextAlign } from "../bindings/TextAlign";
import { type MenuId, registerMenuHandler } from "../core/menu";
import { useDocument } from "../core/store";
import { openAppSettings } from "../prefs/appSettings";
import { optimizeSelectedMovies } from "./mediaActions";
import {
  alignSelection,
  saveSelectionToMyShapes,
  breakApartSelection,
  toggleLineTypeOfSelection,
  combineSelection,
  currentSlide,
  distributeSelection,
  execute,
  goToSlide,
  groupSelection,
  layer,
  objectText,
  selectedObjects,
  selectedSlideIds,
  setSlideCollapsed,
  setSlidesSkipped,
  ungroupSelection,
  updateObjects,
} from "./actions";
import { useEditor } from "./editorState";
import { addLink, editLink, removeLinks } from "./linkActions";
import { newLink } from "./logic/objectLinks";
import { selectionRange } from "./logic/cellSelection";
import { canTurn } from "./logic/arrange";
import { layoutChanged } from "./logic/layoutDrift";
import { type CellStyle, cellStyleOf, withCellStyle } from "./logic/cellStyle";
import { selectionTexts } from "./logic/selectionTexts";
import { cellsIn, updateCells, wholeTable } from "./logic/tableLook";
import type { LayerAction } from "./logic/layers";
import { CAPS_ITEMS, LIGATURE_ITEMS, objectStyle, SCRIPT_ITEMS } from "./logic/menuState";
import type { Capitalization } from "../bindings/Capitalization";
import type { Ligatures } from "../bindings/Ligatures";
import type { TextScript } from "../bindings/TextScript";
import { groupHidden, hasGroup } from "./logic/slideGroups";
import { applyCharStyle, commonCharValue, resolveCharStyle } from "./logic/textStyle";
import { formatChar, formatParagraph, mapSelectionTexts, reverseTextDirection } from "./textFormat";
import { showFontPanel } from "./fontPanel";
import { askGoToSlide } from "./ui/GoToSlide";
import { askReplaceFonts } from "./ui/ReplaceFonts";
import { showShortcuts } from "./ui/Shortcuts";
import { editImages, removeBackground, resetBackground, startImageMode } from "./imageActions";
import { resetHandlesOfSelection, setSelectedNodeKind, startPointEdit } from "./penActions";
import { MASK_SHAPES, withMaskShape, withoutMask } from "./logic/imageMask";
import { commitTable } from "./ui/inspector/TableTab";
import { textEditing } from "./ui/textEditing";

/** Пока идёт ввод текста, объекты не трогаем. */
const objectsIdle = () => !useEditor.getState().editing;

function toggleSkip() {
  const slides = useDocument.getState().presentation?.slides ?? [];
  const ids = new Set(selectedSlideIds());
  const chosen = slides.filter((s) => ids.has(s.id));
  if (!chosen.length) return;
  return setSlidesSkipped(!chosen.every((s) => s.skipped));
}

// ---------- Группы слайдов и переход

const slides = () => (useDocument.getState().layoutMode ? [] : (useDocument.getState().presentation?.slides ?? []));

function collapseCurrent(collapsed: boolean) {
  const all = slides();
  const i = all.findIndex((s) => s.id === useDocument.getState().currentSlide);
  if (i < 0 || !hasGroup(all, i) || all[i].collapsed === collapsed) return;
  return setSlideCollapsed(all[i].id, collapsed);
}

async function collapseAll(collapsed: boolean) {
  const all = slides();
  const commands: Command[] = all
    .filter((s, i) => hasGroup(all, i) && s.collapsed !== collapsed)
    .map((s) => ({ type: "setSlideCollapsed", slide: s.id, collapsed }));
  if (!commands.length) return;
  await execute({ type: "batch", label: collapsed ? "сворачивание групп" : "разворачивание групп", commands });
  // Текущий слайд спрятался в группе — перейти на её заголовок.
  const now = slides();
  const cur = useDocument.getState().currentSlide;
  if (!cur || !groupHidden(now).has(cur)) return;
  const i = now.findIndex((s) => s.id === cur);
  const head = now.slice(0, i).reverse().find((s) => !groupHidden(now).has(s.id));
  if (head) goToSlide(head.id);
}

function go(to: "next" | "previous" | "first" | "last") {
  const all = slides();
  const hidden = groupHidden(all);
  const visible = all.filter((s) => !hidden.has(s.id));
  const pos = visible.findIndex((s) => s.id === useDocument.getState().currentSlide);
  if (pos < 0) return;
  const target = { next: visible[pos + 1], previous: visible[pos - 1], first: visible[0], last: visible[visible.length - 1] }[to];
  if (target && target.id !== visible[pos].id) goToSlide(target.id);
}

function numbersOnAll() {
  const all = slides();
  if (!all.length) return;
  const commands: Command[] = all.map((s) => ({ type: "setSlidePlaceholder", slide: s.id, kind: "slideNumber", visible: true }));
  return execute({ type: "batch", label: "показ номеров слайдов", commands });
}

/** Как в Keynote: при выбранных объектах — только к ним, иначе ко всему слайду. */
function reapplyLayout() {
  const slide = currentSlide();
  if (!slide || useDocument.getState().layoutMode) return;
  const objects = objectsIdle() ? selectedObjects().map((o) => o.id) : [];
  // Как в Keynote, пункт доступен при любом выбранном объекте; у таблиц и других не-заполнителей
  // менять нечего — тогда нет и шага отмены.
  const layout = useDocument.getState().presentation?.theme?.layouts.find((l) => l.id === slide.layout);
  if (!layoutChanged(slide, layout ?? undefined, objects.length ? new Set(objects) : undefined)) return;
  return execute({ type: "reapplySlideLayout", slide: slide.id, ...(objects.length ? { objects } : {}) });
}

/** Как в Keynote: инспектор «Формат», вкладка «Ячейка», панель правил выделения. */
function openHighlightRules() {
  if (!selectedObjects().some((o) => o.content.type === "table")) return;
  useEditor.getState().set({ inspector: "format", cellRulesOpen: true });
}

// ---------- Скопировать и вставить стиль или анимацию

/** Стиль текста, скопированный во время ввода: буквы под курсором (целиком, со стилем объекта) и её абзаца. */
type TextStyleCopy = { char: CharStyle; charStyleName?: string; paragraph: ParagraphStyle };

// Буфер стиля один, как в Keynote: стиль объекта, ячейки таблицы или текста.
const copied: { style?: ObjectStyle; cellStyle?: CellStyle; text?: TextStyleCopy; builds?: Build[] } = {};
const changeListeners = new Set<() => void>();
const copiedChanged = () => changeListeners.forEach((f) => f());

/** Есть ли что вставить: для серых пунктов меню. */
export const styleClipboard = {
  hasStyle: () => Boolean(copied.style),
  hasCellStyle: () => Boolean(copied.cellStyle),
  hasTextStyle: () => Boolean(copied.text),
  hasAnimation: () => Boolean(copied.builds?.length),
  onChange(f: () => void) {
    changeListeners.add(f);
    return () => changeListeners.delete(f);
  },
};

/** Объекты верхнего уровня текущего слайда среди выбранных, незакреплённые. */
function pasteTargets() {
  const slide = currentSlide();
  if (!slide || !objectsIdle()) return null;
  const top = new Set(slide.objects.map((o) => o.id));
  const objects = selectedObjects().filter((o) => top.has(o.id) && !o.locked);
  return objects.length ? { slide, objects } : null;
}

/** Выбранная таблица и её выбранные ячейки (без ячеек — вся таблица). */
function selectedTableCells() {
  const slide = currentSlide();
  const { activeCell } = useEditor.getState();
  const o = selectedObjects().find((x) => x.content.type === "table" && !x.locked);
  if (!slide || !o || o.content.type !== "table" || !objectsIdle()) return null;
  const { type: _t, ...table } = o.content;
  const own = activeCell?.object === o.id ? activeCell : null;
  return { slide, object: o, table, range: own ? selectionRange(o.content, own) : wholeTable(table), cellChosen: Boolean(own) };
}

/** «Скопировать стиль» во время ввода, как у Keynote: стиль буквы под курсором и её абзаца. */
function copyTextStyle(): boolean {
  const theme = useDocument.getState().presentation?.theme;
  const content = textEditing.content();
  const at = textEditing.caretStyle();
  if (!theme || !content || !at) return false;
  const para = content.body.paragraphs[at.paragraph]?.style ?? {};
  const named = at.charStyleName ? theme.charStyles.find((c) => c.name === at.charStyleName)?.style : undefined;
  const char: CharStyle = resolveCharStyle(theme, content, { ...named, ...at.style }, para);
  copied.text = { char, charStyleName: at.charStyleName, paragraph: { ...content.paragraphStyle, ...para } };
  copied.style = undefined;
  copied.cellStyle = undefined;
  copiedChanged();
  return true;
}

/** «Вставить стиль» стиля текста: на выделенный кусок — стиль букв, у курсора — стиль абзаца; вне ввода — весь текст объектов. */
function pasteTextStyle(text: TextStyleCopy) {
  if (textEditing.active()) {
    if (textEditing.hasRange()) return textEditing.pasteRunStyle(text.char, text.charStyleName);
    const at = textEditing.selectedParagraphIndices() ?? [textEditing.caretStyle()?.paragraph ?? 0];
    return textEditing.applyContent((c) => ({
      ...c,
      body: { ...c.body, paragraphs: c.body.paragraphs.map((p, i) => (at.includes(i) ? { ...p, style: { ...text.paragraph } } : p)) },
    }));
  }
  return updateObjects((o) => mapSelectionTexts(o, (t) => applyCharStyle(t, text.char)), { label: "вставку стиля" });
}

function copyStyle() {
  if (textEditing.active()) {
    copyTextStyle();
    return;
  }
  const cells = selectedTableCells();
  if (cells?.cellChosen) {
    const [first] = cellsIn(cells.table, cells.range);
    if (!first) return;
    copied.cellStyle = cellStyleOf(first.cell);
    copied.style = undefined;
    copied.text = undefined;
    return copiedChanged();
  }
  const [o, ...rest] = selectedObjects();
  const style = o && !rest.length && objectsIdle() ? objectStyle(o) : undefined;
  if (!style) return;
  copied.style = style;
  copied.cellStyle = undefined;
  copied.text = undefined;
  copiedChanged();
}

function pasteStyle() {
  if (copied.text) return pasteTextStyle(copied.text);
  const cells = selectedTableCells();
  const cellStyle = copied.cellStyle;
  if (cellStyle) {
    if (!cells) return;
    return commitTable(cells.slide.id, cells.object, updateCells(cells.table, cells.range, (c) => withCellStyle(c, cellStyle)), "вставку стиля");
  }
  const t = pasteTargets();
  const objects = t?.objects.filter((o) => objectStyle(o));
  if (!t || !copied.style || !objects?.length) return;
  return execute({ type: "pasteStyle", slide: t.slide.id, objects: objects.map((o) => o.id), style: copied.style });
}

function copyAnimation() {
  const slide = currentSlide();
  const [o, ...rest] = selectedObjects();
  if (!slide || !o || rest.length || !objectsIdle()) return;
  const builds = slide.builds.filter((b) => b.object === o.id);
  if (!builds.length) return;
  copied.builds = builds;
  copiedChanged();
}

function pasteAnimation() {
  const t = pasteTargets();
  if (!t || !copied.builds?.length) return;
  return execute({ type: "pasteAnimation", slide: t.slide.id, objects: t.objects.map((o) => o.id), builds: copied.builds });
}

// ---------- Формат и расстановка

/** ⌘B, ⌘I, ⌘U и пункты «Шрифта»: включить или снять по первому тексту выделения (у таблицы — выбранной ячейке). */
export function toggleChar(key: "bold" | "italic" | "underline" | "strikethrough") {
  if (textEditing.active()) {
    textEditing.exec(key === "strikethrough" ? "strikeThrough" : key);
    return;
  }
  const theme = useDocument.getState().presentation?.theme;
  const t = firstSelectedText();
  if (!theme || !t) return;
  formatChar({ [key]: commonCharValue(theme, t, key) !== true });
}

/** Текст, по которому меню решает «включить или снять»: у таблицы — первая выбранная ячейка. */
const firstSelectedText = () =>
  selectedObjects().map(objectText).find(Boolean) ?? selectionTexts(selectedObjects(), useEditor.getState().activeCell)[0];

/** «Увеличить» и «Уменьшить» шрифт: на 1 пт, как в Keynote. */
function fontStep(delta: number) {
  const theme = useDocument.getState().presentation?.theme;
  const t = firstSelectedText();
  if (!theme || !t) return;
  const size = commonCharValue(theme, t, "fontSize");
  if (typeof size !== "number") return;
  formatChar({ fontSize: Math.max(1, size + delta) });
}

/** «Межзнаковый интервал › Уменьшить/Увеличить»: на 1 % кегля, как шаг поля шестерёнки. */
function spacingStep(delta: number) {
  const theme = useDocument.getState().presentation?.theme;
  const t = firstSelectedText();
  if (!theme || !t) return;
  const size = commonCharValue(theme, t, "fontSize");
  const spacing = commonCharValue(theme, t, "letterSpacing");
  if (typeof size !== "number" || typeof spacing !== "number") return;
  formatChar({ letterSpacing: Math.round((spacing + (delta * size) / 100) * 1000) / 1000 });
}

/** «Надстрочная» и «Подстрочная» (меню и кнопки панели): повторное нажатие возвращает обычную линию. */
function setScript(script: TextScript) {
  const theme = useDocument.getState().presentation?.theme;
  const t = firstSelectedText();
  const now = theme && t ? commonCharValue(theme, t, "script") : undefined;
  formatChar({ script: script !== "none" && now === script ? "none" : script });
}

/** «Базовая линия › Поднять/Опустить»: сдвиг на 1 пт. */
function baselineStep(delta: number) {
  const theme = useDocument.getState().presentation?.theme;
  const t = firstSelectedText();
  if (!theme || !t) return;
  const shift = commonCharValue(theme, t, "baselineShift");
  if (typeof shift !== "number") return;
  formatChar({ baselineShift: shift + delta });
}

/** «Увеличить отступ» и «Уменьшить отступ»: уровень абзаца в списке, 0…8. */
function indent(delta: number) {
  if (textEditing.active()) return textEditing.changeLevel(delta);
  if (!selectedObjects().some(objectText)) return;
  return updateObjects(
    (o) =>
      mapSelectionTexts(o, (t) => ({
        ...t,
        body: { ...t.body, paragraphs: t.body.paragraphs.map((p) => ({ ...p, level: Math.max(0, Math.min(8, p.level + delta)) })) },
      })),
    { label: delta > 0 ? "увеличение отступа" : "уменьшение отступа" },
  );
}

const textAlign = (align: TextAlign) => () => {
  if (textEditing.active() || selectedObjects().some((o) => objectText(o) || o.content.type === "table")) formatParagraph({ align });
};

const arrange = (action: LayerAction) => () => (objectsIdle() ? layer(action) : undefined);
const alignTo = (edge: AlignEdge) => () => (objectsIdle() ? alignSelection(edge) : undefined);

function setLocked(locked: boolean) {
  if (!objectsIdle() || !selectedObjects().length) return;
  return updateObjects((o) => ({ ...o, locked }), { label: locked ? "закрепление" : "открепление" });
}

function flip(axis: "flipHorizontal" | "flipVertical") {
  if (!objectsIdle() || !canTurn(selectedObjects())) return;
  return updateObjects((o) => (o.locked || o.content.type === "audio" ? o : { ...o, [axis]: !o[axis] }), {
    label: axis === "flipHorizontal" ? "переворот горизонтально" : "переворот вертикально",
  });
}

/** Пункты «Изображения» — у одной выбранной незакреплённой картинки. */
function maskImage(run: (id: string) => void | Promise<void>) {
  const [o, ...rest] = selectedObjects();
  if (o && !rest.length && o.content.type === "image" && !o.locked) return run(o.id);
}

const HANDLERS: [MenuId, () => unknown][] = [
  ["slide.skip", toggleSkip],
  ["slide.expand", () => collapseCurrent(false)],
  ["slide.expandAll", () => collapseAll(false)],
  ["slide.collapse", () => collapseCurrent(true)],
  ["slide.collapseAll", () => collapseAll(true)],
  ["slide.numbersOnAll", numbersOnAll],
  ["slide.goNext", () => go("next")],
  ["slide.goPrevious", () => go("previous")],
  ["slide.goFirst", () => go("first")],
  ["slide.goLast", () => go("last")],
  ["slide.goTo", () => (slides().length ? askGoToSlide() : undefined)],
  ["format.bold", () => toggleChar("bold")],
  ["format.italic", () => toggleChar("italic")],
  ["format.underline", () => toggleChar("underline")],
  ["format.strikethrough", () => toggleChar("strikethrough")],
  ["format.showFonts", showFontPanel],
  ["format.replaceFonts", askReplaceFonts],
  ["help.shortcuts", showShortcuts],
  ["format.fontBigger", () => fontStep(1)],
  ["format.spacing.none", () => formatChar({ letterSpacing: 0 })],
  ["format.spacing.tighter", () => spacingStep(-1)],
  ["format.spacing.looser", () => spacingStep(1)],
  ["format.baseline.raise", () => baselineStep(1)],
  ["format.baseline.lower", () => baselineStep(-1)],
  ...Object.entries(SCRIPT_ITEMS).map(([v, id]) => [id, () => setScript(v as TextScript)] as [MenuId, () => unknown]),
  ...Object.entries(LIGATURE_ITEMS).map(([v, id]) => [id, () => formatChar({ ligatures: v as Ligatures })] as [MenuId, () => unknown]),
  ...Object.entries(CAPS_ITEMS).map(([v, id]) => [id, () => formatChar({ capitalization: v as Capitalization })] as [MenuId, () => unknown]),
  ["format.fontSmaller", () => fontStep(-1)],
  ["format.copyStyle", copyStyle],
  ["format.pasteStyle", pasteStyle],
  ["format.copyAnimation", copyAnimation],
  ["format.pasteAnimation", pasteAnimation],
  ["format.highlightRules", openHighlightRules],
  ["format.reapplyLayout", reapplyLayout],
  ["format.editMask", () => maskImage((id) => startImageMode("mask", id))],
  ["format.resetMask", () => maskImage((id) => editImages([id], "mask-reset", withoutMask, true, "Сбросить маску"))],
  ["format.removeBackground", () => maskImage(() => removeBackground(selectedObjects()[0]))],
  ["format.resetBackground", () => maskImage((id) => resetBackground([id]))],
  ...MASK_SHAPES.map(
    (m): [MenuId, () => unknown] => [
        `format.maskShape.${m.id}` as MenuId,
        // Как в Keynote: после выбора фигуры сразу открывается правка маски.
        () => maskImage(async (id) => {
          await editImages([id], "mask-shape", (o) => withMaskShape(o, m.geometry), true, "маскирование фигурой");
          startImageMode("mask", id);
        }),
      ],
  ),
  ["app.settings", () => openAppSettings()],
  ["format.optimizeMovie", () => void optimizeSelectedMovies()],
  ["format.editPoints", () => startPointEdit()],
  ["format.resetHandles", () => (objectsIdle() ? resetHandlesOfSelection() : undefined)],
  ["format.saveToMyShapes", () => (objectsIdle() ? saveSelectionToMyShapes() : undefined)],
  ["format.link.slide", () => addLink()],
  ["format.link.web", () => addLink(newLink("webPage"))],
  ["format.link.email", () => addLink(newLink("email"))],
  ["format.link.phone", () => addLink(newLink("phone"))],
  ["format.editLink", () => editLink()],
  ["format.removeLink", removeLinks],
  ["format.breakApart", () => (objectsIdle() ? breakApartSelection() : undefined)],
  ["format.toggleLineType", () => (objectsIdle() ? toggleLineTypeOfSelection() : undefined)],
  ["format.combine.unite", () => (objectsIdle() ? combineSelection("unite") : undefined)],
  ["format.combine.intersect", () => (objectsIdle() ? combineSelection("intersect") : undefined)],
  ["format.combine.subtract", () => (objectsIdle() ? combineSelection("subtract") : undefined)],
  ["format.combine.exclude", () => (objectsIdle() ? combineSelection("exclude") : undefined)],
  ["format.pointSharp", () => setSelectedNodeKind("sharp")],
  // Вершина Безье у нас — та же гладкая точка с ручками, что и округлая.
  ["format.pointRound", () => setSelectedNodeKind("round")],
  ["format.pointBezier", () => setSelectedNodeKind("round")],
  ["format.alignLeft", textAlign("left")],
  ["format.alignCenter", textAlign("center")],
  ["format.alignRight", textAlign("right")],
  ["format.alignJustify", textAlign("justify")],
  ["format.alignAuto", () => {
    if (textEditing.active() || selectedObjects().some((o) => o.content.type === "table")) formatParagraph({ align: "auto" });
  }],
  ["format.indentMore", () => indent(1)],
  ["table.merge", () => runTableCommand("merge")],
  ["table.unmerge", () => runTableCommand("unmerge")],
  ["table.toText", () => runTableCommand("toText")],
  ["table.distributeRows", () => runTableCommand("distributeRows")],
  ["table.distributeColumns", () => runTableCommand("distributeColumns")],
  ...LINE_ITEMS.map(([id, cmd]) => [id, () => runTableCommand(cmd)] as [MenuId, () => unknown]),
  ...HEADER_PARTS.flatMap((part) => HEADER_COUNTS.map((n) => [headerItem(part, n), () => setTableHeaderCount(part, n)] as [MenuId, () => unknown])),
  ["table.fitRows", () => fitSelectedToContent("rows")],
  ["table.fitColumns", () => fitSelectedToContent("columns")],
  ...SELECT_ITEMS.map(([id, kind]) => [id, () => selectTableCells(kind)] as [MenuId, () => unknown]),
  ["format.indentLess", () => indent(-1)],
  ["format.reverseDirection", () => reverseTextDirection()],
  ["arrange.front", arrange("front")],
  ["arrange.forward", arrange("forward")],
  ["arrange.backward", arrange("backward")],
  ["arrange.back", arrange("back")],
  ["arrange.alignLeft", alignTo("left")],
  ["arrange.alignCenter", alignTo("center")],
  ["arrange.alignRight", alignTo("right")],
  ["arrange.alignTop", alignTo("top")],
  ["arrange.alignMiddle", alignTo("middle")],
  ["arrange.alignBottom", alignTo("bottom")],
  ["arrange.distributeH", () => (objectsIdle() ? distributeSelection("horizontal") : undefined)],
  ["arrange.distributeV", () => (objectsIdle() ? distributeSelection("vertical") : undefined)],
  ["arrange.distributeEven", () => (objectsIdle() ? distributeSelection("even") : undefined)],
  ["arrange.flipH", () => flip("flipHorizontal")],
  ["arrange.flipV", () => flip("flipVertical")],
  ["arrange.lock", () => setLocked(true)],
  ["arrange.unlock", () => setLocked(false)],
  ["arrange.group", () => (objectsIdle() ? groupSelection() : undefined)],
  ["arrange.ungroup", () => (objectsIdle() ? ungroupSelection() : undefined)],
];

export function registerSlideFormatArrangeMenu(): void {
  for (const [id, run] of HANDLERS) registerMenuHandler(id, async () => void (await run()));
}
