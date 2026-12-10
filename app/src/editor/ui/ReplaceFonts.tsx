// Окно «Заменить шрифты…»: каждое начертание документа и чем его заменить.
// Все замены уходят в ядро одной командой — один шаг отмены. Esc закрывает.
import { useEffect, useState, useSyncExternalStore } from "react";
import { createPortal } from "react-dom";
import { core } from "../../core/api";
import { useDocument } from "../../core/store";
import { execute } from "../actions";
import { useEditor } from "../editorState";
import { faceLabel } from "../logic/faceNames";
import { type FontRow, faceName, nearestFace, replacements } from "../logic/replaceFonts";
import { useFontFaces } from "./inspector/text/useFontFaces";

let opened = false;
const listeners = new Set<() => void>();
const setOpened = (v: boolean) => {
  opened = v;
  listeners.forEach((f) => f());
};
const subscribe = (f: () => void) => {
  listeners.add(f);
  return () => void listeners.delete(f);
};

/** Открыть окно «Заменить шрифты…». */
export function askReplaceFonts() {
  setOpened(true);
}

export function ReplaceFontsHost() {
  const open = useSyncExternalStore(subscribe, () => opened);
  return open ? createPortal(<ReplaceFonts onClose={() => setOpened(false)} />, document.body) : null;
}

function ReplaceFonts({ onClose }: { onClose: () => void }) {
  const doc = useDocument((s) => s.doc);
  const [rows, setRows] = useState<FontRow[] | null>(null);
  useEffect(() => {
    if (!doc) return;
    let alive = true;
    void core
      .usedFonts(doc)
      .then((used) => alive && setRows(used.map((from) => ({ from, to: from }))))
      .catch(() => alive && setRows([]));
    return () => {
      alive = false;
    };
  }, [doc]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);
  const changes = rows ? replacements(rows) : [];
  const replace = () => {
    if (!changes.length) return;
    onClose();
    void execute({ type: "replaceFonts", replacements: changes });
  };
  const setRow = (i: number, row: FontRow) => setRows((all) => all && all.map((r, k) => (k === i ? row : r)));
  return (
    <div className="layout-dialog__backdrop" onPointerDown={(e) => e.target === e.currentTarget && onClose()}>
      <form className="layout-dialog replace-fonts" role="dialog" aria-modal="true" aria-label="Заменить шрифты" onSubmit={(e) => (e.preventDefault(), replace())}>
        <h2 className="layout-dialog__title">Заменить шрифты</h2>
        <div className="replace-fonts__table" role="table">
          <div className="replace-fonts__head" role="row">
            <span role="columnheader">Шрифт</span>
            <span role="columnheader">Заменить на</span>
          </div>
          {rows?.map((row, i) => (
            <FontRowView key={`${row.from.family}-${row.from.weight}-${row.from.italic}`} row={row} onChange={(r) => setRow(i, r)} />
          ))}
          {rows && !rows.length && <p className="replace-fonts__empty">В презентации нет текста.</p>}
        </div>
        <div className="layout-dialog__buttons">
          <button type="button" onClick={onClose}>
            Отменить
          </button>
          <button type="submit" className="layout-dialog__primary" disabled={!changes.length}>
            Заменить шрифты
          </button>
        </div>
      </form>
    </div>
  );
}

function FontRowView({ row, onChange }: { row: FontRow; onChange: (r: FontRow) => void }) {
  const fonts = useEditor((s) => s.fonts);
  const fromFaces = useFontFaces(row.from.family);
  const toFaces = useFontFaces(row.to.family);
  const missing = fonts.length > 0 && !fonts.includes(row.from.family);
  const families = fonts.includes(row.to.family) ? fonts : [row.to.family, ...fonts];
  const toFace = toFaces.find((f) => f.weight === row.to.weight && f.italic === row.to.italic);
  const label = `${row.from.family} ${faceLabel(faceName(row.from, fromFaces))}`;
  return (
    <div className="replace-fonts__row" role="row">
      <span role="cell" className="replace-fonts__from" title={missing ? "Шрифта нет на этом Mac" : undefined}>
        {missing && <span className="replace-fonts__missing">⚠︎ </span>}
        {label}
      </span>
      <span role="cell" className="replace-fonts__to">
        <select
          aria-label={`Заменить ${label}: шрифт`}
          value={row.to.family}
          onChange={async (e) => {
            const family = e.target.value;
            const faces = await core.fontFaces(family).catch(() => []);
            const face = nearestFace(faces, row.to.weight, row.to.italic);
            onChange({ ...row, to: { family, weight: face?.weight ?? row.to.weight, italic: face?.italic ?? row.to.italic } });
          }}
        >
          {families.map((f) => (
            <option key={f} value={f}>
              {f}
            </option>
          ))}
        </select>
        <select
          aria-label={`Заменить ${label}: начертание`}
          value={toFace ? `${toFace.weight}-${toFace.italic}` : ""}
          onChange={(e) => {
            const [weight, italic] = e.target.value.split("-");
            onChange({ ...row, to: { ...row.to, weight: Number(weight), italic: italic === "true" } });
          }}
        >
          {!toFace && <option value="">{faceLabel(faceName(row.to, toFaces))}</option>}
          {toFaces.map((f) => (
            <option key={`${f.weight}-${f.italic}`} value={`${f.weight}-${f.italic}`}>
              {faceLabel(f.name)}
            </option>
          ))}
        </select>
      </span>
    </div>
  );
}
