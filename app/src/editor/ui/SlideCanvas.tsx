// Слайд в центре окна: картинка от ядра и слой выделения поверх.
// Попадание по объектам считается по их рамкам, а не по DOM картинки.
// Перетаскивание сразу двигает рамки выделения, а ядру уходят команды
// с одним ключом склейки — в истории это один шаг.
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";

import type { Elbow } from "../../bindings/Elbow";
import type { Command } from "../../bindings/Command";
import type { Fill } from "../../bindings/Fill";
import type { Frame } from "../../bindings/Frame";
import type { SlideObject } from "../../bindings/SlideObject";
import type { TextContent } from "../../bindings/TextContent";
import type { Theme } from "../../bindings/Theme";
import { core } from "../../core/api";
import type { DocId } from "../../core/types";
import { SlideSvg } from "../../core/SlideSvg";
import { FindHighlights } from "./FindHighlights";
import { useDocument } from "../../core/store";
import {
  commitCellText,
  commitObjectText,
  copySelection,
  cutSelection,
  duplicateObjects,
  execute,
  framesCommand,
  groupSelection,
  layer,
  deleteObjects,
  nextCell,
  objectText,
  pasteText,
  replaceImage,
  seal,
  ungroupSelection,
} from "../actions";
import { editorApi } from "../editorApi";
import { useEditor, type TextPoint } from "../editorState";
import {
  frameBounds,
  frameCorners,
  handlePoints,
  HANDLES,
  curveSvgPath,
  lineEndpoints,
  elbowEndpoints,
  elbowFromEndpoints,
  elbowSvgPath,
  lineFrameFromEndpoints,
  moveFrame,
  rectFromPoints,
  resizeFrame,
  resizeHandlesOnScreen,
  rotatePoint,
  rotationByHandle,
  center,
  pointInFrame,
  type Handle,
  type Point,
  type Rect,
} from "../logic/geometry";
import { fitScaleOnDevicePixels, pixelSnapShift, slideScale, stageSize } from "../logic/viewport";
import { useDevicePixelRatio } from "../devicePixelRatio";
import { zoomToRect } from "../logic/viewMenu";
import { setZoom, useZoom } from "../zoom";
import { canvasViewport, useZoomKeepsCentre } from "./useZoomKeepsCentre";
import { usePinchZoom } from "./usePinchZoom";
import { allObjects, canGroup, canTurn, canUngroup, displayFrame, enteredGroups, findObject, pointInGroupSpace, transformedParent } from "../logic/arrange";
import { latestOnly } from "../logic/latestOnly";
import { loadLineBoxes } from "../logic/lineBoxes";
import { loadTextDirections, textsWithoutDirection } from "../logic/textDirections";
import { fieldLineQueries } from "../logic/paragraphLayout";
import { loadFieldFonts } from "../logic/fieldFonts";
import { promptLayout } from "../logic/placeholderTemplates";
import { commonParagraphValue, resolveCharStyle } from "../logic/textStyle";
import { clickStartsTyping, hitTest, objectsInMarquee } from "../logic/selection";
import { LINE_MARK_PX } from "../logic/shapeControls";
import { clippedTextObjects, HANDLE_PX, handleBox, overflowMark } from "../logic/selectionMarks";
import { snapMove, snapResizeEdges, snapResizeProportional } from "../logic/snapping";
import { snappedAnew } from "../logic/snapFeedback";
import { hapticAlignment } from "../haptic";
import { cellAt, cellAtGrid, cellPlainText, tableSize } from "../logic/table";
import { detachedLine, emptyShapeText, isEmptyText } from "../logic/objects";
import { showsPlaceholderOutline } from "../logic/placeholderOutline";
import { showsMediaButton } from "../logic/mediaButton";
import { ContextMenu, type MenuEntry } from "./Popover";
import { TextEditor } from "./TextEditor";
import { ShapeControls } from "./ShapeControls";
import { ActionPathOverlay } from "./ActionPathOverlay";
import { BuildPreview, TransitionPreview } from "./CanvasPreview";
import { slideAfterLeaving } from "../../show/navigation";
import { CellControls } from "./CellControls";
import { CellErrorSign } from "./CellErrorSign";
import { FormulaEditor } from "./FormulaEditor";
import { namedSlideTables } from "../logic/slideTables";
import { ChartEditButton } from "./ChartEditButton";
import { ChartReferenceLines } from "./ChartReferenceLines";
import { ChartSeriesMarks, chartSeriesUnder } from "./ChartSeriesMarks";
import { CommentLayer } from "./CommentLayer";
import { ImageModeLayer } from "./ImageModeLayer";
import { GalleryArrows } from "./GalleryArrows";
import { MediaOverlay } from "./MediaOverlay";
import { LinkBadge, LinkPopover } from "./LinkPopover";
import { OffSlideLayer } from "./OffSlideLayer";
import { MoveTip, ResizeTip } from "./MoveTip";
import { Rulers, type RulerMarks } from "./Rulers";
import { GuideTip, LayoutGuideLines, OwnGuideLines, useGuideDrag } from "./OwnGuides";
import { slideLayoutGuides } from "../logic/layouts";
import { setGuideView } from "../guideActions";
import { currentGuideOptions, KEYNOTE_GUIDE_COLOUR, useAppSettings } from "../../prefs/appSettings";
import { SpacingArrow } from "./SpacingArrow";
import { GuideLine } from "./GuideLine";
import { ResizeDiagonal } from "./ResizeDiagonal";
import { PenLayer } from "./PenLayer";
import { toggleMediaPlay } from "../mediaActions";
import { cellEditingDone, dragCellsTo, editActiveCell, selectCell } from "../cellActions";
import { startImageMode, useImageMode } from "../imageActions";
import { cellOrigin, rangeRect, rulerSelection, selectionFits, selectionRange, showsEmptyCellCaret } from "../logic/cellSelection";
import { liftedPiece, tableRulers, type RulerCell } from "../logic/tableRulers";
import { moveTarget } from "../logic/tableMove";
import { dropIndex, pulledOut } from "../logic/tableExtract";
import { growSteps, growTable, type GrowAxis } from "../logic/tableGrow";
import { resizedColumn, resizedRow } from "../logic/tableResize";
import { TABLE_MENU, type TableCommand, extractSelectedLines, moveSelectedLines, canRunTableCommand, cellsWrapWords, fitSelectedToContent, rulerMenuState, runHeaderRowCommand, showTableTitle, runTableCommand, setCellsWrapWords, tableCommandLabel, tableTarget, autofillCells } from "../tableCommands";
import { autofillTarget, type AutofillDirection } from "../logic/tableAutofill";
import { rulerMenu } from "../logic/rulerMenu";
import { clearAllCells, clipboardHasContent, pasteFromClipboard, pasteMatchStyleAction } from "../editViewMenu";
import { cellClipboardMenu } from "../logic/cellMenu";
import { fitColumnWidths, fitRowHeights } from "../logic/tableFit";
import { usePenMode } from "../penActions";

type Drag =
  | { kind: "move"; origin: Point; frames: Map<string, Frame>; others: Rect[]; moved: boolean; clicked: string; key: string; typeAt: TextPoint | null }
  | { kind: "resize"; id: string; handle: Handle; start: Frame; others: Rect[]; key: string }
  | { kind: "rotate"; id: string; start: Frame; grab: Point; key: string }
  | { kind: "lineEnd"; id: string; end: "start" | "end"; start: Frame; key: string }
  | { kind: "marquee"; origin: Point; base: string[] }
  | { kind: "cells"; table: SlideObject }
  | { kind: "grow"; table: SlideObject; axis: GrowAxis; origin: Point; steps: number; key: string }
  | { kind: "tableSize"; table: SlideObject; axis: GrowAxis; index: number; start: number; origin: Point; key: string }
  | { kind: "autofill"; table: SlideObject; dir: AutofillDirection; count: number }
  /** `click` — нажали на уже выбранные: без протяжки щелчок выбирает только эту строку (столбец);
   *  `out` — вытянуты за таблицу: отпустить — новая таблица в `at` (точки слайда). */
  | { kind: "moveLines"; table: SlideObject; axis: GrowAxis; from: number; count: number; to: number | null; click: number; origin: Point; moved: boolean; out: Point | null; into: DropInto | null }
  | { kind: "rulerSelect"; table: SlideObject; axis: GrowAxis; index: number };

/** Отступ центра кнопки выбора картинки от правого нижнего угла заполнителя, в пикселях экрана. */
const MEDIA_BUTTON_INSET = 24;
const SNAP_PX = 6;
/** Ручка выделения (`selectionMarks`) ловится в поле 12 точек. */
const HANDLE_HIT_PX = 12;
let dragSeq = 0;

const isLine = (o: SlideObject) => o.content.type === "shape" && o.content.geometry.type === "line";
const lineBend = (o: SlideObject) => (o.content.type === "shape" && o.content.geometry.type === "line" ? o.content.geometry.bend : undefined);
const lineElbow = (o: SlideObject) => (o.content.type === "shape" && o.content.geometry.type === "line" ? o.content.geometry.elbow : undefined);
/** Концы линии: у угловой — противоположные углы рамки. */
const endsOf = (frame: Frame, elbow?: Elbow) => (elbow ? elbowEndpoints(frame, elbow) : lineEndpoints(frame));
/** Объект, в который вводят текст: надпись или фигура (не линия). */
const holdsText = (o: SlideObject) => o.content.type === "text" || (o.content.type === "shape" && !isLine(o));
const fillColor = (f: Fill | undefined): string => (!f || f.type === "none" ? "transparent" : f.type === "solid" ? f.color : f.type === "linearGradient" ? (f.stops[0]?.color ?? "transparent") : "transparent");

export function SlideCanvas() {
  const { doc, presentation, currentSlide, svgs } = useDocument();
  const { selectedObjects, editing, guides, focus, buildPreview, transitionPreview, motionPreview, activeCell } = useEditor();
  const [previewing, setPreviewing] = useState(false);
  const zoomTargetNonce = useEditor((s) => s.zoomTarget?.nonce ?? 0);
  const linkPopover = useEditor((s) => s.linkPopover);
  const outlineEditing = useEditor((s) => s.outlineEditing);
  const [zoomNonce, setZoomNonce] = useState(0);
  const hostRef = useRef<HTMLDivElement>(null);
  const stageRef = useRef<HTMLDivElement>(null);
  const [hostSize, setHostSize] = useState({ width: 800, height: 600 });
  const [preview, setPreview] = useState<Map<string, Frame> | null>(null);
  const [marquee, setMarquee] = useState<Rect | null>(null);
  // Пока объект тянут: точка курсора на сцене и левый верхний угол перетаскиваемого — для ярлычка, как в Keynote.
  const showSizeAndPosition = useAppSettings((s) => s.showSizeAndPosition);
  const rulerUnits = useAppSettings((s) => s.rulerUnits);
  const guideColour = useAppSettings((s) => s.guideColour);
  // `box` — рамка перетаскиваемых объектов в точках слайда: метки на линейках.
  const [moveTip, setMoveTip] = useState<{ cursor: Point; position: Point; box: RulerMarks } | null>(null);
  const rulersShown = useAppSettings((s) => s.rulersShown);
  // Пока тянут ручку, как в Keynote (замер k78): видна только она, у курсора — ярлычок с размером.
  // Угол с сохранением пропорций — ещё пунктирная диагональ от неподвижного угла к тянущему.
  const [resizeTip, setResizeTip] = useState<{ cursor: Point; size: { width: number; height: number }; handle: HandleId; diagonal?: { from: Point; to: Point }; box: RulerMarks } | null>(null);
  /** Куда сейчас тянут жёлтую точку автозаполнения. */
  const [fillDrag, setFillDrag] = useState<{ dir: AutofillDirection; count: number } | null>(null);
  /** Куда встанут протягиваемые за номер (букву) строки (столбцы). */
  const [lineDrag, setLineDrag] = useState<LineDrag | null>(null);
  const [editSvg, setEditSvg] = useState<{ object: string; below: string; above: string } | null>(null);
  const [menu, setMenu] = useState<{ x: number; y: number; col?: number; canPaste?: boolean; ruler?: GrowAxis } | null>(null);
  const drag = useRef<Drag | null>(null);
  const send = useMemo(() => latestOnly(({ cmd, key }: { cmd: Command; key: string }) => execute(cmd, key)), []);

  const slide = presentation?.slides.find((s) => s.id === currentSlide) ?? null;
  const size = presentation?.slideSize ?? { width: 1920, height: 1080 };
  const slideLayout = useMemo(() => {
    const layout = presentation?.theme.layouts.find((l) => l.id === slide?.layout);
    return presentation ? promptLayout(presentation.theme, layout) : layout;
  }, [presentation, slide?.layout]);
  const objects = slide?.objects ?? [];
  const slideSvg = slide ? svgs[slide.id] : undefined;
  // Текст не влез в последнюю колонку — под рамкой значок, как у Keynote (виден и без выбора).
  const clipped = useMemo(() => clippedTextObjects(slideSvg), [slideSvg]);
  // «По размеру», как в Keynote: слайд вплотную к краям холста, без полей.
  // Высота слайда — целое число пикселей экрана: картинка слайда и поле ввода совпадают по строкам.
  const dpr = useDevicePixelRatio();
  const fitScale = fitScaleOnDevicePixels(Math.max(0.05, Math.min(hostSize.width / size.width, hostSize.height / size.height)), size.height, dpr);
  // 100% — точка слайда на точку экрана, как в Keynote.
  const zoom = useZoom();
  const imageMode = useImageMode((s) => s.mode);
  const penMode = usePenMode((s) => s.mode);
  const scale = zoom === "fit" ? fitScale : slideScale(zoom);
  // Свои направляющие слайда: тянут из линеек и за саму линию (k99). Спрятанные («Вид › Направляющие») не видны;
  // новая из линейки снова показывает все, как у Keynote (k100).
  const guidesHidden = useDocument((s) => s.documentPresentation?.view?.guidesHidden ?? false);
  // Направляющие макета (k108, k109): видны по «Показать направляющие на макете слайда», и «Скрыть направляющие» их не прячет;
  // на слайде их не схватить, а прилипает объект к ним всегда.
  const layoutGuidesShown = useDocument((s) => s.documentPresentation?.view?.layoutGuidesShown ?? false);
  const layoutGuides = useMemo(() => (presentation ? slideLayoutGuides(presentation, slide) : []), [presentation, slide]);
  const layoutGuideColour = useAppSettings((s) => s.layoutGuideColour);
  const { drag: guideDrag, grip: guideGrip } = useGuideDrag({
    guides: slide?.guides ?? [],
    stage: stageRef,
    host: hostRef,
    rulersShown,
    scale,
    size,
    onCommit: (guides) => {
      if (!slide) return;
      if (guidesHidden) void setGuideView("guidesHidden", false);
      void execute({ type: "setGuides", slide: slide.id, guides });
    },
  });

  useEffect(() => {
    if (useEditor.getState().viewZoom !== scale) useEditor.setState({ viewZoom: scale });
  }, [scale]);

  // Смена масштаба держит на месте середину видимой части слайда, как Keynote.
  // «Изменить масштаб до выбранного / под размер содержимого» — середина этой части посреди окна.
  const centreOn = useRef<Rect | null>(null);
  const onCanvasScroll = useZoomKeepsCentre(hostRef, scale, size, centreOn, zoomNonce);
  // Щипок на трекпаде — тот же масштаб, плавно (замер Keynote 14.5). Холст пересоздаётся, когда появляется документ или слайд.
  usePinchZoom(hostRef, scale, !presentation ? 0 : !slide ? 1 : 2);
  useEffect(() => {
    const el = hostRef.current;
    const target = useEditor.getState().zoomTarget;
    if (!el || !target) return;
    centreOn.current = target.rect;
    const z = zoomToRect(target.rect, canvasViewport(el));
    // Тот же масштаб — прокрутить сразу (смена масштаба прокрутит в хуке).
    if (Math.abs(z - scale) < 1e-6) setZoomNonce((n) => n + 1);
    else void setZoom(z);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [zoomTargetNonce]);

  useLayoutEffect(() => {
    const el = hostRef.current;
    if (!el) return;
    const ro = new ResizeObserver(([entry]) => setHostSize({ width: entry.contentRect.width, height: entry.contentRect.height }));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  // Слайд ровно по пикселям экрана: целый размер (stageSize) и целое место.
  // Место зависит от холста и прокрутки, поэтому мерим его и досдвигаем.
  const { width: W, height: H } = stageSize(size, scale, dpr);
  useLayoutEffect(() => {
    const host = hostRef.current;
    const stage = stageRef.current;
    if (!host || !stage) return;
    // Досдвиг — через left/top (стадия уже position: relative), а не через translate: сдвиг-преобразование
    // WebKit добавляет после своего округления раскладки, и всё внутри слайда (края стикеров, тонкие
    // линии) уезжало на полпикселя экрана и расплывалось.
    const snap = () => {
      stage.style.left = "";
      stage.style.top = "";
      const r = stage.getBoundingClientRect();
      const dx = pixelSnapShift(r.left, dpr);
      const dy = pixelSnapShift(r.top, dpr);
      stage.style.left = dx ? `${dx}px` : "";
      stage.style.top = dy ? `${dy}px` : "";
    };
    snap();
    host.addEventListener("scroll", snap, { passive: true });
    return () => host.removeEventListener("scroll", snap);
  }, [W, H, hostSize, dpr, presentation, slide?.id]);

  // Пока идёт ввод, ядро рисует слайд двумя слоями, как у Keynote: редактируемый объект — на своём
  // месте в порядке объектов, без текста (текст — в поле ввода); объекты выше него — слоем над полем.
  const hiddenId = editing?.kind === "text" ? editing.object : null;
  useEffect(() => {
    if (!doc || !slide || !hiddenId) {
      setEditSvg(null);
      return;
    }
    let alive = true;
    Promise.all([
      core.renderSlideSvg(doc, slide.id, `edit-${slide.id}-`, undefined, true, undefined, false, { object: hiddenId, layer: "below" }),
      core.renderSlideSvg(doc, slide.id, `edit-above-${slide.id}-`, undefined, true, undefined, false, { object: hiddenId, layer: "above" }),
    ])
      .then(([below, above]) => alive && setEditSvg({ object: hiddenId, below, above }))
      .catch(() => alive && setEditSvg(null));
    return () => {
      alive = false;
    };
  }, [doc, slide, hiddenId]);

  // Протяжка строк (столбцов) таблицы, как в Keynote: ядро рисует слайд с таблицей без них
  // (сомкнутой), а призрак — сам этот кусок таблицы, без остального слайда.
  const lifting = lineDrag && selectedObjects.length === 1 ? { object: selectedObjects[0], axis: lineDrag.axis, from: lineDrag.from, count: lineDrag.count } : null;
  const liftKey = lifting ? `${lifting.object}:${lifting.axis}:${lifting.from}:${lifting.count}` : null;
  const [liftSvg, setLiftSvg] = useState<{ key: string; slide: string; ghost: string } | null>(null);
  useEffect(() => {
    if (!doc || !slide || !lifting || !liftKey) {
      setLiftSvg(null);
      return;
    }
    let alive = true;
    const others = allObjects(slide.objects).filter((o) => o.id !== lifting.object).map((o) => o.id);
    Promise.all([
      core.renderSlideSvg(doc, slide.id, `lift-${slide.id}-`, hiddenId ? [hiddenId] : undefined, true, lifting),
      core.renderSlideSvg(doc, slide.id, `ghost-${slide.id}-`, others, false),
    ])
      .then(([lifted, ghost]) => alive && setLiftSvg({ key: liftKey, slide: lifted, ghost }))
      .catch(() => alive && setLiftSvg(null));
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps -- перерисовка только при смене поднятых строк
  }, [doc, slide, liftKey]);
  const shownLift = liftSvg && liftSvg.key === liftKey ? liftSvg : null;

  // Выбранный объект исчез со слайда (отмена, правка агента) — убрать из выбора.
  // Смотрим только на исчезнувшие: только что вставленный объект ядро уже
  // создало, а окно ещё не получило новый документ.
  const shownIds = useRef<Set<string>>(new Set());
  useEffect(() => {
    const ids = new Set(objects.map((o) => o.id));
    const gone = new Set([...shownIds.current].filter((id) => !ids.has(id)));
    shownIds.current = ids;
    if (!gone.size) return;
    const { selectedObjects: sel, editing: ed } = useEditor.getState();
    const kept = sel.filter((id) => !gone.has(id));
    if (kept.length !== sel.length) useEditor.setState({ selectedObjects: kept });
    if (ed && gone.has(ed.object)) useEditor.setState({ editing: null });
  }, [objects]);

  const toSlide = (e: { clientX: number; clientY: number }): Point => {
    const r = stageRef.current!.getBoundingClientRect();
    return { x: (e.clientX - r.left) / scale, y: (e.clientY - r.top) / scale };
  };
  const frameOf = (o: SlideObject) => preview?.get(o.id) ?? o.frame;
  // Член повёрнутой или отражённой группы рисуется там, где его показывает рендер; двигать и тянуть его на холсте нельзя.
  const shownFrame = (o: SlideObject) => {
    const parent = transformedParent(objects, o.id);
    return parent ? displayFrame(frameOf(o), parent) : frameOf(o);
  };
  const selected = allObjects(objects).filter((o) => selectedObjects.includes(o.id));
  const othersBounds = (exclude: Set<string>) => objects.filter((o) => !exclude.has(o.id)).map((o) => frameBounds(o.frame));

  // ⌘ над ручкой — курсор поворота (⌘ + тянуть ручку поворачивает).
  const [rotateKey, setRotateKey] = useState(false);
  useEffect(() => {
    const sync = (e: KeyboardEvent) => setRotateKey(e.metaKey);
    const off = () => setRotateKey(false);
    window.addEventListener("keydown", sync);
    window.addEventListener("keyup", sync);
    window.addEventListener("blur", off);
    return () => {
      window.removeEventListener("keydown", sync);
      window.removeEventListener("keyup", sync);
      window.removeEventListener("blur", off);
    };
  }, []);

  const startDrag = (e: React.PointerEvent, d: Drag) => {
    drag.current = d;
    (e.currentTarget as Element).setPointerCapture(e.pointerId);
  };

  // ---------- Мышь на слайде

  const onPointerDown = (e: React.PointerEvent) => {
    if (e.button !== 0 || !slide) return;
    useEditor.setState({ focus: "canvas" });
    if (editing) useEditor.setState({ editing: null });
    const p = toSlide(e);
    let hit = hitTest(objects, p, SNAP_PX / scale);
    // Выбрано внутри группы — щелчок по той же группе берёт объект под курсором.
    const top = objects.find((o) => o.id === hit);
    if (top?.content.type === "group" && selectedObjects.length && selectedObjects.every((id) => findObject(top.content.type === "group" ? top.content.objects : [], id))) {
      hit = hitTest(top.content.objects, pointInGroupSpace(p, top), SNAP_PX / scale) ?? hit;
    }
    // Выбранная таблица: щелчок по ячейке выбирает её, протяжка — прямоугольник ячеек,
    // Shift — до ячейки от первого угла, щелчок по единственной выбранной ячейке — ввод (как в Keynote).
    const table = objects.find((o) => o.id === hit && o.content.type === "table");
    if (table && !table.locked && !e.metaKey && selectedObjects.length === 1 && selectedObjects[0] === table.id) {
      const cell = tableCellAt(table, p);
      if (cell) {
        const cur = useEditor.getState().activeCell;
        const single = cur?.object === table.id && cur.row === cell.row && cur.col === cell.col && (cur.toRow ?? cur.row) === cur.row && (cur.toCol ?? cur.col) === cur.col;
        if (single && !e.shiftKey) {
          editActiveCell();
          return;
        }
        selectCell(table.id, cell.row, cell.col, e.shiftKey);
        startDrag(e, { kind: "cells", table });
        return;
      }
    }
    const additive = e.shiftKey || e.metaKey;
    if (!hit) {
      const base = additive ? selectedObjects : [];
      if (!additive) useEditor.setState({ selectedObjects: [], activeCell: null });
      startDrag(e, { kind: "marquee", origin: p, base });
      return;
    }
    const target = allObjects(objects).find((o) => o.id === hit);
    // Щелчок по столбцу или точке уже выбранной диаграммы выбирает серию, как у Keynote; диаграмму можно тянуть дальше.
    if (target && !additive && selectedObjects.length === 1 && selectedObjects[0] === hit) {
      const series = chartSeriesUnder(target, p);
      if (series !== null) useEditor.setState({ selectedSeries: { object: hit, index: series } });
    }
    const typeAt = clickStartsTyping(selectedObjects, hit, { additive, moved: false, holdsText: !!target && !target.locked && holdsText(target) }) ? { x: e.clientX, y: e.clientY, word: false } : null;
    let ids = selectedObjects;
    if (additive) {
      ids = ids.includes(hit) ? ids.filter((x) => x !== hit) : [...ids, hit];
      useEditor.setState({ selectedObjects: ids, activeCell: null });
      if (!ids.includes(hit)) return;
    } else if (!ids.includes(hit)) {
      ids = [hit];
      useEditor.setState({ selectedObjects: ids, activeCell: null });
    }
    startMove(e, ids, hit, typeAt);
  };

  const startMove = (e: React.PointerEvent, ids: string[], clicked: string, typeAt: TextPoint | null) => {
    if (!slide) return;
    const movable = allObjects(objects).filter((o) => ids.includes(o.id) && !o.locked && !transformedParent(objects, o.id));
    if (!movable.length) return;
    startDrag(e, {
      kind: "move",
      origin: toSlide(e),
      frames: new Map(movable.map((o) => [o.id, o.frame])),
      others: othersBounds(new Set(ids)),
      moved: false,
      clicked,
      key: `drag:${slide.id}:${++dragSeq}`,
      typeAt,
    });
  };

  // Кружок в левом верхнем углу выбранной таблицы: за него таблицу переносят, как в Keynote.
  const onTableGrip = (e: React.PointerEvent, table: SlideObject) => {
    if (e.button !== 0) return;
    e.stopPropagation();
    if (editing) useEditor.setState({ editing: null });
    useEditor.setState({ focus: "canvas", selectedObjects: [table.id], activeCell: null });
    startMove(e, [table.id], table.id, null);
  };

  // Кружки «‖» и «=»: протяжка добавляет столбцы или строки, назад — убирает пустые.
  const onTableGrow = (e: React.PointerEvent, table: SlideObject, axis: GrowAxis) => {
    if (e.button !== 0 || !slide) return;
    e.stopPropagation();
    useEditor.setState({ focus: "canvas", selectedObjects: [table.id], activeCell: null });
    startDrag(e, { kind: "grow", table, axis, origin: toSlide(e), steps: 0, key: `drag:${slide.id}:${++dragSeq}` });
  };

  // Граница столбца или строки на линейке: протяжка меняет его размер, двойной щелчок — по тексту.
  const onTableDivider = (e: React.PointerEvent, table: SlideObject, axis: GrowAxis, index: number) => {
    if (e.button !== 0 || !slide || table.content.type !== "table") return;
    e.stopPropagation();
    const start = axis === "columns" ? table.content.columns[index] : table.content.rows[index].height;
    startDrag(e, { kind: "tableSize", table, axis, index, start, origin: toSlide(e), key: `drag:${slide.id}:${++dragSeq}` });
  };

  // Жёлтая точка на кромке выбранных ячеек: протяжка вниз или вправо заполняет ячейки дальше по ряду.
  const onAutofillDot = (e: React.PointerEvent, table: SlideObject, dir: AutofillDirection) => {
    if (e.button !== 0 || !slide) return;
    e.stopPropagation();
    useEditor.setState({ focus: "canvas" });
    startDrag(e, { kind: "autofill", table, dir, count: 0 });
    setFillDrag({ dir, count: 0 });
  };

  const onTableDividerFit = (table: SlideObject, axis: GrowAxis, index: number) => {
    if (!slide || !doc || table.content.type !== "table") return;
    const { type: _t, ...start } = table.content;
    const measure = (content: Parameters<typeof editorApi.measureCellText>[1], width: number) => editorApi.measureCellText(doc, content, width);
    const fitted = axis === "columns" ? fitColumnWidths(start, [index], measure) : fitRowHeights(start, [index], measure);
    void fitted.then((next) => {
      const size = tableSize(next);
      const object = { ...table, frame: { ...table.frame, width: size.width, height: size.height }, content: { type: "table" as const, ...next } };
      const label = axis === "columns" ? "подгонку ширины" : "подгонку высоты";
      return execute({ type: "batch", label, commands: [{ type: "updateObjects", slide: slide.id, objects: [object] }] }).then(() => seal());
    });
  };

  const onPointerMove = (e: React.PointerEvent) => {
    const d = drag.current;
    if (!d || !slide) return;
    const p = toSlide(e);
    const threshold = e.metaKey ? 0 : SNAP_PX / scale;
    if (d.kind === "moveLines") {
      if (d.table.content.type !== "table") return;
      const shift = { x: (p.x - d.origin.x) * scale, y: (p.y - d.origin.y) * scale };
      // Как в Keynote: строки поднимаются с места, когда мышь сдвинулась, а не от щелчка.
      if (!d.moved && Math.hypot(shift.x, shift.y) < LIFT_PX) return;
      d.moved = true;
      const offset = d.axis === "rows" ? p.y - d.table.frame.y : p.x - d.table.frame.x;
      const t = d.table.content;
      // Как в Keynote: за таблицей (дальше полосы линейки) линии вставки нет — отпустить значит
      // вынести строки в новую таблицу там, где призрак.
      if (pulledOut(t, d.table.frame, d.axis, d.from, d.count, p, PULL_OUT_PX / scale)) {
        const before = (sizes: number[]) => sizes.slice(0, d.from).reduce((a, b) => a + b, 0);
        const piece = d.axis === "rows" ? { x: d.table.frame.x, y: d.table.frame.y + before(t.rows.map((r) => r.height)) } : { x: d.table.frame.x + before(t.columns), y: d.table.frame.y };
        d.out = { x: piece.x + p.x - d.origin.x, y: piece.y + p.y - d.origin.y };
        d.to = null;
        // Над другой таблицей — встанут в неё, на линию вставки (как в Keynote).
        d.into = dropTarget(slide.objects, d.table.id, d.axis, p);
      } else {
        d.out = null;
        d.into = null;
        d.to = moveTarget(t, d.axis, d.from, d.count, offset);
      }
      setLineDrag({ axis: d.axis, from: d.from, count: d.count, to: d.to, shift, into: d.into ?? undefined });
      return;
    }
    if (d.kind === "rulerSelect") {
      if (d.table.content.type !== "table") return;
      const over = tableCellClamped(d.table, p);
      const index = d.axis === "rows" ? over.row : over.col;
      if (index === d.index) return;
      d.index = index;
      useEditor.setState({ activeCell: rulerSelection(d.table.content, d.table.id, useEditor.getState().activeCell, d.axis, index, true) });
      return;
    }
    if (d.kind === "autofill") {
      const sel = useEditor.getState().activeCell;
      if (d.table.content.type !== "table" || !sel) return;
      const over = tableCellClamped(d.table, p);
      d.count = autofillTarget(selectionRange(d.table.content, sel), d.dir, over).count;
      setFillDrag({ dir: d.dir, count: d.count });
      return;
    }
    if (d.kind === "tableSize") {
      if (d.table.content.type !== "table") return;
      const { type: _t, ...start } = d.table.content;
      const next = d.axis === "columns" ? resizedColumn(start, d.index, d.start, p.x - d.origin.x) : resizedRow(start, d.index, d.start, p.y - d.origin.y);
      const size = tableSize(next);
      const object = { ...d.table, frame: { ...d.table.frame, width: size.width, height: size.height }, content: { type: "table" as const, ...next } };
      const label = d.axis === "columns" ? "Ширина столбца" : "Высота строки";
      void send({ cmd: { type: "batch", label, commands: [{ type: "updateObjects", slide: slide.id, objects: [object] }] }, key: d.key });
      return;
    }
    if (d.kind === "grow") {
      if (d.table.content.type !== "table") return;
      const { type: _t, ...start } = d.table.content;
      const steps = growSteps(start, d.axis, d.axis === "columns" ? p.x - d.origin.x : p.y - d.origin.y);
      if (steps === d.steps) return;
      d.steps = steps;
      const next = growTable(start, d.axis, steps);
      const size = tableSize(next);
      const object = { ...d.table, frame: { ...d.table.frame, width: size.width, height: size.height }, content: { type: "table" as const, ...next } };
      const label = d.axis === "columns" ? "Число столбцов" : "Число строк";
      void send({ cmd: { type: "batch", label, commands: [{ type: "updateObjects", slide: slide.id, objects: [object] }] }, key: d.key });
      return;
    }
    if (d.kind === "cells") {
      const cell = tableCellAt(d.table, p);
      if (cell) dragCellsTo(cell.row, cell.col);
      return;
    }
    if (d.kind === "marquee") {
      const r = rectFromPoints(d.origin, p);
      setMarquee(r);
      const hits = objectsInMarquee(objects, r);
      useEditor.setState({ selectedObjects: [...new Set([...d.base, ...hits])] });
      return;
    }
    if (d.kind === "move") {
      let dx = p.x - d.origin.x;
      let dy = p.y - d.origin.y;
      if (!d.moved && Math.hypot(dx, dy) * scale < 3) return;
      d.moved = true;
      if (e.shiftKey) {
        if (Math.abs(dx) > Math.abs(dy)) dy = 0;
        else dx = 0;
      }
      const bounds = [...d.frames.values()].map(frameBounds);
      const union = bounds.reduce((a, b) => {
        const x = Math.min(a.x, b.x);
        const y = Math.min(a.y, b.y);
        return { x, y, width: Math.max(a.x + a.width, b.x + b.width) - x, height: Math.max(a.y + a.height, b.y + b.height) - y };
      });
      // Кадр встаёт на целые точки, и прилипание считается от уже округлённого положения: стрелки промежутков совпадают с кадром.
      dx = Math.round(dx);
      dy = Math.round(dy);
      const snap = snapMove({ ...union, x: union.x + dx, y: union.y + dy }, d.others, size, threshold, currentGuideOptions(), [...(slide.guides ?? []), ...layoutGuides]);
      dx += snap.dx;
      dy += snap.dy;
      const next = new Map([...d.frames].map(([id, f]) => [id, moveFrame(f, Math.round(dx), Math.round(dy))]));
      setMoveTip({
        cursor: { x: p.x * scale, y: p.y * scale },
        position: tipOrigin({ x: union.x + Math.round(dx), y: union.y + Math.round(dy) }, size),
        box: { ...union, x: union.x + Math.round(dx), y: union.y + Math.round(dy) },
      });
      update(next, snap.guides, d.key);
      return;
    }
    const start = d.start;
    if (d.kind === "resize") {
      const o = findObject(objects, d.id);
      // Объекты с «Сохранять пропорции» тянутся пропорционально (картинкам флажок ставится при вставке, но его можно снять —
      // замер k91); у угла Shift снимает это.
      const proportional = !!o?.lockAspect;
      const corner = d.handle.length === 2;
      const keep = corner && e.shiftKey !== proportional;
      // Боковая ручка с пропорциями или с Shift тянет и другую сторону, как у Keynote (замеры k87, k91);
      // Shift пропорций у неё не снимает, в отличие от угла. Прилипание — только у углов.
      const sideKeep = !corner && (proportional || e.shiftKey);
      let f = resizeFrame(start, d.handle, p, { keepAspect: keep || sideKeep, fromCenter: e.altKey, minSize: 8 });
      let g: typeof guides = [];
      const edges = { left: d.handle.includes("w"), right: d.handle.includes("e"), top: d.handle.includes("n"), bottom: d.handle.includes("s") };
      if (!start.rotation && !e.altKey && !sideKeep && !(corner && (e.shiftKey || proportional))) {
        const snapped = snapResizeEdges(f, edges, d.others, size, threshold, currentGuideOptions());
        f = { ...f, ...snapped.rect };
        g = snapped.guides;
      } else if (!start.rotation && !e.altKey && keep) {
        // Угол с сохранением пропорций прилипает к равным промежуткам и к размеру соседа, как у Keynote (замеры k78, k84).
        const snapped = snapResizeProportional(f, edges, d.others, threshold, currentGuideOptions());
        f = { ...f, ...snapped.rect };
        g = snapped.guides;
      }
      const shown = round(f);
      const diagonal = keep && !start.rotation ? diagonalCorners(shown, d.handle) : undefined;
      setResizeTip({ cursor: { x: p.x * scale, y: p.y * scale }, size: { width: shown.width, height: shown.height }, handle: d.handle, diagonal, box: frameBounds(shown) });
      update(new Map([[d.id, shown]]), g, d.key);
    } else if (d.kind === "rotate") {
      update(new Map([[d.id, { ...start, rotation: rotationByHandle(start, d.grab, p, e.shiftKey) }]]), [], d.key);
    } else if (d.kind === "lineEnd") {
      const o = findObject(objects, d.id);
      const elbow = o ? lineElbow(o) : undefined;
      const ends = endsOf(start, elbow);
      const fixed = d.end === "start" ? ends.end : ends.start;
      let q = p;
      if (e.shiftKey) {
        // Shift — угол кратен 45°.
        const a = Math.round(Math.atan2(p.y - fixed.y, p.x - fixed.x) / (Math.PI / 4)) * (Math.PI / 4);
        const len = Math.hypot(p.x - fixed.x, p.y - fixed.y);
        q = { x: fixed.x + Math.cos(a) * len, y: fixed.y + Math.sin(a) * len };
      }
      if (slide && elbow && o?.content.type === "shape" && o.content.geometry.type === "line") {
        // Угловая: рамка — габарит концов, угол начала меняется; соединённая — отсоединяется.
        const moved = d.end === "start" ? elbowFromEndpoints(q, fixed, elbow) : elbowFromEndpoints(fixed, q, elbow);
        const f = round(moved.frame);
        const content = detachedLine(o.content);
        setPreview(new Map([[d.id, f]]));
        useEditor.setState({ guides: [] });
        void send({ cmd: { type: "batch", label: "перемещение конца линии", commands: [{ type: "updateObjects", slide: slide.id, objects: [{ ...o, frame: f, content: { ...content, geometry: content.geometry.type === "line" ? { ...content.geometry, elbow: moved.elbow } : content.geometry } }] }] }, key: d.key });
        return;
      }
      const f = round(d.end === "start" ? lineFrameFromEndpoints(q, fixed, start.height) : lineFrameFromEndpoints(fixed, q, start.height));
      if (slide && o?.content.type === "shape" && o.content.connection) {
        // Конец соединительной линии потянули — она отсоединяется и дальше свободная соединительная.
        const content = detachedLine(o.content);
        setPreview(new Map([[d.id, f]]));
        useEditor.setState({ guides: [] });
        void send({ cmd: { type: "batch", label: "перемещение конца линии", commands: [{ type: "updateObjects", slide: slide.id, objects: [{ ...o, frame: f, content }] }] }, key: d.key });
        return;
      }
      update(new Map([[d.id, f]]), [], d.key);
    }
  };

  const update = (frames: Map<string, Frame>, g: typeof guides, key: string) => {
    setPreview(frames);
    if (useAppSettings.getState().snapHaptics && snappedAnew(useEditor.getState().guides, g)) hapticAlignment();
    useEditor.setState({ guides: g });
    if (slide) void send({ cmd: framesCommand(slide, [...frames].map(([id, frame]) => ({ id, frame }))), key });
  };

  const onPointerUp = async () => {
    const d = drag.current;
    drag.current = null;
    setMarquee(null);
    setMoveTip(null);
    setResizeTip(null);
    useEditor.setState({ guides: [] });
    if (!d) return;
    if (d.kind === "move" && !d.moved) {
      // Простой щелчок по одному из нескольких выбранных — оставить только его.
      setPreview(null);
      // Щелчок по уже выбранному тексту — сразу ввод с курсором в точке щелчка.
      if (d.typeAt) useEditor.setState({ selectedObjects: [d.clicked], editing: { kind: "text", object: d.clicked, selectAll: false, at: d.typeAt } });
      return;
    }
    if (d.kind === "marquee" || d.kind === "cells" || d.kind === "rulerSelect") return;
    if (d.kind === "autofill") {
      setFillDrag(null);
      await autofillCells(d.dir, d.count);
      return;
    }
    if (d.kind === "moveLines") {
      setLineDrag(null);
      if (d.moved && d.out) await extractSelectedLines(d.axis, d.out, d.into ?? undefined);
      else if (d.moved && d.to !== null) await moveSelectedLines(d.axis, d.to);
      else if (!d.moved && d.table.content.type === "table") useEditor.setState({ activeCell: rulerSelection(d.table.content, d.table.id, null, d.axis, d.click, false) });
      return;
    }
    await send.flush();
    await seal();
    setPreview(null);
  };

  // Жест прервала система: протяжка жёлтой точки сбрасывается, остальное завершается как обычно.
  const onPointerCancel = () => {
    if (drag.current?.kind === "autofill" || drag.current?.kind === "moveLines") {
      drag.current = null;
      setFillDrag(null);
      setLineDrag(null);
      return;
    }
    void onPointerUp();
  };

  // ---------- Двойной щелчок: ввод текста, ячейка таблицы

  const onDoubleClick = (e: React.MouseEvent) => {
    if (!slide) return;
    const p = toSlide(e);
    const id = hitTest(objects, p, SNAP_PX / scale);
    let o = objects.find((x) => x.id === id);
    if (!o || o.locked) return;
    // Двойной щелчок по группе, как в Keynote: объект с текстом внутри сразу открывается для ввода,
    // остальное (картинка, вложенная группа) выбирается. Точка щелчка переводится в систему членов группы (поворот и отражение отменяются).
    if (o.content.type === "group") {
      const members = o.content.objects;
      const inside = pointInGroupSpace(p, o);
      const inner = members.filter((m) => pointInFrame(inside, m.frame, SNAP_PX / scale)).pop();
      if (!inner || inner.locked) return;
      if (!holdsText(inner)) {
        useEditor.setState({ selectedObjects: [inner.id], activeCell: null });
        return;
      }
      o = inner;
    }
    if (holdsText(o)) {
      useEditor.setState({ selectedObjects: [o.id], editing: { kind: "text", object: o.id, selectAll: false, at: { x: e.clientX, y: e.clientY, word: true } } });
    } else if (o.content.type === "image" && objects.some((x) => x.id === o!.id)) {
      // Двойной щелчок по картинке — правка маски, как в Keynote.
      useEditor.setState({ selectedObjects: [o.id], activeCell: null });
      startImageMode("mask", o.id);
    } else if (o.content.type === "audio") {
      toggleMediaPlay(o.id);
    } else if (o.content.type === "table") {
      const cell = tableCellAt(o, p);
      if (cell) useEditor.setState({ selectedObjects: [o.id], activeCell: null, editing: { kind: "cell", object: o.id, ...cellOrigin(o.content, cell.row, cell.col) } });
    }
  };

  // Щелчок по букве или номеру на линейке выбирает столбец или строку, правый — с меню таблицы.
  // Как в Keynote: протяжка номера (буквы) выбранных целых строк (столбцов) переносит их,
  // протяжка по невыбранным — выбирает несколько подряд.
  const onTableRulerPick = (e: React.PointerEvent, o: SlideObject, axis: GrowAxis, index: number) => {
    e.stopPropagation();
    const t = o.content;
    if (t.type !== "table" || o.locked) return;
    const cur = useEditor.getState().activeCell;
    const r = cur?.object === o.id ? selectionRange(t, cur) : null;
    const whole = (s: typeof r) => !!s && (axis === "columns" ? s.row === 0 && s.rowEnd === t.rows.length - 1 : s.col === 0 && s.colEnd === t.columns.length - 1);
    const covers = (s: NonNullable<typeof r>) => (axis === "columns" ? index >= s.col && index <= s.colEnd : index >= s.row && index <= s.rowEnd);
    // Щелчок внутри уже выбранных целых столбцов или строк выбор не меняет: правый — для меню, левый — для протяжки.
    const inside = (e.button === 2 || (e.button === 0 && !e.shiftKey)) && whole(r) && covers(r!);
    if (!inside) useEditor.setState({ selectedObjects: [o.id], editing: null, focus: "canvas", activeCell: rulerSelection(t, o.id, cur, axis, index, e.shiftKey && e.button === 0) });
    if (e.button !== 0 || e.shiftKey) return;
    if (!inside) return startDrag(e, { kind: "rulerSelect", table: o, axis, index });
    const s = selectionRange(t, useEditor.getState().activeCell!);
    const [from, end] = axis === "columns" ? [s.col, s.colEnd] : [s.row, s.rowEnd];
    startDrag(e, { kind: "moveLines", table: o, axis, from, count: end - from + 1, to: null, click: index, origin: toSlide(e), moved: false, out: null, into: null });
  };

  // Стрелка у буквы или номера: выбирает столбец или строку (если они не в выборе) и открывает их меню.
  const onTableRulerMenu = (e: React.PointerEvent, o: SlideObject, axis: GrowAxis, index: number) => {
    e.stopPropagation();
    e.preventDefault();
    const t = o.content;
    if (t.type !== "table" || o.locked || e.button !== 0) return;
    const cur = useEditor.getState().activeCell;
    const r = cur?.object === o.id ? selectionRange(t, cur) : null;
    const inside = !!r && (axis === "columns" ? index >= r.col && index <= r.colEnd && r.row === 0 && r.rowEnd === t.rows.length - 1 : index >= r.row && index <= r.rowEnd && r.col === 0 && r.colEnd === t.columns.length - 1);
    if (!inside) useEditor.setState({ selectedObjects: [o.id], editing: null, focus: "canvas", activeCell: rulerSelection(t, o.id, cur, axis, index, false) });
    const box = (e.currentTarget as Element).getBoundingClientRect();
    const at = { x: box.left, y: box.bottom + 2, col: axis === "columns" ? index : undefined, ruler: axis };
    // «Вставить» серое при пустом буфере — спросить систему до показа меню.
    void clipboardHasContent().then((canPaste) => setMenu({ ...at, canPaste }));
  };

  const onContextMenu = (e: React.MouseEvent) => {
    e.preventDefault();
    if (!slide) return;
    const p = toSlide(e);
    const id = hitTest(objects, p, SNAP_PX / scale);
    if (id && !selectedObjects.includes(id)) useEditor.setState({ selectedObjects: [id], activeCell: null });
    // Правый щелчок по ячейке выбранной таблицы вне выбора выбирает её, как в Keynote.
    const table = objects.find((o) => o.id === id && o.content.type === "table" && !o.locked);
    const cell = table && selectedObjects.length === 1 && selectedObjects[0] === table.id ? tableCellAt(table, p) : null;
    if (table && cell && table.content.type === "table") {
      const cur = useEditor.getState().activeCell;
      const inside = cur?.object === table.id && (({ row, col, rowEnd, colEnd }) => cell.row >= row && cell.row <= rowEnd && cell.col >= col && cell.col <= colEnd)(selectionRange(table.content, cur));
      if (!inside) selectCell(table.id, cell.row, cell.col, false);
    }
    useEditor.setState({ focus: "canvas" });
    const at = { x: e.clientX, y: e.clientY, col: cell?.col };
    if (!cell) return setMenu(at);
    // Меню ячеек: «Вставить» серое при пустом буфере — спросить систему до показа меню.
    void clipboardHasContent().then((canPaste) => setMenu({ ...at, canPaste }));
  };

  const hasSel = selectedObjects.length > 0;
  // Выбраны ячейки — меню ячеек, как в Keynote: команды таблицы и буфер обмена, без пунктов объекта.
  const cellTarget = activeCell ? tableTarget() : null;
  const tableItem = (m: TableCommand | "separator"): MenuEntry =>
    m === "separator" || !cellTarget ? "separator" : { label: tableCommandLabel(m, cellTarget, menu?.col), disabled: !canRunTableCommand(m, cellTarget), onSelect: () => void runTableCommand(m, menu?.col) };
  const menuItems: MenuEntry[] = cellTarget && menu?.ruler
    ? rulerMenu(menu.ruler, rulerMenuState(menu.ruler, cellTarget, menu.canPaste ?? true, menu.col), {
        sortAscending: () => void runTableCommand("sortAscending", menu.col),
        sortDescending: () => void runTableCommand("sortDescending", menu.col),
        addBefore: () => void runTableCommand(menu.ruler === "columns" ? "addColumnBefore" : "addRowAbove"),
        addAfter: () => void runTableCommand(menu.ruler === "columns" ? "addColumnAfter" : "addRowBelow"),
        addHeaderRowAbove: () => void runHeaderRowCommand("addAbove"),
        addHeaderRowBelow: () => void runHeaderRowCommand("addBelow"),
        convertToHeaderRow: () => void runHeaderRowCommand("convert"),
        remove: () => void runTableCommand(menu.ruler === "columns" ? "deleteColumns" : "deleteRows"),
        fit: () => void fitSelectedToContent(menu.ruler!),
        cut: () => void cutSelection(),
        copy: () => void copySelection(),
        paste: () => void pasteFromClipboard(),
        pasteMatchStyle: () => void pasteMatchStyleAction(),
        clearAll: () => void clearAllCells(),
        toggleWrap: (on) => void setCellsWrapWords(on),
        showTitle: () => void showTableTitle(),
      })
    : cellTarget
    ? [
        ...TABLE_MENU.map(tableItem),
        "separator",
        ...cellClipboardMenu(
          { canPaste: menu?.canPaste ?? true, wrap: cellsWrapWords(cellTarget) },
          {
            cut: () => void cutSelection(),
            copy: () => void copySelection(),
            paste: () => void pasteFromClipboard(),
            pasteMatchStyle: () => void pasteMatchStyleAction(),
            clearAll: () => void clearAllCells(),
            toggleWrap: (on) => void setCellsWrapWords(on),
          },
        ),
      ]
    : [
        { label: "Вырезать", disabled: !hasSel, onSelect: () => void cutSelection() },
        { label: "Скопировать", disabled: !hasSel, onSelect: () => void copySelection() },
        { label: "Вставить", onSelect: () => void pasteText(null) },
        { label: "Дублировать", disabled: !hasSel, onSelect: () => void duplicateObjects() },
        { label: "Удалить", disabled: !hasSel, onSelect: () => void deleteObjects() },
        "separator",
        { label: "На передний план", disabled: !hasSel, onSelect: () => void layer("front") },
        { label: "Вперёд", disabled: !hasSel, onSelect: () => void layer("forward") },
        { label: "Назад", disabled: !hasSel, onSelect: () => void layer("backward") },
        { label: "На задний план", disabled: !hasSel, onSelect: () => void layer("back") },
        "separator",
        { label: "Сгруппировать", disabled: !canGroup(selected), onSelect: () => void groupSelection() },
        { label: "Разгруппировать", disabled: !canUngroup(selected), onSelect: () => void ungroupSelection() },
        "separator",
        { label: "Повторно применить макет слайда", disabled: !slide || slide.id.startsWith("layout:"), onSelect: () => slide && void execute({ type: "reapplySlideLayout", slide: slide.id }) },
      ];

  // Холст всегда в одной обёртке: при ⌘R он не пересоздаётся, и наблюдатель размера остаётся на нём.
  const framed = (canvas: ReactNode, rulers?: ReactNode) => <div className={rulersShown ? "canvas-frame canvas-frame--rulers" : "canvas-frame"}>{rulersShown ? rulers : null}{canvas}</div>;
  if (!presentation) return framed(<main className="canvas" ref={hostRef} />);
  if (!slide)
    return framed(
      <main className="canvas" ref={hostRef}>
        <p className="canvas__empty">Нет слайдов. Нажмите «Добавить слайд».</p>
      </main>,
    );

  const editedObject = editing ? findObject(objects, editing.object) : undefined;
  const linkObject = linkPopover ? findObject(objects, linkPopover) : undefined;
  // Режим картинки (маска, Мгновенная альфа) — только у объекта прямо на слайде.
  const imageModeObject = imageMode ? objects.find((o) => o.id === imageMode.object && o.content.type === "image") : undefined;
  // Серые контуры: пустые рамки, объект, который правится в «Структуре», и группа, внутри которой выбран объект.
  const outlines = [
    ...objects
      .filter((o) => (o.id === outlineEditing || showsPlaceholderOutline(o, slideLayout)) && !selectedObjects.includes(o.id) && o.id !== editedObject?.id)
      .map((o) => ({ key: `ph:${o.id}`, frame: shownFrame(o) })),
    ...enteredGroups(objects, selectedObjects).map((g) => ({ key: `grp:${g.id}`, frame: shownFrame(g) })),
  ];

  // Слои ввода — этого объекта: до их прихода холст целый, а поле прозрачно — текст не двоится и не прыгает.
  const editLayers = hiddenId && editSvg?.object === hiddenId ? editSvg : null;
  const shownSlideSvg = shownLift ? shownLift.slide : editLayers ? editLayers.below : svgs[slide.id];
  const aboveEditSvg = !shownLift && editLayers ? editLayers.above : null;

  const canvas = (
    <main
      className={`canvas ${focus === "canvas" ? "canvas--focused" : ""} ${motionPreview ? "" : "canvas--still"}`}
      ref={hostRef}
      onScroll={onCanvasScroll}
      onContextMenu={onContextMenu}
      // Серое поле вокруг слайда: щелчок снимает выбор, отсюда же тянется рамка выбора.
      onPointerDown={(e) => e.target === e.currentTarget && onPointerDown(e)}
      onPointerMove={(e) => e.target === e.currentTarget && onPointerMove(e)}
      onPointerUp={(e) => e.target === e.currentTarget && onPointerUp()}
      onPointerCancel={(e) => e.target === e.currentTarget && onPointerCancel()}
    >
      {/* Тень ручек: CSS-тень WebKit к фигурам внутри SVG не применяет, нужен фильтр SVG. */}
      <svg className="canvas__defs" aria-hidden="true"><filter id="handle-shadow"><feDropShadow dx={0} dy={0.5} stdDeviation={0.4} floodOpacity={0.075} /></filter></svg>
      <div className={previewing ? "stage stage--previewing" : "stage"} ref={stageRef} style={{ width: W, height: H }}>
        <OffSlideLayer svg={shownSlideSvg} above={aboveEditSvg} objects={objects} size={size} frameOf={frameOf} />
        <SlideSvg svg={shownSlideSvg} className="stage__slide" />
        {/* Призрак под линейкой и линией вставки: его ярлычок рисует TableGrip, линия остаётся насыщенной. */}
        {shownLift && lineDrag && selected[0]?.content.type === "table" ? <MoveGhost object={selected[0]} frame={frameOf(selected[0])} scale={scale} drag={lineDrag} svg={shownLift.ghost} /> : null}
        {doc && buildPreview?.slide === slide.id && (
          <BuildPreview key={buildPreview.nonce} doc={doc} slide={slide} size={size} builds={buildPreview.builds} nonce={buildPreview.nonce} onPlaying={setPreviewing} />
        )}
        {doc && slide.transition && transitionPreview?.slide === slide.id && (
          <TransitionPreview
            key={transitionPreview.nonce}
            doc={doc}
            slide={slide}
            next={presentation!.slides[slideAfterLeaving(presentation!.slides, presentation!.slides.findIndex((s) => s.id === slide.id), presentation!.show.loopShow) ?? -1] ?? null}
            transition={slide.transition}
            nonce={transitionPreview.nonce}
            onPlaying={setPreviewing}
          />
        )}
        {moveTip && showSizeAndPosition ? <MoveTip cursor={moveTip.cursor} position={moveTip.position} units={rulerUnits} /> : null}
        {guideDrag ? <GuideTip drag={guideDrag} size={size} units={rulerUnits} /> : null}
        {resizeTip && showSizeAndPosition ? <ResizeTip cursor={resizeTip.cursor} size={resizeTip.size} units={rulerUnits} /> : null}
        {presentation ? <FindHighlights slide={slide.id} objects={allObjects(objects)} frameOf={shownFrame} theme={presentation.theme} scale={scale} /> : null}
        <div className="stage__outlines">
          {outlines
            .filter((o) => o.frame.rotation === 0)
            .map((o) => (
              <StraightOutline key={o.key} frame={o.frame} scale={scale} />
            ))}
        </div>
        <svg
          className="stage__overlay"
          style={{ ...(guideColour === KEYNOTE_GUIDE_COLOUR ? {} : { "--guide": guideColour }), ...(layoutGuideColour === KEYNOTE_GUIDE_COLOUR ? {} : { "--layout-guide": layoutGuideColour }) } as CSSProperties}
          width={W}
          height={H}
          onPointerDown={onPointerDown}
          onPointerMove={onPointerMove}
          onPointerUp={onPointerUp}
          onPointerCancel={onPointerCancel}
          onDoubleClick={onDoubleClick}
        >
          {previewing || !layoutGuidesShown ? null : <LayoutGuideLines guides={layoutGuides} scale={scale} />}
          {previewing ? null : <OwnGuideLines guides={guidesHidden ? [] : (slide.guides ?? [])} drag={guideDrag} scale={scale} grip={guideGrip} />}
          {outlines
            .filter((o) => o.frame.rotation !== 0)
            .map((o) => (
              <polygon key={o.key} className="placeholder-outline" points={frameCorners(o.frame).map((p) => `${p.x * scale},${p.y * scale}`).join(" ")} />
            ))}
          {objects
            .filter(showsMediaButton)
            .map((o) => {
              // Кнопка выбора картинки в правом нижнем углу заполнителя, как в Keynote.
              // Живёт в слое поверх слайда: в миниатюры, показ и PDF не попадает.
              const f = shownFrame(o);
              return (
                <g
                  key={`media:${o.id}`}
                  className="media-button"
                  transform={`translate(${(f.x + f.width) * scale - MEDIA_BUTTON_INSET} ${(f.y + f.height) * scale - MEDIA_BUTTON_INSET})`}
                  onPointerDown={(e) => e.stopPropagation()}
                  onClick={(e) => {
                    e.stopPropagation();
                    void replaceImage(o.id);
                  }}
                >
                  <title>Выбрать картинку</title>
                  <circle r={13} />
                  <path d="M-6.5 -4.5h13v9h-13z M-6.5 3l4-4 3 3 2-2 4 3.5" />
                  <circle className="media-button__sun" cx={2.8} cy={-1.8} r={1.2} />
                </g>
              );
            })}
          {/* Значок ссылки — у каждого объекта со ссылкой, выбран он или нет, как в Keynote. */}
          {!previewing && !moveTip
            ? allObjects(objects)
                .filter((o) => o.link)
                .map((o) => <LinkBadge key={`link:${o.id}`} object={o} frame={shownFrame(o)} scale={scale} />)
            : null}
          {/* При правке текста блока рамка и восемь ручек остаются, как в Keynote; у фигуры их нет (замер 05.12, Keynote 14.5). Выбраны ячейки — рамки вокруг всей таблицы нет, как в Keynote: видна только рамка выбора ячеек. Выбрана таблица целиком — тоже без синего контура, только ручки (замер Keynote 01.12). У аудио — круглый синий контур в MediaOverlay. */}
          {/* Пока объект тянут, Keynote прячет рамку и ручки выделения: виден только ярлычок с позицией. */}
          {selected.map((o) => (moveTip || (editing?.kind === "cell" && o.id === editedObject?.id) || (editing?.kind === "text" && o.id === editedObject?.id && o.content.type === "shape") || o.id === activeCell?.object || o.content.type === "audio" || (penMode?.kind === "edit" && o.id === penMode.object) ? null : <SelectionOutline key={o.id} frame={shownFrame(o)} scale={scale} line={isLine(o)} framed={o.content.type !== "image" && o.content.type !== "video" && o.content.type !== "table"} bend={lineBend(o)} elbow={lineElbow(o)} marks={selected.length > 1} overflow={clipped.has(o.id)} />))}
          {selected.length === 1 && !editing && !lineDrag ? <CellSelectionOutline object={selected[0]} scale={scale} fill={fillDrag} onFillDot={selected[0].locked ? undefined : (e, dir) => onAutofillDot(e, selected[0], dir)} /> : null}
          {selected.length === 1 && selected[0].content.type === "table" && !selected[0].locked && !imageModeObject && !transformedParent(objects, selected[0].id) ? (
            <TableGrip
              object={selected[0]}
              frame={frameOf(selected[0])}
              scale={scale}
              onPointerDown={(e) => onTableGrip(e, selected[0])}
              onGrow={(e, axis) => onTableGrow(e, selected[0], axis)}
              onDivider={(e, axis, index) => onTableDivider(e, selected[0], axis, index)}
              onDividerFit={(axis, index) => onTableDividerFit(selected[0], axis, index)}
              onRulerPick={(e, axis, index) => onTableRulerPick(e, selected[0], axis, index)}
              onRulerMenu={(e, axis, index) => onTableRulerMenu(e, selected[0], axis, index)}
              lift={lineDrag}
            />
          ) : null}
          {lineDrag?.into ? <DropLine objects={objects} into={lineDrag.into} axis={lineDrag.axis} scale={scale} /> : null}
          {!moveTip && selected.length === 1 && selected[0].content.type !== "audio" && (!editing || (editing.kind === "text" && selected[0].content.type !== "shape")) && activeCell?.object !== selected[0].id && !imageModeObject && !penMode && !selected[0].locked && !transformedParent(objects, selected[0].id) ? (
            <Handles
              object={selected[0]}
              frame={frameOf(selected[0])}
              scale={scale}
              overflow={clipped.has(selected[0].id)}
              rotating={rotateKey}
              only={resizeTip?.handle}
              onHandle={(e, h) => {
                e.stopPropagation();
                const o = selected[0];
                const key = `drag:${slide.id}:${++dragSeq}`;
                useEditor.setState({ focus: "canvas" });
                // ⌘ + ручка — поворот, как в Keynote.
                if (e.metaKey && h !== "start" && h !== "end" && canTurn([o])) startDrag(e, { kind: "rotate", id: o.id, start: o.frame, grab: toSlide(e), key });
                else if (h === "start" || h === "end") startDrag(e, { kind: "lineEnd", id: o.id, end: h, start: o.frame, key });
                else startDrag(e, { kind: "resize", id: o.id, handle: h, start: o.frame, others: othersBounds(new Set([o.id])), key });
              }}
            />
          ) : null}
          {!moveTip && selected.length === 1 && !editing && !penMode && !selected[0].locked && !transformedParent(objects, selected[0].id) ? <ShapeControls object={selected[0]} scale={scale} toSlide={toSlide} /> : null}
          {allObjects(objects).filter((o) => clipped.has(o.id)).map((o) => <OverflowMark key={`overflow:${o.id}`} frame={shownFrame(o)} scale={scale} />)}
          <ActionPathOverlay slide={slide} scale={scale} toSlide={toSlide} />
          {resizeTip?.diagonal ? <ResizeDiagonal from={resizeTip.diagonal.from} to={resizeTip.diagonal.to} scale={scale} /> : null}
          {guides.map((g, i) =>
            g.spacing ? (
              <SpacingArrow key={i} guide={g} scale={scale} />
            ) : (
              <GuideLine key={i} guide={g} scale={scale} />
            ),
          )}
          {marquee ? <rect className="marquee" x={marquee.x * scale} y={marquee.y * scale} width={marquee.width * scale} height={marquee.height * scale} /> : null}
        </svg>
        {linkObject && stageRef.current && !previewing ? (
          <LinkPopover
            object={linkObject}
            frame={shownFrame(linkObject)}
            scale={scale}
            stage={stageRef.current.getBoundingClientRect()}
            slideIds={presentation.slides.map((s) => s.id)}
            current={presentation.slides.findIndex((s) => s.id === slide.id)}
          />
        ) : null}
        {!previewing ? <MediaOverlay objects={allObjects(objects)} selectedIds={selectedObjects} scale={scale} frameOf={shownFrame} /> : null}
        {!previewing && selected.length === 1 && !selected[0].locked && selected[0].content.type === "gallery" ? <GalleryArrows object={selected[0]} scale={scale} frameOf={shownFrame} /> : null}
        {imageMode && imageModeObject ? (
          <ImageModeLayer key={`${imageMode.kind}:${imageModeObject.id}`} object={imageModeObject} kind={imageMode.kind} scale={scale} width={W} height={H} toSlide={toSlide} />
        ) : null}
        {penMode ? <PenLayer mode={penMode} scale={scale} width={W} height={H} toSlide={toSlide} /> : null}
        {selected.length === 1 && !editing && !imageModeObject ? <CellControls object={selected[0]} scale={scale} /> : null}
        {selected.length === 1 && !editing && !imageModeObject ? <CellErrorSign object={selected[0]} scale={scale} /> : null}
        {selected.length === 1 && !editing && !previewing && !preview ? <ChartEditButton object={selected[0]} scale={scale} /> : null}
        {selected.length === 1 && !editing && !previewing && !preview ? <ChartSeriesMarks object={selected[0]} scale={scale} /> : null}
        {selected.length === 1 && !editing && !previewing && !preview ? <ChartReferenceLines object={selected[0]} scale={scale} /> : null}
        {!previewing ? <CommentLayer slide={slide} scale={scale} /> : null}
        {editing && editedObject ? <EditingLayer key={`${editing.kind}:${editing.object}:${editing.kind === "cell" ? `${editing.row}:${editing.col}` : ""}`} object={editedObject} scale={scale} shown={!hiddenId || !!editLayers} /> : null}
        {/* Объекты выше редактируемого — над полем ввода, как у Keynote: полоса поверх плашки не пропадает. */}
        {aboveEditSvg ? <SlideSvg svg={aboveEditSvg} className="stage__slide stage__above-edit" /> : null}
      </div>
      {menu ? <ContextMenu x={menu.x} y={menu.y} items={menuItems} onClose={() => setMenu(null)} /> : null}
    </main>
  );
  return framed(canvas, <Rulers host={hostRef} stage={stageRef} scale={scale} slide={size} marks={moveTip?.box ?? resizeTip?.box ?? null} guideMark={guideDrag?.inside ? { axis: guideDrag.axis, at: guideDrag.position } : null} grip={guideGrip} />);
}

/** Строка и столбец таблицы под точкой слайда; за краем таблицы — крайние. */
function tableCellClamped(o: SlideObject, p: Point): { row: number; col: number } {
  if (o.content.type !== "table") return { row: 0, col: 0 };
  const t = o.content;
  const local = rotatePoint(p, center(o.frame), -o.frame.rotation);
  const size = tableSize(t);
  const x = Math.min(Math.max(local.x - o.frame.x, 0), size.width - 0.01);
  const y = Math.min(Math.max(local.y - o.frame.y, 0), size.height - 0.01);
  return cellAt(t, { x, y }) ?? { row: 0, col: 0 };
}

/** Ячейка таблицы под точкой слайда (поворот рамки отменяется). */
function tableCellAt(o: SlideObject, p: Point) {
  if (o.content.type !== "table") return null;
  const local = rotatePoint(p, center(o.frame), -o.frame.rotation);
  return cellAt(o.content, { x: local.x - o.frame.x, y: local.y - o.frame.y });
}

const GRIP_PX = 5;
const GRIP_OFFSET_PX = 9;
/** Кружок на пересечении линеек и синее кольцо в нём (замер Keynote). */
const RULER_CORNER_PX = 10.5;
const RULER_GRIP_PX = 4.75;
/** Скругление полос с буквами и номерами, как у Keynote. */
const RULER_RADIUS_PX = 4;
/** Полоса, за которую ловится граница столбца или строки на линейке, точки экрана. */
const RULER_DIVIDER_HIT_PX = 8;

/** Кружок переноса таблицы — снаружи левого верхнего угла, поворачивается с таблицей.
 *  У неповёрнутой — с линейками букв столбцов и номеров строк, как в Keynote. */
/** Стрелка меню у буквы столбца или номера строки: видна при наведении, как в Keynote. */
const RULER_ARROW_PX = 13;
function RulerArrow({ label, x, y, onPointerDown }: { label: string; x: number; y: number; onPointerDown: (e: React.PointerEvent) => void }) {
  const h = RULER_ARROW_PX / 2;
  return (
    <g className="table-ruler__arrow" role="button" aria-label={label} onPointerDown={onPointerDown}>
      <rect x={x - h} y={y - h} width={RULER_ARROW_PX} height={RULER_ARROW_PX} rx={3} />
      <path d={`M${x - 3},${y - 1.5} L${x},${y + 1.5} L${x + 3},${y - 1.5}`} />
    </g>
  );
}

export function TableGrip({
  object,
  frame,
  scale,
  onPointerDown,
  onGrow,
  onDivider,
  onDividerFit,
  onRulerPick,
  onRulerMenu,
  lift = null,
}: {
  object: SlideObject;
  frame: Frame;
  scale: number;
  onPointerDown: (e: React.PointerEvent) => void;
  onGrow: (e: React.PointerEvent, axis: GrowAxis) => void;
  onDivider: (e: React.PointerEvent, axis: GrowAxis, index: number) => void;
  onDividerFit: (axis: GrowAxis, index: number) => void;
  onRulerPick: (e: React.PointerEvent, axis: GrowAxis, index: number) => void;
  onRulerMenu: (e: React.PointerEvent, axis: GrowAxis, index: number) => void;
  /** Протяжка строк (столбцов): на линейке их нет, линия — на месте, куда они встанут. */
  lift?: LineDrag | null;
}) {
  const sel = useEditor((s) => s.activeCell);
  const rulers = object.content.type === "table" ? tableRulers(object.content, frame, scale, sel?.object === object.id ? sel : null, lift) : null;
  const ghost = lift && object.content.type === "table" ? liftedPiece(object.content, frame, scale, lift) : null;
  const d = GRIP_OFFSET_PX / scale;
  const p = rulers ? rulers.grip : (({ x, y }) => ({ x: x * scale, y: y * scale }))(rotatePoint({ x: frame.x - d, y: frame.y - d }, center(frame), frame.rotation));
  return (
    <g className="table-grip">
      {rulers ? (
        <g className={lift ? "table-ruler table-ruler--lifting" : "table-ruler"}>
          <rect className="table-ruler__bar" rx={RULER_RADIUS_PX} {...rulers.columnBar} />
          <rect className="table-ruler__bar" rx={RULER_RADIUS_PX} {...rulers.rowBar} />
          {rulers.columns.map((c, i) => c.lifted ? null : (
              <g key={c.label} className={rulerCellClass(c)}>
                <rect x={c.x} y={rulers.columnBar.y} width={c.width} height={rulers.columnBar.height} onPointerDown={(e) => onRulerPick(e, "columns", i)} />
                {c.x > rulers.columnBar.x ? <line className="table-ruler__sep" x1={c.x} x2={c.x} y1={rulers.columnBar.y} y2={rulers.columnBar.y + rulers.columnBar.height} /> : null}
                <text x={c.x + c.width / 2} y={rulers.columnBar.y + rulers.columnBar.height / 2}>{c.label}</text>
                <RulerArrow label={`Меню столбца ${c.label}`} x={c.x + c.width - RULER_ARROW_PX / 2 - 2} y={rulers.columnBar.y + rulers.columnBar.height / 2} onPointerDown={(e) => onRulerMenu(e, "columns", i)} />
              </g>
          ))}
          {rulers.rows.map((c, i) => c.lifted ? null : (
              <g key={c.label} className={rulerCellClass(c)}>
                <rect x={rulers.rowBar.x} y={c.y} width={rulers.rowBar.width} height={c.height} onPointerDown={(e) => onRulerPick(e, "rows", i)} />
                {c.y > rulers.rowBar.y ? <line className="table-ruler__sep" x1={rulers.rowBar.x} x2={rulers.rowBar.x + rulers.rowBar.width} y1={c.y} y2={c.y} /> : null}
                <text x={rulers.rowBar.x + rulers.rowBar.width / 2} y={c.y + c.height / 2}>{c.label}</text>
                <RulerArrow label={`Меню строки ${c.label}`} x={rulers.rowBar.x + rulers.rowBar.width / 2} y={c.y + c.height - RULER_ARROW_PX / 2 - 2} onPointerDown={(e) => onRulerMenu(e, "rows", i)} />
              </g>
          ))}
          <rect className="table-ruler__outline" rx={RULER_RADIUS_PX} {...rulers.columnBar} />
          <rect className="table-ruler__outline" rx={RULER_RADIUS_PX} {...rulers.rowBar} />
          {ghost ? <GhostTab rect={ghost.tab} shift={lift?.shift} /> : null}
          {lift && lift.to !== null ? <MoveLine rulers={rulers} axis={lift.axis} to={lift.to} /> : null}
          <circle className="table-ruler__corner" cx={p.x} cy={p.y} r={RULER_CORNER_PX} />
          {rulers.columnDividers.map((d) => (
            <rect
              key={`c${d.index}`}
              className="table-ruler__divider"
              aria-label={`Ширина столбца ${rulers.columns[d.index].label}`}
              x={d.x - RULER_DIVIDER_HIT_PX / 2}
              y={rulers.columnBar.y}
              width={RULER_DIVIDER_HIT_PX}
              height={rulers.columnBar.height}
              style={{ cursor: "col-resize" }}
              onPointerDown={(e) => onDivider(e, "columns", d.index)}
              onDoubleClick={(e) => {
                e.stopPropagation();
                onDividerFit("columns", d.index);
              }}
            />
          ))}
          {rulers.rowDividers.map((d) => (
            <rect
              key={`r${d.index}`}
              className="table-ruler__divider"
              aria-label={`Высота строки ${rulers.rows[d.index].label}`}
              x={rulers.rowBar.x}
              y={d.y - RULER_DIVIDER_HIT_PX / 2}
              width={rulers.rowBar.width}
              height={RULER_DIVIDER_HIT_PX}
              style={{ cursor: "row-resize" }}
              onPointerDown={(e) => onDivider(e, "rows", d.index)}
              onDoubleClick={(e) => {
                e.stopPropagation();
                onDividerFit("rows", d.index);
              }}
            />
          ))}
        </g>
      ) : null}
      {rulers ? <GrowButton at={rulers.addColumn} axis="columns" onPointerDown={(e) => onGrow(e, "columns")} /> : null}
      {rulers ? <GrowButton at={rulers.addRow} axis="rows" onPointerDown={(e) => onGrow(e, "rows")} /> : null}
      <circle className={rulers ? "table-grip__mark table-grip__mark--ruler" : "table-grip__mark"} cx={p.x} cy={p.y} r={rulers ? RULER_GRIP_PX : GRIP_PX} />
      <circle className="table-grip__hit" cx={p.x} cy={p.y} r={GRIP_PX + 5} onPointerDown={onPointerDown} aria-label="Перенести таблицу" />
    </g>
  );
}

/** Протяжка строк (столбцов) `from…from+count-1`: `to` — место вставки (null — туда нельзя), `shift` — сдвиг призрака, точки экрана. */
type LineDrag = { axis: GrowAxis; from: number; count: number; to: number | null; shift?: Point; into?: DropInto };

/** Другая таблица, куда встанут вытянутые строки (столбцы), и место вставки в ней. */
type DropInto = { object: string; at: number };

/** Таблица слайда под указателем (верхняя, не повёрнутая, не закреплённая), кроме своей, и место вставки в ней. */
function dropTarget(objects: SlideObject[], self: string, axis: GrowAxis, p: Point): DropInto | null {
  for (let i = objects.length - 1; i >= 0; i--) {
    const o = objects[i];
    if (o.id === self || o.locked || o.content.type !== "table" || o.frame.rotation !== 0) continue;
    const at = dropIndex(o.content, o.frame, axis, p);
    if (at !== null) return { object: o.id, at };
  }
  return null;
}

/** Линия вставки над таблицей, куда отпустят вытянутые строки (столбцы). */
function DropLine({ objects, into, axis, scale }: { objects: SlideObject[]; into: DropInto; axis: GrowAxis; scale: number }) {
  const o = objects.find((x) => x.id === into.object);
  const rulers = o?.content.type === "table" ? tableRulers(o.content, o.frame, scale, null) : null;
  return rulers ? <MoveLine rulers={rulers} axis={axis} to={into.at} /> : null;
}

/** Сдвиг мыши, после которого строки (столбцы) поднимаются с места, точки экрана. */
const LIFT_PX = 3;
/** Строки вытянуты за таблицу, когда указатель дальше от её края, чем полоса линейки (точки экрана). */
const PULL_OUT_PX = 32;

/** Толщина линии вставки, точки экрана (замер Keynote: ~4,5). */
const MOVE_LINE_PX = 4;

/** Линия вставки при протяжке строк (столбцов), как в Keynote: поперёк сомкнутой таблицы, без линеек. */
function MoveLine({ rulers, axis, to }: { rulers: NonNullable<ReturnType<typeof tableRulers>>; axis: GrowAxis; to: number }) {
  const { columnBar: cb, rowBar: rb } = rulers;
  if (axis === "rows") {
    const y = rulers.rows[to]?.y ?? rb.y + rb.height;
    return <rect className="table-ruler__move-line" data-testid="table-move-line" x={cb.x} y={y - MOVE_LINE_PX / 2} width={cb.width} height={MOVE_LINE_PX} />;
  }
  const x = rulers.columns[to]?.x ?? cb.x + cb.width;
  return <rect className="table-ruler__move-line" data-testid="table-move-line" x={x - MOVE_LINE_PX / 2} y={rb.y} width={MOVE_LINE_PX} height={rb.height} />;
}

function rulerCellClass(c: RulerCell): string {
  return c.whole ? "table-ruler__cell table-ruler__cell--whole" : c.on ? "table-ruler__cell table-ruler__cell--on" : "table-ruler__cell";
}

/** Синий ярлычок призрака на линейке: сплошной, идёт за мышью вместе с призраком. */
function GhostTab({ rect, shift }: { rect: Rect; shift?: Point }) {
  const s = shift ?? { x: 0, y: 0 };
  return <rect className="table-move-ghost__tab" data-testid="table-move-ghost-tab" rx={RULER_RADIUS_PX} {...rect} transform={`translate(${s.x} ${s.y})`} />;
}

/** Запас обрезки призрака, точки экрана: крайние границы ячеек лежат на краю куска и видны целиком. */
const GHOST_EDGE_PX = 2;

/** Призрак строк (столбцов) в протяжке, как в Keynote: копия куска таблицы на подложке фона слайда
 *  с границами ячеек, идёт за мышью. `svg` — слайд, где нарисована только эта таблица. */
function MoveGhost({ object, frame, scale, drag, svg }: { object: SlideObject; frame: Frame; scale: number; drag: LineDrag; svg: string }) {
  const ghost = object.content.type === "table" ? liftedPiece(object.content, frame, scale, drag) : null;
  if (!ghost) return null;
  const p = ghost.piece;
  const e = GHOST_EDGE_PX;
  const shift = drag.shift ?? { x: 0, y: 0 };
  return (
    <div className="table-move-ghost" data-testid="table-move-ghost" style={{ transform: `translate(${shift.x}px, ${shift.y}px)` }}>
      <div className="table-move-ghost__piece" style={{ clipPath: `inset(${p.y - e}px calc(100% - ${p.x + p.width + e}px) calc(100% - ${p.y + p.height + e}px) ${p.x - e}px)` }}>
        <SlideSvg svg={svg} className="stage__slide" />
      </div>
    </div>
  );
}

/** Кружок «‖» (столбцы) или «=» (строки): две синие черты 10 точек через 3 точки (замер Keynote). */
function GrowButton({ at, axis, onPointerDown }: { at: Point; axis: GrowAxis; onPointerDown: (e: React.PointerEvent) => void }) {
  const bars = [-1.5, 1.5].map((o) =>
    axis === "columns" ? { x1: at.x + o, x2: at.x + o, y1: at.y - 5, y2: at.y + 5 } : { x1: at.x - 5, x2: at.x + 5, y1: at.y + o, y2: at.y + o },
  );
  return (
    <g className="table-grow" onPointerDown={onPointerDown} aria-label={axis === "columns" ? "Добавить столбцы" : "Добавить строки"} style={{ cursor: axis === "columns" ? "ew-resize" : "ns-resize" }}>
      <circle className="table-ruler__corner" cx={at.x} cy={at.y} r={RULER_CORNER_PX} />
      {bars.map((b, i) => (
        <line key={i} className="table-grow__bar" {...b} />
      ))}
    </g>
  );
}

/** Рамка выбранных ячеек, как в Keynote: тонкий синий контур чуть снаружи ячеек без заливки,
 *  белые кружки на левом верхнем и правом нижнем углах; в одной пустой ячейке мигает курсор. */
export function CellSelectionOutline({
  object,
  scale,
  fill,
  onFillDot,
}: {
  object: SlideObject;
  scale: number;
  fill: { dir: AutofillDirection; count: number } | null;
  onFillDot?: (e: React.PointerEvent, dir: AutofillDirection) => void;
}) {
  const sel = useEditor((s) => s.activeCell);
  const theme = useDocument((s) => s.presentation?.theme);
  if (!sel || sel.object !== object.id || object.content.type !== "table" || !selectionFits(object.content, sel)) return null;
  const table = object.content;
  const range = selectionRange(table, sel);
  const r = rangeRect(table, range);
  const f = object.frame;
  const c = center(f);
  const out = CELL_SELECTION_OUTSET_PX / scale;
  const toScreen = (q: { x: number; y: number }) => {
    const p = rotatePoint({ x: f.x + q.x, y: f.y + q.y }, c, f.rotation);
    return { x: p.x * scale, y: p.y * scale };
  };
  const corners = [
    { x: r.x - out, y: r.y - out },
    { x: r.x + r.width + out, y: r.y - out },
    { x: r.x + r.width + out, y: r.y + r.height + out },
    { x: r.x - out, y: r.y + r.height + out },
  ].map(toScreen);
  const single = range.rowEnd === range.row && range.colEnd === range.col;
  // Жёлтые точки автозаполнения — посередине нижней и правой кромок (видны при наведении, как в Keynote).
  const mid = (a: Point, b: Point) => ({ x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 });
  const dots: { dir: AutofillDirection; at: Point }[] = [
    { dir: "down", at: mid(corners[2], corners[3]) },
    { dir: "right", at: mid(corners[1], corners[2]) },
  ];
  // Пока тянут — жёлтая рамка вокруг ячеек, которые заполнятся.
  const target = fill && fill.count > 0
    ? (() => {
        const n = fill.dir === "down" ? Math.min(fill.count, table.rows.length - 1 - range.rowEnd) : Math.min(fill.count, table.columns.length - 1 - range.colEnd);
        const area = fill.dir === "down" ? { ...range, row: range.rowEnd + 1, rowEnd: range.rowEnd + n } : { ...range, col: range.colEnd + 1, colEnd: range.colEnd + n };
        const a = rangeRect(table, area);
        return [
          { x: a.x - out, y: a.y - out },
          { x: a.x + a.width + out, y: a.y - out },
          { x: a.x + a.width + out, y: a.y + a.height + out },
          { x: a.x - out, y: a.y + a.height + out },
        ].map(toScreen);
      })()
    : null;
  const cell = cellAtGrid(table, range.row, range.col)?.cell;
  const caret = single && theme && cell && showsEmptyCellCaret(cell) ? emptyCellCaret(theme, cell.text, r) : null;
  const caretEnds = caret ? [toScreen(caret.top), toScreen(caret.bottom)] : null;
  return (
    <g className="cell-selection-group">
      <polygon className="cell-selection" points={corners.map((q) => `${q.x},${q.y}`).join(" ")} />
      {caretEnds ? <line className="cell-caret" x1={caretEnds[0].x} y1={caretEnds[0].y} x2={caretEnds[1].x} y2={caretEnds[1].y} /> : null}
      {[corners[0], corners[2]].map((q, i) => (
        <circle key={i} className="cell-selection__knob" cx={q.x} cy={q.y} r={CELL_KNOB_RADIUS_PX} />
      ))}
      {target ? <polygon className="cell-autofill-target" points={target.map((q) => `${q.x},${q.y}`).join(" ")} /> : null}
      {onFillDot
        ? dots.map((d) => (
            <g key={d.dir} className={fill?.dir === d.dir ? "cell-autofill cell-autofill--active" : "cell-autofill"} onPointerDown={(e) => onFillDot(e, d.dir)} aria-label={d.dir === "down" ? "Автозаполнение вниз" : "Автозаполнение вправо"}>
              <circle className="cell-autofill__hit" cx={d.at.x} cy={d.at.y} r={AUTOFILL_HIT_PX} />
              <circle className="cell-autofill__dot" cx={d.at.x} cy={d.at.y} r={AUTOFILL_DOT_PX} />
            </g>
          ))
        : null}
    </g>
  );
}

// Замер Keynote: контур 1 пт на ≈1,5 пт снаружи ячеек, кружок ≈7 пт в поперечнике.
const CELL_SELECTION_OUTSET_PX = 1.5;
const CELL_KNOB_RADIUS_PX = 3;
// Жёлтая точка автозаполнения: вид при наведении в Keynote не снят, размер — наш.
const AUTOFILL_DOT_PX = 4;
const AUTOFILL_HIT_PX = 8;

/** Курсор пустой ячейки: по выравниванию абзаца и по вертикали ячейки, высотой в строку шрифта. */
function emptyCellCaret(theme: Theme, text: TextContent, r: { x: number; y: number; width: number; height: number }) {
  const size = resolveCharStyle(theme, text).fontSize;
  const align = commonParagraphValue(theme, text, "align");
  const h = size * 1.2;
  const { left, right, top, bottom } = text.insets;
  const x = align === "center" || align === "justify" ? r.x + (r.width + left - right) / 2 : align === "right" ? r.x + r.width - right : r.x + left;
  const y = text.verticalAlign === "top" ? r.y + top : text.verticalAlign === "bottom" ? r.y + r.height - bottom - h : r.y + (r.height + top - bottom - h) / 2;
  return { top: { x, y }, bottom: { x, y: y + h } };
}

// Без поворота — целые точки; с поворотом — сотые, чтобы неподвижный угол не дрожал.
const round = (f: Frame): Frame => {
  const r = (n: number) => (f.rotation ? Math.round(n * 100) / 100 : Math.round(n));
  return { x: r(f.x), y: r(f.y), width: Math.max(1, r(f.width)), height: Math.max(1, r(f.height)), rotation: f.rotation };
};

/** Заполнитель текста макета: в редакторе его рамка видна тонким серым контуром, в показе и PDF — нет. */

/** Контур выбранного объекта. При выборе нескольких, как в Keynote, —
 *  ручки на каждом объекте (только знак выбора, без перетаскивания). */
/** Рамка без поворота и её ручки — по целым точкам экрана: линия в 1 точку ложится ровно в 2 пикселя, как у Keynote. */
const onGrid = (v: number, rotation: number) => (rotation === 0 ? Math.round(v) : v);
/** Квадрат ручки: снаружи 6 точек вместе с каймой, как у Keynote; у концов линии — 4,5 (`LINE_MARK_PX`). */
const handleRect = (p: { x: number; y: number }, scale: number, rotation: number, size = HANDLE_PX) =>
  handleBox({ x: onGrid(p.x * scale, rotation), y: onGrid(p.y * scale, rotation) }, size);

/** `framed: false` — без синего контура, одни ручки: так Keynote выделяет картинку. */
function SelectionOutline({ frame, scale, line, framed, bend, elbow, marks, overflow }: { frame: Frame; scale: number; line: boolean; framed: boolean; bend?: number; elbow?: Elbow; marks: boolean; overflow: boolean }) {
  const mark = (p: { x: number; y: number }, key: string) => <rect key={key} className="handle" {...(line ? handleRect(p, scale, 0, LINE_MARK_PX) : handleRect(p, scale, frame.rotation))} />;
  if (line) {
    const { start, end } = endsOf(frame, elbow);
    return (
      <>
        {elbow ? (
          <path className="selection selection--line" fill="none" d={elbowSvgPath(frame, elbow, scale)} />
        ) : bend === undefined ? (
          <line className="selection selection--line" x1={start.x * scale} y1={start.y * scale} x2={end.x * scale} y2={end.y * scale} />
        ) : (
          <path className="selection selection--line" fill="none" d={curveSvgPath(frame, bend, scale)} />
        )}
        {marks ? [mark(start, "start"), mark(end, "end")] : null}
      </>
    );
  }
  const pts = frameCorners(frame).map((p) => `${onGrid(p.x * scale, frame.rotation)},${onGrid(p.y * scale, frame.rotation)}`).join(" ");
  const hp = handlePoints(frame);
  return (
    <>
      {framed ? <polygon className="selection" points={pts} /> : null}
      {marks ? HANDLES.filter((h) => !(overflow && h === "s")).map((h) => mark(hp[h], h)) : null}
    </>
  );
}

type HandleId = Handle | "start" | "end";

/** Неподвижный угол рамки и угол под ручкой `handle` (угловой). */
function diagonalCorners(f: Frame, handle: Handle): { from: Point; to: Point } {
  const [left, right, top, bottom] = [f.x, f.x + f.width, f.y, f.y + f.height];
  const east = handle.includes("e");
  const south = handle.includes("s");
  return { from: { x: east ? left : right, y: south ? top : bottom }, to: { x: east ? right : left, y: south ? bottom : top } };
}
/** У таблицы, как в Keynote, ручки только справа, снизу и в углу между ними. */
const TABLE_HANDLES: Handle[] = ["e", "se", "s"];
/** Высота текстового блока растёт под текст — у Keynote только две ручки, по бокам. */
const GROW_HANDLES: Handle[] = ["w", "e"];
const growsWithText = (o: SlideObject) => o.content.type === "text" && o.content.text.autofit === "growHeight";

/** Значок «текст не влез»: белый квадрат с плюсом на середине нижнего края рамки. */
function OverflowMark({ frame, scale }: { frame: Frame; scale: number }) {
  const m = overflowMark(frame, scale);
  const { x, y } = m.center;
  const a = m.plus / 2;
  return (
    <g className="overflow-mark" data-overflow-mark="" transform={m.rotation ? `rotate(${m.rotation} ${x} ${y})` : undefined}>
      <rect className="overflow-mark__box" {...m.box} />
      <path className="overflow-mark__plus" d={`M${x - a} ${y}H${x + a}M${x} ${y - a}V${y + a}`} />
    </g>
  );
}

/** У текста, который не влез, нижнюю среднюю ручку заменяет значок (`OverflowMark`), как у Keynote. */
function Handles({ object, frame, scale, rotating, overflow, only, onHandle }: { object: SlideObject; frame: Frame; scale: number; rotating: boolean; overflow: boolean; only?: HandleId; onHandle: (e: React.PointerEvent, h: HandleId) => void }) {
  if (isLine(object)) {
    const { start, end } = endsOf(frame, lineElbow(object));
    return (
      <>
        {(["start", "end"] as const).map((h) => {
          const p = h === "start" ? start : end;
          // Как у Keynote: концы линии — те же белые квадратные ручки, что у рамки.
          return (
            <g key={h}>
              <rect className="handle" {...handleRect(p, scale, 0, LINE_MARK_PX)} />
              <rect className="handle-hit handle--end" x={p.x * scale - HANDLE_HIT_PX / 2} y={p.y * scale - HANDLE_HIT_PX / 2} width={HANDLE_HIT_PX} height={HANDLE_HIT_PX} onPointerDown={(e) => onHandle(e, h)} />
            </g>
          );
        })}
      </>
    );
  }
  const pts = handlePoints(frame);
  const visible = resizeHandlesOnScreen(frame.width * scale, frame.height * scale);
  const cursor = (h: Handle) => (rotating ? ROTATE_CURSOR : `${cursorFor(h, frame.rotation)}-resize`);
  return (
    <>
      {HANDLES.filter((h) =>
        object.content.type === "table"
          ? TABLE_HANDLES.includes(h)
          : growsWithText(object)
            ? GROW_HANDLES.includes(h)
            : visible.includes(h),
      ).filter((h) => !(overflow && h === "s") && (!only || h === only)).map((h) => (
        <g key={h}>
          <rect className="handle" {...handleRect(pts[h], scale, frame.rotation)} />
          <rect
            className="handle-hit"
            x={pts[h].x * scale - HANDLE_HIT_PX / 2}
            y={pts[h].y * scale - HANDLE_HIT_PX / 2}
            width={HANDLE_HIT_PX}
            height={HANDLE_HIT_PX}
            style={{ cursor: cursor(h) }}
            onPointerDown={(e) => onHandle(e, h)}
          />
        </g>
      ))}
    </>
  );
}

const ROTATE_CURSOR = `url("data:image/svg+xml,${encodeURIComponent(
  '<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 20 20"><g fill="none" stroke-linecap="round" stroke-linejoin="round"><path d="M15.5 10a5.5 5.5 0 1 1-1.6-3.9" stroke="#fff" stroke-width="4"/><path d="M15.5 10a5.5 5.5 0 1 1-1.6-3.9" stroke="#000" stroke-width="1.6"/><path d="M15.8 2.8v3.9h-3.9" stroke="#fff" stroke-width="4"/><path d="M15.8 2.8v3.9h-3.9" stroke="#000" stroke-width="1.6"/></g></svg>',
)}") 10 10, crosshair`;
const CURSORS = ["ns", "nesw", "ew", "nwse"];
const HANDLE_ANGLE: Record<Handle, number> = { n: 0, ne: 45, e: 90, se: 135, s: 180, sw: 225, w: 270, nw: 315 };
function cursorFor(h: Handle, rotation: number): string {
  const a = (((HANDLE_ANGLE[h] + rotation) % 180) + 180) % 180;
  return CURSORS[Math.round(a / 45) % 4];
}

/**
 * Уменьшение кегля автоподбором на момент входа в ввод — как его посчитало
 * ядро, чтобы текст в поле стоял там же, где нарисован. null — ещё считается.
 */
function useEntryFitScale(doc: DocId | null, object: SlideObject, editing: unknown): number | null {
  const text = editing ? objectText(object) : null;
  const shrink = text?.autofit === "shrinkText";
  // Новый вход в ввод — новый расчёт; на выходе забываем прежний.
  const session = editing && shrink ? object.id : null;
  const [fit, setFit] = useState<{ session: string; value: number } | null>(null);
  useEffect(() => {
    setFit(null);
    if (!session || !doc || !text) return;
    const f = object.frame;
    const w = f.width - text.insets.left - text.insets.right;
    const h = f.height - text.insets.top - text.insets.bottom;
    let alive = true;
    editorApi
      .textFitScale(doc, text, w, h)
      .catch(() => 1)
      .then((value) => alive && setFit({ session, value }));
    return () => {
      alive = false;
    };
    // Считаем один раз на вход в ввод: дальше поле живёт само.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [session]);
  if (!session) return 1;
  return fit?.session === session ? fit.value : null;
}

/**
 * Строки абзацев поля у ядра и шрифты текста — до показа поля: иначе текст на миг встал бы по
 * строкам браузера, а середина строки — по запасному шрифту (при наборе строка сдвинулась бы).
 * Ядро не ответило — поле всё равно показывается (строки дойдут позже, поле переразложится).
 */
function useEntryLineBoxes(object: SlideObject, editing: ReturnType<typeof useEditor.getState>["editing"], fit: number | null, theme: Theme | undefined): boolean {
  const text = !editing || !theme || fit === null ? null : editing.kind === "cell" && object.content.type === "table" ? (cellAtGrid(object.content, editing.row, editing.col)?.cell.text ?? null) : objectText(object);
  const session = text ? `${object.id}:${editing && "row" in editing ? `${editing.row}:${editing.col}` : ""}:${fit}` : null;
  const [ready, setReady] = useState<string | null>(null);
  useEffect(() => {
    if (!session || !text || !theme) return;
    let alive = true;
    const done = () => alive && setReady(session);
    Promise.all([loadLineBoxes(fieldLineQueries(text, theme, editing?.kind === "cell" ? 1 : (fit ?? 1))), loadTextDirections(textsWithoutDirection(text, theme)), loadFieldFonts(text, theme)]).then(done, done);
    return () => {
      alive = false;
    };
    // Один раз на вход в ввод: дальше поле живёт само.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [session]);
  return !session || ready === session;
}

/** Поле ввода поверх объекта; сам объект без текста рисует ядро нижним слоем холста. */
function EditingLayer({ object, scale, shown: layersShown }: { object: SlideObject; scale: number; shown: boolean }) {
  const { doc, presentation } = useDocument();
  const editing = useEditor((s) => s.editing);
  // Поле показывается один раз на вход в ввод. Пустая фигура получает текст с первой буквой — расчёты
  // начинаются заново, но поле уже стоит: не прячем его и не пересоздаём (иначе набранное выделилось бы снова).
  const fitNow = useEntryFitScale(doc, object, editing);
  const entryFit = useRef<number | null>(null);
  if (fitNow !== null && entryFit.current === null) entryFit.current = fitNow;
  const fit = entryFit.current ?? fitNow;
  const linesReady = useEntryLineBoxes(object, editing, fit, presentation?.theme);
  const shown = useRef(false);
  if (fit !== null && linesReady) shown.current = true;
  // Был ли блок пуст, когда правка началась: такой после выхода без текста остаётся, как у Keynote.
  const [startedEmpty] = useState(() => object.content.type === "text" && isEmptyText(object.content.text));
  if (!presentation || !editing || fit === null || !shown.current) return null;
  const theme = presentation.theme;

  if (editing.kind === "cell" && object.content.type === "table") {
    const t = object.content;
    const at = cellAtGrid(t, editing.row, editing.col);
    if (!at) return null;
    const cell = at.cell;
    const bg = fillColor(cell.fill);
    const background = bg === "transparent" ? fillColor(presentation.slides.find((s) => s.objects.includes(object))?.background ?? theme.background) : bg;
    if (editing.formula || cellPlainText(cell).startsWith("=")) {
      const slide = presentation.slides.find((sl) => findObject(sl.objects, object.id));
      return <FormulaEditor object={object} row={editing.row} col={editing.col} scale={scale} fresh={editing.formula} tables={slide ? namedSlideTables(slide.objects) : []} background={background} />;
    }
    const fr = object.frame;
    const mid = center(fr);
    return (
      <>
      <div className="cell-controls" style={{ transform: fr.rotation ? `rotate(${fr.rotation}deg)` : undefined, transformOrigin: `${mid.x * scale}px ${mid.y * scale}px` }}>
        <div className="cell-edit-frame" style={{ left: (fr.x + at.rect.x) * scale, top: (fr.y + at.rect.y) * scale, width: at.rect.width * scale, height: at.rect.height * scale }} />
      </div>
      <TextEditor
        frame={object.frame}
        inner={at.rect}
        header={editing.row < t.headerRows}
        content={cell.text}
        theme={theme}
        scale={scale}
        selectAll={false}
        background={background}
        onChange={(text, final) => void commitCellText(object.id, editing.row, editing.col, text, final)}
        onExit={() => cellEditingDone(object.id, editing.row, editing.col)}
        onTab={(back) => void nextCell(object.id, editing.row, editing.col, back)}
      />
      </>
    );
  }

  const existing = objectText(object);
  // Пустая фигура: ввод сразу стилем «Надпись», как у Keynote (у роли label цвет другой).
  const content = existing ?? emptyShapeText();
  const f = object.frame;
  return (
    <div className={layersShown ? "edit-field" : "edit-field edit-field--waiting"}>
      <TextEditor
        frame={f}
        content={content}
        theme={theme}
        scale={scale}
        fitScale={fit}
        bare={editing.kind === "text"}
        hideOverflow={object.content.type === "shape"}
        selectAll={editing.kind === "text" && editing.selectAll}
        at={editing.kind === "text" ? editing.at : undefined}
        typed={editing.kind === "text" ? editing.typed : undefined}
        onChange={(text, final) => void commitObjectText(object.id, text, final, startedEmpty)}
        // Как у Keynote (knQ31-textesc): Esc заканчивает правку и снимает выделение.
        onExit={(escape) => useEditor.setState(escape ? { editing: null, selectedObjects: [] } : { editing: null })}
      />
    </div>
  );
}

/** Неповёрнутый серый контур — рамкой HTML: браузер ставит её по точкам экрана, 1 pt выходит ровно двумя чёткими точками, как у Keynote. */
function StraightOutline({ frame, scale }: { frame: Frame; scale: number }) {
  return (
    <div
      className="stage__outline"
      style={{ left: frame.x * scale - 0.5, top: frame.y * scale - 0.5, width: frame.width * scale + 1, height: frame.height * scale + 1 }}
    />
  );
}

/** «Поместить начало в центр линейки» (замер k87): ярлычок перемещения считает от центра слайда, y — вниз. */
function tipOrigin(p: Point, slide: { width: number; height: number }): Point {
  if (!useAppSettings.getState().rulerOriginCentre) return p;
  return { x: p.x - slide.width / 2, y: p.y - slide.height / 2 };
}
