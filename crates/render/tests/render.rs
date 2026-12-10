use std::collections::HashSet;
use std::sync::{Arc, OnceLock};

use mk_model::*;
use mk_render::*;
use mk_themes::{default_theme, layout_ids, new_presentation};

fn fonts() -> &'static FontLibrary {
    static FONTS: OnceLock<FontLibrary> = OnceLock::new();
    FONTS.get_or_init(FontLibrary::bundled_only)
}

fn blank_doc() -> Document {
    let mut p = new_presentation(default_theme());
    let slide = Arc::make_mut(&mut p.slides[0]);
    slide.layout = layout_ids::BLANK.into();
    slide.objects.clear();
    Document { presentation: p, media: MediaLibrary::default() }
}

fn add(doc: &mut Document, o: SlideObject) -> ObjectId {
    let id = o.id.clone();
    Arc::make_mut(&mut doc.presentation.slides[0]).objects.push(o);
    id
}

fn scene(doc: &Document) -> Scene {
    slide_scene(&doc.presentation, &doc.presentation.slides[0], fonts(), &SceneOptions::default())
}

fn text_box(text: &str, frame: Frame, size: f64, align: TextAlign) -> SlideObject {
    let mut c = TextContent::new(TextRole::Body, text);
    c.char_style.font_size = Some(size);
    c.char_style.color = Some(Color::BLACK);
    c.paragraph_style.align = Some(align);
    c.paragraph_style.bullet = Some(Bullet::None);
    c.insets = Insets::uniform(0.0);
    SlideObject::text(frame, c)
}

fn png(doc: &Document, width: u32) -> image::RgbaImage {
    let s = scene(doc);
    let bytes = rasterize_png(&s, &doc.media, fonts(), width).unwrap();
    image::load_from_memory(&bytes).unwrap().to_rgba8()
}

fn dark(p: &image::Rgba<u8>) -> bool {
    p[3] > 128 && (p[0] as u32 + p[1] as u32 + p[2] as u32) < 200
}

fn glyph_runs(nodes: &[Node], out: &mut Vec<GlyphRun>) {
    for n in nodes {
        match n {
            Node::Group(g) => glyph_runs(&g.children, out),
            Node::Glyphs(r) => out.push(r.clone()),
            _ => {}
        }
    }
}

fn runs(s: &Scene) -> Vec<GlyphRun> {
    let mut out = Vec::new();
    glyph_runs(&s.nodes, &mut out);
    out
}

#[test]
fn scene_has_background_and_one_group_per_object_in_z_order() {
    let mut doc = blank_doc();
    let a = add(&mut doc, SlideObject::shape(Frame::new(0.0, 0.0, 10.0, 10.0), ShapeGeometry::Rectangle, Fill::solid(Color::BLACK)));
    let b = add(&mut doc, SlideObject::shape(Frame::new(0.0, 0.0, 10.0, 10.0), ShapeGeometry::Ellipse, Fill::solid(Color::BLACK)));
    let s = scene(&doc);
    assert_eq!(s.size, Size::new(1920.0, 1080.0));
    let ids: Vec<_> = s.nodes.iter().filter_map(|n| match n {
        Node::Group(g) => g.object.clone(),
        _ => None,
    }).collect();
    assert_eq!(ids, vec![a, b]);
    assert!(matches!(&s.nodes[0], Node::Path(_)), "первым — фон");
}

#[test]
fn layout_decorations_are_drawn_below_slide_objects() {
    let mut doc = blank_doc();
    let mut theme = (*doc.presentation.theme).clone();
    let deco = SlideObject::shape(Frame::new(0.0, 0.0, 1920.0, 20.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(255, 0, 0)));
    let deco_id = deco.id.clone();
    theme.layouts.iter_mut().find(|l| l.id.as_str() == layout_ids::BLANK).unwrap().objects.push(deco);
    doc.presentation.theme = Arc::new(theme);
    let mine = add(&mut doc, SlideObject::shape(Frame::new(0.0, 0.0, 10.0, 10.0), ShapeGeometry::Rectangle, Fill::solid(Color::BLACK)));
    let s = scene(&doc);
    let ids: Vec<_> = s.nodes.iter().filter_map(|n| match n {
        Node::Group(g) => g.object.clone(),
        _ => None,
    }).collect();
    assert_eq!(ids, vec![deco_id, mine]);
}

#[test]
fn hidden_objects_are_skipped() {
    let mut doc = blank_doc();
    let a = add(&mut doc, SlideObject::shape(Frame::new(0.0, 0.0, 10.0, 10.0), ShapeGeometry::Rectangle, Fill::solid(Color::BLACK)));
    let opts = SceneOptions { hidden_objects: HashSet::from([a]), ..Default::default() };
    let s = slide_scene(&doc.presentation, &doc.presentation.slides[0], fonts(), &opts);
    assert!(s.nodes.iter().all(|n| !matches!(n, Node::Group(_))));
}

#[test]
fn hidden_member_of_group_is_skipped() {
    let mut doc = blank_doc();
    let a = SlideObject::shape(Frame::new(0.0, 0.0, 960.0, 540.0), ShapeGeometry::Rectangle, Fill::solid(Color::BLACK));
    let b = SlideObject::shape(Frame::new(960.0, 0.0, 960.0, 540.0), ShapeGeometry::Rectangle, Fill::solid(Color::BLACK));
    let hidden = b.id.clone();
    add(&mut doc, SlideObject::new(Frame::new(0.0, 0.0, 1920.0, 540.0), ObjectContent::Group(GroupObject { objects: vec![a, b] })));
    let opts = SceneOptions { hidden_objects: HashSet::from([hidden]), ..Default::default() };
    let s = slide_scene(&doc.presentation, &doc.presentation.slides[0], fonts(), &opts);
    let svg = scene_to_svg(&s, &doc.media, fonts(), &SvgOptions::default());
    assert_eq!(svg.matches("<path").count(), 2, "фон и один видимый член: {svg}");
}

#[test]
fn text_is_shaped_into_glyph_runs_with_font_data() {
    let mut doc = blank_doc();
    add(&mut doc, text_box("Привет, мир", Frame::new(100.0, 100.0, 1000.0, 200.0), 60.0, TextAlign::Left));
    let s = scene(&doc);
    let r = runs(&s);
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].text, "Привет, мир");
    assert_eq!(r[0].glyphs.len(), "Привет, мир".chars().count());
    let font = &s.fonts[r[0].font];
    assert_eq!(font.family, "Inter");
    assert!(font.data.len() > 10_000, "данные шрифта для PDF");
    assert!(r[0].glyphs.windows(2).all(|w| w[0].x < w[1].x), "глифы идут слева направо");
}

#[test]
fn long_text_wraps_to_several_lines() {
    let mut doc = blank_doc();
    add(&mut doc, text_box("один два три четыре пять шесть семь восемь", Frame::new(0.0, 0.0, 300.0, 600.0), 40.0, TextAlign::Left));
    let r = runs(&scene(&doc));
    let baselines: HashSet<i64> = r.iter().flat_map(|r| r.glyphs.iter().map(|g| g.y as i64)).collect();
    assert!(baselines.len() >= 3, "строк: {}", baselines.len());
    assert!(r.iter().flat_map(|r| &r.glyphs).all(|g| g.x <= 300.0));
}

#[test]
fn center_alignment_centers_the_line() {
    let mut doc = blank_doc();
    add(&mut doc, text_box("Центр", Frame::new(0.0, 0.0, 1000.0, 200.0), 60.0, TextAlign::Center));
    let r = runs(&scene(&doc));
    let first = r[0].glyphs.first().unwrap().x;
    let last = r[0].glyphs.last().unwrap().x;
    let mid = (first + last) / 2.0;
    assert!((mid - 500.0).abs() < 60.0, "середина строки {mid}");
}

#[test]
fn unknown_font_falls_back_to_bundled() {
    let mut doc = blank_doc();
    let mut o = text_box("Шрифт", Frame::new(0.0, 0.0, 500.0, 100.0), 40.0, TextAlign::Left);
    o.text_content_mut().unwrap().char_style.font_family = Some("Нет Такого Шрифта".into());
    add(&mut doc, o);
    let s = scene(&doc);
    let r = runs(&s);
    assert_eq!(s.fonts[r[0].font].family, "Inter");
}

#[test]
fn svg_is_self_contained_and_keeps_object_ids() {
    let mut doc = blank_doc();
    let id = add(&mut doc, text_box("Текст", Frame::new(0.0, 0.0, 500.0, 100.0), 40.0, TextAlign::Left));
    let s = scene(&doc);
    let svg = scene_to_svg(&s, &doc.media, fonts(), &SvgOptions::default());
    assert!(svg.starts_with("<svg"));
    assert!(svg.contains(r#"viewBox="0 0 1920 1080""#));
    assert!(svg.contains(&format!(r#"data-object-id="{id}""#)));
    assert!(!svg.contains("<text"), "текст — контурами, одинаково везде");
    assert!(svg.contains("<path"));
}

#[test]
fn png_has_requested_size_and_background_color() {
    let doc = blank_doc();
    let img = png(&doc, 480);
    assert_eq!((img.width(), img.height()), (480, 270));
    assert_eq!(img.get_pixel(10, 10).0, [255, 255, 255, 255]);
}

#[test]
fn rotated_shape_is_drawn_rotated() {
    let mut doc = blank_doc();
    // Длинная узкая полоса по центру, повёрнутая на 90° — станет вертикальной
    let mut bar = SlideObject::shape(Frame::new(560.0, 520.0, 800.0, 40.0), ShapeGeometry::Rectangle, Fill::solid(Color::BLACK));
    bar.frame.rotation = 90.0;
    add(&mut doc, bar);
    let img = png(&doc, 192);
    assert!(dark(img.get_pixel(96, 20)), "вверху по центру — полоса");
    assert!(!dark(img.get_pixel(30, 54)), "слева по центру — пусто");
}

#[test]
fn glyphs_are_not_upside_down() {
    let mut doc = blank_doc();
    // «Т»: перекладина сверху
    add(&mut doc, text_box("Т", Frame::new(0.0, 0.0, 1000.0, 1000.0), 800.0, TextAlign::Left));
    let img = png(&doc, 1920);
    let s = scene(&doc);
    let r = runs(&s);
    let g = &r[0].glyphs[0];
    let baseline = g.y as u32;
    let cap = (800.0 * 0.70) as u32; // примерная высота прописной
    let count = |y: u32| (0..800).filter(|&x| dark(img.get_pixel(x, y))).count();
    let top_row = count(baseline - cap + 20);
    let bottom_row = count(baseline - 20);
    assert!(top_row > bottom_row * 3, "перекладина сверху: {top_row} против {bottom_row}");
}

#[test]
fn image_object_is_drawn_from_media() {
    let mut doc = blank_doc();
    let mut buf = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(4, 4, image::Rgba([255, 0, 0, 255])).write_to(&mut buf, image::ImageFormat::Png).unwrap();
    let media = doc.media.insert(buf.into_inner(), "image/png", Some((4, 4)));
    add(&mut doc, SlideObject::image(Frame::new(0.0, 0.0, 960.0, 540.0), media));
    let img = png(&doc, 192);
    let p = img.get_pixel(40, 20).0;
    // Чистый sRGB красный [255, 0, 0] в Display P3 PNG даёт ≈ [234, 51, 35].
    assert!(p[0] > 200 && p[1] < 60 && p[2] < 50, "красная картинка: {p:?}");
    assert_eq!(img.get_pixel(150, 80).0, [255, 255, 255, 255], "справа внизу — фон");
}

#[test]
fn table_cells_have_text_and_borders() {
    let mut doc = blank_doc();
    let table = TableObject {
        columns: vec![300.0, 300.0],
        rows: vec![
            TableRow { height: 100.0, cells: vec![TableCell::new("А1"), TableCell::new("Б1")] },
            TableRow { height: 100.0, cells: vec![TableCell::new("А2"), TableCell::new("Б2")] },
        ],
        border: Some(Stroke { color: Color::BLACK, width: 2.0, dash: DashStyle::Solid }),
        header_rows: 1,
        ..TableObject::new(Vec::new(), Vec::new())
    };
    add(&mut doc, SlideObject::new(Frame::new(100.0, 100.0, 600.0, 200.0), ObjectContent::Table(table)));
    let texts: HashSet<String> = runs(&scene(&doc)).into_iter().map(|r| r.text).collect();
    assert_eq!(texts, HashSet::from(["А1".to_string(), "Б1".into(), "А2".into(), "Б2".into()]));
}

#[test]
fn measure_text_grows_with_paragraphs() {
    let theme = default_theme();
    let one = TextContent::new(TextRole::Body, "раз");
    let three = TextContent::new(TextRole::Body, "раз\nдва\nтри");
    let h1 = measure_text(&theme, &one, 800.0, fonts()).height;
    let h3 = measure_text(&theme, &three, 800.0, fonts()).height;
    assert!(h1 > 0.0 && h3 > h1 * 2.5, "{h1} {h3}");
}

/// Как в Keynote: интервал меньше одинарного ужимает строку сверху, низ строки
/// (база и выносные вниз) остаётся на месте. Заголовок «Простой белой» (116 пт,
/// интервал 0,8, по нижнему краю) стоит на той же базе, что и с интервалом 1;
/// первая строка не ужимается выше букв.
#[test]
fn tight_line_spacing_shrinks_line_from_top() {
    let baseline = |spacing: f64, valign: VerticalAlign| {
        let mut doc = blank_doc();
        let mut o = text_box("Заголовок", Frame::new(0.0, 0.0, 1700.0, 366.0), 116.0, TextAlign::Left);
        let c = o.text_content_mut().unwrap();
        c.paragraph_style.line_spacing = Some(spacing);
        c.vertical_align = valign;
        add(&mut doc, o);
        runs(&scene(&doc))[0].glyphs[0].y
    };
    let (b8, b1) = (baseline(0.8, VerticalAlign::Bottom), baseline(1.0, VerticalAlign::Bottom));
    assert!((b8 - b1).abs() < 0.01, "по нижнему краю: {b8} и {b1}");
    // Первую строку текста Keynote не ужимает выше букв (замер Q30): по верхнему краю база
    // поднимается самое большее до подъёма шрифта — на единицы точек, а не на 0,2 × 1,2 × 116.
    let (t8, t1) = (baseline(0.8, VerticalAlign::Top), baseline(1.0, VerticalAlign::Top));
    assert!((-0.01..4.0).contains(&(t1 - t8)), "по верхнему краю: {t8} и {t1}");
}

#[test]
fn shrink_text_autofit_keeps_text_inside_frame() {
    let mut doc = blank_doc();
    let mut o = text_box("очень много текста ".repeat(20).trim(), Frame::new(0.0, 0.0, 400.0, 150.0), 60.0, TextAlign::Left);
    o.text_content_mut().unwrap().autofit = AutoFit::ShrinkText;
    add(&mut doc, o);
    let r = runs(&scene(&doc));
    let max_y = r.iter().flat_map(|r| &r.glyphs).map(|g| g.y).fold(0.0f32, f32::max);
    assert!(max_y <= 150.0, "последняя строка на {max_y}");
    assert!(r[0].size < 60.0);
}

#[test]
fn bullets_are_drawn_before_list_items() {
    let mut doc = blank_doc();
    let mut o = text_box("пункт", Frame::new(0.0, 0.0, 800.0, 200.0), 40.0, TextAlign::Left);
    o.text_content_mut().unwrap().paragraph_style.bullet = Some(Bullet::Char { char: "•".into() });
    add(&mut doc, o);
    let r = runs(&scene(&doc));
    let bullet = r.iter().find(|r| r.text == "•").expect("маркер");
    let item = r.iter().find(|r| r.text == "пункт").unwrap();
    assert!(bullet.glyphs[0].x < item.glyphs[0].x);
}

// ---------- Расстановка: зеркальность, отражение, группы

fn triangle_corner() -> ShapeGeometry {
    ShapeGeometry::path("M0 0 L1 0 L0 1 Z")
}

fn red() -> Fill {
    Fill::solid(Color::rgb(255, 0, 0))
}

fn is_red(p: &image::Rgba<u8>) -> bool {
    p[0] > 200 && p[1] < 60 && p[2] < 60
}

#[test]
fn flipped_shape_is_mirrored() {
    let mut doc = blank_doc();
    let plain = SlideObject::shape(Frame::new(0.0, 0.0, 960.0, 540.0), triangle_corner(), Fill::solid(Color::BLACK));
    let mut flipped = SlideObject::shape(Frame::new(960.0, 0.0, 960.0, 540.0), triangle_corner(), Fill::solid(Color::BLACK));
    flipped.flip_horizontal = true;
    add(&mut doc, plain);
    add(&mut doc, flipped);
    let img = png(&doc, 192);
    assert!(dark(img.get_pixel(5, 5)), "без отражения прямой угол слева сверху");
    assert!(!dark(img.get_pixel(90, 5)), "правее — пусто");
    assert!(dark(img.get_pixel(186, 5)), "отражённая фигура: угол справа сверху");
    assert!(!dark(img.get_pixel(100, 5)), "отражённая фигура: слева сверху пусто");
}

#[test]
fn vertical_flip_turns_shape_upside_down() {
    let mut doc = blank_doc();
    let mut o = SlideObject::shape(Frame::new(0.0, 0.0, 960.0, 540.0), triangle_corner(), Fill::solid(Color::BLACK));
    o.flip_vertical = true;
    add(&mut doc, o);
    let img = png(&doc, 192);
    assert!(dark(img.get_pixel(5, 48)), "угол внизу слева");
    assert!(dark(img.get_pixel(60, 48)), "основание треугольника внизу");
    // Без зеркала на этой высоте фигура доходила бы до x=87; в зеркале у верхнего края — острие у самого угла.
    assert!(!dark(img.get_pixel(60, 5)), "вверху правее острия пусто");
}

/// Знак масштаба по горизонтали и вертикали у глифов (композиция преобразований).
fn glyph_scales(nodes: &[Node], t: Transform, out: &mut Vec<(f32, f32)>) {
    for n in nodes {
        match n {
            Node::Group(g) => glyph_scales(&g.children, g.transform.then(&t), out),
            Node::Glyphs(_) => out.push((t.a, t.d)),
            _ => {}
        }
    }
}

#[test]
fn text_inside_flipped_shape_is_not_mirrored() {
    let mut doc = blank_doc();
    let mut o = SlideObject::shape(Frame::new(100.0, 100.0, 600.0, 300.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(200, 200, 200)));
    if let ObjectContent::Shape(s) = &mut o.content {
        s.text = Some(TextContent::new(TextRole::Label, "Текст"));
    }
    o.flip_horizontal = true;
    add(&mut doc, o);
    let mut scales = Vec::new();
    glyph_scales(&scene(&doc).nodes, Transform::IDENTITY, &mut scales);
    assert!(!scales.is_empty());
    assert!(scales.iter().all(|&(a, d)| a > 0.0 && d > 0.0), "текст читается: {scales:?}");
}

#[test]
fn reflection_fades_below_the_object() {
    let mut doc = blank_doc();
    let mut o = SlideObject::shape(Frame::new(660.0, 300.0, 600.0, 300.0), ShapeGeometry::Rectangle, Fill::solid(Color::BLACK));
    o.reflection = Some(Reflection { opacity: 0.5 });
    add(&mut doc, o);
    let img = png(&doc, 1920);
    let near = img.get_pixel(960, 606).0;
    let farther = img.get_pixel(960, 700).0;
    assert!(near[0] < 200 && near[0] > 60, "сразу под объектом — полутёмное отражение: {near:?}");
    assert!(farther[0] > near[0], "ниже отражение светлеет: {farther:?} против {near:?}");
    // Как в Keynote: отражение занимает около 40% высоты (здесь 120 из 300).
    assert!(img.get_pixel(960, 690).0[0] < 255, "на 30% высоты отражение ещё есть");
    assert_eq!(img.get_pixel(960, 730).0, [255, 255, 255, 255], "дальше 40% высоты отражения нет");
    assert_eq!(img.get_pixel(100, 606).0, [255, 255, 255, 255], "в стороне пусто");
}

#[test]
fn no_reflection_means_nothing_below() {
    let mut doc = blank_doc();
    add(&mut doc, SlideObject::shape(Frame::new(660.0, 300.0, 600.0, 300.0), ShapeGeometry::Rectangle, Fill::solid(Color::BLACK)));
    assert_eq!(png(&doc, 1920).get_pixel(960, 606).0, [255, 255, 255, 255]);
}

#[test]
fn reflection_of_flipped_object_mirrors_the_picture_again() {
    let mut doc = blank_doc();
    // Красный угол справа вверху у отражённой по горизонтали фигуры; в отражении он тоже справа, но внизу.
    let mut o = SlideObject::shape(Frame::new(660.0, 300.0, 600.0, 300.0), triangle_corner(), red());
    o.flip_horizontal = true;
    o.reflection = Some(Reflection { opacity: 1.0 });
    add(&mut doc, o);
    let img = png(&doc, 1920);
    assert!(is_red(img.get_pixel(1250, 305)), "фигура: угол справа сверху");
    // В зеркале нижний край объекта — это верх отражения: угол справа и у самой кромки.
    let p = img.get_pixel(1250, 596).0;
    assert!(p[0] > 200, "кромка отражения у края объекта: {p:?}");
}

#[test]
fn rotated_reflection_sits_horizontally_below_lowest_point_like_keynote() {
    // 1. Повёрнутый на 45° оранжевый прямоугольник 320×180 с рамкой 4 pt и reflection=0.70
    //    (как в эталоне Keynote 14.5): нижняя вершина около (1640, 469.6).
    let mut doc = blank_doc();
    let mut f45 = Frame::new(1480.0, 200.0, 320.0, 180.0);
    f45.rotation = 45.0;
    let mut r45 = SlideObject::shape(f45, ShapeGeometry::Rectangle, Fill::solid(Color::rgb(0xE8, 0x80, 0x18)));
    if let ObjectContent::Shape(s) = &mut r45.content {
        s.stroke = Some(Stroke { color: Color::rgb(0x11, 0x11, 0x11), width: 4.0, dash: DashStyle::Solid });
    }
    r45.reflection = Some(Reflection { opacity: 0.70 });

    // 2. Повёрнутый на -25° фиолетовый овал 220×280: реальный нижний край y≈474 (а не угол рамки 513).
    let mut fell = Frame::new(800.0, 200.0, 220.0, 280.0);
    fell.rotation = -25.0;
    let mut ell = SlideObject::shape(fell, ShapeGeometry::Ellipse, Fill::solid(Color::rgb(0x80, 0x30, 0xC8)));
    ell.reflection = Some(Reflection { opacity: 0.70 });

    // 3. Прямой синий прямоугольник 320×180 (контроль зазора 1 px и нелинейного затухания Keynote).
    let mut r0 = SlideObject::shape(Frame::new(120.0, 200.0, 320.0, 180.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(0x20, 0x60, 0xD0)));
    if let ObjectContent::Shape(s) = &mut r0.content {
        s.stroke = Some(Stroke { color: Color::rgb(0x11, 0x11, 0x11), width: 4.0, dash: DashStyle::Solid });
    }
    r0.reflection = Some(Reflection { opacity: 0.70 });

    add(&mut doc, r45);
    add(&mut doc, ell);
    add(&mut doc, r0);
    let img = png(&doc, 1920);

    // Оранжевый 45° (320×180, центр 1640, 290): нижняя вершина сдвинута вправо в (1689.5, 469.6).
    // Под нижней вершиной (x=1690, y=490) видно горизонтальное оранжевое отражение,
    // а под левой приподнятой гранью (x=1520, y=440) — чисто белый (отражение НЕ повёрнуто!).
    let under_tip = img.get_pixel(1690, 490).0;
    assert!(
        under_tip[0] > under_tip[2].saturating_add(40) && under_tip[2] < 220,
        "под нижней вершиной повёрнутого на 45° прямоугольника должно быть горизонтальное оранжевое отражение: {under_tip:?}"
    );
    let under_raised_edge = img.get_pixel(1520, 440).0;
    assert_eq!(
        under_raised_edge,
        [255, 255, 255, 255],
        "под приподнятой левой гранью должно быть пусто (горизонтальный пол, а не наклонное отражение): {under_raised_edge:?}"
    );
    // Потолок высоты отражения ~120 pt (470 + 125 = 595): ниже отражения уже нет.
    assert_eq!(
        img.get_pixel(1690, 595).0,
        [255, 255, 255, 255],
        "ниже потолка 120 pt отражения уже нет"
    );

    // Фиолетовый овал -25° (220×280, центр 910, 340, реальный низ y≈474 в районе x≈930):
    // сразу под овалом на y=486 уже видно отражение!
    let under_ell = img.get_pixel(930, 486).0;
    assert!(
        under_ell[2] > under_ell[1].saturating_add(20) && under_ell[1] < 210,
        "отражение повёрнутого овала должно начинаться прямо под реальной нижней точкой y≈474 (без разрыва до угла рамки): {under_ell:?}"
    );
    assert_eq!(
        img.get_pixel(930, 590).0,
        [255, 255, 255, 255],
        "ниже 40% высоты овала (~108 pt от 474) отражения уже нет"
    );

    // Прямой 0° (y=200..380 + 2 pt рамка = 382): на 50% высоты отражения (y=418) спад мягче линейного (как (1-s)^1.7 у K).
    let mid_r0 = img.get_pixel(280, 418).0;
    // При линейном спаде на s=0.5 альфа=0.35 -> красный канал ≈ 255 - 0.35*(255-32) = 177.
    // При Keynote (1-s)^1.75 альфа≈0.20 -> красный канал > 195.
    assert!(
        mid_r0[0] > 195 && mid_r0[0] < 235,
        "середина отражения должна следовать вогнутому затуханию Keynote: {mid_r0:?}"
    );
}

#[test]
fn text_and_oval_reflections_use_real_font_metrics_and_keynote_fade() {
    // 1. Повёрнутый на -25° фиолетовый овал 220×280 (как в эталоне Keynote 14.5):
    //    высота 270 pt → длина отражения 0,385 * 270 ≈ 104 pt и спад (1-s)^1.75.
    //    На dy=40 (y=494) альфа ≤ 0.34, а на dy=106 (y=560) отражение уже полностью исчезло.
    let mut doc = blank_doc();
    let mut f_ell = Frame::new(520.0, 180.0, 220.0, 280.0);
    f_ell.rotation = -25.0;
    let mut ell = SlideObject::shape(f_ell, ShapeGeometry::Ellipse, Fill::solid(Color::rgb(0x80, 0x30, 0xC8)));
    ell.reflection = Some(Reflection { opacity: 0.70 });
    add(&mut doc, ell);

    // 2. Текстовый блок «HELLO» (без выносных) и «gypjq» (с выносными), кегль 96, reflection=0.70:
    //    границы отражения должны строиться по настоящим метрикам шрифта (ascent / descent+gap),
    //    а не по фиксированной оценке 0.85/0.25 — тогда «HELLO» и «gypjq» имеют одинаковую
    //    линию пола и одинаковую высоту fade (проверим прямо по узлу Fade в Scene!).
    let mut t_caps = text_box("HELLO", Frame::new(100.0, 180.0, 420.0, 220.0), 96.0, TextAlign::Left);
    t_caps.reflection = Some(Reflection { opacity: 0.70 });
    let mut t_desc = text_box("gypjq", Frame::new(980.0, 180.0, 380.0, 220.0), 96.0, TextAlign::Left);
    t_desc.reflection = Some(Reflection { opacity: 0.70 });
    add(&mut doc, t_caps);
    add(&mut doc, t_desc);

    let img = png(&doc, 1920);
    // Овал: тело в (650, 434), низ ≈ 454. На dy=40 (y=494) зелёный канал (самый контрастный у #8030C8):
    let body_g = img.get_pixel(650, 434).0[1] as f32;
    let mid_g = img.get_pixel(650, 494).0[1] as f32;
    let mid_alpha = (255.0 - mid_g) / (255.0 - body_g).max(1.0);
    assert!(
        mid_alpha <= 0.340 && mid_alpha >= 0.280,
        "отражение овала на dy=40 должно совпадать с Keynote (≈0.329, ≤0.340), а не быть плотнее: {mid_alpha:.3}"
    );
    assert_eq!(
        img.get_pixel(650, 560).0,
        [255, 255, 255, 255],
        "на dy=106 под повёрнутым овалом отражение уже закончилось (как в Keynote 14.5)"
    );

    // Текст: проверяем `Fade` в построенной `Scene` для обоих текстовых блоков.
    let sc = scene(&doc);
    let mut text_fades = Vec::new();
    for node in &sc.nodes {
        if let mk_render::Node::Group(g) = node {
            if let Some(mk_render::Node::Group(refl)) = g.children.first() {
                if let Some(fd) = refl.fade {
                    // Берём только текстовые блоки (у них есть Glyphs среди детей).
                    let has_glyphs = g.children.iter().any(|c| matches!(c, mk_render::Node::Glyphs(_))
                        || matches!(c, mk_render::Node::Group(gg) if gg.children.iter().any(|cc| matches!(cc, mk_render::Node::Glyphs(_)))));
                    if has_glyphs {
                        text_fades.push(fd);
                    }
                }
            }
        }
    }
    assert_eq!(text_fades.len(), 2, "оба текстовых блока должны иметь отражение с Fade");
    let fade_h_caps = (text_fades[0].y_from - text_fades[0].y_to).abs();
    let fade_h_desc = (text_fades[1].y_from - text_fades[1].y_to).abs();
    assert!((fade_h_caps - fade_h_desc).abs() < 1e-3, "высота отражения HELLO и gypjq должна быть одинаковой: {fade_h_caps} vs {fade_h_desc}");
    // При захардкоженных 0.85 + 0.25 = 1.10 кегля было бы 1.10 * 96 * 0.40 = 42.24;
    // с настоящими метриками шрифта (ascent + descent + gap ≈ 1.18..1.25) высота больше (≥ 43.0 при 0.385).
    // Более того, проверяем точное совпадение с 0.385 от реальной высоты строки `line_metrics`:
    let rstyle = mk_model::ResolvedCharStyle::from_partial(&mk_model::CharStyle { font_size: Some(96.0), ..Default::default() });
    let real_line_h = mk_render::style_natural_line_height(&rstyle, fonts()) as f32;
    let expected_fade_h = (real_line_h * 0.385).min(118.0);
    assert!(
        (fade_h_caps - expected_fade_h).abs() < 2.0,
        "высота отражения текста должна считаться по настоящим метрикам шрифта (expected≈{expected_fade_h:.2}, got={fade_h_caps:.2})"
    );
}

#[test]
fn rotated_text_reflection_uses_full_frame_width_like_keynote() {
    // По замерам Keynote 14.5 на повёрнутых текстовых блоках (-20° и +15°, в т.ч. широкой рамке 520 pt):
    // Keynote строит пол отражения и видимую высоту по полной ширине текстовой рамки `0..w`
    // (с вертикальными границами по реальным метрикам строк текста, не по пустой высоте `h`).
    let mut doc = blank_doc();

    // 1. Широкая рамка 520 pt с коротким словом «Hi» под +15°:
    //    правый край рамки опускается примерно на 520/2 * sin(15°) ниже центра, поэтому пол
    //    отражения уходит ниже y=365 (тогда как по тесным глифам был бы ≈265).
    let mut f_wide_pos = Frame::new(150.0, 220.0, 520.0, 220.0);
    f_wide_pos.rotation = 15.0;
    let mut t_wide_pos = text_box("Hi", f_wide_pos, 72.0, TextAlign::Left);
    t_wide_pos.reflection = Some(Reflection { opacity: 0.70 });
    add(&mut doc, t_wide_pos);

    // 2. Широкая рамка 520 pt с коротким словом «Hi» под -20°:
    //    правый край рамки уходит вверх на ~520*sin(20°), заметно увеличивая видимую высоту
    //    и длину затухания fade_h (> 85 pt против ≈36 pt по тесным глифам).
    let mut f_wide_neg = Frame::new(900.0, 220.0, 520.0, 220.0);
    f_wide_neg.rotation = -20.0;
    let mut t_wide_neg = text_box("Hi", f_wide_neg, 72.0, TextAlign::Left);
    t_wide_neg.reflection = Some(Reflection { opacity: 0.70 });
    add(&mut doc, t_wide_neg);

    // 3. Двухстрочный блок под +15° (как в эталоне Keynote 14.5: w=380, h=240, кегль 56):
    //    пол отражения должен быть у правого края рамки (`w=380`), а не обрываться у последнего глифа.
    let mut f_two = Frame::new(1480.0, 180.0, 380.0, 240.0);
    f_two.rotation = 15.0;
    let mut t_two = text_box("Строка 1\nСтрока 2 gyp", f_two, 56.0, TextAlign::Left);
    t_two.reflection = Some(Reflection { opacity: 0.70 });
    add(&mut doc, t_two);

    let sc = scene(&doc);
    let mut fades = Vec::new();
    for node in &sc.nodes {
        if let mk_render::Node::Group(g) = node {
            if let Some(mk_render::Node::Group(refl)) = g.children.first() {
                if let Some(fd) = refl.fade {
                    fades.push(fd);
                }
            }
        }
    }
    assert_eq!(fades.len(), 3, "все 3 повёрнутых текстовых блока должны иметь отражение с Fade");

    // 1. Hi +15° в широкой рамке 520 pt: пол отражения опускается к правому нижнему углу рамки (> 365 pt).
    assert!(
        fades[0].y_from > 365.0 && fades[0].y_from < 420.0,
        "у «Hi» +15° в рамке 520 pt пол отражения должен лежать под правым углом рамки (~380 pt), а не под буквами: y_from={:.1}",
        fades[0].y_from
    );
    // 2. Hi -20° в широкой рамке 520 pt: пол у левого края рамки (~403 pt) и длина затухания > 85 pt.
    let fade_h_neg = (fades[1].y_to - fades[1].y_from).abs();
    assert!(
        fades[1].y_from > 395.0 && fades[1].y_from < 420.0,
        "у «Hi» -20° пол отражения должен лежать у левого края рамки (~403 pt): y_from={:.1}",
        fades[1].y_from
    );
    assert!(
        fade_h_neg > 85.0,
        "у «Hi» -20° в широкой рамке 520 pt видимая высота и затухание считаются по всей ширине рамки (>85 pt): fade_h={fade_h_neg:.1}"
    );
    // 3. 2 строки +15°: пол и ширина маски учитывают край рамки (ширина маски ≥ 380*cos(15°) ≈ 367 pt).
    assert!(
        fades[2].width >= 365.0,
        "ширина отражения повёрнутого 2-строчного текста должна охватывать всю рамку (≥365 pt): width={:.1}",
        fades[2].width
    );
}

fn group_of(frame: Frame, members: Vec<SlideObject>) -> SlideObject {
    SlideObject::new(frame, ObjectContent::Group(GroupObject { objects: members }))
}

fn left_black_right_red() -> Vec<SlideObject> {
    vec![
        SlideObject::shape(Frame::new(760.0, 440.0, 100.0, 100.0), ShapeGeometry::Rectangle, Fill::solid(Color::BLACK)),
        SlideObject::shape(Frame::new(1060.0, 440.0, 100.0, 100.0), ShapeGeometry::Rectangle, red()),
    ]
}

#[test]
fn group_members_are_drawn_at_their_slide_frames() {
    let mut doc = blank_doc();
    add(&mut doc, group_of(Frame::new(760.0, 440.0, 400.0, 100.0), left_black_right_red()));
    let img = png(&doc, 1920);
    assert!(dark(img.get_pixel(810, 490)));
    assert!(is_red(img.get_pixel(1110, 490)));
    assert_eq!(img.get_pixel(960, 490).0, [255, 255, 255, 255]);
}

#[test]
fn rotated_group_turns_all_members_around_its_center() {
    let mut doc = blank_doc();
    let mut g = group_of(Frame::new(760.0, 440.0, 400.0, 100.0), left_black_right_red());
    g.frame.rotation = 90.0;
    add(&mut doc, g);
    let img = png(&doc, 1920);
    assert!(dark(img.get_pixel(960, 340)), "левый участник ушёл наверх");
    assert!(is_red(img.get_pixel(960, 640)), "правый — вниз");
    assert_eq!(img.get_pixel(810, 490).0, [255, 255, 255, 255]);
}

#[test]
fn flipped_group_swaps_members_sides() {
    let mut doc = blank_doc();
    let mut g = group_of(Frame::new(760.0, 440.0, 400.0, 100.0), left_black_right_red());
    g.flip_horizontal = true;
    add(&mut doc, g);
    let img = png(&doc, 1920);
    assert!(is_red(img.get_pixel(810, 490)), "красный теперь слева");
    assert!(dark(img.get_pixel(1110, 490)), "чёрный справа");
}

#[test]
fn flipped_group_keeps_member_text_readable() {
    let mut doc = blank_doc();
    let mut label = SlideObject::shape(Frame::new(760.0, 440.0, 200.0, 100.0), ShapeGeometry::Rectangle, Fill::None);
    if let ObjectContent::Shape(s) = &mut label.content {
        s.text = Some(TextContent::new(TextRole::Label, "Тест"));
    }
    let mut g = group_of(Frame::new(760.0, 440.0, 400.0, 100.0), vec![label]);
    g.flip_horizontal = true;
    add(&mut doc, g);
    let mut scales = Vec::new();
    glyph_scales(&scene(&doc).nodes, Transform::IDENTITY, &mut scales);
    assert!(!scales.is_empty());
    assert!(scales.iter().all(|&(a, d)| a > 0.0 && d > 0.0), "{scales:?}");
}

#[test]
fn svg_of_reflection_uses_a_mask() {
    let mut doc = blank_doc();
    let mut o = SlideObject::shape(Frame::new(660.0, 300.0, 600.0, 300.0), ShapeGeometry::Rectangle, Fill::solid(Color::BLACK));
    o.reflection = Some(Reflection { opacity: 0.5 });
    add(&mut doc, o);
    let svg = scene_to_svg(&scene(&doc), &doc.media, fonts(), &SvgOptions::default());
    assert!(svg.contains("<mask"), "{svg}");
}

// ---------- Номер слайда

fn slide_number_box() -> SlideObject {
    let mut o = text_box("#", Frame::new(100.0, 100.0, 300.0, 100.0), 40.0, TextAlign::Left);
    o.placeholder = Some(PlaceholderKind::SlideNumber);
    o
}

fn shown_text(doc: &Document, index: usize) -> String {
    let s = slide_scene(&doc.presentation, &doc.presentation.slides[index], fonts(), &SceneOptions::default());
    runs(&s).iter().map(|r| r.text.clone()).collect::<String>()
}

#[test]
fn slide_number_placeholder_shows_slide_position() {
    let mut doc = blank_doc();
    add(&mut doc, slide_number_box());
    let mut second = (*doc.presentation.slides[0]).clone();
    second.id = SlideId::random();
    doc.presentation.slides.push(Arc::new(second));
    assert_eq!(shown_text(&doc, 0), "1");
    assert_eq!(shown_text(&doc, 1), "2");
}

#[test]
fn slide_number_counts_skipped_slides_and_keeps_surrounding_text() {
    let mut doc = blank_doc();
    let mut o = slide_number_box();
    o.text_content_mut().unwrap().body = TextBody::plain("Стр. #");
    add(&mut doc, o);
    let mut skipped = Slide::new(layout_ids::BLANK.into());
    skipped.skipped = true;
    let mut third = (*doc.presentation.slides[0]).clone();
    third.id = SlideId::random();
    doc.presentation.slides.push(Arc::new(skipped));
    doc.presentation.slides.push(Arc::new(third));
    assert_eq!(shown_text(&doc, 0), "Стр. 1");
    assert_eq!(shown_text(&doc, 2), "Стр. 3");
}

#[test]
fn hash_in_ordinary_text_is_not_replaced() {
    let mut doc = blank_doc();
    add(&mut doc, text_box("#1 в рейтинге", Frame::new(100.0, 100.0, 600.0, 100.0), 40.0, TextAlign::Left));
    assert_eq!(shown_text(&doc, 0), "#1 в рейтинге");
}

/// Макет рисуется как слайд: фон макета, все его объекты (и декор, и
/// заполнители) — отдельными группами с id; «#» номера слайда не заменяется.
#[test]
fn layout_scene_draws_every_layout_object_once_with_its_id() {
    let mut p = new_presentation(default_theme());
    let theme = Arc::make_mut(&mut p.theme);
    let l = theme.layouts.iter_mut().find(|l| l.id.as_str() == layout_ids::TITLE_BODY).unwrap();
    l.background = Some(Fill::solid(Color::rgb(10, 20, 30)));
    l.objects.insert(0, SlideObject::shape(Frame::new(0.0, 0.0, 100.0, 100.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(255, 0, 0))));
    let ids: Vec<ObjectId> = l.objects.iter().map(|o| o.id.clone()).collect();
    let hidden = ids[1].clone();
    let options = SceneOptions { hidden_objects: HashSet::from([hidden.clone()]), ..Default::default() };
    let scene = layout_scene(&p, &layout_ids::TITLE_BODY.into(), fonts(), &options).expect("макет есть");
    let groups: Vec<ObjectId> = scene.nodes.iter().filter_map(|n| match n { Node::Group(g) => g.object.clone(), _ => None }).collect();
    let expected: Vec<ObjectId> = ids.iter().filter(|id| **id != hidden).cloned().collect();
    assert_eq!(groups, expected);
    match &scene.nodes[0] {
        Node::Path(path) => assert_eq!(path.fill, Some(Paint::Solid(Color::rgb(10, 20, 30)))),
        other => panic!("первым должен быть фон: {other:?}"),
    }
    assert!(layout_scene(&p, &"nope".into(), fonts(), &SceneOptions::default()).is_none());
}

/// Картинка слайда (PDF, печать, миниатюры) — исходное положение: действия
/// показа (перемещение, поворот, масштаб, прозрачность) её не меняют.
#[test]
fn actions_do_not_change_static_render() {
    let mut doc = blank_doc();
    let id = add(&mut doc, SlideObject::shape(Frame::new(100.0, 100.0, 200.0, 100.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(0, 120, 255))));
    let svg = |d: &Document| scene_to_svg(&scene(d), &d.media, fonts(), &SvgOptions::default());
    let before = svg(&doc);
    let action = |effect| Build { id: BuildId::random(), object: id.clone(), phase: BuildPhase::Action, effect, trigger: BuildTrigger::OnClick, duration_ms: 1000, delivery: BuildDelivery::AllAtOnce, range: None, text_animation: None };
    Arc::make_mut(&mut doc.presentation.slides[0]).builds = vec![
        action(BuildEffect::Move { points: vec![PathPoint { x: 300.0, y: 50.0 }], curved: false, align_to_path: false, acceleration: Acceleration::None }),
        action(BuildEffect::Rotate { degrees: 90.0, acceleration: Acceleration::None }),
        action(BuildEffect::Resize { percent: 200.0, acceleration: Acceleration::None }),
        action(BuildEffect::Opacity { opacity: 0.2, acceleration: Acceleration::None }),
    ];
    assert_eq!(svg(&doc), before);
}

/// Картинка 100×100 px: левая половина красная, правая синяя.
fn half_red_half_blue(doc: &mut Document) -> MediaId {
    let img = image::RgbaImage::from_fn(100, 100, |x, _| if x < 50 { image::Rgba([255, 0, 0, 255]) } else { image::Rgba([0, 0, 255, 255]) });
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png).unwrap();
    doc.media.insert(buf.into_inner(), "image/png", Some((100, 100)))
}

fn px_red(p: [u8; 4]) -> bool {
    p[0] > 200 && p[1] < 60 && p[2] < 60
}
fn px_blue(p: [u8; 4]) -> bool {
    p[2] > 200 && p[0] < 60 && p[1] < 60
}

#[test]
fn tile_fill_repeats_image_at_its_own_size_times_scale() {
    for (scale, period) in [(None, 100u32), (Some(0.5), 50)] {
        let mut doc = blank_doc();
        let media = half_red_half_blue(&mut doc);
        add(&mut doc, SlideObject::shape(Frame::new(0.0, 0.0, 600.0, 200.0), ShapeGeometry::Rectangle, Fill::Image { media, fit: ImageFit::Tile, scale, tint: None }));
        let img = png(&doc, 1920);
        for k in 0..4 {
            let x0 = k * period;
            assert!(px_red(img.get_pixel(x0 + period / 4, 150).0), "плитка {k}, масштаб {scale:?}: слева красная");
            assert!(px_blue(img.get_pixel(x0 + period * 3 / 4, 150).0), "плитка {k}, масштаб {scale:?}: справа синяя");
        }
    }
}

#[test]
fn original_size_fill_centres_image_without_stretching() {
    let mut doc = blank_doc();
    let media = half_red_half_blue(&mut doc);
    add(&mut doc, SlideObject::shape(Frame::new(0.0, 0.0, 400.0, 400.0), ShapeGeometry::Rectangle, Fill::Image { media, fit: ImageFit::Original, scale: Some(2.0), tint: None }));
    let img = png(&doc, 1920);
    // 200×200 по центру рамки: с 100 по 300.
    assert!(px_red(img.get_pixel(150, 200).0));
    assert!(px_blue(img.get_pixel(250, 200).0));
    assert_eq!(img.get_pixel(50, 200).0, [255, 255, 255, 255], "вокруг картинки — фон слайда");
    assert_eq!(img.get_pixel(200, 50).0, [255, 255, 255, 255], "над картинкой — фон слайда");
}

#[test]
fn advanced_image_fill_lays_tint_over_the_image() {
    let mut doc = blank_doc();
    let media = half_red_half_blue(&mut doc);
    let tint = Some(Color::rgba(0, 255, 0, 128));
    add(&mut doc, SlideObject::shape(Frame::new(0.0, 0.0, 400.0, 400.0), ShapeGeometry::Rectangle, Fill::Image { media, fit: ImageFit::Stretch, scale: None, tint }));
    let img = png(&doc, 1920);
    let p = img.get_pixel(100, 200).0;
    assert!(p[0] > 100 && p[0] < 160 && p[1] > 100 && p[1] < 160 && p[2] < 30, "красный под полупрозрачным зелёным: {p:?}");
    assert_eq!(img.get_pixel(600, 200).0, [255, 255, 255, 255], "за рамкой оттенка нет");
}

#[test]
fn radial_gradient_goes_from_centre_to_corners() {
    let mut doc = blank_doc();
    let stops = vec![GradientStop { midpoint: None, offset: 0.0, color: Color::rgb(255, 0, 0) }, GradientStop { midpoint: None, offset: 1.0, color: Color::rgb(0, 0, 255) }];
    add(&mut doc, SlideObject::shape(Frame::new(0.0, 0.0, 400.0, 400.0), ShapeGeometry::Rectangle, Fill::RadialGradient { stops }));
    let img = png(&doc, 1920);
    assert!(px_red(img.get_pixel(200, 200).0), "в центре — первая точка: {:?}", img.get_pixel(200, 200).0);
    let corner = img.get_pixel(3, 3).0;
    assert!(corner[2] > 220 && corner[0] < 40, "в углу — последняя точка: {corner:?}");
    let edge = img.get_pixel(200, 3).0;
    assert!(edge[0] > 40 && edge[2] > 100, "середина края — между ними: {edge:?}");
}

/// Показ по словам и буквам: у глифов текста номера слова и буквы — только
/// когда у объекта есть такая сборка; маркер идёт с первым словом.
#[test]
fn text_by_word_marks_glyphs_with_word_and_letter() {
    let mut doc = blank_doc();
    let mut t = TextContent::new(TextRole::Body, "");
    t.body.paragraphs = vec![Paragraph::plain("Раз два"), Paragraph::plain("три")];
    let id = add(&mut doc, SlideObject::text(Frame::new(100.0, 100.0, 1200.0, 400.0), t));
    let svg = |d: &Document| scene_to_svg(&scene(d), &d.media, fonts(), &SvgOptions::default());
    assert!(!svg(&doc).contains("data-w="), "без сборки по словам меток нет");

    let build = Build {
        id: BuildId::random(),
        object: id.clone(),
        phase: BuildPhase::In,
        effect: BuildEffect::Dissolve,
        trigger: BuildTrigger::OnClick,
        duration_ms: 500,
        delivery: BuildDelivery::AllAtOnce,
        range: None,
        text_animation: Some(TextAnimation { unit: TextUnit::Word, delay_ms: None }),
    };
    Arc::make_mut(&mut doc.presentation.slides[0]).builds = vec![build];
    let out = svg(&doc);
    let units: Vec<(u32, u32)> = out
        .split("data-w=\"")
        .skip(1)
        .map(|s| {
            let w: u32 = s[..s.find('"').unwrap()].parse().unwrap();
            let c = &s[s.find("data-c=\"").unwrap() + 8..];
            (w, c[..c.find('"').unwrap()].parse().unwrap())
        })
        .collect();
    let words: std::collections::BTreeSet<u32> = units.iter().map(|u| u.0).collect();
    assert_eq!(words.into_iter().collect::<Vec<_>>(), vec![0, 1, 2], "три слова в двух абзацах: {units:?}");
    let letters: std::collections::BTreeSet<u32> = units.iter().map(|u| u.1).collect();
    assert_eq!(letters.len(), 9, "буквы без пробелов: «Раз», «два», «три»: {units:?}");
}

/// «Волшебный сдвиг» по словам или символам: метки слов и букв и сама буква (`data-t`)
/// у текста обоих слайдов перехода (переход — у слайда, с которого уходим, как у Keynote);
/// у остальных слайдов меток нет.
#[test]
fn magic_move_by_words_marks_text_on_both_slides() {
    let mut doc = blank_doc();
    let mut t = TextContent::new(TextRole::Body, "");
    t.body.paragraphs = vec![Paragraph::plain("Раз & два")];
    add(&mut doc, SlideObject::text(Frame::new(100.0, 100.0, 1200.0, 400.0), t));
    let mut second = (*doc.presentation.slides[0]).clone();
    second.id = SlideId::random();
    let mut third = second.clone();
    third.id = SlideId::random();
    Arc::make_mut(&mut doc.presentation.slides[0]).transition =
        Some(Transition { effect: TransitionEffect::MagicMove { fade_unmatched: true, matching: TextUnit::Word }, duration_ms: 1000, trigger: TransitionTrigger::OnClick });
    doc.presentation.slides.push(Arc::new(second));
    doc.presentation.slides.push(Arc::new(third));
    let svg = |i: usize| {
        let sc = slide_scene(&doc.presentation, &doc.presentation.slides[i], fonts(), &SceneOptions::default());
        scene_to_svg(&sc, &doc.media, fonts(), &SvgOptions::default())
    };
    for i in [0, 1] {
        let out = svg(i);
        assert!(out.contains("data-w=") && out.contains(r#"data-t="Р""#) && out.contains(r#"data-t="&amp;""#), "слайд {}: метки и буквы", i + 1);
    }
    assert!(!svg(2).contains("data-w="), "у слайда после — меток нет");
}

/// Показ таблицы по строкам и ячейкам: заливка и текст каждой ячейки — в группе
/// с её местом `data-cell="строка,столбец"`.
#[test]
fn table_cells_are_marked_with_their_place() {
    let mut doc = blank_doc();
    let row = |a: &str, b: &str| TableRow { height: 60.0, cells: vec![TableCell { fill: Fill::solid(Color::rgb(200, 0, 0)), ..TableCell::new(a) }, TableCell::new(b)] };
    let table = TableObject::new(vec![200.0, 200.0], vec![row("a", "b"), row("c", "")]);
    add(&mut doc, SlideObject::new(Frame::new(100.0, 100.0, 400.0, 120.0), ObjectContent::Table(table)));
    let svg = scene_to_svg(&scene(&doc), &doc.media, fonts(), &SvgOptions::default());
    for place in ["0,0", "0,1", "1,0"] {
        assert!(svg.contains(&format!("data-cell=\"{place}\"")), "ячейка {place}");
    }
    assert!(!svg.contains("data-cell=\"1,1\""), "пустая ячейка без заливки — без группы");
    assert_eq!(svg.matches("data-cell=\"0,0\"").count(), 2, "заливка и текст");
}

/// Текст заголовка или подписи объекта: подпись, как у Keynote, серая (#5e5e5e), поэтому порог мягче, чем у `dark`.
fn ink(p: &image::Rgba<u8>) -> bool {
    p[3] > 128 && (p[0] as u32 + p[1] as u32 + p[2] as u32) < 330
}

fn dark_rows(img: &image::RgbaImage, x0: u32, x1: u32, y0: u32, y1: u32) -> usize {
    (y0..y1).filter(|&y| (x0..x1).any(|x| ink(img.get_pixel(x, y)))).count()
}

#[test]
fn title_above_and_caption_below_the_object() {
    let mut doc = blank_doc();
    let mut o = SlideObject::shape(Frame::new(660.0, 400.0, 600.0, 300.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(200, 200, 255)));
    o.title = Some(ObjectTitle::new("Заголовок"));
    o.caption = Some(object_label_text("Подпись"));
    add(&mut doc, o);
    let img = png(&doc, 1920);
    assert!(dark_rows(&img, 660, 1260, 300, 398) > 10, "над объектом — текст заголовка");
    assert!(dark_rows(&img, 660, 1260, 702, 800) > 10, "под объектом — текст подписи");
    assert_eq!(dark_rows(&img, 0, 600, 300, 800), 0, "текст по ширине объекта, не в стороне");
    // Замер Keynote (s55): 16 пт по левому краю с отступом ~4 пт; строка заголовка кончается на ~16 пт выше объекта,
    // подпись начинается на ~13 пт ниже.
    assert!(dark_rows(&img, 662, 700, 300, 398) > 5 && dark_rows(&img, 900, 1260, 300, 800) == 0, "слева, не по центру");
    let rows: Vec<u32> = (300..398).filter(|&y| (660..1260).any(|x| ink(img.get_pixel(x, y)))).collect();
    let (top, bottom) = (rows[0], *rows.last().unwrap());
    assert!((380..=388).contains(&bottom), "низ заголовка на ~16 пт выше объекта: {bottom}");
    assert!(bottom - top <= 14, "16 пт, не 24: высота букв {}", bottom - top);
    let first = (702..800).find(|&y| (660..1260).any(|x| ink(img.get_pixel(x, y)))).unwrap();
    assert!((710..=718).contains(&first), "подпись на ~13 пт ниже объекта: {first}");
}

#[test]
fn title_at_bottom_goes_above_the_caption() {
    let mut doc = blank_doc();
    let mut o = SlideObject::shape(Frame::new(660.0, 300.0, 600.0, 300.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(200, 200, 255)));
    let mut title = ObjectTitle::new("Заголовок");
    title.position = TitlePosition::Bottom;
    o.title = Some(title);
    add(&mut doc, o.clone());
    let only_title = png(&doc, 1920);
    assert_eq!(dark_rows(&only_title, 660, 1260, 200, 298), 0, "внизу — над объектом пусто");
    let below = dark_rows(&only_title, 660, 1260, 602, 760);
    assert!(below > 10, "заголовок под объектом");
    Arc::make_mut(&mut doc.presentation.slides[0]).objects[0].caption = Some(object_label_text("Подпись"));
    let both = png(&doc, 1920);
    assert!(dark_rows(&both, 660, 1260, 602, 900) > below + 10, "подпись ниже заголовка");
}

#[test]
fn table_cell_fill_is_drawn_under_its_own_cell() {
    let mut doc = blank_doc();
    let red = Color::rgb(255, 0, 0);
    let mut cells: Vec<TableCell> = ["А", "Б", "В"].into_iter().map(TableCell::new).collect();
    cells[1].fill = Fill::Solid { color: red };
    let table = TableObject::new(vec![300.0; 3], vec![TableRow { height: 100.0, cells }]);
    add(&mut doc, SlideObject::new(Frame::new(100.0, 100.0, 900.0, 100.0), ObjectContent::Table(table)));
    let img = png(&doc, doc.presentation.slide_size.width as u32);
    let is_red = |x: u32, y: u32| {
        let p = img.get_pixel(x, y);
        p[0] > 200 && p[1] < 60 && p[2] < 60
    };
    // Ячейка Б — от 400 до 700 по x: залита она, а не соседние и не место за таблицей.
    assert!(is_red(600, 170) && is_red(680, 185), "ячейка Б не залита");
    assert!(!is_red(300, 170) && !is_red(850, 170) && !is_red(1150, 170), "заливка ячейки Б попала не на своё место");
}

#[test]
fn image_masked_with_shape_shows_only_inside_the_shape() {
    let mut doc = blank_doc();
    let media = half_red_half_blue(&mut doc);
    let mut obj = SlideObject::image(Frame::new(0.0, 0.0, 400.0, 400.0), media);
    let ObjectContent::Image(img) = &mut obj.content else { unreachable!() };
    img.mask_shape = Some(ShapeGeometry::Ellipse);
    add(&mut doc, obj);
    let img = png(&doc, 1920);
    assert!(px_red(img.get_pixel(100, 200).0), "внутри круга слева — картинка");
    assert!(px_blue(img.get_pixel(300, 200).0), "внутри круга справа — картинка");
    assert!(!px_red(img.get_pixel(15, 15).0), "угол рамки вне круга — пусто");
    assert!(!px_blue(img.get_pixel(385, 385).0), "угол рамки вне круга — пусто");
}

#[test]
fn curved_line_passes_through_its_bent_middle() {
    let mut doc = blank_doc();
    let mut line = SlideObject::shape(Frame::new(200.0, 500.0, 800.0, 20.0), ShapeGeometry::Line { arrow_start: false, arrow_end: true, bend: Some(150.0), start_head: None, end_head: None, elbow: None, connector: false, offsets: [0.0, 0.0] }, Fill::None);
    let ObjectContent::Shape(s) = &mut line.content else { unreachable!() };
    s.stroke = Some(Stroke { color: Color::rgb(0, 0, 0), width: 8.0, dash: DashStyle::Solid });
    add(&mut doc, line);
    let img = png(&doc, 1920);
    // Середина линии ушла на 150 пунктов вверх, на прямой середине пусто.
    assert!(dark(img.get_pixel(600, 360)), "середина кривой выше рамки");
    assert!(!dark(img.get_pixel(600, 510)), "на месте прямой линии пусто");
    // Концы — на месте.
    assert!(dark(img.get_pixel(206, 509)), "начало линии");
    // Стрелка смотрит вдоль кривой: у конца она спускается под углом.
    assert!(dark(img.get_pixel(993, 505)), "конец линии со стрелкой");
    assert!(!dark(img.get_pixel(975, 525)), "стрелка не лежит поперёк, как у прямой");
}

#[test]
fn line_ends_draw_open_kinds_as_outlines_and_solid_kinds_filled() {
    let mut doc = blank_doc();
    let mut line = SlideObject::shape(Frame::new(200.0, 500.0, 800.0, 20.0), ShapeGeometry::line(LineEnd::OpenCircle, LineEnd::Square, None), Fill::None);
    let ObjectContent::Shape(s) = &mut line.content else { unreachable!() };
    s.stroke = Some(Stroke { color: Color::rgb(0, 0, 0), width: 8.0, dash: DashStyle::Solid });
    add(&mut doc, line);
    let img = png(&doc, 1920);
    // Пустой круг в начале: обод тёмный, внутри над линией — пусто.
    assert!(dark(img.get_pixel(200, 496)), "обод круга");
    assert!(!dark(img.get_pixel(200, 502)), "круг пустой внутри");
    // Квадрат в конце залит.
    assert!(dark(img.get_pixel(1010, 520)), "квадрат залит");
    assert!(!dark(img.get_pixel(1000, 532)), "за квадратом пусто");
}

#[test]
fn display_p3_option_writes_document_colors_as_p3_numbers_like_keynote() {
    let mut doc = blank_doc();
    add(&mut doc, SlideObject::shape(Frame::new(0.0, 0.0, 100.0, 100.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(71, 159, 248))));
    add(&mut doc, text_box("Цвет", Frame::new(100.0, 100.0, 1000.0, 200.0), 60.0, TextAlign::Left));
    let s = scene(&doc);
    let plain = scene_to_svg(&s, &doc.media, fonts(), &SvgOptions::default());
    assert!(plain.contains("#479ff8") && !plain.contains("display-p3"), "без флага — hex как раньше");
    let p3 = scene_to_svg(&s, &doc.media, fonts(), &SvgOptions { colors: SvgColors::DisplayP3, ..Default::default() });
    assert!(p3.contains(r#"fill="color(display-p3 0.2784 0.6235 0.9725)""#), "числа те же, пространство P3: {p3}");
    assert!(!p3.contains("fill=\"#"), "и у текста, и у фигур — P3: {p3}");
}

#[test]
fn snapshot_png_keeps_document_numbers_and_carries_display_p3_profile_like_keynote() {
    let mut doc = blank_doc();
    add(&mut doc, SlideObject::shape(Frame::new(0.0, 0.0, 1920.0, 1080.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(71, 159, 248))));
    let png = rasterize_png(&scene(&doc), &doc.media, fonts(), 96).unwrap();
    use image::ImageDecoder;
    let mut decoder = image::codecs::png::PngDecoder::new(std::io::Cursor::new(&png)).unwrap();
    assert_eq!(decoder.icc_profile().unwrap(), Some(display_p3_icc()), "в PNG — профиль Display P3");
    let img = image::load_from_memory(&png).unwrap().to_rgba8();
    assert_eq!(img.get_pixel(48, 27).0, [71, 159, 248, 255], "числа документа как есть");
}

#[test]
fn open_path_draws_its_line_ends() {
    let mut doc = blank_doc();
    let mut g = ShapeGeometry::path("M 0 0.5 L 1 0.5");
    g.set_line_ends(LineEnd::None, LineEnd::Arrow);
    let mut path = SlideObject::shape(Frame::new(200.0, 500.0, 800.0, 20.0), g, Fill::None);
    let ObjectContent::Shape(s) = &mut path.content else { unreachable!() };
    s.stroke = Some(Stroke { color: Color::rgb(0, 0, 0), width: 8.0, dash: DashStyle::Solid });
    add(&mut doc, path);
    let img = png(&doc, 1920);
    assert!(dark(img.get_pixel(985, 503)), "стрелка в конце пути шире линии");
    assert!(!dark(img.get_pixel(215, 503)), "в начале конца нет");
}

#[test]
fn round_dots_are_drawn_with_round_caps_like_keynote() {
    let mut doc = blank_doc();
    let mut line = SlideObject::shape(Frame::new(200.0, 500.0, 800.0, 20.0), ShapeGeometry::line(LineEnd::None, LineEnd::None, None), Fill::None);
    let ObjectContent::Shape(s) = &mut line.content else { unreachable!() };
    s.stroke = Some(Stroke { color: Color::rgb(0, 0, 0), width: 10.0, dash: DashStyle::RoundDot });
    add(&mut doc, line);
    let svg = scene_to_svg(&scene(&doc), &doc.media, fonts(), &SvgOptions::default());
    assert!(svg.contains(r#"stroke-linecap="round""#) && svg.contains(r#"stroke-dasharray="0 20""#), "точка — круг толщиной в линию, шаг — две толщины: {svg}");
    let img = png(&doc, 1920);
    assert!(dark(img.get_pixel(200, 510)), "первая точка — в начале линии");
    assert!(!dark(img.get_pixel(210, 510)), "между точками пусто");
}

#[test]
fn elbow_line_turns_at_right_angles_from_corner_to_corner() {
    let mut doc = blank_doc();
    let geometry = ShapeGeometry::line(LineEnd::None, LineEnd::Arrow, None).with_elbow(Some(Elbow::new(false, false, false, 0.5)));
    let mut line = SlideObject::shape(Frame::new(200.0, 200.0, 800.0, 400.0), geometry, Fill::None);
    let ObjectContent::Shape(s) = &mut line.content else { unreachable!() };
    s.stroke = Some(Stroke { color: Color::rgb(0, 0, 0), width: 8.0, dash: DashStyle::Solid });
    add(&mut doc, line);
    let img = png(&doc, 1920);
    assert!(dark(img.get_pixel(300, 200)), "первый отрезок — по верху рамки");
    assert!(dark(img.get_pixel(600, 400)), "средний — вертикальный посередине");
    assert!(dark(img.get_pixel(800, 600)), "последний — по низу рамки");
    assert!(!dark(img.get_pixel(400, 300)), "по диагонали пусто");
    assert!(!dark(img.get_pixel(300, 600)), "левый нижний угол пуст");
    // Стрелка на конце смотрит вправо, вдоль последнего отрезка: стоит поперёк, вверх и вниз от линии.
    assert!(dark(img.get_pixel(980, 609)) && dark(img.get_pixel(980, 591)), "стрелка поперёк последнего отрезка");
}

#[test]
fn table_formula_draws_its_result() {
    let mut doc = blank_doc();
    let row = |cells: &[&str]| TableRow { height: 40.0, cells: cells.iter().map(|s| TableCell::new(s)).collect() };
    let table = TableObject::new(vec![100.0; 3], vec![row(&["2", "3", "=A1*B1+1"])]);
    add(&mut doc, SlideObject::new(Frame::new(100.0, 100.0, 300.0, 40.0), ObjectContent::Table(table)));
    let text = shown_text(&doc, 0);
    assert!(text.contains('7') && !text.contains('='), "на слайде результат, не формула: {text}");
}

/// Яркость пикселя PNG слайда 1920 (масштаб 1).
fn luma(img: &image::RgbaImage, x: u32, y: u32) -> u32 {
    let p = img.get_pixel(x, y);
    (p[0] as u32 + p[1] as u32 + p[2] as u32) / 3
}

#[test]
fn contact_and_curved_shadows_lie_under_the_bottom_edge_not_beside() {
    for kind in [ShadowKind::Contact { perspective: 10.0 }, ShadowKind::Curved { curve: -0.12 }] {
        let mut doc = blank_doc();
        let mut rect = SlideObject::shape(Frame::new(800.0, 400.0, 300.0, 200.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(60, 130, 246)));
        rect.shadow = Some(Shadow::keynote(Some(kind)));
        add(&mut doc, rect);
        let img = png(&doc, 1920);
        let svg = scene_to_svg(&scene(&doc), &doc.media, fonts(), &SvgOptions::default());
        assert!(!svg.contains("feDropShadow") && !svg.contains("feFlood") && svg.contains("feGaussianBlur"), "{kind:?}: своя размытая фигура, не фильтр тени");
        match kind {
            ShadowKind::Contact { .. } => {
                assert!(luma(&img, 950, 603) < 235, "{kind:?}: под нижним краем темнее фона: {}", luma(&img, 950, 603));
            }
            ShadowKind::Curved { .. } => {
                // По замеру Keynote 14 при curve = −0,12 тень провисает у углов и заметно выгнута вверх в середине.
                assert!(luma(&img, 815, 603) < 210, "под левым углом тень заметна: {}", luma(&img, 815, 603));
                assert!(luma(&img, 1085, 603) < 210, "под правым углом тень заметна: {}", luma(&img, 1085, 603));
                assert!(
                    luma(&img, 815, 604) + 35 < luma(&img, 950, 604),
                    "при −0,12 в середине выраженная дуга вверх: угол {} / середина {}",
                    luma(&img, 815, 604),
                    luma(&img, 950, 604)
                );
            }
        }
        assert!(luma(&img, 950, 700) > 250, "{kind:?}: ниже тени снова фон: {}", luma(&img, 950, 700));
        assert!(luma(&img, 1130, 450) > 250, "{kind:?}: сбоку от фигуры тени нет: {}", luma(&img, 1130, 450));
    }
}

#[test]
fn thick_shape_border_uses_round_join_while_thin_open_path_and_media_frame_stay_sharp() {
    let shape_svg = |geom: ShapeGeometry, width: f64| {
        let mut doc = blank_doc();
        let mut rect = SlideObject::shape(Frame::new(100.0, 100.0, 200.0, 160.0), geom, Fill::solid(Color::rgb(245, 158, 11)));
        if let ObjectContent::Shape(s) = &mut rect.content {
            s.stroke = Some(Stroke { color: Color::rgb(139, 92, 246), width, dash: DashStyle::Solid });
        }
        add(&mut doc, rect);
        scene_to_svg(&scene(&doc), &doc.media, fonts(), &SvgOptions::default())
    };
    assert!(shape_svg(ShapeGeometry::Rectangle, 12.0).contains(r#"stroke-linejoin="round""#), "рамка замкнутой фигуры 12 пт скругляет внешние углы, как в Keynote 14");
    assert!(shape_svg(ShapeGeometry::path("M0 0L1 0L1 1Z"), 12.0).contains(r#"stroke-linejoin="round""#), "замкнутый контур пера 12 пт скругляет углы");
    assert!(!shape_svg(ShapeGeometry::path("M0 0L0.5 1L1 0"), 12.0).contains(r#"stroke-linejoin="round""#), "открытый путь пера с толстой обводкой остаётся острым");
    assert!(!shape_svg(ShapeGeometry::Rectangle, 6.0).contains(r#"stroke-linejoin="round""#), "рамка фигуры 6 пт остаётся с острыми углами");

    let mut doc = blank_doc();
    let mut vid = SlideObject::video(Frame::new(100.0, 100.0, 320.0, 180.0), VideoObject::new(MediaId("m".into())));
    vid.apply_image_style(&mk_model::builtin_image_styles()[5]);
    add(&mut doc, vid);
    let vid_svg = scene_to_svg(&scene(&doc), &doc.media, fonts(), &SvgOptions::default());
    assert!(!vid_svg.contains(r#"stroke-linejoin="round""#), "белая рамка стиля фильма № 6 держит острые углы, как в Keynote 14");
}

/// Замер Keynote (s53): контактная тень гаснет плавно — через 9 пт под краем ещё видна, к 15 пт исчезает;
/// рамка фильтра у тонкой полосы не обрезает размытие.
#[test]
fn contact_shadow_fades_smoothly_like_keynote() {
    let mut doc = blank_doc();
    let mut rect = SlideObject::shape(Frame::new(800.0, 400.0, 300.0, 200.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(60, 130, 246)));
    rect.shadow = Some(Shadow::keynote(Some(ShadowKind::Contact { perspective: 10.0 })));
    add(&mut doc, rect);
    let img = png(&doc, 1920);
    let at = |dy: u32| luma(&img, 950, 600 + dy);
    // Пара с Keynote (замечание R): в центре у края около пятой части черноты, не треть.
    assert!(at(2) < 210, "у края тень заметна: {}", at(2));
    assert!(at(2) < at(5) && at(5) < at(9), "темнее у края, светлее ниже: {} {} {}", at(2), at(5), at(9));
    assert!(at(9) < 253, "через 9 пт тень ещё видна, не обрезана: {}", at(9));
    assert!(at(16) > 252, "к 16 пт тень гаснет: {}", at(16));
}

/// Замечание R по паре с Keynote: контактная тень по бокам выходит дальше за фигуру, в центре светлее.
#[test]
fn contact_shadow_reaches_past_the_sides_and_is_not_too_dark_in_the_middle() {
    let mut doc = blank_doc();
    let mut rect = SlideObject::shape(Frame::new(800.0, 400.0, 300.0, 200.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(60, 130, 246)));
    rect.shadow = Some(Shadow::keynote(Some(ShadowKind::Contact { perspective: 10.0 })));
    add(&mut doc, rect);
    let img = png(&doc, 1920);
    // До правки: тень гасла к 1130 (30 пт за краем), в центре 200 — на 10–15 % темнее Keynote.
    assert!(luma(&img, 1140, 603) < 250 && luma(&img, 760, 603) < 250, "по бокам тень выходит дальше: {} {}", luma(&img, 760, 603), luma(&img, 1140, 603));
    let mid = luma(&img, 950, 603);
    assert!((205..=215).contains(&mid), "в центре светлее прежнего, но тень есть: {mid}");
}

#[test]
fn curved_shadow_is_deeper_at_corners_when_concave() {
    for curve in [-0.12, -0.5] {
        let mut doc = blank_doc();
        // Без рамки (stroke = None, 0 пт): тень заметна у обоих углов и светлее посередине.
        let mut rect = SlideObject::shape(Frame::new(800.0, 400.0, 300.0, 200.0), ShapeGeometry::Rectangle, Fill::solid(Color::WHITE));
        rect.shadow = Some(Shadow::keynote(Some(ShadowKind::Curved { curve })));
        add(&mut doc, rect);
        let img = png(&doc, 1920);
        let left = luma(&img, 815, 605);
        let mid = luma(&img, 950, 605);
        let right = luma(&img, 1085, 605);
        assert!(left < 230 && right < 230, "curve={curve} без рамки: углы дают видимую тень ({left} / {right})");
        assert!(left + 10 < mid && right + 10 < mid, "curve={curve} без рамки: у углов темнее, чем посередине ({left} / {mid} / {right})");
    }
}

/// Показ диаграммы по частям: фон, линия серии и каждый элемент (столбик, точка, доля с меткой) — в группе
/// `data-chart-part`; стадия PDF прячет часть по ключу `объект$часть`.
#[test]
fn chart_parts_are_marked_and_hidden_by_stage() {
    let parts = |svg: &str| -> std::collections::BTreeSet<String> { svg.split("data-chart-part=\"").skip(1).map(|s| s[..s.find('"').unwrap()].to_string()).collect() };
    let chart_svg = |kind: ChartKind, hidden: &[&str]| {
        let mut doc = blank_doc();
        let mut c = ChartObject::sample(kind);
        if kind == ChartKind::Column {
            c.series[0].labels = Some(ValueLabelPosition::Outside);
            c.series[1].values[2] = None;
        }
        let id = add(&mut doc, SlideObject::new(Frame::new(100.0, 100.0, 800.0, 500.0), ObjectContent::Chart(c)));
        let stage = BuildStage { hidden: hidden.iter().map(|k| format!("{}${k}", id.as_str())).collect(), ..BuildStage::default() };
        scene_to_svg(&stage_scene(&scene(&doc), &stage), &doc.media, fonts(), &SvgOptions::default())
    };
    let column = chart_svg(ChartKind::Column, &[]);
    let want: std::collections::BTreeSet<String> = ["bg", "s0c0", "s0c1", "s0c2", "s0c3", "s1c0", "s1c1", "s1c3"].iter().map(|s| s.to_string()).collect();
    assert_eq!(parts(&column), want, "у пустого значения нет элемента");
    assert_eq!(column.matches("data-chart-part=\"s0c1\"").count(), 2, "столбик и его метка значения");
    let line = parts(&chart_svg(ChartKind::Line, &[]));
    assert!(line.contains("s0-") && line.contains("s1-") && line.contains("bg"), "{line:?}");
    let pie = parts(&chart_svg(ChartKind::Pie, &[]));
    assert!(pie.contains("s0c0") && pie.contains("s0c5") && !pie.contains("s1c0"), "{pie:?}");

    let staged = parts(&chart_svg(ChartKind::Column, &["s0c1", "bg"]));
    assert!(!staged.contains("s0c1") && !staged.contains("bg") && staged.contains("s0c0"), "{staged:?}");
}

#[test]
fn video_builtin_styles_render_borders_reflection_and_curved_shadow_outside_frame() {
    let styles = mk_model::builtin_image_styles();
    assert_eq!(styles.len(), 6);

    // Стиль № 2 (отражение 50 %) — заметное отражение под нижним краем ролика
    let mut doc = blank_doc();
    let mut vid = SlideObject::video(Frame::new(600.0, 260.0, 720.0, 405.0), VideoObject::new(MediaId("m".into())));
    vid.apply_image_style(&styles[1]);
    add(&mut doc, vid);
    let img = png(&doc, 1920);
    assert!(luma(&img, 960, 675) < 235, "под нижним краем ролика видно отражение: {}", luma(&img, 960, 675));

    // Стиль № 3 (тень вниз, угол 270°, как у Keynote) — тень под нижним краем ролика
    let mut doc = blank_doc();
    let mut vid = SlideObject::video(Frame::new(600.0, 260.0, 720.0, 405.0), VideoObject::new(MediaId("m".into())));
    vid.apply_image_style(&styles[2]);
    add(&mut doc, vid);
    let img = png(&doc, 1920);
    assert!(luma(&img, 960, 675) < 230, "под нижним краем ролика видна тень: {}", luma(&img, 960, 675));
    assert!(luma(&img, 960, 675) < luma(&img, 960, 250), "снизу тень гуще, чем сверху");

    // Стиль № 6 («Современная рамка»): белая рамка 12 пт + мягкая тень со всех сторон и выгнутая тень снизу (+6 пт)
    let mut doc = blank_doc();
    let mut vid = SlideObject::video(Frame::new(600.0, 260.0, 720.0, 405.0), VideoObject::new(MediaId("m".into())));
    vid.apply_image_style(&styles[5]);
    add(&mut doc, vid);
    let img = png(&doc, 1920);
    // Внешний край рамки: x = 594..1326, y = 254..671. Сверху и сбоку на белом слайде видна мягкая тень.
    let bg = luma(&img, 20, 20);
    assert!(luma(&img, 960, 252) + 3 < bg, "сверху от белой рамки видна мягкая тень: {} против фона {bg}", luma(&img, 960, 252));
    assert!(luma(&img, 592, 460) + 3 < bg, "слева от белой рамки видна мягкая тень: {} против фона {bg}", luma(&img, 592, 460));
    // Под нижним краем: у углов темнее, чем посередине.
    assert!(luma(&img, 608, 675) < luma(&img, 960, 675), "выгнутая тень под белой рамкой темнее у угла: {} / {}", luma(&img, 608, 675), luma(&img, 960, 675));
    // Текст с нулевой обводкой (width = 0) — сдвига тени/отражения нет (stroke_pad == 0).
    let mut doc_zero = blank_doc();
    let mut tb = text_box("A", Frame::new(800.0, 400.0, 300.0, 200.0), 48.0, TextAlign::Center);
    if let ObjectContent::Text(t) = &mut tb.content {
        t.stroke = Some(Stroke { color: Color::BLACK, width: 0.0, dash: DashStyle::Solid });
    }
    tb.shadow = Some(Shadow::keynote(Some(ShadowKind::Curved { curve: -0.12 })));
    add(&mut doc_zero, tb);
    let mut doc_none = blank_doc();
    let mut tb2 = text_box("A", Frame::new(800.0, 400.0, 300.0, 200.0), 48.0, TextAlign::Center);
    tb2.shadow = Some(Shadow::keynote(Some(ShadowKind::Curved { curve: -0.12 })));
    add(&mut doc_none, tb2);
    assert_eq!(png(&doc_zero, 480), png(&doc_none, 480), "у текста с stroke.width=0 тень не сдвигается");
}

#[test]
fn rasterize_png_converts_srgb_images_to_display_p3_and_keeps_p3_images() {
    use image::ImageEncoder;

    // 1. Картинка sRGB (без ICC-профиля) с красным [255, 24, 0] → в Display P3 PNG становится ≈ [234, 58, 35].
    let mut doc = blank_doc();
    let mut srgb_png = Vec::new();
    image::RgbaImage::from_pixel(8, 8, image::Rgba([255, 24, 0, 255]))
        .write_to(&mut std::io::Cursor::new(&mut srgb_png), image::ImageFormat::Png)
        .unwrap();
    let mid = doc.media.insert(srgb_png, "image/png", Some((8, 8)));
    add(&mut doc, SlideObject::image(Frame::new(0.0, 0.0, 960.0, 540.0), mid));
    let out = png(&doc, 192);
    let p = out.get_pixel(40, 20).0;
    assert!((230..=238).contains(&p[0]) && (54..=62).contains(&p[1]) && (31..=39).contains(&p[2]), "sRGB [255,24,0] → P3: {p:?}");

    // 2. Картинка, уже помеченная профилем Display P3, не переводится повторно.
    let mut doc2 = blank_doc();
    let mut p3_png = Vec::new();
    let raw = image::RgbaImage::from_pixel(8, 8, image::Rgba([255, 24, 0, 255]));
    let mut enc = image::codecs::png::PngEncoder::new(&mut p3_png);
    enc.set_icc_profile(display_p3_icc()).unwrap();
    enc.write_image(raw.as_raw(), 8, 8, image::ExtendedColorType::Rgba8).unwrap();
    let mid2 = doc2.media.insert(p3_png, "image/png", Some((8, 8)));
    add(&mut doc2, SlideObject::image(Frame::new(0.0, 0.0, 960.0, 540.0), mid2));
    let out2 = png(&doc2, 192);
    let p2 = out2.get_pixel(40, 20).0;
    assert!(p2[0] >= 253 && p2[1] <= 26 && p2[2] <= 2, "P3 [255,24,0] остаётся P3 без двойного перевода: {p2:?}");
}

/// Собирает минимальный валидный матричный ICC-профиль (v4) с заданными `rXYZ/gXYZ/bXYZ` (уже в D50) и тегом кривой `trc`.
fn build_matrix_trc_icc(r_xyz: [f64; 3], g_xyz: [f64; 3], b_xyz: [f64; 3], trc: Vec<u8>) -> Vec<u8> {
    let s15 = |out: &mut Vec<u8>, v: f64| out.extend_from_slice(&((v * 65536.0).round() as i32).to_be_bytes());
    let xyz_tag = |v: [f64; 3]| {
        let mut t = b"XYZ \0\0\0\0".to_vec();
        v.iter().for_each(|&x| s15(&mut t, x));
        t
    };
    let tags: Vec<(&[u8; 4], Vec<u8>)> = vec![
        (b"rXYZ", xyz_tag(r_xyz)),
        (b"gXYZ", xyz_tag(g_xyz)),
        (b"bXYZ", xyz_tag(b_xyz)),
        (b"rTRC", trc),
    ];
    let mut table = Vec::new();
    let mut body = Vec::new();
    let start = 128 + 4 + 12 * 6;
    for (sig, bytes) in &tags {
        while body.len() % 4 != 0 {
            body.push(0);
        }
        let at = (start + body.len()) as u32;
        let mut push = |s: &[u8; 4]| {
            table.extend_from_slice(s);
            table.extend_from_slice(&at.to_be_bytes());
            table.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
        };
        push(sig);
        if *sig == b"rTRC" {
            push(b"gTRC");
            push(b"bTRC");
        }
        body.extend_from_slice(bytes);
    }
    while body.len() % 4 != 0 {
        body.push(0);
    }
    let size = (start + body.len()) as u32;
    let mut h = Vec::with_capacity(size as usize);
    h.extend_from_slice(&size.to_be_bytes());
    h.extend_from_slice(&[0; 4]);
    h.extend_from_slice(&0x0430_0000u32.to_be_bytes());
    h.extend_from_slice(b"mntrRGB XYZ ");
    h.extend_from_slice(&[0; 12]);
    h.extend_from_slice(b"acspAPPL");
    h.extend_from_slice(&[0; 24]);
    for v in [0.9642, 1.0, 0.8249] {
        s15(&mut h, v);
    }
    h.extend_from_slice(&[0; 48]);
    assert_eq!(h.len(), 128);
    h.extend_from_slice(&6u32.to_be_bytes());
    h.extend_from_slice(&table);
    h.extend_from_slice(&body);
    h
}

#[test]
fn rasterize_png_converts_adobe_rgb_and_rec2020_profiles_to_display_p3() {
    use image::ImageEncoder;

    // 1. Adobe RGB (1998): D50-координаты ICC (rXYZ.X ≈ 0,6097 > 0,48, но это НЕ Display P3), кривая gamma 563/256 ≈ 2,2.
    let mut adobe_trc = b"curv\0\0\0\0".to_vec();
    adobe_trc.extend_from_slice(&1u32.to_be_bytes());
    adobe_trc.extend_from_slice(&563u16.to_be_bytes());
    let adobe_icc = build_matrix_trc_icc(
        [0.609_74, 0.311_11, 0.019_47],
        [0.205_28, 0.625_67, 0.060_87],
        [0.149_19, 0.063_22, 0.744_57],
        adobe_trc,
    );
    let mut adobe_png = Vec::new();
    let raw_adobe = image::RgbaImage::from_pixel(8, 8, image::Rgba([200, 100, 50, 255]));
    let mut enc = image::codecs::png::PngEncoder::new(&mut adobe_png);
    enc.set_icc_profile(adobe_icc).unwrap();
    enc.write_image(raw_adobe.as_raw(), 8, 8, image::ExtendedColorType::Rgba8).unwrap();

    let mut doc = blank_doc();
    let mid = doc.media.insert(adobe_png, "image/png", Some((8, 8)));
    add(&mut doc, SlideObject::image(Frame::new(0.0, 0.0, 960.0, 540.0), mid));
    let out = png(&doc, 192);
    let p = out.get_pixel(40, 20).0;
    // По точной матрице Adobe RGB → Display P3 и gamma 563/256: [200,100,50] → [212, 108, 59] (не остаётся [200,100,50]).
    assert!(p[0].abs_diff(212) <= 2 && p[1].abs_diff(108) <= 2 && p[2].abs_diff(59) <= 2, "Adobe RGB [200,100,50] → P3: {p:?}");

    // 2. Rec.2020: D50-координаты ICC (rXYZ.X ≈ 0,6735 > 0,48, шире Display P3), кривая BT.2020 (para type 3).
    let mut bt2020_trc = b"para\0\0\0\0\0\x03\0\0".to_vec();
    for v in [1.0_f64 / 0.45, 1.0 / 1.099_296_8, 0.099_296_8 / 1.099_296_8, 1.0 / 4.5, 0.081_242_9] {
        bt2020_trc.extend_from_slice(&((v * 65536.0).round() as i32).to_be_bytes());
    }
    let rec2020_icc = build_matrix_trc_icc(
        [0.673_46, 0.279_04, -0.001_94],
        [0.165_66, 0.675_34, 0.029_98],
        [0.125_04, 0.045_61, 0.796_86],
        bt2020_trc,
    );
    let mut rec_png = Vec::new();
    let raw_rec = image::RgbaImage::from_pixel(8, 8, image::Rgba([200, 80, 50, 255]));
    let mut enc2 = image::codecs::png::PngEncoder::new(&mut rec_png);
    enc2.set_icc_profile(rec2020_icc).unwrap();
    enc2.write_image(raw_rec.as_raw(), 8, 8, image::ExtendedColorType::Rgba8).unwrap();

    let mut doc2 = blank_doc();
    let mid2 = doc2.media.insert(rec_png, "image/png", Some((8, 8)));
    add(&mut doc2, SlideObject::image(Frame::new(0.0, 0.0, 960.0, 540.0), mid2));
    let out2 = png(&doc2, 192);
    let p2 = out2.get_pixel(40, 20).0;
    // По точной матрице Rec.2020 → Display P3 и кривой BT.2020: [200,80,50] → [230, 81, 66] (не остаётся [200,80,50]).
    assert!(p2[0].abs_diff(230) <= 2 && p2[1].abs_diff(81) <= 2 && p2[2].abs_diff(66) <= 2, "Rec.2020 [200,80,50] → P3: {p2:?}");
}

#[test]
fn rasterize_png_handles_gray_alpha_and_16bit_png_without_panicking() {
    use image::ImageEncoder;

    // 1. Серая картинка с альфой (LumaA8): левая половина непрозрачный серый 128, правая — прозрачная поверх синего фона.
    let mut la_bytes = Vec::new();
    let mut la_raw = Vec::with_capacity(8 * 8 * 2);
    for _y in 0..8 {
        for x in 0..8 {
            la_raw.push(128u8);
            la_raw.push(if x < 4 { 255u8 } else { 0u8 });
        }
    }
    image::codecs::png::PngEncoder::new(&mut la_bytes)
        .write_image(&la_raw, 8, 8, image::ExtendedColorType::La8)
        .unwrap();

    let mut doc = blank_doc();
    Arc::make_mut(&mut doc.presentation.slides[0]).background = Some(Fill::solid(Color::rgb(20, 80, 220)));
    let mid = doc.media.insert(la_bytes, "image/png", Some((8, 8)));
    add(&mut doc, SlideObject::image(Frame::new(0.0, 0.0, 960.0, 540.0), mid));
    let out = png(&doc, 192);
    let left = out.get_pixel(40, 50).0;
    let right = out.get_pixel(150, 50).0;
    assert!(left[0].abs_diff(128) <= 2 && left[1].abs_diff(128) <= 2 && left[2].abs_diff(128) <= 2, "непрозрачный серый: {left:?}");
    assert!(right[2] > 200 && right[0] < 40, "прозрачная половина открывает синий фон: {right:?}");

    // 2. 16-бит PNG (Rgb16 и Rgba16): декодируется и переводится в Display P3 без паники.
    let mut rgb16_bytes = Vec::new();
    let rgb16 = image::ImageBuffer::from_pixel(8, 8, image::Rgb([65535u16, 6168u16, 0u16]));
    image::DynamicImage::ImageRgb16(rgb16)
        .write_to(&mut std::io::Cursor::new(&mut rgb16_bytes), image::ImageFormat::Png)
        .unwrap();

    let mut doc16 = blank_doc();
    let mid16 = doc16.media.insert(rgb16_bytes, "image/png", Some((8, 8)));
    add(&mut doc16, SlideObject::image(Frame::new(0.0, 0.0, 960.0, 540.0), mid16));
    let out16 = png(&doc16, 192);
    let p16 = out16.get_pixel(40, 20).0;
    assert!((230..=238).contains(&p16[0]) && (54..=62).contains(&p16[1]) && (31..=39).contains(&p16[2]), "16-бит sRGB [255,24,0] → P3: {p16:?}");

    let mut rgba16_bytes = Vec::new();
    let rgba16 = image::ImageBuffer::from_pixel(8, 8, image::Rgba([0u16, 0u16, 65535u16, 32768u16]));
    image::DynamicImage::ImageRgba16(rgba16)
        .write_to(&mut std::io::Cursor::new(&mut rgba16_bytes), image::ImageFormat::Png)
        .unwrap();

    let mut doc16a = blank_doc();
    let mid16a = doc16a.media.insert(rgba16_bytes, "image/png", Some((8, 8)));
    add(&mut doc16a, SlideObject::image(Frame::new(0.0, 0.0, 960.0, 540.0), mid16a));
    let out16a = png(&doc16a, 192);
    let p16a = out16a.get_pixel(40, 20).0;
    assert!(p16a[2] > 200 && p16a[0] > 100 && p16a[0] < 160, "16-бит полупрозрачный синий поверх белого: {p16a:?}");
}

#[test]
fn downscale_premultiplies_alpha_so_white_square_on_transparent_has_no_dark_fringe() {
    // Белый квадрат (255,255,255,255) на прозрачном чёрном фоне (0,0,0,0), 256×256 → уменьшается до 60 px (и 2×2, и билинейно).
    // Поверх белого слайда при прямой (не премультиплицированной) альфе по краям квадрата возникает тёмная серая кайма.
    let mut img = image::RgbaImage::from_pixel(256, 256, image::Rgba([0, 0, 0, 0]));
    for y in 64..192 {
        for x in 64..192 {
            img.put_pixel(x, y, image::Rgba([255, 255, 255, 255]));
        }
    }
    let mut png_bytes = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut png_bytes), image::ImageFormat::Png).unwrap();

    let mut doc = blank_doc();
    let mid = doc.media.insert(png_bytes, "image/png", Some((256, 256)));
    add(&mut doc, SlideObject::image(Frame::new(200.0, 100.0, 300.0, 300.0), mid));
    let out = png(&doc, 384); // 300 * 384/1920 = 60 px (< 256 px: идут проходы 2×2 и билинейный)
    let min_luma = out.pixels().map(|p| p[0].min(p[1]).min(p[2])).min().unwrap();
    assert!(min_luma >= 254, "у края белого квадрата на прозрачном фоне не должно быть тёмной каймы, min канал={min_luma}");
}

#[test]
fn spatial_image_edits_run_before_downscale_for_png_render() {
    // Картинка 200×200: белая левая половина, чёрная перегородка шириной 1 px в x=100, белая правая половина.
    // При уменьшении до 48 px ДО «Мгновенной альфы» перегородка размоется в серый и заливка протечёт в правую половину.
    let mut img = image::RgbaImage::from_pixel(200, 200, image::Rgba([255, 255, 255, 255]));
    for y in 0..200 {
        img.put_pixel(100, y, image::Rgba([0, 0, 0, 255]));
    }
    let mut png_bytes = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut png_bytes), image::ImageFormat::Png).unwrap();

    let mut doc = blank_doc();
    Arc::make_mut(&mut doc.presentation.slides[0]).background = Some(Fill::solid(Color::rgb(20, 80, 220)));
    let mid = doc.media.insert(png_bytes, "image/png", Some((200, 200)));
    let mut obj = SlideObject::image(Frame::new(0.0, 0.0, 960.0, 540.0), mid);
    if let ObjectContent::Image(i) = &mut obj.content {
        i.alpha_cuts.push(AlphaCut { x: 0.25, y: 0.5, tolerance: 0.45, everywhere: false });
    }
    add(&mut doc, obj);
    let out = png(&doc, 96); // картинка 960×540 на слайде 1920×1080 → 48×27 px
    let left = out.get_pixel(12, 13).0;
    let right = out.get_pixel(36, 13).0;
    assert!(left[2] > 180 && left[0] < 60, "левая половина вырезана до синего фона: {left:?}");
    assert!(right[0] > 240 && right[1] > 240 && right[2] > 240, "правая половина осталась белой за перегородкой 1 px: {right:?}");
}

#[test]
fn web_video_renders_poster_or_offline_card_with_style_6_frame() {
    // 1. Без постера (офлайн): рисуется тёмная карточка с подписью YouTube, не пустой белый прямоугольник.
    let mut doc = blank_doc();
    let parsed = parse_web_video_url("https://youtu.be/dQw4w9WgXcQ").unwrap();
    let mut wv = WebVideoObject::from_parsed(parsed);
    wv.title = Some("Демо".into());
    let mut obj = SlideObject::web_video(Frame::new(480.0, 270.0, 960.0, 540.0), wv);
    obj.apply_image_style(&mk_model::builtin_image_styles()[5]);
    add(&mut doc, obj);
    let img = png(&doc, 960);
    // Центр карточки — тёмный фон с белой кнопкой Play, углы карточки — тёмные (#1c1c1e).
    assert!(luma(&img, 260, 160) < 50, "карточка веб-видео без постера должна быть тёмной, не пустой: {}", luma(&img, 260, 160));
    // Под нижним краем белой рамки стиля № 6 у углов видна выгнутая тень.
    assert!(luma(&img, 245, 412) < 235, "под стилем № 6 у веб-видео видна тень: {}", luma(&img, 245, 412));

    // 2. С постером: рисуется сам постер.
    let poster_img = image::RgbaImage::from_pixel(160, 90, image::Rgba([40, 180, 90, 255]));
    let mut poster_bytes = Vec::new();
    poster_img.write_to(&mut std::io::Cursor::new(&mut poster_bytes), image::ImageFormat::Png).unwrap();
    let mut doc2 = blank_doc();
    let pid = doc2.media.insert(poster_bytes, "image/png", Some((160, 90)));
    let mut wv2 = WebVideoObject::from_parsed(parse_web_video_url("https://vimeo.com/76979871").unwrap());
    wv2.poster = Some(pid);
    add(&mut doc2, SlideObject::web_video(Frame::new(480.0, 270.0, 960.0, 540.0), wv2));
    let img2 = png(&doc2, 960);
    let px = img2.get_pixel(480, 270).0;
    assert!(px[1] > 140 && px[0] < 100, "веб-видео с постером рисует постер: {px:?}");
}
