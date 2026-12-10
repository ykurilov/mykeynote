//! Выравнивание, распределение, группы, «Оформление» слайда, настройки показа.
use mk_core::*;
use mk_model::*;
use mk_themes::{default_theme, layout_ids, new_presentation};

fn session() -> Session {
    Session::new(Document { presentation: new_presentation(default_theme()), media: MediaLibrary::default() })
}

fn user() -> ExecOptions {
    ExecOptions::new(Origin::User)
}

fn blank_slide(s: &mut Session) -> SlideId {
    let r = s.execute(Command::InsertSlide { index: None, layout: layout_ids::BLANK.into() }, &user()).unwrap();
    r.result.created_slides[0].clone()
}

fn add_rects(s: &mut Session, slide: &SlideId, frames: &[Frame]) -> Vec<ObjectId> {
    let objects: Vec<_> = frames.iter().map(|f| SlideObject::shape(*f, ShapeGeometry::Rectangle, Fill::solid(Color::BLACK))).collect();
    let ids = objects.iter().map(|o| o.id.clone()).collect();
    s.execute(Command::InsertObjects { slide: slide.clone(), objects, index: None }, &user()).unwrap();
    ids
}

fn frame_of(s: &Session, slide: &SlideId, id: &ObjectId) -> Frame {
    s.presentation().slide(slide).unwrap().object(id).unwrap().frame
}

#[test]
fn align_left_moves_objects_to_leftmost_edge_in_one_undo_step() {
    let mut s = session();
    let sl = blank_slide(&mut s);
    let ids = add_rects(&mut s, &sl, &[Frame::new(100.0, 10.0, 50.0, 50.0), Frame::new(300.0, 200.0, 80.0, 40.0)]);
    s.execute(Command::AlignObjects { slide: sl.clone(), objects: ids.clone(), edge: AlignEdge::Left }, &user()).unwrap();
    assert_eq!(frame_of(&s, &sl, &ids[1]).x, 100.0);
    assert_eq!(frame_of(&s, &sl, &ids[1]).y, 200.0);
    s.undo().unwrap();
    assert_eq!(frame_of(&s, &sl, &ids[1]).x, 300.0);
}

#[test]
fn align_center_and_bottom_use_selection_bounds() {
    let mut s = session();
    let sl = blank_slide(&mut s);
    let ids = add_rects(&mut s, &sl, &[Frame::new(0.0, 0.0, 100.0, 100.0), Frame::new(200.0, 300.0, 40.0, 20.0)]);
    s.execute(Command::AlignObjects { slide: sl.clone(), objects: ids.clone(), edge: AlignEdge::Center }, &user()).unwrap();
    // Границы выделения по x: 0..240, центр 120.
    assert_eq!(frame_of(&s, &sl, &ids[0]).x, 70.0);
    assert_eq!(frame_of(&s, &sl, &ids[1]).x, 100.0);
    s.execute(Command::AlignObjects { slide: sl.clone(), objects: ids.clone(), edge: AlignEdge::Bottom }, &user()).unwrap();
    assert_eq!(frame_of(&s, &sl, &ids[0]).y, 220.0);
    assert_eq!(frame_of(&s, &sl, &ids[1]).y, 300.0);
}

#[test]
fn align_single_object_aligns_to_slide() {
    let mut s = session();
    let sl = blank_slide(&mut s);
    let ids = add_rects(&mut s, &sl, &[Frame::new(100.0, 100.0, 200.0, 100.0)]);
    let size = s.presentation().slide_size;
    s.execute(Command::AlignObjects { slide: sl.clone(), objects: ids.clone(), edge: AlignEdge::Right }, &user()).unwrap();
    assert_eq!(frame_of(&s, &sl, &ids[0]).x, size.width - 200.0);
    s.execute(Command::AlignObjects { slide: sl.clone(), objects: ids.clone(), edge: AlignEdge::Middle }, &user()).unwrap();
    assert_eq!(frame_of(&s, &sl, &ids[0]).y, (size.height - 100.0) / 2.0);
}

#[test]
fn distribute_horizontally_makes_equal_gaps_keeping_outer_objects() {
    let mut s = session();
    let sl = blank_slide(&mut s);
    let ids = add_rects(&mut s, &sl, &[Frame::new(0.0, 0.0, 10.0, 10.0), Frame::new(500.0, 0.0, 30.0, 10.0), Frame::new(20.0, 50.0, 20.0, 10.0)]);
    s.execute(Command::DistributeObjects { slide: sl.clone(), objects: ids.clone(), axis: DistributeAxis::Horizontal }, &user()).unwrap();
    // Слева направо: [0], [2], [1]. Пространство 0..530, объекты 60 — промежутки по 235.
    assert_eq!(frame_of(&s, &sl, &ids[0]).x, 0.0);
    assert_eq!(frame_of(&s, &sl, &ids[2]).x, 245.0);
    assert_eq!(frame_of(&s, &sl, &ids[1]).x, 500.0);
    assert_eq!(frame_of(&s, &sl, &ids[2]).y, 50.0);
}

#[test]
fn distribute_needs_three_objects() {
    let mut s = session();
    let sl = blank_slide(&mut s);
    let ids = add_rects(&mut s, &sl, &[Frame::new(0.0, 0.0, 10.0, 10.0), Frame::new(50.0, 0.0, 10.0, 10.0)]);
    let err = s.execute(Command::DistributeObjects { slide: sl, objects: ids, axis: DistributeAxis::Vertical }, &user()).unwrap_err();
    assert!(matches!(err, CoreError::Invalid(_)));
}

#[test]
fn group_replaces_members_with_group_at_topmost_position() {
    let mut s = session();
    let sl = blank_slide(&mut s);
    let ids = add_rects(&mut s, &sl, &[Frame::new(10.0, 20.0, 50.0, 50.0), Frame::new(500.0, 0.0, 10.0, 10.0), Frame::new(100.0, 200.0, 40.0, 30.0)]);
    let r = s.execute(Command::GroupObjects { slide: sl.clone(), objects: vec![ids[0].clone(), ids[2].clone()], id: None }, &user()).unwrap();
    let gid = r.result.created_objects[0].clone();
    let slide = s.presentation().slide(&sl).unwrap();
    assert_eq!(slide.objects.len(), 2);
    assert_eq!(slide.objects[0].id, ids[1]);
    let g = &slide.objects[1];
    assert_eq!(g.id, gid);
    assert_eq!(g.frame, Frame::new(10.0, 20.0, 130.0, 210.0));
    let ObjectContent::Group(group) = &g.content else { panic!("не группа") };
    let inner: Vec<_> = group.objects.iter().map(|o| o.id.clone()).collect();
    assert_eq!(inner, vec![ids[0].clone(), ids[2].clone()]);
}

#[test]
fn group_needs_two_objects() {
    let mut s = session();
    let sl = blank_slide(&mut s);
    let ids = add_rects(&mut s, &sl, &[Frame::new(0.0, 0.0, 10.0, 10.0)]);
    assert!(matches!(s.execute(Command::GroupObjects { slide: sl, objects: ids, id: None }, &user()).unwrap_err(), CoreError::Invalid(_)));
}

#[test]
fn group_retargets_builds_of_members_to_group() {
    let mut s = session();
    let sl = blank_slide(&mut s);
    let ids = add_rects(&mut s, &sl, &[Frame::new(0.0, 0.0, 10.0, 10.0), Frame::new(50.0, 0.0, 10.0, 10.0)]);
    let build = |o: &ObjectId| Build {
        id: BuildId::random(),
        object: o.clone(),
        phase: BuildPhase::In,
        effect: BuildEffect::Appear,
        trigger: BuildTrigger::OnClick,
        duration_ms: 500,
        delivery: BuildDelivery::AllAtOnce,
        range: None,
        text_animation: None,
    };
    s.execute(Command::SetBuilds { slide: sl.clone(), builds: vec![build(&ids[0]), build(&ids[1])] }, &user()).unwrap();
    let gid = s.execute(Command::GroupObjects { slide: sl.clone(), objects: ids, id: None }, &user()).unwrap().result.created_objects[0].clone();
    let builds = &s.presentation().slide(&sl).unwrap().builds;
    assert_eq!(builds.len(), 1);
    assert_eq!(builds[0].object, gid);
}

#[test]
fn moving_and_resizing_group_transforms_members() {
    let mut s = session();
    let sl = blank_slide(&mut s);
    let ids = add_rects(&mut s, &sl, &[Frame::new(0.0, 0.0, 50.0, 50.0), Frame::new(50.0, 50.0, 50.0, 50.0)]);
    let gid = s.execute(Command::GroupObjects { slide: sl.clone(), objects: ids.clone(), id: None }, &user()).unwrap().result.created_objects[0].clone();
    s.execute(Command::SetObjectFrames { slide: sl.clone(), frames: vec![ObjectFrame { id: gid.clone(), frame: Frame::new(100.0, 100.0, 200.0, 100.0) }] }, &user()).unwrap();
    let g = s.presentation().slide(&sl).unwrap().object(&gid).unwrap().clone();
    let ObjectContent::Group(group) = &g.content else { panic!() };
    assert_eq!(group.objects[0].frame, Frame::new(100.0, 100.0, 100.0, 50.0));
    assert_eq!(group.objects[1].frame, Frame::new(200.0, 150.0, 100.0, 50.0));

    // То же через UpdateObjects (поля «Размер» и «Позиция» в инспекторе).
    let mut moved = g.clone();
    moved.frame.x = 0.0;
    s.execute(Command::UpdateObjects { slide: sl.clone(), objects: vec![moved] }, &user()).unwrap();
    let g = s.presentation().slide(&sl).unwrap().object(&gid).unwrap().clone();
    let ObjectContent::Group(group) = &g.content else { panic!() };
    assert_eq!(group.objects[1].frame.x, 100.0);
}

#[test]
fn ungroup_puts_members_back_with_group_transform_and_reports_them() {
    let mut s = session();
    let sl = blank_slide(&mut s);
    let ids = add_rects(&mut s, &sl, &[Frame::new(0.0, 0.0, 50.0, 50.0), Frame::new(150.0, 0.0, 50.0, 50.0)]);
    let gid = s.execute(Command::GroupObjects { slide: sl.clone(), objects: ids.clone(), id: None }, &user()).unwrap().result.created_objects[0].clone();
    // Повернуть группу на 180°: члены меняются местами и сами поворачиваются.
    let mut g = s.presentation().slide(&sl).unwrap().object(&gid).unwrap().clone();
    g.frame.rotation = 180.0;
    s.execute(Command::UpdateObjects { slide: sl.clone(), objects: vec![g] }, &user()).unwrap();
    let r = s.execute(Command::UngroupObjects { slide: sl.clone(), groups: vec![gid] }, &user()).unwrap();
    assert_eq!(r.result.created_objects, ids);
    let a = frame_of(&s, &sl, &ids[0]);
    assert!((a.x - 150.0).abs() < 1e-9 && a.y.abs() < 1e-9, "{a:?}");
    assert!((a.rotation - 180.0).abs() < 1e-9);
    s.undo().unwrap();
    assert_eq!(s.presentation().slide(&sl).unwrap().objects.len(), 1);
}

#[test]
fn slide_number_is_off_by_default_and_toggles_from_layout() {
    let mut s = session();
    let r = s.execute(Command::InsertSlide { index: None, layout: layout_ids::TITLE_BODY.into() }, &user()).unwrap();
    let sl = r.result.created_slides[0].clone();
    let has = |s: &Session, k: PlaceholderKind| s.presentation().slide(&sl).unwrap().objects.iter().any(|o| o.placeholder == Some(k));
    assert!(!has(&s, PlaceholderKind::SlideNumber));
    s.execute(Command::SetSlidePlaceholder { slide: sl.clone(), kind: PlaceholderKind::SlideNumber, visible: true }, &user()).unwrap();
    assert!(has(&s, PlaceholderKind::SlideNumber));
    s.execute(Command::SetSlidePlaceholder { slide: sl.clone(), kind: PlaceholderKind::Title, visible: false }, &user()).unwrap();
    assert!(!has(&s, PlaceholderKind::Title));
    s.execute(Command::SetSlidePlaceholder { slide: sl.clone(), kind: PlaceholderKind::Title, visible: true }, &user()).unwrap();
    assert!(has(&s, PlaceholderKind::Title));
    // Повторное включение не дублирует.
    s.execute(Command::SetSlidePlaceholder { slide: sl.clone(), kind: PlaceholderKind::Title, visible: true }, &user()).unwrap();
    let titles = s.presentation().slide(&sl).unwrap().objects.iter().filter(|o| o.placeholder == Some(PlaceholderKind::Title)).count();
    assert_eq!(titles, 1);
}

#[test]
fn placeholder_missing_in_layout_cannot_be_shown() {
    let mut s = session();
    let sl = blank_slide(&mut s);
    let err = s.execute(Command::SetSlidePlaceholder { slide: sl, kind: PlaceholderKind::Media, visible: true }, &user()).unwrap_err();
    assert!(matches!(err, CoreError::Invalid(_)));
}

/// Как в Keynote: на «Пустом» галочки «Заголовок» и «Основной текст» тоже работают —
/// заполнитель встаёт в стиле «Заголовка и пунктов», на тех же высотах, но в левой
/// половине слайда: ширина 825 (замер Keynote 30.11, тема «Основной белый»).
#[test]
fn blank_layout_shows_title_and_body_like_title_body() {
    let mut s = session();
    let sl = blank_slide(&mut s);
    let model = s.presentation().theme.layout(&layout_ids::TITLE_BODY.into()).unwrap().clone();
    for kind in [PlaceholderKind::Title, PlaceholderKind::Body] {
        s.execute(Command::SetSlidePlaceholder { slide: sl.clone(), kind, visible: true }, &user()).unwrap();
        let slide = s.presentation().slide(&sl).unwrap();
        let shown: Vec<_> = slide.objects.iter().filter(|o| o.placeholder == Some(kind)).collect();
        assert_eq!(shown.len(), 1, "{kind:?}");
        let template = model.placeholders().find(|o| o.placeholder == Some(kind)).unwrap();
        assert_eq!(Frame { width: 825.0, ..template.frame }, shown[0].frame, "{kind:?}: место как у Keynote");
        assert_eq!(shown[0].text_content().unwrap().body.paragraphs[0].style, template.text_content().unwrap().body.paragraphs[0].style, "{kind:?}: стиль");
        assert!(shown[0].text_content().unwrap().body.is_empty(), "{kind:?}: пустой, видна подсказка");
    }
    s.execute(Command::SetSlidePlaceholder { slide: sl.clone(), kind: PlaceholderKind::Title, visible: false }, &user()).unwrap();
    s.undo().unwrap();
    s.undo().unwrap();
    let left: Vec<_> = s.presentation().slide(&sl).unwrap().objects.iter().filter_map(|o| o.placeholder).collect();
    assert_eq!(left, vec![PlaceholderKind::Title], "отмена снимает по шагу");
}

#[test]
fn show_settings_are_a_command_with_undo() {
    let mut s = session();
    let settings = ShowSettings {
        autoplay_on_open: true,
        loop_show: true,
        restart_after_idle_s: Some(300),
        kind: PresentationKind::SelfPlaying { transition_delay_ms: 5000, build_delay_ms: 2000 },
        ..Default::default()
    };
    s.execute(Command::SetShowSettings { settings: settings.clone() }, &user()).unwrap();
    assert_eq!(s.presentation().show, settings);
    s.undo().unwrap();
    assert_eq!(s.presentation().show, ShowSettings::default());
}

#[test]
fn view_is_saved_with_document_but_not_undone() {
    let mut s = session();
    let sl = s.presentation().slides[0].id.clone();
    s.execute(Command::SetSlideSkipped { slide: sl, skipped: true }, &user()).unwrap();
    s.mark_saved();
    let view = ViewSettings { navigator_width: Some(250), ..ViewSettings::default() };
    s.execute(Command::SetView { view: view.clone() }, &user()).unwrap();
    assert_eq!(s.presentation().view, view);
    assert!(!s.is_dirty(), "смена вида не помечает документ изменённым, как у Keynote");
    assert_eq!(s.history().undo_label.as_deref(), Some("пропуск слайда"), "вид не встаёт в историю отмены");
    s.undo().unwrap();
    assert!(!s.presentation().slides[0].skipped, "отменилась правка слайда");
    assert_eq!(s.presentation().view, view, "а ширина ленты осталась");
    s.redo().unwrap();
    assert_eq!(s.presentation().view, view);
}

fn group_of(s: &mut Session, sl: &SlideId, frames: &[Frame]) -> (ObjectId, Vec<ObjectId>) {
    let ids = add_rects(s, sl, frames);
    let gid = s.execute(Command::GroupObjects { slide: sl.clone(), objects: ids.clone(), id: None }, &user()).unwrap().result.created_objects[0].clone();
    (gid, ids)
}

fn group_frame(s: &Session, sl: &SlideId, gid: &ObjectId) -> Frame {
    s.presentation().slide(sl).unwrap().object(gid).unwrap().frame
}

fn member(s: &Session, sl: &SlideId, gid: &ObjectId, id: &ObjectId) -> SlideObject {
    let g = s.presentation().slide(sl).unwrap().object(gid).unwrap();
    let ObjectContent::Group(group) = &g.content else { panic!("не группа") };
    group.objects.iter().find(|o| &o.id == id).unwrap().clone()
}

#[test]
fn member_of_group_can_be_moved_and_group_frame_follows() {
    let mut s = session();
    let sl = blank_slide(&mut s);
    let (gid, ids) = group_of(&mut s, &sl, &[Frame::new(0.0, 0.0, 50.0, 50.0), Frame::new(100.0, 0.0, 50.0, 50.0)]);
    s.execute(Command::SetObjectFrames { slide: sl.clone(), frames: vec![ObjectFrame { id: ids[1].clone(), frame: Frame::new(300.0, 20.0, 50.0, 50.0) }] }, &user()).unwrap();
    assert_eq!(member(&s, &sl, &gid, &ids[1]).frame, Frame::new(300.0, 20.0, 50.0, 50.0));
    assert_eq!(group_frame(&s, &sl, &gid), Frame::new(0.0, 0.0, 350.0, 70.0));
    s.undo().unwrap();
    assert_eq!(group_frame(&s, &sl, &gid), Frame::new(0.0, 0.0, 150.0, 50.0));
}

#[test]
fn member_of_group_can_be_updated_by_id() {
    let mut s = session();
    let sl = blank_slide(&mut s);
    let (gid, ids) = group_of(&mut s, &sl, &[Frame::new(0.0, 0.0, 50.0, 50.0), Frame::new(100.0, 0.0, 50.0, 50.0)]);
    let mut m = member(&s, &sl, &gid, &ids[0]);
    m.opacity = 0.5;
    s.execute(Command::UpdateObjects { slide: sl.clone(), objects: vec![m] }, &user()).unwrap();
    assert_eq!(member(&s, &sl, &gid, &ids[0]).opacity, 0.5);
    assert_eq!(s.presentation().slide(&sl).unwrap().objects.len(), 1);
}

#[test]
fn unknown_object_id_is_still_an_error() {
    let mut s = session();
    let sl = blank_slide(&mut s);
    let (_gid, _ids) = group_of(&mut s, &sl, &[Frame::new(0.0, 0.0, 50.0, 50.0), Frame::new(100.0, 0.0, 50.0, 50.0)]);
    let ghost = SlideObject::shape(Frame::new(0.0, 0.0, 1.0, 1.0), ShapeGeometry::Rectangle, Fill::solid(Color::BLACK));
    assert!(s.execute(Command::UpdateObjects { slide: sl, objects: vec![ghost] }, &user()).is_err());
}

#[test]
fn deleting_a_member_shrinks_group_and_last_member_removes_it() {
    let mut s = session();
    let sl = blank_slide(&mut s);
    let (gid, ids) = group_of(&mut s, &sl, &[Frame::new(0.0, 0.0, 50.0, 50.0), Frame::new(100.0, 0.0, 50.0, 50.0)]);
    s.execute(Command::DeleteObjects { slide: sl.clone(), objects: vec![ids[1].clone()] }, &user()).unwrap();
    assert_eq!(group_frame(&s, &sl, &gid), Frame::new(0.0, 0.0, 50.0, 50.0));
    s.execute(Command::DeleteObjects { slide: sl.clone(), objects: vec![ids[0].clone()] }, &user()).unwrap();
    assert!(s.presentation().slide(&sl).unwrap().objects.is_empty());
    s.undo().unwrap();
    assert_eq!(s.presentation().slide(&sl).unwrap().objects.len(), 1);
}

#[test]
fn group_takes_the_id_it_is_given() {
    let mut s = session();
    let sl = blank_slide(&mut s);
    let ids = add_rects(&mut s, &sl, &[Frame::new(0.0, 0.0, 50.0, 50.0), Frame::new(100.0, 0.0, 50.0, 50.0)]);
    let want = ObjectId::random();
    let r = s.execute(Command::GroupObjects { slide: sl.clone(), objects: ids, id: Some(want.clone()) }, &user()).unwrap();
    assert_eq!(r.result.created_objects, vec![want.clone()]);
    assert!(s.presentation().slide(&sl).unwrap().object(&want).is_some());
}

fn recording(s: &Session, audio: Option<MediaId>) -> ShowRecording {
    let slide = s.presentation().slides[0].id.clone();
    ShowRecording { audio, duration_ms: 4000, events: vec![RecordingEvent { at_ms: 0, slide, step: 0 }] }
}

#[test]
fn show_recording_is_saved_and_cleared_with_undo() {
    let mut s = session();
    let rec = recording(&s, None);
    s.execute(Command::SetRecording { recording: Some(rec.clone()) }, &user()).unwrap();
    assert_eq!(s.presentation().recording, Some(rec.clone()));
    assert_eq!(s.history().undo_label.as_deref(), Some("запись слайд-шоу"));
    s.execute(Command::SetRecording { recording: None }, &user()).unwrap();
    assert_eq!(s.presentation().recording, None);
    assert_eq!(s.history().undo_label.as_deref(), Some("очистку записи"));
    s.undo().unwrap();
    assert_eq!(s.presentation().recording, Some(rec));
}

#[test]
fn recorded_voice_is_kept_as_document_media() {
    let mut s = session();
    let info = s.add_audio(b"\x1aE\xdf\xa3voice".to_vec(), "audio/webm;codecs=opus").unwrap();
    assert_eq!(info.mime, "audio/webm");
    let rec = recording(&s, Some(info.id.clone()));
    s.execute(Command::SetRecording { recording: Some(rec) }, &user()).unwrap();
    assert!(s.document().referenced_media().contains(&info.id));
}

#[test]
fn only_sound_is_accepted_as_recorded_voice() {
    let mut s = session();
    assert!(matches!(s.add_audio(b"\x89PNG\r\n\x1a\nxxxx".to_vec(), "image/png"), Err(CoreError::Invalid(_))));
    assert!(matches!(s.add_audio(Vec::new(), "audio/mp4"), Err(CoreError::Invalid(_))));
}

#[test]
fn slide_groups_stay_one_step_deep_after_indent_move_and_delete() {
    let mut s = session();
    let a = s.presentation().slides[0].id.clone();
    let (b, c) = (blank_slide(&mut s), blank_slide(&mut s));
    let indents = |s: &Session| s.presentation().slides.iter().map(|x| x.indent).collect::<Vec<_>>();
    // Первый слайд сдвинуть нельзя; третий — не глубже второго + 1.
    s.execute(Command::SetSlideIndent { slide: a.clone(), indent: 2 }, &user()).unwrap();
    s.execute(Command::SetSlideIndent { slide: c.clone(), indent: 3 }, &user()).unwrap();
    assert_eq!(indents(&s), vec![0, 0, 1]);
    s.execute(Command::SetSlideIndent { slide: b.clone(), indent: 1 }, &user()).unwrap();
    s.execute(Command::SetSlideIndent { slide: c.clone(), indent: 2 }, &user()).unwrap();
    assert_eq!(indents(&s), vec![0, 1, 2]);
    // Родитель ушёл — ребёнок подтягивается.
    s.execute(Command::DeleteSlides { slides: vec![b.clone()] }, &user()).unwrap();
    assert_eq!(indents(&s), vec![0, 1]);
    s.undo().unwrap();
    assert_eq!(indents(&s), vec![0, 1, 2]);
    // Слайд из группы — в начало: там он без сдвига.
    s.execute(Command::MoveSlides { slides: vec![c.clone()], to_index: 0 }, &user()).unwrap();
    assert_eq!(indents(&s), vec![0, 0, 1]);
    s.execute(Command::SetSlideCollapsed { slide: a.clone(), collapsed: true }, &user()).unwrap();
    assert!(s.presentation().slide(&a).unwrap().collapsed);
    assert_eq!(s.history().undo_label.as_deref(), Some("сворачивание группы"));
}

#[test]
fn changing_chart_kind_fits_its_build() {
    let mut s = session();
    let sl = blank_slide(&mut s);
    let mut chart = SlideObject::new(Frame::new(0.0, 0.0, 400.0, 300.0), ObjectContent::Chart(ChartObject::sample(ChartKind::Column)));
    let id = chart.id.clone();
    s.execute(Command::InsertObjects { slide: sl.clone(), objects: vec![chart.clone()], index: None }, &user()).unwrap();
    let mut b = Build {
        id: BuildId::random(),
        object: id.clone(),
        phase: BuildPhase::In,
        effect: BuildEffect::Appear,
        trigger: BuildTrigger::OnClick,
        duration_ms: 500,
        delivery: BuildDelivery::BySeries,
        range: None,
        text_animation: None,
    };
    b.range = Some(ParagraphRange { first: 2, last: 3 });
    s.execute(Command::SetBuilds { slide: sl.clone(), builds: vec![b] }, &user()).unwrap();
    let ObjectContent::Chart(c) = &mut chart.content else { panic!() };
    c.kind = ChartKind::Pie;
    s.execute(Command::UpdateObjects { slide: sl.clone(), objects: vec![chart] }, &user()).unwrap();
    let b = &s.presentation().slide(&sl).unwrap().builds[0];
    assert_eq!((b.delivery, b.range), (BuildDelivery::AllAtOnce, None));
}

#[test]
fn language_and_region_change_is_undoable() {
    let mut s = session();
    let locale = DocumentLocale { language: Some("en".into()), region: Some("GB".into()) };
    s.execute(Command::SetLocale { locale: locale.clone() }, &user()).unwrap();
    assert_eq!(s.presentation().locale, locale);
    s.undo().unwrap();
    assert!(s.presentation().locale.is_system());
}
