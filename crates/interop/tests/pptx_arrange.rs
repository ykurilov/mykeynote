//! PPTX: зеркальность, отражение и группы (модель → PPTX → модель).
mod common;

use common::*;
use mk_interop::{export_pptx, import_pptx};
use mk_model::*;
use std::io::Read;

fn slide_xml(bytes: &[u8], n: usize) -> String {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    zip.by_name(&format!("ppt/slides/slide{n}.xml")).unwrap().read_to_string(&mut xml).unwrap();
    xml
}

fn rect(x: f64, y: f64, w: f64, h: f64, rgb: (u8, u8, u8)) -> SlideObject {
    SlideObject::shape(Frame::new(x, y, w, h), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(rgb.0, rgb.1, rgb.2)))
}

fn group_of(members: Vec<SlideObject>) -> SlideObject {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for m in &members {
        x0 = x0.min(m.frame.x);
        y0 = y0.min(m.frame.y);
        x1 = x1.max(m.frame.x + m.frame.width);
        y1 = y1.max(m.frame.y + m.frame.height);
    }
    SlideObject::new(Frame::new(x0, y0, x1 - x0, y1 - y0), ObjectContent::Group(GroupObject { objects: members }))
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

#[test]
fn flips_of_shapes_and_pictures_survive_round_trip() {
    let mut photo_doc = sample_document();
    let media = photo_doc.media.insert(png(32, 16, [10, 200, 10]), "image/png", Some((32, 16)));
    let mut picture = SlideObject::image(Frame::new(500.0, 100.0, 320.0, 160.0), media);
    picture.flip_horizontal = true;
    let mut triangle = SlideObject::shape(Frame::new(100.0, 100.0, 200.0, 150.0), ShapeGeometry::Triangle, Fill::solid(Color::rgb(200, 30, 30)));
    triangle.flip_vertical = true;
    let mut rotated = rect(100.0, 400.0, 300.0, 100.0, (30, 30, 200));
    rotated.flip_horizontal = true;
    rotated.flip_vertical = true;
    rotated.frame.rotation = 25.0;
    let mut slide = Slide::new("blank".into());
    slide.objects = vec![triangle, picture, rotated];
    photo_doc.presentation.slides.push(slide.into());

    let bytes = export_pptx(&photo_doc).unwrap();
    let xml = slide_xml(&bytes, photo_doc.presentation.slides.len());
    assert!(xml.contains("flipV=\"1\""), "flipV в xfrm: {xml}");
    assert!(xml.contains("flipH=\"1\""), "flipH в xfrm");
    let (back, _) = import_pptx(&bytes).unwrap();
    assert_same_document(&photo_doc, &back);
    let objects = &last_slide(&back).objects;
    assert!(objects[0].flip_vertical && !objects[0].flip_horizontal);
    assert!(objects[1].flip_horizontal);
    assert!(objects[2].flip_horizontal && objects[2].flip_vertical);
}

#[test]
fn flipped_line_keeps_its_direction_through_round_trip() {
    let mut line = SlideObject::shape(Frame::new(100.0, 100.0, 200.0, 0.0), ShapeGeometry::Line { arrow_start: false, arrow_end: true, bend: None, start_head: None, end_head: None, elbow: None, connector: false, offsets: [0.0, 0.0] }, Fill::None);
    line.frame.rotation = 330.0;
    if let ObjectContent::Shape(shape) = &mut line.content {
        shape.stroke = Some(Stroke { color: Color::rgb(29, 29, 31), width: 2.0, dash: DashStyle::Solid });
    }
    let doc = with_slide(vec![line]);
    let (back, _) = import_pptx(&export_pptx(&doc).unwrap()).unwrap();
    assert_same_document(&doc, &back);
}

#[test]
fn reflection_is_written_and_read_back() {
    let mut shape = rect(100.0, 100.0, 300.0, 120.0, (200, 40, 40));
    shape.reflection = Some(Reflection { opacity: 0.35 });
    shape.shadow = Some(Shadow::drop(Color::rgba(0, 0, 0, 0x66), 4.0, 6.0, 8.0));
    let doc = with_slide(vec![shape]);
    let bytes = export_pptx(&doc).unwrap();
    let xml = slide_xml(&bytes, doc.presentation.slides.len());
    assert!(xml.contains("<a:reflection"), "{xml}");
    assert!(xml.contains("stA=\"35000\""), "{xml}");
    let (back, _) = import_pptx(&bytes).unwrap();
    assert_same_document(&doc, &back);
    assert_eq!(last_slide(&back).objects[0].reflection, Some(Reflection { opacity: 0.35 }));
}

#[test]
fn group_is_written_as_grp_sp_and_read_back_as_group() {
    let doc = with_slide(vec![group_of(vec![rect(100.0, 100.0, 200.0, 100.0, (200, 0, 0)), rect(350.0, 180.0, 100.0, 200.0, (0, 0, 200))])]);
    let bytes = export_pptx(&doc).unwrap();
    let xml = slide_xml(&bytes, doc.presentation.slides.len());
    assert!(xml.contains("<p:grpSp>"), "{xml}");
    assert!(xml.contains("<a:chOff"), "{xml}");
    let (back, report) = import_pptx(&bytes).unwrap();
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    assert_same_document(&doc, &back);
    let objects = &last_slide(&back).objects;
    assert_eq!(objects.len(), 1);
    let ObjectContent::Group(g) = &objects[0].content else { panic!("ожидалась группа") };
    assert_eq!(g.objects.len(), 2);
}

#[test]
fn rotated_and_flipped_group_round_trips() {
    let mut inner = group_of(vec![rect(700.0, 500.0, 80.0, 80.0, (0, 200, 0)), rect(800.0, 520.0, 60.0, 90.0, (0, 100, 0))]);
    inner.frame.rotation = 15.0;
    inner.flip_horizontal = true;
    let mut outer = group_of(vec![rect(100.0, 100.0, 200.0, 100.0, (200, 0, 0)), rect(350.0, 180.0, 100.0, 200.0, (0, 0, 200)), inner]);
    outer.frame.rotation = 40.0;
    outer.flip_vertical = true;
    outer.reflection = Some(Reflection { opacity: 0.5 });
    let doc = with_slide(vec![outer]);
    let bytes = export_pptx(&doc).unwrap();
    let (back, _) = import_pptx(&bytes).unwrap();
    assert_same_document(&doc, &back);
    // Второй круг ничего не меняет.
    let (twice, _) = import_pptx(&export_pptx(&back).unwrap()).unwrap();
    assert_same_document(&back, &twice);
}

#[test]
fn foreign_group_with_scaled_children_imports_in_slide_points() {
    // Группа 1000..2000 EMU по X в детских координатах 0..500: масштаб ×2.
    let doc = with_slide(vec![group_of(vec![rect(100.0, 100.0, 200.0, 100.0, (200, 0, 0)), rect(350.0, 180.0, 100.0, 200.0, (0, 0, 200))])]);
    let bytes = export_pptx(&doc).unwrap();
    let xml = slide_xml(&bytes, doc.presentation.slides.len());
    // Растянуть группу вдвое: ext группы ×2, chExt остаётся.
    let patched = double_group_ext(&xml);
    assert_ne!(patched, xml, "в файле нет xfrm группы");
    let (back, _) = import_pptx(&replace_slide(&bytes, doc.presentation.slides.len(), &patched)).unwrap();
    let ObjectContent::Group(g) = &last_slide(&back).objects[0].content else { panic!("ожидалась группа") };
    let first = &g.objects[0];
    assert!((first.frame.width - 400.0).abs() < 0.5, "ширина первого члена {}", first.frame.width);
    assert!((first.frame.height - 200.0).abs() < 0.5, "высота первого члена {}", first.frame.height);
}

/// В первой группе слайда (не в корне дерева) `a:ext` увеличить вдвое.
fn double_group_ext(xml: &str) -> String {
    let group = xml.find("<p:grpSp>").expect("grpSp");
    let start = xml[group..].find("<p:grpSpPr>").expect("grpSpPr") + group;
    let ext = xml[start..].find("<a:ext ").expect("ext") + start;
    let end = xml[ext..].find("/>").unwrap() + ext;
    let tag = &xml[ext..end];
    let num = |name: &str| -> i64 {
        let k = tag.find(name).unwrap() + name.len() + 2;
        tag[k..].split('"').next().unwrap().parse().unwrap()
    };
    let (cx, cy) = (num("cx"), num("cy"));
    format!("{}<a:ext cx=\"{}\" cy=\"{}\"{}", &xml[..ext], cx * 2, cy * 2, &xml[end..])
}

fn replace_slide(bytes: &[u8], n: usize, xml: &str) -> Vec<u8> {
    use std::io::Write;
    let mut src = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let target = format!("ppt/slides/slide{n}.xml");
    for i in 0..src.len() {
        let mut f = src.by_index(i).unwrap();
        let name = f.name().unwrap_or_default().to_string();
        let opts = zip::write::SimpleFileOptions::default();
        out.start_file(&name, opts).unwrap();
        if name == target {
            out.write_all(xml.as_bytes()).unwrap();
        } else {
            let mut buf = Vec::new();
            f.read_to_end(&mut buf).unwrap();
            out.write_all(&buf).unwrap();
        }
    }
    out.finish().unwrap().into_inner()
}

#[test]
fn auto_align_exports_as_right_for_numbers_and_left_for_text() {
    let mut doc = sample_document();
    let mut c = TextContent::new(TextRole::Body, "1 234\nИтого");
    c.paragraph_style.align = Some(TextAlign::Auto);
    std::sync::Arc::make_mut(&mut doc.presentation.slides[0]).objects = vec![SlideObject::text(Frame::new(100.0, 100.0, 400.0, 200.0), c)];
    let xml = slide_xml(&export_pptx(&doc).unwrap(), 1);
    let number = xml.find("1 234").expect("число в слайде");
    let r = xml[..number].rfind("<a:pPr").map(|i| &xml[i..number]).unwrap_or("");
    assert!(r.contains("algn=\"r\""), "число — по правому краю: {r}");
    let text = xml.find("Итого").unwrap();
    let l = xml[..text].rfind("<a:pPr").map(|i| &xml[i..text]).unwrap_or("");
    assert!(l.contains("algn=\"l\""), "текст — по левому: {l}");
}

#[test]
fn image_shape_mask_is_written_as_picture_geometry_and_read_back() {
    let mut doc = sample_document();
    let media = doc.media.insert(png(32, 16, [10, 200, 10]), "image/png", Some((32, 16)));
    let mut picture = SlideObject::image(Frame::new(500.0, 100.0, 320.0, 160.0), media);
    let ObjectContent::Image(img) = &mut picture.content else { unreachable!() };
    img.mask_shape = Some(ShapeGeometry::Ellipse);
    let mut slide = Slide::new("blank".into());
    slide.objects = vec![picture];
    doc.presentation.slides.push(slide.into());

    let bytes = export_pptx(&doc).unwrap();
    let xml = slide_xml(&bytes, doc.presentation.slides.len());
    let pic = &xml[xml.find("<p:pic>").expect("картинка")..];
    assert!(pic.contains("prst=\"ellipse\""), "маска-круг — геометрия картинки: {pic}");
    let (back, _) = import_pptx(&bytes).unwrap();
    let ObjectContent::Image(img) = &last_slide(&back).objects[0].content else { panic!("картинка") };
    assert_eq!(img.mask_shape, Some(ShapeGeometry::Ellipse));
}

#[test]
fn curved_line_is_written_as_quadratic_curve_and_read_back() {
    let mut curve = SlideObject::shape(Frame::new(100.0, 300.0, 400.0, 0.0), ShapeGeometry::Line { arrow_start: true, arrow_end: false, bend: Some(-80.0), start_head: None, end_head: None, elbow: None, connector: false, offsets: [0.0, 0.0] }, Fill::None);
    curve.frame.rotation = 30.0;
    if let ObjectContent::Shape(shape) = &mut curve.content {
        shape.stroke = Some(Stroke { color: Color::rgb(29, 29, 31), width: 3.0, dash: DashStyle::Solid });
    }
    let doc = with_slide(vec![curve]);
    let bytes = export_pptx(&doc).unwrap();
    let xml = slide_xml(&bytes, doc.presentation.slides.len());
    assert!(xml.contains("<a:quadBezTo>"), "кривая в PowerPoint — квадратичная: {xml}");
    let (back, report) = import_pptx(&bytes).unwrap();
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    assert_same_document(&doc, &back);
}

#[test]
fn connection_line_keeps_its_ends_on_both_objects_through_round_trip() {
    let a = rect(100.0, 100.0, 200.0, 100.0, (200, 0, 0));
    let b = rect(800.0, 100.0, 200.0, 100.0, (0, 0, 200));
    // Линия записана раньше второй фигуры: её номер ещё не известен.
    let mut line = SlideObject::shape(Frame::new(300.0, 140.0, 500.0, 20.0), ShapeGeometry::Line { arrow_start: false, arrow_end: true, bend: None, start_head: None, end_head: None, elbow: None, connector: false, offsets: [0.0, 0.0] }, Fill::None);
    if let ObjectContent::Shape(s) = &mut line.content {
        s.stroke = Some(Stroke { color: Color::rgb(29, 29, 31), width: 2.0, dash: DashStyle::Solid });
        s.connection = Some(LineConnection::new(a.id.clone(), b.id.clone()));
    }
    let doc = with_slide(vec![a, line, b]);
    let bytes = export_pptx(&doc).unwrap();
    let xml = slide_xml(&bytes, doc.presentation.slides.len());
    assert!(xml.contains("<a:stCxn id=\"") && xml.contains("idx=\"3\""), "начало — у правой стороны первой фигуры: {xml}");
    assert!(xml.contains("<a:endCxn id=\"") && xml.contains("idx=\"1\""), "конец — у левой стороны второй: {xml}");
    assert!(!xml.contains("mk-cxn"), "служебные метки не остаются в файле");
    let (back, report) = import_pptx(&bytes).unwrap();
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    let objects = &last_slide(&back).objects;
    let ObjectContent::Shape(s) = &objects[1].content else { panic!("ожидалась линия") };
    assert_eq!(s.connection, Some(LineConnection::new(objects[0].id.clone(), objects[2].id.clone())));
}

#[test]
fn connection_line_stays_one_with_its_offset_through_round_trip() {
    // Свободная соединительная (Keynote k23, k25): в PowerPoint — обычный p:cxnSp, а ручка
    // посередине и «Сдвиг» возвращаются из нашей пометки.
    let geometry = |offsets| ShapeGeometry::Line { arrow_start: false, arrow_end: false, bend: None, start_head: None, end_head: None, elbow: None, connector: true, offsets };
    let mut free = SlideObject::shape(Frame::new(300.0, 400.0, 500.0, 40.0), geometry([5.0, 7.0]), Fill::None);
    let a = rect(100.0, 100.0, 200.0, 100.0, (200, 0, 0));
    let b = rect(800.0, 100.0, 200.0, 100.0, (0, 0, 200));
    let mut joined = SlideObject::shape(Frame::new(300.0, 130.0, 500.0, 40.0), geometry([0.0, 0.0]), Fill::None);
    for (o, c) in [(&mut free, None), (&mut joined, Some(LineConnection { start_offset: 3.0, end_offset: 4.0, ..LineConnection::new(a.id.clone(), b.id.clone()) }))] {
        if let ObjectContent::Shape(s) = &mut o.content {
            s.stroke = Some(Stroke { color: Color::rgb(29, 29, 31), width: 2.0, dash: DashStyle::Solid });
            s.connection = c;
        }
    }
    let doc = with_slide(vec![a, joined, b, free]);
    let (back, report) = import_pptx(&export_pptx(&doc).unwrap()).unwrap();
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    let objects = &last_slide(&back).objects;
    let ObjectContent::Shape(free) = &objects[3].content else { panic!("ожидалась линия") };
    assert!(free.connection.is_none());
    assert!(matches!(free.geometry, ShapeGeometry::Line { connector: true, offsets: [5.0, 7.0], .. }), "{:?}", free.geometry);
    let ObjectContent::Shape(joined) = &objects[1].content else { panic!("ожидалась линия") };
    assert!(matches!(joined.geometry, ShapeGeometry::Line { connector: true, offsets: [0.0, 0.0], .. }), "{:?}", joined.geometry);
    let c = joined.connection.as_ref().expect("связь прочитана");
    assert_eq!((c.start_offset, c.end_offset), (3.0, 4.0));
}

#[test]
fn every_line_end_survives_round_trip_and_powerpoint_sees_the_nearest_kind() {
    let mut objects = Vec::new();
    for (i, e) in LineEnd::ALL.into_iter().enumerate() {
        let bend = (i % 2 == 1).then_some(-40.0);
        let mut line = SlideObject::shape(Frame::new(100.0, 40.0 + 60.0 * i as f64, 300.0, 0.0), ShapeGeometry::line(LineEnd::ALL[(i + 3) % 11], e, bend), Fill::None);
        if let ObjectContent::Shape(shape) = &mut line.content {
            shape.stroke = Some(Stroke { color: Color::rgb(29, 29, 31), width: 2.0, dash: DashStyle::Solid });
        }
        objects.push(line);
    }
    let doc = with_slide(objects);
    let bytes = export_pptx(&doc).unwrap();
    let xml = slide_xml(&bytes, doc.presentation.slides.len());
    for t in ["triangle", "stealth", "arrow", "diamond", "oval"] {
        assert!(xml.contains(&format!("a:tailEnd type=\"{t}\"")), "PowerPoint видит конец {t}");
    }
    assert!(xml.contains("endHead=\"bar\"") && xml.contains("endHead=\"openSquare\""), "точный вид — в нашей пометке");
    let (back, _) = import_pptx(&bytes).unwrap();
    let ends = |d: &Document| last_slide(d).objects.iter().map(|o| match &o.content { ObjectContent::Shape(s) => s.geometry.line_ends(), _ => None }).collect::<Vec<_>>();
    assert_eq!(ends(&back), ends(&doc));
}

#[test]
fn open_path_ends_survive_pptx() {
    let mut g = ShapeGeometry::path("M 0 1 C 0.3 0 0.7 0 1 1");
    g.set_line_ends(LineEnd::Circle, LineEnd::Arrow);
    let mut path = SlideObject::shape(Frame::new(100.0, 100.0, 400.0, 200.0), g, Fill::None);
    if let ObjectContent::Shape(shape) = &mut path.content {
        shape.stroke = Some(Stroke { color: Color::rgb(29, 29, 31), width: 2.0, dash: DashStyle::Solid });
    }
    let doc = with_slide(vec![path]);
    let bytes = export_pptx(&doc).unwrap();
    let xml = slide_xml(&bytes, doc.presentation.slides.len());
    assert!(xml.contains("a:headEnd type=\"oval\"") && xml.contains("a:tailEnd type=\"triangle\""), "{xml}");
    let (back, _) = import_pptx(&bytes).unwrap();
    let ends = |d: &Document| last_slide(d).objects.iter().map(|o| match &o.content { ObjectContent::Shape(s) => s.geometry.line_ends(), _ => None }).collect::<Vec<_>>();
    assert_eq!(ends(&back), vec![Some((LineEnd::Circle, LineEnd::Arrow))]);
}

#[test]
fn round_dots_survive_pptx_as_dots_with_round_caps() {
    let mut line = SlideObject::shape(Frame::new(100.0, 100.0, 400.0, 20.0), ShapeGeometry::line(LineEnd::None, LineEnd::None, None), Fill::None);
    if let ObjectContent::Shape(shape) = &mut line.content {
        shape.stroke = Some(Stroke { color: Color::rgb(29, 29, 31), width: 2.0, dash: DashStyle::RoundDot });
    }
    let doc = with_slide(vec![line]);
    let bytes = export_pptx(&doc).unwrap();
    let xml = slide_xml(&bytes, doc.presentation.slides.len());
    assert!(xml.contains("cap=\"rnd\"") && xml.contains("a:prstDash val=\"sysDot\""), "{xml}");
    let (back, _) = import_pptx(&bytes).unwrap();
    let dash = last_slide(&back).objects.iter().find_map(|o| match &o.content { ObjectContent::Shape(s) => s.stroke.as_ref().map(|s| s.dash), _ => None });
    assert_eq!(dash, Some(DashStyle::RoundDot));
}

fn elbow_lines() -> Vec<SlideObject> {
    let mut objects = Vec::new();
    for (i, (start_right, start_bottom, vertical)) in [(false, false, false), (true, false, false), (false, true, true), (true, true, true), (false, false, true)].into_iter().enumerate() {
        let elbow = Elbow::new(start_right, start_bottom, vertical, if i == 4 { 1.0 } else { 0.3 });
        let geometry = ShapeGeometry::line(LineEnd::None, LineEnd::Arrow, None).with_elbow(Some(elbow));
        let mut line = SlideObject::shape(Frame::new(100.0 + 150.0 * i as f64, 100.0, 120.0, 300.0), geometry, Fill::None);
        if let ObjectContent::Shape(shape) = &mut line.content {
            shape.stroke = Some(Stroke { color: Color::rgb(29, 29, 31), width: 2.0, dash: DashStyle::Solid });
        }
        objects.push(line);
    }
    objects
}

#[test]
fn elbow_line_is_written_as_bent_connector_and_read_back() {
    let doc = with_slide(elbow_lines());
    let bytes = export_pptx(&doc).unwrap();
    let xml = slide_xml(&bytes, doc.presentation.slides.len());
    assert!(xml.contains("prst=\"bentConnector3\"") && xml.contains("fmla=\"val 30000\""), "угловая — bentConnector3 с местом поворота: {xml}");
    let (back, report) = import_pptx(&bytes).unwrap();
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    assert_same_document(&doc, &back);
}

#[test]
fn powerpoint_bent_connector_without_our_mark_reads_as_elbow_line() {
    let doc = with_slide(elbow_lines());
    let bytes = export_pptx(&doc).unwrap();
    let n = doc.presentation.slides.len();
    let xml = slide_xml(&bytes, n);
    // Без нашей пометки: только то, что пишет PowerPoint (bentConnector3, поворот, отражения, adj1).
    let mut plain = String::new();
    let mut rest = xml.as_str();
    while let Some(i) = rest.find("<a:extLst><a:ext uri=\"") {
        let j = i + rest[i..].find("</a:extLst>").unwrap() + "</a:extLst>".len();
        plain.push_str(&rest[..i]);
        rest = &rest[j..];
    }
    plain.push_str(rest);
    assert!(!plain.contains("mk:geom"), "пометка убрана");
    let (back, _) = import_pptx(&replace_slide(&bytes, n, &plain)).unwrap();
    assert_same_document(&doc, &back);
}

#[test]
fn elbow_line_routed_through_a_via_point_survives_pptx() {
    // Обход из четырёх отрезков (ряд «a-row» Keynote): ломаная в PPTX и наша пометка с путём.
    let mut elbow = Elbow::new(false, false, false, 0.5).with_via(Some((900.0, 640.0)));
    elbow.route = vec![(0.0, 0.0), (0.5, 0.0), (0.5, 1.0), (1.0, 1.0), (1.0, 0.75)];
    let geometry = ShapeGeometry::line(LineEnd::None, LineEnd::Arrow, None).with_elbow(Some(elbow));
    let mut line = SlideObject::shape(Frame::new(500.0, 540.0, 800.0, 200.0), geometry, Fill::None);
    if let ObjectContent::Shape(shape) = &mut line.content {
        shape.stroke = Some(Stroke { color: Color::rgb(29, 29, 31), width: 2.0, dash: DashStyle::Solid });
    }
    let doc = with_slide(vec![line]);
    let bytes = export_pptx(&doc).unwrap();
    let xml = slide_xml(&bytes, doc.presentation.slides.len());
    assert!(xml.contains("a:custGeom") && xml.matches("<a:lnTo>").count() == 4, "ломаная из четырёх отрезков: {xml}");
    let (back, report) = import_pptx(&bytes).unwrap();
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    assert_same_document(&doc, &back);
}

/// Одна угловая линия 120×300 в (100, 100), записанная в PPTX без нашей пометки, с другой предустановкой и поворотом.
fn powerpoint_elbow(prst_geom: &str, rot: Option<i64>) -> SlideObject {
    let elbow = Elbow::new(false, false, false, 0.3);
    let line = SlideObject::shape(Frame::new(100.0, 100.0, 120.0, 300.0), ShapeGeometry::line(LineEnd::None, LineEnd::None, None).with_elbow(Some(elbow)), Fill::None);
    let doc = with_slide(vec![line]);
    let bytes = export_pptx(&doc).unwrap();
    let n = doc.presentation.slides.len();
    let mut xml = slide_xml(&bytes, n);
    while let Some(i) = xml.find("<a:extLst><a:ext uri=\"") {
        let j = i + xml[i..].find("</a:extLst>").unwrap() + "</a:extLst>".len();
        xml.replace_range(i..j, "");
    }
    let i = xml.find("<a:prstGeom prst=\"bentConnector3\"").unwrap();
    let j = i + xml[i..].find("</a:prstGeom>").unwrap() + "</a:prstGeom>".len();
    xml.replace_range(i..j, prst_geom);
    if let Some(r) = rot {
        // xfrm самой линии — последний перед её prstGeom (первый в файле — у дерева слайда).
        let k = xml[..i].rfind("<a:xfrm").unwrap() + "<a:xfrm".len();
        xml.insert_str(k, &format!(" rot=\"{r}\""));
    }
    let (back, _) = import_pptx(&replace_slide(&bytes, n, &xml)).unwrap();
    last_slide(&back).objects.last().unwrap().clone()
}

fn slide_points(o: &SlideObject) -> Vec<(f64, f64)> {
    let ObjectContent::Shape(s) = &o.content else { panic!("фигура") };
    let ShapeGeometry::Line { elbow: Some(e), .. } = &s.geometry else { panic!("угловая линия: {:?}", s.geometry) };
    e.points(o.frame.width, o.frame.height).into_iter().map(|(x, y)| (((o.frame.x + x) * 100.0).round() / 100.0, ((o.frame.y + y) * 100.0).round() / 100.0)).collect()
}

#[test]
fn powerpoint_bent_connector_4_and_5_read_as_their_real_elbow_path() {
    let four = powerpoint_elbow(r#"<a:prstGeom prst="bentConnector4"><a:avLst><a:gd name="adj1" fmla="val 30000"/><a:gd name="adj2" fmla="val 120000"/></a:avLst></a:prstGeom>"#, None);
    assert_eq!(slide_points(&four), vec![(100.0, 100.0), (136.0, 100.0), (136.0, 460.0), (220.0, 460.0), (220.0, 400.0)]);
    assert_eq!(four.frame.rotation, 0.0);
    let five = powerpoint_elbow(r#"<a:prstGeom prst="bentConnector5"><a:avLst/></a:prstGeom>"#, None);
    // По умолчанию все adj = 50 %: средние отрезки сливаются в один.
    assert_eq!(slide_points(&five), vec![(100.0, 100.0), (160.0, 100.0), (160.0, 400.0), (220.0, 400.0)]);
}

#[test]
fn powerpoint_elbow_turned_off_the_quarter_reads_unturned_with_its_real_points() {
    // Поворот 30°: выделение и попадание у нас без поворота рамки — путь берём уже повёрнутым.
    let o = powerpoint_elbow(r#"<a:prstGeom prst="bentConnector3"><a:avLst><a:gd name="adj1" fmla="val 30000"/></a:avLst></a:prstGeom>"#, Some(1_800_000));
    assert_eq!(o.frame.rotation, 0.0);
    let (s, c) = 30f64.to_radians().sin_cos();
    let turn = |x: f64, y: f64| {
        let (dx, dy) = (x - 160.0, y - 250.0);
        (((160.0 + dx * c - dy * s) * 100.0).round() / 100.0, ((250.0 + dx * s + dy * c) * 100.0).round() / 100.0)
    };
    assert_eq!(slide_points(&o), vec![turn(100.0, 100.0), turn(136.0, 100.0), turn(136.0, 400.0), turn(220.0, 400.0)]);
}

#[test]
fn powerpoint_elbow_middle_outside_the_box_keeps_its_path() {
    // adj1 > 1: средний отрезок правее рамки — сохраняем путь ломаной, а не обрезаем.
    let o = powerpoint_elbow(r#"<a:prstGeom prst="bentConnector3"><a:avLst><a:gd name="adj1" fmla="val 150000"/></a:avLst></a:prstGeom>"#, None);
    assert_eq!(slide_points(&o), vec![(100.0, 100.0), (280.0, 100.0), (280.0, 400.0), (220.0, 400.0)]);
}

#[test]
fn powerpoint_elbow_turned_off_the_quarter_and_tied_to_objects_follows_them_unturned() {
    // Угловая PowerPoint под 30° с stCxn/endCxn: после сдвига объекта линия заново проложена
    // между ними, рамка так и остаётся без поворота, концы — на сторонах объектов.
    use mk_core::{Command, ExecOptions, ObjectFrame, Origin, Session};
    let a = rect(100.0, 100.0, 200.0, 100.0, (200, 0, 0));
    let b = rect(800.0, 500.0, 200.0, 100.0, (0, 0, 200));
    let mut line = SlideObject::shape(Frame::new(300.0, 150.0, 500.0, 400.0), ShapeGeometry::line(LineEnd::None, LineEnd::None, None).with_elbow(Some(Elbow::new(false, false, false, 0.5))), Fill::None);
    if let ObjectContent::Shape(s) = &mut line.content {
        s.connection = Some(LineConnection::new(a.id.clone(), b.id.clone()));
    }
    let doc = with_slide(vec![a, line, b]);
    let bytes = export_pptx(&doc).unwrap();
    let n = doc.presentation.slides.len();
    let mut xml = slide_xml(&bytes, n);
    while let Some(i) = xml.find("<a:extLst><a:ext uri=\"") {
        let j = i + xml[i..].find("</a:extLst>").unwrap() + "</a:extLst>".len();
        xml.replace_range(i..j, "");
    }
    let i = xml.find("<a:prstGeom prst=\"bentConnector").expect("угловая в PPTX");
    let k = xml[..i].rfind("<a:xfrm").unwrap() + "<a:xfrm".len();
    xml.insert_str(k, " rot=\"1800000\"");
    let (back, _) = import_pptx(&replace_slide(&bytes, n, &xml)).unwrap();
    let slide = last_slide(&back).id.clone();
    let objects = last_slide(&back).objects.clone();
    let line_id = objects[1].id.clone();
    let ObjectContent::Shape(s) = &objects[1].content else { panic!("линия") };
    assert_eq!(s.connection, Some(LineConnection::new(objects[0].id.clone(), objects[2].id.clone())), "связь прочитана");
    assert_eq!(objects[1].frame.rotation, 0.0);

    let mut session = Session::new(back);
    let moved = Frame::new(900.0, 600.0, 200.0, 100.0);
    session.execute(Command::SetObjectFrames { slide: slide.clone(), frames: vec![ObjectFrame { id: objects[2].id.clone(), frame: moved }] }, &ExecOptions::new(Origin::User)).unwrap();
    let after = session.document().presentation.slides.iter().find(|s| s.id == slide).unwrap().objects.iter().find(|o| o.id == line_id).unwrap().clone();
    assert_eq!(after.frame.rotation, 0.0, "поворот не возвращается и не теряется путём: линия проложена заново");
    let ObjectContent::Shape(s) = &after.content else { panic!("линия") };
    let ShapeGeometry::Line { elbow: Some(e), .. } = &s.geometry else { panic!("осталась угловой: {:?}", s.geometry) };
    let p = e.points(after.frame.width, after.frame.height);
    let (end_x, end_y) = (after.frame.x + p[p.len() - 1].0, after.frame.y + p[p.len() - 1].1);
    // B правее и ниже A — конец приходит на левую сторону B (x = 900), в её пределах по высоте.
    assert!((end_x - 900.0).abs() < 0.5 && (600.0..=700.0).contains(&end_y), "конец на левой стороне сдвинутого объекта: ({end_x}, {end_y})");
}

/// Правка точек: округлая вершина Keynote даёт ручки за рамкой фигуры — в PPTX они уходят кривой и возвращаются теми же.
#[test]
fn round_node_path_survives_pptx() {
    let n = |x: f64, y: f64, round: bool| PenNode { x, y, round };
    let d = pen_path_d(&[n(0.0, 0.0, false), n(1.0, 0.0, false), n(1.0, 1.0, true), n(0.0, 1.0, false)], true, 300.0, 200.0);
    let doc = with_slide(vec![SlideObject::shape(Frame::new(100.0, 100.0, 300.0, 200.0), ShapeGeometry::path(d.clone()), Fill::solid(Color::rgb(60, 130, 246)))]);
    let bytes = export_pptx(&doc).unwrap();
    let xml = slide_xml(&bytes, doc.presentation.slides.len());
    assert!(xml.contains("a:custGeom") && xml.matches("<a:cubicBezTo>").count() == 2, "две кривые у округлой вершины: {xml}");
    let (back, _) = import_pptx(&bytes).unwrap();
    let back_d = last_slide(&back).objects.iter().find_map(|o| match &o.content {
        ObjectContent::Shape(s) => match &s.geometry { ShapeGeometry::Path { d, .. } => Some(d.clone()), _ => None },
        _ => None,
    });
    assert_eq!(back_d.as_deref().map(path_numbers), Some(path_numbers(&d)), "контур тот же: {back_d:?}");
}

#[test]
fn brushes_survive_pptx_as_solid_lines_with_our_mark() {
    for dash in [DashStyle::Chalk, DashStyle::Brush, DashStyle::Calligraphy, DashStyle::DryBrush, DashStyle::Pen] {
        let mut line = SlideObject::shape(Frame::new(100.0, 100.0, 400.0, 20.0), ShapeGeometry::line(LineEnd::None, LineEnd::Arrow, None), Fill::None);
        if let ObjectContent::Shape(shape) = &mut line.content {
            shape.stroke = Some(Stroke { color: Color::rgb(29, 29, 31), width: 6.0, dash });
        }
        let doc = with_slide(vec![line]);
        let bytes = export_pptx(&doc).unwrap();
        let xml = slide_xml(&bytes, doc.presentation.slides.len());
        assert!(!xml.contains("a:prstDash"), "в PowerPoint кисть — сплошная линия: {xml}");
        let name = serde_json::to_value(dash).unwrap();
        assert!(xml.contains(&format!("<mk:brush xmlns:mk=\"urn:mykeynote:pptx\" val=\"{}\"/>", name.as_str().unwrap())), "{xml}");
        assert!(xml.find("a:tailEnd").unwrap() < xml.find("mk:brush").unwrap(), "extLst — последним в a:ln");
        let (back, _) = import_pptx(&bytes).unwrap();
        let got = last_slide(&back).objects.iter().find_map(|o| match &o.content { ObjectContent::Shape(s) => s.stroke.as_ref().map(|s| s.dash), _ => None });
        assert_eq!(got, Some(dash));
    }
}
