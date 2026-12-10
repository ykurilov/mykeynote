/** Ошибка команды ядра: так её сериализует `mk_core::CoreError`. */
export interface CoreErrorPayload {
  code: string;
  message: string;
}

export function errorMessage(e: unknown): string {
  if (e && typeof e === "object" && "message" in e) return String((e as CoreErrorPayload).message);
  return String(e);
}
