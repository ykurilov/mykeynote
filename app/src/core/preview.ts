// Окно документа внутри окна версий («Просмотреть все версии…»), как у Keynote:
// слева — нынешний документ, справа — версия, каждый целым окном редактора.
// Такое окно — встроенная страница (?view=preview): показывает документ и
// ничего не меняет — ни меню, ни окна, ни полноэкранный режим.
const params = typeof window === "undefined" ? new URLSearchParams() : new URLSearchParams(window.location.search);

export const isPreview = params.get("view") === "preview";

/** Связь с программой у встроенной страницы — через окно-хозяина: Tauri даёт её только главной странице окна. */
export function borrowTauriFromHost(): void {
  if (window.parent === window) return;
  const host = window.parent as unknown as Record<string, unknown>;
  const own = window as unknown as Record<string, unknown>;
  for (const key of ["__TAURI_INTERNALS__", "__TAURI_EVENT_PLUGIN_INTERNALS__", "__TAURI__"]) {
    if (!(key in own) && key in host) own[key] = host[key];
  }
}

/** Адрес встроенной страницы с документом `doc` (и выбранным слайдом). */
export function previewUrl(doc: string, slide?: string | null): string {
  const query = new URLSearchParams({ view: "preview", doc });
  if (slide) query.set("slide", slide);
  return `${window.location.pathname}?${query}`;
}
