//! Текстовые сборки («Клавиатура», «Мерцание», «Сверкание») живут, пока у фигуры есть текст.
use mk_core::*;
use mk_model::*;
use mk_themes::{default_theme, layout_ids, new_presentation};

fn session() -> Session {
    Session::new(Document { presentation: new_presentation(default_theme()), media: MediaLibrary::default() })
}

fn user() -> ExecOptions {
    ExecOptions::new(Origin::User)
}

fn build(object: &ObjectId, effect: BuildEffect) -> Build {
    Build { id: BuildId::random(), object: object.clone(), phase: BuildPhase::In, effect, trigger: BuildTrigger::OnClick, duration_ms: 1000, delivery: BuildDelivery::AllAtOnce, range: None, text_animation: None }
}

#[test]
fn clearing_shape_text_drops_its_text_builds_in_the_same_undo_step() {
    let mut s = session();
    let r = s.execute(Command::InsertSlide { index: None, layout: layout_ids::BLANK.into() }, &user()).unwrap();
    let sl = r.result.created_slides[0].clone();
    let mut o = SlideObject::shape(Frame::new(100.0, 100.0, 200.0, 100.0), ShapeGeometry::Rectangle, Fill::solid(Color::BLACK));
    if let ObjectContent::Shape(sh) = &mut o.content {
        sh.text = Some(TextContent::new(TextRole::Body, "Печатная машинка"));
    }
    let id = o.id.clone();
    s.execute(Command::InsertObjects { slide: sl.clone(), objects: vec![o.clone()], index: None }, &user()).unwrap();
    let keep = build(&id, BuildEffect::Dissolve);
    let builds = vec![
        build(&id, BuildEffect::Keyboard { order: TextOrder::Forward, cursor: true }),
        build(&id, BuildEffect::Shimmer),
        build(&id, BuildEffect::Sparkle { direction: Direction::Right }),
        keep.clone(),
    ];
    s.execute(Command::SetBuilds { slide: sl.clone(), builds: builds.clone() }, &user()).unwrap();

    // Стёрли весь текст (остался пустой абзац) — текстовые сборки уходят, «Растворение» остаётся.
    let mut empty = s.presentation().slide(&sl).unwrap().object(&id).unwrap().clone();
    if let ObjectContent::Shape(sh) = &mut empty.content {
        sh.text.as_mut().unwrap().body.clear_keeping_style();
    }
    s.execute(Command::UpdateObjects { slide: sl.clone(), objects: vec![empty] }, &user()).unwrap();
    assert_eq!(s.presentation().slide(&sl).unwrap().builds, vec![keep.clone()]);

    // Одна отмена возвращает и текст, и сборки.
    s.undo().unwrap();
    let back = s.presentation().slide(&sl).unwrap();
    assert_eq!(back.builds, builds);
    assert!(!back.object(&id).unwrap().text_content().unwrap().body.is_empty());

    // Без текста вовсе — так же.
    let mut none = back.object(&id).unwrap().clone();
    if let ObjectContent::Shape(sh) = &mut none.content {
        sh.text = None;
    }
    s.execute(Command::UpdateObjects { slide: sl.clone(), objects: vec![none] }, &user()).unwrap();
    assert_eq!(s.presentation().slide(&sl).unwrap().builds, vec![keep]);
}

#[test]
fn editing_shape_text_keeps_its_text_builds() {
    let mut s = session();
    let r = s.execute(Command::InsertSlide { index: None, layout: layout_ids::BLANK.into() }, &user()).unwrap();
    let sl = r.result.created_slides[0].clone();
    let mut o = SlideObject::shape(Frame::new(100.0, 100.0, 200.0, 100.0), ShapeGeometry::Rectangle, Fill::solid(Color::BLACK));
    if let ObjectContent::Shape(sh) = &mut o.content {
        sh.text = Some(TextContent::new(TextRole::Body, "Печатная"));
    }
    let id = o.id.clone();
    s.execute(Command::InsertObjects { slide: sl.clone(), objects: vec![o.clone()], index: None }, &user()).unwrap();
    let builds = vec![build(&id, BuildEffect::Shimmer)];
    s.execute(Command::SetBuilds { slide: sl.clone(), builds: builds.clone() }, &user()).unwrap();
    if let ObjectContent::Shape(sh) = &mut o.content {
        sh.text = Some(TextContent::new(TextRole::Body, "Печатная машинка"));
    }
    s.execute(Command::UpdateObjects { slide: sl.clone(), objects: vec![o] }, &user()).unwrap();
    assert_eq!(s.presentation().slide(&sl).unwrap().builds, builds);
}
