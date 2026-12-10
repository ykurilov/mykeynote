//! «Стили изображений» по темам, как у Keynote 14.5 (замер kis4 06.12: подписи плиток и панель
//! «Формат» после щелчка по каждой). Рамок изображения Keynote у нас нет (ждёт решения автора):
//! на их месте ближайшее из обводки, тени и отражения.
use mk_model::*;

const GRAY_96: Color = Color::rgb(245, 245, 245);

fn line(color: Color, width: f64) -> Option<Stroke> {
    Some(Stroke { color, width, dash: DashStyle::Solid })
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-3
}

/// Тень по числам панели Keynote: размытие, сдвиг, непрозрачность в процентах, угол (270° — вниз).
fn assert_shadow(s: &Option<Shadow>, blur: f64, offset: f64, opacity: f64, angle: f64) {
    let s = s.as_ref().expect("у стиля есть тень");
    let a = angle.to_radians();
    assert!(near(s.blur, blur) && near(s.offset_x, offset * a.cos()) && near(s.offset_y, -offset * a.sin()), "{s:?}");
    assert_eq!((s.color.r, s.color.g, s.color.b, s.color.a), (0, 0, 0, (opacity * 255.0_f64 / 100.0).round() as u8));
    assert_eq!(s.kind, None);
}

fn grid(id: &str) -> Vec<ObjectStyle> {
    mk_themes::theme_by_id(id).unwrap().image_style_grid()
}

#[test]
fn simple_white_has_keynote_default_set() {
    let g = grid("white");
    assert_eq!(g, builtin_image_styles(), "у «Простой белой» набор Keynote по умолчанию");
    assert_eq!(g[0], ObjectStyle { fill: Fill::None, ..Default::default() });
    assert_eq!(g[1].reflection, Some(Reflection { opacity: 0.5 }));
    assert_shadow(&g[2].shadow, 20.0, 10.0, 70.0, 270.0);
    assert_eq!((g[3].stroke.clone(), g[3].shadow.clone()), (line(Color::BLACK, 2.0), None));
    assert_eq!(g[4].stroke, line(Color::WHITE, 2.0));
    assert_shadow(&g[4].shadow, 4.0, 2.0, 70.0, 300.0);
    // «Официальная рамка с тенью» — белая рамка с выгнутой тенью.
    assert_eq!(g[5].stroke, line(Color::WHITE, 12.0));
    assert!(matches!(g[5].shadow.as_ref().and_then(|s| s.kind), Some(ShadowKind::Curved { .. })));
}

#[test]
fn simple_black_has_its_own_set() {
    let g = grid("black");
    assert_eq!(g[0], ObjectStyle { fill: Fill::None, ..Default::default() });
    assert_eq!((g[1].stroke.clone(), g[1].shadow.clone()), (line(GRAY_96, 1.0), None));
    assert_eq!(g[2].reflection, Some(Reflection { opacity: 0.823 }));
    // Фотоуголки на белых полях — белая рамка; мягкие края — без рамки.
    assert_eq!((g[3].stroke.clone(), g[3].shadow.clone()), (line(Color::WHITE, 12.0), None));
    assert_eq!(g[4], ObjectStyle { fill: Fill::None, ..Default::default() });
    assert_eq!(g[5].stroke, line(Color::WHITE, 6.0));
}

#[test]
fn themes_differ_like_keynote() {
    assert_eq!(grid("plain-white")[4].stroke, line(GRAY_96, 2.0), "«Белая»: светло-серая обводка с тенью");
    assert_eq!(grid("plain-black"), grid("black"));
    assert_eq!(grid("accent")[1].stroke, line(Color::WHITE, 9.0), "«Брифинг»: белая обводка 9 пт");
    let feature = grid("classic");
    assert_shadow(&feature[2].shadow, 15.0, 8.0, 40.0, 270.0);
    assert_eq!(feature[5].reflection, Some(Reflection { opacity: 0.5 }));
    assert_shadow(&grid("salon")[3].shadow, 10.0, 6.0, 60.0, 268.0);
    assert_eq!(grid("silence"), grid("plain-white"));
    assert_eq!(grid("chalkboard")[1].stroke, line(Color::WHITE, 7.0), "«Мел» 7 пт");
}

#[test]
fn themes_of_one_look_share_the_simple_white_set_like_keynote() {
    for id in ["classic-white", "dynamic-color", "graphite", "multicolor", "feature-story", "fashion-album"] {
        assert_eq!(grid(id), builtin_image_styles(), "{id}");
    }
    assert_ne!(grid("concrete"), builtin_image_styles());
}

#[test]
fn every_theme_has_six_image_styles_that_do_not_paint_the_picture() {
    for t in mk_themes::builtin_themes() {
        let g = t.image_style_grid();
        assert_eq!(g.len(), 6, "{}", t.name);
        assert!(g.iter().all(|s| s.fill == Fill::None), "{}", t.name);
        assert_eq!(t.keynote_image_styles, None, "{}: документ стили не менял", t.name);
    }
}

#[test]
fn document_can_redefine_theme_image_styles() {
    let mut t = mk_themes::theme_by_id("black").unwrap();
    let mine = vec![ObjectStyle { fill: Fill::None, stroke: line(Color::rgb(255, 0, 0), 3.0), ..Default::default() }];
    t.set_styles(ObjectStyleGrid::Image, false, mine.clone());
    assert_eq!(t.image_style_grid(), mine);
}
