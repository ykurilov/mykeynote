//! «Стили списков» темы, как у Keynote: стиль даёт поля списка, свои поля абзаца — поверх («*»).
use mk_model::*;

fn text_box(lines: &str) -> TextContent {
    let mut c = TextContent::new(TextRole::TextBox, lines);
    c.paragraph_style.bullet = Some(Bullet::None);
    c.paragraph_style.text_indent = Some(TEXT_BOX_TEXT_INDENT);
    c
}

fn shown(theme: &Theme, c: &TextContent, para: &ParagraphStyle) -> ListStyleShown {
    let cascade = TextStyleCascade::new(theme, c);
    let named = cascade.paragraph_partial(para).list_style;
    theme.list_style_shown(named.as_deref(), &cascade.paragraph(para)).unwrap()
}

#[test]
fn a_new_theme_and_an_old_document_have_the_five_keynote_list_styles() {
    let names: Vec<_> = mk_themes::default_theme().list_styles.iter().map(|s| s.name.clone()).collect();
    assert_eq!(names, ["Нет", "Пункт", "Изображение", "С буквами", "С числами"]);
    let mut old = serde_json::to_value(mk_themes::default_theme()).unwrap();
    old.as_object_mut().unwrap().remove("listStyles");
    let old: Theme = serde_json::from_value(old).unwrap();
    assert_eq!(old.list_styles, builtin_list_styles(), "документ без стилей списков получает стили Keynote");
}

#[test]
fn a_named_style_gives_the_list_fields_and_own_fields_win() {
    let theme = mk_themes::default_theme();
    let mut c = text_box("Один\nДва");
    c.paragraph_style.clear_list_part();
    c.paragraph_style.list_style = Some("С числами".into());
    let cascade = TextStyleCascade::new(&theme, &c);
    let p = cascade.paragraph(&ParagraphStyle::default());
    assert_eq!(p.bullet, Bullet::numbered());
    assert_eq!((p.bullet_indent, p.text_indent, p.indent_per_level), (Some(0.0), Some(70.0), 70.0));
    assert_eq!(shown(&theme, &c, &ParagraphStyle::default()), ListStyleShown { name: "С числами".into(), modified: false });

    let own = ParagraphStyle { text_indent: Some(30.0), ..Default::default() };
    assert_eq!(cascade.paragraph(&own).text_indent, Some(30.0), "своё поле абзаца поверх стиля");
    assert_eq!(shown(&theme, &c, &own), ListStyleShown { name: "С числами".into(), modified: true });

    let other = ParagraphStyle { list_style: Some("Пункт".into()), ..Default::default() };
    let p = cascade.paragraph(&other);
    assert_eq!((p.bullet.clone(), p.text_indent, p.bullet_size), (Bullet::Char { char: "•".into() }, Some(48.0), 1.23), "имя у абзаца главнее имени у объекта");
}

#[test]
fn without_a_name_the_matching_style_is_shown_else_none_with_a_star() {
    let theme = mk_themes::default_theme();
    let c = text_box("Один");
    assert_eq!(shown(&theme, &c, &ParagraphStyle::default()), ListStyleShown { name: "Нет".into(), modified: false }, "новый текстовый блок — «Нет»");
    let numbers = ParagraphStyle { bullet: Some(Bullet::numbered()), list_style: Some("Нет".into()), ..Default::default() };
    assert_eq!(shown(&theme, &c, &numbers), ListStyleShown { name: "Нет".into(), modified: true }, "«Цифры» из «Нет» — «Нет*», как у Keynote");
    let roman = ParagraphStyle { bullet: Some(Bullet::Numbered { start: 1, format: ListNumberFormat { kind: NumberKind::UpperAlpha, wrap: NumberWrap::Parens }, tiered: false, restart: false }), ..Default::default() };
    assert_eq!(shown(&theme, &c, &roman), ListStyleShown { name: "Нет".into(), modified: true }, "без имени и совпадения — «Нет*», как у Keynote для списков из pptx");
    let mut body = TextContent::new(TextRole::Body, "Пункт");
    body.paragraph_style.bullet = Some(Bullet::Char { char: "–".into() });
    body.paragraph_style.text_indent = Some(10.0);
    assert_eq!(shown(&theme, &body, &ParagraphStyle::default()), ListStyleShown { name: "Нет".into(), modified: true }, "и у маркера — «Нет*»");
}

#[test]
fn an_unknown_style_name_is_ignored() {
    let theme = mk_themes::default_theme();
    let mut c = text_box("Один");
    c.paragraph_style.list_style = Some("Нет такого".into());
    let p = TextStyleCascade::new(&theme, &c).paragraph(&ParagraphStyle::default());
    assert_eq!((p.bullet, p.text_indent), (Bullet::None, Some(TEXT_BOX_TEXT_INDENT)));
}

#[test]
fn the_list_style_name_survives_json() {
    let s = ParagraphStyle { list_style: Some("С буквами".into()), ..Default::default() };
    let v = serde_json::to_value(&s).unwrap();
    assert_eq!(v, serde_json::json!({ "listStyle": "С буквами" }));
    assert_eq!(serde_json::from_value::<ParagraphStyle>(v).unwrap(), s);
}

/// Общие случаи с редактором: app/src/editor/logic/listStyles.cases.json.
const CASES: &str = include_str!("../../../app/src/editor/logic/listStyles.cases.json");

#[test]
fn shared_cases_match_the_editor() {
    let cases: serde_json::Value = serde_json::from_str(CASES).unwrap();
    let styles: Vec<NamedListStyle> = serde_json::from_value(cases["styles"].clone()).unwrap();
    assert_eq!(styles, builtin_list_styles(), "стили в общих случаях — те же, что в теме");
    let mut theme = mk_themes::default_theme();
    theme.list_styles = styles;
    theme.text_styles = ThemeTextStyles::default();
    for case in cases["shown"].as_array().unwrap() {
        let para: ParagraphStyle = serde_json::from_value(case["para"].clone()).unwrap();
        let c = TextContent::new(TextRole::TextBox, "Один");
        let got = shown(&theme, &c, &para);
        let want = ListStyleShown { name: case["expect"]["name"].as_str().unwrap().into(), modified: case["expect"]["modified"].as_bool().unwrap() };
        assert_eq!(got, want, "{}", case["why"]);
    }
}
