import { describe, expect, test } from "vitest";
import type { SlideObject } from "../../bindings/SlideObject";
import { type MenuInput, menuState } from "./menuState";
import { newTable } from "./table";

const slide = (id: string, indent = 0, collapsed = false, skipped = false) => ({ id, indent, collapsed, skipped });
const obj = (id: string, type: "shape" | "image" | "group" | "table" | "video" = "shape", locked = false) =>
  ({ id, locked, content: type === "table" ? { type, ...newTable(3, 2, { columnWidth: 100, rowHeight: 30 }) } : { type, fill: { type: "none" } } }) as unknown as SlideObject;

const input = (patch: Partial<MenuInput> = {}): MenuInput => ({
  slides: [slide("s1"), slide("s2")],
  current: "s1",
  selectedSlides: ["s1"],
  objects: [],
  builds: [],
  typing: false,
  layoutMode: false,
  styleCopied: false,
  cellStyleCopied: false,
  cellSelected: false,
  animationCopied: false,
  ...patch,
});

describe("«Правка › Отменить …» и «Повторить …», как в Keynote", () => {
  test("подписи берутся из истории документа", () => {
    const t = menuState(input({ canUndo: true, canRedo: true, undoTitle: "Отменить вставку", redoTitle: "Повторить перемещение слайда" })).titles;
    expect([t["edit.undo"], t["edit.redo"]]).toEqual(["Отменить вставку", "Повторить перемещение слайда"]);
  });

  test("без истории — просто «Отменить» и «Повторить»", () => {
    const t = menuState(input()).titles;
    expect([t["edit.undo"], t["edit.redo"]]).toEqual(["Отменить", "Повторить"]);
  });

  test("в поле ввода окна пункты отменяют правку поля, а не шаг истории", () => {
    const t = menuState(input({ fieldFocused: true, undoTitle: "Отменить вставку", redoTitle: "Повторить удаление" })).titles;
    expect([t["edit.undo"], t["edit.redo"]]).toEqual(["Отменить", "Повторить"]);
  });
});

describe("доступность пунктов меню, как в Keynote", () => {
  test("без выделения объектов «Формат» и «Расстановка» серые, слайдовые пункты — нет", () => {
    const { enabled } = menuState(input());
    const on = Object.entries(enabled).filter(([, v]) => v).map(([k]) => k);
    expect(on.sort()).toEqual(["edit.deselectAll", "file.browseVersions", "format.fontBigger", "format.fontSmaller", "format.replaceFonts", "format.showFonts", "help.shortcuts", "insert.comment", "insert.connectionCurve", "insert.connectionElbow", "insert.connectionLine", "insert.liveVideo", "insert.recordAudio", "insert.webVideo", "slide.goLast", "slide.goNext", "slide.goTo", "slide.numbersOnAll", "slide.skip"]);
    expect(menuState(input({ layoutMode: true })).enabled["insert.recordAudio"]).toBe(false);
    expect(menuState(input({ layoutMode: true })).enabled["insert.webVideo"]).toBe(false);
    expect(menuState(input({ layoutMode: true })).enabled["insert.liveVideo"]).toBe(false);
  });

  test("«Вставить › Формула», как в Keynote: у ячеек и таблицы целиком; «Редактировать формулу…» — только у ячеек", () => {
    const e = (patch: Partial<MenuInput>) => menuState(input(patch)).enabled;
    expect([e({})["insert.formula.sum"], e({})["insert.formula.edit"]]).toEqual([false, false]);
    expect([e({ objects: [obj("t", "table")] })["insert.formula.sum"], e({ objects: [obj("t", "table")] })["insert.formula.edit"]]).toEqual([true, false]);
    expect([e({ objects: [obj("t", "table")], cellSelected: true })["insert.formula.product"], e({ objects: [obj("t", "table")], cellSelected: true })["insert.formula.edit"]]).toEqual([true, true]);
    expect(e({ objects: [obj("a")] })["insert.formula.sum"]).toBe(false);
    // Таблица из одних заголовков и итогов: формуле для всей таблицы негде стоять — пункт серый.
    const bodyless = obj("t", "table");
    Object.assign(bodyless.content, { headerRows: 2, footerRows: 1 });
    expect(e({ objects: [bodyless] })["insert.formula.sum"]).toBe(false);
    expect([e({})["insert.lineBreak"], e({ typing: true })["insert.lineBreak"]]).toEqual([false, true]);
  });

  test("«Вставить › Комментарий» серый, когда выбрана таблица, как у Keynote", () => {
    const e = (patch: Partial<MenuInput>) => menuState(input(patch)).enabled["insert.comment"];
    expect([e({}), e({ objects: [obj("a")] })]).toEqual([true, true]);
    expect([e({ objects: [obj("t", "table")] }), e({ objects: [obj("t", "table")], cellSelected: true }), e({ objects: [obj("a"), obj("t", "table")] })]).toEqual([false, false, false]);
  });

  test("«Повторно применить макет» серый на нетронутом слайде, как у Keynote; подпись по выделению", () => {
    expect(menuState(input()).enabled["format.reapplyLayout"]).toBe(false);
    expect(menuState(input({ slideDiffersFromLayout: true })).enabled["format.reapplyLayout"]).toBe(true);
    expect(menuState(input({ objects: [obj("a")] })).enabled["format.reapplyLayout"]).toBe(true);
    expect(menuState(input({ layoutMode: true, slideDiffersFromLayout: true })).enabled["format.reapplyLayout"]).toBe(false);
    expect(menuState(input()).titles["format.reapplyLayout"]).toBe("Повторно применить макет к слайду");
    expect(menuState(input({ objects: [obj("a")] })).titles["format.reapplyLayout"]).toBe("Повторно применить макет к выбранному");
  });

  test("«Сохранить…» подписан в меню раз и навсегда, как у Keynote: у черновика и у сохранённого файла одинаково", () => {
    expect(menuState(input({ draft: true })).titles["file.save"]).toBeUndefined();
    expect(menuState(input({ draft: false })).titles["file.save"]).toBeUndefined();
    expect(menuState(input({ draft: true })).enabled["file.browseVersions"]).toBe(false);
    expect(menuState(input({ draft: false })).enabled["file.browseVersions"]).toBe(true);
  });

  test("подпись «Пропустить» у пропущенных слайдов — «Не пропускать»", () => {
    expect(menuState(input()).titles["slide.skip"]).toBe("Пропустить");
    expect(menuState(input({ slides: [slide("s1", 0, false, true)] })).titles["slide.skip"]).toBe("Не пропускать");
  });

  test("развернуть и свернуть — только у слайдов с группой", () => {
    const slides = [slide("s1", 0, true), slide("s2", 1), slide("s3"), slide("s4", 1)];
    const e = menuState(input({ slides })).enabled;
    expect([e["slide.expand"], e["slide.collapse"], e["slide.expandAll"], e["slide.collapseAll"]]).toEqual([true, false, true, true]);
    const flat = menuState(input()).enabled;
    expect([flat["slide.expand"], flat["slide.collapseAll"]]).toEqual([false, false]);
  });

  test("переход: по краям колоды и мимо спрятанных слайдов", () => {
    const slides = [slide("s1", 0, true), slide("s2", 1)];
    const e = menuState(input({ slides })).enabled;
    expect([e["slide.goNext"], e["slide.goPrevious"], e["slide.goLast"]]).toEqual([false, false, false]);
  });

  test("расстановка: слои с одним, выравнивание с двумя, распределение с тремя", () => {
    const one = menuState(input({ objects: [obj("a")] })).enabled;
    expect([one["arrange.front"], one["arrange.alignLeft"], one["arrange.distributeEven"]]).toEqual([true, false, false]);
    const three = menuState(input({ objects: [obj("a"), obj("b"), obj("c")] })).enabled;
    expect([three["arrange.alignLeft"], three["arrange.distributeEven"], three["arrange.group"]]).toEqual([true, true, true]);
  });

  test("закреплённый объект: только «Открепить»", () => {
    const e = menuState(input({ objects: [obj("a", "shape", true)] })).enabled;
    expect([e["arrange.front"], e["arrange.lock"], e["arrange.unlock"], e["arrange.flipH"]]).toEqual([false, false, true, false]);
  });

  test("таблицу Keynote не отражает: с ней в выборе «Зеркально» серые", () => {
    const e = (objects: ReturnType<typeof obj>[]) => menuState(input({ objects })).enabled;
    expect([e([obj("t", "table")])["arrange.flipH"], e([obj("t", "table")])["arrange.flipV"]]).toEqual([false, false]);
    expect(e([obj("a"), obj("t", "table")])["arrange.flipH"]).toBe(false);
    expect(e([obj("a")])["arrange.flipH"]).toBe(true);
  });

  test("пункты «Изображения» — только у одной незакреплённой картинки", () => {
    const e = (objects: ReturnType<typeof obj>[]) => menuState(input({ objects })).enabled;
    expect([e([obj("p", "image")])["format.editMask"], e([obj("p", "image")])["format.maskShape.ellipse"]]).toEqual([true, true]);
    expect(e([obj("a")])["format.resetMask"]).toBe(false);
    expect(e([obj("p", "image", true)])["format.editMask"]).toBe(false);
    expect(e([obj("p", "image"), obj("q", "image")])["format.maskShape.star"]).toBe(false);
  });

  test("«Удалить фон» — у картинки, «Сбросить фон» — только когда фон уже удалён", () => {
    const e = (o: SlideObject) => menuState(input({ objects: [o] })).enabled;
    const plain = obj("p", "image");
    const cut = { ...plain, content: { ...plain.content, originalMedia: "m0" } } as SlideObject;
    expect([e(plain)["format.removeBackground"], e(plain)["format.resetBackground"]]).toEqual([true, false]);
    expect(e(cut)["format.resetBackground"]).toBe(true);
    expect(e(obj("a"))["format.removeBackground"]).toBe(false);
    // macOS ниже 14 или не macOS — вырезать нечем, пункт серый.
    expect(menuState(input({ objects: [plain], backgroundRemoval: false })).enabled["format.removeBackground"]).toBe(false);
  });

  test("«Формат › Фильм › Оптимизировать для iPhone и iPad» — только при выбранном незакреплённом фильме", () => {
    const e = (objects: ReturnType<typeof obj>[]) => menuState(input({ objects })).enabled["format.optimizeMovie"];
    expect(e([])).toBe(false);
    expect(e([obj("p", "image")])).toBe(false);
    expect(e([obj("v", "video")])).toBe(true);
    expect(e([obj("v", "video", true)])).toBe(false);
    expect(e([obj("a"), obj("v", "video")])).toBe(true);
  });

  test("правка точек — у одной фигуры, не линии; вершины — когда выбрана точка", () => {
    const e = (objects: ReturnType<typeof obj>[], penNodeSelected = false) => menuState(input({ objects, penNodeSelected })).enabled;
    expect(e([obj("a")])["format.editPoints"]).toBe(true);
    expect(e([obj("p", "image")])["format.editPoints"]).toBe(false);
    expect(e([obj("a"), obj("b")])["format.editPoints"]).toBe(false);
    expect([e([obj("a")])["format.pointSharp"], e([obj("a")], true)["format.pointRound"]]).toEqual([false, true]);
  });

  test("соединительная линия, как в Keynote, доступна на слайде при любом выделении", () => {
    const e = (objects: ReturnType<typeof obj>[]) => menuState(input({ objects })).enabled["insert.connectionLine"];
    expect([e([]), e([obj("a")]), e([obj("a"), obj("p", "image")]), e([obj("a"), obj("b"), obj("c")])]).toEqual([true, true, true, true]);
    expect(menuState(input({ objects: [] })).enabled["insert.connectionCurve"]).toBe(true);
    expect(menuState(input({ objects: [] })).enabled["insert.connectionElbow"]).toBe(true);
  });

  test("стиль копируется у фигуры, не у картинки; вставка — когда есть что вставить", () => {
    expect(menuState(input({ objects: [obj("a")] })).enabled["format.copyStyle"]).toBe(true);
    expect(menuState(input({ objects: [obj("p", "image")] })).enabled["format.copyStyle"]).toBe(false);
    expect(menuState(input({ objects: [obj("a")] })).enabled["format.pasteStyle"]).toBe(false);
    expect(menuState(input({ objects: [obj("a")], styleCopied: true })).enabled["format.pasteStyle"]).toBe(true);
  });

  test("во время ввода, как у Keynote (замер knQ21): стиль текста копируется и вставляется, макет — «к выбранному»", () => {
    const typing = input({ objects: [obj("a")], typing: true });
    expect(menuState(typing).enabled["format.copyStyle"]).toBe(true);
    expect(menuState(typing).enabled["format.pasteStyle"]).toBe(false);
    expect(menuState({ ...typing, textStyleCopied: true }).enabled["format.pasteStyle"]).toBe(true);
    expect(menuState(input({ objects: [obj("a")], textStyleCopied: true })).enabled["format.pasteStyle"]).toBe(true);
    expect(menuState(input({ objects: [obj("p", "image")], textStyleCopied: true })).enabled["format.pasteStyle"]).toBe(false);
    expect(menuState(typing).titles["format.reapplyLayout"]).toBe("Повторно применить макет к выбранному");
  });

  test("стиль ячейки, как в Keynote: копируется у выбранной ячейки, вставляется в таблицу", () => {
    const t = [obj("t", "table")];
    expect(menuState(input({ objects: t })).enabled["format.copyStyle"]).toBe(false);
    expect(menuState(input({ objects: t, cellSelected: true })).enabled["format.copyStyle"]).toBe(true);
    expect(menuState(input({ objects: t, cellStyleCopied: true })).enabled["format.pasteStyle"]).toBe(true);
    expect(menuState(input({ objects: [obj("a")], cellStyleCopied: true })).enabled["format.pasteStyle"]).toBe(false);
    expect(menuState(input({ objects: t, styleCopied: true })).enabled["format.pasteStyle"]).toBe(false);
  });

  test("«Повторно применить макет к выбранному» доступен при выбранном объекте, как в Keynote", () => {
    expect(menuState(input({ objects: [obj("t", "table")] })).enabled["format.reapplyLayout"]).toBe(true);
  });

  test("анимация копируется только у объекта с шагами", () => {
    const builds = [{ object: "a" }] as never;
    expect(menuState(input({ objects: [obj("a")], builds })).enabled["format.copyAnimation"]).toBe(true);
    expect(menuState(input({ objects: [obj("b")], builds })).enabled["format.copyAnimation"]).toBe(false);
  });

  test("«Таблица › Объединить / Разъединить / Преобразовать в текст» — по выбору таблицы, не при вводе", () => {
    const table = { merge: true, unmerge: false, toText: true, distributeRows: true, distributeColumns: false };
    const on = menuState(input({ objects: [obj("t", "table")], table })).enabled;
    expect([on["table.merge"], on["table.unmerge"], on["table.toText"]]).toEqual([true, false, true]);
    const typing = menuState(input({ objects: [obj("t", "table")], table, typing: true })).enabled;
    expect([typing["table.merge"], typing["table.toText"]]).toEqual([false, false]);
    expect(menuState(input({ objects: [obj("a")] })).enabled["table.toText"]).toBe(false);
  });

  test("«Таблица › Выровнять высоту строк / ширину столбцов» — по выбору ячеек, не при вводе (из меню ячеек убраны, как в Keynote)", () => {
    const table = { merge: false, unmerge: false, toText: true, distributeRows: true, distributeColumns: false };
    const on = menuState(input({ objects: [obj("t", "table")], table })).enabled;
    expect([on["table.distributeRows"], on["table.distributeColumns"]]).toEqual([true, false]);
    const typing = menuState(input({ objects: [obj("t", "table")], table, typing: true })).enabled;
    expect(typing["table.distributeRows"]).toBe(false);
  });

  test("«Автовыровнять ячейки таблицы» — только у таблицы, и при вводе в ячейке", () => {
    expect(menuState(input({ objects: [obj("a")] })).enabled["format.alignAuto"]).toBe(false);
    expect(menuState(input({ objects: [obj("t", "table")] })).enabled["format.alignAuto"]).toBe(true);
    expect(menuState(input({ objects: [obj("t", "table")], typing: true })).enabled["format.alignAuto"]).toBe(true);
  });

  test("у выбранной таблицы или ячеек шрифт и выравнивание доступны, отступы — нет, как в Keynote", () => {
    const e = menuState(input({ objects: [obj("t", "table")] })).enabled;
    const ids = ["format.bold", "format.italic", "format.underline", "format.strikethrough", "format.alignLeft", "format.alignCenter", "format.alignRight", "format.alignJustify", "format.indentMore"] as const;
    expect(ids.map((id) => e[id])).toEqual([true, true, true, true, true, true, true, true, false]);
  });

  test("при вводе текста шрифт и «Скопировать стиль» доступны, расстановка — нет (замер knQ21)", () => {
    const e = menuState(input({ objects: [obj("a")], typing: true })).enabled;
    expect([e["format.bold"], e["arrange.front"], e["format.copyStyle"]]).toEqual([true, false, true]);
  });

  test("в правке макетов слайдовые пункты серые", () => {
    const e = menuState(input({ layoutMode: true })).enabled;
    expect([e["slide.skip"], e["slide.numbersOnAll"], e["format.reapplyLayout"]]).toEqual([false, false, false]);
  });
  test("галочка — у выравнивания выделенного текста, как в Keynote", () => {
    const ids = ["format.alignLeft", "format.alignCenter", "format.alignRight", "format.alignJustify", "format.alignAuto"] as const;
    const marks = (align: MenuInput["align"]) => ids.map((id) => menuState(input({ align })).checked[id] ?? false);
    expect(marks("right")).toEqual([false, false, true, false, false]);
    expect(marks("auto")).toEqual([false, false, false, false, true]);
    expect(marks("mixed")).toEqual([false, false, false, false, false]);
    expect(marks(undefined)).toEqual([false, false, false, false, false]);
  });
  test("галочка в «Изменить тип файла» — у типа документа: один файл или пакет", () => {
    const marks = (pkg: boolean | undefined) => {
      const c = menuState(input({ package: pkg })).checked;
      return [c["file.typeSingle"], c["file.typePackage"]];
    };
    expect(marks(undefined)).toEqual([true, false]);
    expect(marks(true)).toEqual([false, true]);
    expect(marks(false)).toEqual([true, false]);
  });
  test("«Выделение по условию…» — у таблицы и её ячеек, как в Keynote", () => {
    expect(menuState(input({ objects: [obj("t", "table")] })).enabled["format.highlightRules"]).toBe(true);
    expect(menuState(input({ objects: [obj("t", "table")], typing: true })).enabled["format.highlightRules"]).toBe(true);
    expect(menuState(input({ objects: [obj("s")] })).enabled["format.highlightRules"]).toBe(false);
  });
  test("галочка у «Жирный» и прочих — когда весь выделенный текст такой, как в Keynote", () => {
    const ids = ["format.bold", "format.italic", "format.underline", "format.strikethrough"] as const;
    const marks = (chars: MenuInput["chars"]) => ids.map((id) => menuState(input({ chars })).checked[id] ?? false);
    expect(marks({ bold: true, underline: true })).toEqual([true, false, true, false]);
    expect(marks(undefined)).toEqual([false, false, false, false]);
  });
  test("«Базовая линия»: галочка у индекса выделенного текста, как в Keynote", () => {
    const ids = ["format.baseline.default", "format.baseline.super", "format.baseline.sub"] as const;
    const marks = (script?: "none" | "superscript" | "subscript" | "mixed") => ids.map((id) => menuState(input({ gear: { script } })).checked[id] ?? false);
    expect(marks("subscript")).toEqual([false, false, true]);
    expect(marks("none")).toEqual([true, false, false]);
    expect(marks("mixed")).toEqual([false, false, false]);
  });

  test("«Правка»: очистить ячейки, отменить выбор, родительский объект — как у Keynote", () => {
    const none = menuState(input()).enabled;
    expect([none["edit.clearAll"], none["edit.deselectAll"], none["edit.selectParent"]]).toEqual([false, true, false]);
    const cells = menuState(input({ objects: [obj("t", "table")], cellSelected: true })).enabled;
    expect([cells["edit.clearAll"], cells["edit.deselectAll"], cells["edit.selectParent"]]).toEqual([true, true, true]);
    const typing = menuState(input({ objects: [obj("a")], typing: true })).enabled;
    expect([typing["edit.clearAll"], typing["edit.selectParent"]]).toEqual([false, true]);
  });

  test("«Вид»: галочки инспектора и навигатора, подписи «Скрыть»/«Показать»", () => {
    const shown = menuState(input({ view: { inspector: "animate", navigatorHidden: false, toolbarHidden: false } }));
    expect([shown.checked["view.inspectorFormat"], shown.checked["view.inspectorAnimate"], shown.checked["view.navigator"], shown.checked["view.slideOnly"]]).toEqual([false, true, true, false]);
    expect(shown.titles["view.inspectorToggle"]).toBe("Скрыть окно Инспектора");
    expect(shown.titles["view.toolbar"]).toBe("Скрыть панель инструментов");
    const hidden = menuState(input({ view: { inspector: null, navigatorHidden: true, toolbarHidden: true } }));
    expect(hidden.titles["view.inspectorToggle"]).toBe("Показать окно Инспектора");
    expect(hidden.titles["view.toolbar"]).toBe("Показать панель инструментов");
    expect(hidden.checked["view.slideOnly"]).toBe(true);
    expect(hidden.checked["view.fitSlide"]).toBe(false);
    const fit = menuState(input({ view: { inspector: null, navigatorHidden: false, toolbarHidden: false, fit: true } }));
    expect(fit.checked["view.fitSlide"]).toBe(true);
  });

  test("«Вид › Световой стол»: галочка только у него, прежний вид не отмечен", () => {
    const table = menuState(input({ view: { inspector: null, navigatorHidden: true, lightTable: true, toolbarHidden: false } })).checked;
    expect([table["view.navigator"], table["view.slideOnly"], table["view.lightTable"]]).toEqual([false, false, true]);
    const slides = menuState(input({ view: { inspector: null, navigatorHidden: false, toolbarHidden: false } })).checked;
    expect([slides["view.navigator"], slides["view.lightTable"]]).toEqual([true, false]);
  });

  test("«Вид › Структура»: галочка у неё; свёрнутая колонка — «Только слайд»", () => {
    const at = (v: Record<string, unknown>) => {
      const c = menuState(input({ view: { inspector: null, navigatorHidden: false, toolbarHidden: false, ...v } })).checked;
      return [c["view.navigator"], c["view.slideOnly"], c["view.lightTable"], c["view.outline"]];
    };
    expect(at({ outline: true })).toEqual([false, false, false, true]);
    expect(at({ outline: true, navigatorHidden: true })).toEqual([false, true, false, false]);
  });

  test("«Показать заметки докладчика» меняется на «Скрыть заметки докладчика», как у Keynote", () => {
    const base = { inspector: null, navigatorHidden: false, toolbarHidden: false } as const;
    expect(menuState(input({ view: { ...base, notesShown: false } })).titles["view.notes"]).toBe("Показать заметки докладчика");
    expect(menuState(input({ view: { ...base, notesShown: true } })).titles["view.notes"]).toBe("Скрыть заметки докладчика");
  });

  test("«Показать линейки» меняется на «Скрыть линейки», как у Keynote (⌘R)", () => {
    const base = { inspector: null, navigatorHidden: false, toolbarHidden: false } as const;
    expect(menuState(input({ view: { ...base, rulersShown: false } })).titles["view.rulers"]).toBe("Показать линейки");
    expect(menuState(input({ view: { ...base, rulersShown: true } })).titles["view.rulers"]).toBe("Скрыть линейки");
  });

  test("«Вид › Направляющие», как у Keynote 14.5 (k100): подписи меняются, «Очистить все» — только при направляющих на слайде", () => {
    const base = { inspector: null, navigatorHidden: false, toolbarHidden: false } as const;
    const at = (view: Record<string, unknown>, hasSlideGuides: boolean) => menuState(input({ view: { ...base, ...view }, hasSlideGuides }));
    const shown = at({}, false);
    expect([shown.titles["view.guides"], shown.titles["view.layoutGuides"]]).toEqual(["Скрыть направляющие", "Показать направляющие на макете слайда"]);
    expect([shown.enabled["view.guides"] !== false, shown.enabled["view.layoutGuides"] !== false, shown.enabled["view.clearGuides"]]).toEqual([true, true, false]);
    const hidden = at({ guidesHidden: true, layoutGuidesShown: true }, true);
    expect([hidden.titles["view.guides"], hidden.titles["view.layoutGuides"]]).toEqual(["Показать направляющие", "Скрыть направляющие на макете слайда"]);
    expect(hidden.enabled["view.clearGuides"]).toBe(true);
  });

  test("«Показать список объектов» меняется на «Скрыть список объектов», как у Keynote", () => {
    const base = { inspector: null, navigatorHidden: false, toolbarHidden: false } as const;
    expect(menuState(input({ view: { ...base, objectListShown: false } })).titles["view.objectList"]).toBe("Показать список объектов");
    expect(menuState(input({ view: { ...base, objectListShown: true } })).titles["view.objectList"]).toBe("Скрыть список объектов");
  });

  test("«Вид › Комментарии», как у Keynote: «Скрыть» меняется на «Показать»; переходы серые без комментариев и при скрытых", () => {
    const base = { inspector: null, navigatorHidden: false, toolbarHidden: false } as const;
    expect(menuState(input({ view: { ...base } })).titles["view.comments"]).toBe("Скрыть комментарии");
    expect(menuState(input({ view: { ...base, commentsHidden: true } })).titles["view.comments"]).toBe("Показать комментарии");
    const at = (patch: Partial<MenuInput>) => { const e = menuState(input(patch)).enabled; return [e["view.nextComment"], e["view.previousComment"]]; };
    expect(at({ hasComments: true, view: { ...base } })).toEqual([true, true]);
    expect(at({ hasComments: true, view: { ...base, commentsHidden: true } })).toEqual([false, false]);
    expect(at({ view: { ...base } })).toEqual([false, false]);
  });

  test("«Вид › Комментарии › Авторский цвет»: галочка у своего цвета, без цвета — у «Желтый»", () => {
    const checked = (patch: Partial<MenuInput>) => Object.entries(menuState(input(patch)).checked).filter(([id, on]) => id.startsWith("view.authorColor.") && on).map(([id]) => id);
    expect(checked({})).toEqual(["view.authorColor.yellow"]);
    expect(checked({ authorColor: "blueGray" })).toEqual(["view.authorColor.blueGray"]);
  });

  test("«Показать предпросмотр видеотрансляции» меняется на «Скрыть предпросмотр видеотрансляции»", () => {
    const base = { inspector: null, navigatorHidden: false, toolbarHidden: false } as const;
    expect(menuState(input({ view: { ...base, liveVideoPreview: false } })).titles["view.liveVideoPreview"]).toBe("Показать предпросмотр видеотрансляции");
    expect(menuState(input({ view: { ...base, liveVideoPreview: true } })).titles["view.liveVideoPreview"]).toBe("Скрыть предпросмотр видеотрансляции");
  });

  test("масштаб, как у Keynote: «Реальный размер» серый при 100 %, «Автоцентрировать» доступен вне «По размеру окна»", () => {
    const base = { inspector: null, navigatorHidden: false, toolbarHidden: false } as const;
    const fit = menuState(input({ view: { ...base, fit: true, actualSize: false, autoCenter: true } }));
    expect(fit.enabled["view.actualSize"]).toBe(true);
    expect([fit.enabled["view.autoCenter"], fit.checked["view.autoCenter"]]).toEqual([false, true]);
    const actual = menuState(input({ view: { ...base, fit: false, actualSize: true, autoCenter: true } }));
    expect(actual.enabled["view.actualSize"]).toBe(false);
    expect([actual.enabled["view.autoCenter"], actual.checked["view.autoCenter"]]).toEqual([true, true]);
    const off = menuState(input({ view: { ...base, fit: false, actualSize: false, autoCenter: false } }));
    expect(off.checked["view.autoCenter"]).toBe(false);
  });

  test("масштаб до выбранного — при выбранных объектах, под содержимое — если на слайде что-то есть", () => {
    expect(menuState(input()).enabled["view.zoomSelection"]).toBe(false);
    expect(menuState(input({ objects: [obj("a")] })).enabled["view.zoomSelection"]).toBe(true);
    expect(menuState(input({ slideHasObjects: true })).enabled["view.zoomContent"]).toBe(true);
  });
  test("«Правка» без выбора, как у Keynote: вырезать, скопировать, удалить, дублировать серые; отмена — по истории", () => {
    const none = menuState(input()).enabled;
    for (const id of ["edit.cut", "edit.copy", "edit.delete", "edit.duplicate", "edit.undo", "edit.redo"] as const) expect(none[id], id).toBe(false);
    const shape = menuState(input({ objects: [obj("a")], canUndo: true })).enabled;
    for (const id of ["edit.cut", "edit.copy", "edit.delete", "edit.duplicate", "edit.undo"] as const) expect(shape[id], id).toBe(true);
    expect(shape["edit.redo"]).toBe(false);
    const slides = menuState(input({ navigatorFocus: true })).enabled;
    for (const id of ["edit.cut", "edit.copy", "edit.delete", "edit.duplicate"] as const) expect(slides[id], id).toBe(true);
    const cells = menuState(input({ objects: [obj("t", "table")], cellSelected: true })).enabled;
    expect([cells["edit.copy"], cells["edit.delete"]]).toEqual([true, true]);
    // В поле ввода вырезать, скопировать и отменить — его текст; удалить и дублировать — нет.
    const field = menuState(input({ fieldFocused: true })).enabled;
    expect([field["edit.cut"], field["edit.copy"], field["edit.undo"], field["edit.delete"], field["edit.duplicate"]]).toEqual([true, true, true, false, false]);
  });

  test("«Объединить», «Пересечение», «Вычесть», «Исключить» — от двух замкнутых фигур, не во время ввода", () => {
    const rect = (id: string) => ({ id, locked: false, content: { type: "shape", geometry: { type: "rectangle" }, fill: { type: "none" } } }) as unknown as SlideObject;
    const ids = ["format.combine.unite", "format.combine.intersect", "format.combine.subtract", "format.combine.exclude"] as const;
    const two = menuState(input({ objects: [rect("a"), rect("b")] })).enabled;
    for (const id of ids) expect(two[id], id).toBe(true);
    const one = menuState(input({ objects: [rect("a")] })).enabled;
    const typing = menuState(input({ objects: [rect("a"), rect("b")], typing: true })).enabled;
    const image = menuState(input({ objects: [rect("a"), obj("i", "image")] })).enabled;
    for (const id of ids) expect([one[id], typing[id], image[id]], id).toEqual([false, false, false]);
  });

  test("«Разъединить» — у одной фигуры-контура из нескольких частей, не во время ввода", () => {
    const shape = (d: string) => ({ id: "p", locked: false, content: { type: "shape", geometry: { type: "path", d }, fill: { type: "none" } } }) as unknown as SlideObject;
    const two = "M0 0 L0.4 0 L0.4 1 Z M0.6 0 L1 0 L1 1 Z";
    expect(menuState(input({ objects: [shape(two)] })).enabled["format.breakApart"]).toBe(true);
    expect(menuState(input({ objects: [shape(two)], typing: true })).enabled["format.breakApart"]).toBe(false);
    expect(menuState(input({ objects: [shape("M0 0 L1 0 L1 1 Z")] })).enabled["format.breakApart"]).toBe(false);
  });

  test("«Переключить тип линии» — у соединительной линии, не во время ввода", () => {
    const conn = { id: "c", locked: false, content: { type: "shape", geometry: { type: "line", arrowStart: false, arrowEnd: false }, fill: { type: "none" }, connection: { start: "a", end: "b" } } } as unknown as SlideObject;
    expect(menuState(input({ objects: [conn] })).enabled["format.toggleLineType"]).toBe(true);
    expect(menuState(input({ objects: [conn], typing: true })).enabled["format.toggleLineType"]).toBe(false);
    expect(menuState(input({ objects: [obj("a")] })).enabled["format.toggleLineType"]).toBe(false);
  });

  test("«Сбросить манипуляторы» — у фигур, не у линий и не во время ввода", () => {
    const line = { id: "l", locked: false, content: { type: "shape", geometry: { type: "line", arrowStart: false, arrowEnd: false }, fill: { type: "none" } } } as unknown as SlideObject;
    expect(menuState(input({ objects: [obj("a")] })).enabled["format.resetHandles"]).toBe(true);
    expect(menuState(input({ objects: [obj("a")], typing: true })).enabled["format.resetHandles"]).toBe(false);
    expect(menuState(input({ objects: [line] })).enabled["format.resetHandles"]).toBe(false);
  });

  test("«Сохранить в Моих фигурах» — у одной фигуры, не во время ввода", () => {
    const image = { id: "i", locked: false, content: { type: "image", media: "m" } } as unknown as SlideObject;
    expect(menuState(input({ objects: [obj("a")] })).enabled["format.saveToMyShapes"]).toBe(true);
    expect(menuState(input({ objects: [obj("a")], typing: true })).enabled["format.saveToMyShapes"]).toBe(false);
    expect(menuState(input({ objects: [obj("a"), obj("b")] })).enabled["format.saveToMyShapes"]).toBe(false);
    expect(menuState(input({ objects: [image] })).enabled["format.saveToMyShapes"]).toBe(false);
  });

  test("«Поиск» как у Keynote: пункты панели — при открытой панели, пункты выбранного — при выделенном тексте", () => {
    const ids = ["edit.findHide", "edit.jumpToSelection", "edit.findSelection", "edit.useSelectionForReplace"] as const;
    const at = (patch: Partial<MenuInput>) => ids.map((id) => menuState(input(patch)).enabled[id]);
    expect(at({})).toEqual([false, false, false, false]);
    expect(at({ findPanelOpen: true })).toEqual([true, true, false, false]);
    expect(at({ textSelected: true })).toEqual([false, false, true, true]);
  });
});

describe("ссылки «Формат › Добавить ссылку», как в Keynote", () => {
  test("«Слайд» (⌘K) — у незакреплённых объектов на слайде; «Редактировать» и «Удалить» — когда ссылка уже есть", () => {
    const linked = { ...obj("b"), link: { type: "nextSlide" } } as SlideObject;
    const at = (patch: Partial<MenuInput>) => {
      const e = menuState(input(patch)).enabled;
      return [e["format.link.slide"], e["format.editLink"], e["format.removeLink"]];
    };
    expect(at({})).toEqual([false, false, false]);
    expect(at({ objects: [obj("a")] })).toEqual([true, false, false]);
    expect(at({ objects: [obj("a", "shape", true)] })).toEqual([false, false, false]);
    expect(at({ objects: [obj("a"), linked] })).toEqual([true, true, true]);
    expect(at({ objects: [linked], typing: true })).toEqual([false, false, false]);
    expect(at({ objects: [linked], layoutMode: true })).toEqual([false, false, false]);
  });

  test("«Веб‑страница», «E‑mail», «Номер телефона» доступны там же, где «Слайд»", () => {
    const kinds = (patch: Partial<MenuInput>) => {
      const e = menuState(input(patch)).enabled;
      return [e["format.link.web"], e["format.link.email"], e["format.link.phone"]];
    };
    expect(kinds({ objects: [obj("a")] })).toEqual([true, true, true]);
    expect(kinds({ objects: [obj("a", "shape", true)] })).toEqual([false, false, false]);
    expect(kinds({ objects: [obj("a")], typing: true })).toEqual([false, false, false]);
  });
});
