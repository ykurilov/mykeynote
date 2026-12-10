//! Вертикальные снимки iPhone в документах, сохранённых до учёта EXIF-поворота: размер снимка
//! записан боком, и рамка, поставленная по нему, растягивает прямой снимок. При открытии такой
//! документ выпрямляется сам — но только там, где человек рамку не трогал.

use std::io::Cursor;
use std::sync::Arc;

use mk_format::*;
use mk_model::*;
use mk_themes::{default_theme, new_presentation};

/// Заголовок JPEG без пикселей: SOI, APP1 с EXIF Orientation, SOF0 с размером, как лежит в файле.
fn jpeg_header(w: u16, h: u16, orientation: u16) -> Vec<u8> {
    let mut tiff = b"MM".to_vec();
    tiff.extend(42u16.to_be_bytes());
    tiff.extend(8u32.to_be_bytes());
    tiff.extend(1u16.to_be_bytes());
    tiff.extend(0x0112u16.to_be_bytes());
    tiff.extend(3u16.to_be_bytes());
    tiff.extend(1u32.to_be_bytes());
    tiff.extend(orientation.to_be_bytes());
    tiff.extend([0, 0]);
    tiff.extend(0u32.to_be_bytes());
    let mut b = vec![0xFF, 0xD8, 0xFF, 0xE1];
    b.extend(((2 + 6 + tiff.len()) as u16).to_be_bytes());
    b.extend(b"Exif\0\0");
    b.extend(tiff);
    b.extend([0xFF, 0xC0, 0x00, 0x11, 0x08]);
    b.extend(h.to_be_bytes());
    b.extend(w.to_be_bytes());
    b.extend([0x03, 0x01, 0x22, 0x00, 0x02, 0x11, 0x01, 0x03, 0x11, 0x01]);
    b.extend([0xFF, 0xD9]);
    b
}

/// Снимок iPhone: в файле 4032×3024 боком, EXIF велит повернуть — на экране 3024×4032.
fn iphone_portrait(orientation: u16) -> Vec<u8> {
    jpeg_header(4032, 3024, orientation)
}

/// Документ, как его сохраняла прежняя версия: размер снимка — как лежит в файле (боком).
fn saved_then_opened(bytes: Vec<u8>, stored: (u32, u32), objects: Vec<SlideObject>) -> (Document, MediaId) {
    let mut presentation = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let id = media.insert(bytes, "image/jpeg", Some(stored));
    let ids: Vec<SlideObject> = objects
        .into_iter()
        .map(|mut o| {
            set_media(&mut o, &id);
            o
        })
        .collect();
    Arc::make_mut(&mut presentation.slides[0]).objects = ids;
    let mut buf = Cursor::new(Vec::new());
    write_document(&Document { presentation, media }, &mut buf).unwrap();
    (read_document(Cursor::new(buf.into_inner())).unwrap(), id)
}

fn set_media(o: &mut SlideObject, id: &MediaId) {
    match &mut o.content {
        ObjectContent::Image(i) => i.media = id.clone(),
        ObjectContent::Group(g) => g.objects.iter_mut().for_each(|c| set_media(c, id)),
        _ => {}
    }
}

fn placeholder_media() -> MediaId {
    let mut m = MediaLibrary::default();
    m.insert(vec![1], "image/png", None)
}

fn picture(frame: Frame) -> SlideObject {
    SlideObject::image(frame, placeholder_media())
}

fn first_frame(doc: &Document) -> Frame {
    doc.presentation.slides[0].objects[0].frame
}

fn assert_frame(got: Frame, x: f64, y: f64, w: f64, h: f64) {
    let ok = (got.x - x).abs() < 1e-6 && (got.y - y).abs() < 1e-6 && (got.width - w).abs() < 1e-6 && (got.height - h).abs() < 1e-6;
    assert!(ok, "рамка {:?}, ждали {x} {y} {w}×{h}", got);
}

#[test]
fn старый_вертикальный_снимок_встаёт_прямо_размер_и_рамка_выпрямлены_вокруг_центра() {
    let (doc, id) = saved_then_opened(iphone_portrait(6), (4032, 3024), vec![picture(Frame::new(100.0, 200.0, 400.0, 300.0))]);
    assert_eq!(doc.media.get(&id).unwrap().info.pixel_size, Some((3024, 4032)), "размер снимка — прямой, как в окне");
    assert_frame(first_frame(&doc), 150.0, 150.0, 300.0, 400.0);
}

#[test]
fn выпрямляется_и_снимок_в_группе_если_остаётся_в_её_рамке() {
    let inner = picture(Frame::new(10.0, 20.0, 80.0, 60.0));
    let group = SlideObject::new(Frame::new(0.0, 0.0, 100.0, 100.0), ObjectContent::Group(GroupObject { objects: vec![inner] }));
    let (doc, _) = saved_then_opened(iphone_portrait(8), (4032, 3024), vec![group]);
    let ObjectContent::Group(g) = &doc.presentation.slides[0].objects[0].content else { panic!("не группа") };
    assert_frame(g.objects[0].frame, 20.0, 10.0, 60.0, 80.0);
}

#[test]
fn рамку_в_группе_которая_вышла_бы_за_группу_не_трогаем() {
    let inner = picture(Frame::new(0.0, 0.0, 80.0, 60.0));
    let group = SlideObject::new(Frame::new(0.0, 0.0, 80.0, 60.0), ObjectContent::Group(GroupObject { objects: vec![inner] }));
    let (doc, id) = saved_then_opened(iphone_portrait(8), (4032, 3024), vec![group]);
    assert_eq!(doc.media.get(&id).unwrap().info.pixel_size, Some((3024, 4032)));
    let top = &doc.presentation.slides[0].objects[0];
    let ObjectContent::Group(g) = &top.content else { panic!("не группа") };
    assert_frame(g.objects[0].frame, 0.0, 0.0, 80.0, 60.0);
    assert_frame(top.frame, 0.0, 0.0, 80.0, 60.0);
}

#[test]
fn рамка_с_rotation_90_не_меняется_а_размер_снимка_выпрямляется() {
    let mut o = picture(Frame::new(100.0, 200.0, 400.0, 300.0));
    o.frame.rotation = 90.0;
    let (doc, id) = saved_then_opened(iphone_portrait(6), (4032, 3024), vec![o]);
    assert_eq!(doc.media.get(&id).unwrap().info.pixel_size, Some((3024, 4032)));
    let f = first_frame(&doc);
    assert_frame(f, 100.0, 200.0, 400.0, 300.0);
    assert_eq!(f.rotation, 90.0);
}

#[test]
fn зеркальная_рамка_выпрямляется() {
    let mut o = picture(Frame::new(100.0, 200.0, 400.0, 300.0));
    o.flip_horizontal = true;
    let (doc, _) = saved_then_opened(iphone_portrait(6), (4032, 3024), vec![o]);
    assert_frame(first_frame(&doc), 150.0, 150.0, 300.0, 400.0);
    assert!(doc.presentation.slides[0].objects[0].flip_horizontal);
}

#[test]
fn выпрямленный_документ_после_сохранения_и_повторного_открытия_не_меняется() {
    let (doc, id) = saved_then_opened(iphone_portrait(6), (4032, 3024), vec![picture(Frame::new(100.0, 200.0, 400.0, 300.0))]);
    let mut buf = Cursor::new(Vec::new());
    write_document(&doc, &mut buf).unwrap();
    let again = read_document(Cursor::new(buf.into_inner())).unwrap();
    assert_eq!(again.media.get(&id).unwrap().info.pixel_size, Some((3024, 4032)));
    assert_eq!(again.presentation, doc.presentation);
}

#[test]
fn рамку_которую_человек_растянул_не_трогаем_а_размер_снимка_выпрямляем() {
    let (doc, id) = saved_then_opened(iphone_portrait(6), (4032, 3024), vec![picture(Frame::new(100.0, 200.0, 400.0, 150.0))]);
    assert_eq!(doc.media.get(&id).unwrap().info.pixel_size, Some((3024, 4032)));
    assert_frame(first_frame(&doc), 100.0, 200.0, 400.0, 150.0);
}

#[test]
fn обрезанный_снимок_не_трогаем() {
    let mut o = picture(Frame::new(100.0, 200.0, 400.0, 300.0));
    if let ObjectContent::Image(i) = &mut o.content {
        i.crop = Some(Crop { left: 0.1, top: 0.0, right: 0.0, bottom: 0.0 });
    }
    let (doc, _) = saved_then_opened(iphone_portrait(6), (4032, 3024), vec![o]);
    assert_frame(first_frame(&doc), 100.0, 200.0, 400.0, 300.0);
}

#[test]
fn документ_с_прямым_размером_не_меняется_даже_если_рамка_лежит_боком() {
    let (doc, id) = saved_then_opened(iphone_portrait(6), (3024, 4032), vec![picture(Frame::new(100.0, 200.0, 400.0, 300.0))]);
    assert_eq!(doc.media.get(&id).unwrap().info.pixel_size, Some((3024, 4032)));
    assert_frame(first_frame(&doc), 100.0, 200.0, 400.0, 300.0);
}

#[test]
fn снимок_без_поворота_на_четверть_не_трогаем() {
    for orientation in [1, 3] {
        let (doc, id) = saved_then_opened(iphone_portrait(orientation), (4032, 3024), vec![picture(Frame::new(100.0, 200.0, 400.0, 300.0))]);
        assert_eq!(doc.media.get(&id).unwrap().info.pixel_size, Some((4032, 3024)), "orientation {orientation}");
        assert_frame(first_frame(&doc), 100.0, 200.0, 400.0, 300.0);
    }
}

fn cropped(frame: Frame, crop: Crop) -> SlideObject {
    let mut o = picture(frame);
    if let ObjectContent::Image(i) = &mut o.content {
        i.crop = Some(crop);
    }
    o
}

fn first_crop(doc: &Document) -> Option<Crop> {
    match &doc.presentation.slides[0].objects[0].content {
        ObjectContent::Image(i) => i.crop,
        _ => None,
    }
}

fn assert_crop(got: Option<Crop>, l: f64, t: f64, r: f64, b: f64) {
    let c = got.expect("обрезка есть");
    let ok = (c.left - l).abs() < 1e-6 && (c.top - t).abs() < 1e-6 && (c.right - r).abs() < 1e-6 && (c.bottom - b).abs() < 1e-6;
    assert!(ok, "обрезка {c:?}, ждали {l} {t} {r} {b}");
}

/// Заполнитель «заполнить» 400×400: снимок боком (4:3) срезан поровну слева и справа на 1/8.
#[test]
fn заполнитель_заполнить_рамка_та_же_обрезка_пересчитана_по_прямому_снимку() {
    let o = cropped(Frame::new(100.0, 100.0, 400.0, 400.0), Crop { left: 0.125, top: 0.0, right: 0.125, bottom: 0.0 });
    let (doc, _) = saved_then_opened(iphone_portrait(6), (4032, 3024), vec![o]);
    assert_frame(first_frame(&doc), 100.0, 100.0, 400.0, 400.0);
    assert_crop(first_crop(&doc), 0.0, 0.125, 0.0, 0.125);
}

#[test]
fn сдвинутая_обрезка_заполнителя_не_тронута() {
    let o = cropped(Frame::new(100.0, 100.0, 400.0, 400.0), Crop { left: 0.2, top: 0.0, right: 0.05, bottom: 0.0 });
    let (doc, _) = saved_then_opened(iphone_portrait(6), (4032, 3024), vec![o]);
    assert_frame(first_frame(&doc), 100.0, 100.0, 400.0, 400.0);
    assert_crop(first_crop(&doc), 0.2, 0.0, 0.05, 0.0);
}

#[test]
fn повёрнутый_заполнитель_не_тронут() {
    let mut o = cropped(Frame::new(100.0, 100.0, 400.0, 400.0), Crop { left: 0.125, top: 0.0, right: 0.125, bottom: 0.0 });
    o.frame.rotation = 30.0;
    let (doc, _) = saved_then_opened(iphone_portrait(6), (4032, 3024), vec![o]);
    assert_crop(first_crop(&doc), 0.125, 0.0, 0.125, 0.0);
}
