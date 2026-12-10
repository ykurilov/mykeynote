//! «*» у стиля абзаца заполнителя считается от образца макета, как у Keynote 14.5 (титул «Простой белой», 05.12):
//! шрифт и абзац, скопированные из образца, — не правка; своя правка поверх образца — правка.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::PlaceholderKind;
use mk_render::FontLibrary;

fn call(c: &Console, tool: &str, args: Value) -> String {
    let out = c.call(&ToolCall::new(tool, args));
    assert!(!out.is_error, "{tool}: {}", out.text());
    out.text()
}

#[test]
fn placeholder_from_layout_has_no_asterisk_until_own_edit() {
    for theme in mk_themes::builtin_themes() {
        let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
        call(&c, "new_document", json!({ "theme": theme.id.0 }));
        call(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 1, "title": "Совы", "subtitle": "Ночные охотники" }] }));
        let out = call(&c, "read", json!({ "detail": "style" }));
        let starred: Vec<&str> = out.lines().filter(|l| l.contains("paragraphStyle") && l.contains("\"*")).collect();
        assert!(starred.is_empty(), "{}: вид образца макета — не правка: {starred:?}", theme.id.0);

        let d = c.workspace().documents().last().unwrap().id.clone();
        let title = c.workspace().read(&d, |s| s.presentation().slides[0].objects.iter().find(|o| o.placeholder == Some(PlaceholderKind::Title)).map(|o| o.id.0.clone())).unwrap();
        let title = title.unwrap_or_else(|| panic!("{}: на первом слайде новой колоды нет заголовка", theme.id.0));
        call(&c, "edit", json!({ "ops": [{ "op": "update", "object": title, "style": { "color": "#da3b26" } }] }));
        let out = call(&c, "read", json!({ "detail": "style" }));
        let line = out.lines().find(|l| l.contains("Совы")).unwrap();
        assert!(line.contains("\"*"), "{}: свой цвет поверх образца — «*»: {line}", theme.id.0);
    }
}

/// Keynote 14.5 (кадр 05.12, «Простая белая»): у нового заголовка в «Пунктах и списках» — «Нет» без «*».
#[test]
fn placeholder_from_layout_shows_list_style_none_without_asterisk() {
    for theme in mk_themes::builtin_themes() {
        let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
        call(&c, "new_document", json!({ "theme": theme.id.0 }));
        call(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 1, "title": "Совы", "subtitle": "Ночные охотники" }] }));
        let d = c.workspace().documents().last().unwrap().id.clone();
        let shown = c
            .workspace()
            .read(&d, |s| {
                let p = s.presentation();
                p.slides[0]
                    .objects
                    .iter()
                    .filter(|o| o.placeholder.is_some())
                    .filter_map(|o| o.text_content())
                    .map(|t| {
                        let cascade = mk_model::TextStyleCascade::new(&p.theme, t);
                        let first = t.body.paragraphs.first().map(|q| q.style.clone()).unwrap_or_default();
                        let ps = cascade.paragraph(&first);
                        let named = cascade.paragraph_partial(&first).list_style;
                        let s = p.theme.list_style_shown(named.as_deref(), &ps).map(|s| (s.name, s.modified));
                        (s, format!("bullet {:?} indent {:?} text {:?}", ps.bullet, ps.bullet_indent, ps.text_indent))
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap();
        for (s, why) in shown {
            assert_eq!(s, Some(("Нет".to_string(), false)), "{}: {why}", theme.id.0);
        }
    }
}
