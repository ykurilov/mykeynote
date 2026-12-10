//! Высота текста после раскладки: read показывает число строк и низ последней
//! строки на слайде, fitHeight подгоняет высоту рамки под текст с отступом.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{ObjectContent, SlideObject};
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

fn object(c: &Console, name: &str) -> SlideObject {
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace().read(&d, |s| s.presentation().slides[0].objects.iter().find(|o| o.name.as_deref() == Some(name)).unwrap().clone()).unwrap()
}

/// Строка объекта в read и числа после «text N lines, bottom Y».
fn text_info(c: &Console, name: &str) -> (String, u32, f64) {
    let out = call(c, "read", json!({ "slides": [1] }));
    let line = out.lines().find(|l| l.contains(&format!("name \"{name}\""))).unwrap_or_else(|| panic!("{out}")).to_string();
    let rest = &line[line.rfind(" text ").unwrap_or_else(|| panic!("нет высоты текста: {line}")) + 6..];
    let mut words = rest.split([' ', ',']).filter(|w| !w.is_empty());
    let lines: u32 = words.next().unwrap().parse().unwrap();
    assert_eq!(words.next(), Some("lines"), "{line}");
    assert_eq!(words.next(), Some("bottom"), "{line}");
    let bottom: f64 = words.next().unwrap().parse().unwrap();
    (line, lines, bottom)
}

const THREE: &str = "Первая строка\nВторая строка\nТретья строка";

#[test]
fn read_shows_lines_and_bottom_of_the_text() {
    let c = console();
    edit(&c, json!([{ "op": "addText", "slide": 1, "name": "Блок", "text": THREE, "frame": [100, 100, 800, 600], "style": { "size": 30 } }]));
    let (line, lines, bottom) = text_info(&c, "Блок");
    assert_eq!(lines, 3, "{line}");
    assert!(bottom > 100.0 + 3.0 * 30.0 && bottom < 100.0 + 3.0 * 30.0 * 1.6 + 40.0, "низ трёх строк по 30 pt от верха рамки: {line}");
    assert!(!line.contains("overflow"), "{line}");
}

#[test]
fn read_says_when_text_does_not_fit() {
    let c = console();
    edit(&c, json!([{ "op": "addText", "slide": 1, "name": "Тесно", "text": THREE, "frame": [100, 100, 800, 40], "style": { "size": 30 } }]));
    let (line, _, bottom) = text_info(&c, "Тесно");
    assert!(line.contains("overflows"), "{line}");
    assert!(bottom > 140.0, "низ ниже рамки: {line}");
}

#[test]
fn read_says_which_shape_lines_are_hidden_like_keynote() {
    // Как у Keynote 14.5 (замер 05.12): в фигуре видны только целые строки, что влезли,
    // остальные скрыты (на слайде под рамкой значок «+»). Агент видит и это, и сколько не влезло.
    let c = console();
    edit(&c, json!([{ "op": "addShape", "slide": 1, "name": "Плашка", "shape": "rectangle", "frame": [100, 100, 600, 100], "text": THREE, "style": { "size": 30 } }]));
    let (line, lines, bottom) = text_info(&c, "Плашка");
    assert_eq!(lines, 2, "видны две строки: {line}");
    assert!(bottom <= 200.0, "видимые строки в рамке: {line}");
    assert!(line.contains("overflows"), "{line}");
    assert!(line.contains("hidden"), "{line}");
}

#[test]
fn fit_height_sets_frame_to_text_with_padding() {
    let c = console();
    edit(
        &c,
        json!([
            { "op": "addText", "slide": 1, "name": "Текст", "text": THREE, "frame": [100, 100, 800, 40], "style": { "size": 30 } },
            { "op": "addShape", "slide": 1, "name": "Плашка", "shape": "rectangle", "frame": [100, 400, 600, 500], "text": THREE }
        ]),
    );
    let ids: Vec<String> = ["Текст", "Плашка"].iter().map(|n| object(&c, n).id.as_str().to_string()).collect();
    edit(&c, json!([{ "op": "fitHeight", "slide": 1, "objects": ids, "padding": 12 }]));
    for name in ["Текст", "Плашка"] {
        let o = object(&c, name);
        let t = o.text_content().unwrap();
        assert_eq!((t.insets.top, t.insets.bottom), (12.0, 12.0), "отступ сверху и снизу у «{name}»");
        let (line, lines, bottom) = text_info(&c, name);
        assert_eq!(lines, 3, "{line}");
        assert!(!line.contains("overflow"), "{line}");
        assert!((o.frame.y + o.frame.height - 12.0 - bottom).abs() < 0.6, "низ текста на отступ выше низа рамки: {line}");
    }
    assert_eq!(object(&c, "Текст").frame.y, 100.0, "верх рамки на месте");
    assert!(matches!(object(&c, "Плашка").content, ObjectContent::Shape(_)));
}

#[test]
fn fit_height_without_padding_keeps_insets() {
    let c = console();
    edit(&c, json!([{ "op": "addText", "slide": 1, "name": "Текст", "text": THREE, "frame": [100, 100, 800, 500] }]));
    let before = object(&c, "Текст").text_content().unwrap().insets.clone();
    let id = object(&c, "Текст").id.as_str().to_string();
    edit(&c, json!([{ "op": "fitHeight", "slide": 1, "object": id }]));
    let o = object(&c, "Текст");
    assert_eq!(o.text_content().unwrap().insets, before);
    assert!(o.frame.height < 500.0, "рамка ужалась под текст: {}", o.frame.height);
}

fn deep(objects: &[SlideObject], name: &str) -> Option<SlideObject> {
    objects.iter().find_map(|o| match &o.content {
        _ if o.name.as_deref() == Some(name) => Some(o.clone()),
        ObjectContent::Group(g) => deep(&g.objects, name),
        _ => None,
    })
}

#[test]
fn fit_height_works_inside_a_group() {
    let c = console();
    edit(
        &c,
        json!([
            { "op": "addText", "slide": 1, "name": "Верх", "text": THREE, "frame": [100, 100, 800, 600], "style": { "size": 30 } },
            { "op": "addText", "slide": 1, "name": "Низ", "text": "Подпись", "frame": [100, 800, 800, 100] }
        ]),
    );
    let ids: Vec<String> = ["Верх", "Низ"].iter().map(|n| object(&c, n).id.as_str().to_string()).collect();
    edit(&c, json!([{ "op": "group", "objects": ids.clone() }]));
    edit(&c, json!([{ "op": "fitHeight", "slide": 1, "object": ids[0], "padding": 10 }]));
    let d = c.workspace().documents().last().unwrap().id.clone();
    let objects = c.workspace().read(&d, |s| s.presentation().slides[0].objects.clone()).unwrap();
    let member = deep(&objects, "Верх").expect("текст остался в группе");
    assert!(objects.iter().all(|o| o.name.as_deref() != Some("Верх")), "текст не вынут из группы");
    assert_eq!(member.frame.y, 100.0, "верх на месте");
    assert!(member.frame.height < 600.0, "рамка ужалась: {}", member.frame.height);
    let (line, lines, bottom) = text_info(&c, "Верх");
    assert_eq!(lines, 3, "{line}");
    assert!((member.frame.y + member.frame.height - 10.0 - bottom).abs() < 0.6, "{line}");
    let group = objects.iter().find(|o| matches!(o.content, ObjectContent::Group(_))).unwrap();
    assert_eq!((group.frame.y, group.frame.y + group.frame.height), (100.0, 900.0), "рамка группы — по членам");
}

#[test]
fn fit_height_max_makes_a_row_as_tall_as_the_tallest_text() {
    let c = console();
    edit(
        &c,
        json!([
            { "op": "addShape", "slide": 1, "name": "Одна", "shape": "rectangle", "frame": [100, 300, 400, 50], "text": "Одна строка" },
            { "op": "addShape", "slide": 1, "name": "Три", "shape": "rectangle", "frame": [600, 320, 400, 50], "text": THREE },
            { "op": "addShape", "slide": 1, "name": "Две", "shape": "rectangle", "frame": [1100, 300, 400, 900], "text": "Первая\nВторая" }
        ]),
    );
    let names = ["Одна", "Три", "Две"];
    let ids: Vec<String> = names.iter().map(|n| object(&c, n).id.as_str().to_string()).collect();
    // Сначала самая высокая — отдельно, для сравнения.
    edit(&c, json!([{ "op": "fitHeight", "slide": 1, "object": ids[1], "padding": 16 }]));
    let tallest = object(&c, "Три").frame.height;
    edit(&c, json!([{ "op": "fitHeight", "slide": 1, "objects": ids, "padding": 16, "mode": "max" }]));
    for (name, top) in names.iter().zip([300.0, 320.0, 300.0]) {
        let o = object(&c, name);
        assert!((o.frame.height - tallest).abs() < 0.01, "«{name}» высотой с самую высокую: {} против {tallest}", o.frame.height);
        assert_eq!(o.frame.y, top, "верх «{name}» на месте");
        let t = o.text_content().unwrap();
        assert_eq!((t.insets.top, t.insets.bottom), (16.0, 16.0), "одинаковый отступ у «{name}»");
    }
    let out = c.call(&ToolCall::new("edit", json!({ "ops": [{ "op": "fitHeight", "slide": 1, "objects": [ids[0].clone()], "mode": "min" }] })));
    assert!(out.is_error && out.text().contains("mode"), "{}", out.text());
}

#[test]
fn fit_height_max_works_inside_a_group_and_per_slide() {
    let c = console();
    edit(
        &c,
        json!([
            { "op": "addShape", "slide": 1, "name": "Г1", "shape": "rectangle", "frame": [100, 300, 400, 50], "text": "Одна" },
            { "op": "addShape", "slide": 1, "name": "Г2", "shape": "rectangle", "frame": [600, 300, 400, 50], "text": THREE },
            { "op": "addSlide" },
        ]),
    );
    let ids: Vec<String> = ["Г1", "Г2"].iter().map(|n| object(&c, n).id.as_str().to_string()).collect();
    edit(&c, json!([{ "op": "group", "objects": ids.clone() }]));
    edit(&c, json!([{ "op": "addShape", "slide": 2, "name": "Другой", "shape": "rectangle", "frame": [100, 300, 400, 50], "text": "Одна" }]));
    let d = c.workspace().documents().last().unwrap().id.clone();
    let other = c.workspace().read(&d, |s| s.presentation().slides[1].objects.iter().find(|o| o.name.as_deref() == Some("Другой")).unwrap().id.as_str().to_string()).unwrap();
    edit(&c, json!([{ "op": "fitHeight", "objects": [ids[0].clone(), ids[1].clone(), other.clone()], "padding": 8, "mode": "max" }]));
    let (slides, second) = c.workspace().read(&d, |s| (s.presentation().slides[0].objects.clone(), s.presentation().slides[1].objects.clone())).unwrap();
    let (a, b) = (deep(&slides, "Г1").unwrap(), deep(&slides, "Г2").unwrap());
    assert!((a.frame.height - b.frame.height).abs() < 0.01, "в группе обе по самой высокой: {} и {}", a.frame.height, b.frame.height);
    let lone = deep(&second, "Другой").unwrap();
    assert!(lone.frame.height < b.frame.height - 20.0, "на другом слайде — свой максимум: {} против {}", lone.frame.height, b.frame.height);
}

#[test]
fn growing_box_takes_height_of_new_style() {
    let c = console();
    edit(&c, json!([{ "op": "addText", "slide": 1, "name": "Растёт", "text": "Раз\nДва", "frame": [100, 100, 400], "style": { "size": 40, "autofit": "grow" } }]));
    let before = object(&c, "Растёт").frame.height;
    edit(&c, json!([{ "op": "update", "object": "Растёт", "style": { "spaceBefore": 60 } }]));
    let after = object(&c, "Растёт").frame.height;
    assert!((after - before - 60.0).abs() < 1.0, "высота {before} → {after}: должна вырасти на «Перед абзацем» второго абзаца");
    edit(&c, json!([{ "op": "update", "object": "Растёт", "text": "Раз" }]));
    assert!(object(&c, "Растёт").frame.height < before, "один абзац — ниже двух");
}

fn text_of(o: &SlideObject) -> &mk_model::TextContent {
    match &o.content {
        ObjectContent::Text(t) => &t.text,
        _ => panic!("не текст"),
    }
}

#[test]
fn auto_width_box_hugs_its_text_and_frame_edit_clears_it() {
    let c = console();
    edit(&c, json!([{ "op": "addText", "slide": 1, "name": "Узкий", "text": "Раз", "frame": [100, 100, 600], "style": { "size": 40, "autofit": "grow", "autoWidth": true } }]));
    let id = object(&c, "Узкий").id.as_str().to_string();
    edit(&c, json!([{ "op": "update", "slide": 1, "object": id, "text": "Раз\nДва" }]));
    let o = object(&c, "Узкий");
    assert_eq!(text_of(&o).auto_width, Some(true));
    assert!(o.frame.width < 200.0, "рамка облегает «Раз/Два»: {}", o.frame.width);
    assert_eq!(o.frame.x, 100.0, "левый край на месте");
    edit(&c, json!([{ "op": "update", "slide": 1, "object": id, "text": "Раз\nДва три четыре пять" }]));
    let wider = object(&c, "Узкий").frame.width;
    assert!(wider > o.frame.width + 100.0, "длинная строка расширяет рамку: {wider}");
    edit(&c, json!([{ "op": "update", "slide": 1, "object": id, "frame": [100, 100, 500] }]));
    assert_eq!(text_of(&object(&c, "Узкий")).auto_width, None, "заданная ширина снимает «ширину по тексту»");
    edit(&c, json!([{ "op": "update", "slide": 1, "object": id, "text": "Раз" }]));
    assert_eq!(object(&c, "Узкий").frame.width, 500.0, "дальше ширина не следует за текстом");
}

#[test]
fn middle_box_grows_from_its_centre() {
    let c = console();
    edit(&c, json!([{ "op": "addText", "slide": 1, "name": "Центр", "text": "Раз", "frame": [100, 400, 600], "style": { "size": 40, "autofit": "grow", "valign": "middle" } }]));
    let before = object(&c, "Центр").frame;
    let id = object(&c, "Центр").id.as_str().to_string();
    edit(&c, json!([{ "op": "update", "slide": 1, "object": id, "text": "Раз\nДва\nТри" }]));
    let after = object(&c, "Центр").frame;
    assert!(after.height > before.height + 40.0, "{} → {}", before.height, after.height);
    assert!((after.y + after.height / 2.0 - before.y - before.height / 2.0).abs() < 0.01, "центр на месте, как у Keynote");
}

#[test]
fn auto_width_search_ends_near_a_fractional_slide_edge() {
    let c = console();
    // Рамка с дробным x, строка почти во всё место до края слайда (1920).
    edit(&c, json!([{ "op": "addText", "slide": 1, "name": "Край", "text": "Раз", "frame": [1700.5, 100, 200], "style": { "size": 40, "autofit": "grow", "autoWidth": true } }]));
    let id = object(&c, "Край").id.as_str().to_string();
    for text in ["Раз два", "Раз два т", "Раз два три", "Раз два три четыре"] {
        edit(&c, json!([{ "op": "update", "slide": 1, "object": id, "text": text }]));
        let f = object(&c, "Край").frame;
        assert!(f.x + f.width <= 1920.0 + 0.01, "{text}: {} + {}", f.x, f.width);
    }
}
