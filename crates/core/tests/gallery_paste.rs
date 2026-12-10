//! «Вставить анимацию» на галерею: строки смен кадров пересчитываются сразу (Keynote 14.5).
use mk_core::*;
use mk_model::*;
use mk_themes::{default_theme, layout_ids, new_presentation};

/// Сессия с четырьмя картинками в медиатеке (кадры галерей).
fn session() -> (Session, Vec<MediaId>) {
    let mut media = MediaLibrary::default();
    let ids = (0..4u8).map(|i| media.insert(vec![i; 8], "image/png", Some((32, 32)))).collect();
    (Session::new(Document { presentation: new_presentation(default_theme()), media }), ids)
}

fn user() -> ExecOptions {
    ExecOptions::new(Origin::User)
}

fn gallery(media: &[MediaId], n: usize, transition: GalleryTransition) -> SlideObject {
    let mut g = GalleryObject::new();
    g.transition = transition;
    for i in 0..n {
        g.images.push(GalleryImage::new(media[i].clone()));
    }
    let mut o = SlideObject::shape(Frame::new(100.0, 100.0, 400.0, 300.0), ShapeGeometry::Rectangle, Fill::None);
    o.content = ObjectContent::Gallery(g);
    o
}

fn action_rows(s: &Session, sl: &SlideId, id: &ObjectId) -> Vec<Build> {
    s.presentation().slide(sl).unwrap().builds.iter().filter(|b| b.object == *id && b.phase == BuildPhase::Action).cloned().collect()
}

#[test]
fn paste_animation_on_gallery_resyncs_rows_and_transition() {
    let (mut s, media) = session();
    let sl = s.execute(Command::InsertSlide { index: None, layout: layout_ids::BLANK.into() }, &user()).unwrap().result.created_slides[0].clone();
    let small = gallery(&media, 2, GalleryTransition::Appear);
    let big = gallery(&media, 4, GalleryTransition::Appear);
    let (small_id, big_id) = (small.id.clone(), big.id.clone());
    s.execute(Command::InsertObjects { slide: sl.clone(), objects: vec![small, big], index: None }, &user()).unwrap();

    // Образец: одна строка «Наплыв» у галереи из 2 кадров.
    let sample = GalleryTransition::Dissolve { duration_ms: 1500 };
    let mut sample_build = make_gallery_action_build(small_id.clone(), &sample);
    sample_build.trigger = BuildTrigger::AfterPrevious { delay_ms: 0 };
    s.execute(Command::SetBuilds { slide: sl.clone(), builds: vec![sample_build.clone()] }, &user()).unwrap();

    s.execute(Command::PasteAnimation { slide: sl.clone(), objects: vec![big_id.clone()], builds: vec![sample_build] }, &user()).unwrap();

    // У галереи из 4 кадров сразу 3 строки с эффектом образца, а сам переход галереи — «Наплыв».
    let rows = action_rows(&s, &sl, &big_id);
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().all(|b| b.effect == BuildEffect::Dissolve && b.duration_ms == 1500));
    assert_eq!(rows[0].trigger, BuildTrigger::AfterPrevious { delay_ms: 0 });
    let slide = s.presentation().slide(&sl).unwrap();
    let ObjectContent::Gallery(g) = &slide.object(&big_id).unwrap().content else { panic!() };
    assert_eq!(g.transition, sample);

    // Отмена возвращает и строки, и переход галереи.
    s.undo().unwrap();
    assert!(action_rows(&s, &sl, &big_id).is_empty());
    let slide = s.presentation().slide(&sl).unwrap();
    let ObjectContent::Gallery(g) = &slide.object(&big_id).unwrap().content else { panic!() };
    assert_eq!(g.transition, GalleryTransition::Appear);
}

#[test]
fn paste_animation_without_frame_change_clears_gallery_rows() {
    let (mut s, media) = session();
    let sl = s.execute(Command::InsertSlide { index: None, layout: layout_ids::BLANK.into() }, &user()).unwrap().result.created_slides[0].clone();
    let g = gallery(&media, 3, GalleryTransition::Dissolve { duration_ms: 1000 });
    let id = g.id.clone();
    s.execute(Command::InsertObjects { slide: sl.clone(), objects: vec![g], index: None }, &user()).unwrap();
    let rows = (0..2).map(|_| make_gallery_action_build(id.clone(), &GalleryTransition::Dissolve { duration_ms: 1000 })).collect();
    s.execute(Command::SetBuilds { slide: sl.clone(), builds: rows }, &user()).unwrap();

    // Образец без смены кадра: строки галереи уходят, переход — «Нет».
    let mut appear_in = make_gallery_action_build(id.clone(), &GalleryTransition::Appear);
    appear_in.phase = BuildPhase::In;
    s.execute(Command::PasteAnimation { slide: sl.clone(), objects: vec![id.clone()], builds: vec![appear_in] }, &user()).unwrap();

    assert!(action_rows(&s, &sl, &id).is_empty());
    let slide = s.presentation().slide(&sl).unwrap();
    assert_eq!(slide.builds.iter().filter(|b| b.object == id).count(), 1);
    let ObjectContent::Gallery(g) = &slide.object(&id).unwrap().content else { panic!() };
    assert_eq!(g.transition, GalleryTransition::None);
}
