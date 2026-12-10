//! Текстовый блок чужого PPTX (`txBox="1"`), как у Keynote 14.5: при импорте рамка
//! облегает текст по высоте и дальше растёт с ним, кроме «уменьшать текст» (`normAutofit`).
//! Край по вертикальной выключке остаётся на месте (сверка Keynote: варианты h0-dot).
mod common;

use std::io::Read;

use mk_interop::{export_pptx, import_pptx};
use mk_model::*;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/python-pptx.pptx");
/// Блок «Надпись» в python-pptx.pptx: 504, 216 пт, 288×72 пт.
const LABEL_SP: &str = r#"<p:sp><p:nvSpPr><p:cNvPr id="10" name="TextBox 9"/>"#;

/// Тот же файл, где «Надпись» заменена блоком 288×240 пт с `bodyPr`.
fn with_text_box(body_pr: &str) -> Vec<u8> {
    with_shape(&text_box_sp(body_pr, ""))
}

/// Блок «Надпись» 504, 216 пт, 288×240 пт; `xfrm_attrs` — например поворот.
fn text_box_sp(body_pr: &str, xfrm_attrs: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="10" name="TextBox 9"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm{xfrm_attrs}><a:off x="6400800" y="2743200"/><a:ext cx="3657600" cy="3048000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody>{body_pr}<a:lstStyle/><a:p><a:r><a:rPr sz="2800"/><a:t>Надпись</a:t></a:r></a:p></p:txBody></p:sp>"#
    )
}

/// python-pptx.pptx, где «Надпись» на слайде 3 заменена фигурой `sp`.
fn with_shape(sp: &str) -> Vec<u8> {
    rewrite(&std::fs::read(FIXTURE).unwrap(), |name, xml| {
        if name != "ppt/slides/slide3.xml" {
            return xml;
        }
        let start = xml.find(LABEL_SP).expect("блок «Надпись»");
        let end = start + xml[start..].find("</p:sp>").unwrap() + "</p:sp>".len();
        format!("{}{sp}{}", &xml[..start], &xml[end..])
    })
}

fn text_box(bytes: &[u8]) -> (Frame, TextContent) {
    let (doc, _) = import_pptx(bytes).unwrap();
    let o = doc.presentation.slides[2].objects.iter().find(|o| o.text_content().is_some_and(|t| t.body.text() == "Надпись")).expect("блок");
    (o.frame, o.text_content().unwrap().clone())
}

#[test]
fn рамка_облегает_текст_и_растёт_с_ним() {
    let (top, t) = text_box(&with_text_box(r#"<a:bodyPr wrap="square" anchor="t"><a:noAutofit/></a:bodyPr>"#));
    assert_eq!(t.autofit, AutoFit::GrowHeight, "растёт по тексту, как у Keynote");
    assert_eq!((top.x, top.y, top.width), (504.0, 216.0, 288.0), "верх и ширина на месте");
    assert!(top.height > 28.0 && top.height < 60.0, "одна строка 28 пт, а не 240: {}", top.height);

    let (mid, _) = text_box(&with_text_box(r#"<a:bodyPr wrap="square" anchor="ctr"><a:noAutofit/></a:bodyPr>"#));
    assert!((mid.y + mid.height / 2.0 - 336.0).abs() < 1e-6, "середина на месте: {mid:?}");
    assert!((mid.height - top.height).abs() < 1e-6);

    let (bottom, _) = text_box(&with_text_box(r#"<a:bodyPr wrap="square" anchor="b"><a:noAutofit/></a:bodyPr>"#));
    assert!((bottom.y + bottom.height - 456.0).abs() < 1e-6, "низ на месте: {bottom:?}");

    // Без autofit в bodyPr и со spAutoFit — так же.
    for body_pr in [r#"<a:bodyPr wrap="square"/>"#, r#"<a:bodyPr wrap="square"><a:spAutoFit/></a:bodyPr>"#] {
        let (f, t) = text_box(&with_text_box(body_pr));
        assert_eq!((t.autofit, f.y, f.height), (AutoFit::GrowHeight, 216.0, top.height), "{body_pr}");
    }
}

#[test]
fn уменьшать_текст_оставляет_рамку() {
    let (f, t) = text_box(&with_text_box(r#"<a:bodyPr wrap="square"><a:normAutofit/></a:bodyPr>"#));
    assert_eq!(t.autofit, AutoFit::ShrinkText);
    assert_eq!((f.y, f.height), (216.0, 240.0));
}

/// Повёрнутый на 90° по часовой блок: верх рамки справа, он и остаётся на месте.
#[test]
fn повёрнутый_блок_держит_свой_верх() {
    let (plain, _) = text_box(&with_text_box(r#"<a:bodyPr wrap="square" anchor="t"><a:noAutofit/></a:bodyPr>"#));
    let (f, _) = text_box(&with_shape(&text_box_sp(r#"<a:bodyPr wrap="square" anchor="t"><a:noAutofit/></a:bodyPr>"#, r#" rot="5400000""#)));
    assert_eq!(f.rotation, 90.0);
    assert!((f.height - plain.height).abs() < 1e-6);
    // Середина уходит к правому краю повёрнутой рамки: x + w/2 + h/2 у новой = у старой (648 + 120).
    let (cx, cy) = (f.x + f.width / 2.0, f.y + f.height / 2.0);
    assert!((cx + f.height / 2.0 - 768.0).abs() < 1e-6 && (cy - 336.0).abs() < 1e-6, "{f:?}");
}

/// Блок в группе: рамка группы снова охватывает его.
#[test]
fn рамка_группы_охватывает_сжатый_блок() {
    let sp = text_box_sp(r#"<a:bodyPr wrap="square" anchor="t"><a:noAutofit/></a:bodyPr>"#, "");
    let grp = format!(
        r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="20" name="Группа"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="6400800" y="2743200"/><a:ext cx="3657600" cy="3048000"/><a:chOff x="6400800" y="2743200"/><a:chExt cx="3657600" cy="3048000"/></a:xfrm></p:grpSpPr>{sp}</p:grpSp>"#
    );
    let (doc, _) = import_pptx(&with_shape(&grp)).unwrap();
    let g = doc.presentation.slides[2].objects.iter().find(|o| o.name.as_deref() == Some("Группа")).expect("группа");
    let ObjectContent::Group(inner) = &g.content else { unreachable!() };
    let child = inner.objects[0].frame;
    assert!(child.height < 60.0, "{child:?}");
    for (g, c) in [(g.frame.x, child.x), (g.frame.y, child.y), (g.frame.width, child.width), (g.frame.height, child.height)] {
        assert!((g - c).abs() < 1e-6, "{:?} против {child:?}", g);
    }
}

/// Без переноса строк (`wrap="none"`) Keynote сужает блок по тексту от левого края (h0-dot v5: 560 → 527 пт).
#[test]
fn без_переноса_блок_сужается_по_тексту() {
    let (f, t) = text_box(&with_text_box(r#"<a:bodyPr wrap="none" anchor="t"><a:noAutofit/></a:bodyPr>"#));
    assert_eq!(t.auto_width, Some(true));
    assert_eq!((f.x, f.y), (504.0, 216.0));
    assert!(f.width > 100.0 && f.width < 200.0, "«Надпись» 28 пт уже 288 пт: {f:?}");
}

/// Прямоугольник без заливки и линии с текстом Keynote открывает текстовым блоком (h0-dot v7, v8),
/// а с заливкой — фигурой.
#[test]
fn прямоугольник_без_заливки_становится_текстом() {
    let plain = text_box_sp(r#"<a:bodyPr wrap="square"><a:noAutofit/></a:bodyPr>"#, "").replace(r#"<p:cNvSpPr txBox="1"/>"#, "<p:cNvSpPr/>");
    let (f, t) = text_box(&with_shape(&plain));
    assert_eq!((t.role, t.autofit), (TextRole::TextBox, AutoFit::GrowHeight));
    assert!(f.height < 60.0, "{f:?}");

    let filled = plain.replace("<a:noFill/>", r#"<a:solidFill><a:srgbClr val="FFCC00"/></a:solidFill>"#);
    let (doc, _) = import_pptx(&with_shape(&filled)).unwrap();
    let o = doc.presentation.slides[2].objects.iter().find(|o| o.text_content().is_some_and(|t| t.body.text() == "Надпись")).unwrap();
    assert!(matches!(o.content, ObjectContent::Shape(_)), "фигура с заливкой остаётся фигурой");
    assert_eq!(o.frame.height, 240.0);
}

/// Свой файл MyKeynote возвращает блок как был: высота и «не растёт» — из файла.
#[test]
fn свой_файл_хранит_рамку() {
    let mut doc = common::sample_document();
    let mut text = TextContent::new(TextRole::TextBox, "Надпись");
    text.autofit = AutoFit::None;
    let frame = Frame::new(100.0, 100.0, 400.0, 300.0);
    let slide = std::sync::Arc::make_mut(&mut doc.presentation.slides[0]);
    slide.objects.push(SlideObject::new(frame, ObjectContent::Text(TextObject { text, fill: Fill::None, stroke: None })));
    let (back, _) = import_pptx(&export_pptx(&doc).unwrap()).unwrap();
    let o = back.presentation.slides[0].objects.iter().find(|o| o.text_content().is_some_and(|t| t.body.text() == "Надпись")).unwrap();
    assert_eq!((o.frame.height, o.text_content().unwrap().autofit), (300.0, AutoFit::None));
}

/// Пакет, где каждая часть XML переписана `edit(имя, текст)`.
fn rewrite(bytes: &[u8], edit: impl Fn(&str, String) -> String) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let name = f.name().unwrap().to_string();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        if name.ends_with(".xml") {
            data = edit(&name, String::from_utf8(data).unwrap()).into_bytes();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut out, &data).unwrap();
    }
    out.finish().unwrap().into_inner()
}
