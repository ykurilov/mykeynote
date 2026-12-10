//! PPTX: у PowerPoint нет движущихся фонов — динамический фон слайда уходит
//! запасной картинкой: первым кадром нашего рендера (PNG во весь слайд).
mod common;

use common::*;
use mk_interop::export_pptx;
use mk_model::*;
use std::io::Read;

fn part(bytes: &[u8], name: &str) -> Option<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut f = zip.by_name(name).ok()?;
    let mut out = Vec::new();
    f.read_to_end(&mut out).unwrap();
    Some(out)
}

#[test]
fn dynamic_background_becomes_first_frame_picture() {
    let mut doc = sample_document();
    let mut slide = Slide::new("blank".into());
    let waves = mk_themes::dynamic_backgrounds().into_iter().find(|p| p.id == "greenWaves").unwrap().fill;
    slide.background = Some(waves);
    doc.presentation.slides.push(slide.into());
    let n = doc.presentation.slides.len();

    let bytes = export_pptx(&doc).unwrap();
    let xml = String::from_utf8(part(&bytes, &format!("ppt/slides/slide{n}.xml")).unwrap()).unwrap();
    let bg = &xml[xml.find("<p:bg>").expect("фон слайда")..xml.find("</p:bg>").unwrap()];
    assert!(bg.contains("<a:blipFill"), "фон — картинка: {bg}");
    let rels = String::from_utf8(part(&bytes, &format!("ppt/slides/_rels/slide{n}.xml.rels")).unwrap()).unwrap();
    let target = rels.split("Target=\"../media/").nth(1).expect("связь с картинкой").split('"').next().unwrap().to_string();
    let png = part(&bytes, &format!("ppt/media/{target}")).expect("картинка в пакете");
    let img = image::load_from_memory(&png).unwrap().to_rgba8();
    assert!(img.width() >= 960, "достаточно крупная: {}", img.width());
    // Верх кадра — цвет фона волн (#2f3f49).
    let p = img.get_pixel(img.width() / 2, 4).0;
    assert!((p[0] as i32 - 0x2f).abs() < 12 && (p[2] as i32 - 0x49).abs() < 12, "{p:?}");
}
