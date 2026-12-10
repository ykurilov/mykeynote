//! Защита файла паролем: шифрование содержимого .mykey.
use std::io::{Cursor, Read};

use mk_format::*;
use mk_model::*;
use mk_themes::{default_theme, new_presentation};

fn sample() -> Document {
    let mut presentation = new_presentation(default_theme());
    presentation.title = "Секретный доклад".into();
    Document { presentation, media: MediaLibrary::default() }
}

fn protected_bytes(doc: &Document, protection: &Protection) -> Vec<u8> {
    let mut buf = Cursor::new(Vec::new());
    write_document_protected(doc, &mut buf, Some(protection)).unwrap();
    buf.into_inner()
}

fn zip_entry(bytes: &[u8], name: &str) -> Option<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).ok()?;
    let mut f = zip.by_name(name).ok()?;
    let mut out = Vec::new();
    f.read_to_end(&mut out).ok()?;
    Some(out)
}

#[test]
fn opens_with_right_password() {
    let doc = sample();
    let p = Protection::new("пароль 123", Some("любимое слово".into())).unwrap();
    let bytes = protected_bytes(&doc, &p);
    let (back, protection) = read_document_with_password(Cursor::new(bytes), Some("пароль 123")).unwrap();
    assert_eq!(back.presentation, doc.presentation);
    let protection = protection.expect("защита открытого файла известна");
    assert_eq!(protection.password(), "пароль 123");
    assert_eq!(protection.hint.as_deref(), Some("любимое слово"));
    assert_eq!(protection.keychain_id, p.keychain_id, "id в связке ключей сохраняется в файле");
}

#[test]
fn without_password_reports_password_required_with_hint() {
    let p = Protection::new("secret", Some("кот".into())).unwrap();
    let bytes = protected_bytes(&sample(), &p);
    match read_document(Cursor::new(bytes.clone())) {
        Err(FormatError::PasswordRequired { hint }) => assert_eq!(hint.as_deref(), Some("кот")),
        other => panic!("ожидали PasswordRequired, получили {other:?}"),
    }
    assert!(matches!(read_document_with_password(Cursor::new(bytes), None), Err(FormatError::PasswordRequired { .. })));
}

#[test]
fn wrong_password_is_refused_and_distinct() {
    let p = Protection::new("secret", None).unwrap();
    let bytes = protected_bytes(&sample(), &p);
    match read_document_with_password(Cursor::new(bytes), Some("Secret")) {
        Err(FormatError::WrongPassword { hint }) => assert_eq!(hint, None),
        other => panic!("ожидали WrongPassword, получили {other:?}"),
    }
}

#[test]
fn inspect_tells_encrypted_files_and_hint() {
    let p = Protection::new("secret", Some("подсказка".into())).unwrap();
    let info = inspect(Cursor::new(protected_bytes(&sample(), &p))).unwrap();
    assert!(info.encrypted);
    assert_eq!(info.hint.as_deref(), Some("подсказка"));
    assert_eq!(info.keychain_id.as_deref(), Some(p.keychain_id.as_str()));

    let mut plain = Cursor::new(Vec::new());
    write_document(&sample(), &mut plain).unwrap();
    let info = inspect(Cursor::new(plain.into_inner())).unwrap();
    assert!(!info.encrypted);
    assert_eq!(info.hint, None);
}

#[test]
fn encrypted_file_has_recognizable_header_and_no_plaintext() {
    let p = Protection::new("secret-password", Some("hint".into())).unwrap();
    let bytes = protected_bytes(&sample(), &p);
    assert_eq!(zip_entry(&bytes, "mimetype").unwrap(), MIME_TYPE.as_bytes(), "тип файла тот же — Finder и приложение узнают его");
    let header: serde_json::Value = serde_json::from_slice(&zip_entry(&bytes, "encryption.json").expect("есть заголовок шифрования")).unwrap();
    assert_eq!(header["format"], "mykeynote-encrypted");
    assert_eq!(header["scheme"], 1);
    assert_eq!(header["kdf"]["algorithm"], "argon2id");
    assert_eq!(header["cipher"], "xchacha20poly1305");
    assert!(zip_entry(&bytes, "presentation.json").is_none(), "открытого содержимого нет");
    let haystack = String::from_utf8_lossy(&bytes);
    assert!(!haystack.contains("secret-password"), "пароль не попадает в файл");
    let payload = zip_entry(&bytes, "payload.bin").unwrap();
    assert!(!String::from_utf8_lossy(&payload).contains("Секретный"), "содержимое зашифровано");
}

#[test]
fn tampered_payload_is_detected_as_corruption() {
    let p = Protection::new("secret", None).unwrap();
    let bytes = protected_bytes(&sample(), &p);
    let header = zip_entry(&bytes, "encryption.json").unwrap();
    let mut payload = zip_entry(&bytes, "payload.bin").unwrap();
    let mid = payload.len() / 2;
    payload[mid] ^= 0x01;
    let forged = rebuild(&[("mimetype", MIME_TYPE.as_bytes()), ("encryption.json", &header), ("payload.bin", &payload)]);
    assert!(matches!(read_document_with_password(Cursor::new(forged), Some("secret")), Err(FormatError::Corrupted(_))));
}

#[test]
fn tampered_header_is_detected() {
    let p = Protection::new("secret", Some("old hint".into())).unwrap();
    let bytes = protected_bytes(&sample(), &p);
    let header = String::from_utf8(zip_entry(&bytes, "encryption.json").unwrap()).unwrap().replace("old hint", "new hint");
    let payload = zip_entry(&bytes, "payload.bin").unwrap();
    let forged = rebuild(&[("mimetype", MIME_TYPE.as_bytes()), ("encryption.json", header.as_bytes()), ("payload.bin", &payload)]);
    assert!(matches!(read_document_with_password(Cursor::new(forged), Some("secret")), Err(FormatError::Corrupted(_))));
}

#[test]
fn file_without_password_is_unchanged() {
    let doc = sample();
    let mut a = Cursor::new(Vec::new());
    write_document(&doc, &mut a).unwrap();
    let mut b = Cursor::new(Vec::new());
    write_document_protected(&doc, &mut b, None).unwrap();
    let (a, b) = (a.into_inner(), b.into_inner());
    assert!(zip_entry(&b, "encryption.json").is_none());
    assert_eq!(zip_entry(&a, "presentation.json"), zip_entry(&b, "presentation.json"));
    let (back, protection) = read_document_with_password(Cursor::new(b), Some("лишний пароль не мешает")).unwrap();
    assert_eq!(back.presentation, doc.presentation);
    assert!(protection.is_none());
}

#[test]
fn change_and_remove_password_on_disk() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("deck.mykey");
    let doc = sample();
    let first = Protection::new("one", None).unwrap();
    save_to_path_protected(&doc, &path, Some(&first)).unwrap();

    // Смена: старый не подходит, новый подходит, id связки ключей тот же.
    let (_, opened) = load_from_path_with_password(&path, Some("one")).unwrap();
    let changed = opened.unwrap().with_password("two", Some("второй".into())).unwrap();
    save_to_path_protected(&doc, &path, Some(&changed)).unwrap();
    assert!(matches!(load_from_path_with_password(&path, Some("one")), Err(FormatError::WrongPassword { .. })));
    let (_, opened) = load_from_path_with_password(&path, Some("two")).unwrap();
    assert_eq!(opened.unwrap().keychain_id, first.keychain_id);

    // Снятие: файл снова обычный и открывается старым способом.
    save_to_path_protected(&doc, &path, None).unwrap();
    assert!(!inspect_path(&path).unwrap().encrypted);
    assert_eq!(load_from_path(&path).unwrap().presentation, doc.presentation);
}

#[test]
fn empty_password_is_rejected() {
    assert!(Protection::new("", None).is_err());
}

#[test]
fn debug_output_hides_password() {
    let p = Protection::new("very-secret", None).unwrap();
    assert!(!format!("{p:?}").contains("very-secret"));
}

fn rebuild(entries: &[(&str, &[u8])]) -> Vec<u8> {
    use std::io::Write;
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, data) in entries {
        zip.start_file(*name, opts).unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap().into_inner()
}
