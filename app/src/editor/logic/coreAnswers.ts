// Ответы ядра для поля ввода (строки абзацев, направление письма): своей копии расчёта у поля
// нет. Ответы запоминаются, новые вопросы уходят пачкой, по ответу поле раскладывается заново.
import { useSyncExternalStore } from "react";

/** Паузы перед повтором вопроса, когда ядро не ответило (мс). */
const RETRY_DELAYS = [100, 400, 1600];

export interface CoreAnswers<Q, A> {
  /** Ответ из памяти; нет — вопрос уходит ядру, по ответу подписчики раскладывают поле заново. */
  cached(q: Q): A | null;
  /** Получить ответы на все вопросы (вход в поле ждёт их, чтобы текст не прыгнул). */
  load(queries: Q[]): Promise<void>;
  /** Откуда брать ответы (тесты подставляют свой расчёт); память сбрасывается. */
  setSource(next: (queries: Q[]) => Promise<A[]>): void;
  /** Подписка на новые ответы; возвращает отписку. */
  subscribe(listener: () => void): () => void;
  /** Номер последнего ответа: компонент перерисовывается, когда ответ пришёл. */
  useVersion(): number;
}

/**
 * Как ответ хранится в памяти, когда он годится не только для своего вопроса: `rememberAs` — ключ
 * ответа, `lookupKeys` — ключи, под которыми может лежать ответ на вопрос (по умолчанию — свой).
 */
export interface AnswerKeys<Q, A> {
  rememberAs(q: Q, answer: A): string;
  lookupKeys(q: Q): string[];
}

/** Память ответов ядра: не больше `limit` разных вопросов, старые вытесняются первыми. */
export function coreAnswers<Q, A>(
  source: (queries: Q[]) => Promise<A[]>,
  limit: number,
  keyOf: (q: Q) => string = (q) => JSON.stringify(q),
  keys: AnswerKeys<Q, A> = { rememberAs: (q) => keyOf(q), lookupKeys: (q) => [keyOf(q)] },
): CoreAnswers<Q, A> {
  const cache = new Map<string, A>();
  const waiting = new Map<string, Q>();
  const listeners = new Set<() => void>();
  let version = 0;
  let scheduled = false;

  const remember = (key: string, answer: A) => {
    cache.delete(key);
    cache.set(key, answer);
    while (cache.size > limit) cache.delete(cache.keys().next().value!);
  };

  const find = (q: Q): A | undefined => {
    for (const key of keys.lookupKeys(q)) {
      const hit = cache.get(key);
      if (hit !== undefined) return hit;
    }
    return undefined;
  };

  async function load(queries: Q[]) {
    const missing = queries.filter((q) => find(q) === undefined);
    if (!missing.length) return;
    const answers = await source(missing);
    missing.forEach((q, i) => answers[i] !== undefined && answers[i] !== null && remember(keys.rememberAs(q, answers[i]), answers[i]));
  }

  async function flush(attempt = 0) {
    scheduled = false;
    const queries = [...waiting.values()];
    waiting.clear();
    if (!queries.length) return;
    try {
      await load(queries);
    } catch {
      // Ядро не ответило: повтор с паузой. После последней попытки вопросы забываются —
      // следующая раскладка поля спросит снова, а до тех пор поле стоит, как стояло.
      const delay = RETRY_DELAYS[attempt];
      if (delay === undefined) return;
      for (const q of queries) waiting.set(keyOf(q), q);
      scheduled = true;
      setTimeout(() => void flush(attempt + 1), delay);
      return;
    }
    version++;
    for (const l of listeners) l();
  }

  const subscribe = (listener: () => void) => {
    listeners.add(listener);
    return () => void listeners.delete(listener);
  };

  return {
    cached(q) {
      const hit = find(q);
      if (hit !== undefined) return hit;
      const key = keyOf(q);
      if (waiting.has(key)) return null;
      waiting.set(key, q);
      if (!scheduled) {
        scheduled = true;
        queueMicrotask(() => void flush());
      }
      return null;
    },
    load,
    setSource(next) {
      source = next;
      cache.clear();
      waiting.clear();
    },
    subscribe,
    useVersion: () => useSyncExternalStore(subscribe, () => version),
  };
}
