//! «Вставить › Разрыв строки»: перенос внутри абзаца, а не новый абзац.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::ObjectContent;
use mk_render::FontLibrary;

fn call(c: &Console, tool: &str, args: Value) -> String {
    let out = c.call(&ToolCall::new(tool, args));
    assert!(!out.is_error, "{tool} вернул ошибку: {}", out.text());
    out.text()
}

#[test]
fn newline_inside_paragraph_array_is_a_line_break() {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    call(&c, "new_document", json!({}));
    call(
        &c,
        "edit",
        json!({ "ops": [{ "op": "addText", "slide": 1, "name": "Адрес", "frame": [100, 100, 600, 200],
                          "text": [{ "text": "Улица\nДом" }, { "text": "Город" }] }] }),
    );
    let d = c.workspace().documents().last().unwrap().id.clone();
    let s = c.workspace().read(&d, |s| s.presentation().slides[0].clone()).unwrap();
    let o = s.objects.iter().find(|o| o.name.as_deref() == Some("Адрес")).unwrap();
    let ObjectContent::Text(t) = &o.content else { panic!() };
    let paragraphs: Vec<String> = t.text.body.paragraphs.iter().map(|p| p.runs.iter().map(|r| r.text.as_str()).collect()).collect();
    assert_eq!(paragraphs, ["Улица\nДом", "Город"]);
}
