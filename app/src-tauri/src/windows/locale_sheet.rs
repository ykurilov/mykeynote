//! «Файл › Дополнения › Язык и регион…»: данные листа — названия, регионы языка, образец.
//! Выбор лист записывает командой документа `setLocale` (с отменой).
use mk_model::{document_currency, locale_sheet_info, Currency, DocumentLocale, LocaleSheetInfo};

#[tauri::command]
pub fn window_locale_sheet(locale: DocumentLocale) -> LocaleSheetInfo {
    locale_sheet_info(&locale)
}

/// Валюта региона документа: формат «Валюта» в ячейках берёт её знак и число знаков.
#[tauri::command]
pub fn window_document_currency(locale: DocumentLocale) -> Currency {
    document_currency(&locale)
}
