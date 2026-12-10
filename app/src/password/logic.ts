// Правила листов пароля, как в Keynote, — без интерфейса, чтобы проверять тестами.

export type SheetMode = "set" | "change" | "remove";

export interface PasswordForm {
  old: string;
  password: string;
  confirm: string;
  hint: string;
  remember: boolean;
}

export const emptyForm = (): PasswordForm => ({ old: "", password: "", confirm: "", hint: "", remember: false });

export const MISMATCH = "Пароли не совпадают.";
export const WRONG_OLD = "Неверный пароль";

/** Можно ли нажать главную кнопку листа. */
export function canSubmit(mode: SheetMode, f: PasswordForm): boolean {
  // В Keynote «Сменить» и «Удалить» доступны сразу: неверный старый пароль
  // показывается ошибкой под полем.
  if (mode !== "set") return true;
  return f.password.length > 0;
}

/** Ошибка до обращения к ядру: подтверждение не совпало. */
export function confirmError(f: PasswordForm): string | null {
  return f.password === f.confirm ? null : MISMATCH;
}

export interface SetPasswordArgs {
  current: string | null;
  password: string | null;
  hint: string | null;
  remember: boolean;
}

/** Что отправить ядру: `password: null` снимает пароль. */
export function request(mode: SheetMode, f: PasswordForm, removing = false): SetPasswordArgs {
  const hint = f.hint.trim() || null;
  if (mode === "remove" || removing) return { current: f.old, password: null, hint: null, remember: false };
  return { current: mode === "change" ? f.old : null, password: f.password, hint, remember: f.remember };
}

/** Ответ ядра «неверный пароль» (`CoreError` приходит как `{ code, message }`). */
export function isWrongPassword(e: unknown): boolean {
  return !!e && typeof e === "object" && (e as { code?: string }).code === "wrongPassword";
}
