// Какие пункты меню «Слайд», «Формат», «Расстановка» сейчас доступны, как в Keynote:
// без выделения объектов почти всё серое. Подпись «Пропустить» меняется на «Не пропускать».
import type { CommentColor } from "../../bindings/CommentColor";
import { AUTHOR_COLORS } from "./comments";
import type { Build } from "../../bindings/Build";
import type { ObjectStyle } from "../../bindings/ObjectStyle";
import type { SlideObject } from "../../bindings/SlideObject";
import type { TextAlign } from "../../bindings/TextAlign";
import type { Capitalization } from "../../bindings/Capitalization";
import type { Ligatures } from "../../bindings/Ligatures";
import type { TextScript } from "../../bindings/TextScript";
import type { MenuId } from "../../core/menu";
import { canBreakApart, canCombine, canDistribute, canGroup, canTurn, canUngroup } from "./arrange";
import { canComment } from "./comments";
import { canToggleLineType } from "./objects";
import { canResetHandles } from "./resetHandles";
import { MASK_SHAPES } from "./imageMask";
import { hasTableBody, QUICK_FORMULAS } from "./quickFormula";
import { groupHidden, hasGroup } from "./slideGroups";

export interface MenuSlide {
  id: string;
  indent: number;
  collapsed: boolean;
  skipped: boolean;
}

export interface MenuInput {
  /** Документ — черновик «Без названия N» или ещё без файла: «Сохранить» спросит имя и место. */
  draft?: boolean;
  /** Файл документа — пакет («Файл › Дополнения › Изменить тип файла»). */
  package?: boolean;
  slides: MenuSlide[];
  current: string | null;
  /** Слайды, к которым относятся пункты «Слайд» (выбранные в ленте или текущий). */
  selectedSlides: string[];
  /** Выбранные объекты текущего слайда. */
  objects: SlideObject[];
  /** Система умеет вырезать предмет («Удалить фон»: macOS 14 или новее); `false` — пункт серый. */
  backgroundRemoval?: boolean;
  /** Шаги анимации текущего слайда. */
  builds: Build[];
  /** Идёт ввод текста в объекте или ячейке. */
  typing: boolean;
  layoutMode: boolean;
  styleCopied: boolean;
  /** В буфере стиль ячейки таблицы («Скопировать стиль» при выбранной ячейке). */
  cellStyleCopied: boolean;
  /** В буфере стиль текста («Скопировать стиль» во время ввода). */
  textStyleCopied?: boolean;
  /** Выбраны ячейки таблицы (не вся таблица). */
  cellSelected: boolean;
  animationCopied: boolean;
  /** Выравнивание выделенного текста (`mixed` — разное): у этого пункта «Текста» галочка. */
  align?: TextAlign | "mixed";
  /** Начертания, которые есть у всего выделенного текста: у этих пунктов «Шрифта» галочка. */
  chars?: Partial<Record<CharMark, boolean>>;
  /** «Лигатура» и «Прописные» всего выделенного текста: у этих пунктов «Шрифта» галочка. */
  gear?: { script?: TextScript | "mixed"; ligatures?: Ligatures | "mixed"; caps?: Capitalization | "mixed" };
  /** Что показано в окне — для галочек и подписей «Вида». */
  view?: WindowView;
  /** На текущем слайде есть объекты («Изменить масштаб под размер содержимого»). */
  slideHasObjects?: boolean;
  /** На текущем слайде есть свои направляющие («Вид › Направляющие › Очистить все направляющие на слайде»). */
  hasSlideGuides?: boolean;
  /** В документе есть комментарии (для «Следующий/Предыдущий комментарий»). */
  hasComments?: boolean;
  /** Свой «Авторский цвет» (галочка в «Вид › Комментарии › Авторский цвет»). */
  authorColor?: CommentColor;
  /** Фокус в ленте слайдов: «Удалить», «Дублировать», «Скопировать» относятся к выбранным слайдам. */
  navigatorFocus?: boolean;
  /** Фокус в поле ввода окна (инспектор и т. п.): «Вырезать» и «Скопировать» работают с его текстом. */
  fieldFocused?: boolean;
  /** Есть что отменить и что повторить в истории документа. */
  canUndo?: boolean;
  canRedo?: boolean;
  /** Подписи «Правка › Отменить …» и «Повторить …» из истории документа, как у Keynote. */
  undoTitle?: string;
  redoTitle?: string;
  /** Открыта панель поиска: «Скрыть панель поиска» и «Перейти к выбранному». */
  findPanelOpen?: boolean;
  /** Выделен кусок текста: «Найти выбранное», «Использовать выбранное для замены». */
  textSelected?: boolean;
  /** Что сейчас можно сделать с выбранной таблицей или её ячейками (меню «Таблица»). */
  table?: { merge: boolean; unmerge: boolean; toText: boolean; distributeRows: boolean; distributeColumns: boolean };
  /** Остальные пункты «Формат › Таблица»: доступность, подписи по выбору, флажки числа заголовков. */
  tableMenu?: { enabled: Partial<Record<MenuId, boolean>>; titles: Partial<Record<MenuId, string>>; checked: Partial<Record<MenuId, boolean>> };
  /** Идёт правка точек фигуры и выбрана точка: «Сделать острой / округлой вершиной». */
  penNodeSelected?: boolean;
  /** Заполнители текущего слайда отличаются от его макета: «Повторно применить макет к слайду» что-то изменит. */
  slideDiffersFromLayout?: boolean;
}

export interface WindowView {
  /** Открытая вкладка инспектора; нет — инспектор скрыт. */
  inspector: "format" | "animate" | "document" | null;
  navigatorHidden: boolean;
  /** «Вид › Световой стол». */
  lightTable?: boolean;
  /** «Вид › Структура». */
  outline?: boolean;
  toolbarHidden: boolean;
  /** Масштаб «Подогнать размер слайда». */
  fit?: boolean;
  /** Масштаб 100 % («Реальный размер»). */
  actualSize?: boolean;
  autoCenter?: boolean;
  /** Под слайдом открыта панель заметок докладчика. */
  notesShown?: boolean;
  objectListShown?: boolean;
  /** «Вид › Показать линейки». */
  rulersShown?: boolean;
  /** «Вид › Направляющие › Скрыть направляющие» нажат. */
  guidesHidden?: boolean;
  /** «Вид › Направляющие › Показать направляющие на макете слайда» нажат. */
  layoutGuidesShown?: boolean;
  /** «Вид › Комментарии › Скрыть комментарии» нажат. */
  commentsHidden?: boolean;
  /** Включён ли предпросмотр видеотрансляции с камеры. */
  liveVideoPreview?: boolean;
}

export type CharMark = "bold" | "italic" | "underline" | "strikethrough";

export interface MenuState {
  enabled: Partial<Record<MenuId, boolean>>;
  titles: Partial<Record<MenuId, string>>;
  checked: Partial<Record<MenuId, boolean>>;
}

const ALIGN_ITEMS: Record<TextAlign, MenuId> = {
  left: "format.alignLeft",
  center: "format.alignCenter",
  right: "format.alignRight",
  justify: "format.alignJustify",
  auto: "format.alignAuto",
};

const CHAR_MARKS: CharMark[] = ["bold", "italic", "underline", "strikethrough"];

/** Пункты подменю «Шрифта» из шестерёнки Keynote; значение поля → пункт с галочкой. */
export const SCRIPT_ITEMS: Record<TextScript, MenuId> = { none: "format.baseline.default", superscript: "format.baseline.super", subscript: "format.baseline.sub" };
export const LIGATURE_ITEMS: Record<Ligatures, MenuId> = { default: "format.ligature.default", none: "format.ligature.none", all: "format.ligature.all" };
export const CAPS_ITEMS: Record<Capitalization, MenuId> = { none: "format.caps.none", allCaps: "format.caps.all", smallCaps: "format.caps.small", titleCase: "format.caps.title", startCase: "format.caps.start" };
const GEAR_ITEMS: MenuId[] = [
  "format.spacing.none", "format.spacing.tighter", "format.spacing.looser", "format.baseline.raise", "format.baseline.lower",
  ...Object.values(SCRIPT_ITEMS), ...Object.values(LIGATURE_ITEMS), ...Object.values(CAPS_ITEMS),
];

/** Стиль объекта для «Скопировать стиль»; у картинок, таблиц и групп его нет. */
export function objectStyle(o: SlideObject): ObjectStyle | undefined {
  const c = o.content;
  if (c.type !== "text" && c.type !== "shape") return undefined;
  return { fill: c.fill, stroke: c.stroke, shadow: o.shadow, reflection: o.reflection, textColor: c.text?.charStyle.color };
}

const hasText = (o: SlideObject) => o.content.type === "text" || o.content.type === "shape";
const hasVideoObject = (o: SlideObject): boolean =>
  o.content.type === "video" || (o.content.type === "group" && o.content.objects.some(hasVideoObject));

export function menuState(i: MenuInput): MenuState {
  const at = i.slides.findIndex((s) => s.id === i.current);
  const slide = at >= 0 ? i.slides[at] : undefined;
  const slideMode = Boolean(slide) && !i.layoutMode;
  const hidden = groupHidden(i.slides);
  const visible = i.slides.filter((s) => !hidden.has(s.id));
  const pos = visible.findIndex((s) => s.id === i.current);
  const groups = i.slides.filter((_, k) => hasGroup(i.slides, k));
  const ownGroup = slideMode && hasGroup(i.slides, at);
  const chosen = i.slides.filter((s) => i.selectedSlides.includes(s.id));
  const allSkipped = chosen.length > 0 && chosen.every((s) => s.skipped);

  const objects = i.typing ? [] : i.objects;
  const free = objects.filter((o) => !o.locked);
  const single = i.objects.length === 1 ? i.objects[0] : undefined;
  const text = i.typing || i.objects.some(hasText);
  const table = i.objects.some((o) => o.content.type === "table");
  // Как в Keynote: у выбранной таблицы или ячеек шрифт и выравнивание доступны, отступы — нет.
  const align = text || table;

  // Как у Keynote: без выбора «Вырезать», «Скопировать», «Удалить», «Дублировать» серые.
  const slidesChosen = Boolean(i.navigatorFocus) && i.selectedSlides.length > 0;
  const chosenAnything = objects.length > 0 || (i.cellSelected && !i.typing) || slidesChosen;
  const textField = i.typing || Boolean(i.fieldFocused);

  const maskable = !i.typing && objects.length === 1 && objects[0].content.type === "image" && !objects[0].locked;
  // «Разрешить изменения»: одна незакреплённая фигура, не линия.
  const pointEditable = objects.length === 1 && objects[0].content.type === "shape" && objects[0].content.geometry?.type !== "line" && !objects[0].locked;
  const enabled: MenuState["enabled"] = {
    "edit.undo": textField || (i.canUndo ?? false),
    // Версии копятся у сохранённого файла; у черновика их нет.
    "file.browseVersions": !i.draft,
    // Как у Keynote: пункты выбранного текста серые без выделения, пункты панели — без панели.
    "edit.findHide": Boolean(i.findPanelOpen),
    "edit.jumpToSelection": Boolean(i.findPanelOpen),
    "edit.findSelection": Boolean(i.textSelected),
    "edit.useSelectionForReplace": Boolean(i.textSelected),
    "edit.redo": textField || (i.canRedo ?? false),
    "edit.cut": textField || chosenAnything,
    "edit.copy": textField || chosenAnything,
    "edit.delete": !textField && chosenAnything,
    "edit.duplicate": !textField && (objects.length > 0 || slidesChosen),
    "slide.skip": slideMode && chosen.length > 0,
    "slide.expand": ownGroup && Boolean(slide?.collapsed),
    "slide.expandAll": slideMode && groups.some((s) => s.collapsed),
    "slide.collapse": ownGroup && !slide?.collapsed,
    "slide.collapseAll": slideMode && groups.some((s) => !s.collapsed),
    "slide.numbersOnAll": slideMode,
    "slide.goNext": pos >= 0 && pos < visible.length - 1,
    "slide.goPrevious": pos > 0,
    "slide.goFirst": pos > 0,
    "slide.goLast": pos >= 0 && pos < visible.length - 1,
    "slide.goTo": slideMode,
    "format.bold": align,
    "format.italic": align,
    "format.underline": align,
    "format.strikethrough": align,
    // Как в Keynote: кегль меняется и без выделения (тогда ничего не происходит).
    "format.showFonts": true,
    "format.replaceFonts": true,
    "format.fontBigger": true,
    "format.fontSmaller": true,
    ...Object.fromEntries(GEAR_ITEMS.map((id) => [id, align])),
    "format.alignLeft": align,
    "format.alignCenter": align,
    "format.alignRight": align,
    "format.alignJustify": align,
    "help.shortcuts": true,
    "format.alignAuto": table,
    "format.indentMore": text,
    "table.merge": !i.typing && Boolean(i.table?.merge),
    "table.unmerge": !i.typing && Boolean(i.table?.unmerge),
    "table.toText": !i.typing && Boolean(i.table?.toText),
    "table.distributeRows": !i.typing && Boolean(i.table?.distributeRows),
    "table.distributeColumns": !i.typing && Boolean(i.table?.distributeColumns),
    ...i.tableMenu?.enabled,
    "format.indentLess": text,
    "format.reverseDirection": text,
    // Как у Keynote: во время ввода «Скопировать стиль» берёт стиль текста под курсором,
    // а стиль текста вставляется и при вводе, и в текст выбранных объектов.
    "format.copyStyle": i.typing || i.cellSelected || Boolean(single && objectStyle(single)),
    "format.pasteStyle":
      (i.textStyleCopied ? i.typing || free.some(hasText) : false) ||
      (i.styleCopied && free.some((o) => objectStyle(o))) ||
      (i.cellStyleCopied && !i.typing && table),
    "format.copyAnimation": !i.typing && Boolean(single && i.builds.some((b) => b.object === single.id)),
    "format.pasteAnimation": i.animationCopied && free.length > 0,
    "format.highlightRules": table,
    // Как в Keynote: «к слайду» серый на нетронутом слайде; «к выбранному» доступен при любом выбранном объекте.
    "format.reapplyLayout": slideMode && (i.typing || objects.length > 0 || Boolean(i.slideDiffersFromLayout)),
    // «Изображение»: одна картинка, не закреплённая, не во время ввода текста.
    "format.editMask": maskable,
    "format.resetMask": maskable,
    "format.removeBackground": maskable && i.backgroundRemoval !== false,
    // «Сбросить фон» — только когда фон уже удалён.
    "format.resetBackground": maskable && hasRemovedBackground(objects[0]),
    ...Object.fromEntries(MASK_SHAPES.map((m) => [`format.maskShape.${m.id}`, maskable])),
    // «Формат › Фильм › Оптимизировать для iPhone и iPad»: доступен, если выбран фильм (в том числе внутри группы).
    "format.optimizeMovie": !i.typing && free.some(hasVideoObject),
    // «Соединительная прямая/кривая», как в Keynote: на слайде всегда; два выбранных объекта — соединяет их, иначе свободная линия.
    "insert.connectionLine": slideMode,
    "insert.connectionCurve": slideMode,
    "insert.connectionElbow": slideMode,
    "insert.recordAudio": slideMode,
    // «Разрыв строки» — только при вводе текста, как в Keynote.
    "insert.lineBreak": i.typing,
    "insert.comment": slideMode && canComment(objects),
    // Как в Keynote: «Сумма» и другие — у выбранных ячеек и у таблицы целиком; «Редактировать формулу…» — только у ячеек.
    ...Object.fromEntries(QUICK_FORMULAS.map((f) => [`insert.formula.${f}`, !i.typing && (i.cellSelected || (objects.length === 1 && objects[0].content.type === "table" && hasTableBody(objects[0].content)))])),
    "insert.formula.edit": i.cellSelected && !i.typing,
    "insert.webVideo": slideMode,
    "insert.liveVideo": slideMode,
    "format.editPoints": pointEditable,
    "format.breakApart": canBreakApart(objects),
    // Ссылки, как в Keynote: на слайде у незакреплённых объектов; «Редактировать» и «Удалить» — если ссылка уже есть.
    "format.link.slide": slideMode && free.length > 0,
    "format.link.web": slideMode && free.length > 0,
    "format.link.email": slideMode && free.length > 0,
    "format.link.phone": slideMode && free.length > 0,
    "format.editLink": slideMode && free.some((o) => o.link),
    "format.removeLink": slideMode && free.some((o) => o.link),
    "format.toggleLineType": canToggleLineType(objects),
    "format.resetHandles": canResetHandles(objects),
    // «Сохранить в Моих фигурах»: одна фигура, как у Keynote.
    "format.saveToMyShapes": !i.typing && objects.length === 1 && objects[0].content.type === "shape",
    // «Объединить» и другие: две и больше замкнутых фигуры, как у Keynote.
    "format.combine.unite": canCombine(objects),
    "format.combine.intersect": canCombine(objects),
    "format.combine.subtract": canCombine(objects),
    "format.combine.exclude": canCombine(objects),
    "format.pointSharp": Boolean(i.penNodeSelected),
    "format.pointRound": Boolean(i.penNodeSelected),
    "format.pointBezier": Boolean(i.penNodeSelected),
    "arrange.front": free.length > 0,
    "arrange.forward": free.length > 0,
    "arrange.backward": free.length > 0,
    "arrange.back": free.length > 0,
    "arrange.alignLeft": free.length >= 2,
    "arrange.alignCenter": free.length >= 2,
    "arrange.alignRight": free.length >= 2,
    "arrange.alignTop": free.length >= 2,
    "arrange.alignMiddle": free.length >= 2,
    "arrange.alignBottom": free.length >= 2,
    "arrange.distributeH": canDistribute(free),
    "arrange.distributeV": canDistribute(free),
    "arrange.distributeEven": canDistribute(free),
    "arrange.flipH": canTurn(objects),
    "arrange.flipV": canTurn(objects),
    "arrange.lock": free.length > 0,
    "arrange.unlock": objects.some((o) => o.locked),
    "arrange.group": canGroup(objects),
    "arrange.ungroup": canUngroup(objects),
    // «Правка», как у Keynote: «Очистить все» — у выбранных ячеек, «Выбрать родительский объект» —
    // из текста объекта или ячейки, «Отменить выбор» — всегда на слайде, даже без выбора.
    "edit.clearAll": i.cellSelected && !i.typing,
    "edit.deselectAll": i.typing || Boolean(slide),
    "edit.selectParent": i.typing || i.cellSelected,
    "view.zoomSelection": i.objects.length > 0,
    "view.zoomContent": Boolean(slide) && (i.slideHasObjects ?? false),
    // «Вид › Направляющие» у Keynote 14.5 (k100): показ — всегда (записи нет), «Очистить все» — только при своих направляющих на слайде.
    "view.clearGuides": Boolean(slide) && (i.hasSlideGuides ?? false),
    // Как у Keynote: переходы ходят по кругу и серые без комментариев или когда они скрыты.
    "view.nextComment": (i.hasComments ?? false) && !(i.view?.commentsHidden ?? false),
    "view.previousComment": (i.hasComments ?? false) && !(i.view?.commentsHidden ?? false),
    // Как у Keynote: при 100 % «Реальный размер» серый; «Автоцентрировать» — вне «По размеру окна».
    ...(i.view && { "view.actualSize": !i.view.actualSize, "view.autoCenter": !(i.view.fit ?? false) }),
  };
  const view = i.view;
  return {
    enabled,
    titles: {
      "slide.skip": allSkipped ? "Не пропускать" : "Пропустить",
      // В поле ввода окна пункты отменяют правку поля, а не шаг истории.
      "edit.undo": i.fieldFocused && !i.typing ? "Отменить" : i.undoTitle || "Отменить",
      "edit.redo": i.fieldFocused && !i.typing ? "Повторить" : i.redoTitle || "Повторить",
      ...i.tableMenu?.titles,
      // Во время ввода у Keynote — «к выбранному», как при выбранном объекте.
      "format.reapplyLayout": i.typing || objects.length ? "Повторно применить макет к выбранному" : "Повторно применить макет к слайду",
      ...(view && {
        "view.inspectorToggle": view.inspector ? "Скрыть окно Инспектора" : "Показать окно Инспектора",
        "view.toolbar": view.toolbarHidden ? "Показать панель инструментов" : "Скрыть панель инструментов",
        "view.notes": view.notesShown ? "Скрыть заметки докладчика" : "Показать заметки докладчика",
        "view.rulers": view.rulersShown ? "Скрыть линейки" : "Показать линейки",
        "view.guides": view.guidesHidden ? "Показать направляющие" : "Скрыть направляющие",
        "view.layoutGuides": view.layoutGuidesShown ? "Скрыть направляющие на макете слайда" : "Показать направляющие на макете слайда",
        "view.objectList": view.objectListShown ? "Скрыть список объектов" : "Показать список объектов",
        "view.comments": view.commentsHidden ? "Показать комментарии" : "Скрыть комментарии",
        "view.liveVideoPreview": view.liveVideoPreview ? "Скрыть предпросмотр видеотрансляции" : "Показать предпросмотр видеотрансляции",
      }),
    },
    checked: {
      "file.typeSingle": !i.package,
      ...i.tableMenu?.checked,
      "file.typePackage": i.package === true,
      ...Object.fromEntries(Object.entries(ALIGN_ITEMS).map(([align, id]) => [id, i.align === align])),
      ...Object.fromEntries(CHAR_MARKS.map((k) => [`format.${k}`, i.chars?.[k] === true])),
      ...Object.fromEntries(Object.entries(SCRIPT_ITEMS).map(([v, id]) => [id, i.gear?.script === v])),
      ...Object.fromEntries(Object.entries(LIGATURE_ITEMS).map(([v, id]) => [id, i.gear?.ligatures === v])),
      ...Object.fromEntries(Object.entries(CAPS_ITEMS).map(([v, id]) => [id, i.gear?.caps === v])),
      ...Object.fromEntries(AUTHOR_COLORS.map(({ color }) => [`view.authorColor.${color}`, (i.authorColor ?? "yellow") === color])),
      ...(view && {
        "view.inspectorFormat": view.inspector === "format",
        "view.inspectorAnimate": view.inspector === "animate",
        "view.inspectorDocument": view.inspector === "document",
        "view.navigator": !view.lightTable && !view.outline && !view.navigatorHidden,
        "view.slideOnly": !view.lightTable && view.navigatorHidden,
        "view.lightTable": view.lightTable ?? false,
        "view.outline": !view.lightTable && !view.navigatorHidden && (view.outline ?? false),
        "view.fitSlide": view.fit ?? false,
        "view.autoCenter": view.autoCenter ?? true,
      }),
    },
  };
}

const hasRemovedBackground = (o: SlideObject) => o.content.type === "image" && Boolean(o.content.originalMedia);
