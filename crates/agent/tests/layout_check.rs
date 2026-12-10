//! Пункты по теме и проверка раскладки после правки агента.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::layout_check::{check_all, measure_all};
use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::*;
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

fn presentation(c: &Console) -> Presentation {
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace().read(&d, |s| s.presentation().clone()).unwrap()
}

fn object(c: &Console, name: &str) -> SlideObject {
    let p = presentation(c);
    p.slides.iter().flat_map(|s| s.objects.iter()).find(|o| o.name.as_deref() == Some(name)).cloned().unwrap()
}

fn list_look(p: &Presentation, name: &str) -> ParagraphStyle {
    p.theme.list_style(name).unwrap().style.clone()
}

// ── Значения по умолчанию ──────────────────────────────────────────────

#[test]
fn bullet_in_a_text_box_takes_the_theme_list_style_look() {
    let c = console();
    let out = edit(&c, json!([{ "op": "addText", "slide": 1, "name": "Список", "frame": [200, 200, 900, 300], "text": "Один\nДва", "style": { "bullet": "•" } }]));
    let look = list_look(&presentation(&c), "Пункт");
    let t = object(&c, "Список").text_content().unwrap().clone();
    assert_eq!(t.paragraph_style.text_indent, look.text_indent, "отступ текста как у «Пункт»");
    assert_eq!(t.paragraph_style.bullet_size, look.bullet_size, "размер маркера как у «Пункт»");
    assert_eq!(t.paragraph_style.indent_per_level, look.indent_per_level);
    assert!(!out.contains("check:"), "пункты по теме не предупреждаются: {out}");
}

#[test]
fn numbers_in_a_text_box_take_the_numbered_list_style_look() {
    let c = console();
    edit(&c, json!([{ "op": "addText", "slide": 1, "name": "Номера", "frame": [200, 200, 900, 300], "text": "Один\nДва", "style": { "numberFormat": "1." } }]));
    let look = list_look(&presentation(&c), "С числами");
    let t = object(&c, "Номера").text_content().unwrap().clone();
    assert_eq!(t.paragraph_style.text_indent, look.text_indent);
}

#[test]
fn numbers_the_agent_set_are_kept() {
    let c = console();
    edit(&c, json!([{ "op": "addText", "slide": 1, "name": "Свои", "frame": [200, 200, 900, 300], "text": "Один", "style": { "bullet": "•", "textIndent": 30, "bulletSize": 80 } }]));
    let t = object(&c, "Свои").text_content().unwrap().clone();
    assert_eq!(t.paragraph_style.text_indent, Some(30.0));
    assert_eq!(t.paragraph_style.bullet_size, Some(0.8));
}

#[test]
fn bullet_on_one_paragraph_takes_the_theme_look() {
    let c = console();
    edit(&c, json!([{ "op": "addText", "slide": 1, "name": "Абзац", "frame": [200, 200, 900, 300],
        "text": [{ "text": "Заголовок" }, { "text": "Пункт", "style": { "bullet": "•" } }] }]));
    let look = list_look(&presentation(&c), "Пункт");
    let t = object(&c, "Абзац").text_content().unwrap().clone();
    assert_eq!(t.body.paragraphs[1].style.text_indent, look.text_indent);
    assert_eq!(t.body.paragraphs[0].style.text_indent, None, "абзац без маркера не трогается");
}

#[test]
fn bullet_in_a_shape_takes_the_theme_look() {
    let c = console();
    edit(&c, json!([{ "op": "addShape", "slide": 1, "name": "Фигура", "shape": "rect", "frame": [200, 200, 900, 400], "text": "Один\nДва", "style": { "bullet": "•", "align": "left" } }]));
    let look = list_look(&presentation(&c), "Пункт");
    let t = object(&c, "Фигура").text_content().unwrap().clone();
    assert_eq!(t.paragraph_style.text_indent, look.text_indent);
}

#[test]
fn update_that_turns_bullets_on_takes_the_theme_look() {
    let c = console();
    let out = edit(&c, json!([{ "op": "addText", "slide": 1, "name": "Потом", "frame": [200, 200, 900, 300], "text": "Один\nДва" }]));
    assert!(!out.contains("check:"), "{out}");
    let id = object(&c, "Потом").id.to_string();
    edit(&c, json!([{ "op": "update", "slide": 1, "object": id, "style": { "bullet": "–" } }]));
    let look = list_look(&presentation(&c), "Пункт");
    let t = object(&c, "Потом").text_content().unwrap().clone();
    assert_eq!(t.paragraph_style.text_indent, look.text_indent);
}

#[test]
fn changing_the_bullet_of_a_body_keeps_its_theme_indents() {
    let c = console();
    edit(&c, json!([{ "op": "addSlide", "layout": "title-body", "title": "Тема", "body": "Один\nДва" }]));
    let list = |c: &Console| {
        let p = presentation(c);
        let body = p.slides[1].objects.iter().find(|o| o.placeholder == Some(PlaceholderKind::Body)).unwrap().clone();
        let t = body.text_content().unwrap();
        let cascade = TextStyleCascade::new(&p.theme, t);
        let r = cascade.paragraph_of(&t.body.paragraphs[0]);
        let size = cascade.text_run_in(&t.body.paragraphs[0].style, &t.body.paragraphs[0].runs[0]).font_size;
        let text_indent = r.text_indent.unwrap_or(mk_model::default_text_indent(size));
        (body.id.to_string(), (text_indent, r.bullet_indent, r.bullet_size, r.indent_per_level), r.bullet)
    };
    let (id, before, _) = list(&c);
    let out = edit(&c, json!([{ "op": "update", "slide": 2, "object": id, "style": { "bullet": "–" } }]));
    let (_, after, bullet) = list(&c);
    assert_eq!(bullet, Bullet::Char { char: "–".into() });
    assert_eq!(after, before, "отступы и размер маркера заполнителя — как были у темы");
    assert!(!out.contains("check:"), "{out}");
}

fn themed_console(theme: &str) -> Console {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    call(&c, "new_document", json!({ "theme": theme }));
    c
}

fn body_of(c: &Console, slide: usize) -> SlideObject {
    presentation(c).slides[slide].objects.iter().find(|o| o.placeholder == Some(PlaceholderKind::Body)).unwrap().clone()
}

#[test]
fn bullet_turned_on_in_a_slide_body_takes_the_theme_look() {
    let c = themed_console("white");
    edit(&c, json!([{ "op": "addSlide", "layout": "bullets", "body": "Один\nДва" }]));
    let id = body_of(&c, 1).id.to_string();
    edit(&c, json!([{ "op": "update", "slide": 2, "object": id, "style": { "bullet": "none" } }]));
    let out = edit(&c, json!([{ "op": "update", "slide": 2, "object": id, "style": { "bullet": "•" } }]));
    let p = presentation(&c);
    let ms = measure_all(&p, &FontLibrary::bundled_only());
    let m = ms.iter().find(|m| m.object == id).unwrap();
    for &(_, ratio, gap, _) in &m.markers {
        assert!(ratio >= 0.3 && gap >= 0.3, "маркер по теме: {:?}\n{out}", m.markers);
    }
    assert!(!m.markers.is_empty(), "маркер есть");
    assert!(!out.contains("check:"), "{out}");
}

#[test]
fn agent_numbers_on_a_slide_body_are_checked() {
    let c = themed_console("white");
    edit(&c, json!([{ "op": "addSlide", "layout": "bullets", "body": "Один\nДва" }]));
    let id = body_of(&c, 1).id.to_string();
    let small = edit(&c, json!([{ "op": "update", "slide": 2, "object": id, "style": { "bullet": "•", "bulletSize": 15 } }]));
    assert!(small.contains("bullet is"), "мелкий маркер агента: {small}");
    let c = themed_console("white");
    edit(&c, json!([{ "op": "addSlide", "layout": "bullets", "body": "Один\nДва" }]));
    let id = body_of(&c, 1).id.to_string();
    let flush = edit(&c, json!([{ "op": "update", "slide": 2, "object": id, "style": { "bullet": "•", "textIndent": 1, "bulletIndent": 0 } }]));
    assert!(flush.contains("gap is"), "вплотную по числам агента: {flush}");
}

// ── Предупреждения ─────────────────────────────────────────────────────

#[test]
fn tiny_bullet_is_reported_with_numbers() {
    let c = console();
    let out = edit(&c, json!([{ "op": "addText", "slide": 1, "name": "Мелкий", "frame": [200, 200, 900, 300], "text": "Один\nДва", "style": { "size": 40, "bullet": "•", "bulletSize": 30 } }]));
    println!("{out}");
    assert!(out.contains("check:") && out.contains("bullet is") && out.contains('%'), "{out}");
    assert!(out.contains("\"Мелкий\""), "назван объект: {out}");
}

#[test]
fn bullet_flush_against_text_is_reported() {
    let c = console();
    let out = edit(&c, json!([{ "op": "addText", "slide": 1, "frame": [200, 200, 900, 300], "text": "Один\nДва", "style": { "size": 40, "bullet": "•", "textIndent": 0 } }]));
    println!("{out}");
    assert!(out.contains("gap is"), "{out}");
}

#[test]
fn shape_text_pushed_off_centre_by_insets_is_reported() {
    let c = console();
    let out = edit(&c, json!([{ "op": "addShape", "slide": 1, "shape": "rounded", "frame": [200, 200, 500, 120], "text": "Купить", "style": { "size": 36, "insets": [0, 0, 0, 80] } }]));
    let (left, right) = margins_in(&out, "left", "right");
    assert!(left > right + 60.0, "отступ слева 80 сдвигает текст вправо: {out}");
}

#[test]
fn text_box_on_a_plaque_left_at_the_top_is_reported() {
    let c = console();
    let out = edit(&c, json!([
        { "op": "addShape", "slide": 1, "shape": "rect", "frame": [200, 200, 600, 300] },
        { "op": "addText", "slide": 1, "frame": [200, 200, 600, 300], "text": "Надпись", "style": { "size": 40, "align": "center", "autofit": "none" } }
    ]));
    let (top, bottom) = margins_in(&out, "top", "bottom");
    assert!(bottom > top + 150.0, "текст у верха плашки 300 пт: {out}");
}

// ── Поля текста в плашке ───────────────────────────────────────────────

/// Числа из замечания «top N pt, bottom M pt».
fn margins_in(out: &str, a: &str, b: &str) -> (f64, f64) {
    let num = |key: &str| -> f64 {
        let at = out.find(&format!("{key} ")).unwrap_or_else(|| panic!("нет «{key}»: {out}")) + key.len() + 1;
        out[at..].split_whitespace().next().unwrap().parse().unwrap()
    };
    (num(a), num(b))
}

/// Реальный случай: блок поставлен «на глаз» (y плашки + 60), снизу поле заметно меньше, чем сверху.
#[test]
fn text_box_sitting_low_on_a_card_is_reported_with_both_margins() {
    let c = console();
    let out = edit(&c, json!([
        { "op": "addShape", "slide": 1, "name": "Карточка", "shape": "rounded", "frame": [200, 200, 600, 160] },
        { "op": "addText", "slide": 1, "frame": [230, 260, 540, 100], "text": "Первая строка\nВторая строка", "style": { "size": 32, "autofit": "none" } }
    ]));
    assert!(out.contains("inside the plaque"), "{out}");
    let (top, bottom) = margins_in(&out, "top", "bottom");
    assert!(top > bottom + 20.0, "сверху больше, чем снизу: {out}");
    assert!(out.contains("\"Карточка\""), "названа плашка: {out}");
}

/// Две надписи в карточке — поля считаются для обеих вместе.
#[test]
fn several_text_boxes_on_a_card_are_measured_together() {
    let c = console();
    let out = edit(&c, json!([
        { "op": "addShape", "slide": 1, "shape": "rect", "frame": [200, 200, 500, 300] },
        { "op": "addText", "slide": 1, "frame": [200, 330, 500, 60], "text": "Заголовок", "style": { "size": 36, "align": "center", "autofit": "none" } },
        { "op": "addText", "slide": 1, "frame": [200, 400, 500, 60], "text": "Подпись", "style": { "size": 24, "align": "center", "autofit": "none" } }
    ]));
    assert_eq!(out.matches("inside the plaque").count(), 1, "одно замечание на карточку: {out}");
    let (top, bottom) = margins_in(&out, "top", "bottom");
    assert!(top > bottom + 50.0, "поля всего текста, не одной надписи: {out}");
}

#[test]
fn centred_text_shifted_sideways_on_a_plaque_is_reported() {
    let c = console();
    let out = edit(&c, json!([
        { "op": "addShape", "slide": 1, "shape": "rounded", "frame": [200, 200, 500, 120] },
        { "op": "addText", "slide": 1, "frame": [280, 200, 420, 120], "text": "Купить", "style": { "size": 36, "align": "center", "valign": "middle", "autofit": "none" } }
    ]));
    let (left, right) = margins_in(&out, "left", "right");
    assert!(left > right + 40.0, "{out}");
    assert!(!out.contains("top "), "по высоте ровно: {out}");
}

/// Порог: глазу видно 18/12 пт при кегле 24 и 30/17 при 44 — это замечания; шум замера 1–3 пт — нет.
#[test]
fn uneven_margin_threshold_anchors() {
    use mk_agent::layout_check::{plaque_warnings, PlaqueMargins};
    let says = |top: f64, bottom: f64, size: f64| {
        let mut out = Vec::new();
        plaque_warnings("slide 1 o", &PlaqueMargins { top, bottom, left_right: Some((200.0, 200.0)), side: 200.0, size, own_valign: None }, &mut out);
        !out.is_empty()
    };
    assert!(says(18.0, 12.0, 24.0), "18/12 при 24");
    assert!(says(30.0, 17.0, 44.0), "30/17 при 44");
    assert!(!says(72.0, 70.0, 18.0) && !says(62.0, 65.8, 44.0) && !says(40.0, 37.0, 24.0), "шум замера");
}

/// Большая карточка на полслайда — плашка, а не фон.
#[test]
fn big_half_slide_card_with_uneven_margins_is_reported() {
    let c = console();
    let out = edit(&c, json!([
        { "op": "addShape", "slide": 1, "shape": "rounded", "frame": [100, 90, 900, 900] },
        { "op": "addText", "slide": 1, "frame": [100, 700, 900, 200], "text": "Подпись внизу", "style": { "size": 40, "align": "center", "autofit": "none" } }
    ]));
    let (top, bottom) = margins_in(&out, "top", "bottom");
    assert!(top > bottom + 300.0, "{out}");
}

/// Фон на весь слайд с заголовком — не плашка.
#[test]
fn full_slide_background_is_not_a_plaque() {
    let c = console();
    let out = edit(&c, json!([
        { "op": "addShape", "slide": 1, "shape": "rect", "frame": [0, 0, 1920, 1080] },
        { "op": "addText", "slide": 1, "frame": [160, 100, 1600, 140], "text": "Заголовок", "style": { "size": 60, "align": "center", "autofit": "none" } }
    ]));
    assert!(!out.contains("inside the plaque"), "{out}");
}

/// Карточка выше текста, текст прижат к верху с тем же полем, что и сбоку, — это выбор вёрстки.
#[test]
fn card_with_text_pinned_to_the_top_with_side_padding_is_fine() {
    let c = console();
    let out = edit(&c, json!([
        { "op": "addShape", "slide": 1, "shape": "rounded", "frame": [200, 200, 520, 420] },
        { "op": "addText", "slide": 1, "frame": [236, 228, 448, 60], "text": "Заголовок карточки", "style": { "size": 32, "autofit": "none" } },
        { "op": "addText", "slide": 1, "frame": [236, 300, 448, 120], "text": "Пара строк пояснения\nк заголовку", "style": { "size": 22, "autofit": "none" } }
    ]));
    assert!(!out.contains("check:"), "{out}");
}

/// Кнопка с подписью в верхней половине — поля неровные, хотя сбоку поле большое.
#[test]
fn button_label_stuck_to_the_top_is_reported() {
    let c = console();
    let out = edit(&c, json!([
        { "op": "addShape", "slide": 1, "shape": "rounded", "frame": [200, 200, 500, 140] },
        { "op": "addText", "slide": 1, "frame": [200, 210, 500, 60], "text": "Купить", "style": { "size": 36, "align": "center", "autofit": "none" } }
    ]));
    let (top, bottom) = margins_in(&out, "top", "bottom");
    assert!(bottom > top + 30.0, "{out}");
}

#[test]
fn hidden_lines_in_a_shape_are_reported() {
    let c = console();
    let out = edit(&c, json!([{ "op": "addShape", "slide": 1, "shape": "rect", "frame": [200, 200, 200, 60], "text": "Очень длинный текст, который не влезет в маленькую фигуру ни при каком раскладе", "style": { "size": 30 } }]));
    assert!(out.contains("lines are hidden"), "{out}");
}

#[test]
fn text_past_the_slide_edge_is_reported() {
    let c = console();
    let out = edit(&c, json!([{ "op": "addText", "slide": 1, "frame": [1700, 500, 600, 100], "text": "Уезжает за край", "style": { "size": 60 } }]));
    assert!(out.contains("past the slide edge"), "{out}");
}

#[test]
fn text_running_into_another_text_is_reported_once() {
    let c = console();
    let out = edit(&c, json!([
        { "op": "addText", "slide": 1, "frame": [200, 600, 900, 100], "text": "Первый текст", "style": { "size": 60 } },
        { "op": "addText", "slide": 1, "frame": [230, 620, 900, 100], "text": "Второй текст", "style": { "size": 60 } }
    ]));
    assert_eq!(out.matches("runs into").count(), 1, "{out}");
}

#[test]
fn text_half_over_an_image_like_shape_is_reported() {
    let c = console();
    let out = edit(&c, json!([
        { "op": "addShape", "slide": 1, "shape": "rect", "frame": [800, 300, 400, 400] },
        { "op": "addText", "slide": 1, "frame": [600, 450, 600, 100], "text": "Наезжает на фигуру", "style": { "size": 50 } }
    ]));
    assert!(out.contains("runs into"), "{out}");
}

#[test]
fn edit_that_does_not_touch_a_bad_object_says_nothing_about_it() {
    let c = console();
    let out = edit(&c, json!([{ "op": "addText", "slide": 1, "name": "Плохой", "frame": [1700, 500, 600, 100], "text": "За краем", "style": { "size": 60 } }]));
    assert!(out.contains("check:"), "{out}");
    let out = edit(&c, json!([{ "op": "addText", "slide": 1, "frame": [200, 900, 400, 80], "text": "Подпись", "style": { "size": 24 } }]));
    assert!(!out.contains("check:"), "старый объект не тронут: {out}");
}

// ── Обычные слайды: ноль предупреждений ───────────────────────────────

#[test]
fn ordinary_agent_content_gives_no_warnings() {
    let runs = [18, 24, 32, 44, 64].map(|size| ("white", size)).into_iter().chain(["black", "chalkboard", "kyoto", "paper", "editorial"].map(|t| (t, 32)));
    for (theme, size) in runs {
        let c = themed_console(theme);
        let out = edit(&c, json!([
            { "op": "addText", "slide": 1, "frame": [100, 80, 800, 300], "text": "Один\nДва\n\tТри", "style": { "size": size, "bullet": "•" } },
            { "op": "addText", "slide": 1, "frame": [1000, 80, 800, 300], "text": "Один\nДва", "style": { "size": size, "numberFormat": "1." } },
            { "op": "addText", "slide": 1, "frame": [100, 420, 800, 300], "text": "Один\nДва", "style": { "size": size, "bullet": "–" } },
            { "op": "addText", "slide": 1, "frame": [1000, 420, 800, 300], "text": "Один\nДва", "style": { "size": size, "bullet": "image" } },
            { "op": "addShape", "slide": 1, "shape": "rounded", "frame": [100, 800, 520, 160], "text": "Кнопка", "style": { "size": size } },
            { "op": "addShape", "slide": 1, "shape": "ellipse", "frame": [700, 760, 260, 260], "text": "42", "style": { "size": size } },
            { "op": "addShape", "slide": 1, "shape": "rect", "frame": [1100, 780, 700, 220], "text": "Две строки\nтекста", "style": { "size": size.min(44) } }
        ]));
        // Плашка с одной строкой и карточка с заголовком и текстом — надписями поверх фигуры.
        let plaque = edit(&c, json!([
            { "op": "addSlide", "layout": "blank" },
            { "op": "addShape", "slide": 2, "shape": "rounded", "frame": [100, 100, 700, 160] },
            { "op": "addText", "slide": 2, "frame": [100, 100, 700, 160], "text": "Одна строка", "style": { "size": size.min(44), "align": "center", "valign": "middle", "autofit": "none" } },
            { "op": "addShape", "slide": 2, "shape": "rect", "frame": [1000, 100, 800, 600] },
            { "op": "addText", "slide": 2, "frame": [1040, 140, 720, 120], "text": "Заголовок", "style": { "size": size.min(44) } },
            { "op": "addText", "slide": 2, "frame": [1040, 280, 720, 300], "text": "Текст карточки\nвторая строка", "style": { "size": (size * 2 / 3).max(18) } }
        ]));
        assert!(!plaque.contains("check:"), "{theme} кегль {size}, плашки: {plaque}");
        for m in measure_all(&presentation(&c), &FontLibrary::bundled_only()) {
            if !m.markers.is_empty() || m.plaque.is_some() {
                println!("{theme} кегль {size}: {:?} {:?}", m.markers, m.plaque);
            }
        }
        assert!(!out.contains("check:"), "{theme} кегль {size}: {out}");
    }
}

fn sample_text(t: &mut TextContent, kind: PlaceholderKind) {
    let para = |text: &str, level: u8| {
        let mut p = t.body.paragraphs.first().cloned().unwrap_or_default();
        p.runs = vec![TextRun { text: text.into(), ..p.runs.first().cloned().unwrap_or_default() }];
        p.level = level;
        p
    };
    let paragraphs = match kind {
        PlaceholderKind::Title => vec![para("Итоги квартала", 0)],
        PlaceholderKind::Subtitle => vec![para("Отчёт отдела продаж", 0)],
        PlaceholderKind::Body => vec![para("Выручка выросла на 12 %", 0), para("Новые клиенты", 0), para("Из рекомендаций", 1), para("Планы", 0)],
        _ => return,
    };
    t.body.paragraphs = paragraphs;
}

#[test]
fn builtin_themes_and_layouts_give_no_warnings() {
    let fonts = FontLibrary::bundled_only();
    let mut warnings = Vec::new();
    let (mut min_ratio, mut min_gap) = (f64::MAX, f64::MAX);
    let mut max_centre: f64 = 0.0;
    for theme in mk_themes::builtin_themes() {
        let mut p = mk_themes::new_presentation(theme.clone());
        p.slides.clear();
        for layout in &theme.layouts {
            let mut slide = Slide::from_layout(layout);
            for o in &mut slide.objects {
                let kind = o.placeholder;
                if let (Some(kind), Some(t)) = (kind, o.text_content_mut()) {
                    sample_text(t, kind);
                }
            }
            p.slides.push(Arc::new(slide));
        }
        for m in measure_all(&p, &fonts) {
            for &(_, ratio, gap, _) in &m.markers {
                min_ratio = min_ratio.min(ratio);
                min_gap = min_gap.min(gap);
            }
            if let Some(pm) = &m.plaque {
                max_centre = max_centre.max((pm.top - pm.bottom).abs()).max(pm.left_right.map_or(0.0, |(l, r)| (l - r).abs()));
            }
        }
        let layouts: Vec<String> = theme.layouts.iter().map(|l| l.name.clone()).collect();
        warnings.extend(check_all(&p, &fonts).into_iter().map(|w| {
            let n: usize = w.split_whitespace().nth(1).and_then(|n| n.parse().ok()).unwrap_or(1);
            format!("{} / {}: {w}", theme.name, layouts[n - 1])
        }));
    }
    println!("темы: маркер/прописные ≥ {min_ratio:.3}, просвет ≥ {min_gap:.3} em, разница полей плашки ≤ {max_centre:.1} пт");
    assert!(warnings.is_empty(), "{} предупреждений:\n{}", warnings.len(), warnings.join("\n"));
}

#[test]
fn imported_pptx_decks_give_no_warnings() {
    let fonts = FontLibrary::bundled_only();
    for name in ["libreoffice-resave.pptx", "python-pptx.pptx"] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../interop/tests/fixtures").join(name);
        let (doc, _) = mk_interop::import_pptx(&std::fs::read(path).unwrap()).unwrap();
        let plaques = measure_all(&doc.presentation, &fonts).iter().filter(|m| m.plaque.is_some()).count();
        let warnings = check_all(&doc.presentation, &fonts);
        println!("{name}: плашек с текстом {plaques}, замечаний {}", warnings.len());
        assert!(warnings.is_empty(), "{name}: {warnings:#?}");
    }
}

/// Тело слайда в каждой теме: агент меняет, выключает и снова включает маркеры — без своих чисел.
#[test]
fn slide_body_lists_in_every_theme_give_no_warnings() {
    let mut bad = Vec::new();
    for theme in mk_themes::builtin_themes() {
        let c = themed_console(theme.id.as_str());
        edit(&c, json!([{ "op": "addSlide", "layout": "title-body", "title": "Итоги", "body": "Выручка выросла\nНовые клиенты\nПланы" }]));
        let id = body_of(&c, 1).id.to_string();
        for style in [json!({ "bullet": "–" }), json!({ "numberFormat": "1." }), json!({ "bullet": "none" }), json!({ "bullet": "•" }), json!({ "bullet": "image" })] {
            let out = edit(&c, json!([{ "op": "update", "slide": 2, "object": id, "style": style }]));
            if out.contains("check:") {
                bad.push(format!("{} {style}: {out}", theme.id.as_str()));
            }
        }
    }
    assert!(bad.is_empty(), "{} ложных:\n{}", bad.len(), bad.join("\n"));
}
