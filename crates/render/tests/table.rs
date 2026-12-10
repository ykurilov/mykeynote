//! Отрисовка таблиц: линии сетки, оформление частей, рамки ячеек, контур,
//! формат данных и выделение по условию.
use std::sync::{Arc, OnceLock};

use mk_model::*;
use mk_render::*;
use mk_themes::{default_theme, layout_ids, new_presentation};

fn fonts() -> &'static FontLibrary {
    static FONTS: OnceLock<FontLibrary> = OnceLock::new();
    FONTS.get_or_init(FontLibrary::bundled_only)
}

fn doc_with(table: TableObject, frame: Frame) -> Document {
    let mut p = new_presentation(default_theme());
    let slide = Arc::make_mut(&mut p.slides[0]);
    slide.layout = layout_ids::BLANK.into();
    slide.objects.clear();
    slide.objects.push(SlideObject::new(frame, ObjectContent::Table(table)));
    Document { presentation: p, media: MediaLibrary::default() }
}

fn png(doc: &Document) -> image::RgbaImage {
    let s = slide_scene(&doc.presentation, &doc.presentation.slides[0], fonts(), &SceneOptions::default());
    let bytes = rasterize_png(&s, &doc.media, fonts(), 1920).unwrap();
    image::load_from_memory(&bytes).unwrap().to_rgba8()
}

fn texts(doc: &Document) -> Vec<String> {
    fn walk(nodes: &[Node], out: &mut Vec<String>) {
        for n in nodes {
            match n {
                Node::Group(g) => walk(&g.children, out),
                Node::Glyphs(r) => out.push(r.text.clone()),
                _ => {}
            }
        }
    }
    let s = slide_scene(&doc.presentation, &doc.presentation.slides[0], fonts(), &SceneOptions::default());
    let mut out = Vec::new();
    walk(&s.nodes, &mut out);
    out
}

const RED: Color = Color::rgb(230, 20, 20);
const BLUE: Color = Color::rgb(20, 40, 230);

fn near(p: &image::Rgba<u8>, c: Color) -> bool {
    (p[0] as i32 - c.r as i32).abs() < 40 && (p[1] as i32 - c.g as i32).abs() < 40 && (p[2] as i32 - c.b as i32).abs() < 40
}

fn black(width: f64) -> Stroke {
    Stroke { color: Color::BLACK, width, dash: DashStyle::Solid }
}

/// Таблица 3×3 по 200×100 в (100,100), без текста, сетка чёрная 4 pt.
fn grid3() -> TableObject {
    let row = || TableRow { height: 100.0, cells: (0..3).map(|_| TableCell::new("")).collect() };
    TableObject { border: Some(black(4.0)), ..TableObject::new(vec![200.0; 3], vec![row(), row(), row()]) }
}

fn frame3() -> Frame {
    Frame::new(100.0, 100.0, 600.0, 300.0)
}

fn dark(p: &image::Rgba<u8>) -> bool {
    p[3] > 128 && (p[0] as u32 + p[1] as u32 + p[2] as u32) < 150
}

/// Есть ли тёмная линия в окрестности точки (x, y) ±3 px поперёк.
fn line_at(img: &image::RgbaImage, x: u32, y: u32, horizontal: bool) -> bool {
    (0..7).any(|d| {
        let (px, py) = if horizontal { (x, y + d - 3) } else { (x + d - 3, y) };
        dark(img.get_pixel(px, py))
    })
}

#[test]
fn all_gridlines_by_default() {
    let img = png(&doc_with(grid3(), frame3()));
    assert!(line_at(&img, 200, 200, true), "линия между строками тела");
    assert!(line_at(&img, 300, 150, false), "линия между столбцами");
    assert!(line_at(&img, 200, 100, true), "внешний край");
}

#[test]
fn gridline_toggles_hide_lines_by_part() {
    let mut t = grid3();
    t.header_rows = 1;
    t.header_columns = 1;
    t.gridlines = Some(TableGridlines { body_horizontal: false, body_vertical: true, header_rows: true, header_columns: false, footer_rows: true });
    let img = png(&doc_with(t, frame3()));
    // Между двумя строками тела (y=300), посреди столбца тела (x=600): горизонтальные линии тела выключены.
    assert!(!line_at(&img, 600, 300, true), "горизонталь тела скрыта");
    // Вертикаль тела между столбцами 1 и 2 (x=500), в строке тела.
    assert!(line_at(&img, 500, 250, false), "вертикаль тела видна");
    // Под строкой заголовка (y=200) — линия заголовка видна.
    assert!(line_at(&img, 500, 200, true), "линия под заголовком видна");
    // Вертикаль справа от столбца-заголовка (x=300) в строке тела — выключена.
    assert!(!line_at(&img, 300, 350, false), "линия столбца-заголовка скрыта");
}

#[test]
fn look_fills_header_footer_and_alternating_rows() {
    let mut t = grid3();
    t.border = None;
    t.header_rows = 1;
    t.footer_rows = 1;
    t.look = Some(TableLook { header_row_fill: Fill::solid(RED), footer_fill: Fill::solid(BLUE), ..Default::default() });
    let img = png(&doc_with(t.clone(), frame3()));
    assert!(near(img.get_pixel(400, 150), RED), "заголовок");
    assert!(near(img.get_pixel(400, 350), BLUE), "итоги");
    // Чередование: 4 строки, строка тела №2 закрашена.
    let mut t = grid3();
    t.border = None;
    t.header_rows = 1;
    t.rows.push(t.rows[0].clone());
    t.alternating_rows = Some(RED);
    let img = png(&doc_with(t, Frame::new(100.0, 100.0, 600.0, 400.0)));
    assert!(!near(img.get_pixel(400, 250), RED), "первая строка тела — без цвета");
    assert!(near(img.get_pixel(400, 350), RED), "вторая строка тела — цвет чередования");
}

#[test]
fn cell_border_overrides_grid_and_zero_width_removes_it() {
    let mut t = grid3();
    t.rows[0].cells[1].borders = Some(CellBorders { bottom: Some(Stroke { color: RED, width: 8.0, dash: DashStyle::Solid }), ..Default::default() });
    t.rows[1].cells[0].borders = Some(CellBorders { right: Some(Stroke { color: Color::BLACK, width: 0.0, dash: DashStyle::Solid }), ..Default::default() });
    let img = png(&doc_with(t, frame3()));
    assert!(near(img.get_pixel(400, 200), RED), "своя нижняя линия ячейки");
    assert!(!line_at(&img, 300, 250, false), "толщина 0 — линии нет");
    assert!(line_at(&img, 300, 350, false), "соседние линии на месте");
}

#[test]
fn header_separator_from_look() {
    let mut t = grid3();
    t.border = None;
    t.header_rows = 1;
    t.look = Some(TableLook { separator: Some(Stroke { color: RED, width: 6.0, dash: DashStyle::Solid }), ..Default::default() });
    let img = png(&doc_with(t, frame3()));
    assert!(near(img.get_pixel(400, 200), RED), "линия под заголовком");
    assert!(!near(img.get_pixel(400, 300), RED), "в теле её нет");
}

#[test]
fn outline_goes_around_the_table_and_its_title() {
    let mut t = grid3();
    t.border = None;
    t.outline = Some(Stroke { color: RED, width: 6.0, dash: DashStyle::Solid });
    let img = png(&doc_with(t.clone(), frame3()));
    assert!(near(img.get_pixel(400, 100), RED) && near(img.get_pixel(100, 250), RED), "контур по краю");
    assert!(!near(img.get_pixel(400, 200), RED), "внутри контура нет");
    t.title_in_outline = true;
    let mut doc = doc_with(t, frame3());
    Arc::make_mut(&mut doc.presentation.slides[0]).objects[0].title = Some(ObjectTitle::new("Заголовок"));
    let img = png(&doc);
    assert!(!near(img.get_pixel(400, 100), RED), "верх контура поднялся над заголовком");
    assert!((40..98).any(|y| near(img.get_pixel(400, y), RED)), "контур над заголовком");
}

#[test]
fn data_format_changes_shown_text() {
    let mut t = grid3();
    t.rows[0].cells[0] = TableCell { format: Some(CellFormat::Currency { symbol: "₽".into(), decimals: 2, thousands: true }), ..TableCell::new("1500") };
    t.rows[0].cells[1] = TableCell { format: Some(CellFormat::Percent { decimals: Some(0) }), ..TableCell::new("0,25") };
    let shown = texts(&doc_with(t, frame3())).join("|");
    assert!(shown.contains("1\u{a0}500,00\u{a0}₽"), "{shown}");
    assert!(shown.contains("25\u{a0}%"), "{shown}");
}

#[test]
fn checkbox_and_stars_are_drawn_not_written() {
    let mut t = grid3();
    t.border = None;
    t.rows[0].cells[0] = TableCell { format: Some(CellFormat::Checkbox), ..TableCell::new("да") };
    t.rows[1].cells[0] = TableCell { format: Some(CellFormat::StarRating), ..TableCell::new("3") };
    let doc = doc_with(t, frame3());
    assert!(texts(&doc).iter().all(|s| s.trim().is_empty()), "ни «да», ни «3» не написаны");
    let img = png(&doc);
    let painted = |y0: u32, y1: u32| (100..300).flat_map(|x| (y0..y1).map(move |y| (x, y))).filter(|&(x, y)| {
        let p = img.get_pixel(x, y);
        p[0] < 200 || p[1] < 200 || p[2] < 200
    }).count();
    assert!(painted(100, 200) > 30, "флажок нарисован");
    assert!(painted(200, 300) > 60, "звёзды нарисованы");
}

#[test]
fn highlight_rule_paints_matching_cell() {
    let mut t = grid3();
    t.border = None;
    let rule = HighlightRule { condition: HighlightCondition::GreaterThan { value: 10.0 }, fill: Some(RED), text_color: None, bold: false, italic: false };
    t.rows[0].cells[0] = TableCell { highlights: vec![rule.clone()], ..TableCell::new("42") };
    t.rows[0].cells[1] = TableCell { highlights: vec![rule], ..TableCell::new("5") };
    let img = png(&doc_with(t, frame3()));
    assert!(near(img.get_pixel(110, 110), RED), "42 > 10 — закрашена");
    assert!(!near(img.get_pixel(310, 110), RED), "5 — нет");
}

#[test]
fn merged_cell_has_no_inner_line() {
    let mut t = grid3();
    t.rows[0].cells[0].col_span = 2;
    t.rows[0].cells.remove(1);
    let img = png(&doc_with(t, frame3()));
    assert!(!line_at(&img, 300, 150, false), "внутри объединённой ячейки линии нет");
    assert!(line_at(&img, 300, 250, false), "ниже — есть");
}

#[test]
fn cell_without_wrap_keeps_each_paragraph_on_one_line() {
    let long = "Длинный текст ячейки не помещается в узкую колонку";
    let table = |no_wrap: bool| {
        let row = TableRow { height: 100.0, cells: vec![TableCell { no_wrap, ..TableCell::new(long) }] };
        TableObject::new(vec![120.0], vec![row])
    };
    let frame = Frame { x: 100.0, y: 100.0, width: 120.0, height: 100.0, rotation: 0.0 };
    let wrapped = texts(&doc_with(table(false), frame));
    assert!(wrapped.len() > 1 && !wrapped.iter().any(|t| t == long), "с переносом — несколько строк: {wrapped:?}");
    let single = texts(&doc_with(table(true), frame));
    assert_eq!(single, vec![long.to_string()], "без переноса — одна строка");
}

#[test]
fn old_cells_read_with_wrap_on_and_wrap_off_is_saved() {
    // Ячейка старого файла — та же запись без поля noWrap.
    let json = serde_json::to_string(&TableCell::new("a")).unwrap();
    assert!(!json.contains("noWrap"), "перенос по умолчанию не пишется в файл");
    let old: TableCell = serde_json::from_str(&json).unwrap();
    assert!(!old.no_wrap, "в старых файлах поля нет — перенос включён, как в Keynote");
    let off = TableCell { no_wrap: true, ..TableCell::new("a") };
    let back: TableCell = serde_json::from_str(&serde_json::to_string(&off).unwrap()).unwrap();
    assert!(back.no_wrap);
}

#[test]
fn formula_error_is_a_red_sign_in_the_middle_of_the_cell() {
    let mut t = grid3();
    t.border = None;
    t.rows[0].cells[0] = TableCell::new("=1/0");
    let doc = doc_with(t, frame3());
    assert!(texts(&doc).iter().all(|s| s.trim().is_empty()), "ни «Ошибка», ни формулы не написано");
    let img = png(&doc);
    let red = |x0: u32, x1: u32| (x0..x1).flat_map(|x| (100..200).map(move |y| (x, y))).filter(|&(x, y)| {
        let p = img.get_pixel(x, y);
        p[0] > 180 && p[1] < 90 && p[2] < 90
    }).count();
    assert!(red(180, 220) > 40, "красный треугольник посередине");
    assert_eq!(red(100, 160) + red(240, 300), 0, "по краям ячейки пусто");
}

#[test]
fn cell_text_is_measured_without_the_gap_under_its_last_line_like_keynote() {
    let theme = default_theme();
    let one = TableCell::like_keynote("Два").text;
    let full = measure_text(&theme, &one, 400.0, fonts()).height;
    let cell = measure_cell_text(&theme, &one, 400.0, fonts());
    let gap = full - cell;
    assert!(gap > 0.5 && cell > 20.0, "одна строка — подъём и спуск шрифта, без зазора: {full} → {cell}");
    let mut two = one.clone();
    two.body.paragraphs.push(two.body.paragraphs[0].clone());
    let (full2, cell2) = (measure_text(&theme, &two, 400.0, fonts()).height, measure_cell_text(&theme, &two, 400.0, fonts()));
    assert!((full2 - cell2 - gap).abs() < 0.01, "зазор снимается только под последней строкой: {full2} → {cell2}");
}

/// Замер Keynote, тема «Белая»: «Подогнать высоту» у пустой строки новой таблицы — 46 пт
/// (поля 4 + 4, строка Helvetica Neue 32 без зазора).
#[cfg(target_os = "macos")]
#[test]
fn empty_row_of_a_new_table_fits_to_46_pt_like_keynote() {
    let fonts = FontLibrary::with_system_fonts();
    let theme = mk_themes::theme_by_id("white").unwrap();
    let mut t = TableObject::new(vec![432.0], vec![TableRow { height: 130.0, cells: vec![TableCell::like_keynote("")] }]);
    t.fit_rows(&[0], |text, w| measure_cell_text(&theme, text, w, &fonts));
    assert_eq!(t.rows[0].height, 46.0);
}

#[test]
fn gap_under_the_last_line_follows_its_largest_font_not_the_first_run() {
    let theme = default_theme();
    let run = |text: &str, size: f64| TextRun { text: text.into(), style: CharStyle { font_size: Some(size), ..Default::default() }, ..Default::default() };
    let with_runs = |runs: Vec<TextRun>| {
        let mut t = TableCell::like_keynote("").text;
        t.body.paragraphs[0].runs = runs;
        t
    };
    let mixed = measure_cell_text(&theme, &with_runs(vec![run("А", 32.0), run("Б", 64.0)]), 600.0, fonts());
    let big = measure_cell_text(&theme, &with_runs(vec![run("Б", 64.0)]), 600.0, fonts());
    assert!((mixed - big).abs() < 0.5, "строка из 32 и 64 пт — зазор по 64 пт: {mixed} против {big}");
}

fn scene_lifted(doc: &Document, lifted: LiftedLines) -> Scene {
    slide_scene(&doc.presentation, &doc.presentation.slides[0], fonts(), &SceneOptions { lifted_lines: Some(lifted), ..Default::default() })
}

fn scene_texts(s: &Scene) -> Vec<String> {
    fn walk(nodes: &[Node], out: &mut Vec<String>) {
        for n in nodes {
            match n {
                Node::Group(g) => walk(&g.children, out),
                Node::Glyphs(r) => out.push(r.text.trim().to_string()),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(&s.nodes, &mut out);
    out.retain(|t| !t.is_empty());
    out
}

fn scene_png(doc: &Document, s: &Scene) -> image::RgbaImage {
    image::load_from_memory(&rasterize_png(s, &doc.media, fonts(), 1920).unwrap()).unwrap().to_rgba8()
}

/// Протяжка строк в Keynote: переносимые строки на время протяжки уходят из таблицы,
/// таблица смыкается; значения формул считаются по целой таблице.
#[test]
fn lifted_rows_leave_the_table_and_it_closes_up() {
    let mut t = grid3();
    t.rows[0].cells[0] = TableCell::new("5");
    t.rows[1].cells[0] = TableCell::new("7");
    t.rows[2].cells[0] = TableCell::new("=A2*2");
    let doc = doc_with(t, frame3());
    let id = doc.presentation.slides[0].objects[0].id.clone();
    let s = scene_lifted(&doc, LiftedLines { object: id, axis: LineAxis::Rows, from: 1, count: 1 });
    assert_eq!(scene_texts(&s), vec!["5", "14"], "строка 2 ушла, формула по ней считается");
    let img = scene_png(&doc, &s);
    assert!(line_at(&img, 200, 300, true), "низ сомкнутой таблицы — на две строки ниже верха");
    assert!(!line_at(&img, 200, 400, true), "прежнего низа нет");
}

#[test]
fn lifted_columns_leave_the_table_and_other_objects_stay_whole() {
    let mut t = grid3();
    t.rows[0].cells = vec![TableCell::new("a"), TableCell::new("b"), TableCell::new("c")];
    let doc = doc_with(t, frame3());
    let s = scene_lifted(&doc, LiftedLines { object: ObjectId("другой".into()), axis: LineAxis::Columns, from: 0, count: 2 });
    assert_eq!(scene_texts(&s), vec!["a", "b", "c"], "чужая таблица не тронута");
    let id = doc.presentation.slides[0].objects[0].id.clone();
    let s = scene_lifted(&doc, LiftedLines { object: id, axis: LineAxis::Columns, from: 0, count: 2 });
    assert_eq!(scene_texts(&s), vec!["c"]);
    let img = scene_png(&doc, &s);
    assert!(line_at(&img, 300, 150, false), "правый край сомкнутой таблицы — через один столбец");
    assert!(!line_at(&img, 700, 150, false), "прежнего правого края нет");
}

/// Как у Keynote, текст не вылезает за край своей ячейки: ни вбок (без переноса),
/// ни вниз (переносы не влезли по высоте) — лишнее обрезано.
#[test]
fn cell_text_is_clipped_at_the_cell_edge() {
    let long = "Очень длинный текст ячейки, который никак не помещается ни в ширину, ни в высоту ячейки таблицы";
    let red = |no_wrap: bool| {
        let mut c = TableCell { no_wrap, ..TableCell::new(&format!("{long} {long} {long}")) };
        c.text.char_style.color = Some(RED);
        c
    };
    let mut t = grid3();
    t.border = None;
    t.rows[0].cells[0] = red(true);
    t.rows[1].cells[0] = red(false);
    let img = png(&doc_with(t, frame3()));
    let reds = |x0: u32, x1: u32, y0: u32, y1: u32| (x0..x1).flat_map(|x| (y0..y1).map(move |y| (x, y))).filter(|&(x, y)| near(img.get_pixel(x, y), RED)).count();
    assert!(reds(100, 300, 100, 200) > 30, "текст в своей ячейке виден");
    assert_eq!(reds(302, 700, 100, 200), 0, "без переноса — не наползает на соседку справа");
    assert_eq!(reds(100, 300, 302, 400), 0, "с переносом — не наползает на строку ниже");
}
