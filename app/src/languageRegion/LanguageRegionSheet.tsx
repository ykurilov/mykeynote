// Лист «Язык и регион презентации», как у Keynote («Файл › Дополнения › Язык и регион…»):
// язык (первым — «Система — <язык компьютера>»), регион (при «Системе» недоступен и показывает
// регион компьютера; список регионов — системное меню с подменю частей света), образец даты, времени, числа и суммы, пояснение, «Отменить» и «OK».
import { useEffect, useState } from "react";

import type { DocumentLocale } from "../bindings/DocumentLocale";
import type { LocaleSheetInfo } from "../bindings/LocaleSheetInfo";
import { popupMenu } from "../editor/ui/Popover";
import { SYSTEM, choiceOf, localeOf, regionMenu } from "./logic";

export type LanguageRegionActions = {
  info(locale: DocumentLocale): Promise<LocaleSheetInfo>;
  apply(locale: DocumentLocale): void;
};

export function LanguageRegionSheet({ initial, actions, onClose }: { initial: DocumentLocale; actions: LanguageRegionActions; onClose: () => void }) {
  const [choice, setChoice] = useState(() => choiceOf(initial));
  const [info, setInfo] = useState<LocaleSheetInfo | null>(null);
  useEffect(() => {
    let alive = true;
    void actions.info(localeOf(choice)).then((i) => {
      if (!alive) return;
      setInfo(i);
      // Язык, выбранный вместо «Системы», получает регион компьютера, как у Keynote.
      const region = i.region;
      if (choice.language !== SYSTEM && !choice.region && region) setChoice((c) => ({ ...c, region }));
    });
    return () => {
      alive = false;
    };
  }, [actions, choice]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.preventDefault();
      e.stopPropagation();
      onClose();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [onClose]);
  const system = choice.language === SYSTEM;
  return (
    <div className="pw-overlay" onKeyDown={(e) => e.stopPropagation()} onKeyUp={(e) => e.stopPropagation()}>
      <form
        className="lr-sheet"
        role="dialog"
        aria-modal
        aria-label="Язык и регион презентации"
        onSubmit={(e) => {
          e.preventDefault();
          onClose();
          actions.apply(localeOf(choice));
        }}
      >
        <p className="lr-sheet__title">Язык и регион презентации</p>
        <div className="lr-sheet__fields">
          <label className="lr-sheet__label" htmlFor="lr-language">
            Язык:
          </label>
          <span className="ex-popup lr-sheet__popup">
            <select id="lr-language" value={choice.language} onChange={(e) => setChoice((c) => ({ language: e.target.value, region: e.target.value === SYSTEM ? "" : c.region }))}>
              <option value={SYSTEM}>Система — {info?.systemLanguage ?? ""}</option>
              <option disabled>──────────</option>
              {(info?.languages ?? []).map((l) => (
                <option key={l.code} value={l.code}>
                  {l.name}
                </option>
              ))}
            </select>
            <Arrows />
          </span>
          <label className="lr-sheet__label" htmlFor="lr-region">
            Регион:
          </label>
          <span className={`ex-popup lr-sheet__popup${system ? " lr-sheet__popup--off" : ""}`}>
            <button
              type="button"
              id="lr-region"
              className="lr-sheet__region"
              disabled={system}
              onClick={(e) => {
                if (!info) return;
                const r = e.currentTarget.getBoundingClientRect();
                void popupMenu(regionMenu(info, choice.region, (region) => setChoice((c) => ({ ...c, region }))), r.left, r.top);
              }}
            >
              {system ? (info?.systemRegion ?? "") : regionName(info, choice.region)}
            </button>
            <Arrows />
          </span>
        </div>
        <p className="lr-sheet__sample" aria-label="Образец">
          {info?.sample[0]}
          <br />
          {info?.sample[1]}
        </p>
        <p className="lr-sheet__note">Эти настройки влияют на эту презентацию. Сменить язык приложения можно в Системных настройках.</p>
        <div className="lr-sheet__buttons">
          <button type="button" className="pw-btn" onClick={onClose}>
            Отменить
          </button>
          <button type="submit" className="pw-btn pw-btn--default" autoFocus>
            OK
          </button>
        </div>
      </form>
    </div>
  );
}

function regionName(info: LocaleSheetInfo | null, region: string): string {
  return info?.world.flatMap((g) => g.regions).find((r) => r.code === region)?.name ?? region;
}

function Arrows() {
  return (
    <span className="ex-popup__arrows" aria-hidden>
      <svg width="9" height="12" viewBox="0 0 9 12">
        <path d="M1.5 4.5 4.5 1.5 7.5 4.5M1.5 7.5 4.5 10.5 7.5 7.5" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
      </svg>
    </span>
  );
}
