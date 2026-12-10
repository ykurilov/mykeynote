// Колода показа, пока документ правят во время эфира. Показ держится за слайд, а не за номер:
// текущий слайд заморожен таким, каким был при входе на него, а удалённый текущий
// остаётся на прежнем месте, пока с него не ушли. Чистая логика, без DOM.
import type { SlideId } from "../core/types";
import type { ShowDeck } from "./navigation";
import { buildSchedule } from "./schedule";

export class FrozenDeck {
  /** Колода, по которой идёт показ: живая, где текущий слайд — замороженный. */
  deck: ShowDeck;
  private live: ShowDeck;
  private frozen: { slide: ShowDeck["slides"][number]; schedule: ShowDeck["schedules"][number] } | null = null;
  /** Id слайдов, что шли перед замороженным в окне показа: по ним встаёт копия, которой нет в документе. */
  private before: SlideId[] = [];

  constructor(live: ShowDeck) {
    this.live = live;
    this.deck = live;
  }

  /** Id замороженного слайда. */
  get current(): SlideId | null {
    return this.frozen?.slide.id ?? null;
  }

  /** Документ изменился: текущий слайд остаётся прежним и там же среди соседей. */
  update(live: ShowDeck): void {
    this.live = live;
    this.deck = this.compose(this.deck);
  }

  /**
   * Встать на слайд `index` колоды `deck`. Другой слайд — прежний отпускается
   * (с его правками и без удалённого), новый замораживается. Возвращает его номер в новой колоде.
   */
  enter(index: number): number {
    const id = this.deck.slides[index]?.id;
    if (id === undefined) return index;
    if (id === this.current) return index;
    return this.enterId(id) ?? index;
  }

  /** Встать на слайд по id; `null` — такого слайда в показе нет. */
  enterId(id: SlideId): number | null {
    if (id === this.current) return this.indexOf(id);
    const i = this.live.slides.findIndex((s) => s.id === id);
    if (i < 0) return null;
    this.frozen = { slide: this.live.slides[i], schedule: this.live.schedules[i] };
    this.before = [];
    this.deck = this.live;
    return i;
  }

  /** Стоять на слайде в той версии, что заморозило окно показа (докладчик открыли посреди показа). */
  freeze(slide: ShowDeck["slides"][number], before: SlideId[] = []): void {
    const was = this.deck.slides.findIndex((s) => s.id === slide.id);
    this.before = was >= 0 ? this.deck.slides.slice(0, was).map((s) => s.id) : before;
    this.frozen = { slide, schedule: buildSchedule(slide) };
    this.deck = this.compose(this.deck);
  }

  indexOf(id: SlideId): number | null {
    const i = this.deck.slides.findIndex((s) => s.id === id);
    return i < 0 ? null : i;
  }

  private compose(before: ShowDeck): ShowDeck {
    const live = this.live;
    const frozen = this.frozen;
    if (!frozen) return live;
    const slides = [...live.slides];
    const schedules = [...live.schedules];
    const at = slides.findIndex((s) => s.id === frozen.slide.id);
    if (at >= 0) {
      slides[at] = frozen.slide;
      schedules[at] = frozen.schedule;
    } else {
      // Удалён: встаёт за ближайшим уцелевшим из тех, что шли перед ним.
      const was = before.slides.findIndex((s) => s.id === frozen.slide.id);
      const preceding = was >= 0 ? before.slides.slice(0, was).map((s) => s.id) : this.before;
      let insert = 0;
      for (let k = preceding.length - 1; k >= 0; k--) {
        const j = slides.findIndex((s) => s.id === preceding[k]);
        if (j >= 0) {
          insert = j + 1;
          break;
        }
      }
      slides.splice(insert, 0, frozen.slide);
      schedules.splice(insert, 0, frozen.schedule);
    }
    return { ...live, slides, schedules };
  }
}
