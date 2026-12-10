//! Свои направляющие слайда и макета, как в Keynote: список направляющих меняется одной
//! командой (один шаг отмены), копия слайда приходит с ними, на макете — через правку макета.
use mk_core::*;
use mk_model::*;
use mk_themes::{default_theme, layout_ids, new_presentation};

fn session() -> Session {
    Session::new(Document { presentation: new_presentation(default_theme()), media: MediaLibrary::default() })
}

fn user() -> ExecOptions {
    ExecOptions::new(Origin::User)
}

fn new_slide(s: &mut Session) -> SlideId {
    let r = s.execute(Command::InsertSlide { index: None, layout: layout_ids::BLANK.into() }, &user()).unwrap();
    r.result.created_slides[0].clone()
}

fn two_guides() -> Vec<SlideGuide> {
    vec![SlideGuide { axis: GuideAxis::Horizontal, position: 281.0 }, SlideGuide { axis: GuideAxis::Vertical, position: 483.0 }]
}

#[test]
fn set_guides_replaces_the_list_and_undoes() {
    let mut s = session();
    let sl = new_slide(&mut s);
    assert!(s.presentation().slide(&sl).unwrap().guides.is_empty(), "новый слайд без направляющих");
    s.execute(Command::SetGuides { slide: sl.clone(), guides: two_guides() }, &user()).unwrap();
    assert_eq!(s.presentation().slide(&sl).unwrap().guides, two_guides());
    s.undo().unwrap();
    assert!(s.presentation().slide(&sl).unwrap().guides.is_empty());
    s.redo().unwrap();
    assert_eq!(s.presentation().slide(&sl).unwrap().guides, two_guides());
}

#[test]
fn guides_reject_unknown_slide_and_bad_position() {
    let mut s = session();
    assert!(s.execute(Command::SetGuides { slide: SlideId::from("s_none"), guides: two_guides() }, &user()).is_err());
    let sl = new_slide(&mut s);
    let bad = vec![SlideGuide { axis: GuideAxis::Vertical, position: f64::NAN }];
    assert!(s.execute(Command::SetGuides { slide: sl, guides: bad }, &user()).is_err());
}

#[test]
fn duplicated_slide_keeps_its_guides() {
    let mut s = session();
    let sl = new_slide(&mut s);
    s.execute(Command::SetGuides { slide: sl.clone(), guides: two_guides() }, &user()).unwrap();
    let r = s.execute(Command::DuplicateSlides { slides: vec![sl] }, &user()).unwrap();
    let copy = r.result.created_slides[0].clone();
    assert_eq!(s.presentation().slide(&copy).unwrap().guides, two_guides());
}

#[test]
fn layout_guides_are_edited_like_slide_guides_and_stay_on_the_layout() {
    let mut s = session();
    let layout: LayoutId = layout_ids::BLANK.into();
    let surface = SlideId(format!("layout:{}", layout.0));
    let sl = new_slide(&mut s);
    s.execute(Command::EditLayout { layout: layout.clone(), commands: vec![Command::SetGuides { slide: surface, guides: two_guides() }] }, &user()).unwrap();
    assert_eq!(s.presentation().theme.layout(&layout).unwrap().guides, two_guides());
    assert!(s.presentation().slide(&sl).unwrap().guides.is_empty(), "направляющие макета не копируются на слайды");
    s.undo().unwrap();
    assert!(s.presentation().theme.layout(&layout).unwrap().guides.is_empty());
}

#[test]
fn undo_titles_name_the_guide_change_as_in_keynote() {
    // Keynote 14.5 (k100, k101): новая из линейки — «Отменить добавление направляющей»,
    // сдвинули — «…перемещение направляющей», утянули за край — «…удаление направляющей»,
    // «Вид › Направляющие › Очистить все направляющие на слайде» — «Отменить очистку всех направляющих».
    let mut s = session();
    let sl = new_slide(&mut s);
    let one = vec![SlideGuide { axis: GuideAxis::Horizontal, position: 281.0 }];
    s.execute(Command::SetGuides { slide: sl.clone(), guides: one.clone() }, &user()).unwrap();
    assert_eq!(s.history().undo_title, "Отменить добавление направляющей");
    let moved = vec![SlideGuide { axis: GuideAxis::Horizontal, position: 300.0 }];
    s.execute(Command::SetGuides { slide: sl.clone(), guides: moved }, &user()).unwrap();
    assert_eq!(s.history().undo_title, "Отменить перемещение направляющей");
    s.execute(Command::SetGuides { slide: sl.clone(), guides: Vec::new() }, &user()).unwrap();
    assert_eq!(s.history().undo_title, "Отменить удаление направляющей", "последнюю утянули за край — это удаление, не очистка");
    s.execute(Command::SetGuides { slide: sl.clone(), guides: two_guides() }, &user()).unwrap();
    assert_eq!(s.history().undo_title, "Отменить добавление направляющей");
    s.execute(Command::clear_guides(sl.clone()), &user()).unwrap();
    assert!(s.presentation().slide(&sl).unwrap().guides.is_empty());
    assert_eq!(s.history().undo_title, "Отменить очистку всех направляющих");
    s.undo().unwrap();
    assert_eq!(s.presentation().slide(&sl).unwrap().guides, two_guides());
    assert_eq!(s.history().redo_title, "Повторить очистку всех направляющих");
}
