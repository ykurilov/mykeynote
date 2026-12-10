//! Единицы PPTX как у Keynote: точка слайда = пункт = 12700 EMU; свои старые файлы (6350) — по метке.
mod common;

use std::io::{Read, Write};

use common::*;
use mk_interop::{export_pptx, import_pptx};

fn part(bytes: &[u8], name: &str) -> String {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut s = String::new();
    zip.by_name(name).unwrap().read_to_string(&mut s).unwrap();
    s
}

/// Копия пакета, где части `edits` заменены правкой своего текста.
fn edit_parts(bytes: &[u8], edits: &[(&str, &dyn Fn(String) -> String)]) -> Vec<u8> {
    let mut src = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for i in 0..src.len() {
        let mut f = src.by_index(i).unwrap();
        let name = f.name().unwrap_or_default().to_string();
        let mut buf = Vec::new();
        f.read_to_end(&mut buf).unwrap();
        if let Some((_, edit)) = edits.iter().find(|(n, _)| *n == name) {
            buf = edit(String::from_utf8(buf).unwrap()).into_bytes();
        }
        out.start_file(&name, zip::write::SimpleFileOptions::default()).unwrap();
        out.write_all(&buf).unwrap();
    }
    out.finish().unwrap().into_inner()
}

fn without_units_mark(xml: String) -> String {
    let start = xml.find("<p:ext uri=\"{3B7E2C51").expect("метка единиц");
    let end = start + xml[start..].find("</p:ext>").unwrap() + "</p:ext>".len();
    format!("{}{}", &xml[..start], &xml[end..])
}

fn with_slide_size(xml: String, cx: i64, cy: i64) -> String {
    let start = xml.find("<p:sldSz").unwrap();
    let end = start + xml[start..].find("/>").unwrap() + 2;
    format!("{}<p:sldSz cx=\"{cx}\" cy=\"{cy}\"/>{}", &xml[..start], &xml[end..])
}

#[test]
fn export_writes_a_point_as_12700_emu_with_our_units_mark() {
    let doc = sample_document();
    let size = doc.presentation.slide_size;
    let pres = part(&export_pptx(&doc).unwrap(), "ppt/presentation.xml");
    let cx = (size.width * 12_700.0).round() as i64;
    let cy = (size.height * 12_700.0).round() as i64;
    assert!(pres.contains(&format!("<p:sldSz cx=\"{cx}\" cy=\"{cy}\"/>")), "{pres}");
    assert!(pres.contains("emuPerPoint=\"12700\""), "{pres}");
}

#[test]
fn foreign_widescreen_opens_as_960_by_540_like_keynote() {
    let bytes = export_pptx(&sample_document()).unwrap();
    let foreign = edit_parts(&bytes, &[
        ("ppt/presentation.xml", &|x| with_slide_size(without_units_mark(x), 12_192_000, 6_858_000)),
        ("docProps/app.xml", &|x| x.replace("<Application>MyKeynote</Application>", "<Application>Microsoft Office PowerPoint</Application>")),
    ]);
    let (doc, _) = import_pptx(&foreign).unwrap();
    let s = doc.presentation.slide_size;
    assert_eq!((s.width, s.height), (960.0, 540.0));
}

#[test]
fn our_file_before_the_mark_still_opens_at_6350_emu_per_point() {
    let bytes = export_pptx(&sample_document()).unwrap();
    let old = edit_parts(&bytes, &[("ppt/presentation.xml", &|x| with_slide_size(without_units_mark(x), 12_192_000, 6_858_000))]);
    let (doc, _) = import_pptx(&old).unwrap();
    let s = doc.presentation.slide_size;
    assert_eq!((s.width, s.height), (1920.0, 1080.0));
}

#[test]
fn slide_size_outside_powerpoint_limits_is_clamped_and_reported() {
    let bytes = export_pptx(&sample_document()).unwrap();
    // 1 EMU → 1 дюйм (72 точки) → 100 точек инспектора; 2^40 → 56 дюймов = 4032 точки.
    for (cx, cy, want) in [(1_i64, 1_i64, (100.0, 100.0)), (1_i64 << 40, 1_i64 << 40, (4032.0, 4032.0))] {
        let odd = edit_parts(&bytes, &[("ppt/presentation.xml", &|x| with_slide_size(x, cx, cy))]);
        let (doc, report) = import_pptx(&odd).unwrap();
        let s = doc.presentation.slide_size;
        assert_eq!((s.width, s.height), want, "{cx}×{cy}");
        assert!(report.skipped.iter().any(|l| l.contains("Размер слайда")), "{cx}: {:?}", report.skipped);
    }
}

#[test]
fn absurd_units_mark_reads_the_file_as_foreign() {
    let bytes = export_pptx(&sample_document()).unwrap();
    let with_mark = |mark: &'static str| {
        let odd = edit_parts(&bytes, &[("ppt/presentation.xml", &move |x: String| with_slide_size(x.replace("emuPerPoint=\"12700\"", &format!("emuPerPoint=\"{mark}\"")), 12_192_000, 6_858_000))]);
        let s = import_pptx(&odd).unwrap().0.presentation.slide_size;
        (s.width, s.height)
    };
    // Контроль: годная метка действует.
    assert_eq!(with_mark("6350"), (1920.0, 1080.0));
    for mark in ["1e-9", "1000", "100000"] {
        assert_eq!(with_mark(mark), (960.0, 540.0), "метка {mark}");
    }
}

/// Подсказки заполнителей титульного макета («Заголовок презентации» и пр.): заголовок, подзаголовок, текст.
fn title_layout_prompts(doc: &mk_model::Document) -> (String, String, String) {
    use mk_model::PlaceholderKind as K;
    let layout = doc.presentation.theme.layouts.iter()
        .find(|l| l.placeholders().any(|o| o.placeholder == Some(K::Subtitle)) && l.placeholders().any(|o| o.placeholder == Some(K::Body)))
        .expect("титульный макет");
    let text = |k| layout.placeholders().find(|o| o.placeholder == Some(k)).and_then(|o| o.text_content()).map(|t| t.body.text()).unwrap_or_default();
    (text(K::Title), text(K::Subtitle), text(K::Body))
}

#[test]
fn foreign_file_shows_custom_theme_and_double_click_prompts_like_keynote() {
    let bytes = export_pptx(&sample_document()).unwrap();
    let foreign = edit_parts(&bytes, &[
        ("ppt/presentation.xml", &|x| without_units_mark(x)),
        ("docProps/app.xml", &|x| x.replace("<Application>MyKeynote</Application>", "<Application>Microsoft Office PowerPoint</Application>")),
    ]);
    let (doc, _) = import_pptx(&foreign).unwrap();
    assert_eq!(doc.presentation.theme.name, "Пользовательская тема");
    assert!(doc.presentation.theme.custom, "чужая тема помечена флагом, фронт узнаёт её не по имени");
    // Keynote 14: пустые заголовок и подзаголовок — «Нажмите дважды», нижнее поле («Автор и дата») — пустое.
    assert_eq!(title_layout_prompts(&doc), ("Нажмите дважды".into(), "Нажмите дважды".into(), String::new()));
    // Наш экспорт такого документа и его импорт сохраняют «Пользовательскую тему» с меткой.
    let (again, _) = import_pptx(&export_pptx(&doc).unwrap()).unwrap();
    assert_eq!(again.presentation.theme.name, "Пользовательская тема");
    assert!(again.presentation.theme.custom, "метка «Пользовательской темы» переживает свой экспорт и импорт");
}

#[test]
fn own_file_keeps_theme_name_and_prompts() {
    let original = sample_document();
    let (doc, _) = import_pptx(&export_pptx(&original).unwrap()).unwrap();
    assert_eq!(doc.presentation.theme.name, original.presentation.theme.name);
    assert!(!doc.presentation.theme.custom);
    assert_eq!(title_layout_prompts(&doc), title_layout_prompts(&original));
    assert_ne!(title_layout_prompts(&doc).0, "Нажмите дважды");
}
