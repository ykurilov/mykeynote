//! «Вид › Структура» Keynote 14.5: Tab и ⇧Tab перестраивают слайды и пункты одним шагом отмены.
use mk_core::*;
use mk_model::*;
use mk_themes::{default_theme, layout_ids, new_presentation};

fn user() -> ExecOptions {
    ExecOptions::new(Origin::User)
}

fn session() -> Session {
    Session::new(Document { presentation: new_presentation(default_theme()), media: MediaLibrary::default() })
}

fn text_of(s: &Session, slide: &SlideId, kind: PlaceholderKind) -> Option<TextBody> {
    let slide = s.presentation().slide(slide).unwrap();
    slide.objects.iter().find(|o| o.placeholder == Some(kind)).and_then(|o| o.text_content()).map(|t| t.body.clone())
}

fn lines(body: &TextBody) -> Vec<(u8, String)> {
    body.paragraphs.iter().map(|p| (p.level, p.text())).collect()
}

/// Слайд «Заголовок и пункты» с заголовком и пунктами `items` (уровень, текст).
fn slide(s: &mut Session, title: &str, items: &[(u8, &str)]) -> SlideId {
    let r = s.execute(Command::InsertSlide { index: None, layout: layout_ids::TITLE_BODY.into() }, &user()).unwrap();
    let id = r.result.created_slides[0].clone();
    set_text(s, &id, PlaceholderKind::Title, vec![Paragraph::plain(title)]);
    if !items.is_empty() {
        set_text(s, &id, PlaceholderKind::Body, items.iter().map(|(level, t)| Paragraph { level: *level, ..Paragraph::plain(*t) }).collect());
    }
    id
}

fn set_text(s: &mut Session, slide: &SlideId, kind: PlaceholderKind, paragraphs: Vec<Paragraph>) {
    let mut o = s.presentation().slide(slide).unwrap().objects.iter().find(|o| o.placeholder == Some(kind)).unwrap().clone();
    o.text_content_mut().unwrap().body.paragraphs = paragraphs;
    s.execute(Command::UpdateObjects { slide: slide.clone(), objects: vec![o] }, &user()).unwrap();
}

#[test]
fn tab_on_title_makes_the_slide_items_of_the_previous_one() {
    let mut s = session();
    let first = s.presentation().slides[0].id.clone();
    let a = slide(&mut s, "Выручка", &[(0, "Первый пункт")]);
    let b = slide(&mut s, "Итоги", &[(0, "Рост"), (1, "Подробно")]);
    let before = s.presentation().clone();

    s.execute(Command::DemoteSlide { slide: b.clone() }, &user()).unwrap();

    let ids: Vec<_> = s.presentation().slides.iter().map(|s| s.id.clone()).collect();
    assert_eq!(ids, [first, a.clone()]);
    let body = text_of(&s, &a, PlaceholderKind::Body).unwrap();
    assert_eq!(lines(&body), [(0, "Первый пункт".into()), (0, "Итоги".into()), (1, "Рост".into()), (2, "Подробно".into())]);
    // Заголовок в пункте — в оформлении пунктов, а не заголовка.
    assert_eq!(body.paragraphs[1].runs[0].style, body.paragraphs[0].runs[0].style);
    assert_eq!(s.history().undo_label.as_deref(), Some("ввод текста"));
    s.undo().unwrap();
    assert_eq!(s.presentation(), &before);
}

#[test]
fn tab_on_title_fills_an_empty_body_and_refuses_the_first_slide() {
    let mut s = session();
    let a = slide(&mut s, "Выручка", &[]);
    let b = slide(&mut s, "Итоги", &[]);
    s.execute(Command::DemoteSlide { slide: b }, &user()).unwrap();
    assert_eq!(lines(&text_of(&s, &a, PlaceholderKind::Body).unwrap()), [(0, "Итоги".into())]);

    let first = s.presentation().slides[0].id.clone();
    assert!(s.execute(Command::DemoteSlide { slide: first }, &user()).is_err());
}

#[test]
fn tab_on_title_removes_the_slide_with_everything_on_it_like_keynote() {
    let mut s = session();
    let a = slide(&mut s, "Выручка", &[]);
    let b = slide(&mut s, "Итоги", &[(0, "Пункт")]);
    let o = SlideObject::shape(Frame::new(10.0, 10.0, 100.0, 50.0), ShapeGeometry::Rectangle, Fill::solid(Color::BLACK));
    s.execute(Command::InsertObjects { slide: b.clone(), objects: vec![o.clone()], index: None }, &user()).unwrap();
    let note = SlideComment { id: CommentId::random(), author: "Анна".into(), created: "2026-12-03T00:00:00Z".into(), text: "Проверить".into(), object: Some(o.id.clone()), x: 10.0, y: 10.0 };
    s.execute(Command::SetComments { slide: b.clone(), comments: vec![note] }, &user()).unwrap();
    let before = s.presentation().clone();

    s.execute(Command::DemoteSlide { slide: b.clone() }, &user()).unwrap();

    assert!(s.presentation().slide(&b).is_none());
    assert_eq!(lines(&text_of(&s, &a, PlaceholderKind::Body).unwrap()), [(0, "Итоги".into()), (1, "Пункт".into())]);
    assert_eq!(s.history().undo_label.as_deref(), Some("ввод текста"));
    s.undo().unwrap();
    assert_eq!(s.presentation(), &before);
}

#[test]
fn tab_on_item_goes_one_level_deeper_than_the_item_above_at_most() {
    let mut s = session();
    let a = slide(&mut s, "Выручка", &[(0, "Первый"), (0, "Второй")]);
    s.execute(Command::DemoteItem { slide: a.clone(), paragraph: 1 }, &user()).unwrap();
    assert_eq!(lines(&text_of(&s, &a, PlaceholderKind::Body).unwrap())[1], (1, "Второй".into()));
    assert!(s.execute(Command::DemoteItem { slide: a.clone(), paragraph: 1 }, &user()).is_err());
    assert!(s.execute(Command::DemoteItem { slide: a, paragraph: 0 }, &user()).is_err());
}

#[test]
fn shift_tab_on_a_nested_item_goes_one_level_up() {
    let mut s = session();
    let a = slide(&mut s, "Выручка", &[(0, "Первый"), (1, "Подпункт")]);
    s.execute(Command::PromoteItem { slide: a.clone(), paragraph: 1 }, &user()).unwrap();
    assert_eq!(lines(&text_of(&s, &a, PlaceholderKind::Body).unwrap()), [(0, "Первый".into()), (0, "Подпункт".into())]);
    assert_eq!(s.presentation().slides.len(), 2);
}

#[test]
fn shift_tab_on_a_top_item_makes_a_new_slide_with_the_items_below() {
    let mut s = session();
    let a = slide(&mut s, "Выручка", &[(0, "Первый"), (0, "Второй"), (1, "Подпункт"), (0, "Третий")]);
    let before = s.presentation().clone();

    let r = s.execute(Command::PromoteItem { slide: a.clone(), paragraph: 1 }, &user()).unwrap();

    let created = r.result.created_slides[0].clone();
    let p = s.presentation();
    assert_eq!(p.slides.iter().position(|s| s.id == created), Some(2));
    assert_eq!(p.slide(&created).unwrap().layout.as_str(), layout_ids::TITLE_BODY);
    assert_eq!(lines(&text_of(&s, &a, PlaceholderKind::Body).unwrap()), [(0, "Первый".into())]);
    assert_eq!(text_of(&s, &created, PlaceholderKind::Title).unwrap().text(), "Второй");
    assert_eq!(lines(&text_of(&s, &created, PlaceholderKind::Body).unwrap()), [(0, "Подпункт".into()), (0, "Третий".into())]);
    s.undo().unwrap();
    assert_eq!(s.presentation(), &before);
}

#[test]
fn shift_tab_on_the_only_item_leaves_an_empty_body_and_a_title_slide_gives_title_body() {
    let mut s = session();
    let first = s.presentation().slides[0].id.clone();
    assert_eq!(s.presentation().slides[0].layout.as_str(), layout_ids::TITLE);
    set_text(&mut s, &first, PlaceholderKind::Body, vec![Paragraph::plain("Итоги")]);

    let r = s.execute(Command::PromoteItem { slide: first.clone(), paragraph: 0 }, &user()).unwrap();

    let created = r.result.created_slides[0].clone();
    assert!(text_of(&s, &first, PlaceholderKind::Body).unwrap().is_empty());
    assert_eq!(s.presentation().slide(&created).unwrap().layout.as_str(), layout_ids::TITLE_BODY);
    assert_eq!(text_of(&s, &created, PlaceholderKind::Title).unwrap().text(), "Итоги");
}

#[test]
fn tab_on_title_refuses_a_slide_with_nested_slides() {
    let mut s = session();
    slide(&mut s, "Выручка", &[]);
    let b = slide(&mut s, "Итоги", &[]);
    // Пропущенный слайд — как у Keynote: уходит пунктом, пропуск пропадает вместе со слайдом.
    s.execute(Command::SetSlideSkipped { slide: b.clone(), skipped: true }, &user()).unwrap();
    s.execute(Command::DemoteSlide { slide: b.clone() }, &user()).unwrap();
    assert!(s.presentation().slide(&b).is_none());

    let c = slide(&mut s, "Расходы", &[]);
    let d = slide(&mut s, "Подробно", &[]);
    s.execute(Command::SetSlideIndent { slide: d, indent: 1 }, &user()).unwrap();
    let before = s.presentation().clone();
    assert!(s.execute(Command::DemoteSlide { slide: c }, &user()).is_err());
    assert_eq!(s.presentation(), &before);
}

fn item_lines(s: &Session, slide: &SlideId) -> Vec<(u8, String)> {
    lines(&text_of(s, slide, PlaceholderKind::Body).unwrap())
}

#[test]
fn dragging_an_item_to_another_slide_takes_its_sub_items_in_one_undo_step() {
    let mut s = session();
    let a = slide(&mut s, "Выручка", &[(0, "Первый"), (0, "Второй"), (1, "Подпункт"), (2, "Глубже"), (0, "Третий")]);
    let b = slide(&mut s, "Итоги", &[(0, "Рост"), (1, "Подробно")]);
    let before = s.presentation().clone();

    s.execute(Command::MoveItems { slide: a.clone(), paragraph: 1, to_slide: b.clone(), before: 1, level: Some(1), as_slide: None }, &user()).unwrap();

    assert_eq!(item_lines(&s, &a), [(0, "Первый".into()), (0, "Третий".into())]);
    assert_eq!(item_lines(&s, &b), [(0, "Рост".into()), (1, "Второй".into()), (2, "Подпункт".into()), (3, "Глубже".into()), (1, "Подробно".into())]);
    assert_eq!(s.history().undo_label.as_deref(), Some("перемещение пунктов"));
    s.undo().unwrap();
    assert_eq!(s.presentation(), &before);
}

#[test]
fn dragging_an_item_keeps_its_level_unless_told_and_never_goes_deeper_than_a_step_below_the_item_above() {
    let mut s = session();
    let a = slide(&mut s, "Выручка", &[(0, "Первый"), (1, "Подпункт"), (0, "Второй")]);
    let b = slide(&mut s, "Итоги", &[(0, "Рост")]);
    s.execute(Command::MoveItems { slide: a.clone(), paragraph: 1, to_slide: b.clone(), before: 1, level: None, as_slide: None }, &user()).unwrap();
    assert_eq!(item_lines(&s, &b), [(0, "Рост".into()), (1, "Подпункт".into())]);
    // В начало пунктов — только верхний уровень.
    s.execute(Command::MoveItems { slide: b.clone(), paragraph: 1, to_slide: a.clone(), before: 0, level: Some(3), as_slide: None }, &user()).unwrap();
    assert_eq!(item_lines(&s, &a), [(0, "Подпункт".into()), (0, "Первый".into()), (0, "Второй".into())]);
}

#[test]
fn dragging_an_item_within_its_slide_and_the_last_item_leaves_an_empty_body() {
    let mut s = session();
    let a = slide(&mut s, "Выручка", &[(0, "Первый"), (1, "Подпункт"), (0, "Второй"), (0, "Третий")]);
    // Вниз: место считается по пунктам до переноса.
    s.execute(Command::MoveItems { slide: a.clone(), paragraph: 0, to_slide: a.clone(), before: 3, level: Some(0), as_slide: None }, &user()).unwrap();
    assert_eq!(item_lines(&s, &a), [(0, "Второй".into()), (0, "Первый".into()), (1, "Подпункт".into()), (0, "Третий".into())]);
    // В себя же не бросить.
    assert!(s.execute(Command::MoveItems { slide: a.clone(), paragraph: 1, to_slide: a.clone(), before: 2, level: None, as_slide: None }, &user()).is_err());

    let b = slide(&mut s, "Итоги", &[(0, "Один")]);
    s.execute(Command::MoveItems { slide: b.clone(), paragraph: 0, to_slide: a.clone(), before: 4, level: None, as_slide: None }, &user()).unwrap();
    assert!(text_of(&s, &b, PlaceholderKind::Body).unwrap().is_empty());
    assert_eq!(item_lines(&s, &a).last().unwrap(), &(0, "Один".into()));
}

#[test]
fn dragging_an_item_onto_a_slide_without_items_fills_its_body_from_the_layout() {
    let mut s = session();
    let a = slide(&mut s, "Выручка", &[(0, "Первый"), (0, "Второй")]);
    let b = slide(&mut s, "Итоги", &[]);
    s.execute(Command::MoveItems { slide: a.clone(), paragraph: 1, to_slide: b.clone(), before: 0, level: None, as_slide: None }, &user()).unwrap();
    assert_eq!(item_lines(&s, &b), [(0, "Второй".into())]);

    // Слайд без тела в макете: оно появляется, как «Оформление › Основной текст».
    let r = s.execute(Command::InsertSlide { index: None, layout: layout_ids::TITLE_ONLY.into() }, &user()).unwrap();
    let c = r.result.created_slides[0].clone();
    assert!(text_of(&s, &c, PlaceholderKind::Body).is_none());
    s.execute(Command::MoveItems { slide: a.clone(), paragraph: 0, to_slide: c.clone(), before: 0, level: None, as_slide: None }, &user()).unwrap();
    assert_eq!(item_lines(&s, &c), [(0, "Первый".into())]);
}

#[test]
fn dragging_an_item_left_of_the_top_level_makes_it_a_slide_after_the_target_in_one_undo_step() {
    let mut s = session();
    let a = slide(&mut s, "Выручка", &[(0, "Первый"), (1, "Подпункт"), (0, "Второй")]);
    let b = slide(&mut s, "Итоги", &[(0, "Рост"), (0, "Риски"), (1, "Подробно")]);
    let before = s.presentation().clone();

    // Как Keynote: левее точек — новый слайд сразу за слайдом места, пункты ниже места уходят под него.
    let r = s.execute(Command::MoveItems { slide: a.clone(), paragraph: 0, to_slide: b.clone(), before: 1, level: None, as_slide: Some(true) }, &user()).unwrap();
    let created = r.result.created_slides[0].clone();
    let ids: Vec<_> = s.presentation().slides.iter().map(|x| x.id.clone()).collect();
    assert_eq!(ids[ids.len() - 3..], [a.clone(), b.clone(), created.clone()]);
    assert_eq!(item_lines(&s, &a), [(0, "Второй".into())]);
    assert_eq!(item_lines(&s, &b), [(0, "Рост".into())]);
    assert_eq!(text_of(&s, &created, PlaceholderKind::Title).unwrap().paragraphs[0].text(), "Первый");
    // Свои подпункты — на уровень выше, пункты места — как были.
    assert_eq!(item_lines(&s, &created), [(0, "Подпункт".into()), (0, "Риски".into()), (1, "Подробно".into())]);
    assert_eq!(s.history().undo_label.as_deref(), Some("перемещение пунктов"));
    s.undo().unwrap();
    assert_eq!(s.presentation(), &before);
}
