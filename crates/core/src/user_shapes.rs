//! «Мои фигуры», как у Keynote: личная библиотека фигур программы, а не документа.
//! Лежит в папке программы: `shapes.json` — фигуры по порядку, `media/<id>` — картинки
//! их заливок. Вставленная фигура становится обычным объектом документа, поэтому файл
//! открывается и без библиотеки. Правки списка в одной программе идут по очереди (замок на папку),
//! файлы пишутся целиком через временный, испорченный список откладывается рядом, а не затирается.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use mk_model::*;

use crate::CoreError;

const LIST_FILE: &str = "shapes.json";
const MEDIA_FOLDER: &str = "media";
/// Имя фигуры, сохранённой без имени.
pub const DEFAULT_SHAPE_NAME: &str = "Моя фигура";
/// Пределы библиотеки.
pub const MAX_USER_SHAPES: usize = 500;
pub const MAX_SHAPE_NAME_CHARS: usize = 200;
/// Картинки заливки одной фигуры вместе.
pub const MAX_SHAPE_MEDIA_BYTES: usize = 50 * 1024 * 1024;

/// Фигура раздела «Мои фигуры».
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct UserShape {
    pub id: String,
    pub name: String,
    /// Фигура как на слайде: вид, текст и размер; место — в начале координат.
    pub object: SlideObject,
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Library {
    shapes: Vec<UserShape>,
    /// Картинки заливок: файлы лежат рядом, в `media/`.
    #[serde(default)]
    media: Vec<MediaInfo>,
}

/// Папка «Моих фигур» по умолчанию.
pub fn default_shapes_folder() -> Option<PathBuf> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    Some(PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support/cloud.kurilov.mykeynote/Shapes"))
}

fn io(e: impl std::fmt::Display) -> CoreError {
    CoreError::Io(e.to_string())
}

/// Замок папки: правки списка из окна и от агента не теряют друг друга.
fn lock(folder: &Path) -> Arc<Mutex<()>> {
    static LOCKS: OnceLock<Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>> = OnceLock::new();
    let key = folder.canonicalize().unwrap_or_else(|_| folder.to_path_buf());
    LOCKS.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner()).entry(key).or_default().clone()
}

/// Правка библиотеки под замком папки.
fn change<T>(folder: &Path, f: impl FnOnce(&mut Library) -> Result<T, CoreError>) -> Result<T, CoreError> {
    change_then(folder, f, |_| ())
}

/// Правка под замком; `after` — уборка, которой место только после записи списка, но ещё под замком.
fn change_then<T>(folder: &Path, f: impl FnOnce(&mut Library) -> Result<T, CoreError>, after: impl FnOnce(&T)) -> Result<T, CoreError> {
    let lock = lock(folder);
    let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    let mut library = read_for_change(folder)?;
    let out = f(&mut library)?;
    write(folder, &library)?;
    after(&out);
    Ok(out)
}

enum Read {
    Missing,
    Damaged,
    Ok(Library),
}

fn read_file(folder: &Path) -> Read {
    match std::fs::read(folder.join(LIST_FILE)) {
        Err(_) => Read::Missing,
        Ok(bytes) => serde_json::from_slice(&bytes).map(Read::Ok).unwrap_or(Read::Damaged),
    }
}

/// Библиотека для показа; нет файла или он испорчен — пустая.
fn read(folder: &Path) -> Library {
    match read_file(folder) {
        Read::Ok(library) => library,
        Read::Missing | Read::Damaged => Library::default(),
    }
}

/// Библиотека для правки: испорченный список откладывается рядом (`shapes.json.broken-<время>`), а не затирается.
fn read_for_change(folder: &Path) -> Result<Library, CoreError> {
    match read_file(folder) {
        Read::Ok(library) => Ok(library),
        Read::Missing => Ok(Library::default()),
        Read::Damaged => {
            let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or_default();
            std::fs::rename(folder.join(LIST_FILE), folder.join(format!("{LIST_FILE}.broken-{secs}"))).map_err(io)?;
            Ok(Library::default())
        }
    }
}

/// Записать файл целиком: сначала во временный, затем подменой — оборванная запись не оставляет обрывка.
fn write_whole(path: &Path, bytes: &[u8]) -> Result<(), CoreError> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = path.with_file_name(format!(".{name}.tmp-{}", ObjectId::random().0));
    if let Err(e) = std::fs::write(&tmp, bytes).and_then(|_| std::fs::rename(&tmp, path)) {
        let _ = std::fs::remove_file(&tmp);
        return Err(io(e));
    }
    Ok(())
}

fn write(folder: &Path, library: &Library) -> Result<(), CoreError> {
    std::fs::create_dir_all(folder).map_err(io)?;
    write_whole(&folder.join(LIST_FILE), &serde_json::to_vec_pretty(library).map_err(io)?)
}

fn checked_name(name: &str) -> Result<&str, CoreError> {
    if name.chars().count() > MAX_SHAPE_NAME_CHARS {
        return Err(CoreError::Invalid(format!("имя фигуры длиннее {MAX_SHAPE_NAME_CHARS} знаков")));
    }
    Ok(name)
}

fn media_path(folder: &Path, id: &MediaId) -> PathBuf {
    folder.join(MEDIA_FOLDER).join(id.as_str())
}

pub(crate) fn list(folder: &Path) -> Vec<UserShape> {
    read(folder).shapes
}

/// Добавить фигуру в конец раздела. `media` — картинки, на которые она ссылается.
pub(crate) fn add(folder: &Path, object: &SlideObject, media: &[MediaEntry], name: Option<&str>) -> Result<UserShape, CoreError> {
    if !matches!(object.content, ObjectContent::Shape(_)) {
        return Err(CoreError::Invalid("в «Мои фигуры» сохраняются только фигуры".into()));
    }
    let name = checked_name(name.map(str::trim).filter(|n| !n.is_empty()).unwrap_or(DEFAULT_SHAPE_NAME))?.to_string();
    if media.iter().map(|m| m.bytes.len()).sum::<usize>() > MAX_SHAPE_MEDIA_BYTES {
        return Err(CoreError::Invalid(format!("картинки заливки фигуры больше {} МБ", MAX_SHAPE_MEDIA_BYTES / (1024 * 1024))));
    }
    change(folder, |library| {
        if library.shapes.len() >= MAX_USER_SHAPES {
            return Err(CoreError::Invalid(format!("библиотека «Мои фигуры» полна: в ней {MAX_USER_SHAPES} фигур, удалите ненужные")));
        }
        std::fs::create_dir_all(folder.join(MEDIA_FOLDER)).map_err(io)?;
        for entry in media {
            let path = media_path(folder, &entry.info.id);
            if std::fs::read(&path).map(|b| b[..] != entry.bytes[..]).unwrap_or(true) {
                write_whole(&path, &entry.bytes)?;
            }
            if !library.media.iter().any(|m| m.id == entry.info.id) {
                library.media.push(entry.info.for_storage());
            }
        }
        let mut object = object.clone();
        object.frame.x = 0.0;
        object.frame.y = 0.0;
        object.placeholder = None;
        let shape = UserShape { id: ObjectId::random().0, name, object };
        library.shapes.push(shape.clone());
        Ok(shape)
    })
}

pub(crate) fn rename(folder: &Path, id: &str, name: &str) -> Result<UserShape, CoreError> {
    let name = checked_name(name.trim())?;
    change(folder, |library| {
        let shape = library.shapes.iter_mut().find(|s| s.id == id).ok_or_else(|| missing(id))?;
        if !name.is_empty() {
            shape.name = name.to_string();
        }
        Ok(shape.clone())
    })
}

/// Убрать фигуру; картинки, на которые больше никто не ссылается, — тоже.
pub(crate) fn remove(folder: &Path, id: &str) -> Result<(), CoreError> {
    let remove_shape = |library: &mut Library| {
        let before = library.shapes.len();
        library.shapes.retain(|s| s.id != id);
        if library.shapes.len() == before {
            return Err(missing(id));
        }
        let used: std::collections::BTreeSet<MediaId> = library.shapes.iter().flat_map(|s| s.object.media_refs().into_iter().cloned()).collect();
        let (kept, gone): (Vec<MediaInfo>, Vec<MediaInfo>) = std::mem::take(&mut library.media).into_iter().partition(|m| used.contains(&m.id));
        library.media = kept;
        Ok(gone)
    };
    // Картинки — после записи списка: при сбое записи список не ссылается на пропавшие файлы.
    let delete_pictures = |gone: &Vec<MediaInfo>| {
        for m in gone {
            let _ = std::fs::remove_file(media_path(folder, &m.id));
        }
    };
    change_then(folder, remove_shape, delete_pictures).map(drop)
}

/// Фигура и её картинки для вставки в документ.
pub(crate) fn take(folder: &Path, id: &str) -> Result<(SlideObject, Vec<MediaEntry>), CoreError> {
    let library = read(folder);
    let shape = library.shapes.into_iter().find(|s| s.id == id).ok_or_else(|| missing(id))?;
    let mut media = Vec::new();
    for media_id in shape.object.media_refs() {
        let info = library.media.iter().find(|m| &m.id == media_id).ok_or_else(|| io(format!("нет картинки {media_id:?} фигуры «{}»", shape.name)))?;
        let bytes = std::fs::read(media_path(folder, media_id)).map_err(io)?;
        media.push(MediaEntry::new(info.clone(), bytes.into()));
    }
    Ok((shape.object, media))
}

fn missing(id: &str) -> CoreError {
    CoreError::Invalid(format!("нет фигуры «{id}» в «Моих фигурах»"))
}
