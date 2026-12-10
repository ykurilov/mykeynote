//! Операции агента для сборки/разборки «Прорисовка линии» (`lineDraw`, Keynote 14.5).
use std::sync::Arc;

use serde_json::json;

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_render::FontLibrary;

#[test]
fn agent_sets_line_draw_with_options_and_validates_target() {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    c.call(&ToolCall::new("new_document", json!({})));

    let res = c.call(&ToolCall::new(
        "edit",
        json!({ "ops": [
            { "op": "addShape", "slide": 1, "shape": { "type": "line", "endHead": "openArrow" }, "frame": [100, 200, 500, 20], "ref": "ln" },
            { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [100, 400, 300, 200], "ref": "sh" },
            { "op": "addText", "slide": 1, "text": "Текст", "frame": [100, 700, 300, 80], "ref": "tx" },
            { "op": "setBuilds", "slide": 1, "builds": [
                { "object": "$ln", "effect": "lineDraw", "direction": "startToEnd", "includeEndpoints": true, "ease": "inOut" },
                { "object": "$ln", "phase": "out", "effect": "lineDraw", "direction": "fromCenter", "includeEndpoints": false, "ease": "out" },
                { "object": "$sh", "effect": "lineDraw", "direction": "clockwise", "ease": "in" },
                { "object": "$sh", "phase": "out", "effect": "lineDraw", "direction": "counterClockwise", "ease": "none" }
            ]}
        ]}),
    ));
    assert!(!res.is_error, "ошибка установки lineDraw: {}", res.text());

    // Проверяем, что read описывает сборки с параметрами lineDraw, а full JSON хранит 2000ms.
    let info = c.call(&ToolCall::new("read", json!({ "slides": [1] })));
    assert!(!info.is_error, "{}", info.text());
    let text = info.text();
    assert!(text.contains("lineDraw startToEnd"), "read должен показать lineDraw startToEnd: {text}");
    assert!(text.contains("fromCenter noEndpoints ease:out"), "read должен показать noEndpoints при includeEndpoints=false: {text}");
    assert!(text.contains("clockwise ease:in"), "read должен показать clockwise ease:in: {text}");
    assert!(text.contains("counterClockwise ease:none"), "read должен показать counterClockwise ease:none: {text}");

    let full = c.call(&ToolCall::new("read", json!({ "slides": [1], "detail": "full" })));
    assert!(!full.is_error, "{}", full.text());
    assert!(full.text().contains("\"durationMs\":2000") || full.text().contains("\"durationMs\": 2000"), "длительность по умолчанию должна быть 2000ms: {}", full.text());

    // На надписи lineDraw должен вернуть ошибку.
    let bad_target = c.call(&ToolCall::new(
        "edit",
        json!({ "ops": [
            { "op": "addText", "slide": 1, "text": "Ещё текст", "frame": [100, 800, 300, 80], "ref": "tx2" },
            { "op": "setBuilds", "slide": 1, "builds": [
                { "object": "$tx2", "effect": "lineDraw" }
            ]}
        ]}),
    ));
    assert!(bad_target.is_error, "lineDraw на тексте должен дать ошибку: {}", bad_target.text());

    // includeEndpoints на другом эффекте — ошибка.
    let bad_opt = c.call(&ToolCall::new(
        "edit",
        json!({ "ops": [
            { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [500, 400, 200, 100], "ref": "sh2" },
            { "op": "setBuilds", "slide": 1, "builds": [
                { "object": "$sh2", "effect": "dissolve", "includeEndpoints": false }
            ]}
        ]}),
    ));
    assert!(bad_opt.is_error, "includeEndpoints на dissolve должен дать ошибку: {}", bad_opt.text());
    assert!(bad_opt.text().contains("includeEndpoints"), "{}", bad_opt.text());
}
