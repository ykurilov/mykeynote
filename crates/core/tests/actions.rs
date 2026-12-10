//! Действия в списке сборок слайда: фаза и эффект должны совпадать.
use mk_core::*;
use mk_model::*;
use mk_themes::{default_theme, layout_ids, new_presentation};

fn session() -> Session {
    Session::new(Document { presentation: new_presentation(default_theme()), media: MediaLibrary::default() })
}

fn user() -> ExecOptions {
    ExecOptions::new(Origin::User)
}

fn slide_with_rect(s: &mut Session) -> (SlideId, ObjectId) {
    let r = s.execute(Command::InsertSlide { index: None, layout: layout_ids::BLANK.into() }, &user()).unwrap();
    let slide = r.result.created_slides[0].clone();
    let o = SlideObject::shape(Frame::new(100.0, 100.0, 200.0, 100.0), ShapeGeometry::Rectangle, Fill::solid(Color::BLACK));
    let id = o.id.clone();
    s.execute(Command::InsertObjects { slide: slide.clone(), objects: vec![o], index: None }, &user()).unwrap();
    (slide, id)
}

fn build(object: &ObjectId, phase: BuildPhase, effect: BuildEffect, trigger: BuildTrigger) -> Build {
    Build { id: BuildId::random(), object: object.clone(), phase, effect, trigger, duration_ms: 1000, delivery: BuildDelivery::AllAtOnce, range: None, text_animation: None }
}

fn rotate() -> BuildEffect {
    BuildEffect::Rotate { degrees: 360.0, acceleration: Acceleration::EaseInOut }
}

#[test]
fn chain_of_actions_after_appear_is_one_undo_step() {
    let mut s = session();
    let (sl, o) = slide_with_rect(&mut s);
    let builds = vec![
        build(&o, BuildPhase::In, BuildEffect::Dissolve, BuildTrigger::OnClick),
        build(&o, BuildPhase::Action, BuildEffect::Move { points: vec![PathPoint { x: 400.0, y: 0.0 }], curved: false, align_to_path: false, acceleration: Acceleration::None }, BuildTrigger::OnClick),
        build(&o, BuildPhase::Action, rotate(), BuildTrigger::AfterPrevious { delay_ms: 0 }),
        build(&o, BuildPhase::Out, BuildEffect::Dissolve, BuildTrigger::OnClick),
    ];
    s.execute(Command::SetBuilds { slide: sl.clone(), builds: builds.clone() }, &user()).unwrap();
    assert_eq!(s.presentation().slide(&sl).unwrap().builds, builds);
    s.undo().unwrap();
    assert!(s.presentation().slide(&sl).unwrap().builds.is_empty());
}

#[test]
fn action_effect_needs_action_phase_and_back() {
    let mut s = session();
    let (sl, o) = slide_with_rect(&mut s);
    let wrong = build(&o, BuildPhase::In, rotate(), BuildTrigger::OnClick);
    assert!(matches!(s.execute(Command::SetBuilds { slide: sl.clone(), builds: vec![wrong] }, &user()).unwrap_err(), CoreError::Invalid(_)));
    let wrong = build(&o, BuildPhase::Action, BuildEffect::Dissolve, BuildTrigger::OnClick);
    assert!(matches!(s.execute(Command::SetBuilds { slide: sl.clone(), builds: vec![wrong] }, &user()).unwrap_err(), CoreError::Invalid(_)));
    let empty_path = build(&o, BuildPhase::Action, BuildEffect::Move { points: vec![], curved: false, align_to_path: false, acceleration: Acceleration::None }, BuildTrigger::OnClick);
    assert!(matches!(s.execute(Command::SetBuilds { slide: sl.clone(), builds: vec![empty_path] }, &user()).unwrap_err(), CoreError::Invalid(_)));
    assert!(s.presentation().slide(&sl).unwrap().builds.is_empty());
}

#[test]
fn deleting_object_drops_its_actions() {
    let mut s = session();
    let (sl, o) = slide_with_rect(&mut s);
    s.execute(Command::SetBuilds { slide: sl.clone(), builds: vec![build(&o, BuildPhase::Action, rotate(), BuildTrigger::OnClick)] }, &user()).unwrap();
    s.execute(Command::DeleteObjects { slide: sl.clone(), objects: vec![o] }, &user()).unwrap();
    assert!(s.presentation().slide(&sl).unwrap().builds.is_empty());
}
