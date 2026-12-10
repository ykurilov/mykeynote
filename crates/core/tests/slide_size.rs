//! Размер слайда, как у Keynote 14.5. Новый документ 4:3 — на макетах 4:3 темы.
//! «Документ» › «Размер слайда» — тема с макетами нового размера, всё на слайдах ×k по центру.
//! «Изменить тему…» с новым размером — то же, но заполнители, которые не двигали, встают по макету.
use std::sync::Arc;

use mk_core::*;
use mk_model::*;
use mk_themes::{theme_for_size, DEFAULT_SLIDE_SIZE};

const STANDARD: Size = Size::new(1024.0, 768.0);

fn near(a: Frame, b: Frame) -> bool {
    (a.x - b.x).abs() < 0.6 && (a.y - b.y).abs() < 0.6 && (a.width - b.width).abs() < 0.6 && (a.height - b.height).abs() < 0.6
}

fn placeholder(slide: &Slide, kind: PlaceholderKind) -> &SlideObject {
    slide.objects.iter().find(|o| o.placeholder == Some(kind)).unwrap()
}

fn layout_object<'a>(theme: &'a Theme, slide: &Slide, kind: PlaceholderKind) -> &'a SlideObject {
    theme.layout(&slide.layout).unwrap().objects.iter().find(|o| o.placeholder == Some(kind)).unwrap()
}

fn font_size(o: &SlideObject) -> Option<f64> {
    o.text_content().and_then(|t| t.char_style.font_size)
}

fn presentation(ws: &Workspace, doc: &DocId) -> Presentation {
    ws.read(doc, |s| s.presentation().clone()).unwrap()
}

#[test]
fn new_standard_document_is_on_keynote_4x3_layouts() {
    let ws: Arc<Workspace> = Workspace::new();
    let doc = ws.create_chosen_document("white", Some(STANDARD), DocumentLocale::default(), Origin::User).unwrap();
    let p = presentation(&ws, &doc);
    assert_eq!(p.slide_size, STANDARD);
    let title = placeholder(&p.slides[0], PlaceholderKind::Title);
    assert!(near(title.frame, Frame::new(55.0, 146.0, 914.0, 260.0)), "{:?}", title.frame);
    assert_eq!(font_size(title), Some(82.0));
    assert_eq!(*p.theme, theme_for_size(&mk_themes::theme_by_id("white").unwrap(), DEFAULT_SLIDE_SIZE, STANDARD));
}

#[test]
fn document_size_change_scales_everything_by_k_around_centre_and_undoes_in_one_step() {
    let ws: Arc<Workspace> = Workspace::new();
    let doc = ws.create_chosen_document("white", None, DocumentLocale::default(), Origin::User).unwrap();
    let before = presentation(&ws, &doc);
    let slide = before.slides[0].id.clone();
    let mut shape = SlideObject::shape(Frame::new(192.0, 108.0, 384.0, 216.0), ShapeGeometry::Rectangle, Fill::None);
    if let ObjectContent::Shape(s) = &mut shape.content {
        let mut text = TextContent::default();
        text.char_style.font_size = Some(45.0);
        s.text = Some(text);
    }
    let shape_id = shape.id.clone();
    let opts = ExecOptions::new(Origin::User);
    ws.execute(&doc, Command::InsertObjects { slide: slide.clone(), objects: vec![shape], index: None }, &opts).unwrap();
    let wide = presentation(&ws, &doc);

    ws.execute(&doc, Command::SetSlideSize { size: STANDARD }, &opts).unwrap();
    let p = presentation(&ws, &doc);
    // k = 1024 / 1920, слайд 576 высотой встаёт по центру 768: сдвиг 96.
    let k = 1024.0 / 1920.0;
    let moved = p.slides[0].object(&shape_id).unwrap();
    assert!(near(moved.frame, Frame::new(192.0 * k, 108.0 * k + 96.0, 384.0 * k, 216.0 * k)), "{:?}", moved.frame);
    assert!((font_size(moved).unwrap() - 45.0 * k).abs() < 1e-9);
    // Тема — с макетами 4:3, заполнитель ×k, а кегль макета — кегль макета 4:3.
    assert_eq!(*p.theme, theme_for_size(&wide.theme, DEFAULT_SLIDE_SIZE, STANDARD));
    let (old, new) = (placeholder(&wide.slides[0], PlaceholderKind::Title), placeholder(&p.slides[0], PlaceholderKind::Title));
    assert!(near(new.frame, Frame::new(old.frame.x * k, old.frame.y * k + 96.0, old.frame.width * k, old.frame.height * k)));
    assert_eq!(font_size(new), font_size(layout_object(&p.theme, &p.slides[0], PlaceholderKind::Title)));

    ws.undo(&doc, Origin::User).unwrap();
    assert_eq!(presentation(&ws, &doc), wide);
}

#[test]
fn theme_change_to_4x3_puts_untouched_placeholders_on_new_layout_and_scales_the_rest() {
    let ws: Arc<Workspace> = Workspace::new();
    let doc = ws.create_chosen_document("white", None, DocumentLocale::default(), Origin::User).unwrap();
    let wide = presentation(&ws, &doc);
    let subtitle = placeholder(&wide.slides[0], PlaceholderKind::Subtitle).clone();
    let moved_to = Frame { x: subtitle.frame.x + 96.0, ..subtitle.frame };
    let opts = ExecOptions::new(Origin::User);
    ws.execute(&doc, Command::SetObjectFrames { slide: wide.slides[0].id.clone(), frames: vec![ObjectFrame { id: subtitle.id.clone(), frame: moved_to }] }, &opts).unwrap();

    ws.change_theme_with(&doc, "black", ThemeChange { keep_style_changes: true, size: Some(STANDARD) }, Origin::User).unwrap();
    let p = presentation(&ws, &doc);
    assert_eq!(p.slide_size, STANDARD);
    assert_eq!(*p.theme, theme_for_size(&mk_themes::theme_by_id("black").unwrap(), DEFAULT_SLIDE_SIZE, STANDARD));
    let title = placeholder(&p.slides[0], PlaceholderKind::Title);
    assert_eq!(title.frame, layout_object(&p.theme, &p.slides[0], PlaceholderKind::Title).frame, "нетронутый — по макету 4:3");
    let k = 1024.0 / 1920.0;
    let sub = placeholder(&p.slides[0], PlaceholderKind::Subtitle);
    assert!(near(sub.frame, Frame::new(moved_to.x * k, moved_to.y * k + 96.0, moved_to.width * k, moved_to.height * k)), "сдвинутый — ×k: {:?}", sub.frame);

    ws.undo(&doc, Origin::User).unwrap();
    let back = presentation(&ws, &doc);
    assert_eq!(back.slide_size, DEFAULT_SLIDE_SIZE);
    assert_eq!(back.theme.id.as_str(), "white");
}

#[test]
fn theme_change_in_4x3_document_keeps_size_and_takes_4x3_layouts() {
    let ws: Arc<Workspace> = Workspace::new();
    let doc = ws.create_chosen_document("white", Some(STANDARD), DocumentLocale::default(), Origin::User).unwrap();
    ws.change_theme_with(&doc, "black", ThemeChange::default(), Origin::User).unwrap();
    let p = presentation(&ws, &doc);
    assert_eq!(p.slide_size, STANDARD);
    let title = placeholder(&p.slides[0], PlaceholderKind::Title);
    assert!(near(title.frame, layout_object(&p.theme, &p.slides[0], PlaceholderKind::Title).frame));
    assert_eq!(*p.theme, theme_for_size(&mk_themes::theme_by_id("black").unwrap(), DEFAULT_SLIDE_SIZE, STANDARD));
}
