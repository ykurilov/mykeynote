//! «Пункты‑картинки» Keynote в PowerPoint и обратно: картинка маркера (`a:buBlip`), картинка галереи по имени,
//! размер — доля высоты строки шрифта у нас и доля кегля у PowerPoint.
mod common;

use std::io::Read;

use common::*;
use mk_interop::{export_pptx, import_pptx};
use mk_model::*;

fn bullets_document() -> (Document, MediaId) {
    let mut doc = sample_document();
    let own = doc.media.insert(png(8, 8, [10, 200, 10]), "image/png", Some((8, 8)));
    let mut text = TextContent::new(TextRole::TextBox, "Кольцо\nСвоя\nРомб");
    let pictures = [BulletPicture::Ring, BulletPicture::Custom { media: own.clone() }, BulletPicture::Diamond];
    for (p, picture) in text.body.paragraphs.iter_mut().zip(pictures) {
        p.style.bullet = Some(Bullet::Image { picture });
        p.style.bullet_size = Some(0.4);
    }
    let mut slide = Slide::new("blank".into());
    slide.objects.push(SlideObject::text(Frame::new(100.0, 100.0, 600.0, 300.0), text));
    doc.presentation.slides.push(slide.into());
    (doc, own)
}

fn slide_xml(bytes: &[u8], n: usize) -> String {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut s = String::new();
    zip.by_name(&format!("ppt/slides/slide{n}.xml")).unwrap().read_to_string(&mut s).unwrap();
    s
}

fn last_text(doc: &Document) -> TextContent {
    let slide = doc.presentation.slides.last().unwrap();
    slide.objects.iter().find_map(|o| o.text_content().cloned()).expect("текст")
}

#[test]
fn image_bullets_go_to_powerpoint_as_pictures_and_come_back() {
    let (doc, own) = bullets_document();
    let bytes = export_pptx(&doc).unwrap();
    let xml = slide_xml(&bytes, doc.presentation.slides.len());
    assert_eq!(xml.matches("<a:buBlip>").count(), 3, "все три — картинкой маркера: {xml}");
    assert!(xml.contains("picture=\"ring\"") && xml.contains("picture=\"diamond\""), "имя картинки галереи в нашем расширении");
    // 40 % высоты строки = 46,4 % кегля.
    assert!(xml.contains("<a:buSzPct val=\"46400\"/>"), "{xml}");

    let (back, report) = import_pptx(&bytes).unwrap();
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    let t = last_text(&back);
    let got: Vec<_> = t.body.paragraphs.iter().map(|p| p.style.bullet.clone().unwrap()).collect();
    assert_eq!(got[0], Bullet::Image { picture: BulletPicture::Ring });
    assert_eq!(got[2], Bullet::Image { picture: BulletPicture::Diamond });
    let Bullet::Image { picture: BulletPicture::Custom { media } } = &got[1] else { panic!("своя картинка: {:?}", got[1]) };
    assert_eq!(back.media.get(media).unwrap().bytes, doc.media.get(&own).unwrap().bytes, "та же картинка");
    for p in &t.body.paragraphs {
        assert!((p.style.bullet_size.unwrap() - 0.4).abs() < 1e-6, "размер: {:?}", p.style.bullet_size);
    }
    assert!(back.referenced_media().contains(media), "картинка маркера держится в документе");
}

#[test]
fn powerpoint_picture_bullet_without_our_name_is_a_custom_image() {
    let (doc, _) = bullets_document();
    let bytes = export_pptx(&doc).unwrap();
    // Чужой файл: расширения MyKeynote нет.
    let (back, _) = import_pptx(&strip_mk(&bytes)).unwrap();
    let t = last_text(&back);
    for p in &t.body.paragraphs {
        let Some(Bullet::Image { picture: BulletPicture::Custom { media } }) = &p.style.bullet else { panic!("{:?}", p.style.bullet) };
        assert!(back.media.get(media).is_some());
    }
}

#[test]
fn own_picture_in_master_style_comes_from_the_master_links_not_the_slide() {
    let (doc, _) = bullets_document();
    let marker = png(6, 6, [250, 160, 0]);
    // Как файл PowerPoint: у основного текста мастера — своя картинка пункта по связи мастера.
    let bytes = rewrite(&export_pptx(&doc).unwrap(), |name, xml| {
        if name == "ppt/slideMasters/_rels/slideMaster1.xml.rels" {
            return xml.replace(
                "</Relationships>",
                r#"<Relationship Id="rId900" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/master-bullet.png"/></Relationships>"#,
            );
        }
        // Слайды и макеты без своих знаков пунктов — пункт берётся из мастера.
        if name.starts_with("ppt/slides/slide") || name.starts_with("ppt/slideLayouts/slideLayout") {
            return without_bullet_marks(&xml);
        }
        if name != "ppt/slideMasters/slideMaster1.xml" {
            return xml;
        }
        let at = xml.find("<p:bodyStyle>").expect("bodyStyle");
        let (head, tail) = xml.split_at(at);
        let lvl = tail.find("<a:lvl1pPr").unwrap();
        let close = lvl + tail[lvl..].find("</a:lvl1pPr>").unwrap();
        let body = format!("{}{}", &tail[..lvl], without_bullet_marks(&tail[lvl..close]));
        format!("{head}{body}<a:buBlip><a:blip r:embed=\"rId900\"/></a:buBlip>{}", &tail[close..])
    });
    let bytes = add_part(&bytes, "ppt/media/master-bullet.png", &marker);
    let (back, report) = import_pptx(&strip_mk(&bytes)).unwrap();
    assert!(!report.skipped.iter().any(|l| l.contains("пункта")), "{:?}", report.skipped);
    let objects = back.presentation.slides.iter().flat_map(|s| s.objects.iter()).chain(back.presentation.theme.layouts.iter().flat_map(|l| l.objects.iter()));
    let found = objects.filter_map(|o| o.text_content()).any(|t| {
        std::iter::once(&t.paragraph_style).chain(t.body.paragraphs.iter().map(|p| &p.style)).any(|st| {
            matches!(&st.bullet, Some(Bullet::Image { picture: BulletPicture::Custom { media } }) if back.media.get(media).is_some_and(|m| m.bytes[..] == marker[..]))
        })
    });
    assert!(found, "картинка пункта из мастера дошла до текста");
}

/// XML без явных знаков пунктов (`a:buNone`, `a:buChar`, `a:buAutoNum`, `a:buBlip`).
fn without_bullet_marks(xml: &str) -> String {
    let mut out = xml.to_string();
    for bu in ["<a:buNone/>", "<a:buChar ", "<a:buAutoNum "] {
        while let Some(i) = out.find(bu) {
            let end = i + out[i..].find("/>").unwrap() + 2;
            out.replace_range(i..end, "");
        }
    }
    while let Some(i) = out.find("<a:buBlip>") {
        let end = i + out[i..].find("</a:buBlip>").unwrap() + "</a:buBlip>".len();
        out.replace_range(i..end, "");
    }
    out
}

/// Пакет с ещё одной частью.
fn add_part(bytes: &[u8], name: &str, data: &[u8]) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        out.raw_copy_file(zip.by_index(i).unwrap()).unwrap();
    }
    out.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
    std::io::Write::write_all(&mut out, data).unwrap();
    out.finish().unwrap().into_inner()
}

/// Тот же пакет без `mk:bullet` (как файл из PowerPoint).
fn strip_mk(bytes: &[u8]) -> Vec<u8> {
    rewrite(bytes, |_, s| {
        let mut t = String::new();
        let mut rest = s.as_str();
        while let Some(i) = rest.find("<mk:bullet ") {
            t.push_str(&rest[..i]);
            let end = rest[i..].find("/>").unwrap();
            rest = &rest[i + end + 2..];
        }
        t.push_str(rest);
        t
    })
}

/// Пакет, где каждая часть XML и файл связей переписаны `edit(имя, текст)`.
fn rewrite(bytes: &[u8], edit: impl Fn(&str, String) -> String) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let name = f.name().unwrap().to_string();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        if name.ends_with(".xml") || name.ends_with(".rels") {
            data = edit(&name, String::from_utf8(data).unwrap()).into_bytes();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut out, &data).unwrap();
    }
    out.finish().unwrap().into_inner()
}
