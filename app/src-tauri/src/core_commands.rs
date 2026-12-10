//! Команды этапа 0: документы, команды ядра, отмена, отрисовка слайда.
//! Все изменения документа идут через `doc_execute` → `mk_core::Command`.
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use tauri::{ipc::Invoke, AppHandle, Emitter, Runtime, State};

use mk_core::{Command, CommandResult, CoreError, DocId, DocumentSummary, ExecOptions, Origin};
use mk_model::{LayoutId, MediaId, MediaInfo, ObjectId, Presentation, Slide, SlideId, SlideObject};
use mk_render::{fill_scene, layout_scene, scene_to_svg, slide_scene, MediaHref, SceneOptions, SvgOptions, SvgColors};

use crate::media_protocol;
use crate::state::AppState;

type R<T> = Result<T, CoreError>;

pub fn handler<Rt: Runtime>() -> impl Fn(Invoke<Rt>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        doc_list,
        doc_new,
        doc_open,
        doc_save,
        doc_close,
        doc_summary,
        doc_set_file_kind,
        doc_presentation,
        doc_used_fonts,
        doc_find,
        doc_replace,
        doc_execute,
        doc_execute_paste,
        doc_copy_clipboard_media,
        doc_undo,
        doc_redo,
        doc_seal,
        doc_add_media,
        doc_add_video,
        doc_add_slide_audio,
        doc_extract_video_poster,
        doc_optimize_movies,
        doc_cancel_media_transcode,
        doc_prepare_web_video,
        doc_preview_web_video,
        render_slide_svg,
        doc_versions,
        doc_restore_version,
        version_preview_open,
        version_preview_close,
        versions_backdrop,
        dynamic_backgrounds_list,
        dynamic_background_svg,
        fonts_list,
        fonts_faces,
    ]
}

#[tauri::command]
fn doc_list(state: State<AppState>) -> Vec<DocumentSummary> {
    state.workspace.documents()
}

#[tauri::command]
fn doc_new(state: State<AppState>) -> DocId {
    state.workspace.create_document(None)
}

#[tauri::command]
async fn doc_open(state: State<'_, AppState>, path: String) -> R<DocId> {
    // Не на главной нити: диск может не отвечать (вопрос macOS о доступе).
    let workspace = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || workspace.open_file(&PathBuf::from(path), Origin::User)).await.map_err(|e| CoreError::Io(e.to_string()))?
}

/// Сохранить; `path` — «Сохранить как». Возвращает путь файла.
/// Не на главной нити: диск может не отвечать (вопрос macOS о доступе).
#[tauri::command]
async fn doc_save(state: State<'_, AppState>, doc: DocId, path: Option<String>) -> R<String> {
    let workspace = state.workspace.clone();
    let saved = tauri::async_runtime::spawn_blocking(move || workspace.save(&doc, path.map(PathBuf::from), Origin::User)).await.map_err(|e| CoreError::Io(e.to_string()))??;
    Ok(saved.to_string_lossy().into_owned())
}

#[tauri::command]
fn doc_close(state: State<AppState>, doc: DocId) -> R<()> {
    state.workspace.close(&doc)
}

#[tauri::command]
fn doc_summary(state: State<AppState>, doc: DocId) -> R<DocumentSummary> {
    state.workspace.summary(&doc)
}

/// «Файл › Дополнения › Изменить тип файла»: `package` — пакет, иначе один файл.
#[tauri::command]
fn doc_set_file_kind(state: State<AppState>, doc: DocId, package: bool) -> R<()> {
    let kind = if package { mk_core::FileKind::Package } else { mk_core::FileKind::SingleFile };
    state.workspace.set_file_kind(&doc, kind, Origin::User)
}

#[tauri::command]
fn doc_presentation(state: State<AppState>, doc: DocId) -> R<Presentation> {
    state.workspace.read(&doc, |s| s.presentation().clone())
}

/// Начертания текстов документа — для окна «Заменить шрифты».
#[tauri::command]
fn doc_used_fonts(state: State<AppState>, doc: DocId) -> R<Vec<mk_core::UsedFont>> {
    state.workspace.read(&doc, |s| mk_core::used_fonts(s.presentation()))
}

/// «Правка › Поиск»: все совпадения документа по порядку.
#[tauri::command]
fn doc_find(state: State<AppState>, doc: DocId, query: mk_core::SearchQuery) -> R<Vec<mk_core::TextMatch>> {
    state.workspace.read(&doc, |s| mk_core::find_text(s.presentation(), &query))
}

/// «Заменить» (одно совпадение `only`) или «Заменить все» — одним шагом отмены. Сколько заменено.
#[tauri::command]
fn doc_replace(state: State<AppState>, doc: DocId, query: mk_core::SearchQuery, with: String, only: Option<mk_core::TextMatch>) -> R<u32> {
    let plan = state.workspace.read(&doc, |s| mk_core::replace_text(s.presentation(), &query, &with, only.as_ref()))?;
    let Some((command, n)) = plan else { return Ok(0) };
    state.workspace.execute(&doc, command, &ExecOptions::new(Origin::User))?;
    Ok(n as u32)
}

/// Выполнить команду ядра от имени пользователя. `coalesceKey` склеивает
/// серию правок (перетаскивание, ввод текста) в один шаг отмены.
#[tauri::command]
fn doc_execute(state: State<AppState>, doc: DocId, command: Command, coalesce_key: Option<String>) -> R<CommandResult> {
    let mut opts = ExecOptions::new(Origin::User);
    if let Some(key) = coalesce_key {
        opts = opts.coalesce(key);
    }
    state.workspace.execute(&doc, command, &opts)
}

/// «Скопировать» слайды или объекты: их медиафайлы запоминаются для вставки
/// в любой документ, в том числе после закрытия этого.
#[tauri::command]
fn doc_copy_clipboard_media(state: State<AppState>, doc: DocId, slides: Vec<Slide>, objects: Vec<SlideObject>) -> R<()> {
    state.workspace.copy_clipboard_media(&doc, &slides, &objects)
}

/// «Вставить» слайды или объекты: недостающие медиафайлы из буфера приходят
/// в документ вместе с правкой, одним шагом отмены.
#[tauri::command]
fn doc_execute_paste(state: State<AppState>, doc: DocId, command: Command) -> R<CommandResult> {
    state.workspace.execute_paste(&doc, command, &ExecOptions::new(Origin::User))
}

#[tauri::command]
fn doc_undo(state: State<AppState>, doc: DocId) -> R<Option<CommandResult>> {
    state.workspace.undo(&doc, Origin::User)
}

#[tauri::command]
fn doc_redo(state: State<AppState>, doc: DocId) -> R<Option<CommandResult>> {
    state.workspace.redo(&doc, Origin::User)
}

/// Закончить текущую склейку правок (например, отпустили мышь).
#[tauri::command]
fn doc_seal(state: State<AppState>, doc: DocId) -> R<()> {
    state.workspace.seal_coalescing(&doc)
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AddedMedia {
    pub(crate) media: MediaInfo,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) conversion_note: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) conversion_alert: bool,
}

impl AddedMedia {
    pub(crate) fn new(media: MediaInfo, note: Option<mk_core::ConversionNote>) -> Self {
        let (conversion_note, conversion_alert) = match note {
            Some(n) => (Some(n.text), n.alert),
            None => (None, false),
        };
        Self { media, conversion_note, conversion_alert }
    }
}

/// Добавить файл картинки или музыки (для саундтрека) в документ. Вставка — отдельной командой.
#[tauri::command]
async fn doc_add_media(
    state: State<'_, AppState>,
    doc: DocId,
    path: String,
    options: Option<mk_core::MediaInsertOptions>,
) -> R<AddedMedia> {
    let workspace = state.workspace.clone();
    let opts = options.unwrap_or_default();
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = std::fs::read(&path).map_err(|e| CoreError::Invalid(format!("не удалось прочитать {path}: {e}")))?;
        let (media, conversion_note) = if mk_model::sniff_audio_mime(&bytes).is_some() {
            workspace.add_soundtrack_audio_with(&doc, bytes, opts)?
        } else {
            workspace.add_media_with(&doc, bytes, opts)?
        };
        Ok(AddedMedia::new(media, conversion_note))
    })
    .await
    .map_err(|e| CoreError::Io(e.to_string()))?
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct AddedVideo {
    media: MediaInfo,
    #[serde(skip_serializing_if = "Option::is_none")]
    poster: Option<MediaInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    conversion_note: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    conversion_alert: bool,
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct MediaTranscodeProgressPayload {
    job_id: String,
    progress: f32,
}

struct TranscodeJobGuard {
    jobs: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
    id: Option<String>,
    cancel: Arc<AtomicBool>,
}

impl TranscodeJobGuard {
    fn register(jobs: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>, job_id: Option<String>) -> Self {
        let cancel = Arc::new(AtomicBool::new(false));
        if let Some(ref id) = job_id {
            if let Ok(mut map) = jobs.lock() {
                map.insert(id.clone(), Arc::clone(&cancel));
            }
        }
        Self { jobs, id: job_id, cancel }
    }
}

impl Drop for TranscodeJobGuard {
    fn drop(&mut self) {
        if let Some(id) = &self.id {
            if let Ok(mut map) = self.jobs.lock() {
                map.remove(id);
            }
        }
    }
}

/// Добавить видеофайл (MP4, MOV, M4V и совместимые форматы) в документ с извлечением кадра-заставки.
#[tauri::command]
async fn doc_add_video<Rt: Runtime>(
    app: AppHandle<Rt>,
    state: State<'_, AppState>,
    doc: DocId,
    path: String,
    options: Option<mk_core::MediaInsertOptions>,
    job_id: Option<String>,
) -> R<AddedVideo> {
    let workspace = state.workspace.clone();
    let opts = options.unwrap_or_default();
    let guard = TranscodeJobGuard::register(state.media_transcodes.clone(), job_id.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = guard;
        let emit_progress = |progress: f32| {
            if let Some(ref id) = job_id {
                let _ = app.emit(
                    "media-transcode-progress",
                    MediaTranscodeProgressPayload { job_id: id.clone(), progress },
                );
            }
        };
        let progress_cb: Option<&(dyn Fn(f32) + Sync)> = if job_id.is_some() { Some(&emit_progress) } else { None };
        let (media, poster, note) = workspace.add_video_from_path_with_control(
            &doc,
            std::path::Path::new(&path),
            opts,
            Some(&_guard.cancel),
            progress_cb,
        )?;
        let (conversion_note, conversion_alert) = match note {
            Some(n) => (Some(n.text), n.alert),
            None => (None, false),
        };
        Ok(AddedVideo { media, poster, conversion_note, conversion_alert })
    })
    .await
    .map_err(|e| CoreError::Io(e.to_string()))?
}

/// Проверить ссылку YouTube/Vimeo и скачать её название и постер (в офлайне вернёт `poster: null`).
/// Запускает `curl` в пуле `spawn_blocking` вне замка документа, чтобы сетевой ввод-вывод
/// не блокировал главную и IPC-нить Tauri.
#[tauri::command]
async fn doc_prepare_web_video(state: State<'_, AppState>, doc: DocId, url: String) -> R<mk_core::PreparedWebVideo> {
    let workspace = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || workspace.prepare_web_video(&doc, &url))
        .await
        .map_err(|e| CoreError::Io(e.to_string()))?
}

/// Загрузить предпросмотр веб-видео (миниатюру data-URL, название и автора) для окна ввода
/// без записи в документ. Выполняет `curl` в `spawn_blocking` вне главной/IPC-нити Tauri.
#[tauri::command]
async fn doc_preview_web_video(url: String) -> R<mk_core::WebVideoPreview> {
    tauri::async_runtime::spawn_blocking(move || mk_core::preview_web_video(&url))
        .await
        .map_err(|e| CoreError::Io(e.to_string()))?
}

/// Добавить звуковой файл (MP3, M4A, AAC, WAV, AIFF, CAF, FLAC) для объекта на слайде (потоково с диска).
#[tauri::command]
async fn doc_add_slide_audio<Rt: Runtime>(
    app: AppHandle<Rt>,
    state: State<'_, AppState>,
    doc: DocId,
    path: String,
    options: Option<mk_core::MediaInsertOptions>,
    job_id: Option<String>,
) -> R<AddedMedia> {
    let workspace = state.workspace.clone();
    let opts = options.unwrap_or_default();
    let guard = TranscodeJobGuard::register(state.media_transcodes.clone(), job_id.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = guard;
        let emit_progress = |progress: f32| {
            if let Some(ref id) = job_id {
                let _ = app.emit(
                    "media-transcode-progress",
                    MediaTranscodeProgressPayload { job_id: id.clone(), progress },
                );
            }
        };
        let progress_cb: Option<&(dyn Fn(f32) + Sync)> = if job_id.is_some() { Some(&emit_progress) } else { None };
        let (media, conversion_note) = workspace.add_slide_audio_from_path_with_control(
            &doc,
            std::path::Path::new(&path),
            opts,
            Some(&_guard.cancel),
            progress_cb,
        )?;
        Ok(AddedMedia::new(media, conversion_note))
    })
    .await
    .map_err(|e| CoreError::Io(e.to_string()))?
}

/// «Формат › Фильм › Оптимизировать для iPhone и iPad»: перекодировать выбранные фильмы в H.264 ≤ 1080p SDR.
#[tauri::command]
async fn doc_optimize_movies<Rt: Runtime>(
    app: AppHandle<Rt>,
    state: State<'_, AppState>,
    doc: DocId,
    object_ids: Vec<ObjectId>,
    job_id: Option<String>,
) -> R<mk_core::OptimizeMoviesResult> {
    let workspace = state.workspace.clone();
    let guard = TranscodeJobGuard::register(state.media_transcodes.clone(), job_id.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = guard;
        let emit_progress = |progress: f32| {
            if let Some(ref id) = job_id {
                let _ = app.emit(
                    "media-transcode-progress",
                    MediaTranscodeProgressPayload { job_id: id.clone(), progress },
                );
            }
        };
        let progress_cb: Option<&(dyn Fn(f32) + Sync)> = if job_id.is_some() { Some(&emit_progress) } else { None };
        workspace.optimize_movies_with_control(&doc, &object_ids, Origin::User, Some(&_guard.cancel), progress_cb)
    })
    .await
    .map_err(|e| CoreError::Io(e.to_string()))?
}

/// Отменить активное перекодирование медиафайла по `job_id` (кнопка «Отменить» в окне прогресса).
#[tauri::command]
fn doc_cancel_media_transcode(state: State<'_, AppState>, job_id: String) -> bool {
    if let Ok(map) = state.media_transcodes.lock() {
        if let Some(flag) = map.get(&job_id) {
            flag.store(true, Ordering::Relaxed);
            return true;
        }
    }
    false
}

/// Извлечь кадр-заставку видео в момент `time_ms` системным AVAssetImageGenerator.
#[tauri::command]
async fn doc_extract_video_poster(state: State<'_, AppState>, doc: DocId, media: MediaId, time_ms: u64) -> R<Option<MediaInfo>> {
    let workspace = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || workspace.extract_video_poster(&doc, &media, time_ms))
        .await
        .map_err(|e| CoreError::Io(e.to_string()))?
}

/// SVG слайда для окна. `idPrefix` различает слайды на одной странице;
/// `hidden` — объекты, которых не рисовать (например, редактируемый текст);
/// `prompts` — рисовать подсказки пустых заполнителей (только для холста и миниатюр редактора);
/// `lifted` — строки или столбцы таблицы, которые сейчас тянут: таблица рисуется без них;
/// `transparentBackground` — без фона слайда (фильм с прозрачным фоном).
#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn render_slide_svg(state: State<AppState>, doc: DocId, slide: SlideId, id_prefix: String, hidden: Option<Vec<ObjectId>>, prompts: Option<bool>, lifted: Option<mk_render::LiftedLines>, transparent_background: Option<bool>, editing: Option<mk_render::EditingText>) -> R<String> {
    let fonts = state.fonts.clone();
    state.workspace.read(&doc, |s| {
        let document = s.document();
        let p = &document.presentation;
        let options = SceneOptions { hidden_objects: hidden.unwrap_or_default().into_iter().collect::<HashSet<_>>(), prompts: prompts.unwrap_or(false), lifted_lines: lifted, transparent_background: transparent_background.unwrap_or(false), editing_text: editing, ..Default::default() };
        // «layout:<id>» — макет в режиме «Редактировать макеты».
        let scene = match slide.0.strip_prefix("layout:") {
            Some(layout) => layout_scene(p, &LayoutId(layout.to_string()), &fonts, &options),
            None => p.slide(&slide).map(|s| slide_scene(p, s, &fonts, &options)),
        }
        .ok_or_else(|| CoreError::SlideNotFound(slide.clone()))?;
        let svg_options = SvgOptions { media: MediaHref::UrlPrefix(media_protocol::url_prefix(&doc)), id_prefix, colors: SvgColors::DisplayP3, screen_font_smoothing: true };
        Ok(scene_to_svg(&scene, &document.media, &fonts, &svg_options))
    })?
}

/// «Файл › Вернуть к версии»: версии файла документа, новые первыми.
#[tauri::command]
async fn doc_versions(state: State<'_, AppState>, doc: DocId) -> R<Vec<mk_core::VersionInfo>> {
    // Список ждёт копию версии, которая пишется в фоне: не на главной нити.
    let workspace = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || workspace.versions(&doc)).await.map_err(|e| CoreError::Invalid(e.to_string()))?
}

/// Версия отдельным документом без окна — для её окна в окне версий.
#[tauri::command]
async fn version_preview_open(state: State<'_, AppState>, doc: DocId, version: String) -> R<DocId> {
    let workspace = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || workspace.open_version_preview(&doc, &version)).await.map_err(|e| CoreError::Invalid(e.to_string()))?
}

/// Окно версий закрыто или показывает другую версию: предпросмотр больше не нужен.
#[tauri::command]
fn version_preview_close(state: State<AppState>, preview: DocId) -> R<()> {
    let is_preview = state.workspace.summary(&preview).is_ok_and(|s| s.preview);
    if is_preview {
        state.workspace.close(&preview)?;
    }
    Ok(())
}

/// Размытый фон окна версий: обои рабочего стола картинкой `data:`.
#[tauri::command]
async fn versions_backdrop<Rt: Runtime>(app: tauri::AppHandle<Rt>) -> Result<Option<String>, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    app.run_on_main_thread(crate::appkit_guard::guarded("core_commands::versions_backdrop", move || {
        let _ = tx.send(crate::desktop_picture::current_path());
    }))
    .map_err(|e| e.to_string())?;
    let path = rx.recv().ok().flatten();
    tauri::async_runtime::spawn_blocking(move || crate::desktop_picture::backdrop(path)).await.map_err(|e| e.to_string())
}

/// «Восстановить»: версия возвращается в документ и его файл одним шагом отмены.
#[tauri::command]
async fn doc_restore_version(state: State<'_, AppState>, doc: DocId, version: String) -> R<CommandResult> {
    // Возврат записывает файл и ждёт диск: не на главной нити.
    let workspace = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || workspace.restore_version(&doc, &version, Origin::User)).await.map_err(|e| CoreError::Invalid(e.to_string()))?
}

/// Образец динамического фона для инспектора: заливка и её картинка нашим рендером.
#[derive(serde::Serialize)]
struct DynamicBackgroundPicture {
    id: &'static str,
    name: &'static str,
    fill: mk_model::Fill,
    svg: String,
}

/// Образцы раздела «Динамический» панели «Слайд», нарисованные кадром 16:9.
#[tauri::command]
fn dynamic_backgrounds_list(state: State<AppState>) -> Vec<DynamicBackgroundPicture> {
    let media = mk_model::MediaLibrary::default();
    mk_themes::dynamic_backgrounds()
        .into_iter()
        .map(|p| {
            let options = SvgOptions { media: MediaHref::DataUri, id_prefix: format!("dyn-{}-", p.id), colors: SvgColors::DisplayP3, screen_font_smoothing: true };
            let svg = scene_to_svg(&fill_scene(&p.fill, 320.0, 180.0), &media, &state.fonts, &options);
            DynamicBackgroundPicture { id: p.id, name: p.name, fill: p.fill, svg }
        })
        .collect()
}

/// Картинка своего динамического фона (страница «Свои») тем же кадром, что образцы.
#[tauri::command]
fn dynamic_background_svg(state: State<AppState>, fill: mk_model::Fill, id_prefix: String) -> String {
    let media = mk_model::MediaLibrary::default();
    let options = SvgOptions { media: MediaHref::DataUri, id_prefix, colors: SvgColors::DisplayP3, screen_font_smoothing: true };
    scene_to_svg(&fill_scene(&fill, 320.0, 180.0), &media, &state.fonts, &options)
}

#[tauri::command]
fn fonts_list(state: State<AppState>) -> Vec<String> {
    state.fonts.families()
}

/// Начертания шрифта, доступные в системе (список «Начертание» вкладки «Текст»).
#[tauri::command]
fn fonts_faces(state: State<AppState>, family: String) -> Vec<mk_render::FontFace> {
    state.fonts.faces(&family)
}
