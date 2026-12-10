//! `replaceColor {from,to}`: один цвет заменяется другим во всём документе —
//! в кусках текста, заливках, обводках, тенях и фонах слайдов и макетов.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{Color, Fill, ObjectContent, Presentation, SlideObject};
use mk_render::FontLibrary;

fn console() -> Console {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    call(&c, "new_document", json!({}));
    c
}

fn call(c: &Console, tool: &str, args: Value) -> String {
    let out = c.call(&ToolCall::new(tool, args));
    assert!(!out.is_error, "{tool} вернул ошибку: {}", out.text());
    out.text()
}

fn edit(c: &Console, ops: Value) -> String {
    call(c, "edit", json!({ "ops": ops }))
}

fn doc(c: &Console) -> Presentation {
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace().read(&d, |s| s.presentation().clone()).unwrap()
}

fn col(s: &str) -> Color {
    Color::parse(s).unwrap()
}

fn named<'a>(p: &'a Presentation, name: &str) -> &'a SlideObject {
    p.slides[0].objects.iter().find(|o| o.name.as_deref() == Some(name)).unwrap()
}

fn run_colors(p: &Presentation, o: &SlideObject) -> Vec<Color> {
    let t = o.text_content().unwrap();
    let cascade = mk_model::TextStyleCascade::new(&p.theme, t);
    t.body.paragraphs.iter().flat_map(|para| &para.runs).map(|r| cascade.text_run(r).color).collect()
}

#[test]
fn one_color_becomes_another_everywhere() {
    let c = console();
    edit(
        &c,
        json!([
            { "op": "addText", "slide": 1, "name": "Текст", "text": [{ "runs": [
                { "text": "Оранжевый ", "style": { "color": "#FF6600" } },
                { "text": "синий", "style": { "color": "#0000FF" } }
            ] }] },
            { "op": "addShape", "slide": 1, "name": "Фигура", "shape": "rectangle", "frame": [10, 10, 100, 50],
              "fill": "#FF6600", "stroke": { "color": "#ff6600", "width": 3 } },
            { "op": "addShape", "slide": 1, "name": "Градиент", "shape": "rectangle", "frame": [10, 100, 100, 50],
              "fill": { "gradient": ["#FF6600", "#FFFFFF"] } },
            { "op": "setSlide", "slide": 1, "background": "#FF6600" }
        ]),
    );
    let out = edit(&c, json!([{ "op": "replaceColor", "from": "#FF6600", "to": "#00AA00" }]));
    assert!(!out.is_empty());

    let p = doc(&c);
    let green = col("#00AA00");
    assert_eq!(run_colors(&p, named(&p, "Текст")), vec![green, col("#0000FF")], "другой цвет текста не тронут");
    let ObjectContent::Shape(s) = &named(&p, "Фигура").content else { panic!() };
    assert_eq!(s.fill, Fill::Solid { color: green });
    assert_eq!(s.stroke.as_ref().unwrap().color, green, "обводка");
    let ObjectContent::Shape(g) = &named(&p, "Градиент").content else { panic!() };
    let Fill::LinearGradient { stops, .. } = &g.fill else { panic!("{:?}", g.fill) };
    assert_eq!(stops.iter().map(|s| s.color).collect::<Vec<_>>(), vec![green, Color::WHITE], "точки градиента");
    assert_eq!(p.slides[0].background, Some(Fill::Solid { color: green }), "фон слайда");
}

#[test]
fn transparency_of_each_use_is_kept() {
    let c = console();
    edit(
        &c,
        json!([{ "op": "addShape", "slide": 1, "name": "Полупрозрачная", "shape": "rectangle", "frame": [0, 0, 50, 50], "fill": "#FF660080" }]),
    );
    edit(&c, json!([{ "op": "replaceColor", "from": "#FF6600", "to": "#00AA00" }]));
    let p = doc(&c);
    let ObjectContent::Shape(s) = &named(&p, "Полупрозрачная").content else { panic!() };
    assert_eq!(s.fill, Fill::Solid { color: col("#00AA0080") }, "та же прозрачность, новый цвет");
}

#[test]
fn text_color_from_the_theme_is_replaced_too() {
    let c = console();
    edit(&c, json!([{ "op": "addText", "slide": 1, "name": "Обычный", "text": "Без своего цвета" }]));
    let p = doc(&c);
    let was = run_colors(&p, named(&p, "Обычный"))[0];
    let hex = format!("#{:02X}{:02X}{:02X}", was.r, was.g, was.b);
    edit(&c, json!([{ "op": "replaceColor", "from": hex, "to": "#123456" }]));
    let p = doc(&c);
    assert_eq!(run_colors(&p, named(&p, "Обычный")), vec![col("#123456")]);
}

#[test]
fn replace_color_is_one_undo_step() {
    let c = console();
    edit(&c, json!([{ "op": "setSlide", "slide": 1, "background": "#FF6600" }]));
    edit(&c, json!([{ "op": "replaceColor", "from": "#FF6600", "to": "#00AA00" }]));
    call(&c, "undo", json!({}));
    assert_eq!(doc(&c).slides[0].background, Some(Fill::Solid { color: col("#FF6600") }));
}

fn chart_colors(p: &Presentation) -> Vec<Color> {
    p.slides[0].objects.iter().find_map(|o| match &o.content { ObjectContent::Chart(c) => Some(c.colors.clone()), _ => None }).unwrap()
}

#[test]
fn chart_series_colors_change_including_theme_ones() {
    let c = console();
    edit(&c, json!([{ "op": "addChart", "slide": 1, "kind": "column", "categories": ["Q1", "Q2"],
        "series": [{ "name": "А", "values": [1, 2] }, { "name": "Б", "values": [3, 4] }], "colors": ["#FF6600", "#0000FF"] }]));
    edit(&c, json!([{ "op": "replaceColor", "from": "#FF6600", "to": "#00AA00" }]));
    assert_eq!(chart_colors(&doc(&c)), vec![col("#00AA00"), col("#0000FF")]);

    // Серии без своих цветов берут цвета темы: совпавший цвет темы меняется только у диаграммы.
    let c = console();
    edit(&c, json!([{ "op": "addChart", "slide": 1, "kind": "column", "categories": ["Q1", "Q2"],
        "series": [{ "name": "А", "values": [1, 2] }, { "name": "Б", "values": [3, 4] }] }]));
    let p = doc(&c);
    let first = p.theme.palette.chart_colors()[0];
    let second = p.theme.palette.chart_colors()[1];
    edit(&c, json!([{ "op": "replaceColor", "from": first.to_hex(), "to": "#00AA00" }]));
    let p = doc(&c);
    assert_eq!(chart_colors(&p)[..2], [col("#00AA00"), second]);
    assert_eq!(p.theme.palette.chart_colors()[0], first);
}

#[test]
fn replace_color_changes_paragraph_border_and_background() {
    // «Заменить цвета» Keynote меняет и «Границы и фон абзаца».
    let c = console();
    edit(
        &c,
        json!([
            { "op": "addText", "slide": 1, "name": "Текст", "text": "Раз\nДва", "ref": "t" },
            { "op": "update", "object": "$t", "style": {
                "paragraphBorder": { "sides": "all", "color": "#FF6600" }, "paragraphBackground": "#FF6600"
            } }
        ]),
    );
    edit(&c, json!([{ "op": "replaceColor", "from": "#FF6600", "to": "#00AA00" }]));
    let p = doc(&c);
    let style = &named(&p, "Текст").text_content().unwrap().paragraph_style;
    assert_eq!(style.border.as_ref().unwrap().stroke.color, col("#00AA00"), "рамка абзаца");
    assert_eq!(style.background, Some(col("#00AA00")), "фон абзаца");
}
