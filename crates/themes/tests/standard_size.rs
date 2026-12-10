//! Темы в размере «Стандартные (4:3)», как у Keynote 14.5: у каждой темы свои макеты 4:3.
//! Образец — «Простая белая» (замер kl43 05.12, слайд 1024×768): рамки и кегли заполнителей.
use mk_model::*;
use mk_themes::{layout_ids as ids, theme_by_id, theme_for_size, DEFAULT_SLIDE_SIZE};

const STANDARD: Size = Size::new(1024.0, 768.0);

fn object<'a>(t: &'a Theme, layout: &str, id: &str) -> &'a SlideObject {
    let l = t.layouts.iter().find(|l| l.id.as_str() == layout).unwrap_or_else(|| panic!("нет макета {layout}"));
    l.objects.iter().find(|o| o.id.0 == id).unwrap_or_else(|| panic!("нет {id} в {layout}"))
}

fn size(o: &SlideObject) -> Option<f64> {
    match &o.content {
        ObjectContent::Text(t) => t.text.char_style.font_size,
        _ => None,
    }
}

#[test]
fn simple_white_4x3_layouts_match_keynote() {
    let t = theme_for_size(&theme_by_id("white").unwrap(), DEFAULT_SLIDE_SIZE, STANDARD);
    // (макет, объект, x, y, ширина, высота, кегль)
    let measured: &[(&str, &str, f64, f64, f64, f64, Option<f64>)] = &[
        (ids::TITLE, "ph-title", 55.0, 146.0, 914.0, 260.0, Some(82.0)),
        (ids::TITLE, "ph-subtitle", 55.0, 402.0, 914.0, 115.0, Some(38.0)),
        (ids::TITLE, "ph-body", 55.0, 682.0, 914.0, 36.0, Some(24.0)),
        (ids::TITLE_PHOTO, "ph-media", 0.0, 0.0, 1024.0, 768.0, None),
        (ids::TITLE_PHOTO, "ph-title", 55.0, 408.0, 914.0, 260.0, Some(82.0)),
        (ids::TITLE_PHOTO, "ph-subtitle", 55.0, 664.0, 914.0, 54.0, Some(38.0)),
        (ids::TITLE_PHOTO, "ph-body", 55.0, 45.0, 914.0, 36.0, Some(24.0)),
        (ids::TITLE_PHOTO_ALT, "ph-media", 512.0, 54.5, 456.0, 658.0, None),
        (ids::TITLE_PHOTO_ALT, "ph-title", 55.0, 55.0, 402.0, 345.0, Some(60.0)),
        (ids::TITLE_PHOTO_ALT, "ph-subtitle", 55.0, 394.0, 402.0, 318.0, Some(38.0)),
        (ids::TITLE_BODY, "ph-title", 55.0, 35.0, 914.0, 80.0, Some(60.0)),
        (ids::TITLE_BODY, "ph-subtitle", 55.0, 111.0, 914.0, 53.0, Some(38.0)),
        (ids::TITLE_BODY, "ph-body", 55.0, 233.0, 914.0, 480.0, Some(30.0)),
        (ids::BULLETS, "ph-body", 55.0, 233.0, 914.0, 480.0, Some(30.0)),
        (ids::TITLE_BULLETS_PHOTO, "ph-media", 512.0, 55.0, 456.0, 658.0, None),
        (ids::TITLE_BULLETS_PHOTO, "ph-title", 55.0, 35.0, 402.0, 80.0, Some(60.0)),
        (ids::TITLE_BULLETS_PHOTO, "ph-subtitle", 55.0, 111.0, 402.0, 53.0, Some(38.0)),
        (ids::TITLE_BULLETS_PHOTO, "ph-body", 55.0, 274.0, 402.0, 440.0, Some(30.0)),
        (ids::TITLE_BULLETS_VIDEO_SMALL, "ph-camera", 618.0, 364.0, 350.0, 350.0, None),
        (ids::TITLE_BULLETS_VIDEO_SMALL, "ph-body", 55.0, 274.0, 402.0, 440.0, Some(30.0)),
        (ids::TITLE_BULLETS_VIDEO_LARGE, "ph-camera", 512.0, 55.0, 456.0, 658.0, None),
        (ids::SECTION, "ph-title", 55.0, 254.0, 914.0, 260.0, Some(82.0)),
        (ids::TITLE_ONLY, "ph-title", 55.0, 35.0, 914.0, 80.0, Some(60.0)),
        (ids::TITLE_ONLY, "ph-subtitle", 55.0, 111.0, 914.0, 53.0, Some(38.0)),
        (ids::AGENDA, "ph-body", 55.0, 233.0, 914.0, 480.0, Some(38.0)),
        (ids::STATEMENT, "ph-body", 55.0, 281.0, 914.0, 206.0, Some(82.0)),
        (ids::BIG_FACT, "ph-body", 55.0, 79.0, 914.0, 410.0, Some(176.0)),
        (ids::BIG_FACT, "ph-subtitle", 55.0, 489.0, 914.0, 53.0, Some(38.0)),
        (ids::QUOTE, "ph-body", 58.0, 293.0, 908.0, 183.0, Some(60.0)),
        (ids::QUOTE, "ph-subtitle", 96.0, 506.0, 870.0, 36.0, Some(24.0)),
        (ids::PHOTO_3UP, "ph-media", 529.5, 55.0, 440.0, 312.0, None),
        (ids::PHOTO_3UP, "ph-media-2", 529.5, 401.5, 440.0, 312.0, None),
        (ids::PHOTO_3UP, "ph-media-3", 55.0, 55.0, 439.0, 658.0, None),
        (ids::PHOTO, "ph-media", 0.0, 0.0, 1024.0, 768.0, None),
    ];
    for &(layout, id, x, y, w, h, s) in measured {
        let o = object(&t, layout, id);
        let f = o.frame;
        let near = |a: f64, b: f64| (a - b).abs() < 0.6;
        assert!(near(f.x, x) && near(f.y, y) && near(f.width, w) && near(f.height, h), "{layout} {id}: {f:?}, у Keynote {x},{y} {w}×{h}");
        assert_eq!(size(o), s, "{layout} {id}: кегль");
    }
}

#[test]
fn every_theme_fits_4x3_and_returns_to_16x9() {
    for wide in mk_themes::builtin_themes() {
        let standard = theme_for_size(&wide, DEFAULT_SLIDE_SIZE, STANDARD);
        assert_eq!(standard.layouts.len(), wide.layouts.len(), "{}", wide.name);
        // Край, который в 16:9 внутри слайда, и в 4:3 внутри. Заголовок «Дизайнерской» и в 16:9
        // уходит ниже слайда (верх 742,76 + 366) — у него низ не проверяется.
        for (lw, l) in wide.layouts.iter().zip(&standard.layouts) {
            for (w, o) in lw.objects.iter().zip(&l.objects).filter(|(w, _)| w.placeholder.is_some()) {
                let (g, f) = (w.frame, o.frame);
                let inside = [
                    g.x < -1.0 || f.x >= -1.0,
                    g.y < -1.0 || f.y >= -1.0,
                    g.x + g.width > 1921.0 || f.x + f.width <= 1025.0,
                    g.y + g.height > 1081.0 || f.y + f.height <= 769.0,
                ];
                assert!(inside.iter().all(|&b| b), "{} {} {}: {f:?} за краем 4:3", wide.name, l.id.as_str(), o.id.0);
            }
        }
        let back = theme_for_size(&standard, STANDARD, DEFAULT_SLIDE_SIZE);
        for (a, b) in wide.layouts.iter().zip(&back.layouts) {
            for (x, y) in a.objects.iter().zip(&b.objects) {
                let (f, g) = (x.frame, y.frame);
                let same = (f.x - g.x).abs() < 1e-6 && (f.y - g.y).abs() < 1e-6 && (f.width - g.width).abs() < 1e-6 && (f.height - g.height).abs() < 1e-6;
                assert!(same, "{} {} {}: туда и обратно {f:?} → {g:?}", wide.name, a.id.as_str(), x.id.0);
                if let (Some(s), Some(r)) = (size(x), size(y)) {
                    assert!((s - r).abs() <= 1.0, "{} {} {}: кегль {s} → {r}", wide.name, a.id.as_str(), x.id.0);
                }
            }
        }
    }
}

#[test]
fn theme_text_styles_take_4x3_sizes() {
    // Пустая фигура «Простой белой» в 4:3 — надпись 22 пт вместо 32 (замер kres 05.12).
    let wide = theme_by_id("white").unwrap();
    let t = theme_for_size(&wide, DEFAULT_SLIDE_SIZE, STANDARD);
    assert_eq!(wide.text_styles.shape.as_ref().and_then(|s| s.char_style.font_size), Some(32.0));
    assert_eq!(t.text_styles.shape.as_ref().and_then(|s| s.char_style.font_size), Some(22.0));
}

#[test]
fn same_size_leaves_theme_as_is() {
    let wide = theme_by_id("ocean").unwrap();
    assert_eq!(theme_for_size(&wide, DEFAULT_SLIDE_SIZE, DEFAULT_SLIDE_SIZE), wide);
}
