//! Этап A — редактор в стиле Keynote.
//!
//! Папка принадлежит этому этапу. Все команды Tauri этапа называются `editor_*`
//! и регистрируются в [`handler`]; запуск фоновых служб — в [`setup`].
//! Документ редактор меняет только командами ядра (`doc_execute`); здесь —
//! то, что окну нужно прочитать или посчитать в ядре.
use tauri::{ipc::Invoke, ipc::InvokeBody, ipc::Request, AppHandle, Manager, Runtime, State};

use mk_core::{CoreError, DocId};
use mk_model::{ImageAdjustments, MediaId, MediaInfo, MediaLibrary, Size, TextContent, Theme};
use mk_render::{scene_to_svg, slide_scene, FontLibrary, MediaHref, SceneOptions, SvgOptions, SvgColors};

use crate::state::AppState;

mod formula_rows;
pub use formula_rows::FormulaSeen;

pub fn handler<R: Runtime>() -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![editor_available, editor_themes, editor_theme_catalog, editor_theme_previews, editor_custom_theme_preview, editor_change_theme, editor_user_shapes, editor_save_user_shape, editor_rename_user_shape, editor_delete_user_shape, editor_prepare_user_shape, editor_measure_text, editor_text_fit_scale, editor_line_boxes, editor_text_directions, editor_combine_shapes, editor_break_apart, editor_add_media_bytes, editor_add_slide_audio_bytes, editor_media_info, editor_image_histogram, editor_image_enhance, editor_image_remove_background, editor_background_removal_available, editor_table_values, editor_grow_formula_rows, editor_format_preview, editor_auto_capitalize, editor_shortcuts, editor_user_name]
}

pub fn setup<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let state = app.state::<AppState>();
    formula_rows::watch(&state.workspace, state.formula_seen.clone());
    Ok(())
}

/// Сочетания клавиш строки меню для окна «Сочетания клавиш».
#[tauri::command]
fn editor_shortcuts() -> Vec<crate::menu::Shortcut> {
    crate::menu::shortcuts()
}

/// Готов ли этап. Окно может прятать его пункты, пока этап не сделан.
#[tauri::command]
fn editor_available() -> bool {
    true
}

/// Ставить ли заглавную в начале предложения — по настройке macOS, как Keynote.
#[tauri::command]
fn editor_auto_capitalize() -> bool {
    crate::spelling::automatic_capitalization_enabled()
}

/// Полное имя пользователя macOS — автор комментариев, как в Keynote.
#[tauri::command]
fn editor_user_name() -> String {
    let full = std::process::Command::new("/usr/bin/id")
        .arg("-F")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty());
    full.or_else(|| std::env::var("USER").ok()).unwrap_or_default()
}

/// Встроенные темы для смены темы (`setTheme` получает тему целиком).
#[tauri::command]
fn editor_themes() -> Vec<Theme> {
    mk_themes::builtin_themes()
}

/// Разделы окна «Выбрать тему» по порядку Keynote: название и id тем раздела.
#[tauri::command]
fn editor_theme_catalog() -> Vec<(String, Vec<String>)> {
    mk_themes::theme_catalog().into_iter().map(|(name, ids)| (name.to_string(), ids.into_iter().map(str::to_string).collect())).collect()
}

/// Миниатюры тем для окна «Выберите тему»: титульный слайд каждой темы с подсказками
/// заполнителей, в размере слайда документа. Пары «id темы → SVG».
/// Свои темы («Мои темы») — первым слайдом своей презентации, с её картинками, как у Keynote.
#[tauri::command]
async fn editor_theme_previews<R: Runtime>(app: AppHandle<R>, size: Size) -> Vec<(String, String)> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut out: Vec<(String, String)> = mk_themes::builtin_themes().into_iter().map(|t| (t.id.as_str().to_string(), theme_preview_svg(t, size, &state.fonts))).collect();
        for mine in state.workspace.user_themes() {
            if let Some(svg) = state.workspace.user_theme_document(&mine.id).ok().and_then(|d| user_theme_preview_svg(&mine.id, &d, &state.fonts)) {
                out.push((mine.id, svg));
            }
        }
        out
    })
    .await
    .unwrap_or_default()
}

fn user_theme_preview_svg(id: &str, theme: &mk_model::Document, fonts: &FontLibrary) -> Option<String> {
    let p = &theme.presentation;
    let slide = p.slides.first()?;
    let scene = slide_scene(p, slide, fonts, &SceneOptions::default());
    Some(scene_to_svg(&scene, &theme.media, fonts, &SvgOptions { media: MediaHref::DataUri, id_prefix: format!("theme-{}-", svg_id_part(id)), colors: SvgColors::DisplayP3, screen_font_smoothing: true }))
}

/// Часть id в SVG из имени своей темы («user:Моя тема»): пробел или «:» в id ломают
/// ссылки url(#…) на градиенты, и плитка выходит чёрной. Не латиница и не цифра — код символа.
fn svg_id_part(id: &str) -> String {
    id.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_string() } else { format!("_{:x}", c as u32) }).collect()
}

/// «Изменить тему…»: встроенная или своя тема одним шагом отмены. Как у Keynote 14.5:
/// снятый флажок «Сохранить изменения стиля» (`keep_style_changes: false`) сбрасывает
/// оформление текста заполнителей, `wide` — размер из списка окна (нет — прежний),
/// выбранная тема встаёт первой в «Недавних».
#[tauri::command]
async fn editor_change_theme<R: Runtime>(app: AppHandle<R>, doc: DocId, id: String, keep_style_changes: Option<bool>, wide: Option<bool>) -> Result<(), CoreError> {
    let change = mk_core::ThemeChange { keep_style_changes: keep_style_changes.unwrap_or(true), size: wide.map(crate::windows::new_theme::NewThemeMemory::slide_size) };
    let theme = id.clone();
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<AppState>().workspace.change_theme_with(&doc, &id, change, mk_core::Origin::User)?;
        crate::windows::new_theme::remember_recent(&app, &theme);
        Ok(())
    })
    .await
    .map_err(|e| CoreError::Io(e.to_string()))?
}

/// «Мои фигуры» по порядку сохранения: раздел окна «Фигура».
#[tauri::command]
fn editor_user_shapes<R: Runtime>(app: AppHandle<R>) -> Vec<mk_core::UserShape> {
    app.state::<AppState>().workspace.user_shapes()
}

/// «Формат › Фигуры и линии › Сохранить в Моих фигурах».
#[tauri::command]
fn editor_save_user_shape<R: Runtime>(app: AppHandle<R>, doc: DocId, slide: mk_model::SlideId, object: mk_model::ObjectId, name: Option<String>) -> Result<mk_core::UserShape, CoreError> {
    app.state::<AppState>().workspace.save_user_shape(&doc, &slide, &object, name.as_deref())
}

#[tauri::command]
fn editor_rename_user_shape<R: Runtime>(app: AppHandle<R>, id: String, name: String) -> Result<mk_core::UserShape, CoreError> {
    app.state::<AppState>().workspace.rename_user_shape(&id, &name)
}

#[tauri::command]
fn editor_delete_user_shape<R: Runtime>(app: AppHandle<R>, id: String) -> Result<(), CoreError> {
    app.state::<AppState>().workspace.delete_user_shape(&id)
}

/// Фигура из «Моих фигур» для вставки: картинки её заливки уже в документе, id новый.
#[tauri::command]
fn editor_prepare_user_shape<R: Runtime>(app: AppHandle<R>, doc: DocId, id: String) -> Result<mk_model::SlideObject, CoreError> {
    app.state::<AppState>().workspace.prepare_user_shape(&doc, &id)
}

fn theme_preview_svg(theme: Theme, size: Size, fonts: &FontLibrary) -> String {
    let id_prefix = format!("theme-{}-", theme.id.as_str());
    let mut p = mk_themes::new_presentation(theme);
    p.slide_size = size;
    // Плитка с образцом текста, как у Keynote 14.5 (и в русской версии): «Lorem Ipsum Dolor»,
    // «Donec quis nunc», «Etiam enim Diam» — стилем подсказок своего макета, шрифтами темы.
    use mk_model::PlaceholderKind as K;
    let layout = p.theme.layout(&p.slides[0].layout).cloned();
    if let Some(layout) = layout {
        let slide = std::sync::Arc::make_mut(&mut p.slides[0]);
        for obj in slide.objects.iter_mut().filter(|o| o.is_empty_placeholder()) {
            let sample = match obj.placeholder {
                Some(K::Title) => Some("Lorem Ipsum Dolor"),
                Some(K::Subtitle) => Some("Donec quis nunc"),
                Some(K::Body) => Some("Etiam enim Diam"),
                _ => None,
            };
            let prompt = layout.placeholders().find(|l| l.placeholder == obj.placeholder).and_then(|l| l.text_content()).map(|t| t.body.clone());
            if let (Some(mut body), Some(text)) = (prompt, obj.text_content_mut()) {
                if let Some(sample) = sample {
                    body.clear_keeping_style();
                    if let Some(run) = body.paragraphs.first_mut().and_then(|p| p.runs.first_mut()) {
                        run.text = sample.to_string();
                    }
                }
                text.body = body;
            }
        }
    }
    let options = SceneOptions::default();
    let scene = slide_scene(&p, &p.slides[0], fonts, &options);
    // Фактуры и фото темы — в самой миниатюре: окно выбора не видит медиатеку документа.
    let mut media = MediaLibrary::default();
    for entry in mk_themes::theme_media(&p.theme) {
        media.insert_entry(entry);
    }
    scene_to_svg(&scene, &media, fonts, &SvgOptions { media: MediaHref::DataUri, id_prefix, colors: SvgColors::DisplayP3, screen_font_smoothing: true })
}

/// Миниатюра «Пользовательской темы» (тема чужого PPTX) в панели «Документ», как у Keynote 14:
/// образец «Заголовок» и абзац текста шрифтами темы на её фоне, а не первый слайд.
#[tauri::command]
async fn editor_custom_theme_preview(app: AppHandle<impl Runtime>, theme: Theme, size: Size) -> String {
    tauri::async_runtime::spawn_blocking(move || custom_theme_preview_svg(theme, size, &app.state::<AppState>().fonts)).await.unwrap_or_default()
}

const CUSTOM_THEME_SAMPLE_TEXT: &str = "Здесь будет ваш текст. Выделите его и напишите свой. Шрифт, размер, цвет и начертание можно поменять. Здесь будет ваш текст. Выделите его и напишите свой. Шрифт, размер, цвет и начертание можно поменять.";

fn custom_theme_preview_svg(theme: Theme, size: Size, fonts: &FontLibrary) -> String {
    use mk_model::{PlaceholderKind as K, TextBody};
    let id_prefix = format!("custom-theme-{}-", theme.id.as_str());
    let mut p = mk_themes::new_presentation(theme);
    p.slide_size = size;
    // Заголовок и подзаголовок титульного макета — со стилями темы; на месте образца Keynote.
    let layout = p.theme.layouts.iter().find(|l| l.placeholders().any(|o| o.placeholder == Some(K::Title)) && l.placeholders().any(|o| o.placeholder == Some(K::Subtitle))).cloned();
    let slide = std::sync::Arc::make_mut(&mut p.slides[0]);
    slide.objects.clear();
    if let Some(layout) = layout {
        let (w, h) = (size.width, size.height);
        for (kind, text, y, height) in [(K::Title, "Заголовок", 0.365, 0.16), (K::Subtitle, CUSTOM_THEME_SAMPLE_TEXT, 0.525, 0.24)] {
            let Some(mut obj) = layout.placeholders().find(|o| o.placeholder == Some(kind)).cloned() else { continue };
            obj.placeholder = None;
            // Образец текста у Keynote переносится уже заголовка: ~0,82 ширины слайда (замер миниатюры).
            let width = if kind == K::Subtitle { 0.82 } else { 0.9 };
            obj.frame = mk_model::Frame::new(w * 0.05, h * y, w * width, h * height);
            if let Some(t) = obj.text_content_mut() {
                t.body = TextBody::plain(text);
                // Образец текста у Keynote мелкий (замер миниатюры: ~2 % ширины слайда), заголовок — стилем темы.
                if kind == K::Subtitle {
                    t.char_style.font_size = Some((w * 0.0205).round());
                }
            }
            slide.objects.push(obj);
        }
    }
    let scene = slide_scene(&p, &p.slides[0], fonts, &SceneOptions::default());
    scene_to_svg(&scene, &MediaLibrary::default(), fonts, &SvgOptions { media: MediaHref::UrlPrefix(String::new()), id_prefix, colors: SvgColors::DisplayP3, screen_font_smoothing: true })
}

/// Высота текста при заданной ширине — для рамки, растущей под текст.
/// `cell` — текст ячейки таблицы: без зазора под последней строкой, как при подгонке строки в Keynote.
#[tauri::command]
fn editor_measure_text(state: State<AppState>, doc: DocId, content: TextContent, width: f64, cell: Option<bool>) -> Result<f64, CoreError> {
    let fonts = state.fonts.clone();
    state.workspace.read(&doc, |s| {
        let theme = &s.presentation().theme;
        if cell == Some(true) { mk_render::measure_cell_text(theme, &content, width, &fonts) } else { mk_render::measure_text(theme, &content, width, &fonts).height }
    })
}

/// Во сколько раз уменьшен кегль текста в области `width × height` (автоподбор
/// «Уменьшать текст»): поле ввода показывает текст тем же кеглем, что слайд.
#[tauri::command]
fn editor_text_fit_scale(state: State<AppState>, doc: DocId, content: TextContent, width: f64, height: f64) -> Result<f64, CoreError> {
    let fonts = state.fonts.clone();
    state.workspace.read(&doc, |s| mk_render::text_fit_scale(&s.presentation().theme, &content, width, height, &fonts))
}

/// Строки абзацев поля ввода (высота и база) по той же формуле, что вёрстка слайда:
/// поле не держит своей копии метрик шрифта.
#[tauri::command]
fn editor_line_boxes(state: State<AppState>, queries: Vec<mk_render::LineBoxQuery>) -> Vec<mk_render::ParagraphLineBoxes> {
    let fonts = state.fonts.clone();
    queries.iter().map(|q| mk_render::paragraph_line_boxes(q, &fonts)).collect()
}

/// Направление письма текстов абзацев без своего направления — та же функция, что у вёрстки
/// слайда (`TextDirection::of_text`): у поля нет своей формулы.
#[tauri::command]
fn editor_text_directions(texts: Vec<String>) -> Vec<TextDirectionAnswer> {
    texts.iter().map(|t| TextDirectionAnswer::of(t)).collect()
}

/// Направление абзаца и длина начала текста (в знаках UTF-16, как у строк поля), которое его
/// решило: пока это начало не меняется, поле не спрашивает ядро заново.
#[derive(serde::Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct TextDirectionAnswer {
    direction: mk_model::TextDirection,
    decided_by: Option<usize>,
}

impl TextDirectionAnswer {
    fn of(text: &str) -> Self {
        let (direction, end) = mk_model::TextDirection::of_text_decided(text);
        Self { direction, decided_by: end.map(|e| text[..e].encode_utf16().count()) }
    }
}

#[cfg(test)]
mod text_direction_answer_tests {
    use super::TextDirectionAnswer;
    use mk_model::TextDirection::*;

    #[test]
    fn decided_by_counts_utf16_up_to_the_first_strong_letter() {
        let a = |t: &str| { let r = TextDirectionAnswer::of(t); (r.direction, r.decided_by) };
        assert_eq!(a("12 שלום"), (RightToLeft, Some(4)));
        assert_eq!(a("😀a"), (LeftToRight, Some(3)));
        assert_eq!(a("2026"), (LeftToRight, None));
        assert_eq!(a(""), (LeftToRight, None));
    }
}

/// Общий контур фигур для «Формат › Фигуры и линии › Объединить / Пересечение /
/// Вычесть / Исключить» (фигуры снизу вверх по слою); `None` — ничего не осталось.
#[tauri::command]
fn editor_combine_shapes(objects: Vec<mk_model::SlideObject>, op: mk_render::ShapeCombine) -> Result<mk_render::CombinedShape, mk_render::CombineFailure> {
    mk_render::combine_shapes(&objects, op)
}

/// «Формат › Фигуры и линии › Разъединить»: контуры частей фигуры по отдельности.
#[tauri::command]
fn editor_break_apart(object: mk_model::SlideObject) -> Result<Vec<mk_render::CombinedShape>, mk_render::CombineFailure> {
    mk_render::break_apart(&object)
}

/// Что показывают ячейки таблицы по сетке: значения (результаты формул) — копирование
/// выбранных ячеек кладёт в буфер значения, а не формулы, как Keynote; закрытые клетки
/// пустые. И почему формула не посчиталась — подсказка у значка ошибки.
#[derive(serde::Serialize)]
struct TableValuesView {
    values: Vec<Vec<String>>,
    errors: Vec<Vec<Option<&'static str>>>,
}

/// `doc` и `object` — где стоит таблица: формулы видят другие таблицы её слайда («Таблица 2::B1»).
#[tauri::command]
fn editor_table_values(state: State<AppState>, table: mk_model::TableObject, doc: Option<DocId>, object: Option<mk_model::ObjectId>) -> TableValuesView {
    let v = match (doc, object) {
        (Some(doc), Some(id)) => state.workspace.read(&doc, |s| table.values_in(&id, s.presentation())).unwrap_or_else(|_| table.values()),
        _ => table.values(),
    };
    let anchor = |r: usize, c: usize| table.cell_index_at(r, c).is_some();
    let rows = 0..table.rows.len();
    let cols = || 0..table.columns.len();
    TableValuesView {
        values: rows.clone().map(|r| cols().map(|c| if anchor(r, c) { v.text(&table, r, c) } else { String::new() }).collect()).collect(),
        errors: rows.map(|r| cols().map(|c| if anchor(r, c) { v.error(r, c) } else { None }).collect()).collect(),
    }
}

/// Строки таблиц с формулами дорастают под показанный результат: после ввода в ячейку —
/// на её слайде (`slide`), после прихода котировок — на всех слайдах. `coalesce_key`
/// склеивает рост с правкой в один шаг отмены. Ответ — выросло ли что-нибудь.
#[tauri::command]
fn editor_grow_formula_rows(state: State<AppState>, doc: DocId, slide: Option<mk_model::SlideId>, coalesce_key: Option<String>) -> Result<bool, CoreError> {
    let mut opts = mk_core::ExecOptions::new(mk_core::Origin::User);
    if let Some(key) = coalesce_key {
        opts = opts.coalesce(key);
    }
    formula_rows::grow(&state.workspace, &state.formula_seen, &state.fonts, &doc, slide.as_ref(), &opts)
}

/// Как ячейка покажет `raw` в формате `format` — по языку документа (образец в окне «Пользовательский формат»).
#[tauri::command]
fn editor_format_preview(state: State<AppState>, doc: Option<DocId>, format: mk_model::CellFormat, raw: String) -> String {
    let show = || match format.display(&raw) {
        mk_model::CellValue::Text(s) => s,
        _ => raw.clone(),
    };
    match doc {
        Some(doc) => state.workspace.read(&doc, |s| s.presentation().locale.run(show)).unwrap_or_else(|_| show()),
        None => show(),
    }
}

fn media_insert_options_from_headers(request: &Request<'_>) -> mk_core::MediaInsertOptions {
    let flag = |name: &str| {
        request
            .headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|s| s == "1" || s.eq_ignore_ascii_case("true"))
    };
    mk_core::MediaInsertOptions {
        optimize_for_older_devices: flag("x-optimize-older"),
        optimize_for_ios: flag("x-optimize-ios"),
    }
}

/// Картинка из буфера обмена: байты приходят телом запроса, id документа —
/// в заголовке `doc`.
#[tauri::command]
fn editor_add_media_bytes(state: State<AppState>, request: Request<'_>) -> Result<crate::core_commands::AddedMedia, CoreError> {
    let doc = request
        .headers()
        .get("doc")
        .and_then(|v| v.to_str().ok())
        .map(|s| DocId(s.to_string()))
        .ok_or_else(|| CoreError::Invalid("не указан документ".into()))?;
    let opts = media_insert_options_from_headers(&request);
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(CoreError::Invalid("ожидались байты картинки".into()));
    };
    let (media, conversion_note) = state.workspace.add_media_with(&doc, bytes.clone(), opts)?;
    Ok(crate::core_commands::AddedMedia::new(media, conversion_note))
}

/// Записанный с микрофона звук («Записать аудио…»): байты WAV/M4A приходят телом
/// запроса, id документа — в заголовке `doc`.
#[tauri::command]
fn editor_add_slide_audio_bytes(state: State<AppState>, request: Request<'_>) -> Result<crate::core_commands::AddedMedia, CoreError> {
    let doc = request
        .headers()
        .get("doc")
        .and_then(|v| v.to_str().ok())
        .map(|s| DocId(s.to_string()))
        .ok_or_else(|| CoreError::Invalid("не указан документ".into()))?;
    let opts = media_insert_options_from_headers(&request);
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(CoreError::Invalid("ожидались байты аудио".into()));
    };
    let (media, conversion_note) = state.workspace.add_slide_audio_with(&doc, bytes.clone(), opts)?;
    Ok(crate::core_commands::AddedMedia::new(media, conversion_note))
}

/// Сведения о файле картинки: размер в байтах для строки «Файл» вкладки «Изображение».
#[tauri::command]
fn editor_media_info(state: State<AppState>, doc: DocId, media: MediaId) -> Result<MediaInfo, CoreError> {
    state.workspace.read(&doc, |s| s.document().media.get(&media).map(|e| e.info.clone()))?.ok_or(CoreError::MediaNotFound(media))
}

/// Гистограмма яркости картинки (256 полос) под ползунками «Уровней»; пусто — SVG.
#[tauri::command]
fn editor_image_histogram(state: State<AppState>, doc: DocId, media: MediaId) -> Result<Vec<u32>, CoreError> {
    let entry = state.workspace.read(&doc, |s| s.document().media.get(&media).cloned())?.ok_or_else(|| CoreError::MediaNotFound(media.clone()))?;
    Ok(mk_render::luminance_histogram(&entry).unwrap_or_default())
}

/// Регулировки «Улучшить» для картинки (уровни, тени, насыщенность); окно
/// записывает их в объект обычной правкой. `None` — картинка не растровая.
#[tauri::command]
fn editor_image_enhance(state: State<AppState>, doc: DocId, media: MediaId) -> Result<Option<ImageAdjustments>, CoreError> {
    let entry = state.workspace.read(&doc, |s| s.document().media.get(&media).cloned())?.ok_or_else(|| CoreError::MediaNotFound(media.clone()))?;
    Ok(mk_render::auto_enhance(&entry))
}

/// «Удалить фон»: вырез предмета (Vision) новым файлом PNG; окно ставит его в
/// объект обычной правкой и помнит исходный для «Сбросить фон». Распознавание
/// идёт около секунды — не в главном потоке, чтобы окно не замирало.
#[tauri::command]
async fn editor_image_remove_background(state: State<'_, AppState>, doc: DocId, media: MediaId) -> Result<MediaInfo, String> {
    let entry = state.workspace.read(&doc, |s| s.document().media.get(&media).cloned()).map_err(|e| e.to_string())?.ok_or_else(|| CoreError::MediaNotFound(media.clone()).to_string())?;
    // Отказ («нужна macOS 14», «предмет не найден», «больше 100 мегапикселей») приходит готовой фразой для человека.
    let cut = tauri::async_runtime::spawn_blocking(move || mk_interop::remove_background(&entry.bytes)).await.map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
    state.workspace.add_media(&doc, cut).map_err(|e| e.to_string())
}

/// «Удалить фон» доступен: macOS 14 или новее. Иначе пункт меню и кнопки серые.
#[tauri::command]
fn editor_background_removal_available() -> bool {
    mk_interop::background_removal_available()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_builtin_theme_gets_a_title_slide_preview_with_prompts() {
        let fonts = FontLibrary::bundled_only();
        for theme in mk_themes::builtin_themes() {
            let name = theme.name.clone();
            let svg = theme_preview_svg(theme, Size { width: 1920.0, height: 1080.0 }, &fonts);
            assert!(svg.contains("viewBox=\"0 0 1920 1080\""), "{name}: {}", &svg[..svg.len().min(200)]);
            assert!(svg.contains("<use"), "{name}: в миниатюре нет подсказки заголовка");
        }
    }

    #[test]
    fn user_theme_preview_ids_have_no_spaces_so_gradients_resolve() {
        let fonts = FontLibrary::bundled_only();
        let theme = mk_themes::theme_by_id("ocean").expect("тема с градиентом");
        let doc = mk_model::Document { presentation: mk_themes::new_presentation(theme), media: MediaLibrary::default() };
        let svg = user_theme_preview_svg("user:Моя тема", &doc, &fonts).expect("миниатюра");
        assert!(svg.contains("Gradient"), "в теме нет градиента: {}", &svg[..svg.len().min(300)]);
        for id in svg.split("id=\"").skip(1).map(|r| r.split('"').next().unwrap_or("")) {
            assert!(id.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)), "id «{id}» ломает url(#…)");
        }
    }

    #[test]
    fn textured_theme_preview_carries_its_background_picture() {
        let fonts = FontLibrary::bundled_only();
        let theme = mk_themes::theme_by_id("parchment").expect("тема «Пергамент»");
        let svg = theme_preview_svg(theme, Size { width: 1920.0, height: 1080.0 }, &fonts);
        assert!(svg.contains("data:image/"), "у «Пергамента» в миниатюре нет фона-фактуры");
    }
}
