use std::sync::Arc;

use mk_model::*;

fn sample_theme() -> Theme {
    Theme {
        id: ThemeId("t".into()),
        name: "Тест".into(),
        palette: ThemePalette { background: Color::WHITE, text: Color::BLACK, accents: vec![Color::rgb(255, 0, 0)], named: vec![], chart_colors: Vec::new() },
        background: Fill::solid(Color::WHITE),
        text_styles: ThemeTextStyles {
            default: TextStyle {
                char_style: CharStyle { font_family: Some("Inter".into()), font_size: Some(30.0), color: Some(Color::BLACK), ..Default::default() },
                paragraph_style: ParagraphStyle { align: Some(TextAlign::Left), ..Default::default() },
            },
            title: TextStyle { char_style: CharStyle { font_size: Some(80.0), bold: Some(true), ..Default::default() }, ..Default::default() },
            ..Default::default()
        },
        layouts: vec![Layout { id: "blank".into(), name: "Пустой".into(), background: None, objects: vec![], hidden_placeholders: vec![], guides: Vec::new() }],
        char_styles: vec![],
        shape_styles: vec![],
        text_box_styles: vec![],
        table_styles: vec![],
        image_styles: vec![],
        line_styles: vec![],
        own_shape_styles: Vec::new(),
        own_text_box_styles: Vec::new(),
        keynote_image_styles: None,
        theme_image_styles: Vec::new(),
        theme_line_styles: Vec::new(),
        keynote_line_styles: None,
        style_grids_edited: false,
        custom: false,
        list_styles: mk_model::builtin_list_styles(),
        paragraph_styles: Vec::new(),
        role_style_names: Vec::new(),
        style_shortcuts: Vec::new(),
        new_shape_fill: None,
        new_shape_shadow: None,
    }
}

fn sample_presentation() -> Presentation {
    let mut slide = Slide::new("blank".into());
    let mut title = TextContent::new(TextRole::Title, "Привет");
    title.body.paragraphs[0].runs.push(TextRun { text: " мир".into(), style: CharStyle { italic: Some(true), ..Default::default() }, ..Default::default() });
    slide.objects.push(SlideObject::text(Frame::new(10.0, 20.0, 300.0, 100.0), title));
    slide.objects.push(SlideObject::shape(Frame::new(0.0, 0.0, 50.0, 50.0), ShapeGeometry::Star { points: 5, inner_ratio: 0.5 }, Fill::solid(Color::rgb(1, 2, 3))));
    slide.objects.push(SlideObject::image(Frame::new(0.0, 0.0, 50.0, 50.0), MediaId::for_bytes(b"img")));
    slide.objects.push(SlideObject::new(
        Frame::new(0.0, 0.0, 200.0, 80.0),
        ObjectContent::Table(TableObject {
            columns: vec![100.0, 100.0],
            rows: vec![TableRow { height: 40.0, cells: vec![TableCell::new("a"), TableCell::new("b")] }],
            border: Some(Stroke { color: Color::BLACK, width: 1.0, dash: DashStyle::Solid }),
            header_rows: 1,
            ..TableObject::new(Vec::new(), Vec::new())
        }),
    ));
    slide.notes = "Заметка".into();
    slide.transition = Some(Transition { effect: TransitionEffect::Push { direction: Direction::Left }, duration_ms: 500, trigger: TransitionTrigger::OnClick });
    slide.builds.push(Build {
        id: BuildId::random(),
        object: slide.objects[0].id.clone(),
        phase: BuildPhase::In,
        effect: BuildEffect::Dissolve,
        trigger: BuildTrigger::AfterPrevious { delay_ms: 100 },
        duration_ms: 300,
        delivery: BuildDelivery::ByParagraph,
        range: None,
        text_animation: None,
    });
    Presentation { title: "Тест".into(), slide_size: Size::new(1920.0, 1080.0), theme: Arc::new(sample_theme()), slides: vec![Arc::new(slide)], show: ShowSettings::default(), view: ViewSettings::default(), comment_colors: Default::default(), recording: None, locale: Default::default(), formula_moment: Default::default(), stock_quotes: Default::default() }
}

#[test]
fn presentation_survives_json_roundtrip() {
    let p = sample_presentation();
    let json = serde_json::to_string_pretty(&p).unwrap();
    let back: Presentation = serde_json::from_str(&json).unwrap();
    assert_eq!(p, back);
}

#[test]
fn json_contract_uses_camel_case_and_type_tags() {
    let p = sample_presentation();
    let v = serde_json::to_value(&p).unwrap();
    let obj = &v["slides"][0]["objects"][0];
    assert_eq!(obj["content"]["type"], "text");
    assert_eq!(obj["frame"]["rotation"], 0.0);
    assert_eq!(v["slideSize"]["width"], 1920.0);
    assert_eq!(v["slides"][0]["objects"][1]["content"]["geometry"]["type"], "star");
    assert_eq!(v["slides"][0]["objects"][1]["content"]["geometry"]["innerRatio"], 0.5);
    assert_eq!(v["slides"][0]["objects"][1]["content"]["fill"]["color"], "#010203");
    assert_eq!(v["slides"][0]["transition"]["effect"], serde_json::json!({"type": "push", "direction": "left"}));
    assert_eq!(v["slides"][0]["builds"][0]["trigger"], serde_json::json!({"type": "afterPrevious", "delayMs": 100}));
    // Необязательные поля стиля не пишутся
    assert!(obj["content"]["text"]["charStyle"].as_object().unwrap().is_empty());
}

#[test]
fn missing_optional_fields_get_defaults() {
    let json = r#"{"id":"o_1","frame":{"x":0,"y":0,"width":10,"height":10},
        "content":{"type":"shape","geometry":{"type":"ellipse"}}}"#;
    let o: SlideObject = serde_json::from_str(json).unwrap();
    assert_eq!(o.opacity, 1.0);
    assert!(!o.locked);
    match o.content {
        ObjectContent::Shape(s) => assert_eq!(s.fill, Fill::None),
        _ => panic!(),
    }
}

#[test]
fn color_parses_and_prints_hex() {
    assert_eq!(Color::parse("#fff"), Some(Color::WHITE));
    assert_eq!(Color::parse("#0a84ff"), Some(Color::rgb(10, 132, 255)));
    assert_eq!(Color::parse("#00000080"), Some(Color::rgba(0, 0, 0, 128)));
    assert_eq!(Color::parse("red"), None);
    assert_eq!(Color::rgba(1, 2, 3, 4).to_hex(), "#01020304");
    assert!(serde_json::from_str::<Color>("\"#zz\"").is_err());
}

#[test]
fn text_style_cascade_goes_theme_role_object_paragraph_run() {
    let theme = sample_theme();
    let mut content = TextContent::new(TextRole::Title, "x");
    content.char_style.color = Some(Color::rgb(9, 9, 9));
    let cascade = TextStyleCascade::new(&theme, &content);
    let plain = cascade.run(&CharStyle::default());
    assert_eq!(plain.font_family, "Inter");
    assert_eq!(plain.font_size, 80.0); // из роли title
    assert!(plain.bold);
    assert_eq!(plain.color, Color::rgb(9, 9, 9)); // из объекта
    let run = cascade.run(&CharStyle { font_size: Some(12.0), ..Default::default() });
    assert_eq!(run.font_size, 12.0);
    let para = cascade.paragraph(&ParagraphStyle { align: Some(TextAlign::Center), ..Default::default() });
    assert_eq!(para.align, TextAlign::Center);
    assert_eq!(para.line_spacing, 1.0);
}

#[test]
fn media_library_dedupes_by_content_and_document_lists_referenced_media() {
    let mut media = MediaLibrary::default();
    let a = media.insert(b"img".to_vec(), "image/png", Some((1, 1)));
    let b = media.insert(b"img".to_vec(), "image/png", None);
    let unused = media.insert(b"other".to_vec(), "image/png", None);
    assert_eq!(a, b);
    assert_eq!(media.len(), 2);
    let doc = Document { presentation: sample_presentation(), media };
    let refs = doc.referenced_media();
    assert!(refs.contains(&a));
    assert!(!refs.contains(&unused));
}

#[test]
fn ids_are_prefixed_and_unique() {
    let a = SlideId::random();
    let b = SlideId::random();
    assert!(a.as_str().starts_with("s_"));
    assert_ne!(a, b);
    assert_eq!(MediaId::for_bytes(b"abc").as_str().len(), 64);
}

#[test]
fn text_body_plain_splits_paragraphs() {
    let body = TextBody::plain("раз\nдва");
    assert_eq!(body.paragraphs.len(), 2);
    assert_eq!(body.text(), "раз\nдва");
    assert!(!body.is_empty());
    assert!(TextBody::plain("").is_empty());
}

#[test]
fn sniff_mime_detects_common_images() {
    assert_eq!(sniff_mime(b"\x89PNG\r\n\x1a\nxxxx"), Some("image/png"));
    assert_eq!(sniff_mime(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("image/jpeg"));
    assert_eq!(sniff_mime(b"<?xml?><svg xmlns=..."), Some("image/svg+xml"));
    assert_eq!(sniff_mime(b"hello"), None);
}

#[test]
fn zoom_transition_has_json_tag() {
    let t = Transition { effect: TransitionEffect::Zoom { motion: ZoomMotion::Down, bounce: true }, duration_ms: 700, trigger: TransitionTrigger::OnClick };
    let json = serde_json::to_value(&t).unwrap();
    assert_eq!(json["effect"]["type"], "zoom");
    assert_eq!(json["effect"]["motion"], "down");
    assert_eq!(json["effect"]["bounce"], true);
    assert_eq!(serde_json::from_value::<Transition>(json).unwrap(), t);
}

#[test]
fn old_zoom_without_motion_keeps_its_look() {
    // Файлы до направлений «Масштаба»: прежний вид перехода, без «Отскока».
    let e: TransitionEffect = serde_json::from_value(serde_json::json!({ "type": "zoom" })).unwrap();
    assert_eq!(e, TransitionEffect::Zoom { motion: ZoomMotion::LEGACY, bounce: false });
}

#[test]
fn old_documents_without_new_fields_load_with_defaults() {
    let o: SlideObject = serde_json::from_value(serde_json::json!({
        "id": "o1",
        "frame": { "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0 },
        "content": { "type": "text", "text": { "body": { "paragraphs": [] } } }
    }))
    .unwrap();
    assert!(!o.flip_horizontal && !o.flip_vertical && !o.lock_aspect && o.reflection.is_none());
    let ObjectContent::Text(t) = &o.content else { panic!() };
    assert_eq!(t.text.columns, 1);
    assert_eq!(TextContent::default().columns, 1);
}

#[test]
fn named_char_style_sits_between_object_and_run() {
    let mut theme = sample_theme();
    theme.char_styles.push(NamedCharStyle { name: "Акцент".into(), style: CharStyle { italic: Some(true), font_size: Some(50.0), ..Default::default() } });
    let content = TextContent::new(TextRole::Body, "x");
    let cascade = TextStyleCascade::new(&theme, &content);
    let run = TextRun { text: "x".into(), style: CharStyle { font_size: Some(12.0), ..Default::default() }, char_style_name: Some("Акцент".into()) };
    let r = cascade.text_run(&run);
    assert!(r.italic);
    assert_eq!(r.font_size, 12.0);
}

#[test]
fn font_weight_decides_boldness() {
    let r = ResolvedCharStyle::from_partial(&CharStyle { font_weight: Some(300), bold: Some(true), ..Default::default() });
    assert!(!r.bold);
    assert_eq!(r.font_weight, 300);
    assert_eq!(ResolvedCharStyle::from_partial(&CharStyle { bold: Some(true), ..Default::default() }).font_weight, 700);
}

fn styled() -> ObjectStyle {
    ObjectStyle {
        fill: Fill::solid(Color::rgb(10, 20, 30)),
        stroke: Some(Stroke { color: Color::rgb(1, 2, 3), width: 3.0, dash: DashStyle::Solid }),
        shadow: Some(Shadow::drop(Color::BLACK, 1.0, 2.0, 3.0)),
        reflection: Some(Reflection { opacity: 0.4 }),
        text_color: Some(Color::rgb(250, 250, 250)),
        line_ends: None,
    }
}

#[test]
fn style_from_theme_replaces_fill_stroke_shadow_reflection_and_text_color() {
    let mut shape = SlideObject::shape(Frame::new(0.0, 0.0, 100.0, 50.0), ShapeGeometry::Ellipse, Fill::solid(Color::WHITE));
    let mut text = TextContent::new(TextRole::Label, "Привет");
    text.body.paragraphs[0].runs[0].style.color = Some(Color::rgb(9, 9, 9));
    if let ObjectContent::Shape(s) = &mut shape.content {
        s.text = Some(text);
    }
    shape.apply_style(&styled());
    assert_eq!(shape.shadow, styled().shadow);
    assert_eq!(shape.reflection, Some(Reflection { opacity: 0.4 }));
    let ObjectContent::Shape(s) = &shape.content else { panic!() };
    assert_eq!(s.fill, Fill::solid(Color::rgb(10, 20, 30)));
    assert_eq!(s.stroke, styled().stroke);
    let t = s.text.as_ref().unwrap();
    assert_eq!(t.char_style.color, Some(Color::rgb(250, 250, 250)));
    assert_eq!(t.body.paragraphs[0].runs[0].style.color, None, "цвет куска текста не перебивает цвет стиля");
}

#[test]
fn style_without_shadow_removes_the_old_one() {
    let mut text = SlideObject::text(Frame::new(0.0, 0.0, 100.0, 50.0), TextContent::new(TextRole::Body, "Текст"));
    text.shadow = styled().shadow;
    text.reflection = styled().reflection;
    text.apply_style(&ObjectStyle { fill: Fill::None, ..Default::default() });
    assert!(text.shadow.is_none() && text.reflection.is_none());
    let ObjectContent::Text(t) = &text.content else { panic!() };
    assert_eq!(t.fill, Fill::None);
    assert!(t.stroke.is_none());
}

#[test]
fn style_leaves_pictures_tables_and_groups_alone() {
    let mut group = SlideObject::new(Frame::new(0.0, 0.0, 10.0, 10.0), ObjectContent::Group(GroupObject { objects: vec![] }));
    let before = group.clone();
    group.apply_style(&styled());
    assert_eq!(group, before);
}

#[test]
fn sniff_audio_mime_detects_common_sound_files_but_not_images() {
    assert_eq!(sniff_audio_mime(b"ID3\x04\x00\x00\x00\x00"), Some("audio/mpeg"));
    assert_eq!(sniff_audio_mime(&[0xFF, 0xFB, 0x90, 0x64]), Some("audio/mpeg"));
    assert_eq!(sniff_audio_mime(b"\x00\x00\x00\x20ftypM4A \x00\x00\x00\x00"), Some("audio/mp4"));
    assert_eq!(sniff_audio_mime(b"RIFF\x24\x00\x00\x00WAVEfmt "), Some("audio/wav"));
    assert_eq!(sniff_audio_mime(b"FORM\x00\x00\x00\x00AIFFCOMM"), Some("audio/aiff"));
    assert_eq!(sniff_audio_mime(b"\x89PNG\r\n\x1a\nxxxx"), None);
    assert_eq!(sniff_mime(b"ID3\x04\x00\x00\x00\x00"), None, "звук не принимается за картинку");
    assert_eq!(extension_for_mime("audio/mpeg"), "mp3");
    assert_eq!(extension_for_mime("audio/mp4"), "m4a");
}

#[test]
fn soundtrack_is_off_by_default_and_its_files_count_as_used_media() {
    let show = ShowSettings::default();
    assert_eq!(show.soundtrack.mode, SoundtrackMode::Off);
    assert_eq!(show.soundtrack.volume, 1.0);
    let old: ShowSettings = serde_json::from_value(serde_json::json!({ "loopShow": true })).unwrap();
    assert_eq!(old.soundtrack, Soundtrack::default(), "старые файлы без саундтрека открываются");

    let mut media = MediaLibrary::default();
    let song = media.insert(b"ID3\x04song".to_vec(), "audio/mpeg", None);
    let mut presentation = Presentation {
        title: "t".into(),
        slide_size: Size { width: 1920.0, height: 1080.0 },
        theme: Arc::new(sample_theme()),
        slides: vec![],
        show: ShowSettings::default(),
        view: ViewSettings::default(),
        comment_colors: Default::default(),
        recording: None,
        locale: Default::default(), formula_moment: Default::default(), stock_quotes: Default::default(),
    };
    presentation.show.soundtrack = Soundtrack { mode: SoundtrackMode::Loop, volume: 0.5, tracks: vec![SoundtrackTrack { media: song.clone(), name: "Песня.mp3".into() }] };
    let json = serde_json::to_value(&presentation.show).unwrap();
    assert_eq!(json["soundtrack"]["mode"], "loop");
    assert_eq!(json["soundtrack"]["tracks"][0]["name"], "Песня.mp3");
    let doc = Document { presentation, media };
    assert!(doc.referenced_media().contains(&song));
}

#[test]
fn magic_move_fades_unmatched_objects_by_default_and_in_old_documents() {
    let old: TransitionEffect = serde_json::from_str(r#"{"type":"magicMove"}"#).unwrap();
    assert_eq!(old, TransitionEffect::MagicMove { fade_unmatched: true, matching: TextUnit::Object });
    let off = serde_json::to_value(TransitionEffect::MagicMove { fade_unmatched: false, matching: TextUnit::Object }).unwrap();
    assert_eq!(off, serde_json::json!({ "type": "magicMove", "fadeUnmatched": false }), "сопоставление по объектам не пишется");
}

/// «Сопоставление: Слов / Символов» у «Волшебного сдвига» пишется в документ и читается обратно.
#[test]
fn magic_move_keeps_matching_by_words_and_characters() {
    for (matching, name) in [(TextUnit::Word, "word"), (TextUnit::Character, "character")] {
        let e = TransitionEffect::MagicMove { fade_unmatched: true, matching };
        let json = serde_json::to_value(&e).unwrap();
        assert_eq!(json, serde_json::json!({ "type": "magicMove", "fadeUnmatched": true, "matching": name }));
        assert_eq!(serde_json::from_value::<TransitionEffect>(json).unwrap(), e);
    }
}

#[test]
fn view_zoom_is_fit_by_default_and_in_old_documents() {
    assert_eq!(ViewSettings::default().zoom, None, "по умолчанию — «По размеру окна»");
    let old: ViewSettings = serde_json::from_value(serde_json::json!({ "navigatorHidden": true })).unwrap();
    assert_eq!(old.zoom, None);
    let view = ViewSettings { zoom: Some(1.5), ..ViewSettings::default() };
    let json = serde_json::to_value(&view).unwrap();
    assert_eq!(json["zoom"], 1.5);
    assert!(serde_json::to_value(ViewSettings::default()).unwrap().get("zoom").is_none(), "«По размеру окна» не пишется");
}

#[test]
fn object_title_and_caption_survive_json_and_are_optional() {
    let mut o = SlideObject::shape(Frame::new(0.0, 0.0, 100.0, 50.0), ShapeGeometry::Rectangle, Fill::solid(Color::WHITE));
    let json = serde_json::to_value(&o).unwrap();
    assert!(json.get("title").is_none() && json.get("caption").is_none(), "без заголовка и подписи — полей нет: {json}");
    let mut title = ObjectTitle::new("Итоги");
    title.position = TitlePosition::Bottom;
    o.title = Some(title);
    o.caption = Some(object_label_text("Фото: автор"));
    let back: SlideObject = serde_json::from_value(serde_json::to_value(&o).unwrap()).unwrap();
    assert_eq!(back, o);
    let t = back.title.unwrap();
    assert_eq!((t.text.body.text(), t.position), ("Итоги".to_string(), TitlePosition::Bottom));
    assert_eq!(t.text.role, TextRole::Caption);
    // Замер Keynote (s55): слева, 16 пт, отступ около 4 пт.
    assert_eq!(t.text.paragraph_style.align, Some(TextAlign::Left), "как в Keynote — по левому краю объекта");
    assert_eq!(t.text.char_style.font_size, Some(16.0));
    assert_eq!(t.text.insets, Insets { top: 4.0, right: 4.0, bottom: 6.0, left: 4.0 });
    assert_eq!(ObjectTitle::new("x").position, TitlePosition::Top, "по умолчанию «Вверху»");
}

#[test]
fn image_adjustments_and_instant_alpha_survive_json_and_are_optional() {
    let plain = ImageObject::new(MediaId::for_bytes(b"img"));
    let json = serde_json::to_value(&plain).unwrap();
    for k in ["fileName", "adjustments", "alphaCuts"] {
        assert!(json.get(k).is_none(), "у простой картинки нет поля {k}: {json}");
    }
    assert!(!plain.is_processed());

    let mut img = plain.clone();
    img.file_name = Some("Фото.jpeg".into());
    img.adjustments = Some(ImageAdjustments { exposure: 0.25, saturation: -1.0, black_level: 0.1, white_level: 0.9, ..Default::default() });
    img.alpha_cuts = vec![AlphaCut { x: 0.1, y: 0.2, tolerance: 0.3, everywhere: true }];
    let back: ImageObject = serde_json::from_value(serde_json::to_value(&img).unwrap()).unwrap();
    assert_eq!(back, img);
    assert!(img.is_processed());

    // Нейтральные регулировки картинку не меняют.
    img.alpha_cuts.clear();
    img.adjustments = Some(ImageAdjustments::default());
    assert!(!img.is_processed());
    // Неполные регулировки: остальное — нейтральное, белая точка — 1.
    let partial: ImageAdjustments = serde_json::from_value(serde_json::json!({ "exposure": 0.5 })).unwrap();
    assert_eq!(partial, ImageAdjustments { exposure: 0.5, ..Default::default() });
    assert_eq!(partial.white_level, 1.0);
}

#[test]
fn old_theme_without_text_box_style_still_opens() {
    // Файлы до роли «текстовый блок»: в стилях темы нет `textBox` — стиль пустой, берётся база темы.
    let mut json = serde_json::to_value(&sample_theme().text_styles).unwrap();
    json.as_object_mut().unwrap().remove("textBox");
    let styles: ThemeTextStyles = serde_json::from_value(json).unwrap();
    assert_eq!(styles.text_box, TextStyle::default());
    let mut t = TextContent::new(TextRole::TextBox, "Текст");
    t.role = TextRole::TextBox;
    let json = serde_json::to_string(&t).unwrap();
    assert!(json.contains("\"role\":\"textBox\""), "{json}");
}

#[test]
fn auto_align_puts_numbers_right_and_text_left() {
    for n in ["42", "1 234,5", "-3%", "0.5"] {
        assert_eq!(TextAlign::Auto.for_text(n), TextAlign::Right, "{n}");
    }
    for t in ["Итого", "", "12 шт", "A1"] {
        assert_eq!(TextAlign::Auto.for_text(t), TextAlign::Left, "{t:?}");
    }
    assert_eq!(TextAlign::Center.for_text("42"), TextAlign::Center);
}

#[test]
fn cascade_resolves_auto_align_by_paragraph_text() {
    let theme = sample_theme();
    let mut c = TextContent::new(TextRole::Body, "17\nИтого");
    c.paragraph_style.align = Some(TextAlign::Auto);
    let cascade = TextStyleCascade::new(&theme, &c);
    let aligns: Vec<_> = c.body.paragraphs.iter().map(|p| cascade.paragraph_of(p).align).collect();
    assert_eq!(aligns, [TextAlign::Right, TextAlign::Left]);
}

#[test]
fn auto_align_is_stored_as_auto() {
    assert_eq!(serde_json::to_string(&TextAlign::Auto).unwrap(), "\"auto\"");
    assert_eq!(serde_json::from_str::<TextAlign>("\"left\"").unwrap(), TextAlign::Left);
}

#[test]
fn line_ends_read_old_arrow_flags_and_store_new_kinds_beside_them() {
    // Старая запись: только флажки стрелок.
    let old: ShapeGeometry = serde_json::from_str(r#"{"type":"line","arrowStart":false,"arrowEnd":true}"#).unwrap();
    assert_eq!(old.line_ends(), Some((LineEnd::None, LineEnd::Arrow)));

    // Стрелка и «нет» пишутся по-старому, без поля вида.
    let arrow = ShapeGeometry::line(LineEnd::None, LineEnd::Arrow, None);
    assert_eq!(serde_json::to_value(&arrow).unwrap(), serde_json::json!({"type":"line","arrowStart":false,"arrowEnd":true}));

    // Новый вид — в поле вида; флажок говорит старой версии «на конце что-то есть».
    let mut g = ShapeGeometry::line(LineEnd::Circle, LineEnd::Bar, Some(12.0));
    assert_eq!(
        serde_json::to_value(&g).unwrap(),
        serde_json::json!({"type":"line","arrowStart":true,"arrowEnd":true,"bend":12.0,"startHead":"circle","endHead":"bar"})
    );
    assert_eq!(g.line_ends(), Some((LineEnd::Circle, LineEnd::Bar)));
    let back: ShapeGeometry = serde_json::from_value(serde_json::to_value(&g).unwrap()).unwrap();
    assert_eq!(back, g);

    g.set_line_ends(LineEnd::None, LineEnd::OpenArrow);
    assert_eq!(g.line_ends(), Some((LineEnd::None, LineEnd::OpenArrow)));
    assert_eq!(ShapeGeometry::Rectangle.line_ends(), None);
    assert!(LineEnd::OpenCircle.is_open() && LineEnd::Bar.is_open() && !LineEnd::Diamond.is_open());
    for e in LineEnd::ALL {
        assert_eq!(serde_json::to_value(e).unwrap(), serde_json::json!(e.key()), "имя совпадает с JSON");
        assert_eq!(LineEnd::from_key(e.key()), Some(e));
    }
}

#[test]
fn open_path_has_line_ends_like_keynote_and_closed_one_has_none() {
    // Старая запись пути — без концов: читается, концы «нет».
    let old: ShapeGeometry = serde_json::from_str(r#"{"type":"path","d":"M 0 1 L 1 0"}"#).unwrap();
    assert_eq!(old.line_ends(), Some((LineEnd::None, LineEnd::None)));
    let mut g = old.clone();
    g.set_line_ends(LineEnd::Circle, LineEnd::Arrow);
    assert_eq!(g.line_ends(), Some((LineEnd::Circle, LineEnd::Arrow)));
    assert_eq!(serde_json::to_value(&g).unwrap(), serde_json::json!({"type":"path","d":"M 0 1 L 1 0","startHead":"circle","endHead":"arrow"}));
    g.set_line_ends(LineEnd::None, LineEnd::None);
    assert_eq!(g, old, "«нет» не пишется");
    // У замкнутого контура концов нет.
    let mut closed = ShapeGeometry::path("M 0 0 L 1 0 L 0 1 Z");
    closed.set_line_ends(LineEnd::Arrow, LineEnd::Arrow);
    assert_eq!(closed.line_ends(), None);
    assert_eq!(closed, ShapeGeometry::path("M 0 0 L 1 0 L 0 1 Z"));
}

#[test]
fn elbow_line_runs_corner_to_corner_at_right_angles_and_old_lines_read_without_it() {
    let h = Elbow::new(false, false, false, 0.5);
    assert_eq!(h.points(200.0, 100.0), [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (200.0, 100.0)]);
    let v = Elbow::new(true, false, true, 0.25);
    assert_eq!(v.points(200.0, 100.0), [(200.0, 0.0), (200.0, 25.0), (0.0, 25.0), (0.0, 100.0)]);
    let g = ShapeGeometry::line(LineEnd::None, LineEnd::Arrow, None).with_elbow(Some(h));
    let json = serde_json::to_value(&g).unwrap();
    assert_eq!(json["elbow"], serde_json::json!({"startRight": false, "startBottom": false, "vertical": false, "middle": 0.5}));
    assert_eq!(serde_json::from_value::<ShapeGeometry>(json).unwrap(), g);
    let old: ShapeGeometry = serde_json::from_value(serde_json::json!({"type":"line","arrowStart":false,"arrowEnd":false})).unwrap();
    assert!(matches!(old, ShapeGeometry::Line { elbow: None, .. }));
}

#[test]
fn shadow_kind_is_optional_in_json_and_keeps_keynote_kinds() {
    let old: Shadow = serde_json::from_str(r##"{"color":"#00000080","offsetX":0,"offsetY":2,"blur":5}"##).unwrap();
    assert_eq!(old, Shadow::drop(Color::rgba(0, 0, 0, 128), 0.0, 2.0, 5.0));
    assert!(!serde_json::to_string(&old).unwrap().contains("kind"));
    for kind in [ShadowKind::Contact { perspective: 10.0 }, ShadowKind::Curved { curve: -0.12 }] {
        let s = Shadow { kind: Some(kind), ..old.clone() };
        let back: Shadow = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
    }
}

#[test]
fn shadow_angle_and_distance_follow_keynote() {
    let mut s = Shadow::keynote(None);
    assert_eq!((s.angle(), s.distance(), s.blur, s.color.a), (270.0, 2.0, 5.0, 128));
    s.set_polar(315.0, 10.0);
    assert!((s.offset_x - 7.071068).abs() < 1e-5 && (s.offset_y - 7.071068).abs() < 1e-5, "вниз и вправо: {s:?}");
    assert!((s.angle() - 315.0).abs() < 1e-9);
    s.set_polar(90.0, 4.0);
    assert_eq!((s.offset_x, s.offset_y), (0.0, -4.0));
    let contact = Shadow::keynote(Some(ShadowKind::Contact { perspective: 10.0 }));
    assert_eq!((contact.blur, contact.distance(), contact.color.a), (28.0, 0.0, 191));
}

#[test]
fn object_link_survives_json_and_is_optional() {
    let mut o = SlideObject::shape(Frame::new(0.0, 0.0, 100.0, 50.0), ShapeGeometry::Rectangle, Fill::solid(Color::WHITE));
    let json = serde_json::to_value(&o).unwrap();
    assert!(json.get("link").is_none(), "без ссылки — поля нет: {json}");
    o.link = Some(ObjectLink::Slide { slide: SlideId::from("s_1") });
    let json = serde_json::to_value(&o).unwrap();
    assert_eq!(json["link"], serde_json::json!({ "type": "slide", "slide": "s_1" }));
    let back: SlideObject = serde_json::from_value(json).unwrap();
    assert_eq!(back, o);
    let next = serde_json::to_value(ObjectLink::NextSlide).unwrap();
    assert_eq!(next, serde_json::json!({ "type": "nextSlide" }));
    assert_eq!(serde_json::to_value(ObjectLink::LastViewedSlide).unwrap(), serde_json::json!({ "type": "lastViewedSlide" }));
    // Срез 2: веб‑страница, e‑mail, телефон — как пункты «Добавить ссылку» Keynote.
    let web = ObjectLink::WebPage { url: "example.com".into() };
    assert_eq!(serde_json::to_value(&web).unwrap(), serde_json::json!({ "type": "webPage", "url": "example.com" }));
    let mail = ObjectLink::Email { to: "a@b.ru".into(), subject: "Привет".into() };
    assert_eq!(serde_json::to_value(&mail).unwrap(), serde_json::json!({ "type": "email", "to": "a@b.ru", "subject": "Привет" }));
    let no_subject: ObjectLink = serde_json::from_value(serde_json::json!({ "type": "email", "to": "a@b.ru" })).unwrap();
    assert_eq!(no_subject, ObjectLink::Email { to: "a@b.ru".into(), subject: String::new() });
    let phone = ObjectLink::Phone { number: "8-123".into() };
    assert_eq!(serde_json::to_value(&phone).unwrap(), serde_json::json!({ "type": "phone", "number": "8-123" }));
}
