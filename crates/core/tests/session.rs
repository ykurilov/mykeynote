//! Команды ядра и история отмены на уровне одного документа.
use mk_core::*;
use mk_model::*;
use mk_themes::{default_theme, layout_ids, new_presentation};

fn session() -> Session {
    Session::new(Document { presentation: new_presentation(default_theme()), media: MediaLibrary::default() })
}

fn user() -> ExecOptions {
    ExecOptions::new(Origin::User)
}

fn first_slide(s: &Session) -> SlideId {
    s.presentation().slides[0].id.clone()
}

fn insert_slide(s: &mut Session) -> SlideId {
    let r = s.execute(Command::InsertSlide { index: None, layout: layout_ids::TITLE_BODY.into() }, &user()).unwrap();
    r.result.created_slides[0].clone()
}

fn rect(slide: &SlideId) -> (Command, ObjectId) {
    let o = SlideObject::shape(Frame::new(10.0, 10.0, 100.0, 50.0), ShapeGeometry::Rectangle, Fill::solid(Color::BLACK));
    let id = o.id.clone();
    (Command::InsertObjects { slide: slide.clone(), objects: vec![o], index: None }, id)
}

#[test]
fn insert_slide_from_layout_copies_placeholders_and_reports_created_id() {
    let mut s = session();
    let id = insert_slide(&mut s);
    let p = s.presentation();
    assert_eq!(p.slides.len(), 2);
    let slide = p.slide(&id).unwrap();
    assert_eq!(slide.layout.as_str(), layout_ids::TITLE_BODY);
    let kinds: Vec<_> = slide.objects.iter().map(|o| o.placeholder).collect();
    assert_eq!(kinds, [Some(PlaceholderKind::Title), Some(PlaceholderKind::Subtitle), Some(PlaceholderKind::Body)]);
}

#[test]
fn insert_slide_with_unknown_layout_fails_without_changes() {
    let mut s = session();
    let before = s.presentation().clone();
    let err = s.execute(Command::InsertSlide { index: None, layout: "nope".into() }, &user()).unwrap_err();
    assert!(matches!(err, CoreError::LayoutNotFound(_)));
    assert_eq!(s.presentation(), &before);
    assert!(!s.history().can_undo);
}

#[test]
fn undo_and_redo_restore_exact_states() {
    let mut s = session();
    let v0 = s.presentation().clone();
    insert_slide(&mut s);
    let v1 = s.presentation().clone();
    s.undo().unwrap();
    assert_eq!(s.presentation(), &v0);
    s.redo().unwrap();
    assert_eq!(s.presentation(), &v1);
    assert!(s.undo().is_some());
    assert!(s.undo().is_none(), "больше отменять нечего");
}

#[test]
fn new_command_clears_redo() {
    let mut s = session();
    insert_slide(&mut s);
    s.undo();
    assert!(s.history().can_redo);
    insert_slide(&mut s);
    assert!(!s.history().can_redo);
}

#[test]
fn history_titles_name_the_step_like_keynote() {
    let mut s = session();
    let h = s.history();
    assert_eq!((h.undo_title.as_str(), h.redo_title.as_str()), ("Отменить", "Повторить"), "без шагов — просто «Отменить» и «Повторить»");
    insert_slide(&mut s);
    let h = s.history();
    assert_eq!(h.undo_label.as_deref(), Some("добавление слайда"));
    assert_eq!((h.undo_title.as_str(), h.redo_title.as_str()), ("Отменить добавление слайда", "Повторить"));
    s.undo();
    let h = s.history();
    assert_eq!((h.undo_title.as_str(), h.redo_title.as_str()), ("Отменить", "Повторить добавление слайда"));
}

#[test]
fn history_title_lowercases_a_capitalized_label_but_not_an_abbreviation() {
    assert_eq!(history_title(UNDO, Some("Две фигуры")), "Отменить две фигуры");
    assert_eq!(history_title(REDO, Some("PDF-заметки")), "Повторить PDF-заметки");
    assert_eq!(history_title(UNDO, Some("")), "Отменить");
    assert_eq!(history_title(REDO, None), "Повторить");
}

#[test]
fn history_steps_list_labels_newest_first() {
    let mut s = session();
    let slide = first_slide(&s);
    insert_slide(&mut s);
    let (cmd, _) = rect(&slide);
    s.execute(cmd, &user()).unwrap();
    s.execute(Command::SetSlideSkipped { slide: slide.clone(), skipped: true }, &user()).unwrap();
    s.undo();
    let steps = s.history_steps();
    assert_eq!(steps.undo, vec!["вставку".to_string(), "добавление слайда".to_string()]);
    assert_eq!(steps.redo, vec!["пропуск слайда".to_string()]);
}

#[test]
fn command_labels_are_keynote_nouns() {
    let slide = SlideId::from("s");
    let objs = vec![ObjectId::from("a"), ObjectId::from("b")];
    let label = |c: Command| c.label();
    assert_eq!(label(Command::InsertSlide { index: None, layout: layout_ids::TITLE_BODY.into() }), "добавление слайда");
    assert_eq!(label(Command::DuplicateSlides { slides: vec![slide.clone()] }), "дублирование");
    assert_eq!(label(Command::DeleteSlides { slides: vec![slide.clone()] }), "удаление");
    assert_eq!(label(Command::MoveSlides { slides: vec![slide.clone()], to_index: 0 }), "перемещение слайда");
    assert_eq!(label(Command::MoveSlides { slides: vec![slide.clone(), "t".into()], to_index: 0 }), "перемещение слайдов");
    assert_eq!(label(Command::SetSlideIndent { slide: slide.clone(), indent: 1 }), "перемещение слайда");
    assert_eq!(label(Command::SetSlideSkipped { slide: slide.clone(), skipped: true }), "пропуск слайда");
    assert_eq!(label(Command::InsertObjects { slide: slide.clone(), objects: vec![], index: None }), "вставку");
    assert_eq!(label(Command::DeleteObjects { slide: slide.clone(), objects: objs.clone() }), "удаление");
    assert_eq!(label(Command::SetObjectFrames { slide: slide.clone(), frames: vec![] }), "перемещение");
    assert_eq!(label(Command::AlignObjects { slide: slide.clone(), objects: objs.clone(), edge: AlignEdge::Left }), "выравнивание по левому краю");
    assert_eq!(label(Command::DistributeObjects { slide: slide.clone(), objects: objs.clone(), axis: DistributeAxis::Vertical }), "вертикальное распределение");
    assert_eq!(label(Command::GroupObjects { slide: slide.clone(), objects: objs.clone(), id: None }), "группирование");
    assert_eq!(label(Command::UngroupObjects { slide: slide.clone(), groups: objs.clone() }), "разгруппировку");
}

#[test]
fn coalesced_commands_form_one_undo_step_until_sealed() {
    let mut s = session();
    let slide = first_slide(&s);
    let (cmd, obj) = rect(&slide);
    s.execute(cmd, &user()).unwrap();
    let after_insert = s.presentation().clone();
    let drag = ExecOptions::new(Origin::User).coalesce("drag-1");
    for x in [20.0, 30.0, 40.0] {
        let frames = vec![ObjectFrame { id: obj.clone(), frame: Frame::new(x, 10.0, 100.0, 50.0) }];
        s.execute(Command::SetObjectFrames { slide: slide.clone(), frames }, &drag).unwrap();
    }
    assert_eq!(s.presentation().slide(&slide).unwrap().object(&obj).unwrap().frame.x, 40.0);
    s.undo();
    assert_eq!(s.presentation(), &after_insert, "три шага перетаскивания отменяются разом");

    // После seal тот же ключ начинает новый шаг
    s.redo();
    s.seal_coalescing();
    let frames = vec![ObjectFrame { id: obj.clone(), frame: Frame::new(99.0, 10.0, 100.0, 50.0) }];
    s.execute(Command::SetObjectFrames { slide: slide.clone(), frames }, &drag).unwrap();
    s.undo();
    assert_eq!(s.presentation().slide(&slide).unwrap().object(&obj).unwrap().frame.x, 40.0);
}

#[test]
fn batch_is_atomic_and_one_undo_step() {
    let mut s = session();
    let slide = first_slide(&s);
    let before = s.presentation().clone();
    let (ok, _) = rect(&slide);
    let bad = Command::DeleteObjects { slide: slide.clone(), objects: vec!["missing".into()] };
    let err = s.execute(Command::Batch { label: "Пачка".into(), commands: vec![ok.clone(), bad] }, &user());
    assert!(err.is_err());
    assert_eq!(s.presentation(), &before, "при ошибке ничего не меняется");

    let (ok2, _) = rect(&slide);
    s.execute(Command::Batch { label: "Две фигуры".into(), commands: vec![ok, ok2] }, &user()).unwrap();
    assert_eq!(s.presentation().slide(&slide).unwrap().objects.len(), before.slide(&slide).unwrap().objects.len() + 2);
    assert_eq!(s.history().undo_label.as_deref(), Some("Две фигуры"));
    assert_eq!(s.history().undo_title, "Отменить две фигуры");
    s.undo();
    assert_eq!(s.presentation(), &before);
}

#[test]
fn change_summary_lists_only_touched_slides() {
    let mut s = session();
    let a = first_slide(&s);
    let b = insert_slide(&mut s);
    let (cmd, _) = rect(&b);
    let applied = s.execute(cmd, &user()).unwrap();
    assert_eq!(applied.change.changed_slides, vec![b.clone()]);
    assert!(!applied.change.slide_order_changed);
    assert!(!applied.change.document_changed);

    let applied = s.execute(Command::MoveSlides { slides: vec![b.clone()], to_index: 0 }, &user()).unwrap();
    assert!(applied.change.slide_order_changed);
    assert!(applied.change.changed_slides.is_empty());
    assert_eq!(s.presentation().slides.iter().map(|s| s.id.clone()).collect::<Vec<_>>(), vec![b.clone(), a.clone()]);

    let applied = s.execute(Command::DeleteSlides { slides: vec![a.clone()] }, &user()).unwrap();
    assert_eq!(applied.change.removed_slides, vec![a]);

    let applied = s.execute(Command::SetTitle { title: "Новое".into() }, &user()).unwrap();
    assert!(applied.change.document_changed);
}

#[test]
fn duplicate_slides_gets_new_ids_and_remaps_builds() {
    let mut s = session();
    let slide = first_slide(&s);
    let obj = s.presentation().slides[0].objects[0].id.clone();
    let build = Build { id: BuildId::random(), object: obj.clone(), phase: BuildPhase::In, effect: BuildEffect::Appear, trigger: BuildTrigger::OnClick, duration_ms: 300, delivery: BuildDelivery::AllAtOnce, range: None, text_animation: None };
    s.execute(Command::SetBuilds { slide: slide.clone(), builds: vec![build] }, &user()).unwrap();
    let r = s.execute(Command::DuplicateSlides { slides: vec![slide.clone()] }, &user()).unwrap();
    let copy_id = r.result.created_slides[0].clone();
    let p = s.presentation();
    assert_eq!(p.slide_index(&copy_id), Some(1), "копия сразу после оригинала");
    let copy = p.slide(&copy_id).unwrap();
    assert_ne!(copy.objects[0].id, obj);
    assert_eq!(copy.builds[0].object, copy.objects[0].id);
    assert_ne!(copy.builds[0].id, p.slides[0].builds[0].id);
}

#[test]
fn move_slides_keeps_relative_order() {
    let mut s = session();
    let a = first_slide(&s);
    let b = insert_slide(&mut s);
    let c = insert_slide(&mut s);
    let d = insert_slide(&mut s);
    s.execute(Command::MoveSlides { slides: vec![d.clone(), a.clone()], to_index: 1 }, &user()).unwrap();
    let ids: Vec<_> = s.presentation().slides.iter().map(|s| s.id.clone()).collect();
    assert_eq!(ids, vec![b, a, d, c.clone()]);
    let err = s.execute(Command::MoveSlides { slides: vec![c], to_index: 9 }, &user()).unwrap_err();
    assert!(matches!(err, CoreError::InvalidIndex { .. }));
}

#[test]
fn cannot_delete_every_slide_is_allowed_but_unknown_slide_is_error() {
    let mut s = session();
    let a = first_slide(&s);
    s.execute(Command::DeleteSlides { slides: vec![a.clone()] }, &user()).unwrap();
    assert!(s.presentation().slides.is_empty());
    let err = s.execute(Command::DeleteSlides { slides: vec![a] }, &user()).unwrap_err();
    assert!(matches!(err, CoreError::SlideNotFound(_)));
}

#[test]
fn delete_objects_also_removes_their_builds() {
    let mut s = session();
    let slide = first_slide(&s);
    let obj = s.presentation().slides[0].objects[0].id.clone();
    let build = Build { id: BuildId::random(), object: obj.clone(), phase: BuildPhase::In, effect: BuildEffect::Appear, trigger: BuildTrigger::OnClick, duration_ms: 300, delivery: BuildDelivery::AllAtOnce, range: None, text_animation: None };
    s.execute(Command::SetBuilds { slide: slide.clone(), builds: vec![build] }, &user()).unwrap();
    s.execute(Command::DeleteObjects { slide: slide.clone(), objects: vec![obj] }, &user()).unwrap();
    assert!(s.presentation().slide(&slide).unwrap().builds.is_empty());
}

#[test]
fn set_builds_rejects_unknown_objects() {
    let mut s = session();
    let slide = first_slide(&s);
    let build = Build { id: BuildId::random(), object: "ghost".into(), phase: BuildPhase::In, effect: BuildEffect::Appear, trigger: BuildTrigger::OnClick, duration_ms: 300, delivery: BuildDelivery::AllAtOnce, range: None, text_animation: None };
    let err = s.execute(Command::SetBuilds { slide, builds: vec![build] }, &user()).unwrap_err();
    assert!(matches!(err, CoreError::ObjectNotFound(_)));
}

#[test]
fn update_objects_replaces_by_id_and_rejects_unknown() {
    let mut s = session();
    let slide = first_slide(&s);
    let mut obj = s.presentation().slides[0].objects[0].clone();
    obj.text_content_mut().unwrap().body = TextBody::plain("Новый заголовок");
    s.execute(Command::UpdateObjects { slide: slide.clone(), objects: vec![obj.clone()] }, &user()).unwrap();
    assert_eq!(s.presentation().slide(&slide).unwrap().object(&obj.id).unwrap().text_content().unwrap().body.text(), "Новый заголовок");
    obj.id = "ghost".into();
    assert!(s.execute(Command::UpdateObjects { slide, objects: vec![obj] }, &user()).is_err());
}

#[test]
fn insert_objects_rejects_duplicate_ids_and_unknown_media() {
    let mut s = session();
    let slide = first_slide(&s);
    let existing = s.presentation().slides[0].objects[0].clone();
    let err = s.execute(Command::InsertObjects { slide: slide.clone(), objects: vec![existing], index: None }, &user()).unwrap_err();
    assert!(matches!(err, CoreError::DuplicateId(_)));

    let img = SlideObject::image(Frame::new(0.0, 0.0, 10.0, 10.0), MediaId::for_bytes(b"nope"));
    let err = s.execute(Command::InsertObjects { slide: slide.clone(), objects: vec![img], index: None }, &user()).unwrap_err();
    assert!(matches!(err, CoreError::MediaNotFound(_)));

    let media = s.add_media(tiny_png()).unwrap();
    assert_eq!(media.pixel_size, Some((1, 1)));
    let img = SlideObject::image(Frame::new(0.0, 0.0, 10.0, 10.0), media.id.clone());
    s.execute(Command::InsertObjects { slide, objects: vec![img], index: Some(0) }, &user()).unwrap();
    assert!(matches!(s.presentation().slides[0].objects[0].content, ObjectContent::Image(_)));
}

#[test]
fn move_objects_changes_layer_order() {
    let mut s = session();
    let slide = first_slide(&s);
    let (c1, r1) = rect(&slide);
    s.execute(c1, &user()).unwrap();
    // r1 сейчас сверху; отправить вниз
    s.execute(Command::MoveObjects { slide: slide.clone(), objects: vec![r1.clone()], to_index: 0 }, &user()).unwrap();
    assert_eq!(s.presentation().slide(&slide).unwrap().objects[0].id, r1);
}

#[test]
fn set_theme_replaces_theme_and_marks_document_changed() {
    let mut s = session();
    let black = mk_themes::theme_by_id("black").unwrap();
    // Образцы фото новой темы кладутся в документ до смены, как в Workspace::change_theme.
    for entry in mk_themes::theme_media(&black) {
        s.add_prepared_media(entry);
    }
    let applied = s.execute(Command::SetTheme { theme: black }, &user()).unwrap();
    assert!(applied.change.document_changed);
    assert_eq!(s.presentation().theme.id.as_str(), "black");
    s.undo();
    assert_eq!(s.presentation().theme.id.as_str(), "white");
}

#[test]
fn slide_properties_commands() {
    let mut s = session();
    let slide = first_slide(&s);
    let t = Transition { effect: TransitionEffect::Dissolve, duration_ms: 400, trigger: TransitionTrigger::OnClick };
    let cmds = vec![
        Command::SetNotes { slide: slide.clone(), notes: "Сказать про цифры".into(), body: None },
        Command::SetTransition { slide: slide.clone(), transition: Some(t.clone()) },
        Command::SetSlideBackground { slide: slide.clone(), background: Some(Fill::solid(Color::rgb(1, 1, 1))) },
        Command::SetSlideSkipped { slide: slide.clone(), skipped: true },
        Command::SetSlideLayout { slide: slide.clone(), layout: layout_ids::BLANK.into() },
    ];
    for c in cmds {
        s.execute(c, &user()).unwrap();
    }
    let sl = s.presentation().slide(&slide).unwrap();
    assert_eq!(sl.notes, "Сказать про цифры");
    assert_eq!(sl.transition, Some(t));
    assert!(sl.skipped);
    assert_eq!(sl.layout.as_str(), layout_ids::BLANK);
    assert!(sl.background.is_some());
}

#[test]
fn dirty_flag_follows_saved_state_through_undo() {
    let mut s = session();
    assert!(!s.is_dirty());
    insert_slide(&mut s);
    assert!(s.is_dirty());
    s.mark_saved();
    assert!(!s.is_dirty());
    s.undo();
    assert!(s.is_dirty());
    s.redo();
    assert!(!s.is_dirty());
}

#[test]
fn revision_grows_on_every_change_including_undo() {
    let mut s = session();
    let r0 = s.revision();
    insert_slide(&mut s);
    let r1 = s.revision();
    s.undo();
    let r2 = s.revision();
    assert!(r0 < r1 && r1 < r2);
}

#[test]
fn commands_have_stable_json_shape() {
    let json = r#"{"type":"setObjectFrames","slide":"s_1","frames":[{"id":"o_1","frame":{"x":1,"y":2,"width":3,"height":4}}]}"#;
    let c: Command = serde_json::from_str(json).unwrap();
    assert!(matches!(c, Command::SetObjectFrames { .. }));
    let c = Command::InsertSlide { index: Some(2), layout: "title".into() };
    assert_eq!(serde_json::to_value(&c).unwrap(), serde_json::json!({"type":"insertSlide","index":2,"layout":"title"}));
}

pub fn tiny_png() -> Vec<u8> {
    // 1x1 прозрачный PNG
    vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06,
        0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D,
        0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ]
}

#[test]
fn before_last_step_is_the_document_before_a_coalesced_step() {
    let mut s = session();
    assert!(s.before_last_step().is_none());
    let start = s.presentation().title.clone();
    let typing = ExecOptions::new(Origin::User).coalesce("t".to_string());
    s.execute(Command::SetTitle { title: "А".into() }, &typing).unwrap();
    s.execute(Command::SetTitle { title: "АБ".into() }, &typing).unwrap();
    assert_eq!(s.before_last_step().unwrap().title, start, "склеенный шаг — до его начала");
    s.execute(Command::SetTitle { title: "В".into() }, &user()).unwrap();
    assert_eq!(s.before_last_step().unwrap().title, "АБ");
}
