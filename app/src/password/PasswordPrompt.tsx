// Окно «Ввод пароля» при открытии защищённого файла (как в Keynote).
// Неверный пароль — системное предупреждение из приложения; здесь поле
// выделяется для новой попытки.
import { useRef, useState } from "react";

import { passwordApi } from "./api";
import { LockIcon } from "./LockIcon";

import "./password.css";

export function PasswordPrompt({ path, name }: { path: string; name: string }) {
  const [password, setPassword] = useState("");
  const [remember, setRemember] = useState(false);
  const [busy, setBusy] = useState(false);
  const attempts = useRef(0);
  const field = useRef<HTMLInputElement>(null);

  const submit = async () => {
    if (busy) return;
    setBusy(true);
    attempts.current += 1;
    try {
      await passwordApi.submit(path, password, remember, attempts.current);
    } catch {
      setBusy(false);
      requestAnimationFrame(() => field.current?.select());
    }
  };

  return (
    <div className="pw-prompt-window">
      <div className="pw-prompt__titlebar" data-tauri-drag-region>
        Ввод пароля
      </div>
      <form
        className="pw-prompt"
        onSubmit={(e) => {
          e.preventDefault();
          void submit();
        }}
        onKeyDown={(e) => e.key === "Escape" && void passwordApi.cancel()}
      >
        <LockIcon />
        <div className="pw-prompt__main">
          <p className="pw-prompt__title">
            Введите пароль для презентации «{name}»
          </p>
          <label className="pw-prompt__row">
            <span>Пароль:</span>
            <input
              ref={field}
              className="pw-field"
              type="password"
              autoFocus
              value={password}
              onChange={(e) => setPassword(e.target.value)}
            />
          </label>
          <label className="pw-check pw-prompt__check">
            <input
              type="checkbox"
              checked={remember}
              onChange={(e) => setRemember(e.target.checked)}
            />
            Запомнить этот пароль в связке ключей
          </label>
          <div className="pw-prompt__buttons">
            <button
              type="button"
              className="pw-btn"
              onClick={() => void passwordApi.cancel()}
            >
              Отменить
            </button>
            <button
              type="submit"
              className="pw-btn pw-btn--default"
              disabled={busy}
            >
              OK
            </button>
          </div>
        </div>
      </form>
    </div>
  );
}
