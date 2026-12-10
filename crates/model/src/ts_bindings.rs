//! Типы для фронтенда (`app/src/bindings`, папка из `TS_RS_EXPORT_DIR`). Их пишет один тест
//! на крейт (`export_bindings`): сначала во временную папку своего процесса, потом каждый
//! файл встаёт на место целиком, переименованием. Так параллельные прогоны тестов и `tsc`
//! никогда не видят файл пустым или недописанным: ts-rs сам пишет файл кусками.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use ts_rs::{Config, ExportError};

/// Выгрузить типы (`export` зовёт `T::export_all(cfg)` для каждого) и поставить на место
/// изменившиеся файлы. Возвращает число обновлённых.
pub fn publish(export: impl FnOnce(&Config) -> Result<(), ExportError>) -> usize {
    let target = std::env::var_os("TS_RS_EXPORT_DIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("bindings"));
    static RUN: AtomicU64 = AtomicU64::new(0);
    let staging = std::env::temp_dir().join(format!("mk-ts-bindings-{}-{}", std::process::id(), RUN.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&staging);
    export(&Config::from_env().with_out_dir(&staging)).expect("выгрузка типов ts-rs");
    let updated = place_all(&staging, &staging, &target);
    let _ = std::fs::remove_dir_all(&staging);
    updated
}

fn place_all(root: &Path, dir: &Path, target: &Path) -> usize {
    let mut updated = 0;
    for entry in std::fs::read_dir(dir).expect("временная папка типов") {
        let path = entry.expect("файл типов").path();
        if path.is_dir() {
            updated += place_all(root, &path, target);
            continue;
        }
        let to = target.join(path.strip_prefix(root).expect("файл внутри папки"));
        let text = std::fs::read(&path).expect("выгруженный тип");
        if std::fs::read(&to).ok().as_deref() == Some(&text[..]) {
            continue;
        }
        std::fs::create_dir_all(to.parent().expect("папка типов")).expect("папка типов");
        // Временный файл — рядом (та же файловая система) и не «.ts»: tsc его не читает.
        let name = to.file_name().expect("имя файла").to_string_lossy();
        let tmp = to.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
        std::fs::write(&tmp, &text).expect("запись типа");
        std::fs::rename(&tmp, &to).expect("замена типа");
        updated += 1;
    }
    updated
}
