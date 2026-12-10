//! Ограничения «Прорисовки линии» в ядре: только линии, пути пера и фигуры (Keynote 14.5).
use mk_core::*;
use mk_model::*;
use mk_themes::{default_theme, layout_ids, new_presentation};

fn session() -> Session {
    Session::new(Document { presentation: new_presentation(default_theme()), media: MediaLibrary::default() })
}

fn user() -> ExecOptions {
    ExecOptions::new(Origin::User)
}

fn ld_build(object: &ObjectId, phase: BuildPhase, direction: LineDrawDirection, include_endpoints: bool) -> Build {
    Build {
        id: BuildId::random(),
        object: object.clone(),
        phase,
        effect: BuildEffect::LineDraw { direction, include_endpoints, acceleration: Acceleration::EaseInOut },
        trigger: BuildTrigger::OnClick,
        duration_ms: 2000,
        delivery: BuildDelivery::AllAtOnce,
        range: None,
        text_animation: None,
    }
}

#[test]
fn line_draw_allowed_on_line_pen_path_and_shape_both_phases() {
    let mut s = session();
    let sl = s.execute(Command::InsertSlide { index: None, layout: layout_ids::BLANK.into() }, &user()).unwrap().result.created_slides[0].clone();

    let line = SlideObject::shape(
        Frame::new(100.0, 100.0, 400.0, 20.0),
        ShapeGeometry::Line {
            arrow_start: false,
            arrow_end: true,
            bend: None,
            start_head: Some(LineEnd::None),
            end_head: Some(LineEnd::OpenArrow),
            elbow: None,
            connector: false,
            offsets: [0.0, 0.0],
        },
        Fill::None,
    );
    let pen = SlideObject::shape(
        Frame::new(100.0, 200.0, 400.0, 120.0),
        ShapeGeometry::Path { d: "M 0 0 Q 0.5 1 1 0".into(), start_head: Some(LineEnd::None), end_head: Some(LineEnd::Arrow), from_rounded_rectangle: false },
        Fill::None,
    );
    let rect = SlideObject::shape(Frame::new(100.0, 400.0, 300.0, 200.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(0, 122, 255)));

    let ids = [line.id.clone(), pen.id.clone(), rect.id.clone()];
    s.execute(Command::InsertObjects { slide: sl.clone(), objects: vec![line, pen, rect], index: None }, &user()).unwrap();

    let builds = vec![
        ld_build(&ids[0], BuildPhase::In, LineDrawDirection::StartToEnd, true),
        ld_build(&ids[0], BuildPhase::Out, LineDrawDirection::EndToStart, false),
        ld_build(&ids[1], BuildPhase::In, LineDrawDirection::FromCenter, true),
        ld_build(&ids[2], BuildPhase::In, LineDrawDirection::Clockwise, true),
        ld_build(&ids[2], BuildPhase::Out, LineDrawDirection::CounterClockwise, true),
    ];
    s.execute(Command::SetBuilds { slide: sl.clone(), builds: builds.clone() }, &user()).unwrap();
    assert_eq!(s.presentation().slide(&sl).unwrap().builds, builds);
}

#[test]
fn line_draw_rejected_on_text_and_skipped_by_paste_animation() {
    let mut s = session();
    let sl = s.execute(Command::InsertSlide { index: None, layout: layout_ids::BLANK.into() }, &user()).unwrap().result.created_slides[0].clone();

    let line = SlideObject::shape(
        Frame::new(100.0, 100.0, 400.0, 20.0),
        ShapeGeometry::Line {
            arrow_start: false,
            arrow_end: true,
            bend: None,
            start_head: Some(LineEnd::None),
            end_head: Some(LineEnd::Arrow),
            elbow: None,
            connector: false,
            offsets: [0.0, 0.0],
        },
        Fill::None,
    );
    let txt = SlideObject::text(Frame::new(100.0, 300.0, 400.0, 80.0), TextContent::new(TextRole::Body, "Текст"));
    let line_id = line.id.clone();
    let txt_id = txt.id.clone();
    s.execute(Command::InsertObjects { slide: sl.clone(), objects: vec![line, txt], index: None }, &user()).unwrap();

    // Надпись отвергается при SetBuilds.
    let err = s.execute(
        Command::SetBuilds {
            slide: sl.clone(),
            builds: vec![ld_build(&txt_id, BuildPhase::In, LineDrawDirection::StartToEnd, true)],
        },
        &user(),
    );
    assert!(err.is_err(), "LineDraw на надписи должен быть отклонён");

    // Вставка анимации с линии на надпись пропускает LineDraw, оставляя прочие сборки.
    let ld = ld_build(&line_id, BuildPhase::In, LineDrawDirection::StartToEnd, true);
    let dissolve = Build {
        id: BuildId::random(),
        object: line_id.clone(),
        phase: BuildPhase::Out,
        effect: BuildEffect::Dissolve,
        trigger: BuildTrigger::OnClick,
        duration_ms: 1000,
        delivery: BuildDelivery::AllAtOnce,
        range: None,
        text_animation: None,
    };
    s.execute(Command::SetBuilds { slide: sl.clone(), builds: vec![ld.clone(), dissolve.clone()] }, &user()).unwrap();
    s.execute(
        Command::PasteAnimation {
            slide: sl.clone(),
            objects: vec![txt_id.clone()],
            builds: vec![ld, dissolve],
        },
        &user(),
    )
    .unwrap();
    let txt_builds: Vec<_> = s.presentation().slide(&sl).unwrap().builds.iter().filter(|b| b.object == txt_id).collect();
    assert_eq!(txt_builds.len(), 1);
    assert_eq!(txt_builds[0].effect, BuildEffect::Dissolve);
}
