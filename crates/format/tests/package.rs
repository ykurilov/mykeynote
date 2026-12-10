//! «Пакет» (Файл › Дополнения › Изменить тип файла): та же презентация, но не
//! ZIP, а папка с теми же частями. Finder показывает её одним файлом.
use mk_format::*;
use mk_model::*;
use mk_themes::{default_theme, new_presentation};

fn png_bytes() -> Vec<u8> {
    vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06,
        0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D,
        0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ]
}

fn doc_with_image() -> (Document, MediaId) {
    let mut presentation = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let used = media.insert(png_bytes(), "image/png", Some((1, 1)));
    let slide = std::sync::Arc::make_mut(&mut presentation.slides[0]);
    slide.objects.push(SlideObject::image(Frame::new(0.0, 0.0, 100.0, 100.0), used.clone()));
    (Document { presentation, media }, used)
}

fn names_in(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn package_is_a_folder_with_the_same_parts() {
    let (doc, used) = doc_with_image();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Доклад.mykey");
    save_to_path_as(&doc, &path, None, FileKind::Package).unwrap();
    assert!(path.is_dir(), "пакет — папка");
    assert_eq!(std::fs::read(path.join("mimetype")).unwrap(), MIME_TYPE.as_bytes());
    assert!(path.join("manifest.json").is_file());
    assert!(path.join("presentation.json").is_file());
    assert!(path.join("media").join(format!("{used}.png")).is_file());
    assert_eq!(file_kind_of(&path), Some(FileKind::Package));
    let back = load_from_path(&path).unwrap();
    assert_eq!(back.presentation, doc.presentation);
    assert_eq!(back.media.get(&used).unwrap().bytes.as_ref(), png_bytes().as_slice());
    assert!(!inspect_path(&path).unwrap().encrypted);
    assert_eq!(names_in(dir.path()), ["Доклад.mykey"], "временных папок не осталось");
}

#[test]
fn single_file_is_the_default_kind() {
    let (doc, _) = doc_with_image();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.mykey");
    save_to_path(&doc, &path).unwrap();
    assert_eq!(file_kind_of(&path), Some(FileKind::SingleFile));
    assert_eq!(file_kind_of(&dir.path().join("нет.mykey")), None);
    assert_eq!(FileKind::default(), FileKind::SingleFile);
}

#[test]
fn kind_switches_back_and_forth_at_the_same_path() {
    let (doc, _) = doc_with_image();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Доклад.mykey");
    save_to_path_as(&doc, &path, None, FileKind::SingleFile).unwrap();
    save_to_path_as(&doc, &path, None, FileKind::Package).unwrap();
    assert!(path.is_dir(), "файл стал пакетом");
    save_to_path_as(&doc, &path, None, FileKind::Package).unwrap();
    assert!(path.is_dir(), "пакет пересохранён поверх пакета");
    save_to_path_as(&doc, &path, None, FileKind::SingleFile).unwrap();
    assert!(path.is_file(), "пакет снова стал одним файлом");
    assert_eq!(load_from_path(&path).unwrap().presentation, doc.presentation);
    assert_eq!(names_in(dir.path()), ["Доклад.mykey"], "ни временных, ни отложенных копий");
}

#[test]
fn package_with_password_keeps_only_sealed_parts() {
    let (doc, _) = doc_with_image();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Тайна.mykey");
    let protection = Protection::new("секрет", Some("кот".into())).unwrap();
    save_to_path_as(&doc, &path, Some(&protection), FileKind::Package).unwrap();
    assert!(path.is_dir());
    assert!(!path.join("presentation.json").exists(), "содержимое не лежит открыто");
    let info = inspect_path(&path).unwrap();
    assert!(info.encrypted);
    assert_eq!(info.hint.as_deref(), Some("кот"));
    assert!(matches!(load_from_path(&path), Err(FormatError::PasswordRequired { .. })));
    let (back, again) = load_from_path_with_password(&path, Some("секрет")).unwrap();
    assert_eq!(back.presentation, doc.presentation);
    assert!(again.is_some());
}

#[test]
fn foreign_folder_is_not_a_presentation() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Папка.mykey");
    std::fs::create_dir(&path).unwrap();
    std::fs::write(path.join("presentation.json"), "{}").unwrap();
    assert!(matches!(load_from_path(&path), Err(FormatError::NotAPresentation(_))));
    assert!(matches!(inspect_path(&path), Err(FormatError::NotAPresentation(_))));
}

#[test]
fn package_does_not_read_outside_itself() {
    let (doc, used) = doc_with_image();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.mykey");
    save_to_path_as(&doc, &path, None, FileKind::Package).unwrap();
    std::fs::write(dir.path().join("secret.png"), png_bytes()).unwrap();
    let manifest = std::fs::read_to_string(path.join("manifest.json")).unwrap();
    std::fs::write(path.join("manifest.json"), manifest.replace(&used.to_string(), "../../secret")).unwrap();
    assert!(load_from_path(&path).is_err(), "ссылка из пакета наружу не читается");
}

#[test]
fn save_interrupted_between_renames_is_recovered_on_open() {
    let (doc, _) = doc_with_image();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.mykey");
    save_to_path_as(&doc, &path, None, FileKind::Package).unwrap();
    // Сбой после того, как прежний пакет отошёл в сторону, а новый не встал.
    std::fs::rename(&path, dir.path().join(".a.mykey.replaced-77-1")).unwrap();
    assert_eq!(load_from_path(&path).unwrap().presentation, doc.presentation);
    assert!(path.is_dir(), "прежний пакет вернулся на место");
    assert_eq!(names_in(dir.path()), ["a.mykey"]);
}

#[test]
fn version_of_package_keeps_only_format_parts() {
    let (doc, used) = doc_with_image();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.mykey");
    save_to_path_as(&doc, &path, None, FileKind::Package).unwrap();
    std::fs::write(path.join(".DS_Store"), "finder").unwrap();
    std::fs::write(path.join("media").join(".DS_Store"), "finder").unwrap();
    std::fs::write(path.join("заметка.txt"), "чужое").unwrap();
    let copy = dir.path().join("v.mykey");
    copy_as_single_file(&path, &copy).unwrap();
    let mut zip = zip::ZipArchive::new(std::fs::File::open(&copy).unwrap()).unwrap();
    let mut names: Vec<String> = (0..zip.len()).map(|i| zip.by_index(i).unwrap().name().unwrap().to_string()).collect();
    assert_eq!(names[0], "mimetype", "mimetype первым");
    names.sort();
    assert_eq!(names, ["manifest.json".to_string(), format!("media/{used}.png"), "mimetype".into(), "presentation.json".into()]);
    assert_eq!(load_from_path(&copy).unwrap().presentation, doc.presentation);
}
