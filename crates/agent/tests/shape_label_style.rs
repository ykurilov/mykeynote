//! Текст фигуры от `addShape` — стиль «Надпись», как у Keynote 14.5 (кадры 05.12: «Вставить › Фигура»,
//! Return, ввод, вкладка «Текст» в пяти темах): без «*», по центру, строки 1, 0 пт до и после абзаца,
//! белый на цветной фигуре; «Средний» 32 пт у тем на Helvetica Neue, у «Классической белой» — обычный,
//! у «Витрины» — полужирный 22 пт. В «Простой черной» фигура белая, текст на ней чёрный.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{Bullet, Color, ResolvedCharStyle, ResolvedParagraphStyle, TextAlign};
use mk_render::FontLibrary;

fn call(c: &Console, tool: &str, args: Value) -> String {
    let out = c.call(&ToolCall::new(tool, args));
    assert!(!out.is_error, "{tool}: {}", out.text());
    out.text()
}

/// Новая колода темы `theme` с фигурой «Абв» от агента: (строка read detail:style, абзац, символы).
fn shape_text(theme: &str) -> (String, ResolvedParagraphStyle, ResolvedCharStyle) {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    call(&c, "new_document", json!({ "theme": theme }));
    call(&c, "edit", json!({ "ops": [{ "op": "addShape", "slide": 1, "shape": "roundedRectangle", "text": "Абв" }] }));
    let out = call(&c, "read", json!({ "detail": "style" }));
    let line = out.lines().find(|l| l.contains("Абв")).unwrap_or_else(|| panic!("{theme}: нет строки с текстом фигуры:\n{out}")).to_string();
    let d = c.workspace().documents().last().unwrap().id.clone();
    let (para, chars) = c
        .workspace()
        .read(&d, |s| {
            let p = s.presentation();
            let t = p.slides[0].objects.iter().find_map(|o| match &o.content {
                mk_model::ObjectContent::Shape(sh) => sh.text.clone(),
                _ => None,
            });
            let t = t.expect("у фигуры нет текста");
            let cascade = mk_model::TextStyleCascade::new(&p.theme, &t);
            let first = &t.body.paragraphs[0];
            (cascade.paragraph_of(first), cascade.text_run_in(&first.style, &first.runs[0]))
        })
        .unwrap();
    (line, para, chars)
}

#[test]
fn agent_shape_text_has_label_style_like_keynote() {
    // (тема, насыщенность, жирный, кегль, цвет текста)
    let white = Color::WHITE;
    let cases = [
        ("white", 500, false, 32.0, white),
        ("black", 500, false, 32.0, Color::BLACK),
        ("classic-white", 400, false, 32.0, white),
        ("dynamic-color", 500, false, 32.0, white),
        ("simple-color", 500, false, 32.0, white),
        ("showcase", 600, true, 22.0, white),
    ];
    for (theme, weight, bold, size, color) in cases {
        let (line, para, chars) = shape_text(theme);
        assert!(line.contains("Надпись") && !line.contains("Надпись*"), "{theme}: стиль «Надпись» без «*»: {line}");
        assert_eq!(para.align, TextAlign::Center, "{theme}: по центру");
        assert_eq!((para.line_spacing, para.space_before, para.space_after), (1.0, 0.0, 0.0), "{theme}: строки 1, 0 пт до и после");
        assert!(matches!(para.bullet, Bullet::None), "{theme}: без пунктов");
        assert_eq!((chars.font_weight, chars.bold, chars.font_size), (weight, bold, size), "{theme}: насыщенность, жирный, кегль");
        assert_eq!(chars.color, color, "{theme}: цвет текста на фигуре");
    }
}
