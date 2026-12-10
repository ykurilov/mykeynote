//! PPTX: тени трёх видов Keynote — туда и обратно, приближение для PowerPoint и строка отчёта.
mod common;

use common::*;
use mk_interop::{export_pptx, export_pptx_with_report, import_pptx};
use mk_model::*;
use std::io::Read;

fn slide_xml(bytes: &[u8], n: usize) -> String {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    zip.by_name(&format!("ppt/slides/slide{n}.xml")).unwrap().read_to_string(&mut xml).unwrap();
    xml
}

fn with_slide(objects: Vec<SlideObject>) -> Document {
    let mut doc = sample_document();
    let mut slide = Slide::new("blank".into());
    slide.objects = objects;
    doc.presentation.slides.push(slide.into());
    doc
}

fn last_slide(doc: &Document) -> &Slide {
    doc.presentation.slides.last().unwrap()
}

fn shadowed(shadow: Shadow, image: bool) -> Document {
    let mut o = SlideObject::shape(Frame::new(100.0, 100.0, 300.0, 200.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(60, 130, 246)));
    if image {
        let mut doc = sample_document();
        let png = {
            let img = image::RgbaImage::from_pixel(4, 2, image::Rgba([200, 30, 30, 255]));
            let mut buf = Vec::new();
            image::DynamicImage::ImageRgba8(img).write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png).unwrap();
            buf
        };
        let media = doc.media.insert(png, "image/png", Some((4, 2)));
        o = SlideObject::image(Frame::new(100.0, 100.0, 300.0, 150.0), media);
        o.shadow = Some(shadow);
        let mut s = Slide::new("blank".into());
        s.objects.push(o);
        doc.presentation.slides.push(s.into());
        return doc;
    }
    o.shadow = Some(shadow);
    with_slide(vec![o])
}

fn shadow_back(doc: &Document) -> Option<Shadow> {
    let (back, _) = import_pptx(&export_pptx(doc).unwrap()).unwrap();
    last_slide(&back).objects.last().unwrap().shadow.clone()
}

fn close(a: &Shadow, b: &Shadow) -> bool {
    (a.offset_x - b.offset_x).abs() < 0.01 && (a.offset_y - b.offset_y).abs() < 0.01 && (a.blur - b.blur).abs() < 0.01 && a.color == b.color && a.kind == b.kind
}

#[test]
fn drop_shadow_keeps_angle_distance_and_opacity() {
    let mut s = Shadow::keynote(None);
    s.set_polar(315.0, 10.0);
    s.color.a = 64;
    let back = shadow_back(&shadowed(s.clone(), false)).unwrap();
    assert!(close(&back, &s), "{back:?} != {s:?}");
}

#[test]
fn contact_and_curved_come_back_exactly_on_shapes_and_images() {
    for image in [false, true] {
        for kind in [ShadowKind::Contact { perspective: 20.0 }, ShadowKind::Curved { curve: 0.4 }] {
            let s = Shadow::keynote(Some(kind));
            let back = shadow_back(&shadowed(s.clone(), image)).unwrap();
            assert!(close(&back, &s), "картинка {image}: {back:?} != {s:?}");
        }
    }
}

#[test]
fn contact_shadow_is_a_squashed_shadow_for_powerpoint_and_reported() {
    let doc = shadowed(Shadow::keynote(Some(ShadowKind::Contact { perspective: 10.0 })), false);
    let bytes = export_pptx(&doc).unwrap();
    let xml = slide_xml(&bytes, doc.presentation.slides.len());
    assert!(xml.contains(r#"algn="b""#) && xml.contains(r#"sy="17633""#), "{xml}");
    let (_, report) = export_pptx_with_report(&doc).unwrap();
    assert!(report.warnings.iter().any(|w| w.contains("Контактная тень")), "{:?}", report.warnings);
    let doc = shadowed(Shadow::keynote(Some(ShadowKind::Curved { curve: 0.0 })), false);
    let (_, report) = export_pptx_with_report(&doc).unwrap();
    assert!(report.warnings.iter().any(|w| w.contains("Искривленная тень")), "{:?}", report.warnings);
    let (_, report) = export_pptx_with_report(&shadowed(Shadow::keynote(None), false)).unwrap();
    assert!(!report.warnings.iter().any(|w| w.contains("тень")), "обычная тень хранится: {:?}", report.warnings);
}

#[test]
fn modern_frame_style_curved_shadow_warns_on_pptx_export() {
    let mut doc = sample_document();
    let media = doc.media.insert(b"ftypmp42\0\0\0\0mp42".to_vec(), "video/mp4", Some((1280, 720)));
    let mut vid = SlideObject::video(Frame::new(100.0, 100.0, 640.0, 360.0), VideoObject::new(media));
    vid.apply_image_style(&builtin_image_styles()[5]);
    let mut s = Slide::new("blank".into());
    s.objects.push(vid);
    doc.presentation.slides.push(s.into());
    let (bytes, report) = export_pptx_with_report(&doc).unwrap();
    assert!(
        report.warnings.iter().any(|w| w.contains("Искривленная тень")),
        "экспорт стиля № 6 («Современная рамка») должен писать предупреждение: {:?}",
        report.warnings
    );
    let (back, _) = import_pptx(&bytes).unwrap();
    let back_shadow = last_slide(&back).objects.last().unwrap().shadow.as_ref().expect("тень стиля № 6");
    assert!(matches!(back_shadow.kind, Some(ShadowKind::Curved { .. })), "{back_shadow:?}");
}

#[test]
fn pptx_export_writes_round_join_only_for_thick_closed_shapes() {
    let slide_xml = |obj: SlideObject| -> String {
        let doc = with_slide(vec![obj]);
        let (bytes, _) = export_pptx_with_report(&doc).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let last = (1..=zip.len()).rev().find_map(|i| {
            let name = format!("ppt/slides/slide{i}.xml");
            zip.by_name(&name).ok().map(|mut f| {
                let mut s = String::new();
                std::io::Read::read_to_string(&mut f, &mut s).unwrap();
                s
            })
        });
        last.expect("slide xml")
    };
    let shape = |geom: ShapeGeometry, width: f64| {
        let mut o = SlideObject::shape(Frame::new(100.0, 100.0, 200.0, 160.0), geom, Fill::solid(Color::rgb(245, 158, 11)));
        if let ObjectContent::Shape(s) = &mut o.content {
            s.stroke = Some(Stroke { color: Color::rgb(139, 92, 246), width, dash: DashStyle::Solid });
        }
        o
    };
    assert!(slide_xml(shape(ShapeGeometry::Rectangle, 12.0)).contains("<a:round/>"), "замкнутая фигура 12 пт пишет <a:round/>");
    assert!(!slide_xml(shape(ShapeGeometry::path("M0 0L0.5 1L1 0"), 12.0)).contains("<a:round/>"), "открытый путь пера 12 пт не пишет <a:round/>");
    assert!(!slide_xml(shape(ShapeGeometry::Rectangle, 6.0)).contains("<a:round/>"), "фигура 6 пт не пишет <a:round/>");
}

#[test]
fn table_and_chart_shadows_come_back_from_our_mark() {
    let table = TableObject::new(vec![100.0], vec![TableRow { height: 30.0, cells: vec![TableCell::new("Ячейка")] }]);
    let chart = ChartObject {
        kind: ChartKind::Column,
        categories: vec!["А".into()],
        series: vec![ChartSeries { name: "Ряд".into(), values: vec![Some(1.0)], ..Default::default() }],
        colors: Vec::new(),
        legend: false,
        look: ChartLook::default(),
        axes: Default::default(),
        data_orientation: Default::default(),
        segments: None,
    };
    for content in [ObjectContent::Table(table), ObjectContent::Chart(chart)] {
        for kind in [None, Some(ShadowKind::Contact { perspective: 20.0 })] {
            let mut s = Shadow::keynote(kind);
            s.color = Color::rgba(200, 0, 0, 100);
            let mut o = SlideObject::new(Frame::new(100.0, 100.0, 400.0, 300.0), content.clone());
            o.shadow = Some(s.clone());
            let doc = with_slide(vec![o]);
            let (_, report) = export_pptx_with_report(&doc).unwrap();
            assert!(report.warnings.iter().any(|w| w.contains("Тень таблицы и диаграммы")), "{:?}", report.warnings);
            let back = shadow_back(&doc).expect("тень таблицы или диаграммы потерялась");
            assert!(close(&back, &s), "{back:?} != {s:?}");
        }
    }
}
