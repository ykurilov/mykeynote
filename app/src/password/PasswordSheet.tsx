// Листы пароля в окне презентации, как в Keynote: задать, сменить или удалить.
// Пароль начинает действовать со следующего сохранения.
import { useRef, useState, type ReactNode } from "react";

import { errorMessage } from "../core/errors";
import type { DocId } from "../core/types";
import { passwordApi } from "./api";
import { WRONG_OLD, canSubmit, confirmError, emptyForm, isWrongPassword, request, type PasswordForm, type SheetMode } from "./logic";

type Field = keyof Pick<PasswordForm, "old" | "password">;

export function PasswordSheet({ mode, doc, onClose }: { mode: SheetMode; doc: DocId; onClose: () => void }) {
  const [form, setForm] = useState(emptyForm);
  const [error, setError] = useState<{ field: Field; text: string } | null>(null);
  const refs = { old: useRef<HTMLInputElement>(null), password: useRef<HTMLInputElement>(null) };
  const change = (patch: Partial<PasswordForm>) => setForm((f) => ({ ...f, ...patch }));

  const fail = (field: Field, text: string) => {
    setError({ field, text });
    requestAnimationFrame(() => refs[field].current?.select());
  };

  const submit = async (removing = false) => {
    if (!removing && mode !== "remove") {
      const mismatch = confirmError(form);
      if (mismatch) return fail("password", mismatch);
    }
    try {
      await passwordApi.set(doc, request(mode, form, removing));
      onClose();
    } catch (e) {
      if (isWrongPassword(e)) fail("old", WRONG_OLD);
      else fail(mode === "set" ? "password" : "old", errorMessage(e));
    }
  };

  const errorFor = (field: Field) => (error?.field === field ? <p className="pw-error">{error.text}</p> : null);
  const input = (field: keyof PasswordForm & string, opts: { autoFocus?: boolean } = {}) => (
    <input
      ref={field === "old" || field === "password" ? refs[field] : undefined}
      className="pw-field"
      type="password"
      autoFocus={opts.autoFocus}
      value={form[field] as string}
      onChange={(e) => {
        setError(null);
        change({ [field]: e.target.value });
      }}
    />
  );
  const hint = (
    <Row label={mode === "change" ? <>Подсказка:<br />(Рекомендовано)</> : <>Подсказка:<br />(рекомендуется)</>} tall>
      <textarea className="pw-field pw-field--hint" autoCapitalize="off" autoCorrect="off" spellCheck={false} value={form.hint} onChange={(e) => change({ hint: e.target.value })} />
    </Row>
  );
  const remember = (
    <label className="pw-check pw-sheet__remember">
      <input type="checkbox" checked={form.remember} onChange={(e) => change({ remember: e.target.checked })} />
      Запомнить этот пароль в связке ключей
    </label>
  );

  return (
    <div className="pw-overlay" onKeyDown={(e) => e.stopPropagation()} onKeyUp={(e) => e.stopPropagation()}>
      <form
        className={`pw-sheet pw-sheet--${mode}`}
        role="dialog"
        aria-modal
        onSubmit={(e) => {
          e.preventDefault();
          if (canSubmit(mode, form)) void submit();
        }}
        onKeyDown={(e) => e.key === "Escape" && onClose()}
      >
        {mode === "set" && (
          <>
            <p className="pw-sheet__title">Запрашивать пароль для открытия этой презентации:</p>
            <Row label="Пароль:">
              {input("password", { autoFocus: true })}
              {errorFor("password")}
            </Row>
            <Row label="Подтверждение:">{input("confirm")}</Row>
            {hint}
            {remember}
            <Footer>
              <button type="button" className="pw-btn" onClick={onClose}>Отменить</button>
              <button type="submit" className="pw-btn pw-btn--default" disabled={!canSubmit(mode, form)}>Задать пароль</button>
            </Footer>
          </>
        )}
        {mode === "change" && (
          <>
            <p className="pw-sheet__title">Изменить или удалить пароль для этой презентации:</p>
            <Row label="Старый пароль:">
              {input("old", { autoFocus: true })}
              {errorFor("old")}
            </Row>
            <Row label="Новый пароль:">
              {input("password")}
              {errorFor("password")}
            </Row>
            <Row label="Подтверждение:">{input("confirm")}</Row>
            {hint}
            {remember}
            <Footer>
              <button type="button" className="pw-btn pw-sheet__cancel-left" onClick={onClose}>Отменить</button>
              <button type="button" className="pw-btn" onClick={() => void submit(true)}>Удалить пароль</button>
              <button type="submit" className="pw-btn pw-btn--default" disabled={!canSubmit(mode, form)}>Сменить пароль</button>
            </Footer>
          </>
        )}
        {mode === "remove" && (
          <>
            <p className="pw-sheet__title">Введите пароль, чтобы снять защиту с этого документа.</p>
            <label className="pw-sheet__inline">
              <span>Пароль:</span>
              {input("old", { autoFocus: true })}
            </label>
            {errorFor("old")}
            <div className="pw-sheet__buttons pw-sheet__buttons--plain">
              <button type="button" className="pw-btn" onClick={onClose}>Отменить</button>
              <button type="submit" className="pw-btn pw-btn--default" disabled={!canSubmit(mode, form)}>Удалить пароль</button>
            </div>
          </>
        )}
      </form>
    </div>
  );
}

function Row({ label, tall, children }: { label: ReactNode; tall?: boolean; children: ReactNode }) {
  return (
    <div className={`pw-sheet__row${tall ? " pw-sheet__row--tall" : ""}`}>
      <span className="pw-sheet__label">{label}</span>
      <div className="pw-sheet__control">{children}</div>
    </div>
  );
}

function Footer({ children }: { children: ReactNode }) {
  return <div className="pw-sheet__buttons">{children}</div>;
}
