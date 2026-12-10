//! Импорт презентаций Apple Keynote (.key, формат iWork ’13 / Keynote 6+).
//!
//! Сведения о номерах полей и типов сообщений Protobuf сверены по открытым
//! проектам `obriensp/iWorkFileFormat` и `psobot/keynote-parser` (подробности
//! о лицензиях — в `docs/THIRD_PARTY_LICENSES.md`).

mod animation;
mod chart;
mod comments;
mod crypto;
mod formula;
mod gallery;
mod guides;
mod import;
mod iwa;
mod media;
mod package;
mod shapes;
mod style;
mod table;
mod text;
mod theme;
mod types;
mod wire;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

use mk_model::Document;

use crate::{ImportReport, InteropError};

/// Байты файла `.key` (ZIP-архив) → новый документ и отчёт о потерях.
pub fn import_keynote(bytes: &[u8]) -> Result<(Document, ImportReport), InteropError> {
    import_keynote_with_password(bytes, None)
}

/// Байты защищённого или обычного файла `.key` → новый документ и отчёт о потерях.
pub fn import_keynote_with_password(
    bytes: &[u8],
    password: Option<&str>,
) -> Result<(Document, ImportReport), InteropError> {
    run_guarded(|| {
        let archive = package::KeynoteArchive::from_bytes_with_password(bytes, password)?;
        import::import_archive(&archive, None)
    })
}

/// Путь к `.key` (один ZIP-файл или macOS-пакет-папка) → новый документ и отчёт о потерях.
pub fn import_keynote_path(path: &Path) -> Result<(Document, ImportReport), InteropError> {
    import_keynote_path_with_password(path, None)
}

/// Путь к защищённому или обычному `.key` (ZIP или пакет-папка) → новый документ и отчёт о потерях.
pub fn import_keynote_path_with_password(
    path: &Path,
    password: Option<&str>,
) -> Result<(Document, ImportReport), InteropError> {
    run_guarded(|| {
        let archive = package::KeynoteArchive::from_path_with_password(path, password)?;
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .filter(|s| !s.trim().is_empty());
        import::import_archive(&archive, stem)
    })
}

/// Идентификатор защищённого `.key` для связки ключей macOS (`key-<hex(salt)>`),
/// или `None` для обычных файлов.
pub fn keynote_keychain_id(path: &Path) -> Option<String> {
    package::keychain_id_from_path(path)
}

/// Единая защита от неожиданной паники внутри разбора чужих/битых `.key`.
fn run_guarded<F>(f: F) -> Result<(Document, ImportReport), InteropError>
where
    F: FnOnce() -> Result<(Document, ImportReport), InteropError>,
{
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(res) => res,
        Err(_) => Err(InteropError::BadFile(
            "не удалось разобрать файл Keynote: файл повреждён".into(),
        )),
    }
}

/// Зашифровать `.key` ZIP в формат Keynote 14.5 для интеграционных тестов.
#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub use crypto::encrypt_keynote_zip_for_test;

/// Точка входа для тестов пределов распаковки без выделения гигабайтов памяти.
#[doc(hidden)]
pub fn import_keynote_with_limit(
    bytes: &[u8],
    max_unpacked_bytes: u64,
    max_entries: usize,
) -> Result<(Document, ImportReport), InteropError> {
    run_guarded(|| {
        let mut limits = package::ImportLimits::default();
        limits.max_key_file_bytes = max_unpacked_bytes;
        limits.max_unpacked_bytes = max_unpacked_bytes;
        limits.max_single_entry_bytes = max_unpacked_bytes;
        limits.max_iwa_uncompressed_bytes = max_unpacked_bytes;
        limits.max_zip_entries = max_entries;
        let archive = package::KeynoteArchive::from_bytes_with_limits(bytes, limits)?;
        import::import_archive(&archive, None)
    })
}
