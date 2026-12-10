//! Титул «Брифинга» по кадру Keynote 14.5 (06.12, подсказки заполнителей): строки заголовка
//! через 119 пт, первая — на 19 пт выше общей рамки титула; подзаголовок на 9 пт ниже.
use mk_model::*;

#[test]
fn briefing_cover_title_and_subtitle_sit_where_keynote_puts_them() {
    let p = mk_themes::new_presentation(mk_themes::theme_by_id("accent").unwrap());
    let find = |kind| p.slides[0].objects.iter().find(|o| o.placeholder == Some(kind)).unwrap().clone();
    let title = find(PlaceholderKind::Title);
    assert!((title.frame.y - 393.76).abs() < 0.01, "{:?}", title.frame);
    let ObjectContent::Text(t) = &title.content else { panic!("текст") };
    assert_eq!(t.text.paragraph_style.line_spacing, Some(0.85));
    let subtitle = find(PlaceholderKind::Subtitle);
    assert!((subtitle.frame.y + subtitle.frame.height - 411.76).abs() < 0.01, "{:?}", subtitle.frame);
}
