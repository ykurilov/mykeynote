//! Новая фигура от `addShape` в каждой теме — как у Keynote 14.5: шрифт стиля «Надпись» и тень.
//! Числа сняты 05.12 с кадров Keynote («Вставить › Фигура › Закругленный прямоугольник», Return,
//! ввод; вкладки «Стиль» и «Текст»). Непрозрачность фигуры у Keynote во всех темах 100 %.
//! Шрифты, которые входят только в приложение Apple, заменены системными (в скобках — у Keynote).
use std::sync::Arc;

use serde_json::json;

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{Capitalization, Color, Shadow};
use mk_render::FontLibrary;

/// (тема, шрифт, насыщенность, кегль, прописные).
const LABEL: [(&str, &str, u16, f64, bool); 51] = [
    ("white", "Helvetica Neue", 500, 32.0, false),
    ("black", "Helvetica Neue", 500, 32.0, false),
    ("classic-white", "Helvetica Neue", 400, 32.0, false), // Graphik Обычный
    ("plain-white", "Helvetica Neue", 500, 32.0, false),
    ("plain-black", "Helvetica Neue", 500, 32.0, false),
    ("dynamic-color", "Helvetica Neue", 500, 32.0, false),
    ("waves-light", "Helvetica Neue", 300, 32.0, false), // Graphik Легкий
    ("waves-dark", "Helvetica Neue", 300, 32.0, false),
    ("clouds-light", "Helvetica Neue", 500, 32.0, false),
    ("clouds-dark", "Helvetica Neue", 500, 32.0, false),
    ("dynamic-rainbow", "Helvetica Neue", 600, 22.0, false), // Graphik Полужирный
    ("minimal-light", "Helvetica Neue", 300, 32.0, false),
    ("graphite", "Helvetica Neue", 300, 32.0, false),
    ("simple-color", "Helvetica Neue", 500, 32.0, false),
    ("color-gradient-light", "Helvetica Neue", 500, 32.0, false), // Graphik Средний
    ("color-gradient", "Helvetica Neue", 500, 32.0, false),
    ("ocean", "Helvetica", 300, 32.0, false),
    ("salon", "Gill Sans", 300, 50.0, false),
    ("portfolio", "Helvetica Neue", 300, 50.0, false),
    ("silence", "Helvetica Neue", 500, 42.0, false),
    ("photo-review", "Avenir", 500, 32.0, true),
    ("multicolor", "Avenir Next", 800, 30.0, true), // Proxima Nova Сверхжирный
    ("showcase", "Helvetica Neue", 600, 22.0, false), // Graphik Полужирный
    ("accent", "Helvetica Neue", 500, 32.0, false), // Graphik Средний
    ("academic", "DIN Condensed", 700, 26.0, true), // Founders Grotesk Condensed Жирный
    ("designer", "DIN Condensed", 700, 40.0, true),
    ("exhibition", "DIN Alternate", 700, 35.0, false),
    ("feature-story", "Baskerville", 400, 30.0, true), // Publico Text
    ("fashion-album", "Didot", 700, 30.0, false), // Canela Deck Жирный
    ("classic", "Palatino", 400, 44.0, false),
    ("editorial", "Palatino", 400, 42.0, false),
    ("paper", "Gill Sans", 400, 42.0, false),
    ("technical", "Helvetica Neue", 300, 50.0, false),
    ("project", "Helvetica Neue", 400, 42.0, false),
    ("graph-paper", "Marker Felt", 300, 50.0, false),
    ("chalkboard", "Chalkduster", 400, 44.0, false),
    ("photo-portfolio", "Baskerville", 400, 50.0, false),
    ("leather", "Baskerville", 400, 42.0, false),
    ("handmade", "Avenir Next", 500, 42.0, false),
    ("improv", "Helvetica Neue", 700, 42.0, false), // Helvetica Neue Узкий жирный
    ("sketch", "Futura", 500, 24.0, true),
    ("kyoto", "Georgia", 400, 44.0, false),
    ("felt", "Palatino", 700, 38.0, false),
    ("craft", "Marker Felt", 300, 50.0, false),
    ("parchment", "Papyrus", 400, 42.0, false),
    ("renaissance", "Didot", 400, 50.0, false),
    ("morocco", "Hoefler Text", 400, 44.0, false),
    ("book-cloth", "Optima", 400, 44.0, false),
    ("retro", "Baskerville", 400, 56.0, false),
    ("typography", "Hoefler Text", 400, 50.0, false),
    ("harmony", "Hoefler Text", 400, 50.0, false),
];

/// Тень Keynote: (тема, размывание, сдвиг, непрозрачность %, угол, цвет). У остальных тем — «Нет тени».
const SHADOW: [(&str, f64, f64, u8, f64, u32); 8] = [
    ("ocean", 6.0, 0.0, 80, 45.0, 0x000000),
    ("silence", 4.0, 2.0, 50, 270.0, 0x000000),
    ("chalkboard", 5.0, 0.0, 50, 90.0, 0x000000),
    ("photo-portfolio", 4.0, 3.0, 40, 270.0, 0x000000),
    ("leather", 4.0, 1.0, 60, 0.0, 0x000000),
    ("handmade", 3.0, 2.0, 30, 264.0, 0xffffff),
    ("parchment", 4.0, 2.0, 25, 270.0, 0x000000),
    ("typography", 4.0, 1.0, 50, 0.0, 0x000000),
];

struct Look {
    shadow: Option<Shadow>,
    family: String,
    weight: u16,
    size: f64,
    caps: Capitalization,
    opacity: f64,
}

fn new_shape(theme: &str) -> Look {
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
            let o = p.slides[0]
                .objects
                .iter()
                .find(|o| matches!(&o.content, mk_model::ObjectContent::Shape(sh) if sh.text.is_some()))
                .expect("нет фигуры с текстом");
            let mk_model::ObjectContent::Shape(sh) = &o.content else { unreachable!() };
            let t = sh.text.as_ref().unwrap();
            let first = &t.body.paragraphs[0];
            let r = mk_model::TextStyleCascade::new(&p.theme, t).text_run_in(&first.style, &first.runs[0]);
            Look { shadow: o.shadow.clone(), family: r.font_family, weight: r.font_weight, size: r.font_size, caps: r.capitalization, opacity: o.opacity }
        })
        .unwrap()
}

#[test]
fn agent_new_shape_label_font_is_keynote_in_every_theme() {
    let mut wrong = Vec::new();
    for (theme, family, weight, size, caps) in LABEL {
        let l = new_shape(theme);
        let want_caps = if caps { Capitalization::AllCaps } else { Capitalization::None };
        if l.family != family || l.weight != weight || l.size != size || l.caps != want_caps {
            wrong.push(format!("{theme}: {} {} {} пт {:?}, а у Keynote {family} {weight} {size} пт {want_caps:?}", l.family, l.weight, l.size, l.caps));
        }
    }
    assert!(wrong.is_empty(), "шрифт «Надписи» не как у Keynote:\n{}", wrong.join("\n"));
}

#[test]
fn agent_new_shape_shadow_and_opacity_are_keynote_in_every_theme() {
    let mut wrong = Vec::new();
    for (theme, ..) in LABEL {
        let l = new_shape(theme);
        let want = SHADOW.iter().find(|s| s.0 == theme).map(|&(_, blur, distance, alpha, angle, color)| {
            let c = Color::rgba((color >> 16) as u8, (color >> 8) as u8, color as u8, (alpha as f64 * 2.55).round() as u8);
            let mut s = Shadow::drop(c, 0.0, 0.0, blur);
            s.set_polar(angle, distance);
            s
        });
        if l.shadow != want || l.opacity != 1.0 {
            wrong.push(format!("{theme}: тень {:?}, непрозрачность {}, а у Keynote {want:?}, 1", l.shadow, l.opacity));
        }
    }
    assert!(wrong.is_empty(), "не как у Keynote:\n{}", wrong.join("\n"));
}
