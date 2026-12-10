//! Цвета документа — числа Display P3, в PPTX — sRGB. Keynote 14 (замер 30.11 на Mac)
//! пересчитывает sRGB из PPTX в P3: srgbClr 00B050 и тот же цвет из темы на экране —
//! как картинка #00B050, то есть P3 4EAD5B. Наш экспорт пишет обратно sRGB.
mod common;

use common::*;
use mk_interop::{export_pptx, import_pptx};
use mk_model::*;
use std::io::{Read, Write};

const P3_GREEN: Color = Color::rgb(0x4E, 0xAD, 0x5B);

fn green_doc() -> Document {
    let mut doc = sample_document();
    let mut slide = Slide::new("blank".into());
    let mut a = SlideObject::shape(Frame::new(100.0, 100.0, 300.0, 200.0), ShapeGeometry::Rectangle, Fill::solid(P3_GREEN));
    if let ObjectContent::Shape(s) = &mut a.content {
        let mut t = TextContent::new(TextRole::Body, "зелёный");
        t.char_style.color = Some(P3_GREEN);
        s.text = Some(t);
    }
    let b = SlideObject::shape(Frame::new(500.0, 100.0, 300.0, 200.0), ShapeGeometry::Rectangle, Fill::solid(P3_GREEN));
    slide.objects = vec![a, b];
    doc.presentation.slides.push(slide.into());
    doc
}

fn parts(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    (0..zip.len())
        .map(|i| {
            let mut f = zip.by_index(i).unwrap();
            let mut v = Vec::new();
            f.read_to_end(&mut v).unwrap();
            (f.name().unwrap().to_string(), v)
        })
        .collect()
}

fn rezip(parts: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    let mut w = zip::ZipWriter::new(&mut buf);
    for (name, data) in parts {
        w.start_file(name.as_str(), zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(data).unwrap();
    }
    w.finish().unwrap();
    buf.into_inner()
}

fn last_slide_name(parts: &[(String, Vec<u8>)]) -> String {
    let mut slides: Vec<&String> = parts.iter().map(|p| &p.0).filter(|n| n.starts_with("ppt/slides/slide") && n.ends_with(".xml")).collect();
    slides.sort_by_key(|n| n.trim_start_matches("ppt/slides/slide").trim_end_matches(".xml").parse::<u32>().unwrap());
    slides.last().unwrap().to_string()
}

fn near(a: Color, b: Color) -> bool {
    a.r.abs_diff(b.r) <= 1 && a.g.abs_diff(b.g) <= 1 && a.b.abs_diff(b.b) <= 1
}

fn fill_color(o: &SlideObject) -> Color {
    let ObjectContent::Shape(s) = &o.content else { panic!("не фигура") };
    let Fill::Solid { color } = s.fill else { panic!("{:?}", s.fill) };
    color
}

#[test]
fn export_writes_srgb() {
    let bytes = export_pptx(&green_doc()).unwrap();
    let p = parts(&bytes);
    let name = last_slide_name(&p);
    let xml = String::from_utf8(p.iter().find(|x| x.0 == name).unwrap().1.clone()).unwrap();
    assert!(xml.contains("<a:srgbClr val=\"00B050\""), "заливка и текст в sRGB: {xml}");
    assert!(!xml.contains("4EAD5B"), "чисел P3 в PPTX нет");
}

#[test]
fn import_converts_srgb_and_theme_colors_to_p3() {
    let bytes = export_pptx(&green_doc()).unwrap();
    let mut p = parts(&bytes);
    let name = last_slide_name(&p);
    for (n, data) in p.iter_mut() {
        let mut s = String::from_utf8(data.clone()).unwrap_or_default();
        if s.is_empty() {
            continue;
        }
        if *n == name {
            // Вторая фигура — цветом темы.
            let at = s.rfind("<a:srgbClr val=\"00B050\"").unwrap();
            let end = at + s[at..].find("/>").unwrap() + 2;
            s.replace_range(at..end, "<a:schemeClr val=\"accent1\"/>");
        }
        if n.starts_with("ppt/theme/") {
            let at = s.find("<a:accent1>").unwrap();
            let end = at + s[at..].find("</a:accent1>").unwrap();
            s.replace_range(at..end, "<a:accent1><a:srgbClr val=\"00B050\"/>");
        }
        *data = s.into_bytes();
    }
    let (doc, _) = import_pptx(&rezip(&p)).unwrap();
    let slide = doc.presentation.slides.last().unwrap();
    let (a, b) = (&slide.objects[slide.objects.len() - 2], &slide.objects[slide.objects.len() - 1]);
    assert!(near(fill_color(a), P3_GREEN), "srgbClr: {:?}", fill_color(a));
    assert!(near(fill_color(b), P3_GREEN), "цвет темы: {:?}", fill_color(b));
    let ObjectContent::Shape(s) = &a.content else { unreachable!() };
    let text = s.text.as_ref().unwrap();
    let run = text.body.paragraphs[0].runs[0].style.color.or(text.char_style.color).expect("цвет текста");
    assert!(near(run, P3_GREEN), "текст: {run:?}");
    assert!(near(doc.presentation.theme.palette.accents[0], P3_GREEN), "палитра темы: {:?}", doc.presentation.theme.palette.accents[0]);
}

#[test]
fn our_colors_survive_the_round_trip() {
    let (back, _) = import_pptx(&export_pptx(&green_doc()).unwrap()).unwrap();
    let slide = back.presentation.slides.last().unwrap();
    assert!(near(fill_color(slide.objects.last().unwrap()), P3_GREEN), "{:?}", fill_color(slide.objects.last().unwrap()));
}

/// Документ из одного слайда: по прямоугольнику на каждый цвет, без текста.
fn swatches(colors: &[Color]) -> Document {
    let mut doc = sample_document();
    doc.presentation.slides.clear();
    let mut slide = Slide::new("blank".into());
    slide.objects = colors
        .iter()
        .enumerate()
        .map(|(i, c)| SlideObject::shape(Frame::new(20.0 + 60.0 * i as f64, 100.0, 50.0, 50.0), ShapeGeometry::Rectangle, Fill::solid(*c)))
        .collect();
    doc.presentation.slides.push(slide.into());
    doc
}

/// Числа `srgbClr` заливок по порядку фигур последнего слайда.
fn slide_fills(bytes: &[u8]) -> Vec<String> {
    let p = parts(bytes);
    let name = last_slide_name(&p);
    let xml = String::from_utf8(p.iter().find(|x| x.0 == name).unwrap().1.clone()).unwrap();
    xml.split("<p:spPr>").skip(1).filter_map(|sp| sp.split("</p:spPr>").next()?.split("<a:solidFill><a:srgbClr val=\"").nth(1).map(|v| v[..6].to_string())).collect()
}

/// Заменить числа заливок последнего слайда (по порядку) и убрать нашу таблицу точных цветов — как чужой файл.
fn as_foreign(bytes: &[u8], fills: &[&str]) -> Vec<u8> {
    let mut p = parts(bytes);
    let name = last_slide_name(&p);
    let was = slide_fills(bytes);
    for (n, data) in p.iter_mut() {
        let Ok(mut s) = String::from_utf8(data.clone()) else { continue };
        if *n == name {
            let mut at = 0;
            for (old, new) in was.iter().zip(fills) {
                let i = at + s[at..].find(&format!("<a:srgbClr val=\"{old}\"")).unwrap();
                s.replace_range(i + 16..i + 22, new);
                at = i + 22;
            }
        }
        if n == "ppt/presentation.xml" {
            if let Some(i) = s.find("<p:extLst>") {
                let end = i + s[i..].find("</p:extLst>").unwrap() + "</p:extLst>".len();
                s.replace_range(i..end, "");
            }
        }
        *data = s.into_bytes();
    }
    rezip(&p)
}

fn hex_near(a: &str, b: &str) -> bool {
    let c = |h: &str| Color::parse(&format!("#{h}")).unwrap();
    near(c(a), c(b))
}

#[test]
fn foreign_pptx_comes_back_with_the_same_numbers() {
    // Цвета Office и частые: PPTX → наше → PPTX — те же числа с точностью до округления.
    let office = ["4472C4", "ED7D31", "A5A5A5", "FFC000", "5B9BD5", "70AD47", "00B050", "FF0000", "0070C0", "7030A0", "002060", "C00000", "92D050", "FFFF00", "00B0F0", "3B82F6", "1F4E79", "44546A"];
    let doc = swatches(&vec![Color::rgb(128, 128, 128); office.len()]);
    let foreign = as_foreign(&export_pptx(&doc).unwrap(), &office);
    let (ours, _) = import_pptx(&foreign).unwrap();
    let again = slide_fills(&export_pptx(&ours).unwrap());
    assert_eq!(again.len(), office.len(), "{again:?}");
    for (a, b) in office.iter().zip(&again) {
        assert!(hex_near(a, b), "{a} → {b}");
    }
}

#[test]
fn wide_p3_keeps_its_hue_in_the_file_and_comes_back_exact() {
    let wide = Color::rgb(200, 30, 30);
    let (bytes, report) = mk_interop::export_pptx_with_report(&swatches(&[wide, P3_GREEN])).unwrap();
    assert!(report.warnings.iter().any(|w| w.contains("бледнее")), "{:?}", report.warnings);
    let fills = slide_fills(&bytes);
    let red = Color::parse(&format!("#{}", fills[0])).unwrap();
    // Обрезка по каналам дала бы DA001B. Здесь — край охвата с тем же оттенком: на экране как P3.
    let hue = |c: Color| {
        let (r, g, b) = (c.r as f64, c.g as f64, c.b as f64);
        let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
        let d = mx - mn;
        (if mx == r { (g - b) / d } else if mx == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 } * 60.0).rem_euclid(360.0)
    };
    let shown = mk_render::srgb_to_p3(red);
    let d = (hue(shown) - hue(wide)).abs();
    assert!(d.min(360.0 - d) < 8.0, "оттенок сохранён: {} → {:?}", fills[0], shown);
    assert_ne!(fills[0], "DA001B");
    let (back, _) = import_pptx(&bytes).unwrap();
    let objs = &back.presentation.slides.last().unwrap().objects;
    assert_eq!(fill_color(&objs[objs.len() - 2]), wide, "свой файл — точное P3");
    let (_, plain) = mk_interop::export_pptx_with_report(&swatches(&[P3_GREEN])).unwrap();
    assert!(!plain.warnings.iter().any(|w| w.contains("бледнее")), "цвета в sRGB — без предупреждения");
}

#[test]
fn colour_changed_in_powerpoint_is_not_taken_from_our_table() {
    let wide = Color::rgb(200, 30, 30);
    let bytes = export_pptx(&swatches(&[wide])).unwrap();
    // Как PowerPoint: заливку сменили на другой цвет, нашу таблицу файл сохранил.
    let mut p = parts(&bytes);
    let name = last_slide_name(&p);
    let old = slide_fills(&bytes)[0].clone();
    for (n, data) in p.iter_mut() {
        if *n == name {
            *data = String::from_utf8(data.clone()).unwrap().replace(&format!("val=\"{old}\""), "val=\"0070C0\"").into_bytes();
        }
    }
    let (back, _) = import_pptx(&rezip(&p)).unwrap();
    let got = fill_color(back.presentation.slides.last().unwrap().objects.last().unwrap());
    assert!(near(got, mk_render::srgb_to_p3(Color::rgb(0x00, 0x70, 0xC0))), "{got:?}");
}
