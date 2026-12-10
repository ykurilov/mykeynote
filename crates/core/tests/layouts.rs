//! Правка макетов слайдов: команды макетов и наследование слайдов от макета.
use mk_core::*;
use mk_model::*;
use mk_themes::{default_theme, layout_ids, new_presentation};

fn session() -> Session {
    Session::new(Document { presentation: new_presentation(default_theme()), media: MediaLibrary::default() })
}

fn user() -> ExecOptions {
    ExecOptions::new(Origin::User)
}

fn tb() -> LayoutId {
    layout_ids::TITLE_BODY.into()
}

fn insert(s: &mut Session, layout: &str) -> SlideId {
    let r = s.execute(Command::InsertSlide { index: None, layout: layout.into() }, &user()).unwrap();
    r.result.created_slides[0].clone()
}

fn layout(s: &Session, id: &LayoutId) -> Layout {
    s.presentation().theme.layout(id).unwrap().clone()
}

fn layout_ph(s: &Session, id: &LayoutId, kind: PlaceholderKind) -> SlideObject {
    layout(s, id).objects.into_iter().find(|o| o.placeholder == Some(kind)).unwrap()
}

fn slide_ph(s: &Session, slide: &SlideId, kind: PlaceholderKind) -> Option<SlideObject> {
    s.presentation().slide(slide).unwrap().objects.iter().find(|o| o.placeholder == Some(kind)).cloned()
}

/// Правка макета: одна команда объектов, применённая к макету как к слайду.
/// `slide` во вложенных командах не важен — ядро подставляет макет.
fn edit(layout: &LayoutId, cmd: Command) -> Command {
    Command::EditLayout { layout: layout.clone(), commands: vec![cmd] }
}

fn any_slide() -> SlideId {
    SlideId("layout".into())
}

fn set_text(o: &mut SlideObject, text: &str) {
    o.text_content_mut().unwrap().body = TextBody::plain(text);
}

#[test]
fn moving_layout_placeholder_moves_untouched_slides_and_undoes_in_one_step() {
    let mut s = session();
    let plain = insert(&mut s, layout_ids::TITLE_BODY);
    let moved = insert(&mut s, layout_ids::TITLE_BODY);
    // На втором слайде заголовок сдвинули руками.
    let mut t = slide_ph(&s, &moved, PlaceholderKind::Title).unwrap();
    s.execute(Command::SetObjectFrames { slide: moved.clone(), frames: vec![ObjectFrame { id: t.id.clone(), frame: Frame::new(10.0, 20.0, t.frame.width, t.frame.height) }] }, &user())
        .unwrap();
    t = slide_ph(&s, &moved, PlaceholderKind::Title).unwrap();

    let ph = layout_ph(&s, &tb(), PlaceholderKind::Title);
    let target = Frame::new(ph.frame.x, 500.0, ph.frame.width + 100.0, ph.frame.height);
    s.execute(edit(&tb(), Command::SetObjectFrames { slide: any_slide(), frames: vec![ObjectFrame { id: ph.id.clone(), frame: target }] }), &user()).unwrap();

    assert_eq!(layout_ph(&s, &tb(), PlaceholderKind::Title).frame, target);
    assert_eq!(slide_ph(&s, &plain, PlaceholderKind::Title).unwrap().frame, target);
    // У сдвинутого руками положение своё, а ширина (её не меняли) — из макета.
    let f = slide_ph(&s, &moved, PlaceholderKind::Title).unwrap().frame;
    assert_eq!((f.x, f.y, f.width), (10.0, 20.0, target.width));
    assert_eq!(slide_ph(&s, &moved, PlaceholderKind::Title).unwrap().id, t.id);

    s.undo().unwrap();
    assert_eq!(layout_ph(&s, &tb(), PlaceholderKind::Title).frame, ph.frame);
    assert_eq!(slide_ph(&s, &plain, PlaceholderKind::Title).unwrap().frame, ph.frame);
}

#[test]
fn layout_text_style_reaches_slides_with_own_text_but_not_own_style() {
    let mut s = session();
    let typed = insert(&mut s, layout_ids::TITLE_BODY);
    let styled = insert(&mut s, layout_ids::TITLE_BODY);
    let mut o = slide_ph(&s, &typed, PlaceholderKind::Title).unwrap();
    set_text(&mut o, "Итоги квартала");
    s.execute(Command::UpdateObjects { slide: typed.clone(), objects: vec![o] }, &user()).unwrap();
    let mut o = slide_ph(&s, &styled, PlaceholderKind::Title).unwrap();
    set_text(&mut o, "Свой кегль");
    o.text_content_mut().unwrap().body.paragraphs[0].runs[0].style.font_size = Some(40.0);
    s.execute(Command::UpdateObjects { slide: styled.clone(), objects: vec![o] }, &user()).unwrap();

    // В макете меняют кегль и цвет всего текста заполнителя.
    let mut ph = layout_ph(&s, &tb(), PlaceholderKind::Title);
    for p in &mut ph.text_content_mut().unwrap().body.paragraphs {
        for r in &mut p.runs {
            r.style.font_size = Some(120.0);
            r.style.color = Some(Color::rgb(200, 0, 0));
        }
    }
    s.execute(edit(&tb(), Command::UpdateObjects { slide: any_slide(), objects: vec![ph] }), &user()).unwrap();

    let run = |slide: &SlideId| slide_ph(&s, slide, PlaceholderKind::Title).unwrap().text_content().unwrap().body.paragraphs[0].runs[0].clone();
    assert_eq!(run(&typed).text, "Итоги квартала");
    assert_eq!(run(&typed).style.font_size, Some(120.0));
    assert_eq!(run(&typed).style.color, Some(Color::rgb(200, 0, 0)));
    assert_eq!(run(&styled).style.font_size, Some(40.0), "свой кегль слайда сохраняется");
    assert_eq!(run(&styled).style.color, Some(Color::rgb(200, 0, 0)), "а цвет, который не меняли, приходит из макета");
}

#[test]
fn layout_default_text_replaces_only_untouched_text() {
    let mut s = session();
    let untouched = insert(&mut s, layout_ids::TITLE_BODY);
    let typed = insert(&mut s, layout_ids::TITLE_BODY);
    let mut o = slide_ph(&s, &typed, PlaceholderKind::Body).unwrap();
    set_text(&mut o, "Мой текст");
    s.execute(Command::UpdateObjects { slide: typed.clone(), objects: vec![o] }, &user()).unwrap();

    let mut ph = layout_ph(&s, &tb(), PlaceholderKind::Body);
    set_text(&mut ph, "Пункт списка");
    // Объектная настройка текста тоже наследуется.
    ph.text_content_mut().unwrap().vertical_align = VerticalAlign::Middle;
    s.execute(edit(&tb(), Command::UpdateObjects { slide: any_slide(), objects: vec![ph] }), &user()).unwrap();

    let text = |slide: &SlideId| slide_ph(&s, slide, PlaceholderKind::Body).unwrap().text_content().unwrap().clone();
    // Текст макета — подсказка: нетронутый заполнитель слайда остаётся пустым и рисует её.
    assert_eq!(text(&untouched).body.text(), "");
    assert_eq!(text(&untouched).vertical_align, VerticalAlign::Middle);
    assert_eq!(text(&typed).body.text(), "Мой текст");
    assert_eq!(text(&typed).vertical_align, VerticalAlign::Middle);
}

#[test]
fn layout_decorations_and_background_are_edited_like_slide_objects() {
    let mut s = session();
    let deco = SlideObject::shape(Frame::new(0.0, 1000.0, 1920.0, 80.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(0, 120, 255)));
    let id = deco.id.clone();
    let r = s
        .execute(
            Command::EditLayout {
                layout: tb(),
                commands: vec![
                    Command::InsertObjects { slide: any_slide(), objects: vec![deco], index: Some(0) },
                    Command::SetSlideBackground { slide: any_slide(), background: Some(Fill::solid(Color::rgb(1, 2, 3))) },
                ],
            },
            &user(),
        )
        .unwrap();
    assert_eq!(r.result.created_objects, vec![id.clone()]);
    let l = layout(&s, &tb());
    assert_eq!(l.objects[0].id, id);
    assert!(l.decorations().any(|o| o.id == id));
    assert_eq!(l.background, Some(Fill::solid(Color::rgb(1, 2, 3))));
    // Одна команда — один шаг отмены.
    s.undo().unwrap();
    assert!(layout(&s, &tb()).decorations().all(|o| o.id != id));
    assert_eq!(layout(&s, &tb()).background, None);

    // Удалить декор из макета.
    s.redo().unwrap();
    s.execute(edit(&tb(), Command::DeleteObjects { slide: any_slide(), objects: vec![id.clone()] }), &user()).unwrap();
    assert!(layout(&s, &tb()).objects.iter().all(|o| o.id != id));
}

#[test]
fn edit_layout_rejects_slide_commands_and_unknown_layout() {
    let mut s = session();
    let before = s.presentation().clone();
    let err = s.execute(edit(&tb(), Command::InsertSlide { index: None, layout: tb() }), &user()).unwrap_err();
    assert_eq!(err.code(), "invalid");
    let err = s.execute(edit(&"nope".into(), Command::SetSlideBackground { slide: any_slide(), background: None }), &user()).unwrap_err();
    assert_eq!(err.code(), "layoutNotFound");
    assert_eq!(s.presentation(), &before);
}

#[test]
fn placeholder_removed_from_layout_leaves_only_edited_copies_on_slides() {
    let mut s = session();
    let untouched = insert(&mut s, layout_ids::TITLE_BODY);
    let typed = insert(&mut s, layout_ids::TITLE_BODY);
    let mut o = slide_ph(&s, &typed, PlaceholderKind::Body).unwrap();
    set_text(&mut o, "Важное");
    s.execute(Command::UpdateObjects { slide: typed.clone(), objects: vec![o] }, &user()).unwrap();
    let body = layout_ph(&s, &tb(), PlaceholderKind::Body);
    s.execute(edit(&tb(), Command::DeleteObjects { slide: any_slide(), objects: vec![body.id.clone()] }), &user()).unwrap();
    assert!(slide_ph(&s, &untouched, PlaceholderKind::Body).is_none());
    assert_eq!(slide_ph(&s, &typed, PlaceholderKind::Body).unwrap().text_content().unwrap().body.text(), "Важное");

    // Вернули заполнитель в макет — он появляется на слайдах, где его нет.
    s.execute(edit(&tb(), Command::InsertObjects { slide: any_slide(), objects: vec![body], index: None }), &user()).unwrap();
    assert!(slide_ph(&s, &untouched, PlaceholderKind::Body).is_some());
    let bodies = s.presentation().slide(&typed).unwrap().objects.iter().filter(|o| o.placeholder == Some(PlaceholderKind::Body)).count();
    assert_eq!(bodies, 1, "второй копии не появляется");
}

#[test]
fn slide_number_added_to_layout_does_not_appear_on_slides() {
    let mut s = session();
    let sl = insert(&mut s, layout_ids::BLANK);
    let blank: LayoutId = layout_ids::BLANK.into();
    let num = layout_ph(&s, &blank, PlaceholderKind::SlideNumber);
    s.execute(edit(&blank, Command::DeleteObjects { slide: any_slide(), objects: vec![num.id.clone()] }), &user()).unwrap();
    s.execute(edit(&blank, Command::InsertObjects { slide: any_slide(), objects: vec![num], index: None }), &user()).unwrap();
    assert!(slide_ph(&s, &sl, PlaceholderKind::SlideNumber).is_none());
}

#[test]
fn changing_slide_layout_rebases_placeholders() {
    let mut s = session();
    let sl = insert(&mut s, layout_ids::TITLE_ONLY);
    assert!(slide_ph(&s, &sl, PlaceholderKind::Body).is_none());
    s.execute(Command::SetSlideLayout { slide: sl.clone(), layout: tb() }, &user()).unwrap();
    // Основной текст появился, заголовок встал на место заполнителя нового макета.
    assert_eq!(slide_ph(&s, &sl, PlaceholderKind::Body).unwrap().frame, layout_ph(&s, &tb(), PlaceholderKind::Body).frame);
    assert_eq!(slide_ph(&s, &sl, PlaceholderKind::Title).unwrap().frame, layout_ph(&s, &tb(), PlaceholderKind::Title).frame);

    // Обратно на «Только заголовок»: нетронутый основной текст уходит.
    s.execute(Command::SetSlideLayout { slide: sl.clone(), layout: layout_ids::TITLE_ONLY.into() }, &user()).unwrap();
    assert!(slide_ph(&s, &sl, PlaceholderKind::Body).is_none());

    // Титульный → «Заголовок и текст»: заголовок с текстом пользователя переезжает на место из макета.
    let first = s.presentation().slides[0].id.clone();
    let mut t = slide_ph(&s, &first, PlaceholderKind::Title).unwrap();
    set_text(&mut t, "Доклад");
    s.execute(Command::UpdateObjects { slide: first.clone(), objects: vec![t] }, &user()).unwrap();
    s.execute(Command::SetSlideLayout { slide: first.clone(), layout: tb() }, &user()).unwrap();
    let t = slide_ph(&s, &first, PlaceholderKind::Title).unwrap();
    assert_eq!(t.text_content().unwrap().body.text(), "Доклад");
    assert_eq!(t.frame, layout_ph(&s, &tb(), PlaceholderKind::Title).frame);
    // Подзаголовок есть и в новом макете: он пуст и встал на место из макета.
    let sub = slide_ph(&s, &first, PlaceholderKind::Subtitle).unwrap();
    assert_eq!(sub.text_content().unwrap().body.text(), "");
    assert_eq!(sub.frame, layout_ph(&s, &tb(), PlaceholderKind::Subtitle).frame);
}

#[test]
fn add_rename_move_and_delete_layouts() {
    let mut s = session();
    let count = s.presentation().theme.layouts.len();
    let mut copy = layout(&s, &tb());
    copy.id = "l_copy".into();
    copy.name = "Заголовок и текст, копия".into();
    s.execute(Command::AddLayout { layout: copy.clone(), index: Some(2) }, &user()).unwrap();
    assert_eq!(s.presentation().theme.layouts.len(), count + 1);
    assert_eq!(s.presentation().theme.layouts[2].id, copy.id);
    // Повтор id — ошибка.
    assert_eq!(s.execute(Command::AddLayout { layout: copy.clone(), index: None }, &user()).unwrap_err().code(), "duplicateId");

    s.execute(Command::SetLayoutName { layout: copy.id.clone(), name: "Мой макет".into() }, &user()).unwrap();
    assert_eq!(layout(&s, &copy.id).name, "Мой макет");
    s.execute(Command::MoveLayout { layout: copy.id.clone(), to_index: 0 }, &user()).unwrap();
    assert_eq!(s.presentation().theme.layouts[0].id, copy.id);
    assert_eq!(s.execute(Command::MoveLayout { layout: copy.id.clone(), to_index: 99 }, &user()).unwrap_err().code(), "invalidIndex");

    // Удаление: слайды макета переходят на замену.
    let sl = insert(&mut s, "l_copy");
    s.execute(Command::DeleteLayout { layout: copy.id.clone(), replacement: layout_ids::TITLE_ONLY.into() }, &user()).unwrap();
    assert!(s.presentation().theme.layout(&copy.id).is_none());
    assert_eq!(s.presentation().slide(&sl).unwrap().layout.as_str(), layout_ids::TITLE_ONLY);
    assert!(slide_ph(&s, &sl, PlaceholderKind::Body).is_none());
    s.undo().unwrap();
    assert_eq!(s.presentation().slide(&sl).unwrap().layout.as_str(), "l_copy");
    assert!(slide_ph(&s, &sl, PlaceholderKind::Body).is_some());
}

#[test]
fn delete_layout_validates_replacement_and_keeps_one_layout() {
    let mut s = session();
    let err = s.execute(Command::DeleteLayout { layout: tb(), replacement: tb() }, &user()).unwrap_err();
    assert_eq!(err.code(), "invalid");
    let err = s.execute(Command::DeleteLayout { layout: tb(), replacement: "nope".into() }, &user()).unwrap_err();
    assert_eq!(err.code(), "layoutNotFound");
    let ids: Vec<LayoutId> = s.presentation().theme.layouts.iter().map(|l| l.id.clone()).collect();
    let last = ids.last().unwrap().clone();
    for id in &ids[..ids.len() - 1] {
        s.execute(Command::DeleteLayout { layout: id.clone(), replacement: last.clone() }, &user()).unwrap();
    }
    let err = s.execute(Command::DeleteLayout { layout: last.clone(), replacement: last.clone() }, &user()).unwrap_err();
    assert_eq!(err.code(), "invalid");
    assert_eq!(s.presentation().theme.layouts.len(), 1);
    assert!(s.presentation().slides.iter().all(|sl| sl.layout == last));
}

#[test]
fn layout_commands_check_media() {
    let mut s = session();
    let img = SlideObject::image(Frame::new(0.0, 0.0, 10.0, 10.0), MediaId("missing".into()));
    let err = s.execute(edit(&tb(), Command::InsertObjects { slide: any_slide(), objects: vec![img], index: None }), &user()).unwrap_err();
    assert_eq!(err.code(), "mediaNotFound");
    let mut l = layout(&s, &tb());
    l.id = "l_bg".into();
    l.background = Some(Fill::Image { media: MediaId("missing".into()), fit: ImageFit::Cover, scale: None, tint: None });
    assert_eq!(s.execute(Command::AddLayout { layout: l, index: None }, &user()).unwrap_err().code(), "mediaNotFound");
}

#[test]
fn reapplying_slide_layout_restores_placeholders_and_keeps_their_text() {
    let mut s = session();
    let sl = insert(&mut s, layout_ids::TITLE_BODY);
    // Заголовок сдвинули, увеличили и сделали жирным; основному тексту дали свой отступ.
    let mut t = slide_ph(&s, &sl, PlaceholderKind::Title).unwrap();
    t.frame = Frame::new(10.0, 20.0, 300.0, 90.0);
    t.text_content_mut().unwrap().body = TextBody::plain("Доклад");
    let run = &mut t.text_content_mut().unwrap().body.paragraphs[0].runs[0];
    run.style.bold = Some(true);
    run.style.font_size = Some(140.0);
    let mut b = slide_ph(&s, &sl, PlaceholderKind::Body).unwrap();
    b.frame.y += 200.0;
    b.text_content_mut().unwrap().body = TextBody::plain("Раз\nДва");
    b.text_content_mut().unwrap().body.paragraphs[1].level = 1;
    // Свой объект пользователя.
    let shape = SlideObject::shape(Frame::new(5.0, 5.0, 50.0, 50.0), ShapeGeometry::Rectangle, Fill::solid(Color::BLACK));
    s.execute(Command::UpdateObjects { slide: sl.clone(), objects: vec![t.clone(), b] }, &user()).unwrap();
    s.execute(Command::InsertObjects { slide: sl.clone(), objects: vec![shape.clone()], index: None }, &user()).unwrap();

    s.execute(Command::ReapplySlideLayout { slide: sl.clone(), objects: None }, &user()).unwrap();
    let lt = layout_ph(&s, &tb(), PlaceholderKind::Title);
    let t2 = slide_ph(&s, &sl, PlaceholderKind::Title).unwrap();
    assert_eq!(t2.id, t.id);
    assert_eq!(t2.frame, lt.frame, "заголовок вернулся на место из макета");
    assert_eq!(t2.text_content().unwrap().body.text(), "Доклад", "текст остался");
    let lrun = &lt.text_content().unwrap().body.paragraphs[0].runs[0];
    assert_eq!(t2.text_content().unwrap().body.paragraphs[0].runs[0].style, lrun.style, "оформление символов — как в макете");
    let b2 = slide_ph(&s, &sl, PlaceholderKind::Body).unwrap();
    assert_eq!(b2.frame, layout_ph(&s, &tb(), PlaceholderKind::Body).frame);
    assert_eq!(b2.text_content().unwrap().body.text(), "Раз\nДва");
    assert_eq!(b2.text_content().unwrap().body.paragraphs[1].level, 1, "уровни пунктов сохраняются");
    let objects = &s.presentation().slide(&sl).unwrap().objects;
    assert_eq!(objects.iter().find(|o| o.id == shape.id).unwrap().frame, shape.frame, "свои объекты не трогаются");

    s.undo().unwrap();
    assert_eq!(slide_ph(&s, &sl, PlaceholderKind::Title).unwrap().frame, t.frame, "одна отмена возвращает всё");
}

#[test]
fn reapplying_layout_to_selected_placeholders_leaves_the_others() {
    let mut s = session();
    let sl = insert(&mut s, layout_ids::TITLE_BODY);
    let mut t = slide_ph(&s, &sl, PlaceholderKind::Title).unwrap();
    t.frame.x += 40.0;
    let mut b = slide_ph(&s, &sl, PlaceholderKind::Body).unwrap();
    b.frame.y += 60.0;
    s.execute(Command::UpdateObjects { slide: sl.clone(), objects: vec![t.clone(), b.clone()] }, &user()).unwrap();

    s.execute(Command::ReapplySlideLayout { slide: sl.clone(), objects: Some(vec![t.id.clone()]) }, &user()).unwrap();
    assert_eq!(slide_ph(&s, &sl, PlaceholderKind::Title).unwrap().frame, layout_ph(&s, &tb(), PlaceholderKind::Title).frame, "выбранный — по макету");
    assert_eq!(slide_ph(&s, &sl, PlaceholderKind::Body).unwrap().frame, b.frame, "невыбранный остался где был");
}
