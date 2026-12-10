//! Копирование слайдов и объектов между документами вместе с медиафайлами.
use mk_core::*;
use mk_model::*;
use mk_themes::layout_ids;

fn png(side: u32) -> Vec<u8> {
    let mut out = Vec::new();
    image::DynamicImage::new_rgba8(side, side).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
    out
}

fn user() -> ExecOptions {
    ExecOptions::new(Origin::User)
}

/// Документ-источник со слайдом: картинка на слайде и картинка-фон.
fn source_with_picture_slide(ws: &Workspace) -> (DocId, Slide) {
    let doc = ws.create_document(None);
    let picture = ws.add_media(&doc, png(2)).unwrap();
    let background = ws.add_media(&doc, png(3)).unwrap();
    let mut slide = Slide::new(layout_ids::BLANK.into());
    slide.background = Some(Fill::Image { media: background.id.clone(), fit: Default::default(), scale: None, tint: None });
    slide.objects.push(SlideObject::image(Frame::new(10.0, 10.0, 100.0, 100.0), picture.id.clone()));
    ws.execute(&doc, Command::AddSlide { slide: slide.clone(), index: None }, &user()).unwrap();
    (doc, slide)
}

fn pasted(slide: &Slide) -> Slide {
    Slide { id: SlideId::random(), ..slide.clone() }
}

fn has_media(ws: &Workspace, doc: &DocId, slide: &Slide) -> bool {
    let Some(Fill::Image { media: bg, .. }) = &slide.background else { panic!("фон-картинка") };
    let ObjectContent::Image(img) = &slide.objects[0].content else { panic!("картинка") };
    ws.read(doc, |s| s.document().media.contains(bg) && s.document().media.contains(&img.media)).unwrap()
}

#[test]
fn pasted_slide_brings_its_pictures_into_the_other_document() {
    let ws = Workspace::new();
    let (source, slide) = source_with_picture_slide(&ws);
    let target = ws.create_document(None);
    ws.copy_clipboard_media(&source, std::slice::from_ref(&slide), &[]).unwrap();

    let copy = pasted(&slide);
    let paste = Command::Batch { label: "вставку".into(), commands: vec![Command::AddSlide { slide: copy.clone(), index: None }] };
    let result = ws.execute_paste(&target, paste, &user()).expect("вставка слайда с картинками");

    assert_eq!(result.created_slides, vec![copy.id.clone()]);
    assert!(has_media(&ws, &target, &copy), "картинка и фон перенесены в документ-приёмник");
}

#[test]
fn paste_works_after_the_source_document_is_closed() {
    let ws = Workspace::new();
    let (source, slide) = source_with_picture_slide(&ws);
    ws.copy_clipboard_media(&source, std::slice::from_ref(&slide), &[]).unwrap();
    ws.close(&source).unwrap();

    let target = ws.create_document(None);
    let copy = pasted(&slide);
    ws.execute_paste(&target, Command::AddSlide { slide: copy.clone(), index: None }, &user()).expect("источник закрыт, буфер помнит медиа");
    assert!(has_media(&ws, &target, &copy));
}

#[test]
fn pasted_objects_bring_media_from_inside_groups() {
    let ws = Workspace::new();
    let source = ws.create_document(None);
    let picture = ws.add_media(&source, png(4)).unwrap();
    let image = SlideObject::image(Frame::new(0.0, 0.0, 50.0, 50.0), picture.id.clone());
    let group = SlideObject::new(Frame::new(0.0, 0.0, 50.0, 50.0), ObjectContent::Group(GroupObject { objects: vec![image] }));
    ws.copy_clipboard_media(&source, &[], std::slice::from_ref(&group)).unwrap();

    let target = ws.create_document(None);
    ws.execute(&target, Command::InsertSlide { index: None, layout: layout_ids::BLANK.into() }, &user()).unwrap();
    let slide = ws.read(&target, |s| s.presentation().slides.last().unwrap().id.clone()).unwrap();
    let insert = Command::InsertObjects { slide, objects: vec![SlideObject { id: ObjectId::random(), ..group }], index: None };
    ws.execute_paste(&target, insert, &user()).expect("вставка группы с картинкой");
    assert!(ws.read(&target, |s| s.document().media.contains(&picture.id)).unwrap());
}

#[test]
fn failed_paste_leaves_document_and_media_untouched() {
    let ws = Workspace::new();
    let (source, slide) = source_with_picture_slide(&ws);
    ws.copy_clipboard_media(&source, std::slice::from_ref(&slide), &[]).unwrap();
    let target = ws.create_document(None);
    let before = ws.read(&target, |s| (s.presentation().clone(), s.document().media.len(), s.history())).unwrap();

    // Второй слайд с тем же id — пакет падает на нём, после первого слайда.
    let copy = pasted(&slide);
    let paste = Command::Batch {
        label: "вставку".into(),
        commands: vec![Command::AddSlide { slide: copy.clone(), index: None }, Command::AddSlide { slide: copy, index: None }],
    };
    assert!(matches!(ws.execute_paste(&target, paste, &user()), Err(CoreError::DuplicateId(_))));

    let after = ws.read(&target, |s| (s.presentation().clone(), s.document().media.len(), s.history())).unwrap();
    assert_eq!(after, before, "ни слайда, ни медиа, ни шага отмены");
}

#[test]
fn one_undo_removes_the_whole_paste() {
    let ws = Workspace::new();
    let (source, slide) = source_with_picture_slide(&ws);
    ws.copy_clipboard_media(&source, std::slice::from_ref(&slide), &[]).unwrap();
    let target = ws.create_document(None);
    let slides_before = ws.read(&target, |s| s.presentation().slides.len()).unwrap();

    let commands = vec![Command::AddSlide { slide: pasted(&slide), index: None }, Command::AddSlide { slide: pasted(&slide), index: None }];
    ws.execute_paste(&target, Command::Batch { label: "вставку".into(), commands }, &user()).unwrap();
    assert_eq!(ws.read(&target, |s| s.presentation().slides.len()).unwrap(), slides_before + 2);

    ws.undo(&target, Origin::User).unwrap();
    assert_eq!(ws.read(&target, |s| s.presentation().slides.len()).unwrap(), slides_before);
    assert!(!ws.read(&target, |s| s.history().can_undo).unwrap(), "вставка — один шаг отмены");
}
