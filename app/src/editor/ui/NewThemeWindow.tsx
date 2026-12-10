// Окно «Выбрать тему» на ⌘N и в меню Dock, как у Keynote 14.5: отдельное окно, не документ.
// Слева боковая панель: «Все темы», «Недавние», разделы тем в порядке Keynote (mk_themes::theme_catalog),
// всегда «Мои темы»; под ними — язык новой презентации. Справа крупный заголовок, выбор
// размера слайда и темы: во «Всех темах» каждый раздел — ряд с прокруткой вбок, в разделе — сетка.
// Подпись выбранной темы — синей плашкой.
// Презентация появляется только по «Создать» (или двойному щелчку); «Отменить», Esc и
// кнопка окна закрывают его без следа — ни черновика, ни строки в «Недавних».
// Команды и память окна (недавние темы, размер) — app/src-tauri/src/windows/new_theme.rs.
import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

import type { LocaleSheetInfo } from "../../bindings/LocaleSheetInfo";
import { useNavigatorMaterial } from "../navigatorMaterial";
import "../editor.css";
import { useEscapeKey } from "./Popover";
import { ThemeBrowser } from "./ThemeBrowser";

/** Язык компьютера: презентация без своего «Языка и региона». */
const SYSTEM_LANGUAGE = "system";

export function NewThemeWindow() {
  const [wide, setWide] = useState(true);
  const [locales, setLocales] = useState<{ value: string; label: string }[]>([]);
  const [language, setLanguage] = useState(SYSTEM_LANGUAGE);
  const cancel = () => void invoke("window_new_theme_cancel");
  const create = (theme: string) => theme && void invoke("window_new_theme_create", { theme, wide, language: language === SYSTEM_LANGUAGE ? null : language });
  useEscapeKey(cancel);
  // Ширина боковой панели, как в CSS (.new-theme__sidebar): под ней системный материал.
  useNavigatorMaterial(220);
  useEffect(() => {
    // Язык, как у Keynote: по умолчанию язык и регион компьютера, остальные — по алфавиту.
    void invoke<LocaleSheetInfo>("window_locale_sheet", { locale: {} })
      .then((info) => {
        if (!info) return;
        const items = [
          { value: SYSTEM_LANGUAGE, label: `${info.systemLanguage} (${info.systemRegion})` },
          ...info.languages.map((l) => ({ value: l.code, label: l.name })),
        ];
        setLocales(items.sort((a, b) => a.label.localeCompare(b.label, "ru")));
      })
      .catch(() => {});
  }, []);
  return (
    <ThemeBrowser
      variant="window"
      className="new-theme"
      wide={wide}
      onWide={setWide}
      onMemory={(m) => setWide(m.wide ?? true)}
      sidebarFooter={
        locales.length ? (
          // Видна подпись выбранного языка со значком вверх-вниз; сам список — прозрачный поверх неё.
          <span className="new-theme__language">
            {locales.find((l) => l.value === language)?.label}
            <select aria-label="Язык" value={language} onChange={(e) => setLanguage(e.target.value)}>
              {locales.map((l) => (
                <option key={l.value} value={l.value}>
                  {l.label}
                </option>
              ))}
            </select>
          </span>
        ) : null
      }
      submitLabel="Создать"
      onCancel={cancel}
      onChoose={create}
    />
  );
}
