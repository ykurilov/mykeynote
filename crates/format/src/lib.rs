//! Файл презентации `.mykey`: ZIP-контейнер.
//!
//! ```text
//! mimetype            application/x-mykeynote (первым, без сжатия)
//! manifest.json       формат, версия схемы, список медиа
//! presentation.json   mk_model::Presentation
//! media/<sha256>.<ext>
//! ```
//!
//! Файл с паролем — тот же ZIP, внутри которого вместо содержимого лежит
//! зашифрованный обычный .mykey (см. [`protection`]).
//!
//! Пакет ([`FileKind::Package`]) — папка `.mykey` с теми же частями файлами.
use std::io::{Read, Seek, Write};
use std::path::Path;

use mk_model::*;
use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

pub const FILE_EXTENSION: &str = "mykey";
pub const MIME_TYPE: &str = "application/x-mykeynote";
pub use mk_model::SCHEMA_VERSION;

mod protection;
mod sideways_photos;
pub use protection::Protection;
use zeroize::Zeroizing;

#[derive(Debug, thiserror::Error)]
pub enum FormatError {
    #[error("это не файл MyKeynote: {0}")]
    NotAPresentation(String),
    #[error("файл создан более новой версией MyKeynote (схема {found}, поддерживается до {supported})")]
    NewerVersion { found: u32, supported: u32 },
    #[error("в файле нет медиафайла {0}")]
    MissingMedia(MediaId),
    #[error("ошибка чтения или записи: {0}")]
    Io(#[from] std::io::Error),
    #[error("ошибка в данных презентации: {0}")]
    Json(#[from] serde_json::Error),
    #[error("презентация защищена паролем")]
    PasswordRequired { hint: Option<String> },
    #[error("неверный пароль")]
    WrongPassword { hint: Option<String> },
    #[error("файл повреждён: {0}")]
    Corrupted(String),
    #[error("пароль не может быть пустым")]
    EmptyPassword,
}

/// Что видно о файле без пароля.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileInfo {
    pub encrypted: bool,
    pub hint: Option<String>,
    pub keychain_id: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    format: String,
    schema_version: u32,
    /// Версия приложения, записавшего файл (для диагностики).
    generator: String,
    media: Vec<MediaInfo>,
}

const FORMAT_NAME: &str = "mykeynote";

fn media_path(info: &MediaInfo) -> String {
    format!("media/{}.{}", info.id, extension_for_mime(&info.mime))
}

/// Как лежит презентация на диске (Файл › Дополнения › Изменить тип файла).
/// `SingleFile` — один ZIP-файл; `Package` — папка с теми же частями внутри,
/// Finder показывает её одним файлом.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FileKind {
    #[default]
    SingleFile,
    Package,
}

/// Тип презентации по тому, что лежит по пути: папка — пакет, иначе один файл.
/// Ничего нет — `None`.
pub fn file_kind_of(path: &Path) -> Option<FileKind> {
    let meta = std::fs::metadata(path).ok()?;
    Some(if meta.is_dir() { FileKind::Package } else { FileKind::SingleFile })
}

/// Куда пишутся части презентации: в ZIP или в папку пакета.
trait Sink {
    fn put(&mut self, name: &str, bytes: &[u8], compress: bool) -> Result<(), FormatError>;
}

struct ZipSink<W: Write + Seek>(ZipWriter<W>);

impl<W: Write + Seek> Sink for ZipSink<W> {
    fn put(&mut self, name: &str, bytes: &[u8], compress: bool) -> Result<(), FormatError> {
        let method = if compress { CompressionMethod::Deflated } else { CompressionMethod::Stored };
        self.0.start_file(name, SimpleFileOptions::default().compression_method(method)).map_err(zip_err)?;
        self.0.write_all(bytes)?;
        Ok(())
    }
}

struct DirSink<'a>(&'a Path);

impl Sink for DirSink<'_> {
    fn put(&mut self, name: &str, bytes: &[u8], _compress: bool) -> Result<(), FormatError> {
        let path = self.0.join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    }
}

/// Части обычной презентации. Сохраняются только медиафайлы, на которые есть ссылки.
fn write_parts(doc: &Document, sink: &mut dyn Sink) -> Result<(), FormatError> {
    let referenced = doc.referenced_media();
    let media: Vec<&MediaEntry> = doc.media.iter().filter(|m| referenced.contains(&m.info.id)).collect();
    let manifest = Manifest {
        format: FORMAT_NAME.into(),
        schema_version: SCHEMA_VERSION,
        generator: format!("MyKeynote {}", env!("CARGO_PKG_VERSION")),
        media: media.iter().map(|m| m.info.for_storage()).collect(),
    };
    sink.put("mimetype", MIME_TYPE.as_bytes(), false)?;
    sink.put("manifest.json", serde_json::to_string_pretty(&manifest)?.as_bytes(), true)?;
    sink.put("presentation.json", serde_json::to_string_pretty(&doc.presentation)?.as_bytes(), true)?;
    for m in media {
        // Картинки уже сжаты — кладём как есть, так быстрее
        sink.put(&media_path(&m.info), &m.bytes, m.info.mime == "image/svg+xml")?;
    }
    Ok(())
}

/// Части презентации с паролем: внутри зашифрован обычный .mykey.
fn write_sealed_parts(doc: &Document, protection: &Protection, sink: &mut dyn Sink) -> Result<(), FormatError> {
    let mut plain = std::io::Cursor::new(Vec::new());
    write_document(doc, &mut plain)?;
    let plain = Zeroizing::new(plain.into_inner());
    let (header, sealed) = protection::seal(&plain, protection)?;
    sink.put("mimetype", MIME_TYPE.as_bytes(), false)?;
    sink.put(protection::HEADER_ENTRY, &header, false)?;
    sink.put(protection::PAYLOAD_ENTRY, &sealed, false)?;
    Ok(())
}

fn write_parts_protected(doc: &Document, protection: Option<&Protection>, sink: &mut dyn Sink) -> Result<(), FormatError> {
    match protection {
        Some(protection) => write_sealed_parts(doc, protection, sink),
        None => write_parts(doc, sink),
    }
}

/// Записать документ. Сохраняются только медиафайлы, на которые есть ссылки.
pub fn write_document<W: Write + Seek>(doc: &Document, w: W) -> Result<(), FormatError> {
    write_document_protected(doc, w, None)
}

/// Записать документ; с `protection` — зашифрованным.
pub fn write_document_protected<W: Write + Seek>(doc: &Document, w: W, protection: Option<&Protection>) -> Result<(), FormatError> {
    let mut sink = ZipSink(ZipWriter::new(w));
    write_parts_protected(doc, protection, &mut sink)?;
    sink.0.finish().map_err(zip_err)?;
    Ok(())
}

/// Откуда читаются части презентации: из ZIP или из папки пакета.
trait Source {
    fn has(&mut self, name: &str) -> bool;
    fn read(&mut self, name: &str) -> Result<Vec<u8>, FormatError>;
}

impl<R: Read + Seek> Source for ZipArchive<R> {
    fn has(&mut self, name: &str) -> bool {
        self.index_for_name(name).is_some()
    }
    fn read(&mut self, name: &str) -> Result<Vec<u8>, FormatError> {
        read_entry(self, name)
    }
}

struct DirSource(std::path::PathBuf);

impl DirSource {
    /// Путь части внутри пакета. Имя из манифеста не выводит наружу ни через
    /// «..», ни через ссылку на чужую папку.
    fn part(&self, name: &str) -> Option<std::path::PathBuf> {
        let relative = Path::new(name);
        if !relative.components().all(|c| matches!(c, std::path::Component::Normal(_))) {
            return None;
        }
        let path = self.0.join(relative);
        let real = path.canonicalize().ok()?;
        (real.starts_with(self.0.canonicalize().ok()?) && real.is_file()).then_some(real)
    }
}

impl Source for DirSource {
    fn has(&mut self, name: &str) -> bool {
        self.part(name).is_some()
    }
    fn read(&mut self, name: &str) -> Result<Vec<u8>, FormatError> {
        let path = self.part(name).ok_or_else(|| FormatError::Io(std::io::Error::new(std::io::ErrorKind::NotFound, format!("{name}: нет в пакете"))))?;
        Ok(std::fs::read(path)?)
    }
}

fn check_mimetype(source: &mut dyn Source) -> Result<(), FormatError> {
    let mimetype = source.read("mimetype").map_err(|_| FormatError::NotAPresentation("нет mimetype".into()))?;
    if mimetype != MIME_TYPE.as_bytes() {
        return Err(FormatError::NotAPresentation("чужой mimetype".into()));
    }
    Ok(())
}

/// Открыть презентацию по пути: папку — как пакет, файл — как ZIP.
fn open_path(path: &Path) -> Result<Box<dyn Source>, FormatError> {
    let meta = match std::fs::metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && recover_replaced(path) => std::fs::metadata(path)?,
        other => other?,
    };
    if meta.is_dir() {
        let mut dir = DirSource(path.to_path_buf());
        check_mimetype(&mut dir)?;
        return Ok(Box::new(dir));
    }
    Ok(Box::new(open_zip(std::io::BufReader::new(std::fs::File::open(path)?))?))
}

fn inspect_source(source: &mut dyn Source) -> Result<FileInfo, FormatError> {
    if !source.has(protection::HEADER_ENTRY) {
        return Ok(FileInfo { encrypted: false, hint: None, keychain_id: None });
    }
    let header = protection::parse_header(&source.read(protection::HEADER_ENTRY)?)?;
    Ok(FileInfo { encrypted: true, hint: header.hint, keychain_id: Some(header.keychain_id) })
}

/// Узнать, зашифрован ли файл, и подсказку к паролю.
pub fn inspect<R: Read + Seek>(r: R) -> Result<FileInfo, FormatError> {
    inspect_source(&mut open_zip(r)?)
}

/// То же для файла или пакета на диске.
pub fn inspect_path(path: &Path) -> Result<FileInfo, FormatError> {
    inspect_source(open_path(path)?.as_mut())
}

fn read_source_with_password(source: &mut dyn Source, password: Option<&str>) -> Result<(Document, Option<Protection>), FormatError> {
    if !source.has(protection::HEADER_ENTRY) {
        return Ok((read_plain(source)?, None));
    }
    let header = source.read(protection::HEADER_ENTRY)?;
    let Some(password) = password.filter(|p| !p.is_empty()) else {
        return Err(FormatError::PasswordRequired { hint: protection::parse_header(&header)?.hint });
    };
    let sealed = source.read(protection::PAYLOAD_ENTRY).map_err(|_| FormatError::Corrupted("нет содержимого".into()))?;
    let (plain, protection) = protection::open(&header, &sealed, password)?;
    let mut inner = open_zip(std::io::Cursor::new(plain.as_slice())).map_err(|_| FormatError::Corrupted("содержимое повреждено".into()))?;
    if inner.index_for_name(protection::HEADER_ENTRY).is_some() {
        return Err(FormatError::Corrupted("вложенное шифрование".into()));
    }
    Ok((read_plain(&mut inner)?, Some(protection)))
}

/// Прочитать документ, при необходимости с паролем. Пароль к обычному
/// файлу не мешает. Вторым значением — защита файла (для пересохранения).
pub fn read_document_with_password<R: Read + Seek>(r: R, password: Option<&str>) -> Result<(Document, Option<Protection>), FormatError> {
    read_source_with_password(&mut open_zip(r)?, password)
}

/// Прочитать обычный файл. Зашифрованный — ошибка [`FormatError::PasswordRequired`].
pub fn read_document<R: Read + Seek>(r: R) -> Result<Document, FormatError> {
    read_document_with_password(r, None).map(|(doc, _)| doc)
}

fn open_zip<R: Read + Seek>(r: R) -> Result<ZipArchive<R>, FormatError> {
    let mut zip = ZipArchive::new(r).map_err(|e| FormatError::NotAPresentation(e.to_string()))?;
    check_mimetype(&mut zip)?;
    Ok(zip)
}

fn read_plain(source: &mut dyn Source) -> Result<Document, FormatError> {
    let manifest: Manifest = serde_json::from_slice(&source.read("manifest.json")?)?;
    if manifest.format != FORMAT_NAME {
        return Err(FormatError::NotAPresentation(format!("формат {}", manifest.format)));
    }
    if manifest.schema_version > SCHEMA_VERSION {
        return Err(FormatError::NewerVersion { found: manifest.schema_version, supported: SCHEMA_VERSION });
    }
    let json: serde_json::Value = serde_json::from_slice(&source.read("presentation.json")?)?;
    let mut presentation: Presentation = serde_json::from_value(migrate(json, manifest.schema_version))?;
    // До версии 7 заполнители хранили копию подсказки макета вместо пустого текста.
    if manifest.schema_version < 7 {
        presentation.clear_layout_prompt_copies();
    }
    // Файлы до «Стилей абзацев»: стили собираются из стилей ролей, вид текста прежний.
    if presentation.theme.paragraph_styles.is_empty() {
        std::sync::Arc::make_mut(&mut presentation.theme).ensure_paragraph_styles();
    }

    let mut media = MediaLibrary::default();
    let mut sideways = std::collections::HashSet::new();
    for info in manifest.media {
        let bytes = source.read(&media_path(&info)).map_err(|_| FormatError::MissingMedia(info.id.clone()))?;
        let upright = sideways_photos::upright_size(&bytes, &info.mime, info.pixel_size);
        if let (Some(_), Some(stored)) = (upright, info.pixel_size) {
            sideways.insert((info.id.clone(), stored));
        }
        let id = media.insert_with_duration(bytes, &info.mime, upright.or(info.pixel_size), info.duration_ms);
        if id != info.id {
            return Err(FormatError::NotAPresentation(format!("медиафайл {} повреждён", info.id)));
        }
    }
    sideways_photos::straighten_frames(&mut presentation, &sideways);
    // Встроенные картинки тем есть в программе: файл может на них ссылаться, не храня их.
    let mut doc = Document { presentation, media };
    mk_themes::add_builtin_media_for(&mut doc);
    if let Some(missing) = doc.referenced_media().into_iter().find(|m| !doc.media.contains(m)) {
        return Err(FormatError::MissingMedia(missing));
    }
    Ok(doc)
}

/// Привести JSON старой схемы к текущей.
fn migrate(mut json: serde_json::Value, from: u32) -> serde_json::Value {
    show_hidden_table_parts(&mut json);
    if from < 2 {
        migrate_legacy_media_start(&mut json);
    }
    if from < 3 {
        move_transitions_to_outgoing_slides(&mut json);
    }
    if from < 5 {
        flip_legacy_image_temp_and_tint(&mut json);
    }
    if from < 6 {
        lock_legacy_image_aspect(&mut json);
    }
    json
}

/// До схемы 6 холст тянул картинку пропорционально всегда, а флажок «Сохранять пропорции» ставился
/// картинкам при вставке не во всех версиях. Картинкам старых файлов ставим флажок: тянутся как прежде.
fn lock_legacy_image_aspect(root: &mut serde_json::Value) {
    use serde_json::Value;

    fn walk(objects: &mut [Value]) {
        for obj in objects.iter_mut().filter_map(Value::as_object_mut) {
            match obj.get("content").and_then(|c| c.get("type")).and_then(Value::as_str) {
                Some("image") => {
                    obj.insert("lockAspect".into(), Value::Bool(true));
                }
                Some("group") => {
                    if let Some(Value::Array(children)) = obj.get_mut("content").and_then(|c| c.get_mut("objects")) {
                        walk(children);
                    }
                }
                _ => {}
            }
        }
    }

    if let Some(layouts) = root.pointer_mut("/theme/layouts").and_then(Value::as_array_mut) {
        for layout in layouts.iter_mut().filter_map(Value::as_object_mut) {
            for key in ["objects", "hiddenPlaceholders"] {
                if let Some(Value::Array(objs)) = layout.get_mut(key) {
                    walk(objs);
                }
            }
        }
    }
    if let Some(slides) = root.get_mut("slides").and_then(Value::as_array_mut) {
        for slide in slides.iter_mut().filter_map(Value::as_object_mut) {
            if let Some(Value::Array(objs)) = slide.get_mut("objects") {
                walk(objs);
            }
        }
    }
}

/// До схемы 5 в `ImageAdjustments` знаки `temperature` и `tint` были обратными к Keynote 14.5
/// (+ теплее / + пурпурнее). При открытии файла версии < 5 обращаем оба знака, чтобы
/// видимый цвет картинок у пользователя остался прежним.
fn flip_legacy_image_temp_and_tint(root: &mut serde_json::Value) {
    use serde_json::Value;

    fn walk(objects: &mut [Value]) {
        for obj in objects.iter_mut() {
            let Some(content) = obj.get_mut("content").and_then(Value::as_object_mut) else { continue };
            match content.get("type").and_then(Value::as_str) {
                Some("image") => {
                    if let Some(adj) = content.get_mut("adjustments").and_then(Value::as_object_mut) {
                        for key in ["temperature", "tint"] {
                            if let Some(v) = adj.get(key).and_then(Value::as_f64) {
                                if v != 0.0 && v.is_finite() {
                                    if let Some(n) = serde_json::Number::from_f64(-v) {
                                        adj.insert(key.into(), Value::Number(n));
                                    }
                                }
                            }
                        }
                    }
                }
                Some("group") => {
                    if let Some(Value::Array(children)) = content.get_mut("objects") {
                        walk(children);
                    }
                }
                _ => {}
            }
        }
    }

    if let Some(layouts) = root.pointer_mut("/theme/layouts").and_then(Value::as_array_mut) {
        for layout in layouts.iter_mut().filter_map(Value::as_object_mut) {
            if let Some(Value::Array(objs)) = layout.get_mut("objects") {
                walk(objs);
            }
            if let Some(Value::Array(hidden)) = layout.get_mut("hiddenPlaceholders") {
                walk(hidden);
            }
        }
    }
    if let Some(slides) = root.get_mut("slides").and_then(Value::as_array_mut) {
        for slide in slides.iter_mut().filter_map(Value::as_object_mut) {
            if let Some(Value::Array(objs)) = slide.get_mut("objects") {
                walk(objs);
            }
        }
    }
}

/// До схемы 3 переход хранился на слайде, в который входим; теперь, как у Keynote, — на слайде,
/// с которого уходим. Показ остаётся прежним: переход показываемого слайда переезжает на
/// предыдущий показываемый, у первого — на последний (играл только при повторе показа, как
/// теперь переход последнего). Переход пропущенного слайда не играл никогда и остаётся на нём.
fn move_transitions_to_outgoing_slides(json: &mut serde_json::Value) {
    use serde_json::Value;
    let Some(slides) = json.get_mut("slides").and_then(Value::as_array_mut) else { return };
    let shown: Vec<usize> = (0..slides.len())
        .filter(|&i| !slides[i].get("skipped").and_then(Value::as_bool).unwrap_or(false))
        .collect();
    let taken: Vec<Option<Value>> = shown
        .iter()
        .map(|&i| slides[i].as_object_mut().and_then(|o| o.remove("transition")))
        .collect();
    for (k, transition) in taken.into_iter().enumerate() {
        let Some(transition) = transition else { continue };
        let to = shown[(k + shown.len() - 1) % shown.len()];
        if let Some(o) = slides[to].as_object_mut() {
            o.insert("transition".into(), transition);
        }
    }
}

/// В старых `.mykey` (версия < 2) автостарт видео и аудио хранился флагом `startOnClick: false` на объекте.
/// Как в Keynote 14, теперь автостарт — это сборка `startMovie`/`startAudio` с `afterPrevious`.
/// При чтении файла схемы версии < 2 переводим каждый такой объект на слайдах в сборку (если её ещё нет)
/// и очищаем устаревший флаг на объектах макетов/мастеров (`theme.layouts`).
fn migrate_legacy_media_start(root: &mut serde_json::Value) {
    use serde_json::{json, Value};

    fn collect_and_strip(objects: &mut [Value], out: &mut Vec<(String, bool)>) {
        for obj in objects.iter_mut() {
            let Some(map) = obj.as_object_mut() else { continue };
            let id = map.get("id").and_then(Value::as_str).map(str::to_string);
            let Some(content) = map.get_mut("content").and_then(Value::as_object_mut) else { continue };
            match content.get("type").and_then(Value::as_str) {
                Some("video") | Some("audio") => {
                    let is_video = content.get("type").and_then(Value::as_str) == Some("video");
                    if let Some(Value::Bool(false)) = content.remove("startOnClick") {
                        if let Some(oid) = id {
                            out.push((oid, is_video));
                        }
                    }
                }
                Some("group") => {
                    if let Some(Value::Array(children)) = content.get_mut("objects") {
                        collect_and_strip(children, out);
                    }
                }
                _ => {}
            }
        }
    }

    // Очищаем устаревшее поле startOnClick в объектах и скрытых заполнителях макетов/мастеров темы
    // (у самих макетов списка сборок нет, а в слайды их id вставлять нельзя — Command::SetBuilds
    // принимает только объекты самого слайда).
    if let Some(layouts) = root.pointer_mut("/theme/layouts").and_then(Value::as_array_mut) {
        for layout in layouts.iter_mut().filter_map(Value::as_object_mut) {
            let mut ignored = Vec::new();
            if let Some(Value::Array(objs)) = layout.get_mut("objects") {
                collect_and_strip(objs, &mut ignored);
            }
            if let Some(Value::Array(hidden)) = layout.get_mut("hiddenPlaceholders") {
                collect_and_strip(hidden, &mut ignored);
            }
        }
    }

    let Some(slides) = root.get_mut("slides").and_then(Value::as_array_mut) else { return };
    for slide in slides.iter_mut().filter_map(Value::as_object_mut) {
        let mut legacy_auto = Vec::new();
        if let Some(Value::Array(objects)) = slide.get_mut("objects") {
            collect_and_strip(objects, &mut legacy_auto);
        }
        if legacy_auto.is_empty() {
            continue;
        }
        let builds = slide
            .entry("builds")
            .or_insert_with(|| Value::Array(Vec::new()));
        let Some(builds_arr) = builds.as_array_mut() else { continue };

        let is_media_playback = |b: &Value| {
            matches!(
                b.pointer("/effect/type").and_then(Value::as_str),
                Some("startMovie" | "stopMovie" | "startAudio" | "stopAudio")
            )
        };
        let is_media_start = |b: &Value| {
            matches!(
                b.pointer("/effect/type").and_then(Value::as_str),
                Some("startMovie" | "startAudio")
            )
        };

        for (oid, is_video) in legacy_auto {
            if builds_arr.iter().any(|b| b.get("object").and_then(Value::as_str) == Some(&oid) && is_media_start(b)) {
                continue;
            }
            let new_build = json!({
                "id": BuildId::random().0,
                "object": oid,
                "phase": "in",
                "effect": { "type": if is_video { "startMovie" } else { "startAudio" } },
                "trigger": { "type": "afterPrevious", "delayMs": 0 },
                "durationMs": 0,
                "delivery": "allAtOnce"
            });
            let insert_at = if let Some(vis_in) = builds_arr.iter().rposition(|b| {
                b.get("object").and_then(Value::as_str) == Some(&oid)
                    && b.get("phase").and_then(Value::as_str) == Some("in")
                    && !is_media_playback(b)
            }) {
                let mut idx = vis_in + 1;
                while idx < builds_arr.len()
                    && builds_arr[idx].pointer("/trigger/type").and_then(Value::as_str) == Some("withPrevious")
                {
                    idx += 1;
                }
                idx
            } else {
                builds_arr
                    .iter()
                    .take_while(|b| {
                        is_media_start(b)
                            && b.pointer("/trigger/type").and_then(Value::as_str) != Some("onClick")
                    })
                    .count()
            };
            builds_arr.insert(insert_at, new_build);
        }
    }
}

/// Скрытых строк и столбцов, как и в Keynote, больше нет. Таблица из файла, где они
/// были, открывается с ними на виду: строка — своей высоты (`hidden`), столбец —
/// своей ширины (`hiddenColumns`).
fn show_hidden_table_parts(v: &mut serde_json::Value) {
    use serde_json::Value;
    match v {
        Value::Object(o) => {
            if o.get("type").and_then(Value::as_str) == Some("table") {
                if let Some(Value::Array(widths)) = o.remove("hiddenColumns") {
                    if let Some(Value::Array(columns)) = o.get_mut("columns") {
                        for (column, width) in columns.iter_mut().zip(widths) {
                            if width.is_number() {
                                *column = width;
                            }
                        }
                    }
                }
                if let Some(Value::Array(rows)) = o.get_mut("rows") {
                    for row in rows.iter_mut().filter_map(Value::as_object_mut) {
                        if let Some(height) = row.remove("hidden").filter(Value::is_number) {
                            row.insert("height".into(), height);
                        }
                    }
                }
            }
            o.values_mut().for_each(show_hidden_table_parts);
        }
        Value::Array(a) => a.iter_mut().for_each(show_hidden_table_parts),
        _ => {}
    }
}

fn read_entry<R: Read + Seek>(zip: &mut ZipArchive<R>, name: &str) -> Result<Vec<u8>, FormatError> {
    let mut f = zip.by_name(name).map_err(|e| FormatError::Io(std::io::Error::new(std::io::ErrorKind::NotFound, format!("{name}: {e}"))))?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf)?;
    Ok(buf)
}

fn zip_err(e: zip::result::ZipError) -> FormatError {
    FormatError::Io(std::io::Error::other(e))
}

/// Сохранить в файл атомарно: пишем рядом во временный файл и переименовываем.
pub fn save_to_path(doc: &Document, path: &Path) -> Result<(), FormatError> {
    save_to_path_protected(doc, path, None)
}

/// Сохранить атомарно одним файлом; с `protection` — зашифрованным.
pub fn save_to_path_protected(doc: &Document, path: &Path, protection: Option<&Protection>) -> Result<(), FormatError> {
    save_to_path_as(doc, path, protection, FileKind::SingleFile)
}

/// Сохранить атомарно файлом или пакетом. Прежний файл или пакет по этому
/// пути заменяется, даже если он другого типа; чужая папка — нет.
pub fn save_to_path_as(doc: &Document, path: &Path, protection: Option<&Protection>, kind: FileKind) -> Result<(), FormatError> {
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("presentation");
    if std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir()) && check_mimetype(&mut DirSource(path.to_path_buf())).is_err() {
        return Err(FormatError::Io(std::io::Error::new(std::io::ErrorKind::AlreadyExists, format!("«{}» — папка, но не презентация: заменять её нельзя", path.display()))));
    }
    // Своё имя на каждую запись и только новый файл или папка: чужой файл или
    // канал с тем же именем не открывается (канал без читателя вешал бы open()).
    // Имя занято (остаток оборванной записи с тем же номером процесса) —
    // следующий номер; не создали — чужое не трогаем.
    let mut tries = 0;
    let tmp = loop {
        tries += 1;
        let tmp = dir.join(format!(".{name}.saving-{}-{}", std::process::id(), next_number()));
        let created = match kind {
            FileKind::SingleFile => std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp).map(drop),
            FileKind::Package => std::fs::create_dir(&tmp),
        };
        match created {
            Ok(()) => break tmp,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && tries < 1000 => continue,
            Err(e) => return Err(e.into()),
        }
    };
    let result = (|| {
        match kind {
            FileKind::SingleFile => {
                let file = std::fs::OpenOptions::new().write(true).open(&tmp)?;
                let mut buf = std::io::BufWriter::new(file);
                write_document_protected(doc, &mut buf, protection)?;
                buf.into_inner().map_err(|e| e.into_error())?.sync_all()?;
            }
            FileKind::Package => write_parts_protected(doc, protection, &mut DirSink(&tmp))?,
        }
        put_in_place(&tmp, path, dir, name, Replace::Swap)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = remove_any(&tmp);
    } else {
        sweep_leftovers(path, dir, name);
    }
    result
}

fn next_number() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// Как ставить записанное на место прежней папки (или папку на место файла).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Replace {
    /// Обмен одним шагом (macOS); не вышел — запасной путь.
    Swap,
    /// Запасной путь: прежнее отходит в сторону, новое встаёт на место.
    TwoRenames,
}

/// Поставить записанное на место. Файл поверх файла — одно переименование.
/// Папку rename не заменяет и папкой файл не заменяет: на macOS прежнее и
/// новое меняются местами одним шагом (по пути всегда есть документ), прежнее
/// остаётся под временным именем и удаляется. Где обмена нет — прежнее
/// отходит в сторону (`.replaced-…`), на ошибке возвращается обратно;
/// пережитый сбой между шагами чинит [`recover_replaced`].
fn put_in_place(tmp: &Path, path: &Path, dir: &Path, name: &str, how: Replace) -> std::io::Result<()> {
    let existing_dir = std::fs::symlink_metadata(path).map(|m| m.is_dir()).ok();
    let tmp_dir = tmp.is_dir();
    match existing_dir {
        Some(existing_dir) if existing_dir || tmp_dir => {
            if how == Replace::Swap && swap_in_place(tmp, path).is_ok() {
                discard_old(tmp, dir, name);
                return Ok(());
            }
            let aside = free_name(dir, name, "replaced");
            std::fs::rename(path, &aside)?;
            if let Err(e) = std::fs::rename(tmp, path) {
                let _ = std::fs::rename(&aside, path);
                return Err(e);
            }
            discard_old(&aside, dir, name);
            Ok(())
        }
        _ => std::fs::rename(tmp, path),
    }
}

/// Свободное имя `.{name}.{kind}-{процесс}-{номер}` рядом с документом.
fn free_name(dir: &Path, name: &str, kind: &str) -> std::path::PathBuf {
    loop {
        let candidate = dir.join(format!(".{name}.{kind}-{}-{}", std::process::id(), next_number()));
        if std::fs::symlink_metadata(&candidate).is_err() {
            break candidate;
        }
    }
}

/// Убрать прежнюю копию после удачной замены. Не убралась — в журнал и под
/// имя `.discarded-…`: такую [`recover_replaced`] не возвращает (документ,
/// удалённый потом пользователем, не «воскреснет»), а уберёт следующее
/// сохранение ([`sweep_leftovers`]).
fn discard_old(old: &Path, dir: &Path, name: &str) {
    if let Err(e) = remove_any(old) {
        let later = free_name(dir, name, "discarded");
        let renamed = std::fs::rename(old, &later).is_ok();
        let now = if renamed { later.as_path() } else { old };
        eprintln!("сохранение: прежняя копия «{}» не удалилась ({e}); уберу при следующем сохранении", now.display());
    }
}

/// Убрать остатки прежних сохранений этого документа: `.discarded-…` всегда,
/// `.replaced-…` — только когда сам документ на месте (иначе это копия для
/// [`recover_replaced`]).
fn sweep_leftovers(path: &Path, dir: &Path, name: &str) {
    let present = std::fs::symlink_metadata(path).is_ok();
    let (discarded, replaced) = (format!(".{name}.discarded-"), format!(".{name}.replaced-"));
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let Some(file) = entry.file_name().to_str().map(str::to_string) else { continue };
        if file.starts_with(&discarded) || (present && file.starts_with(&replaced)) {
            if let Err(e) = remove_any(&entry.path()) {
                eprintln!("сохранение: не удалось убрать остаток «{}»: {e}", entry.path().display());
            }
        }
    }
}

/// Поменять местами два пути одним шагом (APFS и HFS+).
#[cfg(target_os = "macos")]
fn swap_in_place(a: &Path, b: &Path) -> std::io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let c = |p: &Path| std::ffi::CString::new(p.as_os_str().as_bytes()).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e));
    let (a, b) = (c(a)?, c(b)?);
    // SAFETY: обе строки живы до конца вызова и оканчиваются нулём.
    if unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_SWAP) } == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

#[cfg(not(target_os = "macos"))]
fn swap_in_place(_: &Path, _: &Path) -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}

/// По пути ничего нет, а рядом лежит прежняя копия `.{name}.replaced-…`,
/// отодвинутая сохранением, которое оборвалось между двумя
/// переименованиями, — вернуть самую свежую из годных на место.
pub fn recover_replaced(path: &Path) -> bool {
    if std::fs::symlink_metadata(path).is_ok() {
        return false;
    }
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else { return false };
    let prefix = format!(".{name}.replaced-");
    let Ok(entries) = std::fs::read_dir(dir) else { return false };
    let mut found: Vec<(std::time::SystemTime, std::path::PathBuf)> = entries
        .flatten()
        .filter(|e| e.file_name().to_str().is_some_and(|n| n.starts_with(&prefix)))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.into_iter().any(|(_, aside)| open_path(&aside).is_ok() && std::fs::rename(&aside, path).is_ok())
}

fn remove_any(path: &Path) -> std::io::Result<()> {
    if std::fs::symlink_metadata(path)?.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    }
}

/// Скопировать презентацию по пути в один файл `to`. Файл копируется как есть,
/// части формата из пакета складываются в ZIP без разбора (и без пароля:
/// зашифрованное остаётся зашифрованным); посторонние файлы вроде .DS_Store — нет.
pub fn copy_as_single_file(from: &Path, to: &Path) -> Result<(), FormatError> {
    if !std::fs::metadata(from)?.is_dir() {
        std::fs::copy(from, to)?;
        return Ok(());
    }
    let mut source = DirSource(from.to_path_buf());
    check_mimetype(&mut source)?;
    let mut names = Vec::new();
    collect_parts(from, "", &mut names)?;
    names.retain(|n| is_format_part(n));
    names.sort_by_key(|n| n != "mimetype");
    let mut zip = ZipWriter::new(std::io::BufWriter::new(std::fs::File::create(to)?));
    for name in names {
        let part_path = source.part(&name).ok_or_else(|| FormatError::Io(std::io::Error::new(std::io::ErrorKind::NotFound, format!("{name}: нет в пакете"))))?;
        let method = if name.ends_with(".json") { CompressionMethod::Deflated } else { CompressionMethod::Stored };
        zip.start_file(&name, SimpleFileOptions::default().compression_method(method)).map_err(zip_err)?;
        let mut reader = std::fs::File::open(part_path)?;
        std::io::copy(&mut reader, &mut zip)?;
    }
    let file = zip.finish().map_err(zip_err)?.into_inner().map_err(|e| e.into_error())?;
    file.sync_all()?;
    Ok(())
}

/// Часть формата, а не посторонний файл в папке (.DS_Store и т. п.).
fn is_format_part(name: &str) -> bool {
    match name.strip_prefix("media/") {
        Some(file) => !file.is_empty() && !file.contains('/') && !file.starts_with('.'),
        None => ["mimetype", "manifest.json", "presentation.json", protection::HEADER_ENTRY, protection::PAYLOAD_ENTRY].contains(&name),
    }
}

/// Имена всех файлов пакета (с подпапками, через «/»). Ссылки не идут.
fn collect_parts(dir: &Path, prefix: &str, names: &mut Vec<String>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let Some(name) = entry.file_name().to_str().map(str::to_string) else { continue };
        let kind = entry.file_type()?;
        if kind.is_dir() {
            collect_parts(&entry.path(), &format!("{prefix}{name}/"), names)?;
        } else if kind.is_file() {
            names.push(format!("{prefix}{name}"));
        }
    }
    Ok(())
}

pub fn load_from_path(path: &Path) -> Result<Document, FormatError> {
    load_from_path_with_password(path, None).map(|(doc, _)| doc)
}

/// Прочитать файл или пакет, при необходимости с паролем.
pub fn load_from_path_with_password(path: &Path, password: Option<&str>) -> Result<(Document, Option<Protection>), FormatError> {
    read_source_with_password(open_path(path)?.as_mut(), password)
}

#[cfg(test)]
mod replace_tests {
    use super::*;

    fn names(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    }

    #[test]
    fn two_renames_replace_folder_with_file_and_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.mykey");
        std::fs::create_dir(&path).unwrap();
        std::fs::write(path.join("mimetype"), MIME_TYPE).unwrap();
        let tmp = dir.path().join("tmp-file");
        std::fs::write(&tmp, "новое").unwrap();
        put_in_place(&tmp, &path, dir.path(), "a.mykey", Replace::TwoRenames).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "новое");
        let tmp = dir.path().join("tmp-dir");
        std::fs::create_dir(&tmp).unwrap();
        put_in_place(&tmp, &path, dir.path(), "a.mykey", Replace::TwoRenames).unwrap();
        assert!(path.is_dir());
        assert_eq!(names(dir.path()), ["a.mykey"], "запасной путь не оставляет копий");
    }

    #[test]
    fn failed_second_rename_puts_the_old_one_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.mykey");
        std::fs::create_dir(&path).unwrap();
        std::fs::write(path.join("mimetype"), MIME_TYPE).unwrap();
        // Записанного нет: второе переименование падает.
        let missing = dir.path().join("нет");
        std::fs::create_dir(&missing).unwrap();
        let tmp = missing.join("tmp");
        std::fs::create_dir(&tmp).unwrap();
        std::fs::remove_dir(&tmp).unwrap();
        let err = put_in_place(&tmp, &path, dir.path(), "a.mykey", Replace::TwoRenames);
        assert!(err.is_err());
        assert_eq!(std::fs::read_to_string(path.join("mimetype")).unwrap(), MIME_TYPE, "прежнее вернулось на место");
        assert_eq!(names(dir.path()), ["a.mykey", "нет"]);
    }

    #[test]
    fn leftovers_are_swept_and_discarded_never_come_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.mykey");
        let package = |p: &Path| {
            std::fs::create_dir(p).unwrap();
            std::fs::write(p.join("mimetype"), MIME_TYPE).unwrap();
        };
        package(&dir.path().join(".a.mykey.discarded-1-1"));
        assert!(!recover_replaced(&path), "выброшенная копия не возвращается");
        package(&path);
        package(&dir.path().join(".a.mykey.replaced-1-2"));
        package(&dir.path().join(".b.mykey.replaced-1-3"));
        sweep_leftovers(&path, dir.path(), "a.mykey");
        assert_eq!(names(dir.path()), [".b.mykey.replaced-1-3", "a.mykey"], "чужие остатки не трогаем");
    }
}
