//! Комментарии к слайду: замена списка — один шаг отмены; копия слайда приходит без них.
use mk_core::*;
use mk_model::*;
use mk_themes::{default_theme, layout_ids, new_presentation};

fn session() -> Session {
    Session::new(Document { presentation: new_presentation(default_theme()), media: MediaLibrary::default() })
}

fn user() -> ExecOptions {
    ExecOptions::new(Origin::User)
}

fn comment(text: &str) -> SlideComment {
    SlideComment { id: CommentId::random(), author: "Анна".into(), created: "2026-11-28T10:00:00Z".into(), text: text.into(), object: None, x: 10.0, y: 20.0 }
}

fn new_slide(s: &mut Session) -> SlideId {
    let r = s.execute(Command::InsertSlide { index: None, layout: layout_ids::BLANK.into() }, &user()).unwrap();
    r.result.created_slides[0].clone()
}

#[test]
fn set_comments_replaces_the_list_and_undoes() {
    let mut s = session();
    let sl = new_slide(&mut s);
    s.execute(Command::SetComments { slide: sl.clone(), comments: vec![comment("Раз"), comment("Два")] }, &user()).unwrap();
    assert_eq!(s.presentation().slide(&sl).unwrap().comments.len(), 2);
    s.undo().unwrap();
    assert!(s.presentation().slide(&sl).unwrap().comments.is_empty());
}

#[test]
fn comments_reject_unknown_slide() {
    let mut s = session();
    let err = s.execute(Command::SetComments { slide: SlideId::from("s_none"), comments: vec![comment("x")] }, &user());
    assert!(err.is_err());
}

#[test]
fn duplicated_slide_comes_without_comments() {
    let mut s = session();
    let sl = new_slide(&mut s);
    s.execute(Command::SetComments { slide: sl.clone(), comments: vec![comment("Только здесь")] }, &user()).unwrap();
    let r = s.execute(Command::DuplicateSlides { slides: vec![sl] }, &user()).unwrap();
    let copy = r.result.created_slides[0].clone();
    assert!(s.presentation().slide(&copy).unwrap().comments.is_empty());
}
