// Инспектор справа: Формат (объект или слайд), Анимация, Документ.
// Вид — копия инспектора Keynote: шапка с синими «пилюлями» или серым
// заголовком, разделы с линиями, поля со стрелками, списки с синей кнопкой.
import { useEffect, useState } from "react";
import { useEditor } from "../editorState";
import { trackKeyboardFocus } from "../keyboardFocus";

import { AnimatePanel } from "./inspector/AnimatePanel";
import { ArrangeTab } from "./inspector/ArrangeTab";
import { CellRulesPanel, CellTab } from "./inspector/CellTab";
import { ChartDataWindow } from "./inspector/ChartDataWindow";
import { ChartTab } from "./inspector/ChartTab";
import { ChartAxesTab } from "./inspector/ChartAxesTab";
import { ChartRefLineTab } from "./inspector/ChartRefLineTab";
import { ChartSeriesTab } from "./inspector/ChartSeriesTab";
import { ChartSegmentsTab } from "./inspector/ChartSegmentsTab";
import { DocumentPanel } from "./inspector/DocumentPanel";
import { FunctionBrowser } from "./inspector/FunctionBrowser";
import { useFormulaInsert } from "../formulaInsert";
import { ImageAdjustWindow } from "./inspector/ImageAdjustWindow";
import { GalleryTab } from "./inspector/GalleryTab";
import { ImageTab } from "./inspector/ImageTab";
import { MediaTab } from "./inspector/MediaTab";
import { WebVideoTab } from "./inspector/WebVideoTab";
import { LiveVideoFooter, LiveVideoTab } from "./inspector/LiveVideoTab";
import "./web-video.css";
import { NotesPanel } from "./inspector/NotesPanel";
import { PenStylePanel } from "./inspector/PenStylePanel";
import { SlidePanel } from "./inspector/SlidePanel";
import { StyleTab } from "./inspector/StyleTab";
import { TableTab } from "./inspector/TableTab";
import { TextTab } from "./inspector/TextTab";
import { Body, Heading, Tabs, useSelection } from "./inspector/common";
import { LayoutPanel } from "./LayoutMode";
import { useDocument } from "../../core/store";
import { useNotesFocus } from "../notesView";
import { usePenMode } from "../penActions";
import { rememberFormatTab, shownFormatTab } from "../logic/inspectorTabs";
import { chartFormatTabs } from "../logic/chart";

export function Inspector() {
  const inspector = useEditor((s) => s.inspector);
  useEffect(() => trackKeyboardFocus(), []);
  if (!inspector) return null;
  return (
    <aside className="inspector" aria-label="Инспектор">
      {inspector === "format" ? <FormatPanel /> : null}
      {inspector === "animate" ? <AnimatePanel /> : null}
      {inspector === "document" ? <DocumentPanel /> : null}
    </aside>
  );
}

// ---------- Формат

type FormatTab = "gallery" | "style" | "image" | "movie" | "webVideo" | "liveVideo" | "audio" | "table" | "cell" | "chart" | "axes" | "series" | "segments" | "refLine" | "text" | "arrange";

function FormatPanel() {
  const { slide, objects } = useSelection();
  const layoutMode = useDocument((s) => s.layoutMode);
  const hasText = objects.some(
    (o) =>
      o.content.type === "text" ||
      o.content.type === "table" ||
      (o.content.type === "shape" && o.content.geometry.type !== "line"),
  );
  // «Изображение» / «Фильм» / «Аудио» — только когда выделены объекты этого вида, как в Keynote.
  const allImages = objects.length > 0 && objects.every((o) => o.content.type === "image");
  const allVideos = objects.length > 0 && objects.every((o) => o.content.type === "video");
  const allWebVideos = objects.length > 0 && objects.every((o) => o.content.type === "webVideo");
  const allLiveVideos = objects.length > 0 && objects.every((o) => o.content.type === "liveVideo");
  const allAudios = objects.length > 0 && objects.every((o) => o.content.type === "audio");
  // У галереи Keynote 14.5 только две вкладки: «Галерея» и «Расстановка».
  const allGalleries = objects.length > 0 && objects.every((o) => o.content.type === "gallery");
  // Как в Keynote: выбранная вкладка открывается у всех видов, где она есть, у остальных —
  // их прежняя, сначала первая; при вводе текста сама не переключается. Память в состоянии
  // редактора, а не панели: переживает «Анимацию» и «Документ».
  const chosenTabs = useEditor((s) => s.formatTabs) as FormatTab[];
  const insertedTextBox = useEditor((s) => s.insertedTextBox);
  // По выделению, а не по объектам: выделение приходит раньше, чем новый блок в документе.
  const selectedIds = useEditor((s) => s.selectedObjects);
  const insertedBoxSelected = insertedTextBox !== null && selectedIds.length === 1 && selectedIds[0] === insertedTextBox;
  useEffect(() => {
    if (insertedTextBox !== null && !insertedBoxSelected) useEditor.setState({ insertedTextBox: null });
  }, [insertedTextBox, insertedBoxSelected]);
  const cellRulesOpen = useEditor((s) => s.cellRulesOpen);
  const commentOpen = useEditor((s) => s.openComment !== null);
  const selectedRefLine = useEditor((s) => s.selectedReferenceLine);
  const [refLineTab, setRefLineTab] = useState<"chart" | "refLine">("refLine");
  useEffect(() => {
    if (selectedRefLine) setRefLineTab("refLine");
  }, [selectedRefLine?.object, selectedRefLine?.index]);
  const setTab = (t: FormatTab) => useEditor.setState((s) => ({ formatTabs: rememberFormatTab(s.formatTabs as FormatTab[], t), insertedTextBox: null }));
  // Пока правят заметки докладчика — их инспектор, как у Keynote.
  const notesEditing = useNotesFocus((s) => s.editing);
  const penActive = usePenMode((s) => s.mode !== null);
  // Правят формулу ячейки — обзор функций, как у Keynote.
  const formulaOpen = useFormulaInsert((s) => s.insert !== null);

  if (!slide)
    return (
      <>
        <Heading>Слайд</Heading>
        <Body>
          <p className="insp-empty">Нет слайда</p>
        </Body>
      </>
    );
  if (formulaOpen) return <FunctionBrowser />;
  if (notesEditing) return <NotesPanel />;
  if (penActive) return <PenStylePanel objects={objects} />;
  // Как у Keynote: пока открыт стикер комментария, форматировать нечего — панель пустая.
  if (commentOpen)
    return (
      <div className="insp-nothing">
        <svg className="insp-nothing__icon" width="58" height="58" viewBox="0 0 58 58" aria-hidden>
          {/* Кисть, как у Keynote (рисунок свой): ручка наискосок, обойма и пучок щетины. */}
          <g fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinejoin="round" strokeLinecap="round">
            <path d="M49 6.5c2.2 1.7 2.6 3.6 1 5.6L36.5 27.2l-5.9-5.4L45 7.4c1.2-1.3 2.6-1.6 4-.9z" />
            <path d="M30.6 21.8l5.9 5.4-3.2 3.3-5.9-5.4z" />
            <path d="M27.4 25.1l5.9 5.4c-.9 4.6-3.3 7.4-6.6 8.7L10 47.5c-1.2.6-2.4-.5-1.8-1.7l7.9-16.4c1.5-3.3 4.9-5.1 11.3-4.3z" />
            <path d="M15.5 39.5l5.6-5.4M20 43.4l4.6-4.4" />
          </g>
        </svg>
        <p className="insp-nothing__title">Ничего не выбрано.</p>
        <p>Выберите объект или текст, который нужно отформатировать.</p>
      </div>
    );
  if (!objects.length) return layoutMode ? <LayoutPanel /> : <SlidePanel />;
  // Одна таблица — как в Keynote: «Таблица», «Ячейка», «Текст», «Расстановка».
  const table = objects.length === 1 && objects[0].content.type === "table" ? objects[0] : null;
  // Одна диаграмма — как у Keynote: «Диаграмма», «Оси», «Серии», «Расстановка»; у круговой — «Сегменты».
  // При выделении базовой линии на диаграмме Keynote 14.5 переключает вкладки на «Диаграмма» и «Базовая линия».
  const chart = objects.length === 1 && objects[0].content.type === "chart" ? objects[0] : null;
  const chartRefLines = chart && chart.content.type === "chart" ? (chart.content.axes?.value.referenceLines ?? []) : [];
  const activeRefIndex =
    chart && selectedRefLine && selectedRefLine.object === chart.id && selectedRefLine.index >= 0 && selectedRefLine.index < chartRefLines.length
      ? selectedRefLine.index
      : null;
  const tabs = (
    chart && chart.content.type === "chart"
      ? activeRefIndex !== null
        ? ([
            ["chart", "Диаграмма"],
            ["refLine", "Базовая линия"],
          ] as const)
        : chartFormatTabs(chart.content.kind)
      : table
      ? ([
          ["table", "Таблица"],
          ["cell", "Ячейка"],
          ["text", "Текст"],
          ["arrange", "Расстановка"],
        ] as const)
      : allGalleries
      ? ([
          ["gallery", "Галерея"],
          ["arrange", "Расстановка"],
        ] as const)
      : allAudios
      ? ([
          ["audio", "Аудио"],
          ["arrange", "Расстановка"],
        ] as const)
      : allVideos
      ? ([
          ["style", "Стиль"],
          ["movie", "Фильм"],
          ["arrange", "Расстановка"],
        ] as const)
      : allWebVideos
      ? ([
          ["webVideo", "Видео из интернета"],
          ["arrange", "Расстановка"],
        ] as const)
      : allLiveVideos
      ? ([
          ["style", "Стиль"],
          ["liveVideo", "Видеотрансляция"],
          ["arrange", "Расстановка"],
        ] as const)
      : ([
          ["style", "Стиль"],
          ["image", "Изображение"],
          ["text", "Текст"],
          ["arrange", "Расстановка"],
        ] as const)
  ).filter(([t]) => (t !== "text" || hasText) && (t !== "image" || allImages));
  // Как у Keynote: «Формат › Выделение по условию…» занимает весь инспектор, без вкладок.
  if (table && cellRulesOpen)
    return (
      <>
        <Heading>Выделение по условию</Heading>
        <Body>
          <CellRulesPanel object={table} />
        </Body>
      </>
    );
  const shownTab: FormatTab =
    activeRefIndex !== null
      ? refLineTab
      : shownFormatTab(chosenTabs, tabs.map(([t]) => t), { insertedTextBox: insertedBoxSelected });
  const onSelectTab = (t: FormatTab) => {
    if (activeRefIndex !== null) setRefLineTab(t as "chart" | "refLine");
    else setTab(t);
  };
  return (
    <>
      {table || chart || allLiveVideos ? (
        // У таблицы, диаграммы и видеотрансляции вкладки делят свободное место поровну, как у Keynote (см. table-cell.css).
        <div className="insp-tabs--table">
          <Tabs tabs={tabs} value={shownTab} onChange={onSelectTab} fit />
        </div>
      ) : (
        <Tabs tabs={tabs} value={shownTab} onChange={onSelectTab} fit={allImages} />
      )}
      <Body footer={shownTab === "liveVideo" ? <LiveVideoFooter /> : undefined}>
        {shownTab === "gallery" ? <GalleryTab objects={objects} /> : null}
        {shownTab === "style" ? <StyleTab objects={objects} /> : null}
        {shownTab === "image" ? <ImageTab objects={objects} /> : null}
        {shownTab === "movie" ? <MediaTab objects={objects} kind="video" /> : null}
        {shownTab === "webVideo" ? <WebVideoTab objects={objects} /> : null}
        {shownTab === "liveVideo" ? <LiveVideoTab objects={objects} /> : null}
        {shownTab === "audio" ? <MediaTab objects={objects} kind="audio" /> : null}
        {shownTab === "table" && table ? <TableTab object={table} /> : null}
        {shownTab === "cell" && table ? <CellTab object={table} /> : null}
        {shownTab === "chart" && chart ? <ChartTab object={chart} /> : null}
        {shownTab === "axes" && chart ? <ChartAxesTab object={chart} /> : null}
        {shownTab === "series" && chart ? <ChartSeriesTab object={chart} /> : null}
        {shownTab === "segments" && chart ? <ChartSegmentsTab object={chart} /> : null}
        {shownTab === "refLine" && chart && activeRefIndex !== null ? <ChartRefLineTab object={chart} index={activeRefIndex} /> : null}
        {shownTab === "text" ? <TextTab objects={objects} /> : null}
        {shownTab === "arrange" ? <ArrangeTab objects={objects} /> : null}
      </Body>
      <ImageAdjustWindow />
      <ChartDataWindow />
    </>
  );
}
