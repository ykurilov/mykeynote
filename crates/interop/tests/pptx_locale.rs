//! Экспорт PPTX: числа и даты таблиц — по языку и региону документа, как на экране.
use std::io::Read;
use std::sync::Arc;

use mk_interop::{export_pptx, export_pptx_with_report};
use mk_model::*;
use mk_themes::{default_theme, layout_ids, new_presentation};

fn doc(locale: DocumentLocale) -> Document {
    let mut p = new_presentation(default_theme());
    p.locale = locale;
    let mut number = TableCell::new("1234,5");
    number.format = Some(CellFormat::Number { decimals: Some(2), thousands: true });
    let mut date = TableCell::new("2014-01-05");
    date.format = Some(CellFormat::DateTime { date: DateStyle::Long, time: TimeStyle::None });
    let table = SlideObject::new(
        Frame::new(100.0, 100.0, 600.0, 200.0),
        ObjectContent::Table(TableObject { columns: vec![300.0, 300.0], rows: vec![TableRow { height: 200.0, cells: vec![number, date] }], ..TableObject::new(Vec::new(), Vec::new()) }),
    );
    let mut s = Slide::new(layout_ids::BLANK.into());
    s.objects = vec![table];
    p.slides = vec![Arc::new(s)];
    Document { presentation: p, media: MediaLibrary::default() }
}

fn slide_xml(bytes: Vec<u8>) -> String {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    zip.by_name("ppt/slides/slide1.xml").unwrap().read_to_string(&mut xml).unwrap();
    xml
}

#[test]
fn table_numbers_and_dates_in_pptx_follow_the_document_language() {
    let lang = |l: &str, r: &str| DocumentLocale { language: Some(l.into()), region: Some(r.into()) };
    // Обе дороги экспорта: простой файл и файл с отчётом о предупреждениях.
    for export in [|d: &Document| export_pptx(d).unwrap(), |d: &Document| export_pptx_with_report(d).unwrap().0] {
        let en = slide_xml(export(&doc(lang("en", "US"))));
        assert!(en.contains(">1,234.50<") && en.contains(">January 5, 2014<"), "{en}");
        let de = slide_xml(export(&doc(lang("de", "DE"))));
        assert!(de.contains(">1.234,50<") && de.contains(">5. Januar 2014<"), "{de}");
    }
}
