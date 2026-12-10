//! Правленые макеты слайдов (режим «Редактировать макеты») в PPTX и обратно.
mod common;

use std::sync::Arc;

use common::*;
use mk_interop::{export_pptx, import_pptx};
use mk_model::*;

fn edited_document() -> Document {
    let mut doc = sample_document();
    let theme = Arc::make_mut(&mut doc.presentation.theme);

    // Свой вид стандартного макета: имя, место заголовка, фон и полоса.
    let tb = theme.layouts.iter_mut().find(|l| l.id.as_str() == "title-body").unwrap();
    tb.name = "Мой текст".into();
    tb.background = Some(Fill::solid(Color::rgb(0x10, 0x20, 0x30)));
    tb.objects.insert(0, SlideObject::shape(Frame::new(0.0, 1040.0, 1920.0, 40.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(0xff, 0x9f, 0x0a))));
    let title = tb.objects.iter_mut().find(|o| o.placeholder == Some(PlaceholderKind::Title)).unwrap();
    title.frame.y = 40.0;

    // Новый макет со слайдом и новый макет без слайдов.
    let mut quote = theme.layout(&"title-only".into()).unwrap().clone();
    quote.id = "my-quote".into();
    quote.name = "Цитата".into();
    quote.background = Some(Fill::solid(Color::rgb(0x30, 0x30, 0x30)));
    let spare = Layout { id: "spare".into(), name: "Запас".into(), background: None, objects: vec![], hidden_placeholders: vec![], guides: Vec::new() };
    theme.layouts.push(quote);
    theme.layouts.push(spare);

    let mut s = Slide::new("my-quote".into());
    let mut t = theme.layout(&"my-quote".into()).unwrap().placeholders().next().unwrap().clone();
    t.id = ObjectId::random();
    t.text_content_mut().unwrap().body = TextBody::plain("Мысль");
    s.objects.push(t);
    doc.presentation.slides.push(Arc::new(s));
    doc
}

#[test]
fn edited_and_added_layouts_survive_pptx_round_trip() {
    let doc = edited_document();
    let (back, _) = import_pptx(&export_pptx(&doc).unwrap()).unwrap();
    let theme = &back.presentation.theme;

    let tb = theme.layout(&"title-body".into()).expect("стандартный макет на месте");
    assert_eq!(tb.name, "Мой текст", "имя макета");
    assert!(tb.background.is_some(), "фон макета");
    assert_eq!(tb.decorations().filter(|o| (o.frame.y - 1040.0).abs() < 1.0).count(), 1, "полоса макета");
    let title = tb.placeholders().find(|o| o.placeholder == Some(PlaceholderKind::Title)).unwrap();
    assert!((title.frame.y - 40.0).abs() < 1.0, "место заголовка: {}", title.frame.y);

    let quote = theme.layout(&"my-quote".into()).expect("новый макет остаётся своим, а не сливается с «Только заголовок»");
    assert_eq!(quote.name, "Цитата");
    assert!(quote.background.is_some());
    assert_eq!(back.presentation.slides.last().unwrap().layout.as_str(), "my-quote");
    let only = theme.layout(&"title-only".into()).unwrap();
    assert!(only.background.is_none(), "«Только заголовок» не перенял фон «Цитаты»");

    let three = theme.layout(&"photo-3up".into()).unwrap();
    let media: Vec<_> = three.placeholders().filter(|o| o.placeholder == Some(PlaceholderKind::Media)).collect();
    assert_eq!(media.len(), 3, "заполнители-картинки макета переносятся");
    assert!(media.iter().all(|o| o.is_empty_media_placeholder()));

    let spare = theme.layout(&"spare".into()).expect("макет без слайдов тоже переносится");
    assert_eq!(spare.name, "Запас");
    let order: Vec<&str> = theme.layouts.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(order, ["title", "title-photo", "title-photo-alt", "title-body", "bullets", "title-bullets-photo", "title-bullets-video-small", "title-bullets-video-large", "section", "title-only", "agenda", "statement", "big-fact", "quote", "photo-3up", "photo", "blank", "my-quote", "spare"]);
}

#[test]
fn edited_layouts_round_trip_is_stable() {
    let (once, _) = import_pptx(&export_pptx(&edited_document()).unwrap()).unwrap();
    let (twice, _) = import_pptx(&export_pptx(&once).unwrap()).unwrap();
    let names = |d: &Document| d.presentation.theme.layouts.iter().map(|l| (l.id.0.clone(), l.name.clone(), l.objects.len())).collect::<Vec<_>>();
    assert_eq!(names(&once), names(&twice));
}

/// Заголовок, включённый галочкой на «Пустом», — из скрытых заполнителей макета
/// (левая половина, как у Keynote). После PPTX и обратно он там же, а не шириной
/// «Заголовка и пунктов»; скрытые заполнители своего макета тоже переносятся.
#[test]
fn blank_layout_hidden_title_survives_pptx_round_trip() {
    let mut doc = sample_document();
    let theme = Arc::make_mut(&mut doc.presentation.theme);
    let mut own = theme.layout(&"blank".into()).unwrap().clone();
    own.id = "my-blank".into();
    own.name = "Мой пустой".into();
    theme.layouts.push(own);
    let hidden = theme.layout(&"blank".into()).unwrap().hidden_placeholders.clone();
    let title = hidden.iter().find(|o| o.placeholder == Some(PlaceholderKind::Title)).unwrap();
    assert_eq!(title.frame.width, 825.0);

    let mut s = Slide::new("blank".into());
    let mut t = title.placeholder_copy();
    t.id = ObjectId::random();
    t.text_content_mut().unwrap().body = TextBody::plain("Слева");
    s.objects.push(t);
    doc.presentation.slides.push(Arc::new(s));

    let (back, _) = import_pptx(&export_pptx(&doc).unwrap()).unwrap();
    let slide = back.presentation.slides.last().unwrap();
    assert_eq!(slide.layout.as_str(), "blank");
    let t = slide.objects.iter().find(|o| o.placeholder == Some(PlaceholderKind::Title)).expect("заголовок на месте");
    assert!((t.frame.width - 825.0).abs() < 1.0 && (t.frame.x - 95.0).abs() < 1.0, "заголовок в левой половине: {:?}", t.frame);
    let mine = back.presentation.theme.layout(&"my-blank".into()).expect("свой макет");
    let widths: Vec<f64> = mine.hidden_placeholders.iter().map(|o| o.frame.width.round()).collect();
    assert_eq!(widths, vec![825.0, 825.0], "скрытые заполнители своего макета переносятся");
}

/// Свой макет «my-blank» со скрытыми заполнителями `hidden` — через PPTX и обратно.
fn hidden_after_round_trip(hidden: impl Fn(&SlideObject) -> Vec<SlideObject>) -> (usize, Vec<SlideObject>) {
    let mut doc = sample_document();
    let theme = Arc::make_mut(&mut doc.presentation.theme);
    let mut own = theme.layout(&"blank".into()).unwrap().clone();
    own.id = "my-blank".into();
    own.name = "Мой пустой".into();
    let title = own.hidden_placeholders.iter().find(|o| o.placeholder == Some(PlaceholderKind::Title)).unwrap().clone();
    own.hidden_placeholders = hidden(&title);
    let json_len = serde_json::to_string(&own.hidden_placeholders).unwrap().len();
    theme.layouts.push(own);
    let (back, _) = import_pptx(&export_pptx(&doc).unwrap()).unwrap();
    (json_len, back.presentation.theme.layout(&"my-blank".into()).expect("свой макет").hidden_placeholders.clone())
}

/// Чужой PPTX с нашим расширением не раздувает макет: по одному заполнителю на роль,
/// не-заполнители отбрасываются.
#[test]
fn hidden_placeholders_from_file_keep_one_per_role() {
    let (len, back) = hidden_after_round_trip(|title| {
        let mut plain = title.clone();
        plain.placeholder = None;
        std::iter::repeat(title.clone()).take(100).chain([plain]).collect()
    });
    assert!(len < 256 * 1024, "текст расширения меньше предела: {len}");
    let kinds: Vec<_> = back.iter().map(|o| o.placeholder).collect();
    assert_eq!(kinds, vec![Some(PlaceholderKind::Title)]);
}

/// Расширение длиннее 256 КБ не читается вовсе.
#[test]
fn hidden_placeholders_over_limit_are_ignored() {
    let (len, back) = hidden_after_round_trip(|title| std::iter::repeat(title.clone()).take(2000).collect());
    assert!(len > 256 * 1024, "текст расширения больше предела: {len}");
    assert!(back.is_empty(), "ранний выход: {}", back.len());
}
