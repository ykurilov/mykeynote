//! Чтение контейнера `.key`: одиночный ZIP, ZIP с вложенным `Index.zip` или
//! macOS-пакет (папка `.key/`). Индексирует все IWA-объекты и медиафайлы `Data/`.
//!
//! Все операции чтения и распаковки (внешний ZIP, вложенный `Index.zip`, пакет-папка
//! и Snappy-потоки `.iwa`) работают под общими жёсткими пределами размера, числа записей
//! и глубины каталогов, без переходов по симлинкам.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Cursor, Read, Seek};
use std::path::Path;
use std::sync::Arc;

use zeroize::Zeroizing;
use zip::ZipArchive;

use crate::InteropError;

use super::crypto::{decrypt_iwork_stream, parse_hint, PasswordVerifier};
use super::iwa::{looks_encrypted, parse_iwa_limited, ArchivedObject};
use super::types::TSP_PACKAGE_METADATA;

/// Предел общего распакованного размера (совпадает с `pptx::package::MAX_UNPACKED_BYTES`).
pub(crate) const MAX_UNPACKED_BYTES: u64 = 1024 * 1024 * 1024;
/// Предел размера самого файла `.key`.
pub(crate) const MAX_KEY_FILE_BYTES: u64 = 1024 * 1024 * 1024;
/// Предел размера одной записи ZIP / одного файла пакета.
pub(crate) const MAX_SINGLE_ENTRY_BYTES: u64 = 256 * 1024 * 1024;
/// Предел суммарного распакованного размера всех потоков `.iwa` (Snappy).
pub(crate) const MAX_IWA_UNCOMPRESSED_BYTES: u64 = 512 * 1024 * 1024;
/// Предел числа записей в ZIP (или файлов в пакете-папке).
pub(crate) const MAX_ZIP_ENTRIES: usize = 20_000;
/// Предел глубины подпапок в пакете-папке `.key/`.
pub(crate) const MAX_DIR_DEPTH: usize = 16;
/// Предел общего числа объектов в документе.
pub(crate) const MAX_TOTAL_OBJECTS: usize = 1_000_000;

/// Набор пределов импорта `.key` (можно ужать в тестах для мгновенной проверки).
#[derive(Clone, Copy, Debug)]
pub(crate) struct ImportLimits {
    pub max_key_file_bytes: u64,
    pub max_unpacked_bytes: u64,
    pub max_single_entry_bytes: u64,
    pub max_iwa_uncompressed_bytes: u64,
    pub max_zip_entries: usize,
    pub max_dir_depth: usize,
}

impl Default for ImportLimits {
    fn default() -> Self {
        Self {
            max_key_file_bytes: MAX_KEY_FILE_BYTES,
            max_unpacked_bytes: MAX_UNPACKED_BYTES,
            max_single_entry_bytes: MAX_SINGLE_ENTRY_BYTES,
            max_iwa_uncompressed_bytes: MAX_IWA_UNCOMPRESSED_BYTES,
            max_zip_entries: MAX_ZIP_ENTRIES,
            max_dir_depth: MAX_DIR_DEPTH,
        }
    }
}

/// Бинарный ресурс документа из `Data/` (картинки, видео, аудио), сопоставленный с `DataInfo`.
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub(crate) struct DataAsset {
    /// Имя файла внутри `Data/`.
    pub file_name: String,
    /// Исходное пользовательское имя (`preferred_file_name`), для показа в панели.
    pub display_name: String,
    pub bytes: Arc<[u8]>,
}

/// Все разобранные объекты и медиафайлы открытого `.key`.
#[allow(dead_code)]
pub(crate) struct KeynoteArchive {
    pub objects: HashMap<u64, ArchivedObject>,
    /// Медиафайлы по `DataInfo.identifier` из `Index/Metadata.iwa`.
    pub data_by_id: HashMap<u64, DataAsset>,
    /// Сырые файлы `Data/<имя>` на случай поиска по имени.
    pub raw_data: HashMap<String, Arc<[u8]>>,
    /// Сопоставление `TSP.UUID (lower, upper)` → `identifier` объекта из `TSP.PackageMetadata`.
    pub uuid_to_id: HashMap<(u64, u64), u64>,
    /// Документ был защищён паролем и расшифрован при импорте (защита не переносится).
    pub was_encrypted: bool,
    /// Предупреждения уровня контейнера (например, нерасшифрованные медиафайлы `Data/*`).
    pub skipped_notes: Vec<String>,
}

/// Заголовки шифрования, найденные в корне `.key` (ZIP или пакета-папки).
#[derive(Default)]
struct EncryptionFiles {
    verifier: Option<Vec<u8>>,
    hint: Option<String>,
}

impl EncryptionFiles {
    fn unlock(&self, password: Option<&str>) -> Result<Option<Zeroizing<[u8; 16]>>, InteropError> {
        let Some(v_bytes) = self.verifier.as_deref() else {
            return Ok(None);
        };
        let verifier = PasswordVerifier::parse(v_bytes)?;
        let Some(pwd) = password else {
            return Err(InteropError::PasswordRequired { hint: self.hint.clone() });
        };
        match verifier.derive_and_verify(pwd) {
            Some(key) => Ok(Some(key)),
            None => Err(InteropError::WrongPassword { hint: self.hint.clone() }),
        }
    }
}

impl KeynoteArchive {
    /// Открыть одиночный ZIP-файл `.key` из байтов со стандартными пределами.
    #[allow(dead_code)]
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, InteropError> {
        Self::from_bytes_with_password(bytes, None)
    }

    /// Открыть одиночный ZIP-файл `.key` из байтов с необязательным паролем.
    pub fn from_bytes_with_password(bytes: &[u8], password: Option<&str>) -> Result<Self, InteropError> {
        Self::from_bytes_with_limits_and_password(bytes, ImportLimits::default(), password)
    }

    /// Открыть одиночный ZIP-файл `.key` с заданными пределами.
    pub fn from_bytes_with_limits(bytes: &[u8], limits: ImportLimits) -> Result<Self, InteropError> {
        Self::from_bytes_with_limits_and_password(bytes, limits, None)
    }

    /// Открыть одиночный ZIP-файл `.key` с заданными пределами и необязательным паролем.
    pub fn from_bytes_with_limits_and_password(
        bytes: &[u8],
        limits: ImportLimits,
        password: Option<&str>,
    ) -> Result<Self, InteropError> {
        if (bytes.len() as u64) > limits.max_key_file_bytes {
            return Err(InteropError::BadFile(format!(
                "файл Keynote слишком большой (больше {} МБ)",
                limits.max_key_file_bytes / (1024 * 1024)
            )));
        }
        Self::from_zip_reader(Cursor::new(bytes), limits, password)
    }

    /// Открыть ZIP `.key` из любого `Read + Seek` (память или файл на диске).
    ///
    /// Сначала читает и проверяет `.iwpv2`/`.iwph` — без распаковки `Index.zip`, `.iwa` и `Data/*`,
    /// чтобы при отсутствии или неверном пароле не читать и не распаковывать файл целиком.
    fn from_zip_reader<R: Read + Seek>(
        reader: R,
        limits: ImportLimits,
        password: Option<&str>,
    ) -> Result<Self, InteropError> {
        let mut zip = ZipArchive::new(reader)
            .map_err(|_| InteropError::BadFile("файл не является архивом Keynote (.key)".into()))?;
        let count = zip.len();
        if count > limits.max_zip_entries {
            return Err(InteropError::BadFile(format!(
                "в архиве Keynote слишком много записей (больше {})",
                limits.max_zip_entries
            )));
        }

        let mut remaining_unpacked = limits.max_unpacked_bytes;
        let enc = read_zip_encryption_files(&mut zip, &mut remaining_unpacked)?;
        let key = enc.unlock(password)?;

        let mut iwa_files: Vec<(String, Vec<u8>)> = Vec::new();
        let mut raw_data: HashMap<String, Arc<[u8]>> = HashMap::new();
        let mut has_legacy_apxl = false;
        let mut nested_index_zip: Option<Vec<u8>> = None;
        let mut total_entries = count;

        read_zip_archive_entries(
            &mut zip,
            limits,
            true,
            &mut remaining_unpacked,
            &mut iwa_files,
            &mut raw_data,
            &mut has_legacy_apxl,
            &mut nested_index_zip,
        )?;

        let mut iwa_from_decrypted_index_zip = false;
        if iwa_files.is_empty() {
            if let Some(mut idx_bytes) = nested_index_zip {
                if !idx_bytes.starts_with(b"PK") {
                    if let Some(k) = &key {
                        idx_bytes = decrypt_iwork_stream(&idx_bytes, k)?;
                        iwa_from_decrypted_index_zip = true;
                    } else if looks_encrypted(&idx_bytes) {
                        return Err(InteropError::PasswordRequired { hint: enc.hint.clone() });
                    }
                }
                // Вложенный Index.zip читается с тем же общим бюджетом и без дальнейшей вложенности.
                read_zip_entries(
                    &idx_bytes,
                    limits,
                    false,
                    &mut remaining_unpacked,
                    &mut total_entries,
                    &mut iwa_files,
                    &mut raw_data,
                    &mut has_legacy_apxl,
                    &mut None,
                )?;
            }
        }

        let mut skipped_notes = Vec::new();
        if let Some(k) = &key {
            decrypt_entries(
                &mut iwa_files,
                &mut raw_data,
                k,
                !iwa_from_decrypted_index_zip,
                &mut skipped_notes,
            )?;
        }

        Self::build(iwa_files, raw_data, has_legacy_apxl, limits, key.is_some(), skipped_notes)
    }

    /// Открыть `.key` по пути: поддерживает и ZIP-файл, и папку-пакет macOS.
    #[allow(dead_code)]
    pub fn from_path(path: &Path) -> Result<Self, InteropError> {
        Self::from_path_with_password(path, None)
    }

    /// Открыть `.key` по пути (ZIP или папка-пакет) с необязательным паролем.
    pub fn from_path_with_password(path: &Path, password: Option<&str>) -> Result<Self, InteropError> {
        Self::from_path_with_limits_and_password(path, ImportLimits::default(), password)
    }

    pub fn from_path_with_limits_and_password(
        path: &Path,
        limits: ImportLimits,
        password: Option<&str>,
    ) -> Result<Self, InteropError> {
        let meta = std::fs::symlink_metadata(path)
            .map_err(|e| InteropError::BadFile(format!("не удалось открыть {}: {e}", path.display())))?;
        let target_meta = if meta.file_type().is_symlink() {
            // Корневой путь может быть симлинком от пользователя — проверяем цель.
            std::fs::metadata(path)
                .map_err(|e| InteropError::BadFile(format!("не удалось открыть {}: {e}", path.display())))?
        } else {
            meta
        };
        if target_meta.is_dir() {
            return Self::from_dir(path, limits, password);
        }
        if target_meta.len() > limits.max_key_file_bytes {
            return Err(InteropError::BadFile(format!(
                "файл Keynote слишком большой (больше {} МБ)",
                limits.max_key_file_bytes / (1024 * 1024)
            )));
        }
        let file = File::open(path)
            .map_err(|e| InteropError::BadFile(format!("не удалось открыть {}: {e}", path.display())))?;
        Self::from_zip_reader(file, limits, password)
    }

    fn from_dir(root: &Path, limits: ImportLimits, password: Option<&str>) -> Result<Self, InteropError> {
        let mut iwa_files = Vec::new();
        let mut raw_data = HashMap::new();
        let mut has_legacy_apxl = false;
        let mut enc = EncryptionFiles::default();
        let mut remaining_unpacked = limits.max_unpacked_bytes;
        let mut total_entries = 0usize;

        if root.join("index.apxl").exists() || root.join("index.apxl.gz").exists() {
            has_legacy_apxl = true;
        }

        // Прочитать .iwpv2 и .iwph из корня пакета (или из Metadata/).
        collect_dir_encryption_files(root, &mut enc)?;
        let key = enc.unlock(password)?;

        let index_dir = root.join("Index");
        if is_real_dir(&index_dir) {
            collect_iwa_dir(
                &index_dir,
                "Index",
                0,
                limits,
                &mut remaining_unpacked,
                &mut total_entries,
                &mut iwa_files,
            )?;
        }

        let index_zip = root.join("Index.zip");
        let mut iwa_from_decrypted_index_zip = false;
        if iwa_files.is_empty() && is_real_file(&index_zip) {
            let cap = limits.max_single_entry_bytes.min(remaining_unpacked);
            let mut bytes = read_file_limited(&index_zip, cap)?;
            remaining_unpacked -= bytes.len() as u64;
            if !bytes.starts_with(b"PK") {
                if let Some(k) = &key {
                    bytes = decrypt_iwork_stream(&bytes, k)?;
                    iwa_from_decrypted_index_zip = true;
                } else if looks_encrypted(&bytes) {
                    return Err(InteropError::PasswordRequired { hint: enc.hint.clone() });
                }
            }
            read_zip_entries(
                &bytes,
                limits,
                false,
                &mut remaining_unpacked,
                &mut total_entries,
                &mut iwa_files,
                &mut raw_data,
                &mut has_legacy_apxl,
                &mut None,
            )?;
        }

        let data_dir = root.join("Data");
        if is_real_dir(&data_dir) {
            if let Ok(entries) = std::fs::read_dir(&data_dir) {
                for entry in entries.flatten() {
                    let Ok(ft) = entry.file_type() else { continue };
                    if ft.is_symlink() || !ft.is_file() {
                        continue;
                    }
                    total_entries += 1;
                    if total_entries > limits.max_zip_entries {
                        return Err(InteropError::BadFile(
                            "в пакете Keynote слишком много файлов".into(),
                        ));
                    }
                    let p = entry.path();
                    let Some(name) = p.file_name().and_then(|n| n.to_str()) else { continue };
                    let cap = limits.max_single_entry_bytes.min(remaining_unpacked);
                    let bytes = read_file_limited(&p, cap)?;
                    remaining_unpacked -= bytes.len() as u64;
                    raw_data.insert(name.to_string(), Arc::from(bytes));
                }
            }
        }

        let mut skipped_notes = Vec::new();
        if let Some(k) = &key {
            decrypt_entries(
                &mut iwa_files,
                &mut raw_data,
                k,
                !iwa_from_decrypted_index_zip,
                &mut skipped_notes,
            )?;
        }

        Self::build(iwa_files, raw_data, has_legacy_apxl, limits, key.is_some(), skipped_notes)
    }

    fn build(
        iwa_files: Vec<(String, Vec<u8>)>,
        raw_data: HashMap<String, Arc<[u8]>>,
        has_legacy_apxl: bool,
        limits: ImportLimits,
        was_encrypted: bool,
        skipped_notes: Vec<String>,
    ) -> Result<Self, InteropError> {
        if iwa_files.is_empty() {
            if has_legacy_apxl {
                return Err(InteropError::BadFile(
                    "это файл старого формата Keynote ’09 — откройте и пересохраните его в современном Keynote".into(),
                ));
            }
            return Err(InteropError::BadFile(
                "в архиве нет файлов Index/*.iwa презентации Keynote".into(),
            ));
        }

        let mut objects: HashMap<u64, ArchivedObject> = HashMap::new();
        let mut remaining_iwa = limits.max_iwa_uncompressed_bytes;
        for (name, bytes) in &iwa_files {
            match parse_iwa_limited(bytes, &mut remaining_iwa) {
                Ok(list) => {
                    for obj in list {
                        if obj.id != 0 {
                            if objects.len() >= MAX_TOTAL_OBJECTS {
                                return Err(InteropError::BadFile(
                                    "в файле Keynote слишком много объектов".into(),
                                ));
                            }
                            objects.insert(obj.id, obj);
                        }
                    }
                }
                Err(e) => {
                    let msg = e.to_string();
                    // Превышение лимитов, шифрование или ошибка корневого Document.iwa всегда фатальны.
                    if msg.contains("парол")
                        || msg.contains("слишком")
                        || name.ends_with("Document.iwa")
                    {
                        return Err(e);
                    }
                }
            }
        }

        // Связать DataInfo и ObjectUUIDMap из TSP.PackageMetadata (Index/Metadata.iwa).
        let mut data_by_id = HashMap::new();
        let mut uuid_to_id = HashMap::new();
        for obj in objects.values().filter(|o| o.msg_type == TSP_PACKAGE_METADATA) {
            for di in obj.msg.repeated_msg(4) {
                let Some(id) = di.u64(1) else { continue };
                let preferred = di.str(3).unwrap_or_default();
                let stored = di.str(4).unwrap_or_default();
                let file_name = if !stored.is_empty() { stored } else { preferred }.to_string();
                let display_name = if !preferred.is_empty() { preferred } else { stored }.to_string();
                let bytes = raw_data
                    .get(&file_name)
                    .or_else(|| raw_data.get(preferred))
                    .cloned();
                if let Some(bytes) = bytes {
                    data_by_id.insert(id, DataAsset { file_name, display_name, bytes });
                }
            }
            for comp in obj
                .msg
                .repeated_msg(3)
                .into_iter()
                .chain(obj.msg.repeated_msg(11))
            {
                for entry in comp.repeated_msg(11) {
                    if uuid_to_id.len() >= MAX_TOTAL_OBJECTS {
                        break;
                    }
                    if let (Some(id), Some(uuid)) = (
                        entry.u64(1),
                        entry.msg(2).and_then(|u| super::formula::parse_uuid(&u)),
                    ) {
                        uuid_to_id.insert(uuid, id);
                    }
                }
            }
        }

        Ok(Self { objects, data_by_id, raw_data, uuid_to_id, was_encrypted, skipped_notes })
    }

    pub fn get(&self, id: u64) -> Option<&ArchivedObject> {
        self.objects.get(&id)
    }

    pub fn first_of_type(&self, msg_type: u32) -> Option<&ArchivedObject> {
        self.objects.values().find(|o| o.msg_type == msg_type)
    }
}

fn is_real_dir(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink())
}

fn is_real_file(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.is_file() && !m.file_type().is_symlink())
}

fn read_limited<R: Read>(reader: &mut R, limit: u64, what: &str) -> Result<Vec<u8>, InteropError> {
    let mut buf = Vec::new();
    reader
        .take(limit.saturating_add(1))
        .read_to_end(&mut buf)
        .map_err(|e| InteropError::BadFile(format!("ошибка чтения {what}: {e}")))?;
    if (buf.len() as u64) > limit {
        return Err(InteropError::BadFile(format!(
            "распакованный файл слишком большой ({what} превышает предел)"
        )));
    }
    Ok(buf)
}

fn read_file_limited(path: &Path, limit: u64) -> Result<Vec<u8>, InteropError> {
    let mut f = File::open(path)
        .map_err(|e| InteropError::BadFile(format!("не удалось прочитать {}: {e}", path.display())))?;
    read_limited(&mut f, limit, &path.display().to_string())
}

/// Найти `.iwpv2` и `.iwph` в корне пакета-папки (или внутри `Metadata/`).
fn collect_dir_encryption_files(root: &Path, enc: &mut EncryptionFiles) -> Result<(), InteropError> {
    const MAX_META_BYTES: u64 = 64 * 1024;
    for dir in [root.to_path_buf(), root.join("Metadata")] {
        if !is_real_dir(&dir) {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let Ok(ft) = entry.file_type() else { continue };
            if ft.is_symlink() || !ft.is_file() {
                continue;
            }
            let p = entry.path();
            let Some(name) = p.file_name().and_then(|n| n.to_str()) else { continue };
            let lower = name.to_ascii_lowercase();
            if lower.ends_with(".iwpv2") && enc.verifier.is_none() {
                enc.verifier = Some(read_file_limited(&p, MAX_META_BYTES)?);
            } else if lower.ends_with(".iwph") && enc.hint.is_none() {
                let bytes = read_file_limited(&p, MAX_META_BYTES)?;
                enc.hint = parse_hint(&bytes);
            }
        }
    }
    Ok(())
}

/// Расшифровать зашифрованные `.iwa` и `Data/*` ключом документа.
///
/// Если `.iwa` лежали напрямую в архиве/папке (не внутри расшифрованного `Index.zip`),
/// расшифровываем их безусловно — первый байт случайного IV тоже может оказаться `0x00`.
/// Если медиафайл из `Data/*` не удалось расшифровать, он пропускается (не остаётся
/// шифротекстом под видом картинки/видео) с записью в отчёт импорта.
fn decrypt_entries(
    iwa_files: &mut [(String, Vec<u8>)],
    raw_data: &mut HashMap<String, Arc<[u8]>>,
    key: &[u8; 16],
    decrypt_iwa: bool,
    skipped_notes: &mut Vec<String>,
) -> Result<(), InteropError> {
    if decrypt_iwa {
        for (_, bytes) in iwa_files.iter_mut() {
            if !bytes.is_empty() {
                *bytes = decrypt_iwork_stream(bytes, key)?;
            }
        }
    }
    let mut failed: Vec<String> = Vec::new();
    for (name, bytes) in raw_data.iter_mut() {
        match decrypt_iwork_stream(bytes, key) {
            Ok(plain) => *bytes = Arc::from(plain),
            Err(_) => failed.push(name.clone()),
        }
    }
    failed.sort();
    for name in failed {
        raw_data.remove(&name);
        skipped_notes.push(format!("медиафайл «{name}» не удалось расшифровать — пропущен"));
    }
    Ok(())
}

/// Прочитать из ZIP только `.iwpv2` и `.iwph`, не распаковывая остальное содержимое.
fn read_zip_encryption_files<R: Read + Seek>(
    zip: &mut ZipArchive<R>,
    remaining_unpacked: &mut u64,
) -> Result<EncryptionFiles, InteropError> {
    let mut enc = EncryptionFiles::default();
    let count = zip.len();
    for i in 0..count {
        let mut entry = zip
            .by_index(i)
            .map_err(|e| InteropError::BadFile(format!("повреждённая запись в архиве .key: {e}")))?;
        if entry.is_dir() {
            continue;
        }
        let name = entry
            .name()
            .map_err(|e| InteropError::BadFile(format!("некорректное имя файла в .key: {e}")))?
            .replace('\\', "/");
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".iwpv2") && enc.verifier.is_none() {
            let cap = (64 * 1024u64).min(*remaining_unpacked);
            let buf = read_limited(&mut entry, cap, &name)?;
            *remaining_unpacked -= buf.len() as u64;
            enc.verifier = Some(buf);
        } else if lower.ends_with(".iwph") && enc.hint.is_none() {
            let cap = (64 * 1024u64).min(*remaining_unpacked);
            let buf = read_limited(&mut entry, cap, &name)?;
            *remaining_unpacked -= buf.len() as u64;
            enc.hint = parse_hint(&buf);
        }
        if enc.verifier.is_some() && enc.hint.is_some() {
            break;
        }
    }
    Ok(enc)
}

#[allow(clippy::too_many_arguments)]
fn read_zip_entries(
    bytes: &[u8],
    limits: ImportLimits,
    allow_nested_index_zip: bool,
    remaining_unpacked: &mut u64,
    total_entries: &mut usize,
    iwa_files: &mut Vec<(String, Vec<u8>)>,
    raw_data: &mut HashMap<String, Arc<[u8]>>,
    has_legacy_apxl: &mut bool,
    nested_index_zip: &mut Option<Vec<u8>>,
) -> Result<(), InteropError> {
    let mut zip = ZipArchive::new(Cursor::new(bytes))
        .map_err(|_| InteropError::BadFile("файл не является архивом Keynote (.key)".into()))?;

    let count = zip.len();
    if total_entries.saturating_add(count) > limits.max_zip_entries {
        return Err(InteropError::BadFile(format!(
            "в архиве Keynote слишком много записей (больше {})",
            limits.max_zip_entries
        )));
    }
    *total_entries += count;

    read_zip_archive_entries(
        &mut zip,
        limits,
        allow_nested_index_zip,
        remaining_unpacked,
        iwa_files,
        raw_data,
        has_legacy_apxl,
        nested_index_zip,
    )
}

#[allow(clippy::too_many_arguments)]
fn read_zip_archive_entries<R: Read + Seek>(
    zip: &mut ZipArchive<R>,
    limits: ImportLimits,
    allow_nested_index_zip: bool,
    remaining_unpacked: &mut u64,
    iwa_files: &mut Vec<(String, Vec<u8>)>,
    raw_data: &mut HashMap<String, Arc<[u8]>>,
    has_legacy_apxl: &mut bool,
    nested_index_zip: &mut Option<Vec<u8>>,
) -> Result<(), InteropError> {
    let count = zip.len();
    for i in 0..count {
        let mut entry = zip
            .by_index(i)
            .map_err(|e| InteropError::BadFile(format!("повреждённая запись в архиве .key: {e}")))?;
        if entry.is_dir() {
            continue;
        }
        let raw_name = entry
            .name()
            .map_err(|e| InteropError::BadFile(format!("некорректное имя файла в .key: {e}")))?;
        let name = raw_name.replace('\\', "/");
        let lower = name.to_ascii_lowercase();
        if lower == "index.apxl" || lower == "index.apxl.gz" || lower.ends_with("/index.apxl") {
            *has_legacy_apxl = true;
            continue;
        }
        if lower.ends_with(".iwpv2") || lower.ends_with(".iwph") {
            continue;
        }
        if allow_nested_index_zip && (lower == "index.zip" || lower.ends_with("/index.zip")) {
            let cap = limits.max_single_entry_bytes.min(*remaining_unpacked);
            let buf = read_limited(&mut entry, cap, &name)?;
            *remaining_unpacked -= buf.len() as u64;
            *nested_index_zip = Some(buf);
            continue;
        }
        if lower.ends_with(".iwa") {
            let cap = limits.max_single_entry_bytes.min(*remaining_unpacked);
            let buf = read_limited(&mut entry, cap, &name)?;
            *remaining_unpacked -= buf.len() as u64;
            iwa_files.push((name, buf));
            continue;
        }
        if let Some(rel) = strip_data_prefix(&name) {
            let cap = limits.max_single_entry_bytes.min(*remaining_unpacked);
            let buf = read_limited(&mut entry, cap, &name)?;
            *remaining_unpacked -= buf.len() as u64;
            raw_data.insert(rel.to_string(), Arc::from(buf));
        }
    }
    Ok(())
}

fn strip_data_prefix(name: &str) -> Option<&str> {
    let stripped = name.strip_prefix("Data/").or_else(|| {
        let idx = name.find("/Data/")?;
        Some(&name[idx + 6..])
    })?;
    (!stripped.is_empty()).then_some(stripped)
}

fn collect_iwa_dir(
    dir: &Path,
    prefix: &str,
    depth: usize,
    limits: ImportLimits,
    remaining_unpacked: &mut u64,
    total_entries: &mut usize,
    out: &mut Vec<(String, Vec<u8>)>,
) -> Result<(), InteropError> {
    if depth > limits.max_dir_depth {
        return Err(InteropError::BadFile(
            "слишком глубокая вложенность каталогов в пакете .key".into(),
        ));
    }
    let entries = std::fs::read_dir(dir)
        .map_err(|e| InteropError::BadFile(format!("не удалось открыть {}: {e}", dir.display())))?;
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else { continue };
        // Никогда не переходим по симлинкам (защита от петель и выхода за пределы пакета).
        if ft.is_symlink() {
            continue;
        }
        let p = entry.path();
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else { continue };
        let rel = format!("{prefix}/{name}");
        if ft.is_dir() {
            collect_iwa_dir(
                &p,
                &rel,
                depth + 1,
                limits,
                remaining_unpacked,
                total_entries,
                out,
            )?;
        } else if ft.is_file() && name.to_ascii_lowercase().ends_with(".iwa") {
            *total_entries += 1;
            if *total_entries > limits.max_zip_entries {
                return Err(InteropError::BadFile("в пакете Keynote слишком много файлов".into()));
            }
            let cap = limits.max_single_entry_bytes.min(*remaining_unpacked);
            let bytes = read_file_limited(&p, cap)?;
            *remaining_unpacked -= bytes.len() as u64;
            out.push((rel, bytes));
        }
    }
    Ok(())
}

/// Прочитать стабильный идентификатор `.key` для связки ключей macOS из `.iwpv2`,
/// не распаковывая всю презентацию. Возвращает `None` для незашифрованных файлов.
pub(crate) fn keychain_id_from_path(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.is_dir() {
        let mut enc = EncryptionFiles::default();
        collect_dir_encryption_files(path, &mut enc).ok()?;
        let v = PasswordVerifier::parse(enc.verifier.as_deref()?).ok()?;
        return Some(v.keychain_id());
    }
    let file = std::fs::File::open(path).ok()?;
    let mut zip = ZipArchive::new(file).ok()?;
    for i in 0..zip.len().min(ImportLimits::default().max_zip_entries) {
        let mut entry = zip.by_index(i).ok()?;
        if entry.is_dir() {
            continue;
        }
        let lower = entry.name().ok()?.to_ascii_lowercase();
        if lower.ends_with(".iwpv2") {
            let buf = read_limited(&mut entry, 1024, &lower).ok()?;
            let v = PasswordVerifier::parse(&buf).ok()?;
            return Some(v.keychain_id());
        }
    }
    None
}
