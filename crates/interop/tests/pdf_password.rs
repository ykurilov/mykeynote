//! PDF с паролем документа: без пароля не открывается, с паролем — те же страницы.
use std::sync::OnceLock;

use mk_interop::{export_pdf, protect_pdf, PdfOptions};
use mk_model::*;
use mk_render::FontLibrary;
use mk_themes::{default_theme, new_presentation};

fn plain_pdf() -> Vec<u8> {
    static FONTS: OnceLock<FontLibrary> = OnceLock::new();
    let mut p = new_presentation(default_theme());
    p.title = "Секретный доклад".into();
    export_pdf(&Document { presentation: p, media: MediaLibrary::default() }, FONTS.get_or_init(FontLibrary::bundled_only), &PdfOptions::default()).unwrap()
}

#[test]
fn protected_pdf_needs_the_password() {
    let plain = plain_pdf();
    let protected = protect_pdf(&plain, "пароль 1").unwrap();

    let locked = lopdf::Document::load_mem(&protected).unwrap();
    assert!(locked.is_encrypted(), "PDF зашифрован");
    assert!(!String::from_utf8_lossy(&protected).contains("Секретный"), "название не лежит открыто");
    let with = |p: &str| lopdf::Document::load_mem_with_options(&protected, lopdf::LoadOptions::with_password(p));
    assert!(with("чужой").map_or(true, |d| d.is_encrypted()), "чужой пароль не открывает");

    let opened = with("пароль 1").unwrap();
    assert!(!opened.is_encrypted());
    let original = lopdf::Document::load_mem(&plain).unwrap();
    assert_eq!(opened.get_pages().len(), original.get_pages().len());
}

#[test]
fn empty_password_is_refused() {
    assert!(protect_pdf(&plain_pdf(), "").is_err());
}
