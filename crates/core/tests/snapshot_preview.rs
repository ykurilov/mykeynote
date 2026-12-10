//! Снимок документа для окна съёмки фильма: показ снимает тот же документ, по которому
//! построен план фильма, а правки исходного во время экспорта его не трогают.
use mk_core::*;

fn title(ws: &Workspace, doc: &DocId) -> String {
    ws.read(doc, |s| s.presentation().title.clone()).unwrap()
}

fn set_title(ws: &Workspace, doc: &DocId, t: &str) {
    ws.execute(doc, Command::SetTitle { title: t.into() }, &ExecOptions::new(Origin::User)).unwrap();
}

#[test]
fn снимок_не_меняется_от_правок_исходного_и_закрывается_вместе_с_ним() {
    let ws = Workspace::new();
    let doc = ws.create_document(None);
    set_title(&ws, &doc, "План");
    let document = ws.read(&doc, |s| s.document().clone()).unwrap();

    let snap = ws.open_snapshot_preview(&doc, document).unwrap();
    set_title(&ws, &doc, "Правка во время экспорта");
    assert_eq!(title(&ws, &snap), "План");
    let summary = ws.summary(&snap).unwrap();
    assert!(summary.preview && summary.path.is_none() && !summary.draft);
    assert!(!ws.documents().iter().any(|d| d.id == snap), "в списке документов снимка нет");

    ws.close(&doc).unwrap();
    assert!(matches!(ws.summary(&snap), Err(CoreError::DocumentNotFound(_))));
}

#[test]
fn снимок_неизвестного_документа_ошибка() {
    let ws = Workspace::new();
    let doc = ws.create_document(None);
    let document = ws.read(&doc, |s| s.document().clone()).unwrap();
    assert!(ws.open_snapshot_preview(&DocId("нет".into()), document).is_err());
}
