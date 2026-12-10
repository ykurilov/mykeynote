//! Круговые тесты PPTX: модель → PPTX → модель и PPTX → модель → PPTX → модель.
mod common;

use common::*;
use mk_interop::{export_pptx, import_pptx};
use mk_model::*;

#[test]
fn model_to_pptx_to_model_keeps_everything() {
    let doc = sample_document();
    let bytes = export_pptx(&doc).expect("экспорт");
    let (back, report) = import_pptx(&bytes).expect("импорт");
    assert_eq!(report.slide_count, doc.presentation.slides.len() as u32);
    assert!(report.skipped.is_empty(), "при импорте своего файла ничего не теряется: {:?}", report.skipped);
    assert_same_document(&doc, &back);
}

#[test]
fn second_round_trip_is_stable() {
    let doc = sample_document();
    let (once, _) = import_pptx(&export_pptx(&doc).unwrap()).unwrap();
    let (twice, _) = import_pptx(&export_pptx(&once).unwrap()).unwrap();
    assert_same_document(&once, &twice);
}

#[test]
fn fixtures_round_trip() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut seen = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("pptx") {
            continue;
        }
        seen += 1;
        let bytes = std::fs::read(&path).unwrap();
        let (first, report) = import_pptx(&bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(report.slide_count > 0, "{}", path.display());
        let (second, _) = import_pptx(&export_pptx(&first).unwrap()).unwrap();
        assert_same_document(&first, &second);
    }
    assert!(seen > 0, "нет тестовых файлов в {}", dir.display());
}

#[test]
fn garbage_is_bad_file() {
    assert!(matches!(import_pptx(b"not a zip"), Err(mk_interop::InteropError::BadFile(_))));
}

/// Пример для проверки открытием в LibreOffice/PowerPoint:
/// `MK_PPTX_OUT=путь cargo test -p mk-interop --test pptx_roundtrip -- --ignored dump`.
#[test]
#[ignore]
fn dump_sample_pptx() {
    let out = std::env::var("MK_PPTX_OUT").expect("MK_PPTX_OUT");
    std::fs::write(out, export_pptx(&sample_document()).unwrap()).unwrap();
}

/// Файл, сделанный python-pptx по стандартному шаблону PowerPoint.
#[test]
fn python_pptx_file_imports_with_inheritance() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/python-pptx.pptx");
    let (doc, report) = import_pptx(&std::fs::read(path).unwrap()).unwrap();
    let p = &doc.presentation;
    assert_eq!(report.slide_count, 4);
    assert_eq!((p.slide_size.width.round(), p.slide_size.height.round()), (960.0, 540.0), "13,333×7,5 дюйма — 960×540, как у Keynote");

    // 1. Титул: заполнители, кегль заголовка из мастера (44 пт = 44 точки, как у Keynote), заметки.
    let s1 = &p.slides[0];
    assert_eq!(s1.layout.as_str(), "title");
    assert_eq!(s1.notes, "Заметка 1\nВторая строка");
    let title = s1.objects.iter().find(|o| o.placeholder == Some(PlaceholderKind::Title)).expect("заголовок");
    let t = title.text_content().unwrap();
    assert_eq!(t.body.text(), "Привет из python-pptx");
    let size = TextStyleCascade::new(&p.theme, t).text_run(&t.body.paragraphs[0].runs[0]).font_size;
    assert!((size - 44.0).abs() < 0.5, "кегль заголовка {size}");
    assert!(title.frame.width > 500.0, "рамка заголовка из макета: {:?}", title.frame);
    assert!(s1.objects.iter().any(|o| o.placeholder == Some(PlaceholderKind::Subtitle)));

    // 2. Список с уровнями.
    let s2 = &p.slides[1];
    assert_eq!(s2.layout.as_str(), "title-body");
    let body = s2.objects.iter().find(|o| o.placeholder == Some(PlaceholderKind::Body)).unwrap().text_content().unwrap();
    assert_eq!(body.body.paragraphs.iter().map(|p| p.level).collect::<Vec<_>>(), vec![0, 1, 2, 0]);

    // Надпись (txBox="1") — текстовый блок: у Keynote 14.5 в панели нет «Буквицы» (kn-l1-dot-panel).
    let label = p.slides.iter().flat_map(|s| &s.objects).filter_map(|o| o.text_content()).find(|t| t.body.text() == "Надпись").expect("надпись");
    assert_eq!(label.role, TextRole::TextBox);

    // 3. Фигуры, группа (с членами внутри), картинка с обрезкой, таблица с объединением.
    let s3 = &p.slides[2];
    assert_eq!(s3.layout.as_str(), "blank");
    // Фигуры слайда, включая члены групп.
    fn shapes_of<'a>(objects: &'a [SlideObject], out: &mut Vec<&'a ShapeGeometry>) {
        for o in objects {
            match &o.content {
                ObjectContent::Shape(s) => out.push(&s.geometry),
                ObjectContent::Group(g) => shapes_of(&g.objects, out),
                _ => {}
            }
        }
    }
    let mut kinds: Vec<&ShapeGeometry> = Vec::new();
    shapes_of(&s3.objects, &mut kinds);
    // Группа из PPTX остаётся группой: два члена (прямоугольник и треугольник), рамка — охват членов.
    let group = s3.objects.iter().find_map(|o| match &o.content {
        ObjectContent::Group(g) => Some((o, g)),
        _ => None,
    }).expect("группа p:grpSp импортируется как группа");
    assert_eq!(group.1.objects.len(), 2);
    assert!(matches!(&group.1.objects[1].content, ObjectContent::Shape(s) if matches!(s.geometry, ShapeGeometry::Triangle)));
    let f = &group.0.frame;
    assert_eq!((f.x.round(), f.y.round(), f.width.round(), f.height.round()), (288.0, 216.0, 180.0, 72.0), "{f:?}");
    assert!(matches!(kinds[0], ShapeGeometry::RoundedRectangle { .. }), "{kinds:?}");
    assert!(kinds.iter().any(|g| matches!(g, ShapeGeometry::Star { points: 5, .. })), "{kinds:?}");
    assert!(kinds.iter().any(|g| matches!(g, ShapeGeometry::Arrow)), "{kinds:?}");
    assert!(kinds.iter().any(|g| matches!(g, ShapeGeometry::Triangle)), "из группы: {kinds:?}");
    assert!(kinds.iter().any(|g| matches!(g, ShapeGeometry::Line { .. })), "{kinds:?}");
    // Фигура со стилем темы получает заливку из стилей темы (в этом шаблоне — градиент).
    let ObjectContent::Shape(rounded) = &s3.objects[0].content else { panic!() };
    assert!(rounded.fill != Fill::None && rounded.stroke.is_some(), "{:?}", rounded);
    let image = s3.objects.iter().find_map(|o| match &o.content {
        ObjectContent::Image(i) => Some(i),
        _ => None,
    }).unwrap();
    let crop = image.crop.unwrap();
    assert!((crop.left - 0.1).abs() < 1e-3 && (crop.right - 0.2).abs() < 1e-3, "{crop:?}");
    let table = s3.objects.iter().find_map(|o| match &o.content {
        ObjectContent::Table(t) => Some(t),
        _ => None,
    }).unwrap();
    assert_eq!(table.rows[0].cells[0].col_span, 2);
    assert_eq!(table.rows[0].cells.len(), 2);
    assert_eq!(table.rows[1].cells[2].text.body.text(), "1:2");

    eprintln!("отчёт: {:?}", report.skipped);
    // 4. Диаграмма перенесена родной (столбцы, категории и серия), слайд скрыт.
    assert!(p.slides[3].skipped);
    let chart = p.slides[3].objects.iter().find_map(|o| match &o.content {
        ObjectContent::Chart(c) => Some(c),
        _ => None,
    }).expect("диаграмма");
    assert_eq!((chart.kind, chart.categories.clone()), (ChartKind::Column, vec!["A".to_string(), "B".to_string()]));
    assert_eq!(chart.series, [ChartSeries { name: "Ряд".into(), values: vec![Some(1.0), Some(2.0)], labels: None, ..Default::default() }]);
    assert!(!report.skipped.iter().any(|s| s.contains("диаграмма")), "{:?}", report.skipped);
}

/// Для ручной проверки: `MK_PPTX_IN` → импорт → экспорт в `MK_PPTX_OUT`.
#[test]
#[ignore]
fn dump_reexported_pptx() {
    let bytes = std::fs::read(std::env::var("MK_PPTX_IN").unwrap()).unwrap();
    let (doc, report) = import_pptx(&bytes).unwrap();
    eprintln!("отчёт: {:?}", report.skipped);
    std::fs::write(std::env::var("MK_PPTX_OUT").unwrap(), export_pptx(&doc).unwrap()).unwrap();
}

#[test]
fn formatted_notes_survive_pptx() {
    let mut doc = sample_document();
    let mut body = TextBody::plain("Обычный ");
    let mut run = TextRun { text: "жирный курсив".into(), ..Default::default() };
    run.style.bold = Some(true);
    run.style.italic = Some(true);
    run.style.underline = Some(true);
    run.style.font_size = Some(30.0);
    run.style.font_family = Some("Georgia".into());
    body.paragraphs[0].runs.push(run.clone());
    body.paragraphs.push(Paragraph { runs: vec![TextRun { text: "вторая".into(), ..Default::default() }], ..Default::default() });
    let slide = std::sync::Arc::make_mut(&mut doc.presentation.slides[0]);
    slide.notes = body.text();
    slide.notes_body = Some(body.clone());
    let (back, _) = import_pptx(&export_pptx(&doc).unwrap()).unwrap();
    let s = &back.presentation.slides[0];
    assert_eq!(s.notes, "Обычный жирный курсив\nвторая");
    let got = s.notes_body.as_ref().expect("оформление заметок вернулось");
    assert_eq!(got.paragraphs[0].runs.last().unwrap().style, run.style);
}

/// Картинка образца с подписью «Красная картинка».
fn red_picture(doc: &mut Document) -> &mut ImageObject {
    doc.presentation
        .slides
        .iter_mut()
        .flat_map(|s| std::sync::Arc::make_mut(s).objects.iter_mut())
        .find_map(|o| match &mut o.content {
            ObjectContent::Image(i) if i.description == "Красная картинка" => Some(i),
            _ => None,
        })
        .expect("в образце есть красная картинка")
}

#[test]
fn image_smaller_than_its_mask_keeps_negative_crop_through_pptx() {
    // Ползунок маски у Keynote опускается до «картинка вписана»: по одной оси картинка меньше маски,
    // обрезка отрицательная (пустые поля). В PPTX это srcRect с отрицательными долями.
    let mut doc = sample_document();
    let crop = Crop { left: -0.05, top: -1.0 / 6.0, right: 0.1, bottom: -1.0 / 6.0 };
    red_picture(&mut doc).crop = Some(crop);
    let (mut back, _) = import_pptx(&export_pptx(&doc).unwrap()).unwrap();
    let got = red_picture(&mut back).crop.expect("обрезка вернулась");
    for (a, b) in [(got.left, crop.left), (got.top, crop.top), (got.right, crop.right), (got.bottom, crop.bottom)] {
        assert!((a - b).abs() < 1e-4, "{got:?} != {crop:?}");
    }
}

/// PPTX с отметками «первая строка» и «последняя строка» у таблицы из одной-двух строк:
/// заголовки и итоги зажаты тем же пределом, что у окна и агента, — строка тела остаётся (как у Keynote).
#[test]
fn pptx_first_and_last_row_flags_leave_a_body_row() {
    use std::io::{Read, Write};
    let row = |s: &str| TableRow { height: 30.0, cells: vec![TableCell::new(s)] };
    let mut doc = sample_document();
    let start = doc.presentation.slides.len();
    for rows in [vec![row("a")], vec![row("a"), row("b")]] {
        let mut slide = Slide::new("blank".into());
        slide.objects = vec![SlideObject::new(Frame::new(0.0, 0.0, 100.0, 60.0), ObjectContent::Table(TableObject::new(vec![100.0], rows)))];
        doc.presentation.slides.push(slide.into());
    }
    let bytes = mk_interop::export_pptx(&doc).unwrap();
    // Ставим обе отметки прямо в файле, как их пишет PowerPoint.
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let name = f.name().unwrap().to_string();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        if name.starts_with("ppt/slides/slide") && name.ends_with(".xml") {
            let xml = String::from_utf8(data).unwrap();
            let xml = xml.replace("<a:tblPr", "<a:tblPr firstRow=\"1\" lastRow=\"1\"");
            data = xml.into_bytes();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        out.write_all(&data).unwrap();
    }
    let bytes = out.finish().unwrap().into_inner();
    let (back, _) = mk_interop::import_pptx(&bytes).unwrap();
    let edges = |n: usize| {
        let ObjectContent::Table(t) = &back.presentation.slides[n].objects.iter().find(|o| matches!(o.content, ObjectContent::Table(_))).unwrap().content else { unreachable!() };
        (t.rows.len(), t.header_rows, t.footer_rows)
    };
    assert_eq!(edges(start), (1, 0, 0), "одна строка — строка тела");
    assert_eq!(edges(start + 1), (2, 1, 0), "две строки — заголовок и тело, итогов нет");
}

#[test]
fn own_pptx_text_without_second_level_keeps_level_step_and_numbering() {
    // Наш pptx пишет только первый уровень: шаг уровня у абзаца со стилем списка — из стиля,
    // у прочих — как был; «Продолжать с предыдущей» не становится «Начать с:».
    let mut doc = sample_document();
    let mut t = TextContent::new(TextRole::TextBox, "Пункт\nЦифры\nПросто");
    t.body.paragraphs[0].style.list_style = Some("Пункт".into());
    t.body.paragraphs[1].style.bullet = Some(Bullet::numbered());
    let slide = std::sync::Arc::make_mut(&mut doc.presentation.slides[0]);
    slide.objects.push(SlideObject::text(Frame::new(100.0, 100.0, 600.0, 300.0), t));
    let resolved = |d: &Document| {
        let o = d.presentation.slides[0].objects.last().unwrap();
        let ObjectContent::Text(t) = &o.content else { panic!("текст") };
        let c = TextStyleCascade::new(&d.presentation.theme, &t.text);
        t.text.body.paragraphs.iter().map(|p| { let r = c.paragraph_of(p); (r.indent_per_level, r.bullet.clone()) }).collect::<Vec<_>>()
    };
    let (back, _) = import_pptx(&export_pptx(&doc).unwrap()).unwrap();
    assert_eq!(resolved(&back), resolved(&doc));
}
