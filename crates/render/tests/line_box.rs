//! Высота строки и место базовой линии, как у Keynote (замеры T2–T4 ветки text-top-h:
//! Helvetica Neue, Arial, Times New Roman, 12–144 пт, «Строки ×1,5 / ×0,8», «Точно 40 / 80»).
use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use mk_model::*;
use mk_render::*;
use mk_themes::{default_theme, layout_ids, new_presentation};

/// hhea шрифтов из замеров, в долях кегля.
const HELVETICA_NEUE: FontLineMetrics = FontLineMetrics { ascent: 0.952, descent: 0.213, gap: 0.028 };
const ARIAL: FontLineMetrics = FontLineMetrics { ascent: 1854.0 / 2048.0, descent: 434.0 / 2048.0, gap: 67.0 / 2048.0 };
const TIMES: FontLineMetrics = FontLineMetrics { ascent: 1825.0 / 2048.0, descent: 443.0 / 2048.0, gap: 87.0 / 2048.0 };
const SF: FontLineMetrics = FontLineMetrics { ascent: 1980.0 / 2048.0, descent: 432.0 / 2048.0, gap: 0.0 };
/// Встроенный Inter (тесты верстают только им).
const INTER: FontLineMetrics = FontLineMetrics { ascent: 1984.0 / 2048.0, descent: 494.0 / 2048.0, gap: 0.0 };

fn close(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn single_line_is_the_sum_of_rounded_ascent_descent_and_gap_like_keynote() {
    // Шаг строк Keynote (замер T3), в точках.
    for (m, size, pitch) in [(HELVETICA_NEUE, 48.0, 57.0), (HELVETICA_NEUE, 96.0, 114.0), (ARIAL, 72.0, 82.0), (TIMES, 12.0, 15.0), (TIMES, 96.0, 111.0), (HELVETICA_NEUE, 144.0, 172.0), (HELVETICA_NEUE, 72.0, 86.0), (SF, 48.0, 56.0)] {
        assert_eq!(natural_line_height(m, size), pitch, "{m:?} {size}");
    }
}

#[test]
fn baseline_sits_exact_descent_and_gap_above_the_line_bottom_plus_half_a_point() {
    let b = line_box(HELVETICA_NEUE, 48.0, LineSpacingRule::Multiple, 1.0, LinePlace::ColumnTop);
    // 57 − 10,224 − 1,344 + 0,5; Keynote: 45,96 (замер T2/T4).
    assert!(close(b.baseline, 45.93, 0.01), "{b:?}");
    let t = line_box(TIMES, 48.0, LineSpacingRule::Multiple, 1.0, LinePlace::ColumnTop);
    // 55 − 12,42 + 0,5; Keynote: 43,34.
    assert!(close(t.baseline, 43.08, 0.01), "{t:?}");
}

#[test]
fn line_multiple_stretches_ascent_and_descent_but_not_the_gap_and_keeps_the_first_baseline() {
    // Keynote (T4, 48 пт): ×1,5 — 84,8 (HN) и 81,5 (Times); ×0,8 — 45,9 и 44,3. Первая база — как
    // у одинарной при любом N.
    for (m, mult, pitch) in [(HELVETICA_NEUE, 1.5, 85.0), (TIMES, 1.5, 81.5), (HELVETICA_NEUE, 0.8, 45.8), (TIMES, 0.8, 44.4)] {
        let single = line_box(m, 48.0, LineSpacingRule::Multiple, 1.0, LinePlace::ColumnTop);
        let top = line_box(m, 48.0, LineSpacingRule::Multiple, mult, LinePlace::ColumnTop);
        let next = line_box(m, 48.0, LineSpacingRule::Multiple, mult, LinePlace::Next);
        assert!(close(next.height, pitch, 0.01), "{m:?} ×{mult}: {next:?}");
        assert_eq!(top.baseline, single.baseline, "{m:?} ×{mult}: первая база не сдвигается");
        if mult > 1.0 {
            // Прибавка — под строкой (замер B4: линия под абзацем — на шаг строк ниже его верха).
            assert_eq!((top, next), (LineBox { height: next.height, baseline: single.baseline }, LineBox { height: next.height, baseline: single.baseline }));
        } else {
            // Убавка — сверху; верхняя строка колонки не ужимается (Q30, Q38).
            assert_eq!(top, single);
            assert!(close(next.height - next.baseline, single.height - single.baseline, 0.001), "{m:?} ×{mult}: низ строки как у одинарной {next:?}");
        }
    }
}

#[test]
fn exact_spacing_puts_the_baseline_at_four_fifths_of_the_line_for_any_font() {
    // Keynote (T4): «Точно 40» — база 32,5, «Точно 80» — 64,5; у Helvetica Neue и Times одинаково.
    for m in [HELVETICA_NEUE, TIMES] {
        for place in [LinePlace::ColumnTop, LinePlace::Next] {
            assert_eq!(line_box(m, 48.0, LineSpacingRule::Exactly, 40.0, place), LineBox { height: 40.0, baseline: 32.5 });
            assert_eq!(line_box(m, 48.0, LineSpacingRule::Exactly, 80.0, place), LineBox { height: 80.0, baseline: 64.5 });
        }
    }
}

#[test]
fn at_least_keeps_the_natural_line_until_the_value_is_taller() {
    for place in [LinePlace::ColumnTop, LinePlace::Next] {
        assert_eq!(line_box(HELVETICA_NEUE, 48.0, LineSpacingRule::AtLeast, 40.0, place), line_box(HELVETICA_NEUE, 48.0, LineSpacingRule::Multiple, 1.0, place));
        assert_eq!(line_box(HELVETICA_NEUE, 48.0, LineSpacingRule::AtLeast, 80.0, place), line_box(HELVETICA_NEUE, 48.0, LineSpacingRule::Exactly, 80.0, place));
    }
}

#[test]
fn font_without_ascent_and_descent_falls_back_to_helvetica_neue() {
    let none = FontLineMetrics { ascent: 0.0, descent: 0.0, gap: 0.0 };
    let broken = FontLineMetrics { ascent: f32::NAN, descent: 0.2, gap: 0.0 };
    for m in [none, broken] {
        assert_eq!(line_box(m, 48.0, LineSpacingRule::Multiple, 1.0, LinePlace::ColumnTop), line_box(HELVETICA_NEUE, 48.0, LineSpacingRule::Multiple, 1.0, LinePlace::ColumnTop));
    }
    // Отрицательный зазор — как нулевой.
    let negative = FontLineMetrics { gap: -0.05, ..SF };
    assert_eq!(line_box(negative, 48.0, LineSpacingRule::Multiple, 1.0, LinePlace::ColumnTop), line_box(SF, 48.0, LineSpacingRule::Multiple, 1.0, LinePlace::ColumnTop));
}

#[test]
fn mixed_line_takes_the_highest_ascent_and_the_deepest_descent() {
    let big = line_box(HELVETICA_NEUE, 96.0, LineSpacingRule::Multiple, 1.0, LinePlace::ColumnTop);
    let small = line_box(TIMES, 24.0, LineSpacingRule::Multiple, 1.0, LinePlace::ColumnTop);
    let both = big.union(small);
    assert_eq!(both.baseline, big.baseline);
    assert_eq!(both.height, big.height);
    assert_eq!(small.union(big), both);
}

// --- Вёрстка на слайде: те же строки (встроенный Inter) ---

fn fonts() -> &'static FontLibrary {
    static FONTS: OnceLock<FontLibrary> = OnceLock::new();
    FONTS.get_or_init(FontLibrary::bundled_only)
}

fn baselines(content: TextContent) -> Vec<f32> {
    let mut p = new_presentation(default_theme());
    let slide = Arc::make_mut(&mut p.slides[0]);
    slide.layout = layout_ids::BLANK.into();
    slide.objects.clear();
    slide.objects.push(SlideObject::text(Frame { x: 0.0, y: 0.0, width: 800.0, height: 600.0, rotation: 0.0 }, content));
    let scene = slide_scene(&p, &p.slides[0], fonts(), &SceneOptions::default());
    fn collect(nodes: &[Node], out: &mut BTreeSet<i64>) {
        for n in nodes {
            match n {
                Node::Group(g) => collect(&g.children, out),
                Node::Glyphs(r) => out.extend(r.glyphs.iter().map(|g| (g.y * 100.0).round() as i64)),
                _ => {}
            }
        }
    }
    let mut ys = BTreeSet::new();
    collect(&scene.nodes, &mut ys);
    ys.into_iter().map(|y| y as f32 / 100.0).collect()
}

fn text(paragraphs: &[&str], size: f64, rule: LineSpacingRule, value: f64) -> TextContent {
    let mut c = TextContent::new(TextRole::Body, &paragraphs.join("\n"));
    c.char_style.font_size = Some(size);
    c.char_style.font_family = Some("Inter".into());
    c.char_style.color = Some(Color::BLACK);
    c.paragraph_style.bullet = Some(Bullet::None);
    c.paragraph_style.align = Some(TextAlign::Left);
    c.paragraph_style.space_before = Some(0.0);
    c.paragraph_style.space_after = Some(0.0);
    c.paragraph_style.line_spacing_rule = Some(rule);
    c.paragraph_style.line_spacing = Some(value);
    c.insets = Insets::uniform(10.0);
    c
}

#[test]
fn first_line_and_line_pitch_on_the_slide_follow_the_font_lines_like_keynote() {
    for size in [18.0, 48.0, 96.0] {
        let b = baselines(text(&["Раз", "Два", "Три"], size, LineSpacingRule::Multiple, 1.0));
        let line = line_box(INTER, size as f32, LineSpacingRule::Multiple, 1.0, LinePlace::Next);
        assert_eq!(b.len(), 3, "{size}: {b:?}");
        assert!(close(b[0], 10.0 + line.baseline, 0.02), "{size}: первая база {b:?}, ждём {}", 10.0 + line.baseline);
        assert!(close(b[1] - b[0], line.height, 0.02) && close(b[2] - b[1], line.height, 0.02), "{size}: шаг {b:?}, ждём {}", line.height);
    }
}

#[test]
fn line_spacing_rules_on_the_slide_use_the_same_line_box() {
    for (rule, value) in [(LineSpacingRule::Multiple, 1.5), (LineSpacingRule::Multiple, 0.8), (LineSpacingRule::Exactly, 40.0), (LineSpacingRule::Exactly, 80.0), (LineSpacingRule::AtLeast, 80.0)] {
        let b = baselines(text(&["Раз", "Два", "Три"], 48.0, rule, value));
        let (top, next) = (line_box(INTER, 48.0, rule, value as f32, LinePlace::ColumnTop), line_box(INTER, 48.0, rule, value as f32, LinePlace::Next));
        assert!(close(b[0], 10.0 + top.baseline, 0.02), "{rule:?} {value}: первая база {b:?}, ждём {}", 10.0 + top.baseline);
        assert!(close(b[1] - b[0], next.height, 0.02) && close(b[2] - b[1], next.height, 0.02), "{rule:?} {value}: шаг {b:?}, ждём {}", next.height);
    }
}

#[test]
fn measured_text_height_is_the_sum_of_line_boxes() {
    let c = text(&["Раз", "Два"], 48.0, LineSpacingRule::Multiple, 1.0);
    let h = measure_text(&default_theme(), &c, 600.0, fonts()).height as f32;
    assert!(close(h, 2.0 * natural_line_height(INTER, 48.0), 0.02), "{h}");
}

#[test]
fn line_multiple_for_height_is_the_inverse_of_the_multiple_rule() {
    // «Точно 40» → «Строки ×N»: строка под строкой остаётся 40 точек, без скачка.
    for m in [HELVETICA_NEUE, ARIAL, TIMES, SF] {
        for (size, height) in [(24.0, 40.0), (48.0, 40.0), (72.0, 120.0)] {
            let n = line_multiple_for_height(m, size, height);
            let next = line_box(m, size, LineSpacingRule::Multiple, n, LinePlace::Next);
            assert!(close(next.height, height, 0.001), "{m:?} {size} {height}: ×{n} → {next:?}");
        }
    }
    assert_eq!(line_multiple_for_height(HELVETICA_NEUE, 0.0, 40.0), 1.0);
    assert_eq!(line_multiple_for_height(HELVETICA_NEUE, 48.0, f32::NAN), 1.0);
}

#[test]
fn spacing_value_that_is_not_a_number_or_negative_counts_as_zero() {
    for rule in [LineSpacingRule::Multiple, LineSpacingRule::Exactly] {
        let zero = line_box(HELVETICA_NEUE, 48.0, rule, 0.0, LinePlace::Next);
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -5.0] {
            let b = line_box(HELVETICA_NEUE, 48.0, rule, bad, LinePlace::Next);
            assert_eq!(b, zero, "{rule:?} {bad}");
            assert!(b.height.is_finite() && b.baseline.is_finite());
        }
    }
}
