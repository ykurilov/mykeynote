// Валюта региона документа для формата «Валюта» в ячейках: знак и число знаков, как у Keynote.
// Берётся из ядра (`window_document_currency`) по языку и региону документа. Пока ответа нет,
// хук отдаёт null: формат «Валюта» создаётся через `documentCurrency` после ответа, не с «₽».
import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import type { Currency } from "../bindings/Currency";
import type { DocumentLocale } from "../bindings/DocumentLocale";
import { useDocument } from "../core/store";

export const RUBLE: Currency = { symbol: "₽", code: "RUB", digits: 2 };

const known = new Map<string, Currency>();
const asked = new Map<string, Promise<Currency>>();

function keyOf(locale: DocumentLocale | undefined): string {
  return `${locale?.language ?? ""}-${locale?.region ?? ""}`;
}

/** Валюта региона `locale`; один запрос к ядру на язык и регион. Ядро не ответило — рубль, как у ядра вне документа. */
export function documentCurrency(locale: DocumentLocale | undefined): Promise<Currency> {
  const key = keyOf(locale);
  const cached = known.get(key);
  if (cached) return Promise.resolve(cached);
  let pending = asked.get(key);
  if (!pending) {
    pending = invoke<Currency>("window_document_currency", { locale: locale ?? {} })
      .then((c) => {
        known.set(key, c);
        return c;
      })
      .catch(() => {
        asked.delete(key);
        return RUBLE;
      });
    asked.set(key, pending);
  }
  return pending;
}

/** Валюта текущего документа; null, пока ядро не ответило. */
export function useDocumentCurrency(): Currency | null {
  const locale = useDocument((s) => s.presentation?.locale);
  const key = keyOf(locale);
  const [answer, setAnswer] = useState<{ key: string; currency: Currency } | null>(() => {
    const cached = known.get(key);
    return cached ? { key, currency: cached } : null;
  });
  useEffect(() => {
    let alive = true;
    void documentCurrency(locale).then((currency) => {
      if (alive) setAnswer({ key, currency });
    });
    return () => {
      alive = false;
    };
  }, [key, locale]);
  return answer?.key === key ? answer.currency : (known.get(key) ?? null);
}
