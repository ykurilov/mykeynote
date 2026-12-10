//! Рендер возможностей вкладки «Текст»: начертание, стили символов, регистр,
//! интервалы, отступы, колонки, буквица.
use std::collections::BTreeSet;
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

fn scene_of(content: TextContent, frame: Frame) -> Scene {
    let mut doc = blank_doc();
    Arc::make_mut(&mut doc.presentation.slides[0]).objects.push(SlideObject::text(frame, content));
    slide_scene(&doc.presentation, &doc.presentation.slides[0], fonts(), &SceneOptions::default())
}

fn content(text: &str, size: f64) -> TextContent {
    let mut c = TextContent::new(TextRole::Body, text);
    c.char_style.font_size = Some(size);
    c.char_style.color = Some(Color::BLACK);
    c.paragraph_style.bullet = Some(Bullet::None);
    c.paragraph_style.align = Some(TextAlign::Left);
    c.insets = Insets::uniform(0.0);
    c
}

fn collect(nodes: &[Node], out: &mut Vec<GlyphRun>) {
    for n in nodes {
        match n {
            Node::Group(g) => collect(&g.children, out),
            Node::Glyphs(r) => out.push(r.clone()),
            _ => {}
        }
    }
}

fn runs(s: &Scene) -> Vec<GlyphRun> {
    let mut out = Vec::new();
    collect(&s.nodes, &mut out);
    out
}

/// Базовые линии строк (по возрастанию, целые точки).
fn baselines(r: &[GlyphRun]) -> Vec<i64> {
    r.iter().flat_map(|r| r.glyphs.iter().map(|g| g.y.round() as i64)).collect::<BTreeSet<_>>().into_iter().collect()
}

fn min_x_on_line(r: &[GlyphRun], baseline: i64) -> f32 {
    r.iter().flat_map(|r| &r.glyphs).filter(|g| g.y.round() as i64 == baseline).map(|g| g.x).fold(f32::MAX, f32::min)
}

fn all_text(r: &[GlyphRun]) -> String {
    r.iter().map(|r| r.text.as_str()).collect()
}

const FRAME: Frame = Frame { x: 0.0, y: 0.0, width: 600.0, height: 800.0, rotation: 0.0 };

#[test]
fn font_weight_picks_the_matching_face() {
    let mut c = content("Жирный", 40.0);
    c.char_style.font_weight = Some(700);
    let s = scene_of(c, FRAME);
    assert_eq!(s.fonts[runs(&s)[0].font].weight, 700);
    let mut c = content("Обычный", 40.0);
    c.char_style.font_weight = Some(400);
    let s = scene_of(c, FRAME);
    assert_eq!(s.fonts[runs(&s)[0].font].weight, 400);
}

/// Насыщенности, которой у шрифта нет, берётся ближайшее начертание этого же шрифта
/// (как в CSS и в редакторе): 500 → 400, 600 → 700. Раньше текст уходил в чужой
/// запасной шрифт — «Утверждение» темы на Baskerville рисовалось рубленым.
#[test]
fn missing_weight_takes_the_nearest_face_of_the_same_font() {
    for (asked, got) in [(500, 400), (300, 400), (600, 700), (900, 700)] {
        let mut c = content("Насыщенность", 40.0);
        c.char_style.font_family = Some("Inter".into());
        c.char_style.font_weight = Some(asked);
        let s = scene_of(c, FRAME);
        let font = &s.fonts[runs(&s)[0].font];
        assert_eq!((font.family.as_str(), font.weight), ("Inter", got), "насыщенность {asked}");
    }
}

#[test]
fn baseline_shift_raises_the_text() {
    let plain = runs(&scene_of(content("Строка", 40.0), FRAME));
    let mut c = content("Строка", 40.0);
    c.char_style.baseline_shift = Some(10.0);
    let raised = runs(&scene_of(c, FRAME));
    let dy = plain[0].glyphs[0].y - raised[0].glyphs[0].y;
    assert!((dy - 10.0).abs() < 0.01, "поднялся на {dy}");
}

#[test]
fn all_caps_and_title_case() {
    let mut c = content("раз два", 40.0);
    c.char_style.capitalization = Some(Capitalization::AllCaps);
    assert_eq!(all_text(&runs(&scene_of(c, FRAME))), "РАЗ ДВА");
    let mut c = content("раз два", 40.0);
    c.char_style.capitalization = Some(Capitalization::StartCase);
    assert_eq!(all_text(&runs(&scene_of(c, FRAME))), "Раз Два");
    // «Для заголовков (англ. формат)»: служебные слова внутри строчные, первое слово — с прописной.
    let mut c = content("the lord of the rings", 40.0);
    c.char_style.capitalization = Some(Capitalization::TitleCase);
    assert_eq!(all_text(&runs(&scene_of(c, FRAME))), "The Lord of the Rings");
}

#[test]
fn superscript_is_smaller_and_raised() {
    // «x» обычным кеглем и «2» индексом в одной строке: индекс меньше и выше или ниже базовой линии «x».
    let with = |script| {
        let mut c = content("x2", 40.0);
        let p = &mut c.body.paragraphs[0];
        p.runs = vec![TextRun { text: "x".into(), ..Default::default() }, TextRun { text: "2".into(), ..Default::default() }];
        p.runs[1].style.script = Some(script);
        let r = runs(&scene_of(c, FRAME));
        let y = |t: &GlyphRun| t.glyphs[0].y;
        let (x, two) = (r.iter().find(|t| t.size > 39.0).unwrap().clone(), r.iter().find(|t| t.size < 39.0).unwrap().clone());
        assert!((two.size - 40.0 * mk_model::SCRIPT_SCALE as f32).abs() < 0.01, "кегль {}", two.size);
        y(&two) - y(&x)
    };
    assert!(with(mk_model::TextScript::Superscript) < -5.0, "выше строки");
    assert!(with(mk_model::TextScript::Subscript) > 2.0, "ниже строки");
    // Строка из одних индексов не становится ниже: подъём от той же базовой линии, как у Keynote.
    let plain = runs(&scene_of(content("x", 40.0), FRAME))[0].glyphs[0].y;
    let mut c = content("x", 40.0);
    c.char_style.script = Some(mk_model::TextScript::Superscript);
    let sup = runs(&scene_of(c, FRAME))[0].glyphs[0].y;
    assert!((plain - sup - 40.0 * mk_model::SUPERSCRIPT_RISE as f32).abs() < 0.5, "подъём {}", plain - sup);
}

#[test]
fn outline_and_shadow_reach_the_scene() {
    let mut c = content("Контур", 40.0);
    c.char_style.outline = Some(mk_model::TextOutline { width: 2.0, ..Default::default() });
    let r = runs(&scene_of(c, FRAME));
    assert_eq!(r[0].outline.as_ref().map(|o| o.width), Some(2.0));
    // Выключенный контур не рисуется.
    let mut c = content("Контур", 40.0);
    c.char_style.outline = Some(mk_model::TextOutline { on: false, ..Default::default() });
    assert!(runs(&scene_of(c, FRAME))[0].outline.is_none());
    let mut c = content("Тень", 40.0);
    c.char_style.text_shadow = Some(mk_model::TextShadow::default());
    fn shadowed(nodes: &[Node]) -> bool {
        nodes.iter().any(|n| matches!(n, Node::Group(g) if g.shadow.is_some() || shadowed(&g.children)))
    }
    assert!(shadowed(&scene_of(c, FRAME).nodes), "тень у группы букв");
}

#[test]
fn small_caps_shrinks_only_lowercase_letters() {
    let mut c = content("Аб", 40.0);
    c.char_style.capitalization = Some(Capitalization::SmallCaps);
    let r = runs(&scene_of(c, FRAME));
    assert_eq!(all_text(&r), "АБ");
    let sizes: Vec<f32> = r.iter().map(|r| r.size).collect();
    assert!(sizes.iter().any(|s| (*s - 40.0).abs() < 0.01), "заглавная — полный кегль: {sizes:?}");
    assert!(sizes.iter().any(|s| *s < 38.0), "строчная — меньше: {sizes:?}");
}

#[test]
fn named_char_style_applies_to_the_run() {
    let mut doc = blank_doc();
    let mut theme = (*doc.presentation.theme).clone();
    theme.char_styles.push(NamedCharStyle { name: "Жирный".into(), style: CharStyle { bold: Some(true), ..Default::default() } });
    doc.presentation.theme = theme.into();
    let mut c = content("текст", 40.0);
    c.body.paragraphs[0].runs[0].char_style_name = Some("Жирный".into());
    Arc::make_mut(&mut doc.presentation.slides[0]).objects.push(SlideObject::text(FRAME, c));
    let s = slide_scene(&doc.presentation, &doc.presentation.slides[0], fonts(), &SceneOptions::default());
    assert_eq!(s.fonts[runs(&s)[0].font].weight, 700);
}

#[test]
fn exact_line_spacing_sets_the_baseline_distance() {
    let mut c = content("один два три четыре пять шесть семь восемь девять десять", 40.0);
    c.paragraph_style.line_spacing = Some(100.0);
    c.paragraph_style.line_spacing_rule = Some(LineSpacingRule::Exactly);
    let b = baselines(&runs(&scene_of(c, Frame { width: 300.0, ..FRAME })));
    assert!(b.len() >= 3);
    assert!(b.windows(2).all(|w| (w[1] - w[0] - 100).abs() <= 1), "{b:?}");
}

#[test]
fn at_least_line_spacing_never_goes_below_natural_height() {
    let text = "один два три четыре пять шесть семь восемь девять десять";
    let mut small = content(text, 40.0);
    small.paragraph_style.line_spacing = Some(10.0);
    small.paragraph_style.line_spacing_rule = Some(LineSpacingRule::AtLeast);
    let b = baselines(&runs(&scene_of(small, Frame { width: 300.0, ..FRAME })));
    assert!(b.windows(2).all(|w| w[1] - w[0] >= 47), "меньше естественного: {b:?}");
    let mut big = content(text, 40.0);
    big.paragraph_style.line_spacing = Some(90.0);
    big.paragraph_style.line_spacing_rule = Some(LineSpacingRule::AtLeast);
    let b = baselines(&runs(&scene_of(big, Frame { width: 300.0, ..FRAME })));
    assert!(b.windows(2).all(|w| (w[1] - w[0] - 90).abs() <= 1), "{b:?}");
}

#[test]
fn paragraph_indents_move_and_narrow_the_text() {
    let text = "один два три четыре пять шесть семь восемь девять десять одиннадцать двенадцать";
    let mut c = content(text, 40.0);
    c.paragraph_style.left_indent = Some(50.0);
    c.paragraph_style.first_line_indent = Some(30.0);
    let r = runs(&scene_of(c, Frame { width: 400.0, ..FRAME }));
    let b = baselines(&r);
    assert!((min_x_on_line(&r, b[0]) - 80.0).abs() < 4.0, "первая строка: {}", min_x_on_line(&r, b[0]));
    assert!((min_x_on_line(&r, b[1]) - 50.0).abs() < 4.0, "вторая строка: {}", min_x_on_line(&r, b[1]));
    let right = r.iter().flat_map(|r| &r.glyphs).map(|g| g.x + g.advance).fold(0.0f32, f32::max);
    assert!(right <= 400.0 + 0.5);

    let mut c = content(text, 40.0);
    c.paragraph_style.right_indent = Some(150.0);
    let r = runs(&scene_of(c, Frame { width: 400.0, ..FRAME }));
    let right = r.iter().flat_map(|r| &r.glyphs).map(|g| g.x + g.advance).fold(0.0f32, f32::max);
    assert!(right <= 250.0 + 0.5, "правая граница {right}");
}

#[test]
fn negative_first_line_indent_hangs_the_first_line() {
    let mut c = content("один два три четыре пять шесть семь восемь девять десять", 40.0);
    c.paragraph_style.left_indent = Some(60.0);
    c.paragraph_style.first_line_indent = Some(-40.0);
    let r = runs(&scene_of(c, Frame { width: 400.0, ..FRAME }));
    let b = baselines(&r);
    assert!((min_x_on_line(&r, b[0]) - 20.0).abs() < 4.0);
    assert!((min_x_on_line(&r, b[1]) - 60.0).abs() < 4.0);
}

#[test]
fn bullet_and_text_indents_place_marker_and_text() {
    let mut c = content("пункт", 40.0);
    c.paragraph_style.bullet = Some(Bullet::Char { char: "•".into() });
    c.paragraph_style.bullet_indent = Some(20.0);
    c.paragraph_style.text_indent = Some(70.0);
    let r = runs(&scene_of(c, FRAME));
    let bullet = r.iter().find(|r| r.text == "•").unwrap();
    let item = r.iter().find(|r| r.text == "пункт").unwrap();
    assert!((bullet.glyphs[0].x - 20.0).abs() < 4.0, "маркер {}", bullet.glyphs[0].x);
    assert!((item.glyphs[0].x - 90.0).abs() < 4.0, "текст {}", item.glyphs[0].x);
}

/// Отступ текста от маркера в проверках пунктов.
const BULLET_TEXT_INDENT: f64 = 18.0;

fn bullet_run(size: f64, shift: f64) -> (GlyphRun, GlyphRun) {
    let mut c = content("пункт", 40.0);
    c.paragraph_style.bullet = Some(Bullet::Char { char: "•".into() });
    c.paragraph_style.bullet_size = Some(size);
    c.paragraph_style.bullet_shift = Some(shift);
    c.paragraph_style.text_indent = Some(BULLET_TEXT_INDENT);
    let r = runs(&scene_of(c, FRAME));
    (r.iter().find(|r| r.text == "•").unwrap().clone(), r.iter().find(|r| r.text == "пункт").unwrap().clone())
}

#[test]
fn bullet_size_scales_the_marker_around_its_middle_like_keynote() {
    let (b100, t100) = bullet_run(1.0, 0.0);
    let (b150, t150) = bullet_run(1.5, 0.0);
    let (b50, _) = bullet_run(0.5, 0.0);
    assert!((b150.size - b100.size * 1.5).abs() < 0.1 && (b50.size - b100.size * 0.5).abs() < 0.1);
    // Середина маркера на месте: крупный опускает базовую линию, мелкий поднимает.
    let y = |r: &GlyphRun| r.glyphs[0].y;
    assert!(y(&b150) > y(&b100) + 3.0, "150 % {} против {}", y(&b150), y(&b100));
    assert!(y(&b50) < y(&b100) - 3.0, "50 % {} против {}", y(&b50), y(&b100));
    assert!(((y(&b150) - y(&b100)) - (y(&b100) - y(&b50))).abs() < 1.0, "симметрично");
    assert_eq!(y(&t100), y(&t150), "текст не сдвигается по высоте");
}

#[test]
fn bullet_shift_moves_only_the_marker() {
    let (b0, t0) = bullet_run(1.0, 0.0);
    let (up, tu) = bullet_run(1.0, 10.0);
    let (down, _) = bullet_run(1.0, -10.0);
    assert!((up.glyphs[0].y - (b0.glyphs[0].y - 10.0)).abs() < 0.5);
    assert!((down.glyphs[0].y - (b0.glyphs[0].y + 10.0)).abs() < 0.5);
    assert_eq!(t0.glyphs[0].y, tu.glyphs[0].y);
}

#[test]
fn wide_bullet_pushes_only_the_first_line_like_keynote() {
    let indent = BULLET_TEXT_INDENT as f32;
    for size in [0.5, 1.0, 3.0] {
        let (b, t) = bullet_run(size, 0.0);
        let advance: f32 = b.glyphs.iter().map(|g| g.advance).sum();
        assert!((t.glyphs[0].x - b.glyphs[0].x - indent.max(advance)).abs() < 0.5, "{size}: текст {} маркер {} ширина {advance}", t.glyphs[0].x, b.glyphs[0].x);
        if size == 3.0 {
            assert!(advance > indent + 5.0, "маркер шире отступа: {advance}");
        }
    }
    // Перенесённые строки — на отступе текста, не за маркером.
    let mut c = content("один два три четыре пять шесть семь восемь", 40.0);
    c.paragraph_style.bullet = Some(Bullet::Char { char: "•".into() });
    c.paragraph_style.bullet_size = Some(3.0);
    c.paragraph_style.text_indent = Some(BULLET_TEXT_INDENT);
    let r = runs(&scene_of(c, Frame { width: 300.0, ..FRAME }));
    let text: Vec<GlyphRun> = r.iter().filter(|r| r.text != "•").cloned().collect();
    let b = baselines(&text);
    assert!(b.len() >= 3, "строк {}", b.len());
    assert!(min_x_on_line(&text, b[0]) > indent + 5.0, "первая строка за маркером");
    assert!((min_x_on_line(&text, b[1]) - indent).abs() < 2.0, "вторая строка на отступе: {}", min_x_on_line(&text, b[1]));
}

#[test]
fn columns_flow_text_to_the_next_column() {
    let text = "один два три четыре пять шесть семь восемь девять десять одиннадцать двенадцать тринадцать четырнадцать";
    let mut c = content(text, 40.0);
    c.columns = 2;
    c.column_gap = 40.0;
    // Колонка шириной 280 точек. Высота рамки — половина текста в одну колонку той же ширины
    // и ещё строка: текст влезает в две колонки (что не влезло в последнюю, спрятано —
    // тест `text_past_the_last_column_is_hidden_like_keynote`).
    let mut one = c.clone();
    one.columns = 1;
    let whole = place_text(&default_theme(), &one, 280.0, 2000.0, fonts());
    let height = whole.height / 2.0 + whole.height / whole.line_count as f64;
    let r = runs(&scene_of(c, Frame { width: 600.0, height, ..FRAME }));
    let xs: Vec<f32> = r.iter().flat_map(|r| &r.glyphs).map(|g| g.x).collect();
    assert!(xs.iter().any(|x| *x >= 320.0), "есть вторая колонка");
    assert!(xs.iter().all(|x| *x <= 600.0 + 0.5));
    let b: Vec<f32> = r.iter().flat_map(|r| &r.glyphs).filter(|g| g.x < 300.0).map(|g| g.y).collect();
    assert!(b.iter().all(|y| *y as f64 <= height), "первая колонка в пределах рамки");
    // Весь текст на месте.
    assert_eq!(all_text(&r).replace(' ', "").len(), text.replace(' ', "").len());
}

#[test]
fn drop_cap_is_big_and_pushes_the_first_lines() {
    let text = "Буквица открывает абзац и занимает несколько строк по высоте, а потом текст возвращается к левому краю обычной строкой";
    let mut c = content(text, 30.0);
    c.paragraph_style.drop_cap_lines = Some(3);
    let r = runs(&scene_of(c, Frame { width: 500.0, ..FRAME }));
    let cap = r.iter().find(|r| r.text == "Б").expect("буквица");
    assert!(cap.size > 30.0 * 2.5, "кегль буквицы {}", cap.size);
    let rest: Vec<&GlyphRun> = r.iter().filter(|r| r.text != "Б").collect();
    let b = baselines(&rest.iter().map(|r| (*r).clone()).collect::<Vec<_>>());
    let rest_runs: Vec<GlyphRun> = rest.into_iter().cloned().collect();
    assert!(min_x_on_line(&rest_runs, b[0]) > 20.0, "первая строка сдвинута");
    assert!(min_x_on_line(&rest_runs, b[2]) > 20.0, "третья строка сдвинута");
    assert!(min_x_on_line(&rest_runs, b[3]) < 2.0, "четвёртая строка у края");
    assert_eq!(all_text(&r).replace(' ', "").chars().count(), text.replace(' ', "").chars().count());
}

#[test]
fn bundled_inter_lists_its_four_faces() {
    let faces = fonts().faces("Inter");
    let names: Vec<(&str, u16, bool)> = faces.iter().map(|f| (f.name.as_str(), f.weight, f.italic)).collect();
    assert_eq!(names, vec![("Regular", 400, false), ("Bold", 700, false), ("Italic", 400, true), ("Bold Italic", 700, true)]);
    assert!(fonts().faces("Нет Такого Шрифта").is_empty());
}

#[test]
fn auto_align_draws_a_number_like_right_align() {
    let at = |align: TextAlign, text: &str| {
        let mut c = content(text, 40.0);
        c.paragraph_style.align = Some(align);
        let r = runs(&scene_of(c, FRAME));
        min_x_on_line(&r, baselines(&r)[0])
    };
    assert_eq!(at(TextAlign::Auto, "1 234"), at(TextAlign::Right, "1 234"));
    assert_eq!(at(TextAlign::Auto, "Итого"), at(TextAlign::Left, "Итого"));
}

#[test]
fn bullet_color_paints_only_the_marker() {
    let mut c = content("пункт", 40.0);
    c.paragraph_style.bullet = Some(Bullet::Char { char: "•".into() });
    c.paragraph_style.bullet_color = Some(Color::rgb(245, 184, 61));
    let r = runs(&scene_of(c.clone(), FRAME));
    assert_eq!(r.iter().find(|r| r.text == "•").unwrap().color.to_hex(), "#f5b83d", "маркер своим цветом");
    assert_eq!(r.iter().find(|r| r.text == "пункт").unwrap().color.to_hex(), "#000000", "текст своим");
    c.paragraph_style.bullet_color = None;
    let r = runs(&scene_of(c, FRAME));
    assert_eq!(r.iter().find(|r| r.text == "•").unwrap().color.to_hex(), "#000000", "без цвета — как текст");
}

#[test]
fn layout_bullets_without_explicit_indent_keep_a_gap_after_the_marker() {
    // Показ рисует через mk-render. Слайд «Заголовок и пункты»: отступ в стиле не задан,
    // текст стоит на 1,1 кегля от маркера, после точки есть промежуток.
    let p = new_presentation(default_theme());
    let layout = p.theme.layouts.iter().find(|l| l.id.0 == layout_ids::TITLE_BODY).unwrap();
    let mut slide = Slide::from_layout(layout);
    let body = slide.objects.iter_mut().find(|o| o.placeholder == Some(PlaceholderKind::Body)).unwrap();
    let text = body.text_content_mut().unwrap();
    assert_eq!(text.paragraph_style.text_indent, None, "у заполнителя отступ не задан");
    text.body = TextBody::plain("Пункт 1");
    let size = text.char_style.font_size.unwrap() as f32;
    let scene = slide_scene(&p, &slide, fonts(), &SceneOptions::default());
    let r = runs(&scene);
    let bullet = r.iter().find(|r| r.text == "•").expect("маркер");
    let item = r.iter().find(|r| r.text.starts_with("Пункт")).expect("текст");
    let advance: f32 = bullet.glyphs.iter().map(|g| g.advance).sum();
    let from = item.glyphs[0].x - bullet.glyphs[0].x;
    assert!((from - size * 1.1).abs() < 0.5, "текст на 1,1 кегля от маркера: {from}");
    assert!(from - advance > 10.0, "промежуток после маркера: {}", from - advance);
}

fn images(nodes: &[Node], out: &mut Vec<ImageNode>) {
    for n in nodes {
        match n {
            Node::Group(g) => images(&g.children, out),
            Node::Image(i) => out.push(i.clone()),
            _ => {}
        }
    }
}

#[test]
fn picture_bullet_is_a_box_of_the_font_line_height_and_text_follows_it_like_keynote() {
    let mut c = content("пункт", 48.0);
    c.paragraph_style.bullet = Some(Bullet::Image { picture: BulletPicture::Custom { media: MediaId("свой".into()) } });
    c.paragraph_style.bullet_size = Some(BULLET_PICTURE_DEFAULT_SIZE);
    c.paragraph_style.bullet_indent = Some(0.0);
    c.paragraph_style.text_indent = Some(0.0);
    let s = scene_of(c, FRAME);
    let mut pics = Vec::new();
    images(&s.nodes, &mut pics);
    let pic = pics.first().expect("картинка маркера");
    // Keynote: 80 % у кегля 48 — квадрат 44,5 пт (высота строки шрифта ≈ 1,16 кегля).
    assert!((pic.width - 44.5).abs() < 3.0 && (pic.height - pic.width).abs() < 1e-3, "сторона {}", pic.width);
    let r = runs(&s);
    let item = r.iter().find(|r| r.text == "пункт").unwrap();
    let base = item.glyphs[0].y;
    assert!((item.glyphs[0].x - pic.width).abs() < 3.0, "текст сразу за картинкой: {} при стороне {}", item.glyphs[0].x, pic.width);
    // Середина картинки — на середине шрифта над базовой линией.
    let middle = pic.y + pic.height / 2.0;
    assert!(middle < base && base - middle < 48.0 * 0.5, "середина {middle}, базовая линия {base}");
}

#[test]
fn tight_line_spacing_keeps_the_first_line_as_tall_as_its_letters() {
    // Замер Keynote Q30 (Helvetica Neue 48 пт, «Строки 0,9», «Перед абзацем» 45): первая строка
    // не ужимается ниже подъёма + спуска (56 пт против 51,8), базовая линия — на подъёме;
    // первая строка второго абзаца ужата сверху, как обычно.
    let text = |t: &str, spacing: f64| {
        let mut c = content(t, 48.0);
        c.paragraph_style.line_spacing = Some(spacing);
        c.paragraph_style.space_before = Some(45.0);
        c.paragraph_style.space_after = Some(0.0);
        c
    };
    let height = |c: &TextContent| measure_text(&default_theme(), c, 600.0, fonts()).height;
    // Одинарная строка — по шрифту (у встроенного Inter 48 пт — 59), а не 1,2 кегля.
    let natural = height(&text("Раз", 1.0));
    let first = height(&text("Раз", 0.9));
    assert!((first - natural).abs() < 0.01, "первая строка {first}, одинарная {natural}");
    let second = height(&text("Раз\nДва", 0.9)) - first - 45.0;
    assert!((second - natural * 0.9).abs() < 0.1, "вторая строка {second}");

    let b = |c: TextContent| baselines(&runs(&scene_of(c, FRAME)));
    let (tight, single) = (b(text("Раз\nДва", 0.9)), b(text("Раз", 1.0)));
    assert!((tight[0] - single[0]).abs() <= 1, "первая базовая линия {tight:?} при одинарном {single:?}");
    let shrink = natural * 0.1;
    let expected = first + 45.0 + (single[0] as f64 - shrink);
    assert!((tight[1] as f64 - expected).abs() <= 1.0, "вторая базовая линия {tight:?}, ждали {expected}");
}

#[test]
fn tight_line_spacing_keeps_the_first_line_by_its_largest_letters() {
    // Мелкий кусок первым, крупный следом: первая строка держится по крупному, как при одинарном
    // интервале, — запас считается по самому крупному кеглю строки, а не по первому куску.
    let text = |spacing: f64| {
        let mut c = content("", 24.0);
        c.paragraph_style.line_spacing = Some(spacing);
        let size = |s: f64| CharStyle { font_size: Some(s), ..Default::default() };
        c.body.paragraphs[0].runs = vec![TextRun { text: "Раз ".into(), style: size(24.0), ..Default::default() }, TextRun { text: "ДВА".into(), style: size(60.0), ..Default::default() }];
        c
    };
    let b = |c: TextContent| baselines(&runs(&scene_of(c, FRAME)));
    let (tight, single) = (b(text(0.8)), b(text(1.0)));
    assert!((tight[0] - single[0]).abs() <= 1, "первая базовая линия {tight:?} при одинарном {single:?}");
}

#[test]
fn tight_line_spacing_keeps_the_top_line_of_every_column_like_keynote() {
    // Замер Q38: при интервале 0,8 верх букв первой строки второй колонки — на одной высоте
    // с первой строкой первой колонки. Колонки заполняются по очереди.
    let mut c = content("Раз\nДва\nТри\nЧетыре\nПять", 48.0);
    c.paragraph_style.line_spacing = Some(0.8);
    c.paragraph_style.space_after = Some(0.0);
    c.columns = 2;
    c.column_gap = 40.0;
    // Три строки в колонке: одинарная 59 (Inter 48 пт) и две по 0,8 × 59.
    let r = runs(&scene_of(c, Frame { width: 600.0, height: 155.0, ..FRAME }));
    let top = |left: bool| r.iter().flat_map(|r| &r.glyphs).filter(|g| (g.x < 300.0) == left).map(|g| g.y).fold(f32::MAX, f32::min);
    let (first, second) = (top(true), top(false));
    assert!(second < f32::MAX, "есть вторая колонка");
    assert!((first - second).abs() <= 0.5, "первая строка колонок: {first} и {second}");
    let col1: BTreeSet<i64> = r.iter().flat_map(|r| &r.glyphs).filter(|g| g.x < 300.0).map(|g| g.y.round() as i64).collect();
    assert_eq!(col1.len(), 3, "первая колонка заполнена до конца: {col1:?}");
}

#[test]
fn vertical_alignment_moves_every_column_on_its_own_like_keynote() {
    // Замер Q39: «посередине» и «снизу» выравнивают каждую колонку отдельно — короткая
    // вторая колонка встаёт по центру области или к её низу, а не по первой колонке.
    for (align, what) in [(VerticalAlign::Bottom, "снизу"), (VerticalAlign::Middle, "посередине")] {
        let mut c = content("Раз\nДва\nТри\nЧетыре\nПять", 48.0);
        c.paragraph_style.line_spacing = Some(0.8);
        c.paragraph_style.space_after = Some(0.0);
        c.columns = 2;
        c.column_gap = 40.0;
        c.vertical_align = align;
        let r = runs(&scene_of(c, Frame { width: 600.0, height: 155.0, ..FRAME }));
        let lines = |left: bool| -> Vec<i64> {
            let set: BTreeSet<i64> = r.iter().flat_map(|r| &r.glyphs).filter(|g| (g.x < 300.0) == left).map(|g| (g.y * 10.0).round() as i64).collect();
            set.into_iter().collect()
        };
        let (one, two) = (lines(true), lines(false));
        assert_eq!((one.len(), two.len()), (3, 2), "{what}: по очереди, три строки и две");
        let (last1, last2) = (*one.last().unwrap() as f32 / 10.0, *two.last().unwrap() as f32 / 10.0);
        let (first1, first2) = (one[0] as f32 / 10.0, two[0] as f32 / 10.0);
        if align == VerticalAlign::Bottom {
            assert!((last1 - last2).abs() <= 0.5, "{what}: низ колонок {last1} и {last2}");
        } else {
            let (mid1, mid2) = ((first1 + last1) / 2.0, (first2 + last2) / 2.0);
            assert!((mid1 - mid2).abs() <= 0.5, "{what}: середины колонок {mid1} и {mid2}");
        }
    }
}

#[test]
fn text_past_the_last_column_is_hidden_like_keynote() {
    // Замер Q40: в двух колонках по три строки из десяти строк видны шесть, остальное спрятано,
    // а под рамкой у Keynote значок — в SVG объект помечен для редактора.
    let mut c = content("Раз\nДва\nТри\nЧетыре\nПять\nШесть\nСемь\nВосемь\nДевять\nДесять", 40.0);
    c.paragraph_style.space_after = Some(0.0);
    c.paragraph_style.bullet = Some(Bullet::Char { char: "•".into() });
    c.columns = 2;
    c.column_gap = 40.0;
    // Высота колонки — ровно три строки этого текста и полстроки запаса.
    let mut three = c.clone();
    three.columns = 1;
    three.body = TextContent::new(TextRole::Body, "Раз\nДва\nТри").body;
    let lines = place_text(&default_theme(), &three, 280.0, 2000.0, fonts()).height;
    let frame = Frame { width: 600.0, height: lines * 7.0 / 6.0, ..FRAME };
    let scene = scene_of(c.clone(), frame);
    let r = runs(&scene);
    let words: Vec<String> = r.iter().filter(|r| r.text != "•").map(|r| r.text.trim().to_string()).collect();
    assert_eq!(words, ["Раз", "Два", "Три", "Четыре", "Пять", "Шесть"], "видны шесть строк");
    assert_eq!(r.iter().filter(|r| r.text == "•").count(), 6, "у спрятанных абзацев нет маркера");
    assert!(r.iter().flat_map(|r| &r.glyphs).all(|g| g.y as f64 <= frame.height), "всё в пределах рамки");
    let at = place_text(&default_theme(), &c, frame.width, frame.height, fonts());
    assert!(at.clipped, "размещение знает про спрятанный текст");
    assert_eq!(at.line_count, 6);
    let svg = slide_svg_of(&scene);
    assert!(svg.contains("data-text-clipped"), "объект помечен для значка");
    // Помещается — пометки нет; одна колонка текст не прячет.
    let mut short = content("Раз\nДва", 40.0);
    short.columns = 2;
    assert!(!slide_svg_of(&scene_of(short, frame)).contains("data-text-clipped"));
    let mut one = content("Раз\nДва\nТри\nЧетыре\nПять", 40.0);
    one.columns = 1;
    assert!(!place_text(&default_theme(), &one, frame.width, frame.height, fonts()).clipped);
}

#[test]
fn shape_text_that_does_not_fit_is_hidden_line_by_line_like_keynote() {
    // Замер Keynote 14.5 (05.12, kclip): в фигуре видны только целые строки, что влезли,
    // по центру фигуры; остальные скрыты и на показе, под рамкой значок «+».
    let mut c = content("1\n2\n3\n4\n5", 40.0);
    c.paragraph_style.space_after = Some(0.0);
    c.vertical_align = VerticalAlign::Middle;
    let mut one = c.clone();
    one.body = TextContent::new(TextRole::Body, "1").body;
    let line = place_text(&default_theme(), &one, 280.0, 2000.0, fonts()).height;
    // Высота фигуры — две с половиной строки.
    let frame = Frame { width: 200.0, height: line * 2.5, ..FRAME };
    let shape_scene = |text: &TextContent| {
        let mut shape = SlideObject::shape(frame, ShapeGeometry::Rectangle, Fill::solid(Color::WHITE));
        if let ObjectContent::Shape(s) = &mut shape.content {
            s.text = Some(text.clone());
        }
        let mut doc = blank_doc();
        Arc::make_mut(&mut doc.presentation.slides[0]).objects.push(shape);
        slide_scene(&doc.presentation, &doc.presentation.slides[0], fonts(), &SceneOptions::default())
    };
    let mut fits = c.clone();
    fits.body = TextContent::new(TextRole::Body, "1\n2").body;
    let scene = shape_scene(&c);
    let r = runs(&scene);
    let words: Vec<String> = r.iter().map(|r| r.text.trim().to_string()).filter(|t| !t.is_empty()).collect();
    assert_eq!(words, ["1", "2"], "видны две целые строки");
    assert_eq!(baselines(&r), baselines(&runs(&shape_scene(&fits))), "две строки по центру фигуры, как если бы других не было");
    assert!(slide_svg_of(&scene).contains("data-text-clipped"), "фигура помечена для значка «+»");
    assert!(!slide_svg_of(&shape_scene(&fits)).contains("data-text-clipped"));
    let at = place_shape_text(&default_theme(), &c, frame.width, frame.height, fonts());
    assert!(at.clipped, "агент знает, что часть текста скрыта");
    assert_eq!(at.line_count, 2);
    assert!(at.overflow > line * 2.0, "и на сколько текст не влез: {}", at.overflow);
    assert!(!place_shape_text(&default_theme(), &fits, frame.width, frame.height, fonts()).clipped);
}

#[test]
fn group_does_not_inherit_clipped_flag_of_its_last_member() {
    // Значок «текст не влез» — у обрезанного члена группы, а не у самой группы.
    fn find<'a>(nodes: &'a [Node], id: &ObjectId) -> Option<&'a GroupNode> {
        nodes.iter().find_map(|n| match n {
            Node::Group(g) if g.object.as_ref() == Some(id) => Some(g),
            Node::Group(g) => find(&g.children, id),
            _ => None,
        })
    }
    let short = SlideObject::text(Frame::new(100.0, 100.0, 600.0, 300.0), content("Раз", 40.0));
    let mut long = content("Раз\nДва\nТри\nЧетыре\nПять\nШесть\nСемь\nВосемь\nДевять\nДесять", 40.0);
    long.columns = 2;
    let long = SlideObject::text(Frame::new(100.0, 500.0, 600.0, 120.0), long);
    let (short_id, long_id) = (short.id.clone(), long.id.clone());
    let group = SlideObject::new(Frame::new(100.0, 100.0, 600.0, 520.0), ObjectContent::Group(GroupObject { objects: vec![short, long] }));
    let group_id = group.id.clone();
    let mut doc = blank_doc();
    Arc::make_mut(&mut doc.presentation.slides[0]).objects.push(group);
    let scene = slide_scene(&doc.presentation, &doc.presentation.slides[0], fonts(), &SceneOptions::default());
    assert!(find(&scene.nodes, &long_id).unwrap().text_clipped, "у обрезанного члена флаг есть");
    assert!(!find(&scene.nodes, &short_id).unwrap().text_clipped);
    assert!(!find(&scene.nodes, &group_id).unwrap().text_clipped, "у группы флага нет");
}

#[test]
fn shrink_text_counts_hidden_columns_as_not_fitting() {
    let mut c = content("Раз\nДва\nТри\nЧетыре\nПять\nШесть\nСемь\nВосемь\nДевять\nДесять", 40.0);
    c.columns = 2;
    c.autofit = AutoFit::ShrinkText;
    let at = place_text(&default_theme(), &c, 600.0, 150.0, fonts());
    assert!(at.scale < 0.999, "кегль уменьшен: {}", at.scale);
    assert!(!at.clipped);
}

fn slide_svg_of(scene: &Scene) -> String {
    scene_to_svg(scene, &MediaLibrary::default(), fonts(), &SvgOptions::default())
}

/// Обведённые пути сцены: (левый, верхний, правый, нижний) края каждого.
fn stroked_paths(nodes: &[Node], out: &mut Vec<(f32, f32, f32, f32)>) {
    for n in nodes {
        match n {
            Node::Group(g) => stroked_paths(&g.children, out),
            Node::Path(p) if p.stroke.is_some() => {
                let pts: Vec<(f32, f32)> = p.path.0.iter().filter_map(|e| match *e {
                    PathEl::MoveTo(x, y) | PathEl::LineTo(x, y) => Some((x, y)),
                    _ => None,
                }).collect();
                let f = |m: fn(f32, f32) -> f32, i: usize, s: f32| pts.iter().map(|p| if i == 0 { p.0 } else { p.1 }).fold(s, m);
                out.push((f(f32::min, 0, f32::MAX), f(f32::min, 1, f32::MAX), f(f32::max, 0, f32::MIN), f(f32::max, 1, f32::MIN)));
            }
            _ => {}
        }
    }
}

fn bordered(top: bool, bottom: bool) -> TextContent {
    let mut c = content("Раз\nДва\nТри", 48.0);
    c.paragraph_style.space_after = Some(0.0);
    c.paragraph_style.border = Some(ParagraphBorder { top, bottom, ..ParagraphBorder::default() });
    c
}

#[test]
fn paragraph_top_border_adds_a_line_above_every_paragraph_like_keynote() {
    // Замер B4: у каждого абзаца своя линия над ним; верх линии — верх абзаца, текст ниже
    // на «Сдвиг границы» 6 + толщину 1, шаг абзацев на 7 пт больше.
    let mut plain = bordered(false, false);
    plain.paragraph_style.border = None;
    let base = baselines(&runs(&scene_of(plain.clone(), FRAME)));
    let s = scene_of(bordered(true, false), FRAME);
    let b = baselines(&runs(&s));
    for i in 0..3 {
        assert!((b[i] - base[i] - 7 * (i as i64 + 1)).abs() <= 1, "базовые линии {b:?} без линий {base:?}");
    }
    let mut lines = Vec::new();
    stroked_paths(&s.nodes, &mut lines);
    assert_eq!(lines.len(), 3, "по линии на абзац: {lines:?}");
    for (i, l) in lines.iter().enumerate() {
        // Базовые линии округлены до точки — допуск в точку.
        let y = FRAME.y as f32 + 0.5 + (b[i] - b[0]) as f32;
        assert!((l.1 - y).abs() <= 1.5 && (l.3 - y).abs() <= 1.5, "линия {i}: {l:?}, ждали y {y}");
        assert!((l.0 - FRAME.x as f32).abs() <= 0.5 && (l.2 - (FRAME.x + FRAME.width) as f32).abs() <= 0.5, "по ширине колонки: {l:?}");
    }
    let h = |c: &TextContent| measure_text(&default_theme(), c, FRAME.width, fonts()).height;
    assert!((h(&bordered(true, false)) - h(&plain) - 21.0).abs() < 0.5, "высота растёт на 3 × 7");
}

#[test]
fn paragraph_bottom_border_adds_a_line_below_every_paragraph_like_keynote() {
    // Замер B4: линия под абзацем на «Сдвиг границы» ниже его строк; верх и низ — по 7 пт на абзац.
    let mut plain = bordered(false, false);
    plain.paragraph_style.border = None;
    let base = baselines(&runs(&scene_of(plain.clone(), FRAME)));
    let s = scene_of(bordered(false, true), FRAME);
    let b = baselines(&runs(&s));
    assert!((b[0] - base[0]).abs() <= 1 && (b[1] - base[1] - 7).abs() <= 1, "{b:?} / {base:?}");
    let mut lines = Vec::new();
    stroked_paths(&s.nodes, &mut lines);
    assert_eq!(lines.len(), 3, "{lines:?}");
    let natural = (base[1] - base[0]) as f32;
    let y0 = FRAME.y as f32 + natural + 6.5;
    assert!((lines[0].1 - y0).abs() <= 1.0, "первая линия {:?}, ждали {y0}", lines[0]);
    let both = baselines(&runs(&scene_of(bordered(true, true), FRAME)));
    assert!((both[1] - both[0] - base[1] + base[0] - 14).abs() <= 1, "верх и низ: шаг +14, {both:?}");
}

fn filled_rects(nodes: &[Node], out: &mut Vec<(f32, f32, f32, f32)>) {
    for n in nodes {
        match n {
            Node::Group(g) => filled_rects(&g.children, out),
            Node::Path(p) if p.stroke.is_none() && p.path.0.len() <= 6 => {
                let pts: Vec<(f32, f32)> = p.path.0.iter().filter_map(|e| match *e {
                    PathEl::MoveTo(x, y) | PathEl::LineTo(x, y) => Some((x, y)),
                    _ => None,
                }).collect();
                if pts.len() >= 4 {
                    let xs = pts.iter().map(|p| p.0);
                    let ys = pts.iter().map(|p| p.1);
                    out.push((xs.clone().fold(f32::MAX, f32::min), ys.clone().fold(f32::MAX, f32::min), xs.fold(f32::MIN, f32::max), ys.fold(f32::MIN, f32::max)));
                }
            }
            _ => {}
        }
    }
}

fn boxed(inset: f64) -> TextContent {
    let mut c = bordered(true, true);
    c.paragraph_style.border.as_mut().unwrap().left = true;
    c.paragraph_style.border.as_mut().unwrap().right = true;
    c.insets = Insets::uniform(inset);
    c
}

#[test]
fn box_border_joins_paragraphs_and_is_cut_by_the_object_like_keynote() {
    // Замер B6: при всех четырёх линиях три абзаца — одна рамка: линия только над первым,
    // шаг абзацев обычный. Боковые линии — на «Сдвиг границы» за колонкой; при вставке 4 пт
    // они за рамкой объекта и не видны, верхняя линия обрезана по рамке.
    let mut plain = bordered(false, false);
    plain.paragraph_style.border = None;
    plain.insets = Insets::uniform(4.0);
    // Рамка по тексту, как у Keynote после набора (высота растёт по тексту).
    let height = measure_text(&default_theme(), &boxed(4.0), 600.0, fonts()).height + 8.0;
    let frame = Frame { x: 0.0, y: 0.0, width: 608.0, height, rotation: 0.0 };
    let base = baselines(&runs(&scene_of(plain, frame)));
    let s = scene_of(boxed(4.0), frame);
    let b = baselines(&runs(&s));
    assert!((b[0] - base[0] - 7).abs() <= 1 && (b[2] - b[0] - (base[2] - base[0])).abs() <= 1, "{b:?} / {base:?}");
    let mut lines = Vec::new();
    stroked_paths(&s.nodes, &mut lines);
    assert_eq!(lines.len(), 1, "видна только верхняя линия: {lines:?}");
    assert!(lines[0].0.abs() < 0.01 && (lines[0].2 - 608.0).abs() < 0.01, "по рамке объекта: {lines:?}");

    // Вставка шире сдвига — боковые линии в рамке: на 6,5 пт за колонкой, сплошь по трём абзацам.
    let s = scene_of(boxed(10.0), Frame { width: 620.0, ..frame });
    let mut lines = Vec::new();
    stroked_paths(&s.nodes, &mut lines);
    let sides: Vec<_> = lines.iter().filter(|l| (l.2 - l.0).abs() < 0.01).collect();
    assert_eq!(sides.len(), 2, "две боковые: {lines:?}");
    assert!((sides[0].0 - 3.5).abs() < 0.01 && (sides[1].0 - 616.5).abs() < 0.01, "{sides:?}");
    assert!(sides[0].3 - sides[0].1 > 150.0, "сплошь по абзацам: {sides:?}");
}

#[test]
fn rounded_box_corner_radius_is_the_border_offset_like_keynote() {
    // Замер B9 (Keynote, Helvetica Neue 48): радиус «Закругленных углов» по середине линии
    // равен «Сдвигу границы» и от толщины не зависит (сдвиг 6/16, толщина 1/6).
    for (offset, width) in [(6.0, 1.0), (16.0, 1.0), (6.0, 6.0)] {
        let mut c = boxed(20.0);
        let b = c.paragraph_style.border.as_mut().unwrap();
        (b.offset, b.stroke.width, b.rounded) = (offset, width, true);
        let s = scene_of(c, Frame { width: 700.0, height: 360.0, ..FRAME });
        let mut starts = Vec::new();
        rounded_starts(&s.nodes, &mut starts);
        assert_eq!(starts.len(), 1, "одна рамка: {starts:?}");
        let (start, left) = starts[0];
        assert!((start - left - offset as f32).abs() < 0.01, "сдвиг {offset}, толщина {width}: {starts:?}");
    }
}

/// У обведённых путей с кривыми — x начала и левый край: у скруглённой рамки разница — радиус.
fn rounded_starts(nodes: &[Node], out: &mut Vec<(f32, f32)>) {
    for n in nodes {
        match n {
            Node::Group(g) => rounded_starts(&g.children, out),
            Node::Path(p) if p.stroke.is_some() && p.path.0.iter().any(|e| matches!(e, PathEl::CubicTo(..))) => {
                let start = match p.path.0[0] { PathEl::MoveTo(x, _) => x, _ => f32::NAN };
                let left = p.path.0.iter().filter_map(|e| match *e { PathEl::LineTo(x, _) | PathEl::MoveTo(x, _) => Some(x), _ => None }).fold(f32::MAX, f32::min);
                out.push((start, left));
            }
            _ => {}
        }
    }
}

#[test]
fn paragraph_background_covers_the_lines_and_grows_with_a_side_line_like_keynote() {
    // Замер B6: «Фон абзаца» — ровно по строкам абзаца и ширине колонки; с линией слева —
    // шире на «Сдвиг границы», но не за рамку объекта.
    let mut c = content("Раз\nДва\nТри", 48.0);
    c.paragraph_style.space_after = Some(0.0);
    c.paragraph_style.background = Some(Color::rgb(60, 136, 230));
    let h = measure_text(&default_theme(), &c, 600.0, fonts()).height as f32;
    let mut rects = Vec::new();
    filled_rects(&scene_of(c.clone(), FRAME).nodes, &mut rects);
    rects.retain(|r| r.2 - r.0 < 1000.0); // без фона слайда
    assert_eq!(rects.len(), 3, "по фону на абзац: {rects:?}");
    assert!(rects[0].1.abs() < 0.01 && (rects[2].3 - h).abs() < 0.5, "{rects:?}, высота {h}");
    assert!(rects.iter().all(|r| r.0.abs() < 0.01 && (r.2 - 600.0).abs() < 0.01), "{rects:?}");
    assert!(rects.windows(2).all(|w| (w[0].3 - w[1].1).abs() < 0.01), "полосы встык: {rects:?}");
    // Фон сплошной, как у Keynote: на стыках абзацев нет светлой строки пикселей.
    for width in [1920, 1000, 437] {
        solid_background(&scene_of(c.clone(), FRAME), width, 590.0, (rects[0].1, rects[2].3));
    }

    c.paragraph_style.border = Some(ParagraphBorder { top: false, left: true, ..ParagraphBorder::default() });
    c.insets = Insets::uniform(4.0);
    let mut rects = Vec::new();
    filled_rects(&scene_of(c.clone(), Frame { width: 608.0, ..FRAME }).nodes, &mut rects);
    rects.retain(|r| r.2 - r.0 < 1000.0);
    assert!(rects.iter().all(|r| r.0.abs() < 0.01 && (r.2 - 604.0).abs() < 0.01), "слева до рамки: {rects:?}");
    assert!(rects.windows(2).all(|w| (w[0].3 - w[1].1).abs() < 0.01), "встык и с линией слева: {rects:?}");
    solid_background(&scene_of(c, Frame { width: 608.0, ..FRAME }), 1920, 600.0, (rects[0].1, rects[2].3));
}

/// Столбец пикселей `x` (точки слайда) внутри фона абзацев — весь цвета фона.
fn solid_background(scene: &Scene, width: u32, x: f32, (top, bottom): (f32, f32)) {
    let img = image::load_from_memory(&rasterize_png(scene, &MediaLibrary::default(), fonts(), width).unwrap()).unwrap().to_rgba8();
    let k = width as f32 / scene.size.width as f32;
    let (y0, y1) = (((FRAME.y as f32 + top) * k).ceil() as u32 + 1, ((FRAME.y as f32 + bottom) * k).floor() as u32 - 1);
    for y in y0..y1 {
        let p = img.get_pixel((x * k) as u32, y);
        assert!(p[0] == 60 && p[1] == 136 && p[2] == 230, "ширина {width}, строка {y}: {p:?}");
    }
}

#[test]
fn measure_text_box_size_uses_theme_and_sanitizes_nan_insets() {
    let mut small_theme = default_theme();
    small_theme.text_styles.text_box.char_style.font_size = Some(20.0);
    let mut big_theme = default_theme();
    big_theme.text_styles.text_box.char_style.font_size = Some(60.0);

    let mut c = TextContent::new(TextRole::TextBox, "Проверка темы");
    c.insets = Insets { top: f64::NAN, right: f64::INFINITY, bottom: -5.0, left: f64::NAN };

    let s_small = measure_text_box_size(&small_theme, &c, 1600.0, fonts());
    let s_big = measure_text_box_size(&big_theme, &c, 1600.0, fonts());
    assert!(s_small.width.is_finite() && s_small.height.is_finite(), "{s_small:?}");
    assert!(s_big.width.is_finite() && s_big.height.is_finite(), "{s_big:?}");
    assert!(
        s_big.width > s_small.width * 2.0 && s_big.height > s_small.height * 2.0,
        "замер должен зависеть от темы документа: small={s_small:?}, big={s_big:?}"
    );
}
