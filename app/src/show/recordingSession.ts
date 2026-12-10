// Запись показа и её проигрывание в окне показа: связь логики записи
// (recording.ts) с ходом показа, голосом и часами.
import type { ShowRecording } from "../bindings/ShowRecording";
import type { RecordingEvent } from "../bindings/RecordingEvent";
import type { SlideId } from "../core/types";
import { eventAt, finishRecording, nextEventAfter, playbackMove, recordPosition, spliceRecording } from "./recording";
import type { ShowDeck, ShowPosition } from "./navigation";

export type RecordedVoice = { bytes: Uint8Array; mime: string };

/** Голос с микрофона: остановить и отдать записанное (`null` — не вышло). */
export interface VoiceRecorder {
  stop(): Promise<RecordedVoice | null>;
}

export interface ShowRecorderOptions {
  /** Начальный сдвиг записи в мс (при перезаписи с выбранного места). */
  offsetMs?: number;
  /** Прежняя запись, чьё начало до `offsetMs` сохраняется при перезаписи. */
  base?: ShowRecording | null;
}

/** «Записать слайд-шоу»: что было на экране и когда, плюс голос. */
export class ShowRecorder {
  private events: RecordingEvent[] = [];
  private readonly startedAt: number;
  private readonly offsetMs: number;
  private readonly base: ShowRecording | null;

  constructor(
    private readonly deck: () => ShowDeck,
    private readonly now: () => number,
    private readonly voice: VoiceRecorder | null,
    options: ShowRecorderOptions = {},
  ) {
    this.startedAt = now();
    this.offsetMs = Math.max(0, Math.round(options.offsetMs ?? 0));
    this.base = options.base ?? null;
  }

  /** Текущая позиция записи в мс (с учётом сдвига при перезаписи с места). */
  elapsedMs(): number {
    return this.offsetMs + Math.max(0, Math.round(this.now() - this.startedAt));
  }

  /** Показ сообщил своё состояние. `slideId` — слайд по окну показа: номера могли сдвинуться от правок. */
  observe(position: ShowPosition | null, ended: boolean, slideId?: SlideId | null): void {
    if (!position || ended) return;
    const id = slideId ?? this.deck().slides[position.slide]?.id;
    if (!id) return;
    this.events = recordPosition(this.events, this.elapsedMs(), id, position.step);
  }

  /** Конец записи: остановить голос и сохранить; пустая запись не сохраняется. */
  async finish(save: (recording: ShowRecording, voice: RecordedVoice | null) => Promise<void>): Promise<void> {
    const duration = this.offsetMs + Math.max(0, this.now() - this.startedAt);
    const voice = (await this.voice?.stop()) ?? null;
    if (this.events.length === 0 && (!this.base || this.offsetMs === 0)) return;
    const recording =
      this.base && this.offsetMs > 0
        ? spliceRecording(this.base, this.offsetMs, this.events, duration)
        : finishRecording(this.events, duration);
    if (recording.events.length === 0) return;
    await save(recording, voice);
  }
}

/** Чем проигрывание управляет показом. */
export interface ShowSteering {
  readonly position: ShowPosition | null;
  next(): void;
  jump(to: ShowPosition): void;
}

type Timers = { set(fn: () => void, ms: number): unknown; clear(id: unknown): void };
const realTimers: Timers = { set: (fn, ms) => setTimeout(fn, ms), clear: (id) => clearTimeout(id as ReturnType<typeof setTimeout>) };

/**
 * «Воспроизвести запись слайд-шоу»: смены по записанным моментам. Время
 * берётся из `elapsed` (голос идёт — по нему), поэтому показ не отстаёт от голоса.
 */
export class RecordingPlayer {
  private timer: unknown = null;
  private stopped = false;
  /** Запись доиграна: показ остаётся на последнем кадре, окно не закрывается — выход только явный. */
  finished = false;

  constructor(
    private readonly recording: ShowRecording,
    private readonly deck: () => ShowDeck,
    private readonly steer: ShowSteering,
    private readonly elapsed: () => number,
    private readonly timers: Timers = realTimers,
    private readonly onFinish?: () => void,
  ) {}

  start(): void {
    this.stopped = false;
    this.finished = false;
    this.tick();
  }

  stop(): void {
    this.stopped = true;
    if (this.timer !== null) this.timers.clear(this.timer);
    this.timer = null;
  }

  private tick(): void {
    if (this.stopped) return;
    const now = this.elapsed();
    const event = eventAt(this.recording, now);
    const from = this.steer.position;
    if (event && from) {
      const move = playbackMove(this.deck(), from, event);
      if (move.kind === "next") this.steer.next();
      else if (move.kind === "jump") this.steer.jump(move.to);
    }
    const next = nextEventAfter(this.recording, now) ?? this.recording.durationMs;
    if (next <= now) {
      this.stopped = true;
      this.finished = true;
      this.onFinish?.();
      return;
    }
    this.timer = this.timers.set(() => this.tick(), next - now);
  }
}
