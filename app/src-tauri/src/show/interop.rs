//! Экспорт PDF и PowerPoint, импорт PowerPoint. Тяжёлая работа идёт в
//! отдельном потоке, чтобы окно не подвисало.
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use mk_core::{DocId, Origin};
use mk_interop::{
    export_images_replacing, export_movie_with_show, resolve_movie_dimensions, slide_needs_show, export_pdf, export_pptx_with_fonts,
    import_keynote_path_with_password, import_pptx, protect_pdf, protect_pptx,
    validate_movie_options, validate_movie_output_path, ExportReport, FolderReplace, ImageQuality,
    ImagesOptions, ImportReport, InteropError, MovieExportStats, MovieOptions, PdfOptions,
};
use mk_model::SlideId;
use mk_render::BuildStage;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Runtime, State};

use crate::state::AppState;

type R<T> = Result<T, String>;

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> R<T> + Send + 'static) -> R<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

/// Параметры вкладки PDF листа «Экспорт презентации».
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PdfExportRequest {
    with_notes: bool,
    include_skipped: bool,
    quality: ImageQuality,
    /// «Требовать пароль для открытия».
    password: Option<String>,
    /// «Включать каждую стадию анимаций»: стадии слайдов, посчитанные расписанием показа.
    build_stages: HashMap<SlideId, Vec<BuildStage>>,
    /// «Универсальный доступ»: разметка для читалок экрана.
    tagged: bool,
}

#[tauri::command]
pub async fn show_export_pdf(state: State<'_, AppState>, doc: DocId, path: String, options: PdfExportRequest) -> R<()> {
    let (workspace, fonts) = (state.workspace.clone(), state.fonts.clone());
    blocking(move || {
        let document = workspace.read(&doc, |s| s.document().clone()).map_err(|e| e.to_string())?;
        let pdf = PdfOptions { with_notes: options.with_notes, include_skipped: options.include_skipped, quality: options.quality, build_stages: options.build_stages, tagged: options.tagged, without_background: false, comments: false, sheet: None, only_slides: None };
        let mut bytes = export_pdf(&document, &fonts, &pdf).map_err(|e| e.to_string())?;
        if let Some(password) = options.password.filter(|p| !p.is_empty()) {
            bytes = protect_pdf(&bytes, &password).map_err(|e| e.to_string())?;
        }
        std::fs::write(&path, bytes).map_err(|e| format!("Не удалось записать {path}: {e}"))
    })
    .await
}

/// Параметры вкладки PowerPoint листа «Экспорт презентации».
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PptxExportRequest {
    /// «Требовать пароль для открытия».
    password: Option<String>,
}

#[tauri::command]
pub async fn show_export_pptx(state: State<'_, AppState>, doc: DocId, path: String, options: Option<PptxExportRequest>) -> R<ExportReport> {
    let workspace = state.workspace.clone();
    let fonts = state.fonts.clone();
    blocking(move || {
        let document = workspace.read(&doc, |s| s.document().clone()).map_err(|e| e.to_string())?;
        let (mut bytes, report) = export_pptx_with_fonts(&document, &fonts).map_err(|e| e.to_string())?;
        if let Some(password) = options.and_then(|o| o.password).filter(|p| !p.is_empty()) {
            bytes = protect_pptx(&bytes, &password).map_err(|e| e.to_string())?;
        }
        std::fs::write(&path, bytes).map_err(|e| format!("Не удалось записать {path}: {e}"))?;
        Ok(report)
    })
    .await
}

/// «Экспортировать в › Изображения…»: `path` — папка, которую назвали в окне сохранения;
/// картинки в ней называются по её имени: «Имя.001.jpeg». Возвращает число картинок.
#[tauri::command]
pub async fn show_export_images(state: State<'_, AppState>, doc: DocId, path: String, options: ImagesOptions) -> R<usize> {
    let (workspace, fonts) = (state.workspace.clone(), state.fonts.clone());
    blocking(move || {
        let document = workspace.read(&doc, |s| s.document().clone()).map_err(|e| e.to_string())?;
        let folder = PathBuf::from(&path);
        // Окно сохранения уже спросило «Заменить?» — прежняя папка заменяется целиком, как у Keynote.
        let done = export_images_replacing(&document, &fonts, &options, &folder, FolderReplace::Always).map_err(|e| e.to_string())?;
        Ok(done.files.len())
    })
    .await
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct MovieExportProgressPayload {
    job_id: String,
    progress: f32,
}

/// Экспорт презентации в фильм (.m4v / .mov / .mp4) через системный AVFoundation
/// с проверкой расширения, отменой по `job_id` и событиями прогресса `movie-export-progress`.
#[tauri::command]
pub async fn show_export_movie<Rt: Runtime>(
    app: AppHandle<Rt>,
    state: State<'_, AppState>,
    doc: DocId,
    path: String,
    mut options: MovieOptions,
    job_id: Option<String>,
) -> R<MovieExportStats> {
    // Как у Keynote: фильм размыт по флажку «Применить к анимациям размывание движения» из настроек программы.
    options.motion_blur = crate::windows::slideshow_prefs::load(&app).motion_blur;
    static FALLBACK_JOB_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let (_, transparent) = validate_movie_options(&options).map_err(|e| e.to_string())?;
    validate_movie_output_path(std::path::Path::new(&path), options.codec, transparent)
        .map_err(|e| e.to_string())?;

    let (workspace, fonts, exports) = (
        state.workspace.clone(),
        state.fonts.clone(),
        state.movie_exports.clone(),
    );
    let cancel = Arc::new(AtomicBool::new(false));
    let id = job_id.unwrap_or_else(|| {
        let seq = FALLBACK_JOB_SEQ.fetch_add(1, Ordering::Relaxed);
        format!("movie-{}-{seq}", std::process::id())
    });
    if let Ok(mut map) = exports.lock() {
        map.insert(id.clone(), Arc::clone(&cancel));
    }
    struct JobCleanup {
        exports: Arc<std::sync::Mutex<HashMap<String, Arc<AtomicBool>>>>,
        id: String,
    }
    impl Drop for JobCleanup {
        fn drop(&mut self) {
            if let Ok(mut map) = self.exports.lock() {
                map.remove(&self.id);
            }
        }
    }
    let cleanup = JobCleanup { exports, id: id.clone() };

    blocking(move || {
        let _cleanup = cleanup;
        let document = workspace.read(&doc, |s| s.document().clone()).map_err(|e| e.to_string())?;
        let mut emit_progress = |progress: f32| {
            let _ = app.emit(
                "movie-export-progress",
                MovieExportProgressPayload { job_id: id.clone(), progress },
            );
        };
        // Сборки и действия фильм снимает с невидимого показа, как фильм Keynote.
        let mut show = if document.presentation.slides.iter().any(|s| slide_needs_show(s)) {
            let (width, height) = resolve_movie_dimensions(document.presentation.slide_size, options.resolution).map_err(|e| e.to_string())?;
            let request = super::movie_frames::CaptureRequest {
                doc: &doc,
                document: &document,
                width,
                height,
                motion_blur: options.motion_blur,
                transparent_background: transparent,
            };
            Some(super::movie_frames::ShowCapture::open(&app, request).map_err(|e| e.to_string())?)
        } else {
            None
        };
        export_movie_with_show(
            &document,
            &fonts,
            &options,
            std::path::Path::new(&path),
            &cancel,
            Some(&mut emit_progress),
            show.as_mut().map(|s| s as &mut dyn mk_interop::ShowFrameSource),
        )
        .map_err(|e| e.to_string())
    })
    .await
}

/// Отменить активный экспорт фильма по `job_id` (кнопка «Отменить» в листе).
#[tauri::command]
pub fn show_cancel_export_movie(state: State<'_, AppState>, job_id: String) -> bool {
    if let Ok(map) = state.movie_exports.lock() {
        if let Some(flag) = map.get(&job_id) {
            flag.store(true, Ordering::Relaxed);
            return true;
        }
    }
    false
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub doc: DocId,
    pub report: ImportReport,
}

/// Открыть .pptx как новый документ (без пути: «Сохранить» спросит, куда).
#[tauri::command]
pub async fn show_import_pptx(state: State<'_, AppState>, path: String) -> R<ImportResult> {
    let workspace = state.workspace.clone();
    blocking(move || import_pptx_file(&workspace, &path)).await
}

/// Открыть .key (Keynote) как новый документ (файл или пакет-папка).
/// Если файл защищён паролем, пробует связку ключей или открывает окно «Ввод пароля» (`None`).
#[tauri::command]
pub async fn show_import_keynote<RT: Runtime>(
    app: AppHandle<RT>,
    path: String,
) -> R<Option<ImportResult>> {
    blocking(move || crate::password::open_keynote(&app, std::path::Path::new(&path))).await
}

/// .pptx — новым документом; «Файл › Открыть…» без окна идёт сюда же.
pub fn import_pptx_file(workspace: &mk_core::Workspace, path: &str) -> Result<ImportResult, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Не удалось прочитать {path}: {e}"))?;
    let (mut document, report) = import_pptx(&bytes).map_err(|e| e.to_string())?;
    if document.presentation.title.trim().is_empty() {
        if let Some(stem) = PathBuf::from(path).file_stem() {
            document.presentation.title = stem.to_string_lossy().into_owned();
        }
    }
    let doc = workspace.add_document(document, Origin::User);
    Ok(ImportResult { doc, report })
}

/// .key — новым документом (одиночный ZIP или пакет-папка macOS), с необязательным паролем.
pub fn import_keynote_file_with_password(
    workspace: &mk_core::Workspace,
    path: &str,
    password: Option<&str>,
) -> Result<ImportResult, InteropError> {
    let (mut document, report) = import_keynote_path_with_password(std::path::Path::new(path), password)?;
    if document.presentation.title.trim().is_empty() {
        if let Some(stem) = PathBuf::from(path).file_stem() {
            document.presentation.title = stem.to_string_lossy().into_owned();
        }
    }
    let doc = workspace.add_document(document, Origin::User);
    Ok(ImportResult { doc, report })
}
