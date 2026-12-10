// Окно «Предупреждения» после экспорта в PowerPoint — как у Keynote: отдельная панель
// «Предупреждения — <имя документа>», жирная строка сверху на сером и белый список ниже.
import { createElement, useState, type PointerEvent as ReactPointerEvent } from "react";
import { createRoot } from "react-dom/client";
import { create } from "zustand";

import "./exportWarnings.css";

export type ExportWarningsCopy = { lead?: string; sub?: string };

const DEFAULT_LEAD = "Эта презентация может выглядеть в PowerPoint иначе.";
const DEFAULT_SUB = "Вот список изменений, произошедших при экспорте в PowerPoint.";

const useExportWarnings = create<{ shown: { name: string; warnings: string[]; copy?: ExportWarningsCopy } | null }>(() => ({ shown: null }));

let mounted = false;

/** Показать предупреждения экспорта; как у Keynote, окно появляется и без них — со строкой «нет предупреждений». */
export function showExportWarnings(name: string, warnings: string[], copy?: ExportWarningsCopy): void {
  if (!mounted) {
    mounted = true;
    const host = document.createElement("div");
    document.body.appendChild(host);
    createRoot(host).render(createElement(ExportWarningsWindow));
  }
  useExportWarnings.setState({ shown: { name, warnings, copy } });
}

/** Пункты окна, как у Keynote: одно сообщение — один пункт, слайды с ним — серой строкой под ним. */
export function groupWarnings(lines: string[]): { message: string; slides: number[] }[] {
  const out: { message: string; slides: number[] }[] = [];
  for (const line of lines) {
    const m = /^Слайд (\d+): (.*)$/s.exec(line);
    const message = m ? m[2] : line;
    let item = out.find((g) => g.message === message);
    if (!item) out.push((item = { message, slides: [] }));
    if (m && !item.slides.includes(+m[1])) item.slides.push(+m[1]);
  }
  return out;
}

export function closeExportWarnings(): void {
  useExportWarnings.setState({ shown: null });
}

function ExportWarningsWindow() {
  const shown = useExportWarnings((s) => s.shown);
  const [at, setAt] = useState(() => ({ x: Math.max(20, (window.innerWidth - 584) / 2), y: Math.max(40, window.innerHeight / 2 - 150) }));
  if (!shown) return null;

  const drag = (e: ReactPointerEvent<HTMLDivElement>) => {
    if ((e.target as HTMLElement).closest("button")) return;
    const start = { x: e.clientX - at.x, y: e.clientY - at.y };
    const move = (m: PointerEvent) => setAt({ x: m.clientX - start.x, y: Math.max(0, m.clientY - start.y) });
    const stop = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", stop);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", stop);
  };

  return (
    <div className="export-warnings" role="dialog" aria-label="Предупреждения" style={{ left: at.x, top: at.y }}>
      <div className="export-warnings__head" onPointerDown={drag}>
        <span className="export-warnings__lights">
          <button className="export-warnings__light export-warnings__light--close" aria-label="Закрыть" onClick={closeExportWarnings} />
          <span className="export-warnings__light" aria-hidden />
          <span className="export-warnings__light" aria-hidden />
        </span>
        <span className="export-warnings__title">Предупреждения — {shown.name}</span>
      </div>
      {shown.warnings.length ? (
        <div className="export-warnings__band">
          <p className="export-warnings__lead">{shown.copy?.lead ?? DEFAULT_LEAD}</p>
          <p className="export-warnings__sub">{shown.copy?.sub ?? DEFAULT_SUB}</p>
        </div>
      ) : (
        <div className="export-warnings__band export-warnings__band--single">
          <p className="export-warnings__lead">Для этой презентации нет предупреждений.</p>
        </div>
      )}
      <ul className="export-warnings__list">
        {groupWarnings(shown.warnings).map((g) => (
          <li key={g.message}>
            <div className="export-warnings__what">{g.message}</div>
            {g.slides.length > 0 && <div className="export-warnings__where">Слайд(ы): {g.slides.join(", ")}</div>}
          </li>
        ))}
      </ul>
    </div>
  );
}
