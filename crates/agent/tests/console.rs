//! Пульт без окна: инструменты против ядра.
use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use mk_agent::{tool_specs, Console, Content, ToolCall};
use mk_core::{Origin, Workspace, WorkspaceEvent};
use mk_model::{BuildDelivery, ObjectContent, ObjectLink, ParagraphRange, PlaceholderKind, TextAnimation, TextUnit, TitlePosition};
use mk_render::FontLibrary;

fn console() -> Console {
    Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()))
}

fn call(c: &Console, tool: &str, args: Value) -> String {
    let out = c.call(&ToolCall::new(tool, args));
    assert!(!out.is_error, "{tool} вернул ошибку: {}", out.text());
    out.text()
}

fn call_err(c: &Console, tool: &str, args: Value) -> String {
    let out = c.call(&ToolCall::new(tool, args));
    assert!(out.is_error, "{tool} должен был вернуть ошибку, а вернул: {}", out.text());
    out.text()
}

/// Новый документ; возвращает его id.
fn new_doc(c: &Console) -> mk_core::DocId {
    call(c, "new_document", json!({}));
    c.workspace().documents().last().unwrap().id.clone()
}

fn slides(c: &Console, doc: &mk_core::DocId) -> Vec<Arc<mk_model::Slide>> {
    c.workspace().read(doc, |s| s.presentation().slides.clone()).unwrap()
}

fn write_png(path: &Path, w: u32, h: u32) {
    let img = image::RgbaImage::from_pixel(w, h, image::Rgba([200, 30, 30, 255]));
    img.save(path).unwrap();
}

#[test]
fn tool_specs_are_unique_short_and_have_object_schemas() {
    let specs = tool_specs();
    let mut names: Vec<_> = specs.iter().map(|s| s.name).collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), specs.len(), "имена инструментов повторяются");
    for name in ["list_documents", "open_document", "new_document", "save_document", "close_document", "set_password", "move_document", "duplicate_document", "list_versions", "restore_version", "read", "edit", "undo", "redo", "history", "snapshot", "export"] {
        assert!(specs.iter().any(|s| s.name == name), "нет инструмента {name}");
    }
    for s in &specs {
        assert_eq!(s.input_schema["type"], "object", "{}", s.name);
        // Описания попадают в контекст агента: коротко. У edit — справочник операций.
        let limit = if s.name == "edit" { 3000 } else { 400 };
        assert!(s.description.len() < limit, "слишком длинное описание {}: {}", s.name, s.description.len());
    }
}

#[test]
fn new_document_appears_in_list() {
    let c = console();
    call(&c, "new_document", json!({ "title": "Квартальный отчёт", "theme": "black" }));
    let list = call(&c, "list_documents", json!({}));
    assert!(list.contains("Квартальный отчёт"), "{list}");
    let doc = &c.workspace().documents()[0];
    let theme = c.workspace().read(&doc.id, |s| s.presentation().theme.id.0.clone()).unwrap();
    assert_eq!(theme, "black");
}

#[test]
fn edit_batch_is_one_undo_step_and_marked_as_agent() {
    let c = console();
    let doc = new_doc(&c);
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = events.clone();
    c.workspace().subscribe(move |e| sink.lock().unwrap().push(e.clone()));

    call(
        &c,
        "edit",
        json!({ "ops": [
            { "op": "addSlide", "layout": "title-body", "title": "План", "body": "Первое\nВторое" },
            { "op": "addSlide", "layout": "title-only", "title": "Итоги" },
            { "op": "addSlide", "layout": "blank" }
        ]}),
    );
    assert_eq!(slides(&c, &doc).len(), 4);
    let changes: Vec<_> = events
        .lock()
        .unwrap()
        .iter()
        .filter_map(|e| match e {
            WorkspaceEvent::DocumentChanged(ch) => Some(ch.origin),
            _ => None,
        })
        .collect();
    assert_eq!(changes, vec![Origin::Agent], "одна правка от агента");

    call(&c, "undo", json!({}));
    assert_eq!(slides(&c, &doc).len(), 1, "отмена откатывает весь пакет");
    call(&c, "redo", json!({}));
    assert_eq!(slides(&c, &doc).len(), 4);
}

#[test]
fn history_lists_steps_with_edit_menu_titles() {
    let c = console();
    new_doc(&c);
    assert_eq!(call(&c, "history", json!({})), "undo: none\nredo: none");
    call(&c, "edit", json!({ "label": "Слайд с планом", "ops": [{ "op": "addSlide", "layout": "title-only", "title": "План" }] }));
    call(&c, "edit", json!({ "ops": [{ "op": "addSlide", "layout": "blank" }] }));
    let undo = call(&c, "undo", json!({}));
    assert!(undo.ends_with("; next: Отменить слайд с планом"), "{undo}");
    assert_eq!(call(&c, "history", json!({})), "undo 1 step(s), newest first:\n  Отменить слайд с планом\nredo 1 step(s), newest first:\n  Повторить правку агента");
    call(&c, "edit", json!({ "ops": [{ "op": "addSlide", "layout": "blank" }] }));
    let limited = call(&c, "history", json!({ "limit": 1 }));
    assert_eq!(limited, "undo 2 step(s), newest first:\n  Отменить правку агента\n  … 1 more\nredo: none");
}

#[test]
fn add_slide_keeps_unfilled_placeholders_like_keynote() {
    // Как новый слайд Keynote: все заполнители макета на месте, незаполненные пусты
    // (в редакторе видна подсказка, в показе и экспорте их не видно).
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [{ "op": "addSlide", "layout": "title-body", "title": "Только заголовок" }] }));
    let s = slides(&c, &doc)[1].clone();
    let kinds: Vec<_> = s.objects.iter().map(|o| o.placeholder).collect();
    assert_eq!(kinds, vec![Some(PlaceholderKind::Title), Some(PlaceholderKind::Subtitle), Some(PlaceholderKind::Body)]);
    assert_eq!(s.objects[0].text_content().unwrap().body.text(), "Только заголовок");
    assert!(s.objects[1].is_empty_placeholder() && s.objects[2].is_empty_placeholder(), "незаполненные пусты");
}

#[test]
fn add_slide_false_turns_placeholder_off() {
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [{ "op": "addSlide", "layout": "title-body", "title": "Заголовок", "subtitle": false, "body": false }] }));
    let s = slides(&c, &doc)[1].clone();
    let kinds: Vec<_> = s.objects.iter().map(|o| o.placeholder).collect();
    assert_eq!(kinds, vec![Some(PlaceholderKind::Title)], "«false» выключает заполнитель, как галочка «Оформления»");
}

#[test]
fn failed_op_leaves_document_unchanged_and_explains() {
    let c = console();
    let doc = new_doc(&c);
    let msg = call_err(
        &c,
        "edit",
        json!({ "ops": [
            { "op": "addSlide", "title": "Новый" },
            { "op": "update", "object": "o_missing", "text": "x" }
        ]}),
    );
    assert!(msg.contains("ops[1]"), "указан номер операции: {msg}");
    assert!(msg.contains("o_missing"), "{msg}");
    assert_eq!(slides(&c, &doc).len(), 1, "документ не изменился");
    assert!(!c.workspace().summary(&doc).unwrap().history.can_undo);
}

#[test]
fn missing_object_on_slide_lists_the_slide_objects() {
    // Тестировщик звал таблицу по подписи «Таблица 1» и не видел, какие id есть на слайде.
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [{ "op": "addTable", "slide": 1, "rows": [["a", "b"], ["c", "d"]] }] }));
    let table = slides(&c, &doc)[0].objects.iter().find(|o| matches!(o.content, mk_model::ObjectContent::Table(_))).unwrap().id.clone();
    let msg = call_err(&c, "edit", json!({ "ops": [{ "op": "update", "slide": 1, "object": "Таблица 1", "text": "x" }] }));
    assert!(msg.contains(table.as_str()) && msg.contains("table"), "перечисляет объекты слайда с видом: {msg}");
}

#[test]
fn unknown_op_lists_valid_ops() {
    let c = console();
    new_doc(&c);
    let msg = call_err(&c, "edit", json!({ "ops": [{ "op": "addCircle" }] }));
    assert!(msg.contains("addShape"), "подсказывает допустимые операции: {msg}");
}

#[test]
fn refs_link_objects_created_in_the_same_batch() {
    let c = console();
    let doc = new_doc(&c);
    let out = call(
        &c,
        "edit",
        json!({ "ops": [
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addText", "slide": "$s", "text": "Привет", "frame": [100, 100, 800, 200], "ref": "t" },
            { "op": "update", "object": "$t", "style": { "size": 72, "bold": true, "color": "accent1" } },
            { "op": "setBuilds", "slide": "$s", "builds": [{ "object": "$t", "effect": "dissolve" }] }
        ]}),
    );
    let s = slides(&c, &doc)[1].clone();
    assert!(out.contains(s.id.as_str()), "ответ называет созданный слайд: {out}");
    assert!(out.contains(s.objects[0].id.as_str()), "и объект: {out}");
    let t = s.objects[0].text_content().unwrap();
    assert_eq!(t.char_style.font_size, Some(72.0));
    assert_eq!(t.char_style.bold, Some(true));
    assert_eq!(t.char_style.color.unwrap().to_hex(), "#0a84ff");
    assert_eq!(s.builds.len(), 1);
    assert_eq!(s.builds[0].object, s.objects[0].id);
}

#[test]
fn slides_by_number_and_placeholders_by_kind() {
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [{ "op": "update", "slide": 1, "object": "title", "text": "Новый заголовок" }] }));
    let s = slides(&c, &doc)[0].clone();
    let title = s.objects.iter().find(|o| o.placeholder == Some(PlaceholderKind::Title)).unwrap();
    assert_eq!(title.text_content().unwrap().body.text(), "Новый заголовок");

    let msg = call_err(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 9, "notes": "x" }] }));
    assert!(msg.contains("1..1") || msg.contains("1 slide"), "говорит, сколько слайдов: {msg}");
}

#[test]
fn shapes_tables_and_slide_properties() {
    let c = console();
    let doc = new_doc(&c);
    call(
        &c,
        "edit",
        json!({ "ops": [
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addShape", "slide": "$s", "shape": "ellipse", "frame": [100, 100, 400, 300], "fill": "#ff0000", "text": "Круг" },
            { "op": "addShape", "slide": "$s", "shape": { "type": "star", "points": 5, "innerRatio": 0.4 }, "frame": [600, 100, 300, 300] },
            { "op": "addTable", "slide": "$s", "rows": [["Год", "Выручка"], ["2025", "10"], ["2026", "15"]], "header": true, "frame": [100, 500, 800, 300] },
            { "op": "setSlide", "slide": "$s", "notes": "Сказать про рост", "background": "#101010",
              "transition": { "effect": "push", "direction": "left", "duration": 700 } }
        ]}),
    );
    let s = slides(&c, &doc)[1].clone();
    assert_eq!(s.objects.len(), 3);
    match &s.objects[0].content {
        ObjectContent::Shape(sh) => {
            assert_eq!(sh.text.as_ref().unwrap().body.text(), "Круг");
            assert!(matches!(sh.fill, mk_model::Fill::Solid { color } if color.to_hex() == "#ff0000"));
        }
        other => panic!("ожидалась фигура: {other:?}"),
    }
    match &s.objects[2].content {
        ObjectContent::Table(t) => {
            assert_eq!(t.rows.len(), 3);
            assert_eq!(t.columns.len(), 2);
            assert_eq!(t.header_rows, 1);
            assert_eq!(t.rows[2].cells[1].text.body.text(), "15");
        }
        other => panic!("ожидалась таблица: {other:?}"),
    }
    assert_eq!(s.notes, "Сказать про рост");
    assert!(s.background.is_some());
    let tr = s.transition.as_ref().unwrap();
    assert_eq!(tr.duration_ms, 700);
}

#[test]
fn image_from_file_relative_to_cwd_keeps_aspect() {
    let dir = tempfile::tempdir().unwrap();
    write_png(&dir.path().join("pic.png"), 400, 200);
    let c = console();
    let doc = new_doc(&c);
    let out = c.call(&ToolCall::new("edit", json!({ "ops": [{ "op": "addImage", "slide": 1, "path": "pic.png", "description": "Красный прямоугольник" }] })).with_cwd(dir.path()));
    assert!(!out.is_error, "{}", out.text());
    let s = slides(&c, &doc)[0].clone();
    let img = s.objects.last().unwrap();
    assert!(matches!(img.content, ObjectContent::Image(_)));
    assert!((img.frame.width / img.frame.height - 2.0).abs() < 0.01, "пропорции картинки сохранены: {:?}", img.frame);

    let msg = call_err(&c, "edit", json!({ "ops": [{ "op": "addImage", "slide": 1, "path": "/nope/missing.png" }] }));
    assert!(msg.contains("missing.png"), "{msg}");
}

#[test]
fn image_fill_original_size_and_tile_with_scale() {
    let dir = tempfile::tempdir().unwrap();
    let pic = dir.path().join("pic.png");
    write_png(&pic, 40, 20);
    let pic = pic.to_str().unwrap();
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 1, "background": { "image": pic, "fit": "tile", "scale": 50 } }] }));
    match slides(&c, &doc)[0].background.clone() {
        Some(mk_model::Fill::Image { fit, scale, .. }) => {
            assert_eq!(fit, mk_model::ImageFit::Tile);
            assert_eq!(scale, Some(0.5));
        }
        other => panic!("фон-картинка: {other:?}"),
    }
    let outline = call(&c, "read", json!({ "slides": [1] }));
    assert!(outline.contains("tile 50%"), "read показывает способ и масштаб: {outline}");
    call(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 1, "background": { "image": pic, "fit": "original" } }] }));
    assert!(matches!(slides(&c, &doc)[0].background, Some(mk_model::Fill::Image { fit: mk_model::ImageFit::Original, scale: None, .. })));
    let msg = call_err(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 1, "background": { "image": pic, "fit": "cover", "scale": 50 } }] }));
    assert!(msg.contains("scale"), "масштаб — только для original и tile: {msg}");
    let msg = call_err(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 1, "background": { "image": pic, "fit": "tile", "scale": 0 } }] }));
    assert!(msg.contains("scale"), "{msg}");
}

#[test]
fn advanced_image_fill_with_tint() {
    let dir = tempfile::tempdir().unwrap();
    let pic = dir.path().join("pic.png");
    write_png(&pic, 40, 20);
    let pic = pic.to_str().unwrap();
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 1, "background": { "image": pic, "tint": "#0000ff80" } }] }));
    assert!(matches!(slides(&c, &doc)[0].background, Some(mk_model::Fill::Image { tint: Some(t), .. }) if t == mk_model::Color::rgba(0, 0, 255, 128)));
    let outline = call(&c, "read", json!({ "slides": [1] }));
    assert!(outline.contains("tint #0000ff80"), "{outline}");
}

#[test]
fn radial_gradient_fill() {
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 1, "background": { "gradient": ["#ffffff", { "color": "#ff0000", "offset": 0.3 }, "#000000"], "radial": true } }] }));
    match slides(&c, &doc)[0].background.clone() {
        Some(mk_model::Fill::RadialGradient { stops }) => {
            assert_eq!(stops.len(), 3);
            assert!((stops[1].offset - 0.3).abs() < 1e-9);
        }
        other => panic!("радиальный градиент: {other:?}"),
    }
    let outline = call(&c, "read", json!({ "slides": [1] }));
    assert!(outline.contains("radial(3)"), "{outline}");
    let msg = call_err(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 1, "background": { "gradient": ["#ffffff", "#000000"], "radial": true, "angle": 30 } }] }));
    assert!(msg.contains("angle"), "у радиального нет угла: {msg}");
}

#[test]
fn images_fill_media_placeholders_of_photo_layouts() {
    let dir = tempfile::tempdir().unwrap();
    write_png(&dir.path().join("wide.png"), 400, 200);
    write_png(&dir.path().join("square.png"), 100, 100);
    let c = console();
    let doc = new_doc(&c);
    let edit = |ops: Value| {
        let out = c.call(&ToolCall::new("edit", json!({ "ops": ops })).with_cwd(dir.path()));
        assert!(!out.is_error, "{}", out.text());
    };
    // addSlide images: картинки по порядку встают в заполнители-картинки макета.
    edit(json!([{ "op": "addSlide", "layout": "photo-3up", "images": ["wide.png", "square.png"] }]));
    let s = slides(&c, &doc).last().unwrap().clone();
    let media: Vec<_> = s.objects.iter().filter(|o| o.placeholder == Some(PlaceholderKind::Media)).collect();
    assert_eq!(media.len(), 3, "незаполненный заполнитель-картинка остаётся пустым");
    assert!(matches!(media[0].content, ObjectContent::Image(_)) && matches!(media[1].content, ObjectContent::Image(_)));
    assert!(media[2].is_empty_media_placeholder());
    assert_eq!((media[0].frame.x, media[0].frame.y), (1241.0, 100.0), "рамка заполнителя сохраняется");

    // replaceImage: картинка в заполнитель по id, с описанием.
    let empty = media[2].id.to_string();
    edit(json!([{ "op": "replaceImage", "object": empty, "path": "square.png", "description": "Квадрат" }]));
    let s = slides(&c, &doc).last().unwrap().clone();
    let o = s.objects.iter().find(|o| o.id.to_string() == empty).unwrap();
    let ObjectContent::Image(img) = &o.content else { panic!("{:?}", o.content) };
    assert_eq!(img.description, "Квадрат");
    assert!(img.crop.is_some(), "квадрат в широкой рамке обрезается сверху и снизу");

    let read = call(&c, "read", json!({ "doc": doc.0.clone(), "slides": [s_number(&c, &doc)] }));
    assert!(read.contains("media"), "заполнитель-картинка виден агенту: {read}");

    let msg = call_err(&c, "edit", json!({ "ops": [{ "op": "addSlide", "layout": "title-body", "images": ["wide.png"] }] }));
    assert!(msg.contains("image placeholder"), "{msg}");
}

/// Титул с фото одним setSlide: макет, текст и картинка; фото под заголовком.
/// Пустое фото в read названо образцом темы, чтобы агент его не оставил.
#[test]
fn set_slide_puts_images_into_the_new_photo_layout_under_the_title() {
    let dir = tempfile::tempdir().unwrap();
    write_png(&dir.path().join("wide.png"), 400, 200);
    let c = console();
    let doc = new_doc(&c);
    let run = |ops: Value| c.call(&ToolCall::new("edit", json!({ "ops": ops })).with_cwd(dir.path()));
    let out = run(json!([{ "op": "setSlide", "slide": 1, "layout": "title-photo", "title": "Эфир" }]));
    assert!(!out.is_error, "{}", out.text());
    let read = call(&c, "read", json!({ "doc": doc.0.clone(), "slides": [1] }));
    assert!(read.contains("sample photo"), "образец темы назван: {read}");

    let out = run(json!([{ "op": "setSlide", "slide": 1, "images": ["wide.png"] }]));
    assert!(!out.is_error, "{}", out.text());
    let s = slides(&c, &doc)[0].clone();
    let kinds: Vec<_> = s.objects.iter().filter_map(|o| o.placeholder).collect();
    let media = kinds.iter().position(|k| *k == PlaceholderKind::Media).unwrap();
    let title = kinds.iter().position(|k| *k == PlaceholderKind::Title).unwrap();
    assert!(media < title, "фото под заголовком: {kinds:?}");
    let o = s.objects.iter().find(|o| o.placeholder == Some(PlaceholderKind::Media)).unwrap();
    assert!(matches!(o.content, ObjectContent::Image(_)), "картинка в заполнителе");

    let out = run(json!([{ "op": "addSlide", "layout": "title-body" }, { "op": "setSlide", "slide": 2, "images": ["wide.png"] }]));
    assert!(out.is_error && out.text().contains("image placeholder"), "{}", out.text());
}

fn s_number(c: &Console, doc: &mk_core::DocId) -> usize {
    slides(c, doc).len()
}

#[test]
fn slide_management_ops() {
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "addSlide", "layout": "title-only", "title": "B" },
        { "op": "addSlide", "layout": "title-only", "title": "C" }
    ]}));
    let ids: Vec<_> = slides(&c, &doc).iter().map(|s| s.id.clone()).collect();
    call(&c, "edit", json!({ "ops": [{ "op": "moveSlide", "slide": 3, "to": 1 }] }));
    assert_eq!(slides(&c, &doc)[0].id, ids[2]);
    call(&c, "edit", json!({ "ops": [{ "op": "duplicateSlide", "slide": 1 }] }));
    assert_eq!(slides(&c, &doc).len(), 4);
    call(&c, "edit", json!({ "ops": [{ "op": "deleteSlides", "slides": [1, 2] }] }));
    assert_eq!(slides(&c, &doc).len(), 2);
    call(&c, "edit", json!({ "ops": [{ "op": "setTheme", "theme": "black" }, { "op": "setTitle", "title": "Доклад" }] }));
    let p = c.workspace().read(&doc, |s| s.presentation().clone()).unwrap();
    assert_eq!(p.theme.id.0, "black");
    assert_eq!(p.title, "Доклад");
}

/// Агент сменил тему на тему с фактурой: картинка темы пришла в документ, как у окна.
#[test]
fn set_theme_brings_the_theme_pictures() {
    let c = console();
    let doc = new_doc(&c);
    let leather = mk_themes::ThemeTexture::Leather.media_id();
    assert!(!c.workspace().read(&doc, |s| s.document().media.contains(&leather)).unwrap());
    call(&c, "edit", json!({ "ops": [{ "op": "setTheme", "theme": "leather" }] }));
    assert!(c.workspace().read(&doc, |s| s.document().media.contains(&leather)).unwrap(), "фактура «Кожаного переплета» в документе");
}

#[test]
fn arrange_and_delete_objects() {
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [0, 0, 100, 100], "ref": "r" },
        { "op": "arrange", "object": "$r", "to": "back" }
    ]}));
    let s = slides(&c, &doc)[0].clone();
    assert!(matches!(s.objects[0].content, ObjectContent::Shape(_)), "фигура ушла вниз");
    let id = s.objects[0].id.as_str();
    call(&c, "edit", json!({ "ops": [{ "op": "deleteObjects", "objects": [id] }] }));
    assert_eq!(slides(&c, &doc)[0].objects.len(), 3, "три заполнителя титульного слайда остаются");
}

#[test]
fn arrange_to_layer_number_explains_where_the_number_goes() {
    // Агенты-тестировщики писали {"to":"index","index":1}: ошибка подсказывает число в `to`.
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [{ "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [0, 0, 100, 100], "name": "scrim" }] }));
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "arrange", "object": "scrim", "slide": 1, "to": "index", "index": 1 }] }));
    assert!(err.contains("\"to\": 1"), "{err}");
    call(&c, "edit", json!({ "ops": [{ "op": "arrange", "object": "scrim", "slide": 1, "to": 1 }] }));
    assert!(matches!(slides(&c, &doc)[0].objects[1].content, ObjectContent::Shape(_)), "фигура вторым слоем снизу");
}

#[test]
fn read_outline_is_compact_and_full_detail_is_json() {
    let c = console();
    new_doc(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "addSlide", "layout": "title-body", "title": "Цели", "body": "Рост\nПрибыль", "notes": "Не забыть" }
    ]}));
    let outline = call(&c, "read", json!({}));
    assert!(outline.contains("#2"), "{outline}");
    assert!(outline.contains("Цели") && outline.contains("Не забыть"), "{outline}");
    assert!(outline.contains("title-body"), "макеты названы: {outline}");
    assert!(outline.contains("black"), "доступные темы названы: {outline}");
    // 17 макетов стандартной темы с названиями и полями — около 1000 символов, id 53 встроенных тем — около 600.
    assert!(outline.len() < 2700, "outline компактный: {} символов", outline.len());

    let full = call(&c, "read", json!({ "slides": [2], "detail": "full" }));
    let v: Value = serde_json::from_str(&full).expect("full — JSON");
    assert!(v.to_string().contains("Прибыль"));
}

#[test]
fn snapshot_returns_png_or_writes_file() {
    let c = console();
    new_doc(&c);
    let out = c.call(&ToolCall::new("snapshot", json!({ "slide": 1, "width": 480 })));
    assert!(!out.is_error, "{}", out.text());
    let png = out
        .content
        .iter()
        .find_map(|c| match c {
            Content::Image { data, .. } => Some(data.clone()),
            _ => None,
        })
        .expect("картинка в ответе");
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD.decode(png).unwrap();
    let img = image::load_from_memory(&bytes).unwrap();
    assert_eq!(img.width(), 480);
    assert_eq!(img.height(), 270);

    let dir = tempfile::tempdir().unwrap();
    let out = c.call(&ToolCall::new("snapshot", json!({ "slides": [1], "path": "shots" })).with_cwd(dir.path()));
    assert!(!out.is_error, "{}", out.text());
    assert!(out.content.iter().all(|c| matches!(c, Content::Text { .. })), "с path картинку не возвращает");
    assert!(dir.path().join("shots/slide-1.png").exists(), "{}", out.text());
}

/// Пустые заполнители нового слайда не видны ни в показе, ни на снимке;
/// с `prompts` снимок рисует подсказки, как холст редактора.
#[test]
fn snapshot_draws_placeholder_prompts_only_when_asked() {
    let c = console();
    new_doc(&c);
    let png = |args: Value| {
        let out = c.call(&ToolCall::new("snapshot", args));
        assert!(!out.is_error, "{}", out.text());
        let data = out.content.iter().find_map(|c| match c { Content::Image { data, .. } => Some(data.clone()), _ => None }).unwrap();
        use base64::Engine;
        image::load_from_memory(&base64::engine::general_purpose::STANDARD.decode(data).unwrap()).unwrap().to_luma8()
    };
    let dark = |img: &image::GrayImage| img.pixels().filter(|p| p.0[0] < 128).count();
    assert_eq!(dark(&png(json!({ "slide": 1, "width": 480 }))), 0, "пустой титульный слайд — чистый лист");
    assert!(dark(&png(json!({ "slide": 1, "width": 480, "prompts": true }))) > 50, "подсказки нарисованы");
}

#[test]
fn save_and_open_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [{ "op": "addSlide", "title": "Сохранённый" }] }));
    let msg = call_err(&c, "save_document", json!({}));
    assert!(msg.contains("path"), "подсказывает указать путь: {msg}");
    let out = c.call(&ToolCall::new("save_document", json!({ "path": "deck.mykey" })).with_cwd(dir.path()));
    assert!(!out.is_error, "{}", out.text());
    assert!(dir.path().join("deck.mykey").exists());
    call(&c, "close_document", json!({ "doc": doc.0 }));

    let c2 = console();
    let out = c2.call(&ToolCall::new("open_document", json!({ "path": "deck.mykey" })).with_cwd(dir.path()));
    assert!(!out.is_error, "{}", out.text());
    assert!(call(&c2, "read", json!({})).contains("Сохранённый"));
}

#[test]
fn close_refuses_unsaved_changes_without_discard() {
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [{ "op": "setTitle", "title": "x" }] }));
    let msg = call_err(&c, "close_document", json!({}));
    assert!(msg.contains("discard"), "{msg}");
    call(&c, "close_document", json!({ "discard": true }));
    assert!(c.workspace().summary(&doc).is_err());
}

/// Черновик, который агент сохранил на месте, всё ещё без имени и места:
/// закрыть его молча — потерять презентацию.
#[test]
fn saved_draft_is_not_closed_silently() {
    let drafts = std::env::temp_dir().join(format!("mk-agent-drafts-{}", std::process::id()));
    std::fs::create_dir_all(&drafts).unwrap();
    let ws = Workspace::new();
    ws.set_drafts_folder(Some(drafts.clone()));
    let c = Console::new(ws, Arc::new(FontLibrary::bundled_only()));
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [{ "op": "setTitle", "title": "x" }] }));
    let saved = call(&c, "save_document", json!({}));
    assert!(saved.contains("draft"), "агент узнаёт, что это всё ещё черновик: {saved}");
    let msg = call_err(&c, "close_document", json!({}));
    assert!(msg.contains("path") && msg.contains("discard"), "{msg}");
    assert!(c.workspace().summary(&doc).is_ok(), "черновик остался открытым");
    call(&c, "close_document", json!({ "discard": true }));
    assert!(c.workspace().summary(&doc).is_err());
    let _ = std::fs::remove_dir_all(&drafts);
}

#[test]
fn ambiguous_document_requires_doc_argument() {
    let c = console();
    let a = new_doc(&c);
    let b = new_doc(&c);
    let msg = call_err(&c, "read", json!({}));
    assert!(msg.contains(a.as_ref_str()) && msg.contains(b.as_ref_str()), "перечисляет открытые: {msg}");
    call(&c, "read", json!({ "doc": b.0 }));
}

#[test]
fn no_open_document_suggests_how_to_open_one() {
    let c = console();
    let msg = call_err(&c, "read", json!({}));
    assert!(msg.contains("open_document") && msg.contains("new_document"), "{msg}");
}

#[test]
fn export_checks_format() {
    let c = console();
    new_doc(&c);
    let msg = call_err(&c, "export", json!({ "format": "key", "path": "/tmp/x.key" }));
    assert!(msg.contains("pdf") && msg.contains("pptx"), "{msg}");
}

#[test]
fn unknown_tool_lists_tools() {
    let c = console();
    let msg = call_err(&c, "make_slides", json!({}));
    assert!(msg.contains("edit") && msg.contains("snapshot"), "{msg}");
}

trait AsRefStr {
    fn as_ref_str(&self) -> &str;
}
impl AsRefStr for mk_core::DocId {
    fn as_ref_str(&self) -> &str {
        &self.0
    }
}

#[test]
fn zoom_transition_is_set_and_read_back() {
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 1, "transition": "zoom" }] }));
    // Как у Keynote 14: «Вверх», без «Отскока».
    assert_eq!(slides(&c, &doc)[0].transition.as_ref().unwrap().effect, mk_model::TransitionEffect::Zoom { motion: mk_model::ZoomMotion::Up, bounce: false });
    let outline = call(&c, "read", json!({}));
    assert!(outline.contains("zoom up"), "read показывает переход: {outline}");
    call(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 1, "transition": { "effect": "zoom", "motion": "out", "bounce": true } }] }));
    assert_eq!(slides(&c, &doc)[0].transition.as_ref().unwrap().effect, mk_model::TransitionEffect::Zoom { motion: mk_model::ZoomMotion::Out, bounce: true });
    assert!(call(&c, "read", json!({})).contains("zoom out bounce"));
    for bad in [json!({ "effect": "zoom", "motion": "left" }), json!({ "effect": "push", "motion": "in" })] {
        let out = c.call(&ToolCall::new("edit", json!({ "ops": [{ "op": "setSlide", "slide": 1, "transition": bad }] })));
        assert!(out.is_error && out.text().contains("motion"), "{bad} должен дать ошибку: {}", out.text());
    }
}

#[test]
fn cube_flip_iris_and_swing_transitions_are_set_and_read_back() {
    use mk_model::{Direction, TransitionEffect as E};
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "setSlide", "slide": 1, "transition": { "effect": "cube", "direction": "right" } },
        { "op": "addSlide", "transition": { "effect": "flip", "direction": "up" } },
        { "op": "addSlide", "transition": "iris" },
        { "op": "addSlide", "transition": "swing" },
    ] }));
    let effects: Vec<E> = slides(&c, &doc).iter().map(|s| s.transition.as_ref().unwrap().effect.clone()).collect();
    // «Отскок» у Keynote 14 включён по умолчанию, «Диафрагма» по умолчанию — «Наружу».
    assert_eq!(effects, vec![E::Cube { direction: Direction::Right, bounce: true }, E::Flip { direction: Direction::Up, bounce: true }, E::Iris { inward: false }, E::Swing]);
    let outline = call(&c, "read", json!({}));
    for word in ["cube right", "flip up", "iris", "swing"] {
        assert!(outline.contains(word), "read показывает «{word}»: {outline}");
    }
}

#[test]
fn cube_and_flip_without_bounce_and_inward_iris() {
    use mk_model::{Direction, TransitionEffect as E};
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "setSlide", "slide": 1, "transition": { "effect": "cube", "direction": "left", "bounce": false } },
        { "op": "addSlide", "transition": { "effect": "flip", "direction": "right", "bounce": false } },
        { "op": "addSlide", "transition": { "effect": "iris", "inward": true } },
    ] }));
    let effects: Vec<E> = slides(&c, &doc).iter().map(|s| s.transition.as_ref().unwrap().effect.clone()).collect();
    assert_eq!(effects, vec![E::Cube { direction: Direction::Left, bounce: false }, E::Flip { direction: Direction::Right, bounce: false }, E::Iris { inward: true }]);
    let outline = call(&c, "read", json!({}));
    for word in ["cube left noBounce", "flip right noBounce", "iris inward"] {
        assert!(outline.contains(word), "read показывает «{word}»: {outline}");
    }
    for bad in [json!({ "effect": "push", "bounce": false }), json!({ "effect": "cube", "inward": true })] {
        let out = c.call(&ToolCall::new("edit", json!({ "ops": [{ "op": "setSlide", "slide": 1, "transition": bad }] })));
        assert!(out.is_error, "{bad} должен дать ошибку: {}", out.text());
        assert!(out.text().contains("bounce") || out.text().contains("inward"), "{}", out.text());
    }
}

#[test]
fn keynote_transitions_revolve_fall_drop_twirl_switch_swap_fade_and_move() {
    use mk_model::{Direction, RevolveCorner, TransitionEffect as E};
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "setSlide", "slide": 1, "transition": { "effect": "revolve", "direction": "bottomRight" } },
        { "op": "addSlide", "transition": "fall" },
        { "op": "addSlide", "transition": "drop" },
        { "op": "addSlide", "transition": "twirl" },
        { "op": "addSlide", "transition": "switch" },
        { "op": "addSlide", "transition": "swap" },
        { "op": "addSlide", "transition": { "effect": "fadeAndMove", "direction": "up" } },
    ] }));
    let effects: Vec<E> = slides(&c, &doc).iter().map(|s| s.transition.as_ref().unwrap().effect.clone()).collect();
    assert_eq!(
        effects,
        vec![
            E::Revolve { direction: RevolveCorner::BottomRight },
            E::Fall,
            E::Drop,
            E::Twirl,
            E::Switch,
            E::Swap,
            E::FadeAndMove { direction: Direction::Up },
        ]
    );
    let outline = call(&c, "read", json!({}));
    for word in ["revolve bottomRight", "fall", "drop", "twirl", "switch", "swap", "fadeAndMove up"] {
        assert!(outline.contains(word), "read показывает «{word}»: {outline}");
    }
}

/// «Вращение» Keynote 14: четыре угла, по умолчанию «Сверху слева»; старые слова сторон — ближайший угол (K102).
#[test]
fn revolve_corners_default_and_legacy_words() {
    use mk_model::{RevolveCorner as R, TransitionEffect as E};
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "setSlide", "slide": 1, "transition": "revolve" },
        { "op": "addSlide", "transition": { "effect": "revolve", "direction": "topRight" } },
        { "op": "addSlide", "transition": { "effect": "revolve", "direction": "bottomLeft" } },
        { "op": "addSlide", "transition": { "effect": "revolve", "direction": "up" } },
    ] }));
    let effects: Vec<E> = slides(&c, &doc).iter().map(|s| s.transition.as_ref().unwrap().effect.clone()).collect();
    assert_eq!(
        effects,
        vec![E::Revolve { direction: R::TopLeft }, E::Revolve { direction: R::TopRight }, E::Revolve { direction: R::BottomLeft }, E::Revolve { direction: R::BottomLeft }]
    );
    let bad = c.call(&ToolCall::new("edit", json!({ "ops": [{ "op": "addSlide", "transition": { "effect": "revolve", "direction": "middle" } }] })));
    assert!(bad.is_error && bad.text().contains("topLeft"), "{}", bad.text());
}

/// «Бельевая верёвка», «Капля», «Конфетти», «Сетка» (K101): настройки и длительности Keynote по умолчанию.
#[test]
fn clothesline_droplet_confetti_grid_transitions() {
    use mk_model::{Direction as D, TransitionEffect as E};
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "setSlide", "slide": 1, "transition": "clothesline" },
        { "op": "addSlide", "transition": { "effect": "clothesline", "direction": "right" } },
        { "op": "addSlide", "transition": "droplet" },
        { "op": "addSlide", "transition": "confetti" },
        { "op": "addSlide", "transition": { "effect": "confetti", "gravity": true } },
        { "op": "addSlide", "transition": "grid" },
        { "op": "addSlide", "transition": { "effect": "grid", "direction": "up" } },
    ] }));
    let got: Vec<(E, u32)> = slides(&c, &doc).iter().map(|s| { let t = s.transition.clone().unwrap(); (t.effect, t.duration_ms) }).collect();
    assert_eq!(
        got,
        vec![
            (E::Clothesline { direction: D::Left }, 3000),
            (E::Clothesline { direction: D::Right }, 3000),
            (E::Droplet, 1000),
            (E::Confetti { gravity: false }, 1500),
            (E::Confetti { gravity: true }, 1500),
            (E::Grid { direction: D::Right }, 1000),
            (E::Grid { direction: D::Up }, 1000),
        ]
    );
    let read = call(&c, "read", json!({}));
    assert!(read.contains("clothesline left") && read.contains("confetti gravity") && read.contains("grid up"), "{read}");
    let bad = c.call(&ToolCall::new("edit", json!({ "ops": [{ "op": "addSlide", "transition": { "effect": "clothesline", "direction": "up" } }] })));
    assert!(bad.is_error && bad.text().contains("left or right"), "{}", bad.text());
    // «Наклон» — только у «Кручения», от 1 до 10.
    let bad = c.call(&ToolCall::new("edit", json!({ "ops": [{ "op": "addSlide", "transition": { "effect": "twist", "tilt": 11 } }] })));
    assert!(bad.is_error && bad.text().contains("tilt"), "{}", bad.text());
    let bad = c.call(&ToolCall::new("edit", json!({ "ops": [{ "op": "addSlide", "transition": { "effect": "blinds", "tilt": 5 } }] })));
    assert!(bad.is_error && bad.text().contains("tilt applies only to the twist"), "{}", bad.text());
}

#[test]
fn magic_move_transition() {
    use mk_model::TransitionEffect as E;
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [{ "op": "addSlide", "transition": { "effect": "magicMove", "duration": 1500 } }] }));
    let t = slides(&c, &doc)[1].transition.clone().unwrap();
    assert_eq!((t.effect, t.duration_ms), (E::MagicMove { fade_unmatched: true, matching: mk_model::TextUnit::Object }, 1500));
    assert!(call(&c, "read", json!({})).contains("magicMove 1500ms"));
    // «Несопоставленные объекты гаснут» выключено: остальное меняется сразу.
    call(&c, "edit", json!({ "ops": [{ "op": "addSlide", "transition": { "effect": "magicMove", "fadeUnmatched": false } }] }));
    assert_eq!(slides(&c, &doc)[2].transition.clone().unwrap().effect, E::MagicMove { fade_unmatched: false, matching: mk_model::TextUnit::Object });
    assert!(call(&c, "read", json!({})).contains("magicMove noFade"));
    call(&c, "edit", json!({ "ops": [{ "op": "addSlide", "transition": { "effect": "magicMove", "matching": "word" } }] }));
    assert_eq!(slides(&c, &doc)[3].transition.clone().unwrap().effect, E::MagicMove { fade_unmatched: true, matching: mk_model::TextUnit::Word });
    assert!(call(&c, "read", json!({})).contains("magicMove byWord"));
    call(&c, "edit", json!({ "ops": [{ "op": "addSlide", "transition": { "effect": "magicMove", "matching": "character", "fadeUnmatched": false } }] }));
    assert_eq!(slides(&c, &doc)[4].transition.clone().unwrap().effect, E::MagicMove { fade_unmatched: false, matching: mk_model::TextUnit::Character });
    assert!(call(&c, "read", json!({})).contains("magicMove noFade byCharacter"));
}

#[test]
fn transition_applies_to_all_slides_in_one_undo_step() {
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [{ "op": "addSlide" }, { "op": "addSlide" }] }));
    call(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 2, "transition": { "effect": "push", "direction": "up", "duration": 700 }, "allSlides": true }] }));
    let all = slides(&c, &doc);
    assert_eq!(all.len(), 3);
    for s in &all {
        let t = s.transition.as_ref().expect("переход на каждом слайде");
        assert_eq!(t.effect, mk_model::TransitionEffect::Push { direction: mk_model::Direction::Up });
        assert_eq!(t.duration_ms, 700);
    }
    call(&c, "undo", json!({}));
    assert!(slides(&c, &doc).iter().all(|s| s.transition.is_none()), "одна отмена убирает переход со всех слайдов");
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 1, "allSlides": true, "notes": "x" }] }));
    assert!(err.contains("allSlides"), "allSlides — только с transition и slideNumber: {err}");
}

#[test]
fn slide_numbers_on_all_slides_in_one_undo_step() {
    // Меню «Слайд» → «Показывать номера слайдов на всех слайдах».
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [{ "op": "addSlide" }, { "op": "addSlide" }] }));
    let numbered = |c: &Console| slides(c, &doc).iter().filter(|s| s.objects.iter().any(|o| o.placeholder == Some(mk_model::PlaceholderKind::SlideNumber))).count();
    assert_eq!(numbered(&c), 0);
    call(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 1, "slideNumber": true, "allSlides": true }] }));
    assert_eq!(numbered(&c), 3, "номер на каждом слайде");
    call(&c, "undo", json!({}));
    assert_eq!(numbered(&c), 0, "одна отмена убирает номера со всех слайдов");
}

#[test]
fn paste_style_and_animation_from_another_object() {
    // Меню «Формат» → «Скопировать/Вставить стиль» и «…анимацию».
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [0, 0, 100, 100], "fill": "#ff0000", "stroke": "#0000ff", "ref": "a" },
        { "op": "addShape", "slide": 1, "shape": "ellipse", "frame": [200, 0, 100, 100], "fill": "#00ff00", "ref": "b" },
        { "op": "setBuilds", "slide": 1, "builds": [{ "object": "$a", "effect": "dissolve", "duration": 900 }] }
    ] }));
    let objs = || slides(&c, &doc)[0].objects.iter().filter(|o| matches!(o.content, mk_model::ObjectContent::Shape(_))).cloned().collect::<Vec<_>>();
    let (a, b) = (objs()[0].clone(), objs()[1].clone());
    call(&c, "edit", json!({ "ops": [{ "op": "pasteStyle", "from": a.id.0, "objects": [b.id.0] }] }));
    let b2 = objs()[1].clone();
    assert_eq!(b2.style(), a.style(), "у круга стиль квадрата");
    assert!(matches!(b2.content, mk_model::ObjectContent::Shape(ref s) if matches!(s.geometry, mk_model::ShapeGeometry::Ellipse)), "форма не меняется");
    call(&c, "edit", json!({ "ops": [{ "op": "pasteAnimation", "from": a.id.0, "objects": [b.id.0] }] }));
    let builds = slides(&c, &doc)[0].builds.clone();
    let of_b: Vec<_> = builds.iter().filter(|x| x.object == b.id).collect();
    assert_eq!(of_b.len(), 1);
    assert_eq!(of_b[0].duration_ms, 900);
    assert_ne!(of_b[0].id, builds[0].id, "свой шаг, не тот же");
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "pasteAnimation", "from": b.id.0, "objects": [a.id.0] }, { "op": "pasteAnimation", "from": "nothing", "objects": [a.id.0] }] }));
    assert!(err.contains("nothing"), "{err}");
}

// ---------- Доработки по ревью

#[test]
fn new_and_save_do_not_overwrite_existing_files() {
    let dir = tempfile::tempdir().unwrap();
    let deck = dir.path().join("deck.mykey");
    let other = dir.path().join("other.mykey");
    std::fs::write(&deck, b"old").unwrap();
    std::fs::write(&other, b"old2").unwrap();
    let c = console();
    let at = |tool: &str, args: Value| c.call(&ToolCall::new(tool, args).with_cwd(dir.path()));

    let out = at("new_document", json!({ "path": "deck.mykey" }));
    assert!(out.is_error && out.text().contains("exists") && out.text().contains("overwrite"), "{}", out.text());
    assert_eq!(std::fs::read(&deck).unwrap(), b"old");
    assert!(c.workspace().documents().is_empty(), "неудачный new_document не оставляет документ");

    let out = at("new_document", json!({ "path": "deck.mykey", "overwrite": true }));
    assert!(!out.is_error, "{}", out.text());

    let out = at("save_document", json!({ "path": "other.mykey" }));
    assert!(out.is_error && out.text().contains("overwrite"), "{}", out.text());
    assert_eq!(std::fs::read(&other).unwrap(), b"old2");
    assert!(!at("save_document", json!({})).is_error, "свой файл сохраняется без флага");
    assert!(!at("save_document", json!({ "path": "deck.mykey" })).is_error, "свой путь — тоже");
    assert!(!at("save_document", json!({ "path": "other.mykey", "overwrite": true })).is_error);
    assert_ne!(std::fs::read(&other).unwrap(), b"old2");
}

#[test]
fn export_path_must_match_format_and_never_hits_mykey() {
    let dir = tempfile::tempdir().unwrap();
    let deck = dir.path().join("deck.mykey");
    std::fs::write(&deck, b"keep").unwrap();
    let c = console();
    new_doc(&c);
    let at = |args: Value| c.call(&ToolCall::new("export", args).with_cwd(dir.path()));

    let out = at(json!({ "path": "deck.mykey", "format": "pdf" }));
    assert!(out.is_error, "{}", out.text());
    assert_eq!(std::fs::read(&deck).unwrap(), b"keep");
    let out = at(json!({ "path": "out.pdf", "format": "pptx" }));
    assert!(out.is_error && out.text().contains(".pptx"), "{}", out.text());
    let out = at(json!({ "path": "out", "format": "pdf" }));
    assert!(out.is_error && out.text().contains(".pdf"), "{}", out.text());

    let out = at(json!({ "path": "out.pdf" }));
    assert!(!out.is_error, "{}", out.text());
    assert!(std::fs::read(dir.path().join("out.pdf")).unwrap().starts_with(b"%PDF"));
    let mut names: Vec<_> = std::fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    assert_eq!(names, ["deck.mykey", "out.pdf"], "временных файлов не осталось");
}

#[test]
fn move_slide_with_bad_lists_is_an_error_not_a_crash() {
    let c = console();
    new_doc(&c);
    call(&c, "edit", json!({ "ops": [{ "op": "addSlide" }, { "op": "addSlide" }] }));
    let msg = call_err(&c, "edit", json!({ "ops": [{ "op": "moveSlide", "slides": [1, 1, 1, 1], "to": 1 }] }));
    assert!(msg.contains("twice"), "{msg}");
    let msg = call_err(&c, "edit", json!({ "ops": [{ "op": "moveSlide", "slides": [1, 2, 3], "to": 2 }] }));
    assert!(msg.contains("'to'"), "{msg}");
    call_err(&c, "edit", json!({ "ops": [{ "op": "moveSlide", "slide": 1, "to": 0 }] }));
}

#[test]
fn absurd_sizes_and_frames_are_rejected() {
    let c = console();
    new_doc(&c);
    let msg = call_err(&c, "edit", json!({ "ops": [{ "op": "addText", "slide": 1, "text": "x", "frame": [0, 0, 1e12, 100] }] }));
    assert!(msg.contains("frame"), "{msg}");
    call_err(&c, "edit", json!({ "ops": [{ "op": "addText", "slide": 1, "text": "x", "frame": [1e9, 0, 100, 100] }] }));
    call_err(&c, "edit", json!({ "ops": [{ "op": "update", "slide": 1, "object": "title", "frame": { "h": 1e12 } }] }));
    let msg = call_err(&c, "edit", json!({ "ops": [{ "op": "update", "slide": 1, "object": "title", "style": { "size": 1e9 } }] }));
    assert!(msg.contains("size"), "{msg}");
}

#[test]
fn failed_edit_does_not_leave_image_in_document() {
    let dir = tempfile::tempdir().unwrap();
    write_png(&dir.path().join("pic.png"), 40, 20);
    let c = console();
    let doc = new_doc(&c);
    // В новом документе уже лежат образцы фото заполнителей темы.
    let before = c.workspace().read(&doc, |s| s.document().media.len()).unwrap();
    let out = c.call(
        &ToolCall::new("edit", json!({ "ops": [{ "op": "addImage", "slide": 1, "path": "pic.png" }, { "op": "update", "object": "o_missing" }] }))
            .with_cwd(dir.path()),
    );
    assert!(out.is_error, "{}", out.text());
    assert_eq!(c.workspace().read(&doc, |s| s.document().media.len()).unwrap(), before, "картинка не осталась в документе");
}

// ---------- Расстановка: выравнивание, группы, зеркальность, отражение, стили

fn three_rects(c: &Console) -> (mk_core::DocId, Vec<String>) {
    let doc = new_doc(c);
    call(
        c,
        "edit",
        json!({ "ops": [
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addShape", "slide": "$s", "shape": "rectangle", "frame": [100, 100, 100, 100], "ref": "a" },
            { "op": "addShape", "slide": "$s", "shape": "rectangle", "frame": [400, 300, 100, 100], "ref": "b" },
            { "op": "addShape", "slide": "$s", "shape": "rectangle", "frame": [1000, 500, 100, 100], "ref": "c" }
        ]}),
    );
    let ids = slides(c, &doc)[1].objects.iter().map(|o| o.id.0.clone()).collect();
    (doc, ids)
}

#[test]
fn align_and_distribute_move_objects_in_one_step() {
    let c = console();
    let (doc, ids) = three_rects(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "align", "slide": 2, "objects": ids, "edge": "left" },
    ]}));
    let s = slides(&c, &doc)[1].clone();
    assert!(s.objects.iter().all(|o| o.frame.x == 100.0), "все по левому краю");
    call(&c, "edit", json!({ "ops": [
        { "op": "update", "object": ids[1], "frame": { "x": 400 } },
        { "op": "update", "object": ids[2], "frame": { "x": 1000 } },
        { "op": "distribute", "slide": 2, "objects": ids, "axis": "horizontal" },
    ]}));
    let s = slides(&c, &doc)[1].clone();
    let xs: Vec<f64> = s.objects.iter().map(|o| o.frame.x).collect();
    assert_eq!(xs, vec![100.0, 550.0, 1000.0], "равные промежутки");
    let msg = call_err(&c, "edit", json!({ "ops": [{ "op": "align", "slide": 2, "objects": ids, "edge": "diagonal" }] }));
    assert!(msg.contains("left") && msg.contains("bottom"), "называет допустимые края: {msg}");
}

#[test]
fn group_and_ungroup_with_ref_and_outline_shows_members() {
    let c = console();
    let (doc, ids) = three_rects(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "group", "slide": 2, "objects": [ids[0], ids[1]], "ref": "g" },
        { "op": "update", "object": "$g", "rotation": 30, "flipH": true },
    ]}));
    let s = slides(&c, &doc)[1].clone();
    assert_eq!(s.objects.len(), 2);
    let group = s.objects.iter().find(|o| matches!(o.content, ObjectContent::Group(_))).unwrap();
    assert!(group.flip_horizontal);
    let outline = call(&c, "read", json!({}));
    assert!(outline.contains("group of 2"), "{outline}");
    assert!(outline.contains(ids[0].as_str()) && outline.contains(ids[1].as_str()), "в обзоре id членов группы: {outline}");
    assert!(outline.contains("flipH"), "{outline}");
    call(&c, "edit", json!({ "ops": [{ "op": "ungroup", "slide": 2, "objects": [group.id.0.clone()] }] }));
    let s = slides(&c, &doc)[1].clone();
    assert_eq!(s.objects.len(), 3);
    assert!(s.objects.iter().all(|o| !matches!(o.content, ObjectContent::Group(_))));
}

#[test]
fn update_lock_aspect_flips_reflection_and_preset() {
    let c = console();
    let (doc, ids) = three_rects(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "update", "object": ids[0], "lockAspect": true, "flipV": true, "reflection": 0.4 },
        { "op": "update", "object": ids[1], "preset": 1 },
    ]}));
    let s = slides(&c, &doc)[1].clone();
    let a = &s.objects[0];
    assert!(a.lock_aspect && a.flip_vertical && !a.flip_horizontal);
    assert_eq!(a.reflection.as_ref().map(|r| r.opacity), Some(0.4));
    let theme = c.workspace().read(&doc, |s| s.presentation().theme.clone()).unwrap();
    let ObjectContent::Shape(sh) = &s.objects[1].content else { panic!() };
    assert_eq!(sh.fill, theme.shape_styles[0].fill, "стиль №1 из сетки темы");
    call(&c, "edit", json!({ "ops": [{ "op": "update", "object": ids[0], "reflection": "none", "flipV": false }] }));
    let s = slides(&c, &doc)[1].clone();
    assert!(s.objects[0].reflection.is_none() && !s.objects[0].flip_vertical);
    let msg = call_err(&c, "edit", json!({ "ops": [{ "op": "update", "object": ids[1], "preset": 13 }] }));
    assert!(msg.contains("1..12"), "{msg}");
}

#[test]
fn update_sets_and_removes_object_title_and_caption() {
    let c = console();
    let (doc, ids) = three_rects(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "update", "object": ids[0], "title": "Итоги", "caption": "Фото: автор" },
        { "op": "update", "object": ids[1], "title": { "text": "Внизу", "position": "bottom" }, "caption": true },
    ]}));
    let s = slides(&c, &doc)[1].clone();
    let (a, b) = (&s.objects[0], &s.objects[1]);
    let at = a.title.as_ref().unwrap();
    assert_eq!((at.text.body.text().as_str(), at.position), ("Итоги", TitlePosition::Top));
    assert_eq!(a.caption.as_ref().unwrap().body.text(), "Фото: автор");
    assert_eq!(b.title.as_ref().unwrap().position, TitlePosition::Bottom);
    assert_eq!(b.caption.as_ref().unwrap().body.text(), "Подпись", "true — текст по умолчанию, как в Keynote");
    let outline = call(&c, "read", json!({}));
    assert!(outline.contains("title \"Итоги\"") && outline.contains("caption \"Фото: автор\""), "{outline}");
    // Только положение: текст заголовка остаётся.
    call(&c, "edit", json!({ "ops": [{ "op": "update", "object": ids[0], "title": { "position": "bottom" } }] }));
    let t = slides(&c, &doc)[1].objects[0].title.clone().unwrap();
    assert_eq!((t.text.body.text().as_str(), t.position), ("Итоги", TitlePosition::Bottom));
    call(&c, "edit", json!({ "ops": [{ "op": "update", "object": ids[0], "title": "none", "caption": false }] }));
    let a = slides(&c, &doc)[1].objects[0].clone();
    assert!(a.title.is_none() && a.caption.is_none());
    let msg = call_err(&c, "edit", json!({ "ops": [{ "op": "update", "object": ids[0], "title": { "position": "left" } }] }));
    assert!(msg.contains("top") && msg.contains("bottom"), "{msg}");
}

#[test]
fn set_link_to_web_email_and_phone() {
    let c = console();
    let (doc, ids) = three_rects(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "setLink", "object": ids[0], "to": { "url": "example.com" } },
        { "op": "setLink", "object": ids[1], "to": { "email": "a@b.ru", "subject": "Привет" } },
        { "op": "setLink", "object": ids[2], "to": { "phone": "8-123-456" } }] }));
    let s = slides(&c, &doc)[1].clone();
    assert_eq!(s.objects[0].link, Some(ObjectLink::WebPage { url: "example.com".into() }));
    assert_eq!(s.objects[1].link, Some(ObjectLink::Email { to: "a@b.ru".into(), subject: "Привет".into() }));
    assert_eq!(s.objects[2].link, Some(ObjectLink::Phone { number: "8-123-456".into() }));
    let outline = call(&c, "read", json!({}));
    assert!(outline.contains("link url \"example.com\"") && outline.contains("link email \"a@b.ru\" subject \"Привет\"") && outline.contains("link phone \"8-123-456\""), "{outline}");
    call(&c, "edit", json!({ "ops": [{ "op": "setLink", "object": ids[1], "to": { "email": "x@y.ru" } }] }));
    assert_eq!(slides(&c, &doc)[1].objects[1].link, Some(ObjectLink::Email { to: "x@y.ru".into(), subject: String::new() }));
    let msg = call_err(&c, "edit", json!({ "ops": [{ "op": "setLink", "object": ids[0], "to": { "url": "a", "phone": "1" } }] }));
    assert!(msg.contains("one of"), "{msg}");
}

#[test]
fn set_link_refuses_locked_objects_like_keynote() {
    // Keynote 14.5: у закреплённого объекта «Формат › Добавить ссылку» серое, Cmd‑K молчит.
    let c = console();
    let (doc, ids) = three_rects(&c);
    call(&c, "edit", json!({ "ops": [{ "op": "update", "object": ids[1], "locked": true }] }));
    let msg = call_err(&c, "edit", json!({ "ops": [{ "op": "setLink", "objects": [ids[0], ids[1]], "to": "next" }] }));
    assert!(msg.contains("locked") && msg.contains(&ids[1]), "{msg}");
    let s = slides(&c, &doc)[1].clone();
    assert_eq!((s.objects[0].link.clone(), s.objects[1].link.clone()), (None, None), "операция атомарна");
}

#[test]
fn set_link_puts_one_link_on_every_object_and_removes_it() {
    let c = console();
    let (doc, ids) = three_rects(&c);
    // Как Cmd‑K в Keynote с несколькими выбранными: ссылка у каждого.
    call(&c, "edit", json!({ "ops": [{ "op": "setLink", "objects": [ids[0], ids[1]], "to": "next" }] }));
    let s = slides(&c, &doc)[1].clone();
    assert_eq!(s.objects[0].link, Some(ObjectLink::NextSlide));
    assert_eq!(s.objects[1].link, Some(ObjectLink::NextSlide));
    assert_eq!(s.objects[2].link, None);
    let first = slides(&c, &doc)[0].id.clone();
    call(&c, "edit", json!({ "ops": [{ "op": "setLink", "object": ids[2], "to": { "slide": 1 } }] }));
    assert_eq!(slides(&c, &doc)[1].objects[2].link, Some(ObjectLink::Slide { slide: first }));
    let outline = call(&c, "read", json!({}));
    assert!(outline.contains("link next") && outline.contains("link slide 1"), "{outline}");
    call(&c, "edit", json!({ "ops": [{ "op": "setLink", "objects": [ids[0], ids[2]], "to": "none" }] }));
    let s = slides(&c, &doc)[1].clone();
    assert_eq!((s.objects[0].link.clone(), s.objects[1].link.clone(), s.objects[2].link.clone()), (None, Some(ObjectLink::NextSlide), None));
    let msg = call_err(&c, "edit", json!({ "ops": [{ "op": "setLink", "object": ids[0], "to": "somewhere" }] }));
    assert!(msg.contains("lastViewed") && msg.contains("endShow"), "{msg}");
    let msg = call_err(&c, "edit", json!({ "ops": [{ "op": "setLink", "object": ids[0], "to": { "slide": 9 } }] }));
    assert!(msg.contains("slide"), "{msg}");
}

// ---------- Оформление слайда и настройки показа

#[test]
fn set_slide_toggles_placeholders_title_body_and_number() {
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [{ "op": "addSlide", "layout": "title-body", "title": "А", "body": "Б" }] }));
    let has = |kind: PlaceholderKind| slides(&c, &doc)[1].objects.iter().any(|o| o.placeholder == Some(kind));
    assert!(!has(PlaceholderKind::SlideNumber), "номер слайда по умолчанию выключен");

    call(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 2, "slideNumber": true, "body": false }] }));
    assert!(has(PlaceholderKind::SlideNumber));
    assert!(!has(PlaceholderKind::Body));
    assert!(has(PlaceholderKind::Title));

    call(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 2, "slideNumber": false, "title": false }] }));
    assert!(!has(PlaceholderKind::SlideNumber));
    assert!(!has(PlaceholderKind::Title));
}

#[test]
fn set_show_changes_show_settings_and_read_reports_them() {
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [{ "op": "setShow", "autoplay": true, "loop": true, "restartAfterIdle": 300 }] }));
    let show = c.workspace().read(&doc, |s| s.presentation().show.clone()).unwrap();
    assert!(show.autoplay_on_open && show.loop_show);
    assert_eq!(show.restart_after_idle_s, Some(300));

    call(&c, "edit", json!({ "ops": [{ "op": "setShow", "kind": "selfPlaying", "transitionDelay": 3000, "buildDelay": 1500, "restartAfterIdle": null }] }));
    let show = c.workspace().read(&doc, |s| s.presentation().show.clone()).unwrap();
    assert_eq!(show.kind, mk_model::PresentationKind::SelfPlaying { transition_delay_ms: 3000, build_delay_ms: 1500 });
    assert_eq!(show.restart_after_idle_s, None);
    assert!(show.loop_show, "поля, которые не назвали, не меняются");

    let outline = call(&c, "read", json!({}));
    assert!(outline.contains("show:") && outline.contains("selfPlaying") && outline.contains("loop"), "read показывает настройки показа: {outline}");

    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "setShow", "kind": "weird" }] }));
    assert!(err.contains("linksOnly"), "ошибка называет допустимые значения: {err}");
}

#[test]
fn read_reports_show_recording_and_clear_recording_removes_it() {
    let c = console();
    let doc = new_doc(&c);
    let ws = c.workspace();
    let voice = ws.add_audio(&doc, b"\x1aE\xdf\xa3voice".to_vec(), "audio/webm").unwrap();
    let slide = slides(&c, &doc)[0].id.clone();
    let rec = mk_model::ShowRecording { audio: Some(voice.id), duration_ms: 65_000, events: vec![mk_model::RecordingEvent { at_ms: 0, slide, step: 0 }] };
    ws.execute(&doc, mk_core::Command::SetRecording { recording: Some(rec) }, &mk_core::ExecOptions::new(Origin::User)).unwrap();

    let outline = call(&c, "read", json!({}));
    assert!(outline.contains("recording: 1:05 with voice, 1 slide changes"), "read показывает запись показа: {outline}");

    call(&c, "edit", json!({ "ops": [{ "op": "clearRecording" }] }));
    assert_eq!(c.workspace().read(&doc, |s| s.presentation().recording.clone()).unwrap(), None);
    assert!(call(&c, "read", json!({})).contains("recording: none"));
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "clearRecording" }] }));
    assert!(err.contains("no recording"), "{err}");
}

#[test]
fn set_show_sets_soundtrack_from_music_files() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("song.mp3"), b"ID3\x04\x00\x00\x00\x00music").unwrap();
    write_png(&dir.path().join("pic.png"), 4, 4);
    let c = console();
    let doc = new_doc(&c);
    let out = c.call(&ToolCall::new("edit", json!({ "ops": [{ "op": "setShow", "soundtrack": "loop", "volume": 0.4, "soundtrackFiles": ["song.mp3"] }] })).with_cwd(dir.path()));
    assert!(!out.is_error, "{}", out.text());
    let (track, mode, volume, mime) = c
        .workspace()
        .read(&doc, |s| {
            let st = &s.presentation().show.soundtrack;
            let t = st.tracks[0].clone();
            let mime = s.document().media.get(&t.media).unwrap().info.mime.clone();
            (t, st.mode, st.volume, mime)
        })
        .unwrap();
    assert_eq!((mode, volume, track.name.as_str(), mime.as_str()), (mk_model::SoundtrackMode::Loop, 0.4, "song.mp3", "audio/mpeg"));
    let outline = call(&c, "read", json!({}));
    assert!(outline.contains("soundtrack loop") && outline.contains("song.mp3"), "read показывает саундтрек: {outline}");

    let err = c.call(&ToolCall::new("edit", json!({ "ops": [{ "op": "setShow", "soundtrackFiles": ["pic.png"] }] })).with_cwd(dir.path()));
    assert!(err.is_error && err.text().contains("pic.png"), "картинка не годится в саундтрек: {}", err.text());
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "setShow", "volume": 1.5 }] }));
    assert!(err.contains("volume"), "{err}");

    call(&c, "edit", json!({ "ops": [{ "op": "setShow", "soundtrack": "off", "soundtrackFiles": [] }] }));
    let st = c.workspace().read(&doc, |s| s.presentation().show.soundtrack.clone()).unwrap();
    assert_eq!((st.mode, st.tracks.len()), (mk_model::SoundtrackMode::Off, 0));
}

#[test]
fn set_view_sets_navigator_width_and_read_reports_it() {
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [{ "op": "setView", "navigatorWidth": 250 }] }));
    let view = c.workspace().read(&doc, |s| s.presentation().view.clone()).unwrap();
    assert_eq!(view.navigator_width, Some(250));
    assert!(!view.navigator_hidden);
    call(&c, "edit", json!({ "ops": [{ "op": "setView", "navigatorHidden": true }] }));
    let view = c.workspace().read(&doc, |s| s.presentation().view.clone()).unwrap();
    assert!(view.navigator_hidden && view.navigator_width == Some(250), "поля, которые не назвали, не меняются");
    let outline = call(&c, "read", json!({}));
    assert!(outline.contains("view:") && outline.contains("navigator 250") && outline.contains("hidden"), "read показывает вид: {outline}");
    call(&c, "edit", json!({ "ops": [{ "op": "setView", "navigatorWidth": null }] }));
    assert_eq!(c.workspace().read(&doc, |s| s.presentation().view.navigator_width).unwrap(), None);
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "setView", "navigatorWidth": 1000 }] }));
    assert!(err.contains("140") && err.contains("302"), "ошибка называет пределы: {err}");
}

#[test]
fn set_view_shows_presenter_notes_like_keynote() {
    let c = console();
    let doc = new_doc(&c);
    let view = |c: &Console| c.workspace().read(&doc, |s| s.presentation().view.clone()).unwrap();
    assert!(!view(&c).notes_shown, "новый документ — без заметок докладчика");
    call(&c, "edit", json!({ "ops": [{ "op": "setView", "notesShown": true, "notesHeight": 180 }] }));
    let v = view(&c);
    assert!(v.notes_shown && v.notes_height == Some(180));
    let outline = call(&c, "read", json!({}));
    assert!(outline.contains("notes 180"), "read показывает панель заметок: {outline}");
    call(&c, "edit", json!({ "ops": [{ "op": "setView", "notesShown": false }] }));
    let v = view(&c);
    assert!(!v.notes_shown && v.notes_height == Some(180), "высота остаётся до следующего показа");
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "setView", "notesHeight": 5 }] }));
    assert!(err.contains("notesHeight"), "{err}");
}

#[test]
fn set_view_shows_object_list_like_keynote() {
    let c = console();
    let doc = new_doc(&c);
    let shown = |c: &Console| c.workspace().read(&doc, |s| s.presentation().view.object_list_shown).unwrap();
    assert!(!shown(&c), "новый документ — без списка объектов");
    call(&c, "edit", json!({ "ops": [{ "op": "setView", "objectListShown": true }] }));
    assert!(shown(&c));
    assert!(call(&c, "read", json!({})).contains("object list"), "read показывает список объектов");
    call(&c, "edit", json!({ "ops": [{ "op": "setView", "objectListShown": false }] }));
    assert!(!shown(&c));
}

#[test]
fn set_view_opens_light_table_like_keynote() {
    let c = console();
    let doc = new_doc(&c);
    let view = |c: &Console| c.workspace().read(&doc, |s| s.presentation().view.clone()).unwrap();
    assert!(!view(&c).light_table, "новый документ — с навигатором");
    call(&c, "edit", json!({ "ops": [{ "op": "setView", "navigatorHidden": true }] }));
    call(&c, "edit", json!({ "ops": [{ "op": "setView", "lightTable": true, "lightTableScale": 114, "skippedHidden": true }] }));
    let v = view(&c);
    assert!(v.light_table && v.skipped_hidden && v.light_table_scale == Some(1.14));
    assert!(v.navigator_hidden, "прежний вид помнится: двойной щелчок по миниатюре вернёт «Только слайд»");
    let outline = call(&c, "read", json!({}));
    assert!(outline.contains("light table 114%, skipped hidden"), "read показывает световой стол: {outline}");
    call(&c, "edit", json!({ "ops": [{ "op": "setView", "lightTable": false, "lightTableScale": null }] }));
    let v = view(&c);
    assert!(!v.light_table && v.light_table_scale.is_none());
    assert!(!call(&c, "read", json!({})).contains("light table"));
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "setView", "lightTableScale": 300 }] }));
    assert!(err.contains("50") && err.contains("200"), "ошибка называет пределы: {err}");
}

#[test]
fn set_view_opens_outline_like_keynote() {
    let c = console();
    let doc = new_doc(&c);
    let view = |c: &Console| c.workspace().read(&doc, |s| s.presentation().view.clone()).unwrap();
    call(&c, "edit", json!({ "ops": [{ "op": "setView", "lightTable": true }] }));
    call(&c, "edit", json!({ "ops": [{ "op": "setView", "outline": true, "outlineWidth": 320 }] }));
    let v = view(&c);
    assert!(v.outline && !v.light_table, "структура и световой стол не бывают вместе");
    assert_eq!(v.outline_width, Some(320));
    assert!(call(&c, "read", json!({})).contains("outline 320"));
    call(&c, "edit", json!({ "ops": [{ "op": "setView", "lightTable": true }] }));
    assert!(!view(&c).outline);
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "setView", "outlineWidth": 500 }] }));
    assert!(err.contains("271") && err.contains("460"), "ошибка называет пределы: {err}");
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "setView", "outline": true, "lightTable": true }] }));
    assert!(err.contains("outline"), "{err}");
}

#[test]
fn outline_ops_rebuild_slides_like_keynote_tab_and_shift_tab() {
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "addSlide", "layout": "title-body", "title": "Выручка", "body": "Первый\nВторой\n\tПодпункт" },
        { "op": "addSlide", "layout": "title-body", "title": "Итоги" }
    ] }));
    let titles = |c: &Console| c.workspace().read(&doc, |s| s.presentation().slides.len()).unwrap();
    assert_eq!(titles(&c), 3);
    call(&c, "edit", json!({ "ops": [{ "op": "demoteSlide", "slide": 3 }] }));
    assert_eq!(titles(&c), 2);
    let out = call(&c, "edit", json!({ "ops": [{ "op": "promoteItem", "slide": 2, "paragraph": 2, "ref": "n" }] }));
    assert!(out.contains("$n="), "новый слайд можно назвать: {out}");
    assert_eq!(titles(&c), 3);
    call(&c, "edit", json!({ "ops": [{ "op": "demoteItem", "slide": 3, "paragraph": 2 }] }));
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "demoteSlide", "slide": 1 }] }));
    assert!(err.contains("первый слайд"), "{err}");
    // Как у Keynote: слайд с фигурой тоже становится пунктом, фигура уходит вместе со слайдом.
    call(&c, "edit", json!({ "ops": [{ "op": "addShape", "slide": 3, "shape": "ellipse", "frame": [100, 100, 50, 50] }, { "op": "demoteSlide", "slide": 3 }] }));
    assert_eq!(titles(&c), 2);
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "promoteItem", "slide": 2, "paragraph": 0 }] }));
    assert!(err.contains("1-based"), "{err}");
}

#[test]
fn move_item_drags_an_item_with_its_sub_items_like_keynote() {
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "addSlide", "layout": "title-body", "title": "Выручка", "body": "Первый\nВторой\n\tПодпункт" },
        { "op": "addSlide", "layout": "title-body", "title": "Итоги", "body": "Рост" }
    ] }));
    let items = |c: &Console, n: usize| {
        c.workspace()
            .read(&doc, |s| {
                let slide = &s.presentation().slides[n];
                let body = slide.objects.iter().find(|o| o.placeholder == Some(PlaceholderKind::Body)).and_then(|o| o.text_content()).unwrap();
                body.body.paragraphs.iter().map(|p| (p.level, p.text())).collect::<Vec<_>>()
            })
            .unwrap()
    };
    call(&c, "edit", json!({ "ops": [{ "op": "moveItem", "slide": 2, "paragraph": 2, "to": 3 }] }));
    assert_eq!(items(&c, 1), [(0, "Первый".to_string())]);
    assert_eq!(items(&c, 2), [(0, "Рост".to_string()), (0, "Второй".to_string()), (1, "Подпункт".to_string())]);
    call(&c, "edit", json!({ "ops": [{ "op": "moveItem", "slide": 3, "paragraph": 2, "before": 1, "level": 1 }] }));
    assert_eq!(items(&c, 2), [(0, "Второй".to_string()), (1, "Подпункт".to_string()), (0, "Рост".to_string())]);
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "moveItem", "slide": 3, "paragraph": 1, "before": 2 }] }));
    assert!(err.contains("подпунктов"), "{err}");
    // Левее точек: пункт — новый слайд за слайдом `to`, пункты ниже места уходят под него.
    call(&c, "edit", json!({ "ops": [{ "op": "moveItem", "slide": 3, "paragraph": 1, "to": 2, "before": 2, "asSlide": true, "ref": "new" }] }));
    assert_eq!(c.workspace().read(&doc, |s| s.presentation().slides.len()).unwrap(), 4);
    assert_eq!(items(&c, 1), [(0, "Первый".to_string())]);
    assert_eq!(items(&c, 2), [(0, "Подпункт".to_string())]);
    assert_eq!(items(&c, 3), [(0, "Рост".to_string())]);
}

#[test]
fn set_view_sets_canvas_zoom_like_keynote() {
    let c = console();
    let doc = new_doc(&c);
    let zoom = |c: &Console| c.workspace().read(&doc, |s| s.presentation().view.zoom).unwrap();
    assert_eq!(zoom(&c), None, "новый документ — «По размеру окна»");
    call(&c, "edit", json!({ "ops": [{ "op": "setView", "navigatorWidth": 250 }] }));
    call(&c, "edit", json!({ "ops": [{ "op": "setView", "zoom": 150 }] }));
    assert_eq!(zoom(&c), Some(1.5));
    assert_eq!(c.workspace().read(&doc, |s| s.presentation().view.navigator_width).unwrap(), Some(250), "лента не меняется");
    let outline = call(&c, "read", json!({}));
    assert!(outline.contains("zoom 150%"), "read показывает масштаб: {outline}");
    call(&c, "edit", json!({ "ops": [{ "op": "setView", "zoom": "fit" }] }));
    assert_eq!(zoom(&c), None);
    assert!(call(&c, "read", json!({})).contains("zoom fit"));
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "setView", "zoom": 1000 }] }));
    assert!(err.contains("25") && err.contains("400") && err.contains("fit"), "ошибка называет пределы: {err}");
}

#[test]
fn text_format_keys_reach_the_model() {
    let c = console();
    let doc = new_doc(&c);
    call(
        &c,
        "edit",
        json!({ "ops": [
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addText", "slide": "$s", "text": "Буква", "frame": [100, 100, 800, 400], "ref": "t" },
            { "op": "update", "object": "$t", "style": {
                "weight": 500, "baseline": 6, "caps": "small", "lineSpacing": 80, "lineRule": "exactly",
                "firstIndent": 20, "leftIndent": 10, "rightIndent": 5, "bulletIndent": 4, "textIndent": 30,
                "dropCap": 3, "columns": 2, "columnGap": 24
            } }
        ]}),
    );
    let s = slides(&c, &doc)[1].clone();
    let t = s.objects[0].text_content().unwrap();
    assert_eq!(t.char_style.font_weight, Some(500));
    assert_eq!(t.char_style.baseline_shift, Some(6.0));
    assert_eq!(t.char_style.capitalization, Some(mk_model::Capitalization::SmallCaps));
    let p = &t.paragraph_style;
    assert_eq!((p.line_spacing, p.line_spacing_rule), (Some(80.0), Some(mk_model::LineSpacingRule::Exactly)));
    assert_eq!((p.first_line_indent, p.left_indent, p.right_indent), (Some(20.0), Some(10.0), Some(5.0)));
    assert_eq!((p.bullet_indent, p.text_indent, p.drop_cap_lines), (Some(4.0), Some(30.0), Some(3)));
    assert_eq!((t.columns, t.column_gap), (2, 24.0));
}

#[test]
fn paragraph_border_and_background_keys_reach_the_model() {
    // «Границы и фон абзаца» Keynote: стороны, тип, сдвиг, скругление (только при всех четырёх), фон.
    let c = console();
    let doc = new_doc(&c);
    call(
        &c,
        "edit",
        json!({ "ops": [
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addText", "slide": "$s", "text": "Раз\nДва", "frame": [100, 100, 800, 400], "ref": "t" },
            { "op": "update", "object": "$t", "style": {
                "paragraphBorder": { "sides": "all", "dash": "dash", "width": 2, "offset": 8, "rounded": true },
                "paragraphBackground": "#3c88e6"
            } }
        ]}),
    );
    let s = slides(&c, &doc)[1].clone();
    let p = &s.objects[0].text_content().unwrap().paragraph_style;
    let b = p.border.clone().expect("граница");
    assert!(b.is_box() && b.rounded && b.offset == 8.0 && b.stroke.width == 2.0);
    assert_eq!(b.stroke.dash, mk_model::DashStyle::Dash);
    assert_eq!(p.background, Some(mk_model::Color::rgb(0x3c, 0x88, 0xe6)));

    // Меньше четырёх линий — без скругления; "none" снимает и линии, и фон.
    let edit = |style: serde_json::Value| call(&c, "edit", json!({ "ops": [{ "op": "update", "object": s.objects[0].id.as_str(), "style": style }] }));
    edit(json!({ "paragraphBorder": { "sides": "top bottom" } }));
    let b = slides(&c, &doc)[1].objects[0].text_content().unwrap().paragraph_style.border.clone().unwrap();
    assert!(b.top && b.bottom && !b.left && !b.rounded && b.offset == 8.0, "остальное как было: {b:?}");
    edit(json!({ "paragraphBorder": "none", "paragraphBackground": "none" }));
    let p = slides(&c, &doc)[1].objects[0].text_content().unwrap().paragraph_style.clone();
    assert_eq!((p.border, p.background), (None, None));
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "update", "object": s.objects[0].id.as_str(), "style": { "paragraphBorder": { "sides": "middle" } } }] }));
    assert!(err.contains("top bottom left right"), "{err}");
}

#[test]
fn gear_text_options_reach_the_model() {
    use mk_model::{Capitalization, Color, DashStyle, Ligatures, TextScript};
    let c = console();
    let doc = new_doc(&c);
    call(
        &c,
        "edit",
        json!({ "ops": [
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addText", "slide": "$s", "text": "Буква", "frame": [100, 100, 800, 400], "ref": "t" },
            { "op": "update", "object": "$t", "style": {
                "script": "super", "ligatures": "all", "caps": "start",
                "outline": { "color": "#ff0000", "width": 2, "dash": "dot" },
                "textShadow": { "distance": 10, "angle": 90, "blur": 3, "opacity": 0.5 },
                "highlight": "#ffff00"
            } }
        ]}),
    );
    let t = slides(&c, &doc)[1].objects[0].text_content().unwrap().char_style.clone();
    assert_eq!(t.script, Some(TextScript::Superscript));
    assert_eq!(t.ligatures, Some(Ligatures::All));
    assert_eq!(t.capitalization, Some(Capitalization::StartCase));
    let o = t.outline.unwrap();
    assert_eq!((o.on, o.color, o.width, o.dash), (true, Color::rgb(255, 0, 0), 2.0, DashStyle::Dot));
    let sh = t.text_shadow.unwrap();
    assert!(sh.on && sh.offset_x.abs() < 1e-6 && (sh.offset_y + 10.0).abs() < 1e-6, "угол 90 — тень вверх: {sh:?}");
    assert_eq!((sh.blur, sh.color.a), (3.0, 128));
    assert_eq!(t.highlight, Some(Color::rgb(255, 255, 0)));
    // false выключает и хранит настройки, «none» снимает фон.
    let id = slides(&c, &doc)[1].objects[0].id.0.clone();
    call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "style": { "outline": false, "textShadow": false, "highlight": "none" } }] }));
    let t = slides(&c, &doc)[1].objects[0].text_content().unwrap().char_style.clone();
    let o = t.outline.unwrap();
    assert!(!o.on && o.width == 2.0);
    assert!(!t.text_shadow.unwrap().on);
    assert_eq!(t.highlight, Some(Color::TRANSPARENT));
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "style": { "script": "up" } }] }));
    assert!(err.contains("super"), "{err}");
}

#[test]
fn character_style_by_name_is_checked_against_the_theme() {
    let c = console();
    let doc = new_doc(&c);
    let name = c.workspace().read(&doc, |s| s.presentation().theme.char_styles.first().map(|c| c.name.clone())).unwrap().expect("в теме есть стили символов");
    call(
        &c,
        "edit",
        json!({ "ops": [
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addText", "slide": "$s", "text": [{ "runs": [{ "text": "один", "style": { "charStyle": name } }, { "text": "два" }] }], "ref": "t" }
        ]}),
    );
    let s = slides(&c, &doc)[1].clone();
    let runs = &s.objects[0].text_content().unwrap().body.paragraphs[0].runs;
    assert_eq!(runs[0].char_style_name.as_deref(), Some(name.as_str()));
    assert_eq!(runs[1].char_style_name, None);
    let id = s.objects[0].id.as_str().to_string();
    let msg = call_err(&c, "edit", json!({ "ops": [{ "op": "update", "slide": 2, "object": id, "style": { "charStyle": "Нет Такого" } }] }));
    assert!(msg.contains("character style"), "{msg}");
}

#[test]
fn password_protected_file_opens_with_password_and_can_be_unprotected() {
    let dir = tempfile::tempdir().unwrap();
    let at = |c: &Console, tool: &str, args: Value| c.call(&ToolCall::new(tool, args).with_cwd(dir.path()));
    let c = console();
    new_doc(&c);
    assert!(!at(&c, "save_document", json!({ "path": "deck.mykey" })).is_error);
    let out = at(&c, "set_password", json!({ "password": "1234", "hint": "pin" }));
    assert!(!out.is_error, "{}", out.text());
    assert!(!out.text().contains("1234"), "пароль не повторяется в ответе: {}", out.text());
    assert!(call(&c, "list_documents", json!({})).contains("password"));
    assert!(!at(&c, "save_document", json!({})).is_error);

    let c2 = console();
    let out = at(&c2, "open_document", json!({ "path": "deck.mykey" }));
    assert!(out.is_error && out.text().contains("password") && out.text().contains("pin"), "{}", out.text());
    let out = at(&c2, "open_document", json!({ "path": "deck.mykey", "password": "0000" }));
    assert!(out.is_error && out.text().contains("wrong password"), "{}", out.text());
    let out = at(&c2, "open_document", json!({ "path": "deck.mykey", "password": "1234" }));
    assert!(!out.is_error, "{}", out.text());
    // PDF защищённой презентации — с тем же паролем, как в Keynote.
    let out = at(&c2, "export", json!({ "path": "deck.pdf" }));
    assert!(!out.is_error, "{}", out.text());
    let pdf = std::fs::read(dir.path().join("deck.pdf")).unwrap();
    assert!(pdf.windows(8).any(|w| w == b"/Encrypt"), "PDF зашифрован");

    let msg = call_err(&c2, "set_password", json!({ "password": "" }));
    assert!(msg.contains("oldPassword"), "{msg}");
    call(&c2, "set_password", json!({ "password": "", "oldPassword": "1234" }));
    assert!(!at(&c2, "save_document", json!({})).is_error);
    assert!(!at(&console(), "open_document", json!({ "path": "deck.mykey" })).is_error);
}

#[test]
fn file_type_package_is_saved_as_a_folder_and_back() {
    let dir = tempfile::tempdir().unwrap();
    let at = |c: &Console, tool: &str, args: Value| c.call(&ToolCall::new(tool, args).with_cwd(dir.path()));
    let c = console();
    new_doc(&c);
    assert!(!at(&c, "save_document", json!({ "path": "deck.mykey" })).is_error);
    let out = at(&c, "set_file_type", json!({ "type": "package" }));
    assert!(!out.is_error && out.text().contains("save_document"), "{}", out.text());
    assert!(call(&c, "list_documents", json!({})).contains("package"));
    assert!(dir.path().join("deck.mykey").is_file(), "до сохранения — прежний файл");
    assert!(!at(&c, "save_document", json!({})).is_error);
    assert!(dir.path().join("deck.mykey").is_dir(), "сохранён пакетом");

    let c2 = console();
    let out = at(&c2, "open_document", json!({ "path": "deck.mykey" }));
    assert!(!out.is_error && out.text().contains("package"), "{}", out.text());
    call(&c2, "set_file_type", json!({ "type": "singleFile" }));
    assert!(!at(&c2, "save_document", json!({})).is_error);
    assert!(dir.path().join("deck.mykey").is_file(), "снова один файл");
    let msg = call_err(&c2, "set_file_type", json!({ "type": "zip" }));
    assert!(msg.contains("singleFile"), "{msg}");
}

#[test]
fn move_document_renames_and_moves_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let c = console();
    let doc = new_doc(&c);
    assert!(call_err(&c, "move_document", json!({ "doc": doc.0, "name": "Б" })).contains("save_document"));
    call(&c, "save_document", json!({ "doc": doc.0, "path": dir.path().join("А.mykey") }));
    assert!(call_err(&c, "move_document", json!({ "doc": doc.0 })).contains("name"));
    call(&c, "move_document", json!({ "doc": doc.0, "name": "Доклад" }));
    assert!(dir.path().join("Доклад.mykey").exists() && !dir.path().join("А.mykey").exists());
    let sub = dir.path().join("архив");
    std::fs::create_dir(&sub).unwrap();
    let out = call(&c, "move_document", json!({ "doc": doc.0, "folder": sub }));
    assert!(out.contains("Доклад.mykey"), "{out}");
    assert!(sub.join("Доклад.mykey").exists());
    std::fs::write(sub.join("Занято.mykey"), b"x").unwrap();
    assert!(call_err(&c, "move_document", json!({ "doc": doc.0, "name": "Занято" })).contains("already exists"));
    let path = c.workspace().summary(&doc).unwrap().path.unwrap();
    assert!(path.ends_with("архив/Доклад.mykey"), "{path}");
}

#[test]
fn keynote_build_effects_pop_drop_twirl_fade_and_scale_iris_pivot() {
    use mk_model::BuildEffect as E;
    let c = console();
    let doc = new_doc(&c);
    let names = ["expand", "drop", "twirl", "fadeAndScale", "iris", "pivot"];
    let builds: Vec<_> = names.iter().map(|e| json!({ "object": "$t", "effect": e })).collect();
    call(&c, "edit", json!({ "ops": [
        { "op": "addSlide", "layout": "blank", "ref": "s" },
        { "op": "addText", "slide": "$s", "text": "А", "frame": [100, 100, 800, 600], "ref": "t" },
        { "op": "setBuilds", "slide": "$s", "builds": builds }
    ]}));
    let effects: Vec<E> = slides(&c, &doc)[1].builds.iter().map(|b| b.effect.clone()).collect();
    assert_eq!(effects, vec![E::Expand, E::Drop, E::Twirl, E::FadeAndScale, E::Iris, E::Pivot]);
    let full = call(&c, "read", json!({ "slides": [2] }));
    for name in names {
        assert!(full.contains(name), "read показывает «{name}»: {full}");
    }
}

#[test]
fn keynote_build_effects_blur_bounce_spin_skid_compress_squish_flash_drift() {
    use mk_model::{BuildEffect as E, Direction};
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "addSlide", "layout": "blank", "ref": "s" },
        { "op": "addText", "slide": "$s", "text": "А", "frame": [100, 100, 800, 600], "ref": "t" },
        { "op": "setBuilds", "slide": "$s", "builds": [
            { "object": "$t", "effect": "blur" },
            { "object": "$t", "effect": "bounceIn" },
            { "object": "$t", "effect": "fadeAndMove", "direction": "up" },
            { "object": "$t", "effect": "spin" },
            { "object": "$t", "effect": "skid", "direction": "right" },
            { "object": "$t", "effect": "compress" },
            { "object": "$t", "effect": "squish" },
            { "object": "$t", "effect": "flash" },
            { "object": "$t", "effect": "driftAndScale", "direction": "left" },
            { "object": "$t", "effect": "flyIn" },
            { "object": "$t", "effect": "scaleBig" },
            { "object": "$t", "effect": "swoosh" },
            { "object": "$t", "effect": "drift" },
            { "object": "$t", "effect": "orbital" }
        ] }
    ]}));
    let effects: Vec<E> = slides(&c, &doc)[1].builds.iter().map(|b| b.effect.clone()).collect();
    assert_eq!(
        effects,
        vec![
            E::Blur,
            E::BounceIn,
            E::FadeAndMove { direction: Direction::Up },
            E::Spin,
            E::Skid { direction: Direction::Right },
            E::Compress,
            E::Squish,
            E::Flash,
            E::DriftAndScale { direction: Direction::Left },
            E::FlyIn { direction: Direction::Right },
            E::ScaleBig,
            E::Swoosh { direction: Direction::Right },
            E::Drift { direction: Direction::Right },
            E::Orbital,
        ]
    );
    let full = call(&c, "read", json!({ "slides": [2] }));
    for name in ["blur", "bounceIn", "fadeAndMove", "spin", "skid", "compress", "squish", "flash", "driftAndScale", "flyIn right", "scaleBig", "swoosh right", "drift right", "orbital"] {
        assert!(full.contains(name), "read показывает «{name}»: {full}");
    }
}

#[test]
fn keynote_text_build_effects_keyboard_shimmer_sparkle() {
    use mk_model::{BuildEffect as E, TextUnit};
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "addSlide", "layout": "blank", "ref": "s" },
        { "op": "addText", "slide": "$s", "text": "Клавиатура", "frame": [100, 100, 800, 600], "ref": "t" },
        { "op": "setBuilds", "slide": "$s", "builds": [
            { "object": "$t", "effect": "keyboard" },
            { "object": "$t", "effect": "shimmer" },
            { "object": "$t", "effect": "sparkle", "phase": "out" }
        ] }
    ]}));
    let builds = &slides(&c, &doc)[1].builds;
    let effects: Vec<E> = builds.iter().map(|b| b.effect.clone()).collect();
    assert_eq!(effects, vec![E::Keyboard { order: mk_model::TextOrder::Forward, cursor: true }, E::Shimmer, E::Sparkle { direction: mk_model::Direction::Right }]);
    for b in builds {
        assert_eq!(b.effect.text_unit(), Some(TextUnit::Character), "{:?} идёт по буквам", b.effect);
    }
    assert_eq!(E::Dissolve.text_unit(), None);
    let full = call(&c, "read", json!({ "slides": [2] }));
    for name in ["keyboard", "shimmer", "sparkle"] {
        assert!(full.contains(name), "read показывает «{name}»: {full}");
    }
}

/// Длительность по умолчанию у текстовых эффектов — как у Keynote, из модели (`keynote_default_ms`).
#[test]
fn keynote_text_build_effects_take_keynote_default_duration() {
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "addSlide", "layout": "blank", "ref": "s" },
        { "op": "addText", "slide": "$s", "text": "Клавиатура", "frame": [100, 100, 800, 600], "ref": "t" },
        { "op": "setBuilds", "slide": "$s", "builds": [
            { "object": "$t", "effect": "keyboard" },
            { "object": "$t", "effect": "shimmer" },
            { "object": "$t", "effect": "sparkle", "phase": "out" },
            { "object": "$t", "effect": "dissolve", "phase": "out" }
        ] }
    ]}));
    let ms: Vec<u32> = slides(&c, &doc)[1].builds.iter().map(|b| b.duration_ms).collect();
    assert_eq!(ms, vec![3000, 1500, 2000, 1000]);
}

/// «Сверкание» идёт в сторону `direction`; без неё — «Слева направо», как у Keynote.
#[test]
fn sparkle_direction_defaults_to_left_to_right() {
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "addSlide", "layout": "blank", "ref": "s" },
        { "op": "addText", "slide": "$s", "text": "Сверкание", "frame": [100, 100, 800, 600], "ref": "t" },
        { "op": "setBuilds", "slide": "$s", "builds": [
            { "object": "$t", "effect": "sparkle" },
            { "object": "$t", "effect": "sparkle", "direction": "up", "phase": "out" }
        ] }
    ]}));
    let fx: Vec<_> = slides(&c, &doc)[1].builds.iter().map(|b| b.effect.clone()).collect();
    assert_eq!(fx, vec![
        mk_model::BuildEffect::Sparkle { direction: mk_model::Direction::Right },
        mk_model::BuildEffect::Sparkle { direction: mk_model::Direction::Up },
    ]);
}

/// «Клавиатура»: «Вперед» и «Курсор» по умолчанию, как у Keynote; order и cursor меняют их.
#[test]
fn keyboard_order_and_cursor() {
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "addSlide", "layout": "blank", "ref": "s" },
        { "op": "addText", "slide": "$s", "text": "Клавиатура", "frame": [100, 100, 800, 600], "ref": "t" },
        { "op": "setBuilds", "slide": "$s", "builds": [
            { "object": "$t", "effect": "keyboard" },
            { "object": "$t", "effect": "keyboard", "order": "backward", "cursor": false, "phase": "out" }
        ] }
    ]}));
    let fx: Vec<_> = slides(&c, &doc)[1].builds.iter().map(|b| b.effect.clone()).collect();
    assert_eq!(fx, vec![
        mk_model::BuildEffect::Keyboard { order: mk_model::TextOrder::Forward, cursor: true },
        mk_model::BuildEffect::Keyboard { order: mk_model::TextOrder::Backward, cursor: false },
    ]);
    let msg = call_err(&c, "edit", json!({ "ops": [
        { "op": "setBuilds", "slide": 2, "builds": [{ "object": fx_object(&c, &doc), "effect": "keyboard", "order": "random" }] }
    ]}));
    assert!(msg.contains("forward or backward"), "{msg}");
}

fn fx_object(c: &Console, doc: &mk_core::DocId) -> String {
    slides(c, doc)[1].objects.iter().find(|o| o.text_content().is_some()).unwrap().id.0.clone()
}

/// «Клавиатура», «Мерцание», «Сверкание» — только для текста: фигура без текста получает ошибку.
#[test]
fn keynote_text_build_effects_only_for_text() {
    let c = console();
    new_doc(&c);
    for effect in ["keyboard", "shimmer", "sparkle"] {
        let msg = call_err(&c, "edit", json!({ "ops": [
            { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [100, 100, 200, 100], "ref": "r" },
            { "op": "setBuilds", "slide": 1, "builds": [{ "object": "$r", "effect": effect }] }
        ]}));
        assert!(msg.contains("только для текста"), "{effect}: {msg}");
    }
    call(&c, "edit", json!({ "ops": [
        { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [100, 100, 200, 100], "text": "Есть текст", "ref": "r" },
        { "op": "setBuilds", "slide": 1, "builds": [{ "object": "$r", "effect": "keyboard" }] }
    ]}));
}

#[test]
fn reapply_layout_puts_moved_title_back() {
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [{ "op": "addSlide", "layout": "title-body", "title": "Доклад", "ref": "s" }] }));
    let title = slides(&c, &doc)[1].objects.iter().find(|o| o.placeholder == Some(mk_model::PlaceholderKind::Title)).unwrap().clone();
    call(&c, "edit", json!({ "ops": [{ "op": "update", "slide": 2, "object": title.id.0, "frame": [10, 10, 300, 80] }] }));
    call(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 2, "reapplyLayout": true }] }));
    let after = slides(&c, &doc)[1].objects.iter().find(|o| o.id == title.id).unwrap().clone();
    assert_eq!(after.frame, title.frame, "заголовок снова на месте из макета");
    assert_eq!(after.text_content().unwrap().body.text(), "Доклад");
}

#[test]
fn text_build_by_highlighted_point() {
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "addSlide", "layout": "blank", "ref": "s" },
        { "op": "addText", "slide": "$s", "text": "А\nБ\nВ", "frame": [100, 100, 800, 600], "ref": "t" },
        { "op": "setBuilds", "slide": "$s", "builds": [{ "object": "$t", "effect": "dissolve", "byParagraph": "highlighted" }] }
    ]}));
    assert_eq!(slides(&c, &doc)[1].builds[0].delivery, BuildDelivery::ByHighlightedParagraph);
    let full = call(&c, "read", json!({ "slides": [2] }));
    assert!(full.contains("byParagraph:highlighted"), "{full}");
}

#[test]
fn text_builds_by_point_groups_and_range() {
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "addSlide", "layout": "blank", "ref": "s" },
        { "op": "addText", "slide": "$s", "text": "А\nБ\nВ\nГ", "frame": [100, 100, 800, 600], "ref": "t" },
        { "op": "setBuilds", "slide": "$s", "builds": [{ "object": "$t", "effect": "dissolve", "byParagraph": "groups", "range": [2, 3] }] }
    ]}));
    let b = slides(&c, &doc)[1].builds[0].clone();
    assert_eq!(b.delivery, BuildDelivery::ByParagraphGroup);
    assert_eq!(b.range, Some(ParagraphRange { first: 2, last: 3 }));
    let full = call(&c, "read", json!({ "slides": [2] }));
    assert!(full.contains("byParagraph:groups") && full.contains("range 2-3"), "{full}");

    let msg = call_err(&c, "edit", json!({ "ops": [{ "op": "setBuilds", "slide": 2, "builds": [{ "object": b.object, "effect": "dissolve", "range": [2, 3] }] }] }));
    assert!(msg.contains("byParagraph"), "диапазон — только для появления по пунктам: {msg}");
    let msg = call_err(&c, "edit", json!({ "ops": [{ "op": "setBuilds", "slide": 2, "builds": [{ "object": b.object, "effect": "dissolve", "byParagraph": true, "range": [3, 2] }] }] }));
    assert!(msg.contains("range"), "{msg}");
}

#[test]
fn text_builds_by_word_and_character() {
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "addSlide", "layout": "blank", "ref": "s" },
        { "op": "addText", "slide": "$s", "text": "Раз два три", "frame": [100, 100, 800, 200], "ref": "t" },
        { "op": "setBuilds", "slide": "$s", "builds": [
            { "object": "$t", "effect": "dissolve", "text": "word", "textDelay": 120 },
            { "object": "$t", "effect": "dissolve", "phase": "out", "text": "character" }
        ] }
    ]}));
    let builds = slides(&c, &doc)[1].builds.clone();
    assert_eq!(builds[0].text_animation, Some(TextAnimation { unit: TextUnit::Word, delay_ms: Some(120) }));
    assert_eq!(builds[1].text_animation, Some(TextAnimation { unit: TextUnit::Character, delay_ms: None }));
    let full = call(&c, "read", json!({ "slides": [2] }));
    assert!(full.contains("text:word+120ms") && full.contains("text:character"), "{full}");

    let object = builds[0].object.clone();
    let msg = call_err(&c, "edit", json!({ "ops": [{ "op": "setBuilds", "slide": 2, "builds": [{ "object": object, "effect": "dissolve", "text": "line" }] }] }));
    assert!(msg.contains("word") && msg.contains("character"), "{msg}");
    let msg = call_err(&c, "edit", json!({ "ops": [{ "op": "setBuilds", "slide": 2, "builds": [{ "object": object, "effect": "dissolve", "textDelay": 50 }] }] }));
    assert!(msg.contains("text"), "пауза — только для слов и букв: {msg}");
}

#[test]
fn table_builds_by_rows_columns_and_cells() {
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "addSlide", "layout": "blank", "ref": "s" },
        { "op": "addTable", "slide": "$s", "rows": [["А", "Б"], ["1", "2"], ["3", "4"]], "frame": [100, 100, 800, 300], "ref": "t" },
        { "op": "setBuilds", "slide": "$s", "builds": [
            { "object": "$t", "effect": "dissolve", "byTable": "rows", "range": [2, 3] },
            { "object": "$t", "effect": "dissolve", "phase": "out", "byTable": "cells" }
        ] }
    ]}));
    let builds = slides(&c, &doc)[1].builds.clone();
    assert_eq!(builds[0].delivery, BuildDelivery::ByRow);
    assert_eq!(builds[0].range, Some(ParagraphRange { first: 2, last: 3 }));
    assert_eq!(builds[1].delivery, BuildDelivery::ByCell);
    let full = call(&c, "read", json!({ "slides": [2] }));
    assert!(full.contains("byTable:rows range 2-3") && full.contains("byTable:cells"), "{full}");

    let object = builds[0].object.clone();
    let msg = call_err(&c, "edit", json!({ "ops": [{ "op": "setBuilds", "slide": 2, "builds": [{ "object": object, "effect": "dissolve", "byTable": "diagonal" }] }] }));
    assert!(msg.contains("rows") && msg.contains("cells"), "{msg}");
    let msg = call_err(&c, "edit", json!({ "ops": [{ "op": "setBuilds", "slide": 2, "builds": [{ "object": object, "effect": "dissolve", "byTable": "rows", "byParagraph": true }] }] }));
    assert!(msg.contains("byTable") && msg.contains("byParagraph"), "{msg}");
}

#[test]
fn chart_builds_by_series_sets_and_segments() {
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "addSlide", "layout": "blank", "ref": "s" },
        { "op": "addChart", "slide": "$s", "kind": "column", "ref": "k" },
        { "op": "setBuilds", "slide": "$s", "builds": [
            { "object": "$k", "effect": "dissolve", "byChart": "series", "range": [1, 2] },
            { "object": "$k", "effect": "dissolve", "phase": "out", "byChart": "setElements" }
        ] }
    ]}));
    let builds = slides(&c, &doc)[1].builds.clone();
    assert_eq!(builds[0].delivery, BuildDelivery::BySeries);
    assert_eq!(builds[0].range, Some(ParagraphRange { first: 1, last: 2 }));
    assert_eq!(builds[1].delivery, BuildDelivery::ByCategoryElement);
    let full = call(&c, "read", json!({ "slides": [2] }));
    assert!(full.contains("byChart:series range 1-2") && full.contains("byChart:setElements"), "{full}");
    let object = builds[0].object.clone();
    let msg = call_err(&c, "edit", json!({ "ops": [{ "op": "setBuilds", "slide": 2, "builds": [{ "object": object, "effect": "dissolve", "byChart": "bars" }] }] }));
    assert!(msg.contains("series") && msg.contains("segments"), "{msg}");
}

#[test]
fn slide_groups_indent_and_collapse() {
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "addSlide" }, { "op": "addSlide" },
        { "op": "setSlide", "slide": 2, "indent": 1 },
        { "op": "setSlide", "slide": 3, "indent": 4 },
        { "op": "setSlide", "slide": 1, "collapsed": true },
    ] }));
    let all = slides(&c, &doc);
    assert_eq!(all.iter().map(|s| s.indent).collect::<Vec<_>>(), vec![0, 1, 2], "не глубже предыдущего + 1");
    assert!(all[0].collapsed);
    let outline = call(&c, "read", json!({}));
    assert!(outline.contains("collapsed") && outline.contains("indent:1") && outline.contains("indent:2"), "{outline}");
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 2, "indent": 9 }] }));
    assert!(err.contains("indent"), "{err}");
}

#[test]
fn notes_can_be_formatted_like_keynote() {
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 1, "notes": [
        { "runs": [{ "text": "Сказать " }, { "text": "главное", "style": { "bold": true, "size": 30 } }] }, "вторая строка"
    ] }] }));
    let s = &slides(&c, &doc)[0];
    assert_eq!(s.notes, "Сказать главное\nвторая строка");
    let run = &s.notes_body.as_ref().expect("оформление").paragraphs[0].runs[1];
    assert_eq!((run.style.bold, run.style.font_size), (Some(true), Some(30.0)));
    assert!(call(&c, "read", json!({})).contains("notes (formatted)"), "read отмечает оформленные заметки");
    call(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 1, "notes": "просто" }] }));
    assert!(slides(&c, &doc)[0].notes_body.is_none(), "строка снимает оформление");
}

/// «Файл › Дублировать» для агента: копия — новый черновик, закрыть его молча нельзя.
#[test]
fn duplicate_document_makes_a_draft_copy() {
    let dir = tempfile::tempdir().unwrap();
    let c = console();
    c.workspace().set_drafts_folder(Some(dir.path().join("черновики")));
    let doc = new_doc(&c);
    call(&c, "save_document", json!({ "doc": doc.0, "path": dir.path().join("План.mykey") }));
    let out = call(&c, "duplicate_document", json!({ "doc": doc.0 }));
    assert!(out.starts_with("duplicated"), "{out}");
    assert!(out.contains("Копия План"), "{out}");
    let copy = c.workspace().documents().into_iter().find(|d| d.id != doc).expect("копия открыта");
    assert!(copy.draft);
    let err = call_err(&c, "close_document", json!({ "doc": copy.id.0 }));
    assert!(err.contains("discard"), "{err}");
}

/// «Файл › Вернуть к версии» для агента: список версий и возврат к одной из них.
#[test]
fn agent_lists_versions_and_restores_one() {
    let dir = tempfile::tempdir().unwrap();
    let c = console();
    c.workspace().set_versions_folder(Some(dir.path().join("версии")));
    let doc = new_doc(&c);
    let err = call_err(&c, "list_versions", json!({ "doc": doc.0 }));
    assert!(err.contains("save_document"), "у несохранённого версий нет — подсказка: {err}");
    call(&c, "edit", json!({ "ops": [{ "op": "setTitle", "title": "Первая" }] }));
    call(&c, "save_document", json!({ "doc": doc.0, "path": dir.path().join("План.mykey") }));
    call(&c, "edit", json!({ "ops": [{ "op": "setTitle", "title": "Вторая" }] }));
    call(&c, "save_document", json!({ "doc": doc.0 }));

    let list = call(&c, "list_versions", json!({ "doc": doc.0 }));
    let ids: Vec<&str> = list.lines().filter_map(|l| l.split_whitespace().next()).filter(|w| w.chars().all(|ch| ch.is_ascii_digit())).collect();
    assert_eq!(ids.len(), 2, "две версии: {list}");
    let out = call(&c, "restore_version", json!({ "doc": doc.0, "version": ids[1] }));
    assert!(out.contains("restored"), "{out}");
    assert_eq!(c.workspace().read(&doc, |s| s.presentation().title.clone()).unwrap(), "Первая");
    let err = call_err(&c, "restore_version", json!({ "doc": doc.0, "version": "123" }));
    assert!(err.contains("list_versions"), "{err}");
}

/// «Файл › Уменьшить размер файла…» для агента: оценка, копия и уменьшение на месте.
#[test]
fn agent_reduces_file_size_in_place_or_as_a_copy() {
    let dir = tempfile::tempdir().unwrap();
    let img = image::RgbImage::from_fn(800, 400, |x, y| image::Rgb([(x * 7 + y * 13) as u8, (x * y) as u8, (x ^ y) as u8]));
    img.save(dir.path().join("big.png")).unwrap();
    let c = console();
    let doc = new_doc(&c);
    let media = |c: &Console| c.workspace().read(&doc, |s| s.document().referenced_media()).unwrap();
    let out = call(&c, "reduce_file_size", json!({}));
    assert!(out.contains("nothing to reduce"), "{out}");
    let added = c.call(&ToolCall::new("edit", json!({ "ops": [{ "op": "addImage", "slide": 1, "path": "big.png", "frame": [100, 100, 100] }] })).with_cwd(dir.path()));
    assert!(!added.is_error, "{}", added.text());
    let before = media(&c);

    let out = call(&c, "reduce_file_size", json!({ "estimateOnly": true }));
    assert!(out.contains("1 large images") && out.contains("→"), "{out}");
    let copy = dir.path().join("small.mykey");
    let out = call(&c, "reduce_file_size", json!({ "copyPath": copy }));
    assert!(out.contains("unchanged") && copy.exists(), "{out}");
    assert_eq!(media(&c), before, "копия не меняет сам документ");

    let out = call(&c, "reduce_file_size", json!({}));
    assert!(out.contains("1 images reduced"), "{out}");
    assert_ne!(media(&c), before);
    call(&c, "undo", json!({}));
    assert_eq!(media(&c), before, "уменьшение — один шаг отмены");

    // Новые параметры reduce_file_size: обрезка аудио + проверка неверного формата/качества.
    let err_fmt = call_err(&c, "reduce_file_size", json!({ "movieFormat": "vp9" }));
    assert!(err_fmt.contains("movieFormat"), "{err_fmt}");
    let err_q = call_err(&c, "reduce_file_size", json!({ "movieQuality": "360p" }));
    assert!(err_q.contains("movieQuality"), "{err_q}");

    // Обрезанный WAV уменьшается при trimMedia=true и не трогается при trimMedia=false.
    let wav_path = dir.path().join("voice.wav");
    {
        let sr = 16_000u32;
        let frames = (sr * 3) as usize;
        let data_len = (frames * 2) as u32;
        let mut wav = Vec::with_capacity(44 + data_len as usize);
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data_len).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&sr.to_le_bytes());
        wav.extend_from_slice(&(sr * 2).to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_len.to_le_bytes());
        wav.resize(wav.len() + data_len as usize, 0);
        std::fs::write(&wav_path, wav).unwrap();
    }
    let added_audio = c.call(
        &ToolCall::new(
            "edit",
            json!({
                "ops": [
                    { "op": "addAudio", "slide": 1, "path": "voice.wav", "ref": "a" },
                    { "op": "update", "object": "$a", "trimStartMs": 500, "trimEndMs": 1500 }
                ]
            }),
        )
        .with_cwd(dir.path()),
    );
    assert!(!added_audio.is_error, "{}", added_audio.text());

    let no_trim = call(&c, "reduce_file_size", json!({ "shrinkImages": false, "trimMedia": false, "movieFormat": "original", "estimateOnly": true }));
    assert!(no_trim.contains("nothing to reduce"), "{no_trim}");
    let with_trim = call(&c, "reduce_file_size", json!({ "shrinkImages": false, "trimMedia": true, "movieFormat": "original" }));
    assert!(with_trim.contains("1 audio reduced"), "{with_trim}");
}

/// «Файл › Сохранить тему…» для агента: тема в окне выбора, файл темы, новая
/// презентация и смена темы на свою.
#[test]
fn agent_saves_a_theme_and_uses_it() {
    let (themes, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let c = console();
    c.workspace().set_themes_folder(Some(themes.path().to_path_buf()));
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [{ "op": "setTitle", "title": "Бренд" }, { "op": "setTheme", "theme": "ocean" }] }));
    let saved = call(&c, "save_theme", json!({ "doc": doc.0 }));
    assert!(saved.contains("user:Бренд"), "{saved}");
    let file = call(&c, "save_theme", json!({ "doc": doc.0, "path": out.path().join("Бренд") }));
    assert!(out.path().join("Бренд.mykeytheme").exists(), "{file}");

    call(&c, "new_document", json!({ "theme": "user:Бренд" }));
    let made = c.workspace().documents().last().unwrap().id.clone();
    assert_eq!(c.workspace().read(&made, |s| s.presentation().theme.id.0.clone()).unwrap(), "user:Бренд");

    let other = new_doc(&c);
    call(&c, "edit", json!({ "doc": other.0, "ops": [{ "op": "setTheme", "theme": "user:Бренд" }] }));
    assert_eq!(c.workspace().read(&other, |s| s.presentation().theme.id.0.clone()).unwrap(), "user:Бренд");
    let err = call_err(&c, "edit", json!({ "doc": other.0, "ops": [{ "op": "setTheme", "theme": "user:Нет" }] }));
    assert!(err.contains("user:Бренд"), "в ошибке — список тем вместе со своими: {err}");
}

#[test]
fn set_locale_changes_language_and_region_and_checks_codes() {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    assert!(!c.call(&ToolCall::new("new_document", json!({}))).is_error);
    let doc = c.workspace().documents().last().unwrap().id.clone();
    let edit = |ops: Value| c.call(&ToolCall::new("edit", json!({ "ops": ops })));
    let locale = || c.workspace().read(&doc, |s| s.presentation().locale.clone()).unwrap();
    assert!(!edit(json!([{ "op": "setLocale", "language": "de", "region": "at" }])).is_error);
    assert_eq!(locale(), mk_model::DocumentLocale { language: Some("de".into()), region: Some("AT".into()) });
    assert!(!edit(json!([{ "op": "setLocale", "language": "ZH-hans" }])).is_error);
    assert_eq!(locale().language.as_deref(), Some("zh-Hans"));
    for bad in [json!({ "op": "setLocale", "language": "xx" }), json!({ "op": "setLocale", "language": "en", "region": "USA" }), json!({ "op": "setLocale", "language": "system", "region": "US" })] {
        let out = edit(json!([bad]));
        assert!(out.is_error, "{}", out.text());
    }
    let outline = c.call(&ToolCall::new("read", json!({}))).text();
    assert!(outline.contains("locale: zh-Hans (setLocale)"), "{outline}");
    assert!(!edit(json!([{ "op": "setLocale", "language": "system" }])).is_error);
    assert!(locale().is_system());
}

#[test]
fn currency_format_without_symbol_takes_the_document_region_currency() {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    assert!(!c.call(&ToolCall::new("new_document", json!({}))).is_error);
    let doc = c.workspace().documents().last().unwrap().id.clone();
    let edit = |ops: Value| c.call(&ToolCall::new("edit", json!({ "ops": ops })));
    assert!(!edit(json!([{ "op": "setLocale", "language": "ru", "region": "ID" }])).is_error);
    let out = edit(json!([
        { "op": "addSlide", "layout": "blank", "ref": "s" },
        { "op": "addTable", "slide": "$s", "rows": [["1500", "7"]], "ref": "t" },
        { "op": "update", "object": "$t", "cells": [
            { "row": 0, "col": 0, "format": { "type": "currency" } },
            { "row": 0, "col": 1, "format": { "type": "currency", "symbol": "€", "decimals": 2 } }
        ] }
    ]));
    assert!(!out.is_error, "{}", out.text());
    let formats = c.workspace().read(&doc, |s| {
        let slide = s.presentation().slides.last().unwrap().clone();
        slide.objects.iter().find_map(|o| match &o.content {
            mk_model::ObjectContent::Table(t) => Some(t.rows[0].cells.iter().map(|c| c.format.clone()).collect::<Vec<_>>()),
            _ => None,
        })
    }).unwrap().unwrap();
    assert_eq!(formats[0], Some(mk_model::CellFormat::Currency { symbol: "Rp".into(), decimals: 0, thousands: true }), "как у Keynote в Индонезии");
    assert_eq!(formats[1], Some(mk_model::CellFormat::Currency { symbol: "€".into(), decimals: 2, thousands: true }), "явная валюта остаётся");
}

/// «Жалюзи», «Кручение», «Двери», «Перелистывание» (K105): направления и длительности Keynote по умолчанию.
#[test]
fn blinds_twist_doors_page_flip_transitions() {
    use mk_model::{Direction as D, TransitionEffect as E};
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "setSlide", "slide": 1, "transition": "blinds" },
        { "op": "addSlide", "transition": { "effect": "blinds", "direction": "down" } },
        { "op": "addSlide", "transition": "twist" },
        { "op": "addSlide", "transition": { "effect": "twist", "direction": "left", "tilt": 10 } },
        { "op": "addSlide", "transition": "doors" },
        { "op": "addSlide", "transition": "pageFlip" },
        { "op": "addSlide", "transition": { "effect": "pageFlip", "direction": "up" } },
    ] }));
    let got: Vec<(E, u32)> = slides(&c, &doc).iter().map(|s| { let t = s.transition.clone().unwrap(); (t.effect, t.duration_ms) }).collect();
    assert_eq!(
        got,
        vec![
            (E::Blinds { direction: D::Left }, 1000),
            (E::Blinds { direction: D::Down }, 1000),
            (E::Twist { direction: D::Right, tilt: 3.3 }, 1500),
            (E::Twist { direction: D::Left, tilt: 10.0 }, 1500),
            (E::Doors, 1500),
            (E::PageFlip { direction: D::Left }, 1000),
            (E::PageFlip { direction: D::Up }, 1000),
        ]
    );
    let read = call(&c, "read", json!({}));
    assert!(read.contains("blinds down") && read.contains("twist right") && read.contains("twist left tilt 10") && read.contains("doors") && read.contains("pageFlip up"), "{read}");
    let bad = c.call(&ToolCall::new("edit", json!({ "ops": [{ "op": "addSlide", "transition": { "effect": "twist", "direction": "up" } }] })));
    assert!(bad.is_error && bad.text().contains("left or right"), "{}", bad.text());
}

/// «Дверь-вертушка», «Зеркальное отображение», «Отражение», «Со свистом» (K108): направления и длительности Keynote по умолчанию.
#[test]
fn revolving_door_flop_reflection_swoosh_transitions() {
    use mk_model::{Direction as D, SwooshFrom as S, TransitionEffect as E};
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "setSlide", "slide": 1, "transition": "revolvingDoor" },
        { "op": "addSlide", "transition": { "effect": "revolvingDoor", "direction": "right" } },
        { "op": "addSlide", "transition": { "effect": "revolvingDoor", "bounce": false } },
        { "op": "addSlide", "transition": "flop" },
        { "op": "addSlide", "transition": { "effect": "flop", "direction": "left" } },
        { "op": "addSlide", "transition": "reflection" },
        { "op": "addSlide", "transition": "swoosh" },
        { "op": "addSlide", "transition": { "effect": "swoosh", "direction": "center" } },
    ] }));
    let got: Vec<(E, u32)> = slides(&c, &doc).iter().map(|s| { let t = s.transition.clone().unwrap(); (t.effect, t.duration_ms) }).collect();
    assert_eq!(
        got,
        vec![
            (E::RevolvingDoor { direction: D::Left, bounce: true }, 2000),
            (E::RevolvingDoor { direction: D::Right, bounce: true }, 2000),
            (E::RevolvingDoor { direction: D::Left, bounce: false }, 2000),
            (E::Flop { direction: D::Down }, 1000),
            (E::Flop { direction: D::Left }, 1000),
            (E::Reflection { direction: D::Left }, 1500),
            (E::Swoosh { direction: S::Left }, 1000),
            (E::Swoosh { direction: S::Center }, 1000),
        ]
    );
    let read = call(&c, "read", json!({}));
    assert!(read.contains("revolvingDoor right") && read.contains("revolvingDoor left noBounce") && read.contains("flop down") && read.contains("reflection left") && read.contains("swoosh center"), "{read}");
    for bad in [json!({ "effect": "reflection", "direction": "up" }), json!({ "effect": "revolvingDoor", "direction": "down" }), json!({ "effect": "swoosh", "direction": "up" })] {
        let r = c.call(&ToolCall::new("edit", json!({ "ops": [{ "op": "addSlide", "transition": bad }] })));
        assert!(r.is_error, "{}", r.text());
    }
    // «По центру» бывает только у «Со свистом»: у «Зеркального отображения» — внятный отказ со списком сторон.
    let r = c.call(&ToolCall::new("edit", json!({ "ops": [{ "op": "addSlide", "transition": { "effect": "flop", "direction": "center" } }] })));
    assert!(r.is_error && r.text().contains("bad flop direction 'center': down, up, left, right"), "{}", r.text());
}

#[test]
fn mosaic_and_color_planes_transitions() {
    use mk_model::{Direction as D, TransitionEffect as E};
    let c = console();
    let doc = new_doc(&c);
    call(&c, "edit", json!({ "ops": [
        { "op": "setSlide", "slide": 1, "transition": "mosaic" },
        { "op": "addSlide", "transition": { "effect": "mosaic", "direction": "down" } },
        { "op": "addSlide", "transition": "colorPlanes" },
        { "op": "addSlide", "transition": { "effect": "colorPlanes", "direction": "up" } },
    ] }));
    let got: Vec<(E, u32)> = slides(&c, &doc).iter().map(|s| { let t = s.transition.clone().unwrap(); (t.effect, t.duration_ms) }).collect();
    assert_eq!(
        got,
        vec![
            (E::Mosaic { direction: D::Left }, 1000),
            (E::Mosaic { direction: D::Down }, 1000),
            (E::ColorPlanes { direction: D::Right }, 1000),
            (E::ColorPlanes { direction: D::Up }, 1000),
        ]
    );
    let read = call(&c, "read", json!({}));
    assert!(read.contains("mosaic left") && read.contains("mosaic down") && read.contains("colorPlanes right") && read.contains("colorPlanes up"), "{read}");
}

#[cfg(feature = "export")]
#[test]
fn password_protected_keynote_open_and_import_through_agent() {
    use std::io::{Cursor, Write};
    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipWriter};

    // Минимальный валидный .key (один пустой слайд) → зашифрованный .key с подсказкой «ключ».
    fn pb_varint(buf: &mut Vec<u8>, field: u32, mut v: u64) {
        let mut tag = ((field as u64) << 3) | 0;
        loop {
            let b = (tag & 0x7f) as u8;
            tag >>= 7;
            if tag == 0 { buf.push(b); break; } else { buf.push(b | 0x80); }
        }
        loop {
            let b = (v & 0x7f) as u8;
            v >>= 7;
            if v == 0 { buf.push(b); break; } else { buf.push(b | 0x80); }
        }
    }
    fn pb_bytes(buf: &mut Vec<u8>, field: u32, data: &[u8]) {
        let mut tag = ((field as u64) << 3) | 2;
        loop {
            let b = (tag & 0x7f) as u8;
            tag >>= 7;
            if tag == 0 { buf.push(b); break; } else { buf.push(b | 0x80); }
        }
        let mut len = data.len() as u64;
        loop {
            let b = (len & 0x7f) as u8;
            len >>= 7;
            if len == 0 { buf.push(b); break; } else { buf.push(b | 0x80); }
        }
        buf.extend_from_slice(data);
    }
    fn pb_ref(buf: &mut Vec<u8>, field: u32, id: u64) {
        let mut r = Vec::new();
        pb_varint(&mut r, 1, id);
        pb_bytes(buf, field, &r);
    }
    fn iwa_obj(id: u64, ty: u32, payload: &[u8]) -> Vec<u8> {
        let mut mi = Vec::new();
        pb_varint(&mut mi, 1, ty as u64);
        pb_varint(&mut mi, 3, payload.len() as u64);
        let mut ai = Vec::new();
        pb_varint(&mut ai, 1, id);
        pb_bytes(&mut ai, 2, &mi);
        let mut out = Vec::new();
        let mut len = ai.len() as u64;
        loop {
            let b = (len & 0x7f) as u8;
            len >>= 7;
            if len == 0 { out.push(b); break; } else { out.push(b | 0x80); }
        }
        out.extend_from_slice(&ai);
        out.extend_from_slice(payload);
        out
    }
    // Несжатый Snappy literal-блок (< 60 байт): [0x00, len_lo, len_mid, len_hi] + varint(len) + (len-1)<<2 + data.
    // Для надёжности используем короткий документ < 60 байт или просто несколько 40-байтных Snappy-кадров.
    fn pack_iwa_uncompressed(raw: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        for chunk in raw.chunks(40) {
            let mut snap = Vec::new();
            snap.push(chunk.len() as u8);
            snap.push(((chunk.len() - 1) as u8) << 2);
            snap.extend_from_slice(chunk);
            let l = snap.len();
            out.push(0x00);
            out.push((l & 0xff) as u8);
            out.push(((l >> 8) & 0xff) as u8);
            out.push(((l >> 16) & 0xff) as u8);
            out.extend_from_slice(&snap);
        }
        out
    }

    let mut node = Vec::new();
    pb_ref(&mut node, 6, 100);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut stream = Vec::new();
    stream.extend_from_slice(&iwa_obj(1, 1, &doc));
    stream.extend_from_slice(&iwa_obj(2, 2, &show));
    stream.extend_from_slice(&iwa_obj(10, 4, &node));
    stream.extend_from_slice(&iwa_obj(100, 5, &[]));

    let mut plain_buf = Cursor::new(Vec::new());
    {
        let mut zw = ZipWriter::new(&mut plain_buf);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        zw.start_file("Index/Document.iwa", opts).unwrap();
        zw.write_all(&pack_iwa_uncompressed(&stream)).unwrap();
        zw.finish().unwrap();
    }
    let enc_key = mk_interop::keynote::encrypt_keynote_zip_for_test(&plain_buf.into_inner(), "test123", Some("ключ"), 0x42);

    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("locked.key"), &enc_key).unwrap();
    let at = |c: &Console, tool: &str, args: Value| c.call(&ToolCall::new(tool, args).with_cwd(dir.path()));

    let c = console();
    let r_no = at(&c, "open_document", json!({ "path": "locked.key" }));
    assert!(r_no.is_error && r_no.text().contains("password") && r_no.text().contains("(hint: \"ключ\")"), "{}", r_no.text());
    let r_bad = at(&c, "open_document", json!({ "path": "locked.key", "password": "nope" }));
    assert!(r_bad.is_error && r_bad.text().contains("wrong password") && r_bad.text().contains("(hint: \"ключ\")"), "{}", r_bad.text());
    let r_ok = at(&c, "open_document", json!({ "path": "locked.key", "password": "test123" }));
    assert!(
        !r_ok.is_error && r_ok.text().contains("imported") && r_ok.text().contains("Пароль не перенесён"),
        "{}",
        r_ok.text()
    );

    let c2 = console();
    let r_imp = at(&c2, "import", json!({ "path": "locked.key", "password": "test123", "saveAs": "unlocked.mykey" }));
    assert!(
        !r_imp.is_error && dir.path().join("unlocked.mykey").exists() && r_imp.text().contains("Пароль не перенесён"),
        "{}",
        r_imp.text()
    );
}
