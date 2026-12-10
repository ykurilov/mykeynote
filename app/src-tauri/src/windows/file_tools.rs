//! «Файл › Уменьшить размер файла…» и «Файл › Сохранить тему…», как у Keynote.
//! Работа с картинками и файлами — не на главной нити.
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager, Runtime, WebviewWindow};

use mk_core::{CoreError, DocId, FileSizeEstimate, Origin, ReduceFileSizeCounts, ReduceFileSizeOptions, UserTheme};

use mk_model::SlideId;
use mk_render::BuildStage;

use super::{native_alert, print};
use crate::state::AppState;

async fn off_main<T: Send + 'static>(job: impl FnOnce() -> Result<T, CoreError> + Send + 'static) -> Result<T, CoreError> {
    tauri::async_runtime::spawn_blocking(job).await.map_err(|e| CoreError::Io(e.to_string()))?
}

/// Нынешний и прогнозируемый размер файла для листа «Уменьшение размера файла».
#[tauri::command]
pub async fn window_file_size_estimate<R: Runtime>(
    app: AppHandle<R>,
    doc: DocId,
    options: Option<ReduceFileSizeOptions>,
) -> Result<FileSizeEstimate, CoreError> {
    let ws = app.state::<AppState>().workspace.clone();
    let opts = options.unwrap_or_default();
    off_main(move || ws.file_size_estimate_with(&doc, opts)).await
}

/// «Уменьшить этот файл»: крупные картинки, фильмы и аудио уменьшены, один шаг отмены.
#[tauri::command]
pub async fn window_reduce_file_size<R: Runtime>(
    app: AppHandle<R>,
    doc: DocId,
    options: Option<ReduceFileSizeOptions>,
) -> Result<ReduceFileSizeCounts, CoreError> {
    let ws = app.state::<AppState>().workspace.clone();
    let opts = options.unwrap_or_default();
    off_main(move || ws.reduce_file_size_with(&doc, opts, Origin::User)).await
}

/// «Уменьшить копию…»: уменьшенная копия по пути и открыта в своём окне; документ не тронут.
#[tauri::command]
pub async fn window_write_reduced_copy<R: Runtime>(
    app: AppHandle<R>,
    doc: DocId,
    path: String,
    options: Option<ReduceFileSizeOptions>,
) -> Result<ReduceFileSizeCounts, CoreError> {
    let ws = app.state::<AppState>().workspace.clone();
    let opts = options.unwrap_or_default();
    off_main(move || {
        let counts = ws.write_reduced_copy_with(&doc, Path::new(&path), opts)?;
        crate::password::open_file(&app, Path::new(&path))?;
        Ok(counts)
    })
    .await
}

const ADD_TO_CHOOSER: &str = "Добавить в окно выбора темы";
const SAVE_FILE: &str = "Сохранить…";
const CANCEL: &str = "Отменить";

/// Вопрос «Сохранить тему…»: `"add"`, `"save"` или `None` — «Отменить».
#[tauri::command]
pub async fn window_save_theme_ask<R: Runtime>(app: AppHandle<R>, window: WebviewWindow<R>) -> Result<Option<String>, CoreError> {
    off_main(move || {
        let pressed = native_alert::ask(
            &app,
            Some(&window),
            native_alert::Alert {
                title: "Создать пользовательскую тему MyKeynote?",
                message: "Можно добавить эту презентацию в окно выбора тем или сохранить ее на компьютере.",
                buttons: &[ADD_TO_CHOOSER, SAVE_FILE, CANCEL],
                cancel: Some(2),
                style: native_alert::AlertStyle::Warning,
            },
        );
        Ok(match pressed.as_deref() {
            Some(ADD_TO_CHOOSER) => Some("add".to_string()),
            Some(SAVE_FILE) => Some("save".to_string()),
            _ => None,
        })
    })
    .await
}

/// «Добавить в окно выбора тем»: тема появляется в разделе «Мои темы».
#[tauri::command]
pub async fn window_add_user_theme<R: Runtime>(app: AppHandle<R>, doc: DocId) -> Result<UserTheme, CoreError> {
    let ws = app.state::<AppState>().workspace.clone();
    off_main(move || ws.add_user_theme(&doc, None)).await
}

/// «Сохранить…»: файл темы `.mykeytheme` по выбранному пути. Возвращает путь файла.
#[tauri::command]
pub async fn window_write_theme_file<R: Runtime>(app: AppHandle<R>, doc: DocId, path: String) -> Result<String, CoreError> {
    let ws = app.state::<AppState>().workspace.clone();
    off_main(move || ws.write_theme_file(&doc, &PathBuf::from(path)).map(|p| p.to_string_lossy().into_owned())).await
}

/// Свои темы для окон выбора темы.
#[tauri::command]
pub fn window_user_themes<R: Runtime>(app: AppHandle<R>) -> Vec<UserTheme> {
    app.state::<AppState>().workspace.user_themes()
}

/// Открыли файл `.mykeytheme`: тема ставится в «Мои темы», как у Keynote.
pub fn install_theme_file<R: Runtime>(app: &AppHandle<R>, path: &Path) -> Result<UserTheme, CoreError> {
    app.state::<AppState>().workspace.install_theme_file(path)
}

/// Бумага печати в пунктах (A4, если настроек нет): NSPrintInfo читается на главной нити.
async fn paper_size<R: Runtime>(app: &AppHandle<R>) -> (f64, f64) {
    const A4: (f64, f64) = (595.0, 842.0);
    #[cfg(target_os = "macos")]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        let asked = app.run_on_main_thread(crate::appkit_guard::guarded("печать: бумага", move || {
            // SAFETY: главный поток.
            let _ = tx.send(unsafe { print::panel::paper_size() });
        }));
        if asked.is_err() {
            return A4;
        }
        off_main(move || Ok(rx.recv_timeout(std::time::Duration::from_secs(5)).ok().flatten()))
            .await
            .ok()
            .flatten()
            .unwrap_or(A4)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        A4
    }
}

/// Имя окна без «.mykey» в любом регистре: macOS показывает расширение как у файла.
fn strip_mykey(title: &str) -> &str {
    let cut = title.len().saturating_sub(".mykey".len());
    match title.get(cut..) {
        Some(tail) if tail.eq_ignore_ascii_case(".mykey") => &title[..cut],
        _ => title,
    }
}

/// «Напечатать…» (⌘P), как у Keynote: системное окно печати листом на окне документа,
/// по странице на слайд, с разделом «MyKeynote» (windows/print.rs). Страницы — тот же
/// PDF, что «Экспортировать в › PDF…», по галочкам раздела.
#[tauri::command]
pub async fn window_print<R: Runtime>(app: AppHandle<R>, window: WebviewWindow<R>, doc: DocId, build_stages: Option<HashMap<SlideId, Vec<BuildStage>>>, selected: Option<Vec<SlideId>>) -> Result<(), CoreError> {
    let state = app.state::<AppState>();
    // Слайды, выбранные в навигаторе: «Выбранное в приложении «MyKeynote»» в «Страницах».
    let selected: std::collections::HashSet<SlideId> = selected.unwrap_or_default().into_iter().collect();
    let selectable = !selected.is_empty();
    let (ws, fonts) = (state.workspace.clone(), state.fonts.clone());
    let stages = build_stages.unwrap_or_default();
    // Бумага из настроек печати — до первой сборки: поля, номера и подпись верстаются на ней.
    let paper = paper_size(&app).await;
    let choices = print::last_choices();
    // Подпись «Имя и дата», как у Keynote: имя из заголовка окна (имя файла или «Без названия N»).
    // Расширение «.mykey», которое macOS показывает в заголовке, в подпись не идёт.
    let window_name = window.title().ok().map(|t| strip_mykey(&t).to_string()).filter(|t| !t.trim().is_empty());
    let (bytes, title, landscape, render) = off_main(move || {
        let title = ws.summary(&doc)?.title;
        let (size, locale) = ws.read(&doc, |s| (s.document().presentation.slide_size, s.document().presentation.locale.clone()))?;
        let landscape = size.width >= size.height;
        let (long, short) = (paper.0.max(paper.1), paper.0.min(paper.1));
        let sheet = print::Paper {
            size: if landscape { mk_model::Size::new(long, short) } else { mk_model::Size::new(short, long) },
            name_date: mk_model::print_name_date(window_name.as_deref().unwrap_or(&title), &locale),
        };
        let render: std::sync::Arc<dyn Fn(print::PrintChoices) -> Result<Vec<u8>, String> + Send + Sync> = {
            let (ws, doc) = (ws.clone(), doc.clone());
            std::sync::Arc::new(move |choices: print::PrintChoices| -> Result<Vec<u8>, String> {
                let document = ws.read(&doc, |s| s.document().clone()).map_err(|e| e.to_string())?;
                mk_interop::export_pdf(&document, &fonts, &choices.pdf_options(&stages, &sheet, &selected)).map_err(|e| e.to_string())
            })
        };
        let pdf = render(choices).map_err(CoreError::Invalid)?;
        Ok((pdf, title, landscape, render))
    })
    .await?;
    #[cfg(target_os = "macos")]
    {
        let w = window.clone();
        window
            .run_on_main_thread(crate::appkit_guard::guarded_or_tell(&app.clone(), "напечатать", move || {
                let Ok(ns_window) = w.ns_window() else { return };
                // SAFETY: главный поток, окно живо; операция печати держит себя до конца листа.
                // Исключение AppKit ловит guarded_or_tell: журнал и сообщение человеку.
                let hooks = print::panel::Hooks {
                    render,
                    to_main: {
                        let app = app.clone();
                        std::sync::Arc::new(move |task: Box<dyn FnOnce() + Send>| {
                            let _ = app.run_on_main_thread(crate::appkit_guard::guarded("печать: предпросмотр", task));
                        })
                    },
                    tell_failure: {
                        let app = app.clone();
                        std::sync::Arc::new(move || crate::windows::tell_failure(&app, "напечатать", ""))
                    },
                };
                if let Err(why) = unsafe { print::panel::present(ns_window.cast(), &bytes, &title, landscape, selectable, choices, hooks) } {
                    eprintln!("печать: {why}");
                    // Не `ask`: главный поток ждать ответа не может.
                    native_alert::tell(
                        &app,
                        Some(&w),
                        native_alert::Alert { title: "Не удалось напечатать", message: "Окно печати не открылось. Попробуйте ещё раз или экспортируйте презентацию в PDF.", buttons: &["OK"], cancel: None, style: native_alert::AlertStyle::Critical },
                    );
                }
            }))
            .map_err(|e| CoreError::Io(e.to_string()))?;
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (window, bytes, title, landscape, selectable, render);
        Err(CoreError::Invalid("печать есть только на macOS".into()))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn window_name_loses_mykey_in_any_case() {
        assert_eq!(super::strip_mykey("Доклад.mykey"), "Доклад");
        assert_eq!(super::strip_mykey("Доклад.MyKey"), "Доклад");
        assert_eq!(super::strip_mykey("Доклад"), "Доклад");
        assert_eq!(super::strip_mykey("ключ"), "ключ");
    }
}
