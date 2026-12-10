// Документ для окон показа: презентация из ядра, расписания и SVG слайдов.
// Следит за правками документа во время показа (от редактора или агента).
import { core } from "../core/api";
import { onWorkspaceEvent } from "../core/events";
import type { DocId, Presentation, SlideId } from "../core/types";
import { makeDeck, type ShowDeck } from "./navigation";

export class DeckSource {
  presentation: Presentation | null = null;
  deck: ShowDeck = makeDeck([]);
  private svgs = new Map<SlideId, Promise<string>>();
  private version = 0;
  private listeners = new Set<() => void>();

  constructor(
    readonly doc: DocId,
    private readonly role: string,
    /** Слайды без своего фона: окно съёмки фильма с прозрачным фоном. */
    private readonly transparentBackground = false,
  ) {}

  async load(): Promise<void> {
    const presentation = await core.presentation(this.doc);
    this.presentation = presentation;
    this.deck = makeDeck(presentation.slides, presentation.show);
  }

  /** Подписаться на правки документа. Возвращает отписку. */
  async watch(): Promise<() => void> {
    return onWorkspaceEvent((e) => {
      if (e.type !== "documentChanged" || e.doc !== this.doc) return;
      const change = e.change;
      if (!change || change.documentChanged) this.svgs.clear();
      else for (const id of [...change.changedSlides, ...change.removedSlides]) this.svgs.delete(id);
      this.version++;
      void this.load().then(() => this.listeners.forEach((l) => l()));
    });
  }

  onChange(listener: () => void): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  get slideSize() {
    return this.presentation?.slideSize ?? { width: 1920, height: 1080 };
  }

  /** SVG слайда (кэш). Префикс id уникален для окна, слайда и версии. */
  svg(index: number): Promise<string> {
    const slide = this.deck.slides[index];
    return slide ? this.svgOf(slide.id) : Promise.resolve("");
  }

  /** SVG слайда по id (кэш): номер слайда сдвигается от правок, id — нет. */
  svgOf(id: SlideId): Promise<string> {
    let p = this.svgs.get(id);
    if (!p) {
      const made = core.renderSlideSvg(this.doc, id, `${this.role}${this.version}-${id}-`, undefined, false, undefined, this.transparentBackground);
      made.catch(() => this.svgs.delete(id));
      this.svgs.set(id, made);
      p = made;
    }
    return p;
  }

  /** Заранее подготовить соседние слайды, чтобы переход не ждал ядро. */
  prefetch(index: number): void {
    for (const i of [index + 1, index + 2, index - 1]) if (i >= 0 && i < this.deck.slides.length) void this.svg(i).catch(() => {});
  }
}
