//! Линии для агента: кривая, изгиб, прямая обратно.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{LineEnd, ObjectContent, ShapeGeometry};
use mk_render::FontLibrary;

fn console() -> Console {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    let out = c.call(&ToolCall::new("new_document", json!({})));
    assert!(!out.is_error, "{}", out.text());
    c
}

fn edit(c: &Console, ops: Value) -> (bool, String) {
    let out = c.call(&ToolCall::new("edit", json!({ "ops": ops })));
    (out.is_error, out.text())
}

fn shape_id(c: &Console) -> String {
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace()
        .read(&d, |s| s.presentation().slides[0].objects.iter().rev().find(|o| matches!(o.content, ObjectContent::Shape(_))).map(|o| o.id.to_string()))
        .unwrap()
        .expect("фигура на слайде")
}

fn geometry(c: &Console) -> ShapeGeometry {
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace()
        .read(&d, |s| {
            s.presentation().slides[0].objects.iter().rev().find_map(|o| match &o.content {
                ObjectContent::Shape(sh) => Some(sh.geometry.clone()),
                _ => None,
            })
        })
        .unwrap()
        .expect("фигура на слайде")
}

#[test]
fn curve_is_added_bent_and_straightened() {
    let c = console();
    let (err, text) = edit(&c, json!([{ "op": "addShape", "slide": 1, "shape": "curve", "frame": [100, 300, 500] }]));
    assert!(!err, "{text}");
    assert!(matches!(geometry(&c), ShapeGeometry::Line { bend: Some(b), .. } if b > 0.0), "«Кривая» выгнута: {:?}", geometry(&c));

    let id = shape_id(&c);
    let (err, text) = edit(&c, json!([{ "op": "update", "object": id, "shape": { "type": "line", "arrowEnd": true, "bend": -45 } }]));
    assert!(!err, "{text}");
    assert_eq!(geometry(&c), ShapeGeometry::Line { arrow_start: false, arrow_end: true, bend: Some(-45.0), start_head: None, end_head: None, elbow: None, connector: false, offsets: [0.0, 0.0] });

    let (_, read) = {
        let out = c.call(&ToolCall::new("read", json!({ "slides": [1] })));
        (out.is_error, out.text())
    };
    assert!(read.contains("curve(bend -45)"), "read показывает изгиб: {read}");

    let (err, text) = edit(&c, json!([{ "op": "update", "object": id, "shape": { "type": "line", "bend": 0 } }]));
    assert!(!err, "{text}");
    assert_eq!(geometry(&c), ShapeGeometry::Line { arrow_start: false, arrow_end: false, bend: None, start_head: None, end_head: None, elbow: None, connector: false, offsets: [0.0, 0.0] }, "изгиб 0 — прямая");
}

#[test]
fn connection_line_joins_two_objects_and_follows_them() {
    let c = console();
    let (err, text) = edit(
        &c,
        json!([
            { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [100, 100, 200, 100], "ref": "$a" },
            { "op": "addShape", "slide": 1, "shape": "ellipse", "frame": [800, 500, 200, 100], "ref": "$b" },
            { "op": "addShape", "slide": 1, "shape": "line", "connect": ["$a", "$b"] }
        ]),
    );
    assert!(!err, "{text}");
    let line = || {
        let d = c.workspace().documents().last().unwrap().id.clone();
        c.workspace()
            .read(&d, |s| s.presentation().slides[0].objects.iter().find(|o| matches!(&o.content, ObjectContent::Shape(sh) if sh.connection.is_some())).cloned())
            .unwrap()
    };
    let l = line().expect("линия соединена");
    assert!((l.frame.center().0 - 550.0).abs() < 1e-6 && (l.frame.center().1 - 350.0).abs() < 1e-6, "линия между краями: {:?}", l.frame);

    let read = c.call(&ToolCall::new("read", json!({ "slides": [1] }))).text();
    assert!(read.contains("connects"), "read показывает соединение: {read}");

    // Объект сдвинули — линия пошла за ним; connect null — линия простая.
    let ids: Vec<String> = {
        let d = c.workspace().documents().last().unwrap().id.clone();
        c.workspace().read(&d, |s| s.presentation().slides[0].objects.iter().map(|o| o.id.to_string()).collect()).unwrap()
    };
    let n = ids.len();
    let (err, text) = edit(&c, json!([{ "op": "update", "object": ids[n - 2], "frame": [800, 100, 200, 100] }]));
    assert!(!err, "{text}");
    assert!((line().unwrap().frame.rotation).abs() < 1e-6, "линия стала горизонтальной: {:?}", line().unwrap().frame);
    let (err, text) = edit(&c, json!([{ "op": "update", "object": ids[n - 1], "connect": null }]));
    assert!(!err, "{text}");
    assert!(line().is_none());

    let (err, text) = edit(&c, json!([{ "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [0, 0, 10, 10], "connect": [ids[0], ids[1]] }]));
    assert!(err && text.contains("connect"), "соединять можно только линией: {text}");
}

#[test]
fn line_ends_take_every_keynote_kind_and_read_back() {
    let c = console();
    let (err, text) = edit(&c, json!([{ "op": "addShape", "slide": 1, "shape": { "type": "line", "startHead": "circle", "endHead": "openArrow" }, "frame": [100, 300, 500] }]));
    assert!(!err, "{text}");
    assert_eq!(geometry(&c).line_ends(), Some((LineEnd::Circle, LineEnd::OpenArrow)));
    let read = c.call(&ToolCall::new("read", json!({ "slides": [1] }))).text();
    assert!(read.contains("line ends circle→openArrow"), "read называет концы: {read}");

    // Вид главнее флажка; флажок без вида — простая стрелка.
    let id = shape_id(&c);
    let (err, text) = edit(&c, json!([{ "op": "update", "object": id, "shape": { "type": "line", "arrowStart": true, "endHead": "bar" } }]));
    assert!(!err, "{text}");
    assert_eq!(geometry(&c).line_ends(), Some((LineEnd::Arrow, LineEnd::Bar)));

    let (err, text) = edit(&c, json!([{ "op": "update", "object": id, "shape": { "type": "line", "endHead": "spiral" } }]));
    assert!(err && text.contains("invertedArrow"), "неизвестный конец — ошибка со списком: {text}");
}

#[test]
fn open_pen_path_takes_line_ends() {
    let c = console();
    let (err, text) = edit(&c, json!([{ "op": "addShape", "slide": 1, "shape": { "type": "path", "d": "M 0 1 C 0.3 0 0.7 0 1 1", "startHead": "circle", "endHead": "arrow" }, "frame": [100, 300, 500, 200] }]));
    assert!(!err, "{text}");
    assert_eq!(geometry(&c).line_ends(), Some((LineEnd::Circle, LineEnd::Arrow)));
    let read = c.call(&ToolCall::new("read", json!({ "slides": [1] }))).text();
    assert!(read.contains("circle→arrow"), "read называет концы пути: {read}");
    let (err, text) = edit(&c, json!([{ "op": "addShape", "slide": 1, "shape": { "type": "path", "d": "M 0 0 L 1 0 L 0 1 Z", "endHead": "arrow" }, "frame": [100, 300, 500, 200] }]));
    assert!(err && text.contains("open"), "у замкнутого контура концов нет: {text}");
}

#[test]
fn elbow_connection_line_is_added_and_read_back() {
    let c = console();
    let (err, text) = edit(
        &c,
        json!([
            { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [100, 100, 200, 100], "ref": "$a" },
            { "op": "addShape", "slide": 1, "shape": "ellipse", "frame": [800, 500, 200, 100], "ref": "$b" },
            { "op": "addShape", "slide": 1, "shape": "elbow", "connect": ["$a", "$b"] }
        ]),
    );
    assert!(!err, "{text}");
    assert!(matches!(geometry(&c), ShapeGeometry::Line { elbow: Some(_), bend: None, .. }), "угловая: {:?}", geometry(&c));
    // Как у Keynote: соединительная угловая поворачивает посередине пути, а не в конце.
    let ShapeGeometry::Line { elbow: Some(e), .. } = geometry(&c) else { unreachable!() };
    assert_eq!(e.middle, 0.5, "поворот посередине: {e:?}");
    let read = c.call(&ToolCall::new("read", json!({ "slides": [1] }))).text();
    assert!(read.contains("elbow") && read.contains("connects"), "read называет угловую: {read}");

    // Свободная угловая и обратно в прямую.
    let (err, text) = edit(&c, json!([{ "op": "addShape", "slide": 1, "shape": { "type": "elbow", "endHead": "arrow" }, "frame": [100, 300, 200, 100] }]));
    assert!(!err, "{text}");
    assert!(matches!(geometry(&c), ShapeGeometry::Line { elbow: Some(_), .. }));
    assert_eq!(geometry(&c).line_ends(), Some((LineEnd::None, LineEnd::Arrow)));
    let id = shape_id(&c);
    let (err, text) = edit(&c, json!([{ "op": "update", "object": id, "shape": "line" }]));
    assert!(!err, "{text}");
    assert!(matches!(geometry(&c), ShapeGeometry::Line { elbow: None, .. }), "стала прямой");
}

#[test]
fn connection_offset_is_set_and_read_back() {
    // «Сдвиг» Keynote: концы соединительной линии отступают от объектов.
    let c = console();
    let (err, text) = edit(
        &c,
        json!([
            { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [100, 100, 200, 100], "ref": "$a" },
            { "op": "addShape", "slide": 1, "shape": "ellipse", "frame": [800, 100, 200, 100], "ref": "$b" },
            { "op": "addShape", "slide": 1, "shape": "line", "connect": ["$a", "$b"], "connectOffset": [10, 20] }
        ]),
    );
    assert!(!err, "{text}");
    let read = c.call(&ToolCall::new("read", json!({ "slides": [1] }))).text();
    assert!(read.contains("offset 10 20"), "read показывает сдвиг: {read}");
    let id = shape_id(&c);
    let (err, text) = edit(&c, json!([{ "op": "update", "object": id, "connectOffset": [-1, 0] }]));
    assert!(err, "отрицательный сдвиг — ошибка: {text}");
}

#[test]
fn new_line_without_stroke_gets_the_same_look_as_the_line_tool() {
    // Как линия из меню «Фигура» у Keynote и в окне программы: первый акцент темы, 1 пт.
    let c = console();
    let (err, text) = edit(&c, json!([{ "op": "addShape", "slide": 1, "shape": "line", "frame": [100, 300, 500] }]));
    assert!(!err, "{text}");
    let d = c.workspace().documents().last().unwrap().id.clone();
    let (stroke, text) = c
        .workspace()
        .read(&d, |s| {
            let p = s.presentation();
            let stroke = p.slides[0].objects.iter().rev().find_map(|o| match &o.content {
                ObjectContent::Shape(sh) => sh.stroke.clone(),
                _ => None,
            });
            (stroke, p.theme.palette.text)
        })
        .unwrap();
    let stroke = stroke.expect("у линии есть обводка");
    assert_eq!((stroke.color, stroke.width), (text, 2.0));
}

fn connection(c: &Console) -> Option<mk_model::LineConnection> {
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace()
        .read(&d, |s| {
            s.presentation().slides[0].objects.iter().rev().find_map(|o| match &o.content {
                ObjectContent::Shape(sh) if matches!(sh.geometry, ShapeGeometry::Line { .. }) => Some(sh.connection.clone()),
                _ => None,
            })
        })
        .unwrap()
        .flatten()
}

#[test]
fn free_connection_line_keeps_its_offset_and_hands_it_to_the_connection() {
    // Keynote (k25): у свободной соединительной «Сдвиг» вводится и хранится, концы не двигаются;
    // присоединили к объектам — сдвиг тот же.
    let c = console();
    let (err, text) = edit(&c, json!([{ "op": "addShape", "slide": 1, "shape": { "type": "line", "connector": true }, "frame": [100, 300, 500] }]));
    assert!(!err, "{text}");
    let id = shape_id(&c);
    let (err, text) = edit(&c, json!([{ "op": "update", "object": id, "connectOffset": [10, 20] }]));
    assert!(!err, "{text}");
    assert!(matches!(geometry(&c), ShapeGeometry::Line { connector: true, offsets: [10.0, 20.0], .. }), "{:?}", geometry(&c));
    let read = c.call(&ToolCall::new("read", json!({ "slides": [1] }))).text();
    assert!(read.contains("connector offset 10 20"), "read показывает свободную соединительную и сдвиг: {read}");
    let (err, text) = edit(
        &c,
        json!([
            { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [100, 600, 200, 100], "ref": "$a" },
            { "op": "addShape", "slide": 1, "shape": "ellipse", "frame": [800, 600, 200, 100], "ref": "$b" },
            { "op": "update", "object": id, "connect": ["$a", "$b"] }
        ]),
    );
    assert!(!err, "{text}");
    let conn = connection(&c).expect("линия присоединена");
    assert_eq!((conn.start_offset, conn.end_offset), (10.0, 20.0), "сдвиг перешёл в соединение");
    let d = c.workspace().documents().last().unwrap().id.clone();
    let line = c.workspace().read(&d, |s| s.presentation().slides[0].objects.iter().find(|o| o.id.to_string() == id).cloned().unwrap()).unwrap();
    let ObjectContent::Shape(line) = line.content else { panic!("не линия") };
    assert!(matches!(line.geometry, ShapeGeometry::Line { connector: true, offsets: [0.0, 0.0], .. }), "у линии своего сдвига больше нет: {:?}", line.geometry);
}

#[test]
fn plain_line_has_no_offset() {
    // У простой «Линии» Keynote блока «Соединение» нет — и сдвига тоже.
    let c = console();
    let (err, text) = edit(&c, json!([{ "op": "addShape", "slide": 1, "shape": "line", "frame": [100, 300, 500] }]));
    assert!(!err, "{text}");
    let id = shape_id(&c);
    let (err, text) = edit(&c, json!([{ "op": "update", "object": id, "connectOffset": [10, 0] }]));
    assert!(err, "у простой линии сдвиг — ошибка: {text}");
}

#[test]
fn new_look_keeps_a_connection_line_a_connection_line() {
    // Сменили вид на кривую — линия осталась соединительной.
    let c = console();
    let (err, text) = edit(&c, json!([{ "op": "addShape", "slide": 1, "shape": { "type": "line", "connector": true }, "frame": [100, 300, 500] }]));
    assert!(!err, "{text}");
    let id = shape_id(&c);
    let (err, text) = edit(&c, json!([{ "op": "update", "object": id, "connectOffset": [5, 0] }, { "op": "update", "object": id, "shape": { "type": "curve" } }]));
    assert!(!err, "{text}");
    assert!(matches!(geometry(&c), ShapeGeometry::Line { connector: true, offsets: [5.0, 0.0], bend: Some(_), .. }), "{:?}", geometry(&c));
}
