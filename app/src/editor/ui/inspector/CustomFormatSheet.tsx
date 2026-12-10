// Окно «Пользовательский формат» поверх презентации, как лист Keynote: имя, тип, поле
// с плашками и образцом, плашки под полем (щелчок или перетаскивание добавляет), свой
// текст вписывается в поле. Щелчок по плашке в поле открывает её настройки.
import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

import type { CustomKind } from "../../../bindings/CustomKind";
import type { CustomToken } from "../../../bindings/CustomToken";
import type { ScaleUnit } from "../../../bindings/ScaleUnit";
import { useDocument } from "../../../core/store";
import { editorApi } from "../../editorApi";
import {
  CUSTOM_KINDS,
  type CustomFormat,
  SCALE_UNITS,
  addToken,
  appendLiteral,
  marksOf,
  type NumberMarks,
  RUSSIAN_MARKS,
  newCustomFormat,
  removeToken,
  tokenLabel,
  tokenPalette,
  updateToken,
} from "../../logic/customFormat";
import "../../../password/password.css";
import "./custom-format.css";

/** Образец в заголовке поля: число — 1234, текст — слово. */
const SAMPLE: Record<CustomKind, string> = { number: "1234", text: "Текст" };

export function CustomFormatSheet({ initial, currency, onOk, onClose }: { initial: CustomFormat; currency: string; onOk: (f: CustomFormat) => void; onClose: () => void }) {
  const [format, setFormat] = useState(initial);
  const [picked, setPicked] = useState<number | null>(null);
  const [typed, setTyped] = useState("");
  const [preview, setPreview] = useState("");
  const doc = useDocument((s) => s.doc);
  const name = useRef<HTMLInputElement>(null);
  useEffect(() => name.current?.select(), []);
  const tokens = appendLiteral(format.tokens, typed);
  const [marks, setMarks] = useState<NumberMarks>(RUSSIAN_MARKS);
  useEffect(() => {
    void editorApi
      .formatPreview({ type: "number", decimals: 1, thousands: true }, "1234", doc ?? undefined)
      .then((s) => setMarks(marksOf(s)))
      .catch(() => {});
  }, [doc]);
  useEffect(() => {
    let live = true;
    void editorApi
      .formatPreview({ ...format, tokens }, SAMPLE[format.kind], doc ?? undefined)
      .then((s) => live && setPreview(s))
      .catch(() => live && setPreview(""));
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [JSON.stringify(tokens), format.kind, doc]);

  const setTokens = (next: CustomToken[]) => {
    setFormat({ ...format, tokens: next });
    setTyped("");
  };
  const add = (t: CustomToken) => setTokens(addToken(tokens, t));
  const token = picked !== null ? tokens[picked] : undefined;
  const change = (t: CustomToken) => picked !== null && setTokens(updateToken(tokens, picked, t));

  return createPortal(
    <div className="pw-overlay" onKeyDown={(e) => e.stopPropagation()} onKeyUp={(e) => e.stopPropagation()}>
      <form
        className="pw-sheet custom-format"
        role="dialog"
        aria-modal
        aria-label="Пользовательский формат"
        onSubmit={(e) => {
          e.preventDefault();
          onOk({ ...format, name: format.name.trim() || initial.name, tokens });
        }}
        onKeyDown={(e) => e.key === "Escape" && onClose()}
      >
        <div className="custom-format__head">
          <label className="custom-format__label">
            <span>Имя:</span>
            <input ref={name} spellCheck={false} className="custom-format__name" value={format.name} onChange={(e) => setFormat({ ...format, name: e.target.value })} />
          </label>
          <label className="custom-format__label">
            <span>Тип:</span>
            <select
              aria-label="Тип"
              className="custom-format__kind"
              value={format.kind}
              onChange={(e) => {
                setPicked(null);
                setTyped("");
                setFormat({ ...newCustomFormat(e.target.value as CustomKind), name: format.name });
              }}
            >
              {CUSTOM_KINDS.map((k) => (
                <option key={k.value} value={k.value}>
                  {k.label}
                </option>
              ))}
            </select>
          </label>
        </div>
        <div className="custom-format__body">
          <div className="custom-format__caption">
            <span>Пользовательский формат:</span>
            <span className="custom-format__preview" aria-label="Образец">
              {preview}
            </span>
          </div>
          <div
            className="custom-format__field"
            aria-label="Плашки формата"
            onDragOver={(e) => e.preventDefault()}
            onDrop={(e) => {
              e.preventDefault();
              const i = Number(e.dataTransfer.getData("text/x-custom-token"));
              const p = tokenPalette(format.kind, currency)[i];
              if (p) add(p.token);
            }}
          >
            {format.tokens.map((t, i) => (
                <button
                  type="button"
                  key={i}
                  className={`custom-format__chip ${t.type === "literal" ? "custom-format__chip--text" : ""} ${picked === i ? "custom-format__chip--on" : ""}`}
                  aria-pressed={picked === i}
                  onClick={() => setPicked(picked === i ? null : i)}
                  onKeyDown={(e) => {
                    if (e.key === "Backspace" || e.key === "Delete") {
                      e.preventDefault();
                      setPicked(null);
                      setTokens(removeToken(tokens, i));
                    }
                  }}
                >
                  {tokenLabel(t, marks)}
                  {t.type === "literal" ? null : <span className="custom-format__chip-arrow" aria-hidden />}
                </button>
            ))}
            <input
              className="custom-format__typed"
              aria-label="Свой текст"
              value={typed}
              onChange={(e) => setTyped(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Backspace" && !typed && format.tokens.length) {
                  e.preventDefault();
                  setPicked(null);
                  setTokens(removeToken(tokens, tokens.length - 1));
                }
              }}
            />
          </div>
          {token ? <TokenOptions token={token} onChange={change} onRemove={() => (setPicked(null), setTokens(removeToken(tokens, picked!)))} /> : null}
        </div>
        <p className="custom-format__hint">Перетяните токены или введите текст в поле, расположенное выше.</p>
        <div className="custom-format__palette">
          {tokenPalette(format.kind, currency).map((p, i) => (
            <div key={p.label} className={`custom-format__pal-row ${i >= 3 ? "custom-format__pal-row--right" : ""}`}>
              <span>{p.label}:</span>
              <button
                type="button"
                className="custom-format__chip"
                draggable
                onDragStart={(e) => e.dataTransfer.setData("text/x-custom-token", String(i))}
                onClick={() => add(p.token)}
                aria-label={`Добавить: ${p.label}`}
              >
                {tokenLabel(p.token, marks)}
              </button>
            </div>
          ))}
        </div>
        <div className="pw-sheet__buttons pw-sheet__buttons--plain">
          <button type="button" className="pw-btn" onClick={onClose}>
            Отменить
          </button>
          <button type="submit" className="pw-btn pw-btn--default" disabled={!tokens.length}>
            OK
          </button>
        </div>
      </form>
    </div>,
    document.body,
  );
}

/** Настройки плашки, выбранной в поле. */
function TokenOptions({ token, onChange, onRemove }: { token: CustomToken; onChange: (t: CustomToken) => void; onRemove: () => void }) {
  const num = (v: string, min: number, max: number) => Math.min(max, Math.max(min, Math.round(Number(v) || 0)));
  return (
    <div className="custom-format__options">
      {token.type === "integer" ? (
        <>
          <label>
            <input type="checkbox" checked={token.thousands} onChange={(e) => onChange({ ...token, thousands: e.target.checked })} /> Разделитель тысяч
          </label>
          <label>
            Цифр не меньше <input type="number" min={1} max={9} value={token.digits} onChange={(e) => onChange({ ...token, digits: num(e.target.value, 1, 9) })} />
          </label>
        </>
      ) : null}
      {token.type === "decimals" ? (
        <>
          <label>
            Знаков <input type="number" min={1} max={10} value={token.places} onChange={(e) => onChange({ ...token, places: num(e.target.value, 1, 10) })} />
          </label>
          <label>
            <input type="checkbox" checked={token.zeros} onChange={(e) => onChange({ ...token, zeros: e.target.checked })} /> Нули на конце
          </label>
        </>
      ) : null}
      {token.type === "scale" ? (
        <select aria-label="Разряд" value={token.unit} onChange={(e) => onChange({ ...token, unit: e.target.value as ScaleUnit })}>
          {SCALE_UNITS.map((u) => (
            <option key={u.value} value={u.value}>
              {u.label}
            </option>
          ))}
        </select>
      ) : null}
      {token.type === "currency" ? (
        <label>
          Знак <input className="custom-format__short" value={token.symbol} onChange={(e) => onChange({ ...token, symbol: e.target.value })} />
        </label>
      ) : null}
      {token.type === "literal" ? (
        <label>
          Текст <input value={token.text} onChange={(e) => onChange({ ...token, text: e.target.value })} />
        </label>
      ) : null}
      <button type="button" className="pw-btn custom-format__remove" onClick={onRemove}>
        Убрать
      </button>
    </div>
  );
}
