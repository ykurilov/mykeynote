//! Свои направляющие слайда и макета в PPTX — как у PowerPoint: `p15:sldGuideLst`
//! в расширении слайда или макета, место в восьмых долях пункта.
mod common;

use std::io::{Read, Write};
use std::sync::Arc;

use common::*;
use mk_interop::{export_pptx, import_pptx};
use mk_model::*;

/// PowerPoint 2013+: расширение со своими направляющими слайда (и макета).
const SLD_GUIDE_URI: &str = "{DCECCB84-F9BA-43D5-87BE-67443E8EF086}";

fn guided_document() -> Document {
    let mut doc = sample_document();
    Arc::make_mut(&mut doc.presentation.slides[0]).guides =
        vec![SlideGuide { axis: GuideAxis::Horizontal, position: 270.0 }, SlideGuide { axis: GuideAxis::Vertical, position: 483.5 }];
    let theme = Arc::make_mut(&mut doc.presentation.theme);
    let blank = theme.layouts.iter_mut().find(|l| l.id.as_str() == "blank").unwrap();
    blank.guides = vec![SlideGuide { axis: GuideAxis::Vertical, position: 960.0 }];
    doc
}

fn part(bytes: &[u8], name: &str) -> String {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut s = String::new();
    zip.by_name(name).unwrap().read_to_string(&mut s).unwrap();
    s
}

fn names(bytes: &[u8]) -> Vec<String> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    (0..zip.len()).map(|i| zip.by_index(i).unwrap().name().unwrap().to_string()).collect()
}

fn replace_part(bytes: &[u8], name: &str, f: impl Fn(String) -> String) -> Vec<u8> {
    let mut src = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for i in 0..src.len() {
        let mut e = src.by_index(i).unwrap();
        let entry = e.name().unwrap().to_string();
        let mut data = Vec::new();
        e.read_to_end(&mut data).unwrap();
        if entry == name {
            data = f(String::from_utf8(data).unwrap()).into_bytes();
        }
        out.start_file(entry, zip::write::SimpleFileOptions::default()).unwrap();
        out.write_all(&data).unwrap();
    }
    out.finish().unwrap().into_inner()
}

#[test]
fn slide_guides_are_written_like_powerpoint() {
    let bytes = export_pptx(&guided_document()).unwrap();
    let xml = part(&bytes, "ppt/slides/slide1.xml");
    assert!(xml.contains(SLD_GUIDE_URI), "{xml}");
    assert!(xml.contains("p15:sldGuideLst"), "{xml}");
    assert!(xml.contains(r#"orient="horz" pos="2160""#), "270 пт = 2160 восьмых: {xml}");
    assert!(xml.contains(r#"orient="vert" pos="3868""#), "483,5 пт = 3868 восьмых: {xml}");
    assert_eq!(xml.matches("<p:extLst").count(), 1, "один p:extLst на слайд");
    let plain = part(&bytes, "ppt/slides/slide2.xml");
    assert!(!plain.contains("sldGuideLst"), "слайд без направляющих — без списка");
    let layout = names(&bytes).into_iter().filter(|n| n.starts_with("ppt/slideLayouts/slideLayout") && n.ends_with(".xml")).map(|n| part(&bytes, &n)).find(|x| x.contains(r#"matchingName="blank""#)).unwrap();
    assert!(layout.contains(r#"orient="vert" pos="7680""#), "{layout}");
}

#[test]
fn guides_come_back_from_pptx() {
    let doc = guided_document();
    let (back, _) = import_pptx(&export_pptx(&doc).unwrap()).unwrap();
    assert_eq!(back.presentation.slides[0].guides, doc.presentation.slides[0].guides);
    assert!(back.presentation.slides[1].guides.is_empty());
    let blank = back.presentation.theme.layouts.iter().find(|l| l.id.as_str() == "blank").unwrap();
    assert_eq!(blank.guides, vec![SlideGuide { axis: GuideAxis::Vertical, position: 960.0 }]);
}

/// Файл PowerPoint: по ECMA-376 `orient` по умолчанию «vert» — PowerPoint пишет вертикальную
/// направляющую без него, горизонтальную — с `orient="horz"`; цвет и id не важны.
#[test]
fn powerpoint_guides_without_orient_are_vertical() {
    let bytes = export_pptx(&sample_document()).unwrap();
    let ext = format!(
        r#"<p:ext uri="{SLD_GUIDE_URI}"><p15:sldGuideLst xmlns:p15="http://schemas.microsoft.com/office/powerpoint/2012/main"><p15:guide id="1" pos="1440" userDrawn="1"><p15:clr><a:srgbClr val="FBAE40"/></p15:clr></p15:guide><p15:guide id="2" orient="horz" pos="5760" userDrawn="1"/></p15:sldGuideLst></p:ext>"#
    );
    let bytes = replace_part(&bytes, "ppt/slides/slide2.xml", |x| {
        assert!(!x.contains("sldGuideLst"), "образец без направляющих");
        // Расширение PowerPoint — первым в единственном p:extLst слайда.
        if x.contains("<p:extLst>") { x.replacen("<p:extLst>", &format!("<p:extLst>{ext}"), 1) } else { x.replace("</p:sld>", &format!("<p:extLst>{ext}</p:extLst></p:sld>")) }
    });
    let (back, _) = import_pptx(&bytes).unwrap();
    assert_eq!(back.presentation.slides[1].guides, vec![SlideGuide { axis: GuideAxis::Vertical, position: 180.0 }, SlideGuide { axis: GuideAxis::Horizontal, position: 720.0 }]);
}
