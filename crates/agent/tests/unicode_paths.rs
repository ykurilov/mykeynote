//! Пути с «й», «ё» и другими составными буквами: macOS отдаёт их то одним
//! символом (NFC), то буквой с отдельной надстрочной меткой (NFD). Один и тот
//! же файл должен находиться при любой записи пути.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::{Origin, Workspace};
use mk_render::FontLibrary;

fn console() -> Console {
    Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()))
}

fn call(c: &Console, tool: &str, args: Value) -> String {
    let out = c.call(&ToolCall::new(tool, args));
    assert!(!out.is_error, "{tool} вернул ошибку: {}", out.text());
    out.text()
}

/// «й» одним символом и «и» + знак краткости.
const NFC: &str = "Дизайн-система_эфира.mykey";
const NFD: &str = "Дизаи\u{306}н-система_эфира.mykey";

fn saved_file() -> (tempfile::TempDir, std::path::PathBuf) {
    assert_ne!(NFC, NFD);
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("презентация");
    std::fs::create_dir(&folder).unwrap();
    let ws = Workspace::new();
    let d = ws.create_document(None);
    ws.save(&d, Some(folder.join(NFC)), Origin::Agent).unwrap();
    (dir, folder)
}

#[test]
fn doc_by_path_finds_the_file_in_either_form() {
    let (_dir, folder) = saved_file();
    let c = console();
    for (opened, asked) in [(NFD, NFC), (NFC, NFD)] {
        let opened = folder.join(opened).to_string_lossy().into_owned();
        let asked = folder.join(asked).to_string_lossy().into_owned();
        call(&c, "open_document", json!({ "path": opened }));
        let out = call(&c, "read", json!({ "doc": asked }));
        assert!(!out.is_empty());
        let again = call(&c, "open_document", json!({ "path": asked }));
        assert!(again.starts_with("already open"), "{again}");
        assert_eq!(c.workspace().documents().len(), 1, "тот же файл — тот же документ");
        for d in c.workspace().documents() {
            c.workspace().close(&d.id).unwrap();
        }
    }
}

#[test]
fn workspace_opens_one_document_per_file_in_either_form() {
    let (_dir, folder) = saved_file();
    let ws = Workspace::new();
    let a = ws.open_file(&folder.join(NFD), Origin::Agent).unwrap();
    let b = ws.open_file(&folder.join(NFC), Origin::Agent).unwrap();
    assert_eq!(a, b);
    let path = ws.summary(&a).unwrap().path.unwrap();
    assert!(path.ends_with(NFC), "путь хранится так, как имя лежит на диске: {path:?}");
}

#[test]
fn saving_to_the_same_file_in_the_other_form_keeps_one_file() {
    let (_dir, folder) = saved_file();
    let ws = Workspace::new();
    let d = ws.open_file(&folder.join(NFC), Origin::Agent).unwrap();
    ws.save(&d, Some(folder.join(NFD)), Origin::Agent).unwrap();
    let names: Vec<_> = std::fs::read_dir(&folder).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name()).collect();
    assert_eq!(names.len(), 1, "{names:?}");
    assert!(ws.summary(&d).unwrap().path.unwrap().ends_with(NFC));
}

/// Имя на диске в форме NFD (флешка, сетевой диск, старый HFS+): ядро хранит
/// и пишет именно его, NFC — только для сравнения. Иначе на дисках, где
/// формы различаются, файл не откроется, а «Сохранить» создаст второй.
#[test]
fn the_real_disk_name_is_kept_and_saved_to() {
    let dir = tempfile::tempdir().unwrap();
    let ws = Workspace::new();
    let d = ws.create_document(None);
    ws.save(&d, Some(dir.path().join(NFD)), Origin::Agent).unwrap();
    ws.close(&d).unwrap();
    let on_disk: Vec<_> = std::fs::read_dir(dir.path()).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(on_disk, [NFD], "файл записан с именем в форме NFD");

    let a = ws.open_file(&dir.path().join(NFC), Origin::Agent).unwrap();
    let stored = ws.summary(&a).unwrap().path.unwrap();
    assert!(stored.ends_with(NFD), "хранится имя с диска, а не NFC: {stored:?}");
    assert_eq!(ws.open_file(&dir.path().join(NFD), Origin::Agent).unwrap(), a, "сравнение — в одной форме");
    ws.save(&a, None, Origin::Agent).unwrap();
    ws.save(&a, Some(dir.path().join(NFC)), Origin::Agent).unwrap();
    let names: Vec<_> = std::fs::read_dir(dir.path()).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names, [NFD], "тот же файл, второго нет");
    assert!(ws.summary(&a).unwrap().path.unwrap().ends_with(NFD));

    let c = console();
    call(&c, "open_document", json!({ "path": dir.path().join(NFC).to_string_lossy() }));
    let again = call(&c, "open_document", json!({ "path": dir.path().join(NFD).to_string_lossy() }));
    assert!(again.starts_with("already open"), "{again}");
}
