//! `update` с новым текстом и частичным стилем не сбрасывает остальное
//! оформление: новый текст берёт вид прежнего (как replaceText), а поле
//! стиля объекта меняет только то, что задано.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{CharStyle, Color, Slide, SlideObject};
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

fn edit(c: &Console, ops: Value) {
    call(c, "edit", json!({ "ops": ops }));
}

fn slide(c: &Console) -> Arc<Slide> {
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace().read(&d, |s| s.presentation().slides[0].clone()).unwrap()
}

fn last_object(c: &Console) -> SlideObject {
    slide(c).objects.last().unwrap().clone()
}

/// Итоговый стиль каждого куска: стиль объекта, поверх — свой стиль куска.
fn looks(o: &SlideObject) -> Vec<(String, CharStyle)> {
    let t = o.text_content().unwrap();
    t.body.paragraphs.iter().flat_map(|p| p.runs.iter()).map(|r| (r.text.clone(), t.char_style.merged(&r.style))).collect()
}

fn add_montserrat_title(c: &Console) -> String {
    edit(
        c,
        json!([{ "op": "addText", "slide": 1, "text": [{ "runs": [{ "text": "Секреты", "style": { "font": "Montserrat", "weight": 800, "size": 40 } }] }] }]),
    );
    last_object(c).id.as_str().to_string()
}

#[test]
fn new_text_with_size_only_keeps_the_font() {
    let c = console();
    let id = add_montserrat_title(&c);
    edit(&c, json!([{ "op": "update", "object": id, "slide": 1, "text": "Заработок на играх", "style": { "size": 60 } }]));
    let looks = looks(&last_object(&c));
    assert_eq!(looks.len(), 1);
    let (text, style) = &looks[0];
    assert_eq!(text, "Заработок на играх");
    assert_eq!(style.font_family.as_deref(), Some("Montserrat"), "шрифт куска остался");
    assert_eq!(style.font_weight, Some(800), "насыщенность осталась");
    assert_eq!(style.font_size, Some(60.0), "размер — новый");
}

#[test]
fn new_text_alone_keeps_the_look_of_each_paragraph() {
    let c = console();
    edit(
        &c,
        json!([{ "op": "addText", "slide": 1, "text": [
            { "runs": [{ "text": "Первый", "style": { "font": "Montserrat", "size": 40, "color": "#FF0000" } }], "style": { "align": "center" } },
            { "runs": [{ "text": "Второй", "style": { "font": "Georgia", "size": 20 } }] }
        ] }]),
    );
    let id = last_object(&c).id.as_str().to_string();
    edit(&c, json!([{ "op": "update", "object": id, "slide": 1, "text": "Один\nДва\nТри" }]));
    let o = last_object(&c);
    let looks = looks(&o);
    let fonts: Vec<_> = looks.iter().map(|(t, s)| (t.as_str(), s.font_family.clone().unwrap_or_default(), s.font_size)).collect();
    assert_eq!(fonts, vec![("Один", "Montserrat".into(), Some(40.0)), ("Два", "Georgia".into(), Some(20.0)), ("Три", "Georgia".into(), Some(20.0))]);
    assert_eq!(looks[0].1.color, Some(Color::parse("#FF0000").unwrap()));
    let t = o.text_content().unwrap();
    assert_eq!(t.body.paragraphs[0].style.align, Some(mk_model::TextAlign::Center), "выключка абзаца осталась");
}

#[test]
fn explicit_style_in_new_text_wins() {
    let c = console();
    let id = add_montserrat_title(&c);
    edit(&c, json!([{ "op": "update", "object": id, "slide": 1, "text": [{ "runs": [{ "text": "Другой", "style": { "font": "Georgia" } }] }] }]));
    let (_, style) = &looks(&last_object(&c))[0];
    assert_eq!(style.font_family.as_deref(), Some("Georgia"));
    assert_eq!(style.font_size, Some(40.0), "незаданное — от прежнего текста");
}

#[test]
fn object_style_changes_main_text_and_keeps_accent_runs_but_color_paints_all() {
    let c = console();
    edit(
        &c,
        json!([{ "op": "addText", "slide": 1, "text": [{ "runs": [
            { "text": "Обычный ", "style": { "font": "Montserrat", "size": 30, "color": "#000000" } },
            { "text": "акцент", "style": { "font": "Montserrat", "size": 30, "color": "#FF6600", "bold": true } }
        ] }] }]),
    );
    let id = last_object(&c).id.as_str().to_string();
    edit(&c, json!([{ "op": "update", "object": id, "slide": 1, "style": { "size": 48, "color": "#222222" } }]));
    let looks = looks(&last_object(&c));
    for (text, s) in &looks {
        assert_eq!(s.font_size, Some(48.0), "размер у «{text}»");
        assert_eq!(s.font_family.as_deref(), Some("Montserrat"), "шрифт у «{text}»");
    }
    // Цвет на весь блок, как в Keynote «выделил всё и покрасил»: свои цвета кусков сброшены.
    for (text, s) in &looks {
        assert_eq!(s.color, Some(Color::parse("#222222").unwrap()), "цвет куска «{text}»");
    }
    assert_eq!(looks[1].1.bold, Some(true));
}
