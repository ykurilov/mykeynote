//! Разбор документа Keynote (.key) в `mk_model::Document` + `ImportReport`.
//!
//! Срез 1: размер слайда, список/порядок/отступы слайдов, пропуски, заметки, настройки показа.
//! Срез 2: текстовые блоки и заполнители, фигуры, линии, картинки из `Data/`, группы, геометрия.
//! Срез 3: таблицы, диаграммы, фон слайда, макеты (шаблоны) и тема оформления.
//! Срез 4: переходы слайдов и сборки объектов (появления, действия, исчезновения, порядок).
//! Срез 5: видео и аудио на слайдах, медиа-сборки («Начать/Остановить») и саундтрек презентации.
//! Срез 6: комментарии слайда и объектов, фигурные маски картинок, заголовки и подписи объектов.
//! Срез 7: расширенное оформление текста (контур, тень, подсветка, надстрочный/подстрочный индекс,
//! лигатуры, точная насыщенность шрифта), размер/сдвиг маркеров списка, свёрнутые группы слайдов
//! и настройки изображений (`ImageAdjustments`).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use mk_model::{
    probe_audio, probe_video, sniff_mime, CharStyle, Document, LayoutId, LineConnection, MediaId,
    MediaLibrary, ObjectContent, ObjectId, Paragraph, ParagraphStyle, Presentation, ShowSettings,
    Size, Slide, TextBody, TextRole, TextRun, ViewSettings, MAX_SLIDE_INDENT,
};

use crate::{ImportReport, InteropError};

use super::package::KeynoteArchive;
use super::shapes::import_drawable;
use super::style::{
    resolve_char_style, resolve_list_style, resolve_paragraph_style, resolve_shape_style,
    ResolvedListStyle, ResolvedParaStyle, ResolvedShapeStyle, ShapeTextProps,
};
use super::text::read_text_content;
use super::types::*;

/// Максимум слайдов при импорте одного файла `.key`.
const MAX_SLIDES: usize = 2_000;
/// Максимум посещённых узлов в дереве слайдов (защита от патологических цепочек).
const MAX_SLIDE_TREE_NODES: usize = 500_000;
/// Максимум объектов верхнего уровня на одном слайде.
const MAX_SLIDE_OBJECTS: usize = 5_000;
/// Общий предел разобранных объектов на весь документ (защита от DAG-бомб).
const MAX_DOC_OBJECTS: usize = 200_000;
/// Общий предел объёма текста на весь документ (защита от бомбы повторов текста).
const MAX_DOC_TEXT_BYTES: usize = 16 * 1024 * 1024;
/// Общие пределы таблиц и диаграмм на весь документ (защита от бомбы повторов таблиц/диаграмм).
const MAX_DOC_TABLES: usize = 500;
const MAX_DOC_TABLE_CELLS: usize = 50_000;
const MAX_DOC_CHARTS: usize = 500;
const MAX_DOC_CHART_POINTS: usize = 50_000;
/// Общие пределы сборок и их шагов на весь документ (защита от бомбы повторов анимаций).
const MAX_DOC_BUILDS: usize = 5_000;
const MAX_DOC_BUILD_CHUNKS: usize = 20_000;
/// Максимальный размер одной картинки из `Data/` (64 МБ) и число пикселей (100 Мп).
const MAX_IMAGE_BYTES: usize = 64 * 1024 * 1024;
const MAX_IMAGE_PIXELS: u64 = 100_000_000;
/// Максимальный размер одного видео- или аудиофайла из `Data/` (256 МБ) и число разных медиафайлов на документ.
const MAX_AV_BYTES: usize = 256 * 1024 * 1024;
const MAX_DOC_AV_ASSETS: usize = 200;
/// Общий предел комментариев на весь документ.
const MAX_DOC_COMMENTS: usize = 2_000;

/// Результат разбора видео- или аудиофайла из `Data/`.
#[derive(Clone, Debug)]
pub(crate) struct ImportedAvMedia {
    pub media: MediaId,
    pub is_video: bool,
    pub duration_ms: Option<u64>,
    pub file_name: String,
}

/// Контекст импорта `.key`: доступ к архиву, медиатеке, кэшам стилей, лимитам и отчёту.
pub(crate) struct Importer<'a> {
    pub archive: &'a KeynoteArchive,
    pub media: MediaLibrary,
    media_by_data_id: HashMap<u64, Option<MediaId>>,
    av_by_data_id: HashMap<(u64, bool), Option<ImportedAvMedia>>,
    av_assets_imported: usize,
    report: Vec<String>,
    slide_no: Option<usize>,
    /// Общий счётчик попыток разбора объектов на документ.
    objects_processed: usize,
    /// Общий объём разобранного текста на документ (в байтах UTF-8).
    text_bytes_processed: usize,
    /// Общие счётчики таблиц, ячеек таблиц, диаграмм и точек диаграмм на документ.
    tables_processed: usize,
    table_cells_processed: usize,
    charts_processed: usize,
    chart_points_processed: usize,
    /// Общие счётчики разобранных сборок и шагов сборок на документ.
    builds_processed: usize,
    build_chunks_processed: usize,
    /// Общий счётчик комментариев на документ.
    comments_processed: usize,
    /// Не снимаемый кэш уже обработанных id объектов (защита от циклов и «ромбов»).
    processed_drawables: HashSet<u64>,
    /// Не снимаемый кэш уже обработанных id текстовых хранилищ.
    processed_storages: HashSet<u64>,
    /// Не снимаемый кэш уже разобранных моделей таблиц (`TST.TableModelArchive`).
    processed_table_models: HashSet<u64>,
    /// Не снимаемый кэш уже разобранных источников/сеток диаграмм.
    processed_chart_sources: HashSet<u64>,
    /// Не снимаемый кэш уже разобранных сборок объектов (`KN.BuildArchive`).
    processed_builds: HashSet<u64>,
    /// Кэши разрешённых цепочек стилей на документ.
    para_styles: HashMap<u64, ResolvedParaStyle>,
    char_styles: HashMap<u64, CharStyle>,
    list_styles: HashMap<u64, ResolvedListStyle>,
    shape_styles: HashMap<u64, ResolvedShapeStyle>,
    /// Запрет копирования любых картинок (включается на весь разбор темы и мастер-макетов).
    pub forbid_media_import: bool,
    /// Была ли пропущена хотя бы одна картинка при разборе темы/макетов.
    pub theme_media_skipped: bool,
    /// Был ли пропущен хотя бы один комментарий при разборе мастер-макетов.
    pub theme_comments_skipped: bool,
    /// Id бинарных ресурсов из шаблонов темы, чтобы они не просачивались через наследование стилей.
    theme_media_ids: HashSet<u64>,
    /// Не записывать в отчёт потерь предупреждения от неиспользуемых шаблонов темы.
    pub suppress_report: bool,
    /// Размер слайда текущей презентации (для оценки авто-размера текстовых блоков).
    pub slide_size: Size,
    /// Тема документа (для точного замера авто-размера текстовых блоков тем же шрифтом/кеглем).
    pub theme: mk_model::Theme,
}

impl<'a> Importer<'a> {
    fn new(archive: &'a KeynoteArchive) -> Self {
        Self {
            archive,
            media: MediaLibrary::default(),
            media_by_data_id: HashMap::new(),
            av_by_data_id: HashMap::new(),
            av_assets_imported: 0,
            report: Vec::new(),
            slide_no: None,
            objects_processed: 0,
            text_bytes_processed: 0,
            tables_processed: 0,
            table_cells_processed: 0,
            charts_processed: 0,
            chart_points_processed: 0,
            builds_processed: 0,
            build_chunks_processed: 0,
            comments_processed: 0,
            processed_drawables: HashSet::new(),
            processed_storages: HashSet::new(),
            processed_table_models: HashSet::new(),
            processed_chart_sources: HashSet::new(),
            processed_builds: HashSet::new(),
            para_styles: HashMap::new(),
            char_styles: HashMap::new(),
            list_styles: HashMap::new(),
            shape_styles: HashMap::new(),
            forbid_media_import: false,
            theme_media_skipped: false,
            theme_comments_skipped: false,
            theme_media_ids: HashSet::new(),
            suppress_report: false,
            slide_size: Size::new(1920.0, 1080.0),
            theme: mk_themes::default_theme(),
        }
    }

    pub fn skip(&mut self, what: &str) {
        if self.suppress_report {
            return;
        }
        let line = match self.slide_no {
            Some(n) => format!("Слайд {n}: {what}"),
            None => format!("Оформление: {what}"),
        };
        if !self.report.contains(&line) {
            self.report.push(line);
        }
    }

    /// Записать предупреждение уровня всего документа (без префикса «Слайд N» / «Оформление»).
    pub fn skip_document(&mut self, line: &str) {
        if !self.report.iter().any(|s| s == line) {
            self.report.push(line.to_string());
        }
    }

    /// Зарегистрировать разбор объекта `obj_id`: проверяет общий предел объектов документа
    /// и не снимаемый набор уже обработанных id (отсекает циклы и DAG-бомбы).
    pub fn claim_drawable(&mut self, obj_id: u64) -> bool {
        self.objects_processed = self.objects_processed.saturating_add(1);
        if self.objects_processed > MAX_DOC_OBJECTS {
            self.skip("превышен предел числа объектов документа — часть объектов не перенесена");
            return false;
        }
        if !self.processed_drawables.insert(obj_id) {
            self.skip("предел повторов: дублирующие ссылки на объекты пропущены");
            return false;
        }
        true
    }

    /// Зарегистрировать разбор текстового хранилища `storage_id` длиной `raw_len` байт.
    pub fn claim_storage(&mut self, storage_id: u64, raw_len: usize) -> bool {
        if !self.processed_storages.insert(storage_id) {
            self.skip("предел повторов: дублирующие ссылки на один текст пропущены");
            return false;
        }
        if self.text_bytes_processed.saturating_add(raw_len) > MAX_DOC_TEXT_BYTES {
            self.skip("превышен предел объёма текста документа — часть текста не перенесена");
            return false;
        }
        self.text_bytes_processed += raw_len;
        true
    }

    /// Зарегистрировать модель таблицы `model_id` (дедупликация и лимит таблиц на документ).
    pub fn claim_table_model(&mut self, model_id: u64) -> bool {
        if !self.processed_table_models.insert(model_id) {
            self.skip("предел повторов: дублирующие ссылки на одну таблицу пропущены");
            return false;
        }
        self.tables_processed = self.tables_processed.saturating_add(1);
        if self.tables_processed > MAX_DOC_TABLES {
            self.skip("превышен предел числа таблиц документа — часть таблиц не перенесена");
            return false;
        }
        true
    }

    /// Зарезервировать `cells` ячеек таблицы в общем бюджете документа.
    pub fn claim_table_cells(&mut self, cells: usize) -> bool {
        if self.table_cells_processed.saturating_add(cells) > MAX_DOC_TABLE_CELLS {
            self.skip("превышен предел числа ячеек таблиц документа — часть таблиц не перенесена");
            return false;
        }
        self.table_cells_processed += cells;
        true
    }

    /// Зарегистрировать диаграмму в общем лимите диаграмм на документ.
    pub fn claim_chart_slot(&mut self) -> bool {
        self.charts_processed = self.charts_processed.saturating_add(1);
        if self.charts_processed > MAX_DOC_CHARTS {
            self.skip("превышен предел числа диаграмм документа — часть диаграмм не перенесена");
            return false;
        }
        true
    }

    /// Дедупликация повторных ссылок на один источник/сетку диаграммы (`mediator` / `grid_id`).
    pub fn claim_chart_source(&mut self, source_id: u64) -> bool {
        if !self.processed_chart_sources.insert(source_id) {
            self.skip("предел повторов: дублирующие ссылки на одну сетку диаграммы пропущены");
            return false;
        }
        true
    }

    /// Зарезервировать `points` точек данных диаграмм в общем бюджете документа.
    pub fn claim_chart_points(&mut self, points: usize) -> bool {
        if self.chart_points_processed.saturating_add(points) > MAX_DOC_CHART_POINTS {
            self.skip("превышен предел числа точек диаграмм документа — часть диаграмм не перенесена");
            return false;
        }
        self.chart_points_processed += points;
        true
    }

    /// Зарегистрировать разбор сборки объекта `build_id` (дедупликация и лимит на документ).
    pub fn claim_build(&mut self, build_id: u64) -> bool {
        if !self.processed_builds.insert(build_id) {
            self.skip("предел повторов: дублирующие ссылки на одну анимацию пропущены");
            return false;
        }
        self.builds_processed = self.builds_processed.saturating_add(1);
        if self.builds_processed > MAX_DOC_BUILDS {
            self.skip("превышен предел числа анимаций документа — часть анимаций не перенесена");
            return false;
        }
        true
    }

    /// Зарегистрировать комментарий в общем лимите комментариев на документ.
    pub fn claim_comment_slot(&mut self) -> bool {
        self.comments_processed = self.comments_processed.saturating_add(1);
        if self.comments_processed > MAX_DOC_COMMENTS {
            self.skip("превышен предел числа комментариев документа — часть не перенесена");
            return false;
        }
        true
    }

    /// Зарегистрировать шаг порядка сборок (`BuildChunkArchive`) в общем бюджете документа.
    pub fn claim_build_chunk(&mut self) -> bool {
        self.build_chunks_processed = self.build_chunks_processed.saturating_add(1);
        if self.build_chunks_processed > MAX_DOC_BUILD_CHUNKS {
            self.skip("превышен предел числа шагов анимации документа — часть не перенесена");
            return false;
        }
        true
    }

    /// Отметить бинарный ресурс как принадлежащий теме/шаблону (не копировать в `MediaLibrary`).
    pub fn mark_theme_media(&mut self, data_id: Option<u64>) {
        self.theme_media_skipped = true;
        if let Some(id) = data_id {
            self.theme_media_ids.insert(id);
        }
    }

    pub fn para_style(&mut self, id: u64) -> ResolvedParaStyle {
        if let Some(s) = self.para_styles.get(&id) {
            return s.clone();
        }
        let s = resolve_paragraph_style(self.archive, id);
        self.para_styles.insert(id, s.clone());
        s
    }

    pub fn char_style(&mut self, id: u64) -> CharStyle {
        if let Some(s) = self.char_styles.get(&id) {
            return s.clone();
        }
        let s = resolve_char_style(self.archive, id);
        self.char_styles.insert(id, s.clone());
        s
    }

    pub fn list_style(&mut self, id: u64) -> ResolvedListStyle {
        if let Some(s) = self.list_styles.get(&id) {
            return s.clone();
        }
        let s = resolve_list_style(self.archive, id);
        self.list_styles.insert(id, s.clone());
        s
    }

    pub fn shape_style(&mut self, id: u64) -> ResolvedShapeStyle {
        if let Some(s) = self.shape_styles.get(&id) {
            return s.clone();
        }
        let archive = self.archive;
        let s = resolve_shape_style(archive, id, |did| self.media_from_data_id(did));
        self.shape_styles.insert(id, s.clone());
        s
    }

    /// Разрешить `TSP.DataReference.identifier` → картинка в `MediaLibrary`.
    pub fn media_from_data_id(&mut self, data_id: u64) -> Option<MediaId> {
        // При разборе темы/шаблонов не копируем никакие картинки (ресурсы Apple не переносим).
        if self.forbid_media_import {
            self.mark_theme_media(Some(data_id));
            return None;
        }
        // Картинки, встретившиеся в шаблонах/фонах темы, не протаскиваем и через наследование стилей.
        if self.theme_media_ids.contains(&data_id) {
            self.theme_media_skipped = true;
            return None;
        }
        if let Some(cached) = self.media_by_data_id.get(&data_id) {
            return cached.clone();
        }
        let id = match self.archive.data_by_id.get(&data_id) {
            None => {
                self.skip("картинка не найдена в Data/ архива");
                None
            }
            Some(asset) if asset.bytes.len() > MAX_IMAGE_BYTES => {
                self.skip("слишком большая картинка из Data/ пропущена");
                None
            }
            Some(asset) => match sniff_mime(&asset.bytes) {
                Some(mime) => {
                    let size = if mime == "image/svg+xml" {
                        None
                    } else {
                        image_pixel_size(&asset.bytes)
                    };
                    if let Some((w, h)) = size {
                        if (w as u64).saturating_mul(h as u64) > MAX_IMAGE_PIXELS {
                            self.skip("картинка со слишком большим разрешением пропущена");
                            self.media_by_data_id.insert(data_id, None);
                            return None;
                        }
                    }
                    let mid = MediaId::for_bytes(&asset.bytes);
                    Some(self.media.insert_prehashed(mid, Arc::clone(&asset.bytes), mime, size, None))
                }
                None => {
                    let ext = asset.file_name.rsplit('.').next().unwrap_or("?").to_uppercase();
                    self.skip(&format!("картинка в формате {ext} не перенесена"));
                    None
                }
            },
        };
        self.media_by_data_id.insert(data_id, id.clone());
        id
    }

    /// Разрешить `TSP.DataReference.identifier` → видео или аудио в `MediaLibrary` (без копирования байтов).
    pub fn av_media_from_data_id(
        &mut self,
        data_id: u64,
        force_audio: bool,
    ) -> Option<ImportedAvMedia> {
        if self.forbid_media_import {
            self.mark_theme_media(Some(data_id));
            return None;
        }
        if self.theme_media_ids.contains(&data_id) {
            self.theme_media_skipped = true;
            return None;
        }
        let key = (data_id, force_audio);
        if let Some(cached) = self.av_by_data_id.get(&key) {
            return cached.clone();
        }
        if self.av_assets_imported >= MAX_DOC_AV_ASSETS {
            self.skip("превышен предел числа видео- и аудиофайлов документа — часть не перенесена");
            self.av_by_data_id.insert(key, None);
            return None;
        }
        let res = match self.archive.data_by_id.get(&data_id) {
            None => {
                self.skip(if force_audio {
                    "файл аудио не найден в Data/ архива"
                } else {
                    "файл видео/аудио не найден в Data/ архива"
                });
                None
            }
            Some(asset) if asset.bytes.len() > MAX_AV_BYTES => {
                self.skip("слишком большой медиафайл из Data/ пропущен");
                None
            }
            Some(asset) => {
                let display = if !asset.display_name.is_empty() {
                    asset.display_name.clone()
                } else {
                    asset.file_name.clone()
                };
                let ext = asset
                    .file_name
                    .rsplit('.')
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                let probed: Option<(bool, &'static str, Option<(u32, u32)>, Option<u64>)> =
                    if force_audio {
                        if let Some(p) = probe_audio(&asset.bytes) {
                            Some((false, p.mime, None, p.duration_ms))
                        } else {
                            fallback_audio_mime(&ext).map(|m| (false, m, None, None))
                        }
                    } else if let Some(p) = probe_video(&asset.bytes) {
                        Some((true, p.mime, p.pixel_size, p.duration_ms))
                    } else if let Some(p) = probe_audio(&asset.bytes) {
                        Some((false, p.mime, None, p.duration_ms))
                    } else if let Some(m) = fallback_video_mime(&ext) {
                        Some((true, m, None, None))
                    } else {
                        fallback_audio_mime(&ext).map(|m| (false, m, None, None))
                    };
                match probed {
                    Some((is_video, mime, pixel_size, duration_ms)) => {
                        let mid = MediaId::for_bytes(&asset.bytes);
                        let is_new = !self.media.contains(&mid);
                        let media = self.media.insert_prehashed(
                            mid,
                            Arc::clone(&asset.bytes),
                            mime,
                            pixel_size,
                            duration_ms,
                        );
                        if is_new {
                            self.av_assets_imported += 1;
                        }
                        Some(ImportedAvMedia { media, is_video, duration_ms, file_name: display })
                    }
                    None => {
                        let label = if ext.is_empty() { "?".to_string() } else { ext.to_uppercase() };
                        let kind = if force_audio { "аудио" } else { "медиафайл" };
                        self.skip(&format!("{kind} в формате {label} не перенесено"));
                        None
                    }
                }
            }
        };
        self.av_by_data_id.insert(key, res.clone());
        res
    }
}

fn fallback_video_mime(ext: &str) -> Option<&'static str> {
    match ext {
        "mp4" => Some("video/mp4"),
        "mov" => Some("video/quicktime"),
        "m4v" => Some("video/x-m4v"),
        _ => None,
    }
}

fn fallback_audio_mime(ext: &str) -> Option<&'static str> {
    match ext {
        "m4a" => Some("audio/mp4"),
        "mp3" => Some("audio/mpeg"),
        "wav" => Some("audio/wav"),
        "aac" => Some("audio/aac"),
        "aif" | "aiff" => Some("audio/aiff"),
        _ => None,
    }
}

/// Размер картинки, каким его показывает окно (JPEG — с EXIF-поворотом), как при вставке.
fn image_pixel_size(bytes: &[u8]) -> Option<(u32, u32)> {
    mk_model::sniff_mime(bytes).and_then(|mime| mk_model::picture_pixel_size(bytes, mime)).or_else(|| {
        image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?.into_dimensions().ok()
    })
}

/// Основная точка разбора распакованного архива Keynote.
pub(crate) fn import_archive(
    archive: &KeynoteArchive,
    title_fallback: Option<String>,
) -> Result<(Document, ImportReport), InteropError> {
    let doc_obj = archive
        .first_of_type(KN_DOCUMENT)
        .ok_or_else(|| InteropError::BadFile("в файле нет KN.DocumentArchive".into()))?;
    let show_id = doc_obj
        .msg
        .ref_id(2)
        .ok_or_else(|| InteropError::BadFile("в документе Keynote нет ссылки на ShowArchive".into()))?;
    let show_obj = archive
        .get(show_id)
        .or_else(|| archive.first_of_type(KN_SHOW))
        .ok_or_else(|| InteropError::BadFile("в файле нет KN.ShowArchive".into()))?;

    let mut imp = Importer::new(archive);
    if archive.was_encrypted {
        imp.skip_document("Пароль не перенесён: документ открыт без защиты. Задайте пароль заново (Файл › Задать пароль)");
    }
    for note in &archive.skipped_notes {
        imp.skip_document(note);
    }

    // Размер слайда (`ShowArchive.size`, поле 4).
    let slide_size = show_obj
        .msg
        .msg(4)
        .and_then(|s| parse_size(&s))
        .unwrap_or(Size::new(1920.0, 1080.0));
    imp.slide_size = slide_size;

    // Настройки показа (`ShowArchive`: поля 8, 15, 16, 18).
    let mut show = ShowSettings::default();
    show.loop_show = show_obj.msg.bool(8).unwrap_or(false);
    show.autoplay_on_open = show_obj.msg.bool(18).unwrap_or(false);
    if show_obj.msg.bool(15).unwrap_or(false) {
        if let Some(sec) = show_obj.msg.f64(16).filter(|s| s.is_finite() && *s > 0.0) {
            show.restart_after_idle_s = Some(sec.min(u32::MAX as f64).round() as u32);
        }
    }

    // Неподдержанные медиа-дорожки презентации (только если реально заполнены).
    if let Some(rec_id) = show_obj.msg.ref_id(7) {
        if let Some(rec) = archive.get(rec_id) {
            let has_rec = !rec.msg.repeated_ref_ids(1).is_empty()
                || rec.msg.ref_id(2).is_some()
                || rec.msg.f64(3).is_some_and(|d| d > 0.0);
            if has_rec {
                imp.skip("запись показа докладчика не перенесена");
            }
        }
    }

    // Тема и мастер-макеты из `KN.ThemeArchive` (или масштабированная тема по умолчанию).
    let (theme, template_id_to_layout) =
        super::theme::import_theme_and_layouts(&mut imp, &show_obj.msg, slide_size);
    imp.theme = theme.clone();

    // Саундтрек презентации (`KN.ShowArchive.soundtrack`, после разбора темы).
    show.soundtrack = super::media::import_soundtrack(&mut imp, &show_obj.msg);

    // Свёрнутые группы слайдов в навигаторе (`KN.UIStateArchive`, тип 3, поле 19 `collapsed_slide_nodes`).
    let mut collapsed_nodes: HashSet<u64> = HashSet::new();
    for obj in archive.objects.values() {
        if obj.msg_type == KN_UI_STATE {
            for id in obj.msg.repeated_ref_ids(19) {
                collapsed_nodes.insert(id);
            }
        }
    }

    // Порядок слайдов из `ShowArchive.slideTree` (поле 3), обход циклом без рекурсии.
    let (node_ids, truncated_slides) = collect_slide_nodes(archive, &show_obj.msg);
    if truncated_slides {
        imp.skip("превышен предел числа слайдов — остальные слайды не перенесены");
    }
    let mut slides: Vec<Slide> = Vec::with_capacity(node_ids.len());
    let mut prev_indent: u8 = 0;

    for (idx, (node_id, tree_depth)) in node_ids.into_iter().enumerate() {
        imp.slide_no = Some(idx + 1);
        let Some(node_obj) = archive.get(node_id) else {
            imp.skip("узел слайда не найден в архиве");
            continue;
        };

        let mut slide = Slide::new(LayoutId::from("blank"));
        slide.skipped = node_obj.msg.bool(4).unwrap_or(false);
        slide.collapsed = collapsed_nodes.contains(&node_id);
        let slide_number_visible = node_obj.msg.bool(18).unwrap_or(false);

        // Глубина в навигаторе: явное поле `depth` (по умолчанию 1 → отступ 0)
        // или глубина дерева `children`.
        let raw_depth = node_obj.msg.u32(21).map(|d| d.saturating_sub(1)).unwrap_or(tree_depth);
        let max_allowed = if slides.is_empty() {
            0
        } else {
            prev_indent.saturating_add(1).min(MAX_SLIDE_INDENT)
        };
        slide.indent = (raw_depth.min(MAX_SLIDE_INDENT as u32) as u8).min(max_allowed);
        prev_indent = slide.indent;

        if let Some(slide_id) = node_obj.msg.ref_id(2) {
            if let Some(slide_obj) = archive.get(slide_id) {
                let (notes_plain, notes_body) = read_slide_notes(&mut imp, &slide_obj.msg);
                slide.notes = notes_plain;
                slide.notes_body = notes_body;

                // Объекты слайда в порядке слоёв (снизу вверх).
                let ordered_ids = collect_slide_drawables(&slide_obj.msg, slide_number_visible);
                let mut id_map: HashMap<u64, ObjectId> = HashMap::new();
                let mut connections: Vec<(ObjectId, u64, u64)> = Vec::new();
                for (oi, oid) in ordered_ids.into_iter().enumerate() {
                    if oi >= MAX_SLIDE_OBJECTS {
                        imp.skip("превышен предел числа объектов на слайде — часть не перенесена");
                        break;
                    }
                    if let Some(so) = import_drawable(
                        &mut imp,
                        oid,
                        (0.0, 0.0),
                        slide_number_visible,
                        0,
                        &mut id_map,
                        &mut connections,
                        Some(&mut slide.comments),
                    ) {
                        slide.objects.push(so);
                    }
                }
                // Макет слайда: по `template_slide` (поле 17) из импортированных шаблонов,
                // затем по имени шаблона, и в крайнем случае по заполнителям.
                slide.layout = slide_obj
                    .msg
                    .ref_id(17)
                    .and_then(|tid| template_id_to_layout.get(&tid).cloned())
                    .unwrap_or_else(|| resolve_slide_layout(archive, &slide_obj.msg, &theme, &slide.objects));

                // Свой фон слайда (`KN.SlideArchive.style` → `KN.SlideStyleArchive`).
                if let Some(bg) = super::theme::parse_slide_background(&mut imp, &slide_obj.msg) {
                    let layout_bg = theme
                        .layout(&slide.layout)
                        .and_then(|l| l.background.as_ref())
                        .unwrap_or(&theme.background);
                    if &bg != layout_bg {
                        slide.background = Some(bg);
                    }
                }

                // Привязать соединительные линии к перенесённым объектам (перенося сдвиги из `offsets`).
                for (line_id, from_kn, to_kn) in connections {
                    if let (Some(a), Some(b)) = (id_map.get(&from_kn), id_map.get(&to_kn)) {
                        if a != b && *a != line_id && *b != line_id {
                            if let Some(obj) = find_slide_object_mut(&mut slide.objects, &line_id) {
                                if let ObjectContent::Shape(sh) = &mut obj.content {
                                    if matches!(sh.geometry, mk_model::ShapeGeometry::Line { .. }) {
                                        sh.set_connection(Some(LineConnection::new(
                                            a.clone(),
                                            b.clone(),
                                        )));
                                    }
                                }
                            }
                        }
                    }
                }

                // Анимации объектов (сборки) и переход слайда: и в Keynote, и у нас он
                // у слайда, с которого уходим, — переносится как есть.
                slide.builds = super::animation::import_slide_builds(
                    &mut imp,
                    &slide_obj.msg,
                    &id_map,
                    &mut slide.objects,
                );
                slide.transition = super::animation::parse_slide_transition(&mut imp, &slide_obj.msg);
                slide.guides = super::guides::read_slide_guides(archive, &slide_obj.msg);
            } else {
                imp.skip("данные слайда не найдены в архиве");
            }
        }

        slides.push(slide);
    }

    // Свёрнутым может быть только слайд, под которым есть хотя бы один дочерний слайд.
    for i in 0..slides.len() {
        if slides[i].collapsed {
            let has_child = slides.get(i + 1).is_some_and(|next| next.indent > slides[i].indent);
            if !has_child {
                slides[i].collapsed = false;
            }
        }
    }

    let slides: Vec<Arc<Slide>> = slides.into_iter().map(Arc::new).collect();

    let title = title_fallback
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| "Без названия".into());

    let mut view = ViewSettings::default();
    super::guides::apply_guides_view(archive, &mut view);

    let presentation = Presentation {
        title,
        slide_size,
        theme: Arc::new(theme),
        slides,
        show,
        view,
        comment_colors: Default::default(),
        recording: None,
        formula_moment: Default::default(), stock_quotes: Default::default(),
        locale: Default::default(),
    };
    let report = ImportReport { slide_count: presentation.slides.len() as u32, skipped: imp.report };
    Ok((Document { presentation, media: imp.media }, report))
}

/// Собрать уникальные ссылки видимых объектов слайда в порядке Z-слоёв (снизу вверх).
fn collect_slide_drawables(
    slide_msg: &super::wire::ProtoMsg,
    slide_number_visible: bool,
) -> Vec<u64> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for id in slide_msg.repeated_ref_ids(42) {
        if seen.insert(id) {
            out.push(id);
        }
    }
    for id in slide_msg.repeated_ref_ids(7) {
        if seen.insert(id) {
            out.push(id);
        }
    }
    if out.is_empty() {
        // Запасной путь для минимальных/старых слайдов без drawables_z_order и owned_drawables.
        for field in [5, 6, 30] {
            if let Some(id) = slide_msg.ref_id(field) {
                if seen.insert(id) {
                    out.push(id);
                }
            }
        }
    }
    if slide_number_visible {
        if let Some(id) = slide_msg.ref_id(20) {
            if seen.insert(id) {
                out.push(id);
            }
        }
    }
    out
}

/// Собрать все узлы слайдов (`KN.SlideNodeArchive`) в порядке показа с глубиной вложенности.
/// Возвращает `(узлы, был_ли_обрезан_пределом)`.
fn collect_slide_nodes(
    archive: &KeynoteArchive,
    show_msg: &super::wire::ProtoMsg,
) -> (Vec<(u64, u32)>, bool) {
    let mut out = Vec::new();
    let mut visited = HashSet::new();
    let mut truncated = false;

    if let Some(tree) = show_msg.msg(3) {
        let direct = tree.repeated_ref_ids(2);
        if !direct.is_empty() {
            walk_slide_nodes_iter(archive, &direct, 0, &mut visited, &mut out, &mut truncated);
            return (out, truncated);
        }
        if let Some(root_id) = tree.ref_id(1) {
            if let Some(root) = archive.get(root_id) {
                if root.msg.ref_id(2).is_some() {
                    walk_slide_nodes_iter(
                        archive,
                        &[root_id],
                        0,
                        &mut visited,
                        &mut out,
                        &mut truncated,
                    );
                } else {
                    let children = root.msg.repeated_ref_ids(1);
                    walk_slide_nodes_iter(
                        archive,
                        &children,
                        0,
                        &mut visited,
                        &mut out,
                        &mut truncated,
                    );
                }
            }
        }
    }
    (out, truncated)
}

/// Нерекурсивный обход дерева `KN.SlideNodeArchive` со своим стеком (без риска переполнения стека).
fn walk_slide_nodes_iter(
    archive: &KeynoteArchive,
    roots: &[u64],
    initial_depth: u32,
    visited: &mut HashSet<u64>,
    out: &mut Vec<(u64, u32)>,
    truncated: &mut bool,
) {
    let mut stack: Vec<(u64, u32)> = Vec::with_capacity(roots.len());
    for &id in roots.iter().rev() {
        stack.push((id, initial_depth));
    }

    while let Some((node_id, depth)) = stack.pop() {
        if out.len() >= MAX_SLIDES || visited.len() >= MAX_SLIDE_TREE_NODES {
            *truncated = true;
            break;
        }
        if !visited.insert(node_id) {
            continue;
        }
        let Some(node) = archive.get(node_id) else {
            out.push((node_id, depth));
            continue;
        };
        if node.msg.ref_id(2).is_some() {
            out.push((node_id, depth));
        }
        let children = node.msg.repeated_ref_ids(1);
        let next_depth = depth.saturating_add(1);
        for child in children.into_iter().rev() {
            if !visited.contains(&child) {
                stack.push((child, next_depth));
            }
        }
    }
}

/// Заметки докладчика: `SlideArchive.note (27)` → `KN.NoteArchive.containedStorage (1)` → `TSWP.StorageArchive`.
/// Возвращает простой текст и (если в заметках задано оформление вроде кегля/шрифта/начертания)
/// форматированный `TextBody`, как при импорте PPTX.
fn read_slide_notes(
    imp: &mut Importer<'_>,
    slide_msg: &super::wire::ProtoMsg,
) -> (String, Option<TextBody>) {
    let Some(note_id) = slide_msg.ref_id(27) else { return (String::new(), None) };
    let Some(note_obj) = imp.archive.get(note_id) else { return (String::new(), None) };
    let Some(storage_id) = note_obj.msg.ref_id(1) else { return (String::new(), None) };
    let Some(storage_obj) = imp.archive.get(storage_id) else { return (String::new(), None) };
    if storage_obj.msg_type != TSWP_STORAGE && storage_obj.msg_type != TSWP_STORAGE_ALT {
        return (String::new(), None);
    }

    let props = ShapeTextProps::default();
    let Some(tc) = read_text_content(imp, storage_id, TextRole::Label, &props) else {
        return (String::new(), None);
    };
    let plain = tc.body.text().trim_end_matches('\n').to_string();
    if plain.is_empty() {
        return (plain, None);
    }

    let mut styled = false;
    let mut paragraphs: Vec<Paragraph> = tc
        .body
        .paragraphs
        .into_iter()
        .map(|p| {
            let runs: Vec<TextRun> = p
                .runs
                .into_iter()
                .map(|r| {
                    let cs = CharStyle {
                        font_family: r.style.font_family,
                        font_size: r.style.font_size,
                        bold: r.style.bold.filter(|&b| b),
                        italic: r.style.italic.filter(|&i| i),
                        underline: r.style.underline.filter(|&u| u),
                        strikethrough: r.style.strikethrough.filter(|&s| s),
                        color: r.style.color,
                        ..Default::default()
                    };
                    if cs != CharStyle::default() {
                        styled = true;
                    }
                    TextRun { text: r.text, style: cs, char_style_name: None }
                })
                .collect();
            Paragraph { runs, style: ParagraphStyle::default(), level: 0 }
        })
        .collect();

    while paragraphs.last().is_some_and(|p| p.text().trim().is_empty()) && paragraphs.len() > 1 {
        paragraphs.pop();
    }

    let body = styled.then_some(TextBody { paragraphs });
    (plain, body)
}

/// Подобрать макет слайда по имени `KN.SlideArchive.template_slide` (поле 17)
/// или по присутствующим на слайде заполнителям.
fn resolve_slide_layout(
    archive: &KeynoteArchive,
    slide_msg: &super::wire::ProtoMsg,
    theme: &mk_model::Theme,
    objects: &[mk_model::SlideObject],
) -> LayoutId {
    let norm = |s: &str| {
        s.replace('\u{00a0}', " ")
            .replace(['–', '—'], "-")
            .trim()
            .to_lowercase()
    };

    if let Some(tmpl_name) = slide_msg
        .ref_id(17)
        .and_then(|tid| archive.get(tid))
        .and_then(|t| t.msg.str(10))
        .filter(|s| !s.trim().is_empty())
    {
        let key = norm(tmpl_name);
        // 1) Точное совпадение с именем макета нашей темы (все 17 русских макетов Keynote).
        if let Some(found) = theme.layouts.iter().find(|l| norm(&l.name) == key) {
            return found.id.clone();
        }
        // 2) Английские имена стандартных макетов Keynote.
        let mapped = match key.as_str() {
            "title" | "title & subtitle" | "title - center" | "title - top" => Some("title"),
            "title & photo" => Some("title-photo"),
            "title & photo alt" => Some("title-photo-alt"),
            "title & bullets" | "title & body" => Some("title-body"),
            "bullets" => Some("bullets"),
            "title, bullets & photo" => Some("title-bullets-photo"),
            "section" => Some("section"),
            "title only" => Some("title-only"),
            "agenda" => Some("agenda"),
            "statement" => Some("statement"),
            "big fact" => Some("big-fact"),
            "quote" => Some("quote"),
            "photo - 3 up" | "3 photos" => Some("photo-3up"),
            "photo" => Some("photo"),
            "blank" => Some("blank"),
            _ => None,
        };
        if let Some(id) = mapped {
            if theme.layouts.iter().any(|l| l.id.0 == id) {
                return LayoutId::from(id);
            }
        }
    }

    // Запасной вывод по заполнителям слайда, если макет не опознан по имени.
    let has_title = objects.iter().any(|o| o.placeholder == Some(mk_model::PlaceholderKind::Title));
    let has_body = objects.iter().any(|o| {
        matches!(
            o.placeholder,
            Some(mk_model::PlaceholderKind::Body | mk_model::PlaceholderKind::Subtitle)
        )
    });
    match (has_title, has_body) {
        (true, true) => LayoutId::from("title-body"),
        (true, false) => LayoutId::from("title-only"),
        (false, true) => LayoutId::from("bullets"),
        (false, false) => LayoutId::from("blank"),
    }
}

fn find_slide_object_mut<'a>(
    objects: &'a mut [mk_model::SlideObject],
    id: &ObjectId,
) -> Option<&'a mut mk_model::SlideObject> {
    for obj in objects {
        if &obj.id == id {
            return Some(obj);
        }
        if let ObjectContent::Group(g) = &mut obj.content {
            if let Some(found) = find_slide_object_mut(&mut g.objects, id) {
                return Some(found);
            }
        }
    }
    None
}
