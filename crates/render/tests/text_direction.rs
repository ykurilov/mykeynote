//! Направление письма абзаца («Изменить направление текста» Keynote): справа налево строки,
//! маркер и отступы идут от правого края, выравнивание остаётся по физическому краю.
use std::sync::{Arc, OnceLock};

use mk_model::*;
use mk_render::*;
use mk_themes::{default_theme, layout_ids, new_presentation};

fn fonts() -> &'static FontLibrary {
    static FONTS: OnceLock<FontLibrary> = OnceLock::new();
    FONTS.get_or_init(FontLibrary::bundled_only)
}

fn scene_of(content: TextContent) -> Scene {
    let mut p = new_presentation(default_theme());
    let slide = Arc::make_mut(&mut p.slides[0]);
    slide.layout = layout_ids::BLANK.into();
    slide.objects.clear();
    let frame = Frame { x: 0.0, y: 0.0, width: 600.0, height: 800.0, rotation: 0.0 };
    slide.objects.push(SlideObject::text(frame, content));
    slide_scene(&p, &p.slides[0], fonts(), &SceneOptions::default())
}

fn content(text: &str, align: TextAlign, direction: Option<TextDirection>) -> TextContent {
    let mut c = TextContent::new(TextRole::Body, text);
    c.char_style.font_size = Some(30.0);
    c.char_style.color = Some(Color::BLACK);
    c.paragraph_style.bullet = Some(Bullet::None);
    c.paragraph_style.align = Some(align);
    c.paragraph_style.direction = direction;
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

/// Левый край глифа буквы `c` текста.
fn x_of(r: &[GlyphRun], c: char) -> f32 {
    r.iter()
        .flat_map(|run| run.glyphs.iter().filter(move |g| run.text[g.text_range.clone()].starts_with(c)))
        .map(|g| g.x)
        .next()
        .unwrap_or_else(|| panic!("нет буквы {c}"))
}

fn text_span(r: &[GlyphRun], skip: &str) -> (f32, f32) {
    let gs = r.iter().filter(|run| run.text != skip).flat_map(|run| &run.glyphs);
    gs.fold((f32::MAX, f32::MIN), |(a, b), g| (a.min(g.x), b.max(g.x + g.advance)))
}

#[test]
fn right_to_left_paragraph_puts_words_from_the_right() {
    // Латинское слово само по себе пишется слева направо, а куски разного письма абзац
    // справа налево ставит от правого края: первое слово — правее второго.
    let r = runs(&scene_of(content("abc שלום", TextAlign::Right, Some(TextDirection::RightToLeft))));
    assert!(x_of(&r, 'ש') < x_of(&r, 'a'), "второе слово левее первого");
    let r = runs(&scene_of(content("abc שלום", TextAlign::Right, None)));
    assert!(x_of(&r, 'ש') > x_of(&r, 'a'), "без своего направления — по первой букве, слева направо");
}

#[test]
fn direction_mark_is_not_in_the_text() {
    for d in [TextDirection::RightToLeft, TextDirection::LeftToRight] {
        let r = runs(&scene_of(content("abc xyz", TextAlign::Left, Some(d))));
        let text: String = r.iter().map(|r| r.text.as_str()).collect();
        assert!(!text.contains(['\u{200f}', '\u{200e}']), "{text:?}");
        assert_eq!(r.iter().map(|r| r.glyphs.len()).sum::<usize>(), 7, "глифов столько же, сколько букв");
    }
}

#[test]
fn alignment_stays_on_its_physical_edge() {
    let r = runs(&scene_of(content("abc xyz", TextAlign::Left, Some(TextDirection::RightToLeft))));
    let (left, _) = text_span(&r, "");
    assert!(left < 2.0, "«по левому краю» у абзаца справа налево — у левого края: {left}");
    let r = runs(&scene_of(content("abc xyz", TextAlign::Right, Some(TextDirection::RightToLeft))));
    let (_, right) = text_span(&r, "");
    assert!(right > 598.0 && right <= 600.5, "{right}");
}

#[test]
fn right_to_left_indents_count_from_the_right_edge() {
    let mut c = content("abc xyz", TextAlign::Right, Some(TextDirection::RightToLeft));
    c.paragraph_style.left_indent = Some(50.0);
    let (_, right) = text_span(&runs(&scene_of(c)), "");
    assert!((right - 550.0).abs() < 1.0, "«слева» — от начала строки, то есть от правого края: {right}");
    let mut c = content("abc xyz", TextAlign::Left, Some(TextDirection::RightToLeft));
    c.paragraph_style.right_indent = Some(50.0);
    let (left, _) = text_span(&runs(&scene_of(c)), "");
    assert!((left - 50.0).abs() < 1.0, "«справа» — от конца строки, то есть от левого края: {left}");
}

fn bulleted(text: &str, direction: Option<TextDirection>) -> (GlyphRun, (f32, f32)) {
    let mut c = content(text, TextAlign::Left, direction);
    c.paragraph_style.bullet = Some(Bullet::Char { char: "•".into() });
    c.paragraph_style.bullet_indent = Some(20.0);
    c.paragraph_style.text_indent = Some(40.0);
    let r = runs(&scene_of(c));
    let bullet = r.iter().find(|r| r.text == "•").expect("маркер").clone();
    (bullet, text_span(&r, "•"))
}

#[test]
fn right_to_left_bullet_stands_at_the_right_edge() {
    let (b, _) = bulleted("abc xyz", Some(TextDirection::RightToLeft));
    let g = &b.glyphs[0];
    assert!((g.x + g.advance - 580.0).abs() < 1.0, "маркер на отступе 20 от правого края: {} + {}", g.x, g.advance);
    let (b, _) = bulleted("abc xyz", None);
    assert!((b.glyphs[0].x - 20.0).abs() < 1.0, "слева направо — у левого края: {}", b.glyphs[0].x);
}

#[test]
fn hebrew_paragraph_without_own_direction_is_right_to_left() {
    let (b, _) = bulleted("שלום עולם", None);
    assert!(b.glyphs[0].x > 500.0, "по первой букве — справа налево: {}", b.glyphs[0].x);
    let (b, _) = bulleted("שלום עולם", Some(TextDirection::LeftToRight));
    assert!(b.glyphs[0].x < 100.0, "своё направление важнее текста: {}", b.glyphs[0].x);
}

#[test]
fn direction_of_text_follows_the_first_strong_letter() {
    assert_eq!(TextDirection::of_text("12 שלום abc"), TextDirection::RightToLeft);
    assert_eq!(TextDirection::of_text("«abc» שלום"), TextDirection::LeftToRight);
    assert_eq!(TextDirection::of_text("مرحبا"), TextDirection::RightToLeft);
    assert_eq!(TextDirection::of_text("123 !"), TextDirection::LeftToRight);
    assert_eq!(TextDirection::of_text(""), TextDirection::LeftToRight);
    // Невидимые метки направления — тоже буквы с направлением (поле берёт тот же ответ ядра).
    assert_eq!(TextDirection::of_text("\u{200f}abc"), TextDirection::RightToLeft);
    assert_eq!(TextDirection::of_text("\u{200e}שלום"), TextDirection::LeftToRight);
    // Макаф (дефис иврита) — знак письма справа налево.
    assert_eq!(TextDirection::of_text("־abc"), TextDirection::RightToLeft);
    // № — без направления, римская цифра — слева направо, цифры — без направления.
    assert_eq!(TextDirection::of_text("№ 5 שלום"), TextDirection::RightToLeft);
    assert_eq!(TextDirection::of_text("Ⅻ שלום"), TextDirection::LeftToRight);
    assert_eq!(TextDirection::of_text("2026 שלום"), TextDirection::RightToLeft);
    assert_eq!(TextDirection::of_text("2026"), TextDirection::LeftToRight);
}

#[test]
fn direction_is_decided_by_the_start_up_to_the_first_strong_letter() {
    assert_eq!(TextDirection::of_text_decided("12 שלום"), (TextDirection::RightToLeft, Some(5)));
    assert_eq!(TextDirection::of_text_decided("\u{200f}abc"), (TextDirection::RightToLeft, Some(3)));
    assert_eq!(TextDirection::of_text_decided("ab"), (TextDirection::LeftToRight, Some(1)));
    assert_eq!(TextDirection::of_text_decided("12 !"), (TextDirection::LeftToRight, None));
}
