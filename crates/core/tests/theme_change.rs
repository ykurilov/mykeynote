//! «Изменить тему…»: одна команда ядра для окна (встроенные и свои темы) и агента.
//! Настройки документа остаются, заполнители без правок встают по новой теме,
//! фигуры в акцентных цветах берут цвета новой темы, всё — одним шагом отмены.
use std::sync::Arc;

use mk_core::*;
use mk_model::*;
use mk_themes::{default_theme, new_presentation, theme_by_id};

fn user() -> ExecOptions {
    ExecOptions::new(Origin::User)
}

/// Документ со своими именованным цветом, стилем изображения, стилем списка и клавишей F1.
fn doc_with_settings(ws: &Workspace) -> DocId {
    let doc = ws.create_document(None);
    let mut theme = ws.read(&doc, |s| (*s.presentation().theme).clone()).unwrap();
    theme.palette.named = vec![NamedColor { name: "Золото".into(), color: Color::rgb(245, 184, 61) }];
    theme.image_styles = vec![ObjectStyle { fill: Fill::solid(Color::rgb(1, 2, 3)), ..ObjectStyle::default() }];
    // Свой стиль линии: красный пунктир со стрелкой на конце.
    theme.line_styles = vec![ObjectStyle {
        fill: Fill::None,
        stroke: Some(Stroke { color: Color::rgb(200, 0, 0), width: 3.0, dash: DashStyle::Dash }),
        line_ends: Some([LineEnd::None, LineEnd::Arrow]),
        ..ObjectStyle::default()
    }];
    theme.own_shape_styles = vec![ObjectStyle { fill: Fill::solid(Color::rgb(4, 5, 6)), ..ObjectStyle::default() }];
    theme.own_text_box_styles = vec![ObjectStyle { fill: Fill::solid(Color::rgb(7, 8, 9)), ..ObjectStyle::default() }];
    // Вновь определённые стили темы — часть темы: после смены их нет.
    theme.keynote_line_styles = Some(vec![]);
    let mut list = theme.list_styles[0].clone();
    list.name = "Мой список".into();
    theme.list_styles.push(list);
    theme.style_shortcuts = vec![StyleShortcut { key: 1, kind: StyleKind::List, style: "Мой список".into() }];
    ws.execute(&doc, Command::SetTheme { theme }, &user()).unwrap();
    doc
}

fn settings(ws: &Workspace, doc: &DocId) -> (Vec<NamedColor>, Vec<ObjectStyle>, Vec<ObjectStyle>, [Vec<ObjectStyle>; 2], Vec<NamedListStyle>, Vec<StyleShortcut>) {
    ws.read(doc, |s| {
        let t = &s.presentation().theme;
        (t.palette.named.clone(), t.image_styles.clone(), t.line_styles.clone(), [t.own_shape_styles.clone(), t.own_text_box_styles.clone()], t.list_styles.clone(), t.style_shortcuts.clone())
    })
    .unwrap()
}

fn theme_id(ws: &Workspace, doc: &DocId) -> String {
    ws.read(doc, |s| s.presentation().theme.id.as_str().to_string()).unwrap()
}

#[test]
fn document_settings_survive_builtin_and_user_theme_change_and_undo_is_one_step() {
    let dir = tempfile::tempdir().unwrap();
    let ws: Arc<Workspace> = Workspace::new();
    ws.set_themes_folder(Some(dir.path().to_path_buf()));
    let mine = ws.add_user_theme(&ws.create_document(None), Some("Чужая")).unwrap();
    let doc = doc_with_settings(&ws);
    let kept = settings(&ws, &doc);
    let first = theme_id(&ws, &doc);

    ws.change_theme(&doc, "ocean", Origin::User).unwrap();
    assert_eq!(theme_id(&ws, &doc), "ocean");
    assert_eq!(ws.read(&doc, |s| s.presentation().theme.keynote_line_styles.clone()).unwrap(), None, "стили линии — от новой темы");
    assert_eq!(settings(&ws, &doc), kept, "встроенная тема");

    ws.change_theme(&doc, &mine.id, Origin::User).unwrap();
    assert_eq!(theme_id(&ws, &doc), mine.id);
    assert_eq!(settings(&ws, &doc), kept, "своя тема");

    ws.undo(&doc, Origin::User).unwrap();
    assert_eq!(theme_id(&ws, &doc), "ocean", "одна отмена — одна смена темы");
    ws.undo(&doc, Origin::User).unwrap();
    assert_eq!(theme_id(&ws, &doc), first);
    assert!(ws.change_theme(&doc, "нет-такой", Origin::User).is_err());
}

#[test]
fn untouched_placeholders_follow_new_layout_and_accent_shapes_are_recolored() {
    let p = new_presentation(default_theme());
    let slide = &p.slides[0];
    let mut target = theme_by_id("ocean").unwrap();
    let layout = target.layouts.iter_mut().find(|l| l.id == slide.layout).unwrap();
    let placeholder = layout.objects.iter_mut().find(|o| o.placeholder.is_some()).unwrap();
    placeholder.frame.x += 37.0;
    let (kind, moved_to) = (placeholder.placeholder.unwrap(), placeholder.frame);

    let old_accent = p.theme.palette.accents[1];
    let mut p = p.clone();
    let accent = SlideObject::shape(Frame::new(0.0, 0.0, 50.0, 50.0), ShapeGeometry::Rectangle, Fill::solid(old_accent));
    let own = SlideObject::shape(Frame::new(0.0, 0.0, 50.0, 50.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(18, 52, 86)));
    let (accent_id, own_id) = (accent.id.clone(), own.id.clone());
    Arc::make_mut(&mut p.slides[0]).objects.extend([accent, own]);

    let Command::Batch { commands, .. } = theme_change_command(&p, target.clone()) else { panic!("ожидалась пачка") };
    assert!(matches!(&commands[0], Command::SetTheme { .. }));
    let frames: Vec<&ObjectFrame> = commands.iter().filter_map(|c| if let Command::SetObjectFrames { frames, .. } = c { Some(frames) } else { None }).flatten().collect();
    let ph_id = &p.slides[0].objects.iter().find(|o| o.placeholder == Some(kind)).unwrap().id;
    assert!(frames.iter().any(|f| &f.id == ph_id && f.frame == moved_to), "заполнитель встал по новому макету: {frames:?}");
    let updated: Vec<&SlideObject> = commands.iter().filter_map(|c| if let Command::UpdateObjects { objects, .. } = c { Some(objects) } else { None }).flatten().collect();
    assert_eq!(updated.iter().map(|o| &o.id).collect::<Vec<_>>(), [&accent_id], "свой цвет не трогается, {own_id:?}");
    let ObjectContent::Shape(shape) = &updated[0].content else { panic!() };
    assert_eq!(shape.fill, Fill::solid(target.palette.accents[1]));
}

#[test]
fn accent_outline_is_recolored_and_own_fill_is_kept() {
    let mut p = new_presentation(default_theme());
    let target = theme_by_id("ocean").unwrap();
    let (old_accent, new_accent) = (p.theme.palette.accents[0], target.palette.accents[0]);
    assert_ne!(old_accent, new_accent, "у тем разные акценты");
    let own = Fill::solid(Color::rgb(18, 52, 86));
    let mut outlined = SlideObject::shape(Frame::new(0.0, 0.0, 50.0, 50.0), ShapeGeometry::Rectangle, own.clone());
    if let ObjectContent::Shape(s) = &mut outlined.content {
        s.stroke = Some(Stroke { color: old_accent, width: 2.0, dash: DashStyle::default() });
    }
    Arc::make_mut(&mut p.slides[0]).objects.push(outlined);
    let Command::Batch { commands, .. } = theme_change_command(&p, target) else { panic!("ожидалась пачка") };
    let updated: Vec<&SlideObject> = commands.iter().filter_map(|c| if let Command::UpdateObjects { objects, .. } = c { Some(objects) } else { None }).flatten().collect();
    assert_eq!(updated.len(), 1);
    let ObjectContent::Shape(shape) = &updated[0].content else { panic!() };
    assert_eq!(shape.stroke.as_ref().map(|s| s.color), Some(new_accent), "контур в акценте — в акцент новой темы");
    assert_eq!(shape.fill, own, "свой цвет заливки не трогается");
}

/// Как у Keynote: новый документ несёт картинки только своей темы; при смене темы
/// приходят картинки новой — и окном, и агентом.
#[test]
fn document_gets_pictures_of_its_theme_only_and_new_ones_on_theme_change() {
    let ws: Arc<Workspace> = Workspace::new();
    let leather = mk_themes::ThemeTexture::Leather.media_id();
    let has = |doc: &DocId, id: &MediaId| ws.read(doc, |s| s.document().media.contains(id)).unwrap();

    let doc = ws.create_document(None);
    assert!(!has(&doc, &leather), "в новом документе нет фактур чужих тем");
    ws.change_theme(&doc, "leather", Origin::User).unwrap();
    assert!(has(&doc, &leather), "фактура новой темы пришла со сменой");

    let chosen = ws.create_chosen_document("leather", None, DocumentLocale::default(), Origin::User).unwrap();
    assert!(has(&chosen, &leather), "документ с темой — со своей фактурой");
}

/// Свои макеты «Градиента» («Фото — горизонтально» и т. п.) есть не во всех темах:
/// при смене темы слайд на таком макете переходит на общий макет, как у Keynote 14.5:
/// фото — на «Заголовок и фото (вариант)», заголовки — на «Раздел»; фото встаёт по рамке
/// общего макета.
#[test]
fn slide_on_gradient_only_layout_moves_to_common_layout() {
    use mk_themes::layout_ids as ids;
    let ws: Arc<Workspace> = Workspace::new();
    let doc = ws.create_chosen_document("ocean", None, DocumentLocale::default(), Origin::User).unwrap();
    for layout in [ids::PHOTO_HORIZONTAL, ids::PHOTO_VERTICAL, ids::TITLE_CENTER, ids::TITLE_TOP] {
        ws.execute(&doc, Command::InsertSlide { index: None, layout: LayoutId::from(layout) }, &user()).unwrap();
    }
    let layouts = |ws: &Workspace| ws.read(&doc, |s| s.presentation().slides.iter().map(|s| s.layout.as_str().to_string()).collect::<Vec<_>>()).unwrap();
    let before = layouts(&ws);
    ws.change_theme(&doc, "white", Origin::User).unwrap();
    let after = layouts(&ws);
    assert_eq!(after[after.len() - 4..], [ids::TITLE_PHOTO_ALT, ids::TITLE_PHOTO_ALT, ids::SECTION, ids::SECTION], "{after:?}");
    let white = theme_by_id("white").unwrap();
    let photo_frame = white.layouts.iter().find(|l| l.id.as_str() == ids::TITLE_PHOTO_ALT).unwrap().objects.iter().find(|o| o.placeholder == Some(PlaceholderKind::Media)).unwrap().frame;
    let frames = ws
        .read(&doc, |s| s.presentation().slides.iter().filter(|s| s.layout.as_str() == ids::TITLE_PHOTO_ALT).map(|s| s.objects.iter().find(|o| o.placeholder == Some(PlaceholderKind::Media)).map(|o| o.frame)).collect::<Vec<_>>())
        .unwrap();
    assert!(frames.iter().all(|f| *f == Some(photo_frame)), "фото по рамке «Заголовок и фото (вариант)» новой темы: {frames:?} ≠ {photo_frame:?}");
    ws.undo(&doc, Origin::User).unwrap();
    assert_eq!(layouts(&ws), before, "одна отмена возвращает и тему, и макеты");
}

/// «Градиент», как у Keynote: на «Заголовке и пунктах» подзаголовок скрыт, галочка
/// «Подзаголовок» ставит его по скрытому образцу макета; у «Простой белой» он виден, как прежде.
#[test]
fn gradient_subtitle_is_hidden_and_checkbox_brings_it_back() {
    use mk_themes::layout_ids as ids;
    let ws: Arc<Workspace> = Workspace::new();
    let doc = ws.create_chosen_document("ocean", None, DocumentLocale::default(), Origin::User).unwrap();
    ws.execute(&doc, Command::InsertSlide { index: None, layout: LayoutId::from(ids::TITLE_BODY) }, &user()).unwrap();
    let last = |ws: &Workspace| ws.read(&doc, |s| (**s.presentation().slides.last().unwrap()).clone()).unwrap();
    let slide = last(&ws);
    assert!(slide.objects.iter().all(|o| o.placeholder != Some(PlaceholderKind::Subtitle)), "подзаголовок скрыт");
    ws.execute(&doc, Command::SetSlidePlaceholder { slide: slide.id.clone(), kind: PlaceholderKind::Subtitle, visible: true }, &user()).unwrap();
    let ocean = theme_by_id("ocean").unwrap();
    let hidden = ocean.layout(&LayoutId::from(ids::TITLE_BODY)).unwrap().hidden_placeholders.iter().find(|o| o.placeholder == Some(PlaceholderKind::Subtitle)).unwrap().frame;
    let shown = last(&ws).objects.iter().find(|o| o.placeholder == Some(PlaceholderKind::Subtitle)).map(|o| o.frame);
    assert_eq!(shown, Some(hidden), "галочка ставит подзаголовок по скрытому образцу");
    let white = new_presentation(default_theme());
    let layout = white.theme.layout(&LayoutId::from(ids::TITLE_BODY)).unwrap();
    assert!(layout.placeholders().any(|o| o.placeholder == Some(PlaceholderKind::Subtitle)), "у белой подзаголовок виден");
    assert!(layout.hidden_placeholders.is_empty());
}

/// Заголовок титула первого слайда.
fn title_of(ws: &Workspace, doc: &DocId) -> SlideObject {
    ws.read(doc, |s| s.presentation().slides[0].objects.iter().find(|o| o.placeholder == Some(PlaceholderKind::Title)).cloned().unwrap()).unwrap()
}

/// Заголовок титула курсивом — правка стиля поверх темы.
fn italic_title(ws: &Workspace, doc: &DocId) -> SlideObject {
    let mut title = title_of(ws, doc);
    let text = title.text_content_mut().unwrap();
    text.body = TextBody::plain("Мой заголовок");
    for p in &mut text.body.paragraphs {
        for r in &mut p.runs {
            r.style.italic = Some(true);
        }
    }
    let slide = ws.read(doc, |s| s.presentation().slides[0].id.clone()).unwrap();
    ws.execute(doc, Command::UpdateObjects { slide, objects: vec![title] }, &user()).unwrap();
    title_of(ws, doc)
}

fn italic(o: &SlideObject) -> bool {
    o.text_content().unwrap().body.paragraphs.iter().flat_map(|p| &p.runs).any(|r| r.style.italic == Some(true))
}

/// Как у Keynote 14.5 (замер 05.12): «Сохранить изменения стиля» включено — правки стиля
/// остаются; снято — текст заполнителей берёт оформление новой темы, сам текст и место остаются.
#[test]
fn keep_style_changes_off_resets_placeholder_text_style_like_keynote() {
    let ws: Arc<Workspace> = Workspace::new();
    let doc = ws.create_chosen_document("white", None, DocumentLocale::default(), Origin::User).unwrap();
    let before = italic_title(&ws, &doc);
    assert!(italic(&before));

    ws.change_theme_with(&doc, "black", ThemeChange { keep_style_changes: true, size: None }, Origin::User).unwrap();
    assert!(italic(&title_of(&ws, &doc)), "флажок включён — курсив остаётся");
    ws.undo(&doc, Origin::User).unwrap();

    ws.change_theme_with(&doc, "black", ThemeChange { keep_style_changes: false, size: None }, Origin::User).unwrap();
    let after = title_of(&ws, &doc);
    assert!(!italic(&after), "флажок снят — курсив сброшен");
    assert_eq!(after.text_content().unwrap().body.text(), "Мой заголовок", "текст остаётся");
    let black = theme_by_id("black").unwrap();
    let layout_title = black.layouts.iter().find(|l| l.id == ws.read(&doc, |s| s.presentation().slides[0].layout.clone()).unwrap()).unwrap().objects.iter().find(|o| o.placeholder == Some(PlaceholderKind::Title)).unwrap().clone();
    assert_eq!(after.frame, layout_title.frame, "несдвинутый заголовок встаёт по макету новой темы");
    assert_eq!(theme_id(&ws, &doc), "black");
}

/// Размер в окне «Изменить тему…»: тема и размер слайда меняются одним шагом отмены.
#[test]
fn theme_change_with_size_sets_slide_size_in_one_undo_step() {
    let ws: Arc<Workspace> = Workspace::new();
    let doc = ws.create_chosen_document("white", None, DocumentLocale::default(), Origin::User).unwrap();
    let size = |ws: &Workspace| ws.read(&doc, |s| s.presentation().slide_size).unwrap();
    let wide = size(&ws);
    ws.change_theme_with(&doc, "black", ThemeChange { keep_style_changes: true, size: Some(Size::new(1024.0, 768.0)) }, Origin::User).unwrap();
    assert_eq!(size(&ws), Size::new(1024.0, 768.0));
    assert_eq!(theme_id(&ws, &doc), "black");
    ws.undo(&doc, Origin::User).unwrap();
    assert_eq!(size(&ws), wide);
    assert_eq!(theme_id(&ws, &doc), "white");
}
