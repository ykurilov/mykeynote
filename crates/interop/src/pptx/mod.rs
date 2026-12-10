//! PowerPoint (.pptx): экспорт и импорт.
mod chart;
mod chart_axes;
mod chart_workbook;
mod comments;
mod common;
mod elbow;
mod export;
mod file_colors;
mod import;
mod package;
mod transition_order;
mod units;
mod xml;

use mk_model::Document;

use crate::{ExportReport, ImportReport, InteropError};

/// Документ → байты .pptx.
/// Выгрузка идёт под языком и регионом документа: «Валюта» диаграмм — знак и число знаков его региона.
pub fn export_pptx(doc: &Document) -> Result<Vec<u8>, InteropError> {
    doc.presentation.locale.run(|| export::export(doc))
}

/// Документ → байты .pptx и отчёт: что PowerPoint покажет упрощённо.
/// Одинарная строка («Не менее») — по общей библиотеке шрифтов; приложение и агент зовут
/// [`export_pptx_with_fonts`] со шрифтами, которыми документ свёрстан на экране.
pub fn export_pptx_with_report(doc: &Document) -> Result<(Vec<u8>, ExportReport), InteropError> {
    doc.presentation.locale.run(|| export::export_with_report(doc))
}

/// То же, что [`export_pptx_with_report`], но одинарная строка — по шрифтам `fonts`.
pub fn export_pptx_with_fonts(doc: &Document, fonts: &mk_render::FontLibrary) -> Result<(Vec<u8>, ExportReport), InteropError> {
    export::with_fonts(fonts, || export_pptx_with_report(doc))
}
/// Байты .pptx → новый документ и отчёт о том, что не перенеслось.
pub fn import_pptx(bytes: &[u8]) -> Result<(Document, ImportReport), InteropError> {
    // Новый документ — с языком «Система»: знак валюты этого региона в формате меток — «Валюта».
    mk_model::DocumentLocale::default().run(|| import::import(bytes))
}
