//! Заполнитель-картинка: картинка встаёт в его рамку с обрезкой «заполнить», как в Keynote.
use mk_core::*;
use mk_model::*;
use mk_themes::{default_theme, layout_ids, new_presentation};

fn session() -> Session {
    Session::new(Document { presentation: new_presentation(default_theme()), media: MediaLibrary::default() })
}

fn user() -> ExecOptions {
    ExecOptions::new(Origin::User)
}

fn insert(s: &mut Session, layout: &str) -> SlideId {
    s.execute(Command::InsertSlide { index: None, layout: layout.into() }, &user()).unwrap().result.created_slides[0].clone()
}

/// Заголовок PNG нужного размера: ядру для обрезки хватает размера из заголовка.
fn png_header(w: u32, h: u32) -> Vec<u8> {
    let mut b = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13, b'I', b'H', b'D', b'R'];
    b.extend(w.to_be_bytes());
    b.extend(h.to_be_bytes());
    b.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
    b
}

fn media_objects(s: &Session, slide: &SlideId) -> Vec<SlideObject> {
    s.presentation().slide(slide).unwrap().objects.iter().filter(|o| o.placeholder == Some(PlaceholderKind::Media)).cloned().collect()
}

#[test]
fn image_replaces_media_placeholder_in_its_frame_with_cover_crop_and_undoes() {
    let mut s = session();
    let slide = insert(&mut s, layout_ids::TITLE_PHOTO_ALT);
    let ph = media_objects(&s, &slide).remove(0);
    assert!(ph.is_empty_media_placeholder());
    // Широкая картинка 1000×500 в рамку 860×880: обрезаются бока.
    let info = s.add_media(png_header(1000, 500)).unwrap();
    s.execute(Command::ReplaceImage { slide: slide.clone(), object: ph.id.clone(), media: info.id.clone() }, &user()).unwrap();

    let o = media_objects(&s, &slide).remove(0);
    assert_eq!(o.id, ph.id);
    assert_eq!(o.frame, ph.frame, "картинка занимает рамку заполнителя");
    assert!(!o.is_empty_media_placeholder());
    let ObjectContent::Image(img) = &o.content else { panic!("ожидалась картинка: {:?}", o.content) };
    assert_eq!(img.media, info.id);
    let c = img.crop.expect("обрезка «заполнить»");
    let visible = 1.0 - c.left - c.right;
    assert!((visible * 1000.0 / 500.0 - 860.0 / 880.0).abs() < 1e-6, "видимая часть повторяет пропорции рамки: {c:?}");
    assert!((c.left - c.right).abs() < 1e-9 && c.top == 0.0 && c.bottom == 0.0);

    s.undo();
    assert!(media_objects(&s, &slide)[0].is_empty_media_placeholder(), "отмена возвращает пустой заполнитель");
}

#[test]
fn image_replaces_image_and_rejects_other_objects() {
    let mut s = session();
    let slide = insert(&mut s, layout_ids::PHOTO);
    let ph = media_objects(&s, &slide).remove(0);
    let a = s.add_media(png_header(1920, 1080)).unwrap();
    let b = s.add_media(png_header(100, 100)).unwrap();
    s.execute(Command::ReplaceImage { slide: slide.clone(), object: ph.id.clone(), media: a.id.clone() }, &user()).unwrap();
    let ObjectContent::Image(img) = &media_objects(&s, &slide)[0].content else { panic!() };
    assert_eq!(img.crop, None, "те же пропорции — без обрезки");
    s.execute(Command::ReplaceImage { slide: slide.clone(), object: ph.id.clone(), media: b.id.clone() }, &user()).unwrap();
    let ObjectContent::Image(img) = &media_objects(&s, &slide)[0].content else { panic!() };
    assert_eq!(img.media, b.id, "картинку в заполнителе можно заменить");

    let text = insert(&mut s, layout_ids::TITLE_BODY);
    let title = s.presentation().slide(&text).unwrap().objects[0].id.clone();
    let err = s.execute(Command::ReplaceImage { slide: text.clone(), object: title, media: a.id.clone() }, &user()).unwrap_err();
    assert!(matches!(err, CoreError::Invalid(_)), "{err:?}");
    let missing = MediaId::for_bytes(b"nope");
    assert!(s.execute(Command::ReplaceImage { slide, object: ph.id, media: missing }, &user()).is_err());
}

#[test]
fn layout_switch_keeps_placed_image_and_moves_it_to_the_new_frame() {
    let mut s = session();
    let slide = insert(&mut s, layout_ids::TITLE_BULLETS_PHOTO);
    let ph = media_objects(&s, &slide).remove(0);
    let info = s.add_media(png_header(800, 800)).unwrap();
    s.execute(Command::ReplaceImage { slide: slide.clone(), object: ph.id.clone(), media: info.id.clone() }, &user()).unwrap();
    s.execute(Command::SetSlideLayout { slide: slide.clone(), layout: layout_ids::TITLE_PHOTO_ALT.into() }, &user()).unwrap();
    let o = media_objects(&s, &slide).remove(0);
    assert!(matches!(o.content, ObjectContent::Image(_)), "картинка остаётся");
    assert_eq!((o.frame.x, o.frame.y, o.frame.width, o.frame.height), (960.0, 100.0, 860.0, 880.0));
}

#[test]
fn three_photo_layout_keeps_each_placeholder_by_its_place() {
    let mut s = session();
    let slide = insert(&mut s, layout_ids::PHOTO_3UP);
    let phs = media_objects(&s, &slide);
    assert_eq!(phs.len(), 3);
    let info = s.add_media(png_header(400, 300)).unwrap();
    // Заполняем только большой левый (третий) заполнитель.
    s.execute(Command::ReplaceImage { slide: slide.clone(), object: phs[2].id.clone(), media: info.id.clone() }, &user()).unwrap();
    // Правка темы перестраивает слайды: каждый заполнитель сохраняет своё место.
    s.execute(Command::SetSlideLayout { slide: slide.clone(), layout: layout_ids::PHOTO_3UP.into() }, &user()).unwrap();
    let after = media_objects(&s, &slide);
    assert_eq!(after.iter().map(|o| o.frame).collect::<Vec<_>>(), phs.iter().map(|o| o.frame).collect::<Vec<_>>());

    // На «Фото» первый заполнитель становится заполнителем макета, второй (нетронутый) уходит,
    // заполненный картинкой остаётся на своём месте.
    s.execute(Command::SetSlideLayout { slide: slide.clone(), layout: layout_ids::PHOTO.into() }, &user()).unwrap();
    let on_photo = media_objects(&s, &slide);
    assert_eq!(on_photo.len(), 2, "{on_photo:?}");
    assert!(on_photo[0].is_empty_media_placeholder());
    assert_eq!((on_photo[0].frame.width, on_photo[0].frame.height), (1920.0, 1080.0));
    assert!(matches!(on_photo[1].content, ObjectContent::Image(_)));
    assert_eq!(on_photo[1].frame, phs[2].frame);

    // Обратно на «Фото (3 шт.)»: недостающие пустые заполнители появляются.
    s.execute(Command::SetSlideLayout { slide: slide.clone(), layout: layout_ids::PHOTO_3UP.into() }, &user()).unwrap();
    assert_eq!(media_objects(&s, &slide).len(), 3);
}

#[test]
fn slide_appearance_shows_every_media_placeholder_of_the_layout() {
    let mut s = session();
    let slide = insert(&mut s, layout_ids::PHOTO_3UP);
    s.execute(Command::SetSlidePlaceholder { slide: slide.clone(), kind: PlaceholderKind::Media, visible: false }, &user()).unwrap();
    assert!(media_objects(&s, &slide).is_empty());
    s.execute(Command::SetSlidePlaceholder { slide: slide.clone(), kind: PlaceholderKind::Media, visible: true }, &user()).unwrap();
    assert_eq!(media_objects(&s, &slide).len(), 3);
}

#[test]
fn layout_switch_refits_cover_crop_to_the_new_frame() {
    let mut s = session();
    let slide = insert(&mut s, layout_ids::TITLE_BULLETS_PHOTO);
    let ph = media_objects(&s, &slide).remove(0);
    // Квадратная картинка 800×800 в почти квадратную рамку — срезаны узкие полосы по бокам.
    let info = s.add_media(png_header(800, 800)).unwrap();
    s.execute(Command::ReplaceImage { slide: slide.clone(), object: ph.id.clone(), media: info.id.clone() }, &user()).unwrap();
    // На «Фото» рамка 1920×1080: квадрат закрывает её, срезая верх и низ.
    s.execute(Command::SetSlideLayout { slide: slide.clone(), layout: layout_ids::PHOTO.into() }, &user()).unwrap();
    let o = media_objects(&s, &slide).into_iter().find(|o| o.id == ph.id).expect("картинка остаётся");
    assert_eq!((o.frame.width, o.frame.height), (1920.0, 1080.0));
    let ObjectContent::Image(img) = &o.content else { panic!("ожидалась картинка") };
    let c = img.crop.expect("обрезка под новую рамку");
    assert!(c.left.abs() < 1e-9 && c.right.abs() < 1e-9, "бока целы: {c:?}");
    let visible = (1.0 - c.left - c.right) * 800.0 / ((1.0 - c.top - c.bottom) * 800.0);
    assert!((visible - 1920.0 / 1080.0).abs() < 1e-6, "видимая часть повторяет пропорции новой рамки: {c:?}");
    assert!((c.top - c.bottom).abs() < 1e-9, "срезано поровну сверху и снизу");

    // Обратно — снова узкие полосы по бокам, без накопления ошибки.
    s.execute(Command::SetSlideLayout { slide: slide.clone(), layout: layout_ids::TITLE_BULLETS_PHOTO.into() }, &user()).unwrap();
    let o = media_objects(&s, &slide).into_iter().find(|o| o.id == ph.id).unwrap();
    let ObjectContent::Image(back) = &o.content else { panic!() };
    let mut fresh = ph.clone();
    fresh.place_image(info.id.clone(), Some((800, 800)));
    let ObjectContent::Image(first) = &fresh.content else { panic!() };
    let (b, f) = (back.crop.unwrap(), first.crop.unwrap());
    assert!((b.left - f.left).abs() < 1e-9 && (b.top - f.top).abs() < 1e-9, "{b:?} ≠ {f:?}");
}

/// Все картинки-заливки макетов темы документа.
fn layout_photos(d: &Document) -> Vec<MediaId> {
    let mut out = Vec::new();
    for o in d.presentation.theme.layouts.iter().flat_map(|l| l.objects.iter()) {
        out.extend(o.media_refs().into_iter().cloned());
    }
    out
}

#[test]
fn every_document_in_workspace_has_sample_photos_of_media_placeholders() {
    // Как у Keynote: в заполнителях — образцы фото темы. Они лежат в медиатеке
    // любого документа рабочей области: нового, открытого и собранного импортом.
    let ws = Workspace::new();
    let fresh = ws.create_document(None);
    let imported = ws.add_document(Document { presentation: new_presentation(default_theme()), media: MediaLibrary::default() }, Origin::User);
    for doc in [fresh, imported] {
        ws.read(&doc, |s| {
            let d = s.document();
            let photos = layout_photos(d);
            assert!(!photos.is_empty(), "в макетах темы есть фото");
            for m in photos {
                let e = d.media.get(&m).unwrap_or_else(|| panic!("нет образца {m:?}"));
                assert_eq!(e.info.mime, "image/jpeg");
                assert!(e.info.pixel_size.is_some());
            }
        })
        .unwrap();
    }
}

#[test]
fn replaced_picture_forgets_removed_background_and_picked_colours() {
    // «Заменить» и подстановка в заполнитель: новый файл — уже не вырез, «Сбросить фон» не вернёт чужой исходник.
    let mut s = session();
    let slide = insert(&mut s, layout_ids::PHOTO);
    let ph = media_objects(&s, &slide).remove(0);
    let original = s.add_media(png_header(400, 300)).unwrap();
    let cut = s.add_media(png_header(401, 300)).unwrap();
    let other = s.add_media(png_header(402, 300)).unwrap();
    s.execute(Command::ReplaceImage { slide: slide.clone(), object: ph.id.clone(), media: cut.id.clone() }, &user()).unwrap();
    let mut o = media_objects(&s, &slide).remove(0);
    let ObjectContent::Image(img) = &mut o.content else { panic!() };
    img.original_media = Some(original.id.clone());
    img.alpha_cuts = vec![AlphaCut { x: 0.5, y: 0.5, tolerance: 0.2, everywhere: false }];
    s.execute(Command::UpdateObjects { slide: slide.clone(), objects: vec![o] }, &user()).unwrap();

    s.execute(Command::ReplaceImage { slide: slide.clone(), object: ph.id.clone(), media: other.id.clone() }, &user()).unwrap();
    let ObjectContent::Image(img) = &media_objects(&s, &slide)[0].content else { panic!() };
    assert_eq!(img.media, other.id);
    assert_eq!(img.original_media, None, "исходник прежней картинки забыт");
    assert!(img.alpha_cuts.is_empty(), "цвета, выбранные на прежней картинке, сброшены");
}

/// Смена макета на «Заголовок и фото»: новое фото встаёт под заголовок в порядке
/// макета, как у Keynote, а не поверх всего слайда (иначе оно закрывает заголовок).
#[test]
fn layout_switch_puts_new_placeholders_in_layout_stacking_order() {
    let mut s = session();
    let slide = insert(&mut s, layout_ids::TITLE);
    s.execute(Command::SetSlideLayout { slide: slide.clone(), layout: layout_ids::TITLE_PHOTO.into() }, &user()).unwrap();
    let kinds = |s: &Session| -> Vec<PlaceholderKind> { s.presentation().slide(&slide).unwrap().objects.iter().filter_map(|o| o.placeholder).collect() };
    let layout: Vec<PlaceholderKind> =
        s.presentation().theme.layout(&layout_ids::TITLE_PHOTO.into()).unwrap().placeholders().filter_map(|o| o.placeholder).filter(|k| *k != PlaceholderKind::SlideNumber).collect();
    assert_eq!(kinds(&s), layout, "порядок слоёв как в макете");
}
