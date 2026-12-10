// Состояние окна: копия своего документа из ядра и готовые SVG слайдов.
// Каждая презентация — в своём окне (app/src-tauri/src/windows).
// Окно ничего не меняет само: шлёт команды ядру и обновляется по событиям.
import { create } from "zustand";

import { core } from "./api";
import { errorMessage } from "./errors";
import { keepCurrentSlide, pruneSvgs, slideAfterHistory, slidesToRender } from "./sync";
import type { ChangeSummary } from "../bindings/ChangeSummary";
import { layoutSurface, layoutView, toLayoutCommand } from "../editor/logic/layouts";
import { withTableShifts } from "../editor/logic/tableRefShifts";
import type { Command, CommandResult, DocId, DocumentSummary, Presentation, SlideId, WorkspaceEvent } from "./types";

export interface DocumentStore {
  doc: DocId | null;
  presentation: Presentation | null;
  summary: DocumentSummary | null;
  currentSlide: SlideId | null;
  /** SVG слайдов по id слайда (одна картинка и для ленты, и для центра). */
  svgs: Record<string, string>;
  error: string | null;
  /** Режим «Редактировать макеты слайдов»: в `presentation` вместо слайдов — макеты. */
  layoutMode: boolean;
  /** Документ как есть (в режиме макетов `presentation` — его вид с макетами). */
  documentPresentation: Presentation | null;
  /** Слайд, к которому вернуться после режима макетов. */
  slideBeforeLayouts: SlideId | null;
  /** Последняя вставка слайдов: пока окно на вставленных, отмена вернёт его к слайду, выделенному до вставки. */
  pasteReturn: { slides: SlideId[]; to: SlideId } | null;

  showDocument(doc: DocId): Promise<void>;
  selectSlide(slide: SlideId): void;
  /** Пришли данные из интернета для формул (котировки АКЦИЯ): перерисовать все слайды. */
  formulaDataArrived(): void;
  handleEvent(event: WorkspaceEvent): void;
  execute(command: Command, coalesceKey?: string): Promise<CommandResult | null>;
  /** Вставка из буфера: медиафайлы скопированного приходят в документ вместе с правкой. */
  executePaste(command: Command): Promise<CommandResult | null>;
  undo(): Promise<void>;
  redo(): Promise<void>;
  clearError(): void;
  /** Войти в правку макетов; на холсте — макет `layout` (или макет текущего слайда). */
  enterLayoutMode(layout?: string): Promise<void>;
  exitLayoutMode(): Promise<void>;
}

/** Префикс id внутри SVG слайда (см. `SvgOptions::id_prefix`). */
export const svgIdPrefix = (slide: SlideId) => `${slide}-`;

let refreshSeq = 0;
/** Номер последнего запроса картинки каждого слайда: принимаем только его ответ. */
let renderSeq = 0;
const latestRender = new Map<SlideId, number>();

export const useDocument = create<DocumentStore>((set, get) => {
  /** Отрисовать слайды; вернуть только картинки, свежее которых не запрашивали. */
  async function renderFresh(doc: DocId, ids: SlideId[]): Promise<Record<string, string>> {
    const requests = ids.map((id) => {
      const seq = ++renderSeq;
      latestRender.set(id, seq);
      return { id, seq };
    });
    const rendered = await Promise.all(ids.map((id) => core.renderSlideSvg(doc, id, svgIdPrefix(id), undefined, true)));
    if (get().doc !== doc) return {};
    return Object.fromEntries(requests.flatMap(({ id, seq }, i) => (latestRender.get(id) === seq ? [[id, rendered[i]]] : [])));
  }

  /** Подтянуть документ из ядра и перерисовать нужные слайды. */
  async function refresh(change: ChangeSummary | null) {
    const doc = get().doc;
    if (!doc) return;
    const seq = ++refreshSeq;
    try {
      const [documentPresentation, summary] = await Promise.all([core.presentation(doc), core.summary(doc)]);
      const layoutMode = get().layoutMode;
      const presentation = layoutMode ? layoutView(documentPresentation) : documentPresentation;
      // Макетов немного, а правка макета меняет и его слайды: в режиме макетов рисуем все.
      const fresh = await renderFresh(doc, layoutMode ? presentation.slides.map((s) => s.id) : slidesToRender(change, presentation));
      if (get().doc !== doc) return;
      if (seq !== refreshSeq || get().layoutMode !== layoutMode) {
        // Пока ждали, пришло более свежее изменение: документ возьмём из него,
        // а картинки, свежее которых не запрашивали, оставляем.
        set((s) => ({ svgs: { ...s.svgs, ...fresh } }));
        return;
      }
      const previousOrder = get().presentation?.slides.map((s) => s.id) ?? [];
      // Картинки слайдов храним и в режиме макетов: при выходе они на месте, пока перерисовываются.
      const svgs = pruneSvgs({ ...get().svgs, ...fresh }, { ...presentation, slides: [...presentation.slides, ...(layoutMode ? documentPresentation.slides : [])] });
      set({ presentation, documentPresentation, summary, svgs, currentSlide: keepCurrentSlide(get().currentSlide, previousOrder, presentation) });
      // Вставленные слайды исчезли — возвращать больше некуда.
      const pasted = get().pasteReturn;
      const present = new Set(documentPresentation.slides.map((s) => s.id));
      if (pasted && !pasted.slides.some((id) => present.has(id))) set({ pasteReturn: null });
    } catch (e) {
      set({ error: errorMessage(e) });
    }
  }

  function send(command: Command, run: (doc: DocId, sent: Command) => Promise<CommandResult>): Promise<CommandResult | null> {
    const doc = get().doc;
    if (!doc) return Promise.resolve(null);
    // В режиме макетов правки поверхности идут в макет; то, что к макету неприменимо, не шлём.
    // Вставка и удаление строк в таблице двигают ссылки на неё из других таблиц слайда.
    const shifted = withTableShifts(command);
    const sent = get().layoutMode ? toLayoutCommand(shifted.command) : shifted.command;
    if (!sent) return Promise.resolve(null);
    return guarded(async () => {
      const result = await run(doc, sent);
      shifted.sent();
      return result;
    });
  }

  /** Шаг отмены или повтора; выделение слайда ведём, как Keynote 14.5 (см. slideAfterHistory). */
  async function historyStep(kind: "undo" | "redo") {
    const doc = get().doc;
    if (!doc) return;
    const { currentSlide: from, pasteReturn, layoutMode } = get();
    const before = get().presentation?.slides.map((s) => s.id) ?? [];
    // Окно на вставленном слайде: если отмена уберёт его, вернуться к слайду до вставки, как в Keynote.
    const back = kind === "undo" && from && pasteReturn?.slides.includes(from) ? pasteReturn.to : null;
    await guarded(() => (kind === "undo" ? core.undo(doc) : core.redo(doc)));
    if (layoutMode) return;
    const after = (await guarded(() => core.presentation(doc)))?.slides.map((s) => s.id);
    if (!after || get().doc !== doc || get().layoutMode) return;
    if (back && from && !after.includes(from) && after.includes(back)) {
      set({ currentSlide: back, pasteReturn: null });
      return;
    }
    const target = slideAfterHistory(kind, from, before, after);
    if (target !== get().currentSlide) set({ currentSlide: target });
  }

  async function guarded<T>(action: () => Promise<T>): Promise<T | null> {
    try {
      return await action();
    } catch (e) {
      set({ error: errorMessage(e) });
      return null;
    }
  }

  return {
    doc: null,
    presentation: null,
    summary: null,
    currentSlide: null,
    svgs: {},
    pasteReturn: null,
    error: null,
    layoutMode: false,
    documentPresentation: null,
    slideBeforeLayouts: null,

    async showDocument(doc) {
      latestRender.clear();
      set({ doc, presentation: null, documentPresentation: null, summary: null, currentSlide: null, svgs: {}, pasteReturn: null, layoutMode: false, slideBeforeLayouts: null });
      await refresh(null);
    },

    selectSlide(slide) {
      // Ушли со вставленных слайдов — их отмена уже не уводит окно назад.
      set((s) => ({ currentSlide: slide, pasteReturn: s.pasteReturn?.slides.includes(slide) ? s.pasteReturn : null }));
    },

    formulaDataArrived() {
      void refresh(null);
    },

    handleEvent(event) {
      const doc = get().doc;
      switch (event.type) {
        case "documentChanged":
          if (event.doc === doc) void refresh(event.change);
          break;
        case "documentSaved":
        case "documentMoved":
          if (event.doc === doc) void core.summary(event.doc).then((summary) => set({ summary }));
          break;
        case "documentFileKindChanged":
        case "documentProtectionChanged":
          // Пароль или тип файла сменён: признак защиты, пакета и «Изменено».
          if (event.doc === doc) void core.summary(event.doc).then((summary) => set({ summary }));
          break;
        case "documentClosed":
          // Окно своего документа закроет приложение; здесь только сбросить показ.
          if (event.doc === doc) set({ doc: null, presentation: null, documentPresentation: null, summary: null, currentSlide: null, svgs: {}, layoutMode: false });
          break;
        default:
          break;
      }
    },

    execute(command, coalesceKey) {
      return send(command, (doc, sent) => core.execute(doc, sent, coalesceKey));
    },

    async executePaste(command) {
      const before = get().currentSlide;
      const result = await send(command, (doc, sent) => core.executePaste(doc, sent));
      if (result && before && result.createdSlides.length) set({ pasteReturn: { slides: result.createdSlides, to: before } });
      return result;
    },

    async undo() {
      await historyStep("undo");
    },

    async redo() {
      await historyStep("redo");
    },

    clearError() {
      set({ error: null });
    },

    async enterLayoutMode(layout) {
      const { documentPresentation: p, currentSlide, layoutMode } = get();
      if (!p || layoutMode) return;
      const target = layout ?? p.slides.find((s) => s.id === currentSlide)?.layout ?? p.theme.layouts[0]?.id;
      if (!target) return;
      set({ layoutMode: true, slideBeforeLayouts: currentSlide, presentation: layoutView(p), currentSlide: layoutSurface(target) });
      await refresh(null);
    },

    async exitLayoutMode() {
      const { documentPresentation: p, slideBeforeLayouts, layoutMode } = get();
      if (!p || !layoutMode) return;
      const back = p.slides.find((s) => s.id === slideBeforeLayouts)?.id ?? p.slides[0]?.id ?? null;
      set({ layoutMode: false, slideBeforeLayouts: null, presentation: p, currentSlide: back });
      await refresh(null);
    },
  };
});
