//! Новая фигура от `addShape` — того же цвета, что у Keynote 14.5: заливка, обводка и надпись.
//! Числа сняты 05.12 с кадров Keynote по каждой теме окна «Выбрать тему» («Вставить › Фигура ›
//! Закругленный прямоугольник», Return, ввод): заливка — низ фигуры, надпись — середина, обводки нет.
//! У «Градиента» заливка — градиент сверху вниз. «Мрамора» и «Бетона» в окне Keynote 14.5 нет.
use std::sync::Arc;

use serde_json::json;

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{Color, Fill};
use mk_render::FontLibrary;

/// (тема, заливка, цвет надписи) по кадрам Keynote.
const KEYNOTE: [(&str, u32, u32); 50] = [
    ("white", 0x000000, 0xffffff),
    ("black", 0xffffff, 0x000000),
    ("classic-white", 0x000000, 0xffffff),
    ("plain-white", 0x479ff8, 0xffffff),
    ("plain-black", 0x489ff8, 0xffffff),
    ("dynamic-color", 0x000000, 0xffffff),
    ("waves-light", 0x54585f, 0xffffff),
    ("waves-dark", 0xffffff, 0x4f6077),
    ("clouds-light", 0x000000, 0xffffff),
    ("clouds-dark", 0xffffff, 0x000000),
    ("dynamic-rainbow", 0x000000, 0xffffff),
    ("minimal-light", 0x54585f, 0xffffff),
    ("graphite", 0xffffff, 0x4f6077),
    ("simple-color", 0x000000, 0xffffff),
    ("color-gradient-light", 0x000000, 0xffffff),
    ("color-gradient", 0xffffff, 0x000000),
    ("salon", 0x818785, 0xffffff),
    ("portfolio", 0x3d5c69, 0xffffff),
    ("silence", 0x4984b8, 0xffffff),
    ("photo-review", 0x253b6a, 0xffffff),
    ("multicolor", 0x000000, 0xffffff),
    ("showcase", 0x000000, 0xffffff),
    ("accent", 0x5e808d, 0x000000),
    ("academic", 0x000031, 0xffffff),
    ("designer", 0x57a3d5, 0xffffff),
    ("exhibition", 0xaababb, 0xffffff),
    ("feature-story", 0x4b4a4b, 0xffffff),
    ("fashion-album", 0x000000, 0xffffff),
    ("classic", 0x80a7c2, 0xffffff),
    ("editorial", 0x6a85a9, 0xffffff),
    ("paper", 0x965850, 0xffffff),
    ("technical", 0x4c92c9, 0xffffff),
    ("project", 0x627797, 0xdedede),
    ("graph-paper", 0x86b9ea, 0xffffff),
    ("chalkboard", 0x97b27c, 0xffffff),
    ("photo-portfolio", 0x6f533d, 0xffffff),
    ("leather", 0x685959, 0xf1ebdd),
    ("handmade", 0x7885a2, 0x3d3c39),
    ("improv", 0x63b0ba, 0xffffff),
    ("sketch", 0x965850, 0xffffff),
    ("kyoto", 0xb49f77, 0xf3f1e1),
    ("felt", 0x8cb5ce, 0xf6f8ec),
    ("craft", 0x65a941, 0xffffff),
    ("parchment", 0x988653, 0xffffff),
    ("renaissance", 0xa6a97c, 0x615c4a),
    ("morocco", 0x77a4bd, 0xf3f1e1),
    ("book-cloth", 0x758481, 0xffffff),
    ("retro", 0x846d56, 0xffffff),
    ("typography", 0x8a7750, 0xffffff),
    ("harmony", 0x5a7a7a, 0xffffff),
];

fn rgb(v: u32) -> Color {
    Color::rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// Заливка, обводка и цвет надписи фигуры «Абв» от агента в новой колоде темы `theme`.
fn new_shape(theme: &str) -> (Fill, bool, Color) {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    for (tool, args) in [
        ("new_document", json!({ "theme": theme })),
        ("edit", json!({ "ops": [{ "op": "addShape", "slide": 1, "shape": "roundedRectangle", "text": "Абв" }] })),
    ] {
        let out = c.call(&ToolCall::new(tool, args));
        assert!(!out.is_error, "{theme} {tool}: {}", out.text());
    }
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace()
        .read(&d, |s| {
            let p = s.presentation();
            let sh = p.slides[0]
                .objects
                .iter()
                .find_map(|o| match &o.content {
                    mk_model::ObjectContent::Shape(sh) if sh.text.is_some() => Some(sh.clone()),
                    _ => None,
                })
                .expect("нет фигуры с текстом");
            let t = sh.text.as_ref().unwrap();
            let first = &t.body.paragraphs[0];
            let color = mk_model::TextStyleCascade::new(&p.theme, t).text_run_in(&first.style, &first.runs[0]).color;
            (sh.fill.clone(), sh.stroke.is_some(), color)
        })
        .unwrap()
}

#[test]
fn agent_new_shape_has_keynote_fill_and_label_color_in_every_theme() {
    let mut wrong = Vec::new();
    for (theme, fill, label) in KEYNOTE {
        let (got_fill, stroked, got_label) = new_shape(theme);
        if got_fill != Fill::solid(rgb(fill)) || stroked || got_label != rgb(label) {
            wrong.push(format!("{theme}: заливка {got_fill:?}, обводка {stroked}, надпись {got_label:?}"));
        }
    }
    assert!(wrong.is_empty(), "не как у Keynote:\n{}", wrong.join("\n"));
}

#[test]
fn agent_new_shape_in_gradient_theme_has_keynote_gradient() {
    let (fill, stroked, label) = new_shape("ocean");
    let Fill::LinearGradient { angle, stops } = fill else { panic!("«Градиент»: заливка не градиент: {fill:?}") };
    assert_eq!(angle, 90.0, "сверху вниз");
    let colors: Vec<_> = stops.iter().map(|s| s.color).collect();
    assert_eq!(colors, [rgb(0x2a62b7), rgb(0x1f4591)]);
    assert!(!stroked);
    assert_eq!(label, Color::WHITE);
}
