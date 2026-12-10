//! Несколько документов, файлы и события изменений.
use std::sync::{Arc, Mutex};

use mk_core::*;

use mk_themes::layout_ids;

fn collect_events(ws: &Workspace) -> Arc<Mutex<Vec<WorkspaceEvent>>> {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = events.clone();
    ws.subscribe(move |e| sink.lock().unwrap().push(e.clone()));
    events
}

#[test]
fn change_from_agent_is_broadcast_to_subscribers_with_origin() {
    let ws = Workspace::new();
    let doc = ws.create_document(None);
    let events = collect_events(&ws);
    ws.execute(&doc, Command::InsertSlide { index: None, layout: layout_ids::BLANK.into() }, &ExecOptions::new(Origin::Agent)).unwrap();
    let events = events.lock().unwrap();
    let changed = events.iter().find_map(|e| match e {
        WorkspaceEvent::DocumentChanged(c) => Some(c.clone()),
        _ => None,
    });
    let changed = changed.expect("событие изменения");
    assert_eq!(changed.doc, doc);
    assert_eq!(changed.origin, Origin::Agent);
    assert_eq!(changed.change.changed_slides.len(), 1);
    assert!(changed.history.can_undo);
    assert!(changed.dirty);
}

#[test]
fn undo_emits_change_event() {
    let ws = Workspace::new();
    let doc = ws.create_document(None);
    ws.execute(&doc, Command::SetTitle { title: "А".into() }, &ExecOptions::new(Origin::User)).unwrap();
    let events = collect_events(&ws);
    assert!(ws.undo(&doc, Origin::User).unwrap().is_some());
    assert!(matches!(events.lock().unwrap().last(), Some(WorkspaceEvent::DocumentChanged(c)) if c.origin == Origin::User && c.change.document_changed));
}

#[test]
fn unsubscribed_listener_gets_nothing() {
    let ws = Workspace::new();
    let doc = ws.create_document(None);
    let events = Arc::new(Mutex::new(0));
    let sink = events.clone();
    let sub = ws.subscribe(move |_| *sink.lock().unwrap() += 1);
    ws.unsubscribe(sub);
    ws.execute(&doc, Command::SetTitle { title: "x".into() }, &ExecOptions::new(Origin::User)).unwrap();
    assert_eq!(*events.lock().unwrap(), 0);
}

#[test]
fn listener_may_read_workspace_without_deadlock() {
    let ws = Workspace::new();
    let doc = ws.create_document(None);
    let ws2 = ws.clone();
    let seen = Arc::new(Mutex::new(0usize));
    let sink = seen.clone();
    ws.subscribe(move |e| {
        if let WorkspaceEvent::DocumentChanged(c) = e {
            let n = ws2.read(&c.doc, |s| s.presentation().slides.len()).unwrap();
            *sink.lock().unwrap() = n;
        }
    });
    ws.execute(&doc, Command::InsertSlide { index: None, layout: layout_ids::BLANK.into() }, &ExecOptions::new(Origin::User)).unwrap();
    assert_eq!(*seen.lock().unwrap(), 2);
}

#[test]
fn save_and_open_roundtrip_through_workspace() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("deck.mykey");
    let ws = Workspace::new();
    let doc = ws.create_document(None);
    ws.execute(&doc, Command::SetTitle { title: "Квартальный отчёт".into() }, &ExecOptions::new(Origin::User)).unwrap();
    let events = collect_events(&ws);
    ws.save(&doc, Some(path.clone()), Origin::User).unwrap();
    assert!(!ws.summary(&doc).unwrap().dirty);
    assert!(events.lock().unwrap().iter().any(|e| matches!(e, WorkspaceEvent::DocumentSaved { .. })));

    let ws2 = Workspace::new();
    let opened = ws2.open_file(&path, Origin::User).unwrap();
    let summary = ws2.summary(&opened).unwrap();
    assert_eq!(summary.title, "Квартальный отчёт");
    assert_eq!(summary.path.as_deref(), Some(path.canonicalize().unwrap().to_str().unwrap()));
    assert!(!summary.dirty);
    // Повторное открытие того же файла возвращает тот же документ
    assert_eq!(ws2.open_file(&path, Origin::User).unwrap(), opened);
}

#[test]
fn save_without_path_for_new_document_is_error() {
    let ws = Workspace::new();
    let doc = ws.create_document(None);
    assert!(matches!(ws.save(&doc, None, Origin::User), Err(CoreError::NoPath)));
}

#[test]
fn unknown_document_is_error() {
    let ws = Workspace::new();
    let err = ws.execute(&DocId("d404".into()), Command::SetTitle { title: "x".into() }, &ExecOptions::new(Origin::User)).unwrap_err();
    assert!(matches!(err, CoreError::DocumentNotFound(_)));
}

#[test]
fn documents_are_listed_and_closed() {
    let ws = Workspace::new();
    let a = ws.create_document(None);
    let b = ws.create_document(Some(mk_themes::theme_by_id("black").unwrap()));
    assert_eq!(ws.documents().len(), 2);
    let events = collect_events(&ws);
    ws.close(&a).unwrap();
    assert_eq!(ws.documents().iter().map(|d| d.id.clone()).collect::<Vec<_>>(), vec![b]);
    assert!(matches!(events.lock().unwrap().last(), Some(WorkspaceEvent::DocumentClosed { .. })));
}

#[test]
fn errors_serialize_with_code_for_ipc() {
    let e = CoreError::SlideNotFound("s_1".into());
    let v = serde_json::to_value(&e).unwrap();
    assert_eq!(v["code"], "slideNotFound");
    assert!(v["message"].as_str().unwrap().contains("s_1"));
}

#[test]
fn add_document_opens_ready_document_without_history() {
    let ws = Workspace::new();
    let events = collect_events(&ws);
    let mut presentation = mk_themes::new_presentation(mk_themes::default_theme());
    presentation.title = "Импорт".into();
    let mut media = mk_model::MediaLibrary::default();
    let id = media.insert(vec![1, 2, 3], "image/png", None);
    let doc = ws.add_document(mk_model::Document { presentation, media }, Origin::User);
    let summary = ws.summary(&doc).unwrap();
    assert_eq!(summary.title, "Импорт");
    assert!(!summary.history.can_undo);
    assert!(summary.path.is_none());
    assert!(ws.read(&doc, |s| s.document().media.contains(&id)).unwrap());
    assert!(events.lock().unwrap().iter().any(|e| matches!(e, WorkspaceEvent::DocumentOpened { doc: d, .. } if d == &doc)));
}

#[test]
fn document_created_by_agent_is_announced_with_agent_origin() {
    let ws = Workspace::new();
    let events = collect_events(&ws);
    let doc = ws.create_document_as(None, Origin::Agent);
    assert!(matches!(events.lock().unwrap().last(), Some(WorkspaceEvent::DocumentOpened { doc: d, origin: Origin::Agent, .. }) if *d == doc));
}

#[test]
fn old_file_without_style_grids_gets_them_from_its_builtin_theme() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("old.mykey");
    let mut doc = mk_model::Document { presentation: mk_themes::new_presentation(mk_themes::default_theme()), media: Default::default() };
    let theme = std::sync::Arc::make_mut(&mut doc.presentation.theme);
    theme.shape_styles.clear();
    theme.text_box_styles.clear();
    theme.table_styles.clear();
    mk_format::save_to_path(&doc, &path).unwrap();

    let ws = Workspace::new();
    let id = ws.open_file(&path, Origin::User).unwrap();
    let (shapes, texts, tables) = ws.read(&id, |s| { let t = &s.presentation().theme; (t.shape_styles.len(), t.text_box_styles.len(), t.table_styles.len()) }).unwrap();
    assert_eq!((shapes, texts, tables), (12, 12, 12));
}

#[test]
fn old_file_without_theme_image_styles_gets_the_set_of_its_builtin_theme() {
    // Файл до наборов стилей изображений по темам: тема известна по id — её набор, как у нового документа той же темы.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("old-black.mykey");
    let black = mk_themes::theme_by_id("black").unwrap();
    let expected = black.theme_styles(mk_model::ObjectStyleGrid::Image);
    let mut doc = mk_model::Document { presentation: mk_themes::new_presentation(black), media: Default::default() };
    std::sync::Arc::make_mut(&mut doc.presentation.theme).theme_image_styles.clear();
    mk_format::save_to_path(&doc, &path).unwrap();
    let ws = Workspace::new();
    let id = ws.open_file(&path, Origin::User).unwrap();
    let got = ws.read(&id, |s| s.presentation().theme.theme_styles(mk_model::ObjectStyleGrid::Image)).unwrap();
    assert_eq!(got, expected);
    assert_ne!(got, mk_model::builtin_image_styles());
}

#[test]
fn old_file_with_first_page_of_shape_styles_gets_the_second_page() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("old6.mykey");
    let mut doc = mk_model::Document { presentation: mk_themes::new_presentation(mk_themes::default_theme()), media: Default::default() };
    std::sync::Arc::make_mut(&mut doc.presentation.theme).shape_styles.truncate(6);
    mk_format::save_to_path(&doc, &path).unwrap();
    let ws = Workspace::new();
    let id = ws.open_file(&path, Origin::User).unwrap();
    assert_eq!(ws.read(&id, |s| s.presentation().theme.shape_styles.len()).unwrap(), 12);
}

#[test]
fn deleted_theme_styles_stay_deleted_after_reopening() {
    // Как у Keynote: «Удалить стиль» у стилей темы. Удалённые не возвращаются из встроенной темы.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("deleted.mykey");
    let mut doc = mk_model::Document { presentation: mk_themes::new_presentation(mk_themes::default_theme()), media: Default::default() };
    let theme = std::sync::Arc::make_mut(&mut doc.presentation.theme);
    let six = theme.shape_styles[..6].to_vec();
    theme.set_styles(mk_model::ObjectStyleGrid::Shape, false, six);
    theme.set_styles(mk_model::ObjectStyleGrid::TextBox, false, vec![]);
    mk_format::save_to_path(&doc, &path).unwrap();
    let ws = Workspace::new();
    let id = ws.open_file(&path, Origin::User).unwrap();
    let lens = ws.read(&id, |s| { let t = &s.presentation().theme; (t.shape_styles.len(), t.text_box_styles.len()) }).unwrap();
    assert_eq!(lens, (6, 0));
}

#[test]
fn old_document_opens_with_its_own_table_styles_and_table_look() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("old-tables.mykey");
    let mut doc = mk_model::Document { presentation: mk_themes::new_presentation(mk_themes::default_theme()), media: Default::default() };
    // Сетка стилей прежней версии темы: другой порядок, первый стиль — синий.
    std::sync::Arc::make_mut(&mut doc.presentation.theme).table_styles.reverse();
    let saved = doc.presentation.theme.table_styles.clone();
    mk_format::save_to_path(&doc, &path).unwrap();
    let ws = Workspace::new();
    let id = ws.open_file(&path, Origin::User).unwrap();
    assert_eq!(ws.read(&id, |s| s.presentation().theme.table_styles.clone()).unwrap(), saved);
}

/// Файл со слайдом, на котором таблица `=СЛЧИС()`.
fn file_with_random_number(dir: &std::path::Path, name: &str) -> std::path::PathBuf {
    use mk_model::*;
    let mut doc = Document { presentation: mk_themes::new_presentation(mk_themes::default_theme()), media: Default::default() };
    let table = TableObject::new(vec![100.0], vec![TableRow { height: 40.0, cells: vec![TableCell::new("=СЛЧИС()")] }]);
    let frame = Frame { x: 0.0, y: 0.0, width: 100.0, height: 40.0, rotation: 0.0 };
    std::sync::Arc::make_mut(&mut doc.presentation.slides[0]).objects.push(SlideObject::new(frame, ObjectContent::Table(table)));
    let path = dir.join(name);
    mk_format::save_to_path(&doc, &path).unwrap();
    path
}

/// Случайное число из таблицы первого слайда.
fn random_number(p: &mk_model::Presentation) -> String {
    let o = p.slides[0].objects.iter().find(|o| matches!(o.content, mk_model::ObjectContent::Table(_))).unwrap();
    let mk_model::ObjectContent::Table(t) = &o.content else { unreachable!() };
    t.values_in(&o.id, p).text(t, 0, 0)
}

#[test]
fn opening_another_document_keeps_random_numbers_of_the_open_ones_like_keynote() {
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (file_with_random_number(dir.path(), "a.mykey"), file_with_random_number(dir.path(), "b.mykey"));
    let ws = Workspace::new();
    let first = ws.open_file(&a, Origin::User).unwrap();
    let before = ws.read(&first, |s| random_number(s.presentation())).unwrap();
    let second = ws.open_file(&b, Origin::User).unwrap();
    assert_eq!(ws.read(&first, |s| random_number(s.presentation())).unwrap(), before, "СЛЧИС в первом документе сменился");
    // Копия для отрисовки и выгрузки считает в миг своего документа.
    assert_eq!(random_number(&ws.snapshot(&first).unwrap().presentation), before);
    // У второго документа свой миг открытия — свои случайные числа.
    assert_ne!(ws.read(&second, |s| random_number(s.presentation())).unwrap(), before);
}

#[test]
fn computed_change_reads_and_applies_under_one_lock() {
    let ws = Workspace::new();
    let doc = ws.create_document(None);
    let opts = ExecOptions::new(Origin::User);
    ws.execute(&doc, Command::SetTitle { title: "А".into() }, &opts).unwrap();
    let applied = ws.execute_computed(&doc, &opts, |s| Some(Command::SetTitle { title: format!("{}!", s.presentation().title) })).unwrap();
    assert!(applied.is_some());
    assert_eq!(ws.read(&doc, |s| s.presentation().title.clone()).unwrap(), "А!");

    // Нечего менять — ни шага истории, ни события.
    let events = collect_events(&ws);
    let revision = ws.read(&doc, |s| s.revision()).unwrap();
    assert!(ws.execute_computed(&doc, &opts, |_| None).unwrap().is_none());
    assert_eq!(ws.read(&doc, |s| s.revision()).unwrap(), revision);
    assert!(events.lock().unwrap().is_empty());
}
