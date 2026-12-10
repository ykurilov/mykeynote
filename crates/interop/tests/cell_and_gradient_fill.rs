//! Ячейка таблицы с картинкой и сложными заливками в PPTX и PDF;
//! маркер середины «Сложной заливки градиентом» при выгрузке.
use std::io::Read;
use std::sync::{Arc, OnceLock};

use mk_interop::{export_pdf, export_pptx, import_pptx, PdfOptions};
use mk_model::*;
use mk_render::FontLibrary;
use mk_themes::{default_theme, layout_ids, new_presentation};

fn fonts() -> &'static FontLibrary {
    static FONTS: OnceLock<FontLibrary> = OnceLock::new();
    FONTS.get_or_init(FontLibrary::bundled_only)
}

fn png(w: u32, h: u32) -> Vec<u8> {
    let mut buf = Vec::new();
    let img = image::RgbaImage::from_pixel(w, h, image::Rgba([200, 30, 30, 255]));
    image::DynamicImage::ImageRgba8(img).write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png).unwrap();
    buf
}

fn stop(offset: f64, color: Color, midpoint: Option<f64>) -> GradientStop {
    GradientStop { offset, color, midpoint }
}

/// Слайд с таблицей 1×2: в первой ячейке картинка, во второй сложный градиент с серединой.
fn table_doc() -> (Document, MediaId) {
    let mut p = new_presentation(default_theme());
    p.slides = Vec::new();
    let mut doc = Document { presentation: p, media: MediaLibrary::default() };
    let media = doc.media.insert(png(37, 23), "image/png", Some((37, 23)));
    let mut a = TableCell::new("a");
    a.fill = Fill::Image { media: media.clone(), fit: ImageFit::Tile, scale: Some(0.5), tint: None };
    let mut b = TableCell::new("b");
    b.fill = Fill::LinearGradient { angle: 0.0, stops: vec![stop(0.0, Color::rgb(255, 0, 0), Some(0.2)), stop(1.0, Color::rgb(0, 0, 255), None)] };
    let table = SlideObject::new(
        Frame::new(100.0, 100.0, 600.0, 200.0),
        ObjectContent::Table(TableObject { columns: vec![300.0, 300.0], rows: vec![TableRow { height: 200.0, cells: vec![a, b] }], ..TableObject::new(Vec::new(), Vec::new()) }),
    );
    let mut s = Slide::new(layout_ids::BLANK.into());
    s.objects = vec![table];
    doc.presentation.slides.push(Arc::new(s));
    (doc, media)
}

fn slide_xml(bytes: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    zip.by_name("ppt/slides/slide1.xml").unwrap().read_to_string(&mut xml).unwrap();
    xml
}

fn cells(doc: &Document) -> Vec<TableCell> {
    let ObjectContent::Table(t) = &doc.presentation.slides[0].objects[0].content else { panic!("не таблица") };
    t.rows.iter().flat_map(|r| r.cells.clone()).collect()
}

#[test]
fn картинка_в_ячейке_уходит_в_pptx_и_возвращается() {
    let (doc, _) = table_doc();
    let bytes = export_pptx(&doc).unwrap();
    let xml = slide_xml(&bytes);
    let tc = &xml[xml.find("<a:tc").expect("ячейка")..];
    let first = &tc[..tc.find("</a:tc>").unwrap()];
    assert!(first.contains("<a:blipFill") && first.contains("<a:tile"), "в первой ячейке картинка мозаикой: {first}");
    let (back, _) = import_pptx(&bytes).unwrap();
    let Fill::Image { fit, .. } = &cells(&back)[0].fill else { panic!("картинка не вернулась: {:?}", cells(&back)[0].fill) };
    assert_eq!(*fit, ImageFit::Tile);
}

#[test]
fn середина_градиента_в_ячейке_уходит_в_pptx_точками() {
    let (doc, _) = table_doc();
    let xml = slide_xml(&export_pptx(&doc).unwrap());
    let grad = &xml[xml.find("<a:gradFill").expect("градиент в ячейке")..];
    let grad = &grad[..grad.find("</a:gradFill>").unwrap()];
    assert!(grad.matches("<a:gs ").count() > 2, "середина 0.2 даёт промежуточные точки: {grad}");
    assert!(grad.contains(r#"pos="20000""#), "половина цвета ровно в маркере");
}

#[test]
fn картинка_в_ячейке_встроена_в_pdf() {
    let (doc, _) = table_doc();
    let pdf = export_pdf(&doc, fonts(), &PdfOptions::default()).unwrap();
    let d = lopdf::Document::load_mem(&pdf).unwrap();
    let widths: Vec<i64> = d
        .objects
        .values()
        .filter_map(|o| o.as_stream().ok())
        .filter(|s| s.dict.get(b"Subtype").and_then(|v| v.as_name()).map(|n| n == b"Image").unwrap_or(false))
        .filter_map(|s| s.dict.get(b"Width").ok()?.as_i64().ok())
        .collect();
    assert!(widths.contains(&37), "картинка ячейки 37 px встроена: {widths:?}");
}

#[test]
fn середина_градиента_фигуры_в_pdf_и_svg() {
    let fill = Fill::LinearGradient { angle: 0.0, stops: vec![stop(0.0, Color::rgb(255, 0, 0), Some(0.2)), stop(1.0, Color::rgb(0, 0, 255), None)] };
    let mut p = new_presentation(default_theme());
    let mut s = Slide::new(layout_ids::BLANK.into());
    s.objects = vec![SlideObject::shape(Frame::new(0.0, 0.0, 1000.0, 200.0), ShapeGeometry::Rectangle, fill)];
    p.slides = vec![Arc::new(s)];
    let doc = Document { presentation: p, media: MediaLibrary::default() };
    let pdf = export_pdf(&doc, fonts(), &PdfOptions::default()).unwrap();
    assert!(!pdf.is_empty());
    let scene = mk_render::slide_scene(&doc.presentation, &doc.presentation.slides[0], fonts(), &mk_render::SceneOptions::default());
    let svg = mk_render::scene_to_svg(&scene, &doc.media, fonts(), &mk_render::SvgOptions::default());
    assert!(svg.matches("<stop ").count() > 2, "середина даёт промежуточные точки в отрисовке");
}
