use std::io::{Cursor, Write};

use mk_format::*;
use mk_model::*;
use mk_themes::{default_theme, new_presentation};

fn png_bytes() -> Vec<u8> {
    vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06,
        0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D,
        0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ]
}

fn doc_with_image() -> (Document, MediaId, MediaId) {
    let mut presentation = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let used = media.insert(png_bytes(), "image/png", Some((1, 1)));
    let unused = media.insert(b"<svg xmlns='http://www.w3.org/2000/svg'/>".to_vec(), "image/svg+xml", None);
    let slide = std::sync::Arc::make_mut(&mut presentation.slides[0]);
    slide.objects.push(SlideObject::image(Frame::new(0.0, 0.0, 100.0, 100.0), used.clone()));
    (Document { presentation, media }, used, unused)
}

#[test]
fn document_roundtrips_with_media_inside_file() {
    let (doc, used, unused) = doc_with_image();
    let mut buf = Cursor::new(Vec::new());
    write_document(&doc, &mut buf).unwrap();
    let back = read_document(Cursor::new(buf.into_inner())).unwrap();
    assert_eq!(back.presentation, doc.presentation);
    assert_eq!(back.media.get(&used).unwrap().bytes.as_ref(), png_bytes().as_slice());
    assert_eq!(back.media.get(&used).unwrap().info.pixel_size, Some((1, 1)));
    assert!(!back.media.contains(&unused), "неиспользуемые медиа не сохраняются");
}

#[test]
fn file_layout_is_documented_zip() {
    let (doc, used, _) = doc_with_image();
    let mut buf = Cursor::new(Vec::new());
    write_document(&doc, &mut buf).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(buf.into_inner())).unwrap();
    let names: Vec<String> = (0..zip.len()).map(|i| zip.by_index(i).unwrap().name().unwrap().to_string()).collect();
    assert_eq!(names[0], "mimetype", "mimetype первым, как в ODF/EPUB");
    assert!(names.contains(&"manifest.json".to_string()));
    assert!(names.contains(&"presentation.json".to_string()));
    assert!(names.contains(&format!("media/{used}.png")));
    let mut mt = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("mimetype").unwrap(), &mut mt).unwrap();
    assert_eq!(mt, MIME_TYPE);
}

#[test]
fn newer_schema_is_rejected_with_clear_error() {
    let (doc, _, _) = doc_with_image();
    let mut buf = Cursor::new(Vec::new());
    write_document(&doc, &mut buf).unwrap();
    let raw = buf.into_inner();
    // Новый документ пишется с актуальной версией схемы (≥ 2, автостарт медиа — в сборках).
    let mut zip = zip::ZipArchive::new(Cursor::new(raw.clone())).unwrap();
    let mut manifest_str = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("manifest.json").unwrap(), &mut manifest_str).unwrap();
    let manifest: serde_json::Value = serde_json::from_str(&manifest_str).unwrap();
    assert_eq!(manifest["schemaVersion"].as_u64(), Some(SCHEMA_VERSION as u64));
    assert!(SCHEMA_VERSION >= 2, "версия схемы должна быть поднята после смены модели автостарта медиа");

    // Файл с версией на единицу выше текущей (как для старой сборки, открывающей файл новой схемы)
    // отклоняется с FormatError::NewerVersion, а не читается молча с потерей данных.
    let next_ver = SCHEMA_VERSION + 1;
    let bytes = rewrite_entry(raw, "manifest.json", |s| {
        s.replace(
            &format!("\"schemaVersion\": {SCHEMA_VERSION}"),
            &format!("\"schemaVersion\": {next_ver}"),
        )
    });
    let err = read_document(Cursor::new(bytes)).unwrap_err();
    assert!(
        matches!(err, FormatError::NewerVersion { found, supported } if found == next_ver && supported == SCHEMA_VERSION),
        "{err:?}"
    );
}

#[test]
fn missing_media_is_reported() {
    let (doc, used, _) = doc_with_image();
    let mut buf = Cursor::new(Vec::new());
    write_document(&doc, &mut buf).unwrap();
    let bytes = drop_entry(buf.into_inner(), &format!("media/{used}.png"));
    let err = read_document(Cursor::new(bytes)).unwrap_err();
    assert!(matches!(err, FormatError::MissingMedia(_)), "{err:?}");
}

#[test]
fn garbage_is_not_a_presentation() {
    assert!(matches!(read_document(Cursor::new(b"hello".to_vec())), Err(FormatError::NotAPresentation(_))));
}

#[test]
fn save_to_path_is_atomic_and_loads_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Отчёт.mykey");
    let (doc, _, _) = doc_with_image();
    save_to_path(&doc, &path).unwrap();
    save_to_path(&doc, &path).unwrap(); // перезапись
    let leftovers: Vec<_> = std::fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(leftovers.len(), 1, "временных файлов не осталось: {leftovers:?}");
    let back = load_from_path(&path).unwrap();
    assert_eq!(back.presentation, doc.presentation);
}

fn rewrite_entry(zip_bytes: Vec<u8>, name: &str, f: impl Fn(&str) -> String) -> Vec<u8> {
    copy_zip(zip_bytes, |n, data| if n == name { Some(f(std::str::from_utf8(&data).unwrap()).into_bytes()) } else { Some(data) })
}

fn drop_entry(zip_bytes: Vec<u8>, name: &str) -> Vec<u8> {
    copy_zip(zip_bytes, |n, data| if n == name { None } else { Some(data) })
}

fn copy_zip(zip_bytes: Vec<u8>, f: impl Fn(&str, Vec<u8>) -> Option<Vec<u8>>) -> Vec<u8> {
    let mut src = zip::ZipArchive::new(Cursor::new(zip_bytes)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..src.len() {
        let mut e = src.by_index(i).unwrap();
        let name = e.name().unwrap().to_string();
        let mut data = Vec::new();
        std::io::Read::read_to_end(&mut e, &mut data).unwrap();
        drop(e);
        if let Some(data) = f(&name, data) {
            out.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            out.write_all(&data).unwrap();
        }
    }
    out.finish().unwrap().into_inner()
}

#[test]
fn edited_and_added_layouts_are_saved() {
    let mut presentation = new_presentation(default_theme());
    let theme = std::sync::Arc::make_mut(&mut presentation.theme);
    let tb = theme.layouts.iter_mut().find(|l| l.id.as_str() == "title-body").unwrap();
    tb.name = "Мой текст".into();
    tb.background = Some(Fill::solid(Color::rgb(0x10, 0x20, 0x30)));
    tb.objects.push(SlideObject::shape(Frame::new(0.0, 1040.0, 1920.0, 40.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(0xff, 0x9f, 0x0a))));
    theme.layouts.push(Layout { id: "quote".into(), name: "Цитата".into(), background: None, objects: vec![], hidden_placeholders: vec![], guides: Vec::new() });
    let doc = Document { presentation, media: MediaLibrary::default() };
    let mut buf = Cursor::new(Vec::new());
    write_document(&doc, &mut buf).unwrap();
    let back = read_document(Cursor::new(buf.into_inner())).unwrap();
    assert_eq!(back.presentation.theme, doc.presentation.theme, "макеты темы сохраняются как есть");
}

// --- Запись показа («Записать слайд-шоу», как в Keynote): голос и ход показа в файле.

fn doc_with_recording() -> (Document, MediaId) {
    let mut presentation = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let voice = media.insert(b"\x00\x00\x00\x18ftypM4A voice".to_vec(), "audio/mp4", None);
    let first = presentation.slides[0].id.clone();
    presentation.recording = Some(ShowRecording {
        audio: Some(voice.clone()),
        duration_ms: 42_500,
        events: vec![RecordingEvent { at_ms: 0, slide: first.clone(), step: 0 }, RecordingEvent { at_ms: 3_200, slide: first, step: 1 }],
    });
    (Document { presentation, media }, voice)
}

#[test]
fn show_recording_with_voice_is_saved_in_file() {
    let (doc, voice) = doc_with_recording();
    let mut buf = Cursor::new(Vec::new());
    write_document(&doc, &mut buf).unwrap();
    let bytes = buf.into_inner();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes.clone())).unwrap();
    assert!(zip.by_name(&format!("media/{voice}.m4a")).is_ok(), "голос лежит в файле как m4a");
    let back = read_document(Cursor::new(bytes)).unwrap();
    assert_eq!(back.presentation.recording, doc.presentation.recording);
    assert_eq!(back.media.get(&voice).unwrap().bytes.as_ref(), b"\x00\x00\x00\x18ftypM4A voice");
}

#[test]
fn file_without_recording_has_no_recording_key() {
    let doc = Document { presentation: new_presentation(default_theme()), media: MediaLibrary::default() };
    let mut buf = Cursor::new(Vec::new());
    write_document(&doc, &mut buf).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(buf.into_inner())).unwrap();
    let mut json = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("presentation.json").unwrap(), &mut json).unwrap();
    assert!(!json.contains("recording"), "старые программы читают такой файл как прежде");
    let back: Presentation = serde_json::from_str(&json).unwrap();
    assert_eq!(back.recording, None);
}

#[test]
fn cleared_recording_drops_voice_from_file() {
    let (mut doc, voice) = doc_with_recording();
    doc.presentation.recording = None;
    let mut buf = Cursor::new(Vec::new());
    write_document(&doc, &mut buf).unwrap();
    let back = read_document(Cursor::new(buf.into_inner())).unwrap();
    assert!(!back.media.contains(&voice), "«Очистить запись» убирает и голос");
}

#[test]
#[test]
fn soundtrack_music_is_saved_inside_the_file() {
    let mut presentation = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let song = media.insert(b"ID3\x04\x00\x00\x00\x00music".to_vec(), "audio/mpeg", None);
    presentation.show.soundtrack = Soundtrack { mode: SoundtrackMode::PlayOnce, volume: 0.8, tracks: vec![SoundtrackTrack { media: song.clone(), name: "Мелодия.mp3".into() }] };
    let doc = Document { presentation, media };
    let mut buf = Cursor::new(Vec::new());
    write_document(&doc, &mut buf).unwrap();
    let bytes = buf.into_inner();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes.clone())).unwrap();
    assert!(zip.by_name(&format!("media/{song}.mp3")).is_ok(), "музыка лежит в media/ с расширением mp3");
    let back = read_document(Cursor::new(bytes)).unwrap();
    assert_eq!(back.presentation.show.soundtrack, doc.presentation.show.soundtrack);
    assert_eq!(back.media.get(&song).unwrap().info.mime, "audio/mpeg");
}

#[test]
fn bullet_color_survives_save_and_load() {
    let (mut doc, _, _) = doc_with_image();
    let mut body = TextBody::plain("пункт");
    body.paragraphs[0].style.bullet = Some(Bullet::Char { char: "•".into() });
    body.paragraphs[0].style.bullet_color = Some(Color::rgb(0x12, 0x34, 0x56));
    let text = SlideObject::text(Frame::new(0.0, 0.0, 200.0, 50.0), TextContent { body, ..Default::default() });
    std::sync::Arc::make_mut(&mut doc.presentation.slides[0]).objects.push(text);
    let mut buf = Cursor::new(Vec::new());
    write_document(&doc, &mut buf).unwrap();
    let back = read_document(Cursor::new(buf.into_inner())).unwrap();
    assert_eq!(back.presentation, doc.presentation, "цвет маркера сохраняется в .mykey");
}

/// Таблица, сохранённая версией со «скрытыми» строками и столбцами: строка высотой 0
/// с `hidden` и столбец шириной 0 со значением в `hiddenColumns`.
fn table_json_with_hidden(json: &str) -> String {
    fn walk(v: &mut serde_json::Value) {
        match v {
            serde_json::Value::Object(o) if o.get("type").and_then(|t| t.as_str()) == Some("table") => {
                o["rows"][1]["height"] = 0.into();
                o["rows"][1]["hidden"] = 55.0.into();
                o["columns"][1] = 0.into();
                o.insert("hiddenColumns".into(), serde_json::json!([null, 120.0]));
            }
            serde_json::Value::Object(o) => o.values_mut().for_each(walk),
            serde_json::Value::Array(a) => a.iter_mut().for_each(walk),
            _ => {}
        }
    }
    let mut v: serde_json::Value = serde_json::from_str(json).unwrap();
    walk(&mut v);
    v.to_string()
}

#[test]
fn old_file_with_hidden_rows_and_columns_opens_with_them_shown() {
    let mut presentation = new_presentation(default_theme());
    let rows = (0..3).map(|r| TableRow { height: 40.0, cells: (0..2).map(|c| TableCell::like_keynote(&format!("{r},{c}"))).collect() }).collect();
    let table = TableObject::new(vec![100.0, 100.0], rows);
    std::sync::Arc::make_mut(&mut presentation.slides[0]).objects.push(SlideObject::new(Frame::new(0.0, 0.0, 200.0, 120.0), ObjectContent::Table(table)));
    let mut buf = Cursor::new(Vec::new());
    write_document(&Document { presentation, media: MediaLibrary::default() }, &mut buf).unwrap();
    let old = rewrite_entry(buf.into_inner(), "presentation.json", table_json_with_hidden);
    let back = read_document(Cursor::new(old)).unwrap();
    let ObjectContent::Table(t) = &back.presentation.slides[0].objects.last().unwrap().content else { panic!("таблица потерялась") };
    assert_eq!(t.rows.iter().map(|r| r.height).collect::<Vec<_>>(), vec![40.0, 55.0, 40.0], "скрытая строка видна своей высоты");
    assert_eq!(t.columns, vec![100.0, 120.0], "скрытый столбец виден своей ширины");
    assert_eq!(t.rows[1].cells[1].raw_text(), "1,1", "содержимое на месте");
}

/// Вид каждого абзаца и куска: стиль абзаца, шрифт куска и имя стиля в окне.
fn text_looks(p: &Presentation) -> Vec<String> {
    let mut out = Vec::new();
    for s in &p.slides {
        for o in &s.objects {
            let ObjectContent::Text(t) = &o.content else { continue };
            let c = TextStyleCascade::new(&p.theme, &t.text);
            for para in &t.text.body.paragraphs {
                out.push(format!("{:?} {:?} {}", t.text.role, c.paragraph_of(para), c.style_name(&para.style)));
                for r in &para.runs {
                    out.push(format!("{:?}", c.text_run_in(&para.style, r)));
                }
            }
        }
    }
    out
}

#[test]
fn files_before_paragraph_styles_open_with_the_same_text_and_keynote_style_list() {
    for theme in mk_themes::builtin_themes() {
        let mut presentation = new_presentation(theme);
        let slide = std::sync::Arc::make_mut(&mut presentation.slides[0]);
        for (i, role) in [TextRole::Title, TextRole::Subtitle, TextRole::Body, TextRole::Caption, TextRole::Label, TextRole::TextBox].into_iter().enumerate() {
            let mut text = TextContent::new(role, "Первый\nВторой");
            text.body.paragraphs[1].runs[0].char_style_name = Some("Жирный".into());
            slide.objects.push(SlideObject::text(Frame::new(0.0, 100.0 * i as f64, 400.0, 90.0), text));
        }
        let doc = Document { presentation, media: MediaLibrary::default() };
        let before = text_looks(&doc.presentation);
        let mut buf = Cursor::new(Vec::new());
        write_document(&doc, &mut buf).unwrap();
        // Файл прежней версии: у темы нет «paragraphStyles».
        let old = rewrite_entry(buf.into_inner(), "presentation.json", |json| {
            let mut v: serde_json::Value = serde_json::from_str(json).unwrap();
            assert!(v["theme"].as_object_mut().unwrap().remove("paragraphStyles").is_some(), "в новом файле стили абзацев есть");
            v.to_string()
        });
        let back = read_document(Cursor::new(old)).unwrap();
        let theme = &back.presentation.theme;
        assert_eq!(theme.paragraph_styles, paragraph_styles_from_roles(&theme.text_styles), "{}", theme.id.0);
        let names: Vec<&str> = theme.paragraph_styles.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Заголовок", "Заголовок, мелкий", "Подзаголовок", "Подзаголовок (вариант)", "Основной текст", "Подпись", "Цитата", "Авторство", "Рубрика", "Повестка дня", "Информационное сообщение", "Раздел", "Факт"]);
        assert_eq!(text_looks(&back.presentation), before, "{}: текст старого файла выглядит как прежде", theme.id.0);
    }
}

fn moving(ms: u32) -> Transition {
    Transition { effect: TransitionEffect::Dissolve, duration_ms: ms, trigger: TransitionTrigger::OnClick }
}

/// До схемы 3 переход хранился на слайде, В который входим; теперь, как у Keynote, на слайде,
/// С которого уходим. Старый файл открывается с тем же показом: переход показываемого слайда
/// переезжает на предыдущий показываемый, у первого — на последний (он играл только при повторе
/// показа, и у последнего так же); у пропущенного слайда переход никогда не играл и остаётся на нём.
#[test]
fn old_file_moves_each_transition_to_the_slide_we_leave() {
    let mut presentation = new_presentation(default_theme());
    let first = presentation.slides[0].as_ref().clone();
    presentation.slides = (0..5).map(|_| std::sync::Arc::new(Slide { id: SlideId::random(), ..first.clone() })).collect();
    let set = |p: &mut Presentation, i: usize, t: Option<Transition>, skipped: bool| {
        let s = std::sync::Arc::make_mut(&mut p.slides[i]);
        s.transition = t;
        s.skipped = skipped;
    };
    set(&mut presentation, 0, Some(moving(100)), false);
    set(&mut presentation, 1, Some(moving(200)), false);
    set(&mut presentation, 2, Some(moving(300)), true);
    set(&mut presentation, 3, Some(moving(400)), false);
    set(&mut presentation, 4, None, false);
    let doc = Document { presentation, media: MediaLibrary::default() };
    let mut buf = Cursor::new(Vec::new());
    write_document(&doc, &mut buf).unwrap();
    let bytes = rewrite_entry(buf.into_inner(), "manifest.json", |s| s.replace(&format!("\"schemaVersion\": {SCHEMA_VERSION}"), "\"schemaVersion\": 1"));
    let back = read_document(Cursor::new(bytes)).unwrap();
    let ms: Vec<Option<u32>> = back.presentation.slides.iter().map(|s| s.transition.as_ref().map(|t| t.duration_ms)).collect();
    assert_eq!(ms, vec![Some(200), Some(400), Some(300), None, Some(100)]);

    // Файл новой схемы открывается как есть.
    let mut buf = Cursor::new(Vec::new());
    write_document(&doc, &mut buf).unwrap();
    let same = read_document(Cursor::new(buf.into_inner())).unwrap();
    assert_eq!(same.presentation, doc.presentation);
}

/// Автопереход старого файла: «войти во второй слайд через 1,5 с» теперь «уйти с первого через 1,5 с» —
/// задержка едет вместе с переходом, показ сменяется в тот же момент.
#[test]
fn old_file_automatic_transition_keeps_its_delay_on_the_slide_we_leave() {
    let mut presentation = new_presentation(default_theme());
    let first = presentation.slides[0].as_ref().clone();
    let auto = Transition { effect: TransitionEffect::Dissolve, duration_ms: 700, trigger: TransitionTrigger::Automatic { delay_ms: 1500 } };
    presentation.slides = vec![
        std::sync::Arc::new(Slide { id: SlideId::random(), transition: None, ..first.clone() }),
        std::sync::Arc::new(Slide { id: SlideId::random(), transition: Some(auto.clone()), ..first }),
    ];
    let doc = Document { presentation, media: MediaLibrary::default() };
    let mut buf = Cursor::new(Vec::new());
    write_document(&doc, &mut buf).unwrap();
    let bytes = rewrite_entry(buf.into_inner(), "manifest.json", |s| s.replace(&format!("\"schemaVersion\": {SCHEMA_VERSION}"), "\"schemaVersion\": 2"));
    let back = read_document(Cursor::new(bytes)).unwrap();
    assert_eq!(back.presentation.slides[0].transition.as_ref(), Some(&auto));
    assert_eq!(back.presentation.slides[1].transition, None);
}

/// Старый файл (.mykey версии < 5): знаки `temperature` и `tint` обращаются при открытии,
/// чтобы сохранённая картинка осталась тёплой/холодной и зелёной/пурпурной как прежде.
/// После пересохранения файл получает новую схему и повторно знаки уже не меняет.
#[test]
fn old_file_image_temperature_and_tint_signs_are_flipped_on_open() {
    let mut presentation = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let img_id = media.insert(vec![137, 80, 78, 71], "image/png", Some((1, 1)));

    let make_img = |temp: f64, tint: f64| {
        let mut obj = SlideObject::image(Frame::new(0.0, 0.0, 200.0, 100.0), img_id.clone());
        if let ObjectContent::Image(im) = &mut obj.content {
            im.adjustments = Some(ImageAdjustments { temperature: temp, tint, ..Default::default() });
        }
        obj
    };

    let slide = std::sync::Arc::make_mut(&mut presentation.slides[0]);
    slide.objects.clear();
    slide.objects.push(make_img(0.6, -0.4));
    slide.objects.push(SlideObject::new(
        Frame::new(220.0, 0.0, 200.0, 100.0),
        ObjectContent::Group(GroupObject { objects: vec![make_img(-0.5, 0.3)] }),
    ));

    let theme = std::sync::Arc::make_mut(&mut presentation.theme);
    theme.layouts[0].objects.push(make_img(0.25, 0.0));

    let doc = Document { presentation, media };
    let mut buf = Cursor::new(Vec::new());
    write_document(&doc, &mut buf).unwrap();
    let legacy_bytes = rewrite_entry(buf.into_inner(), "manifest.json", |s| {
        s.replace(&format!("\"schemaVersion\": {SCHEMA_VERSION}"), "\"schemaVersion\": 4")
    });

    let migrated = read_document(Cursor::new(legacy_bytes)).unwrap();
    fn adj_of(o: &SlideObject) -> &ImageAdjustments {
        match &o.content {
            ObjectContent::Image(im) => im.adjustments.as_ref().unwrap(),
            _ => panic!("expected image"),
        }
    }
    let a0 = adj_of(&migrated.presentation.slides[0].objects[0]);
    assert!((a0.temperature - (-0.6)).abs() < 1e-9 && (a0.tint - 0.4).abs() < 1e-9, "{a0:?}");
    let ObjectContent::Group(g) = &migrated.presentation.slides[0].objects[1].content else { panic!("group") };
    let ag = adj_of(&g.objects[0]);
    assert!((ag.temperature - 0.5).abs() < 1e-9 && (ag.tint - (-0.3)).abs() < 1e-9, "{ag:?}");
    let al = adj_of(migrated.presentation.theme.layouts[0].objects.last().unwrap());
    assert!((al.temperature - (-0.25)).abs() < 1e-9 && al.tint == 0.0 && !al.tint.is_sign_negative(), "{al:?}");

    // Пересохранение пишет новую схему — при повторном чтении знаки уже не меняются.
    let mut buf2 = Cursor::new(Vec::new());
    write_document(&migrated, &mut buf2).unwrap();
    let reloaded = read_document(Cursor::new(buf2.into_inner())).unwrap();
    assert_eq!(reloaded.presentation, migrated.presentation);
}

/// До схемы 6 холст тянул любую картинку пропорционально, а флажок «Сохранять пропорции» картинкам
/// ставился при вставке только с 28.11.2026. У старых картинок в файлах < 6 флажок мог остаться снятым,
/// хотя его никто не снимал: при открытии ставим его, чтобы картинка тянулась как прежде (замер k91).
/// В файле схемы 6 снятый флажок — выбор человека, он сохраняется.
#[test]
fn old_file_images_get_keep_proportions_on_open() {
    let mut presentation = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let img_id = media.insert(vec![137, 80, 78, 71], "image/png", Some((1, 1)));
    let loose = || {
        let mut o = SlideObject::image(Frame::new(0.0, 0.0, 200.0, 100.0), img_id.clone());
        o.lock_aspect = false;
        o
    };
    let mut shape = SlideObject::new(Frame::new(0.0, 200.0, 100.0, 100.0), ObjectContent::Group(GroupObject { objects: vec![] }));
    shape.lock_aspect = false;

    let slide = std::sync::Arc::make_mut(&mut presentation.slides[0]);
    slide.objects.clear();
    slide.objects.push(loose());
    slide.objects.push(SlideObject::new(Frame::new(220.0, 0.0, 200.0, 100.0), ObjectContent::Group(GroupObject { objects: vec![loose()] })));
    slide.objects.push(shape);
    let theme = std::sync::Arc::make_mut(&mut presentation.theme);
    theme.layouts[0].objects.push(loose());
    theme.layouts[0].hidden_placeholders.push(loose());

    let doc = Document { presentation, media };
    let mut buf = Cursor::new(Vec::new());
    write_document(&doc, &mut buf).unwrap();
    let current = buf.into_inner();
    let legacy = rewrite_entry(current.clone(), "manifest.json", |s| s.replace(&format!("\"schemaVersion\": {SCHEMA_VERSION}"), "\"schemaVersion\": 5"));

    let old = read_document(Cursor::new(legacy)).unwrap();
    let objs = &old.presentation.slides[0].objects;
    assert!(objs[0].lock_aspect, "картинка на слайде");
    let ObjectContent::Group(g) = &objs[1].content else { panic!("group") };
    assert!(g.objects[0].lock_aspect, "картинка в группе");
    assert!(!objs[2].lock_aspect, "не картинка — без изменений");
    assert!(old.presentation.theme.layouts[0].objects.last().unwrap().lock_aspect, "картинка в макете");
    assert!(old.presentation.theme.layouts[0].hidden_placeholders.last().unwrap().lock_aspect, "картинка в скрытом заполнителе макета");

    let fresh = read_document(Cursor::new(current)).unwrap();
    assert!(!fresh.presentation.slides[0].objects[0].lock_aspect, "в новой схеме снятый флажок остаётся");
}

/// Свои направляющие слайда и макета сохраняются в файле; без них поле не пишется.
#[test]
fn slide_and_layout_guides_are_saved() {
    let mut presentation = new_presentation(default_theme());
    let slide = std::sync::Arc::make_mut(&mut presentation.slides[0]);
    slide.guides = vec![SlideGuide { axis: GuideAxis::Horizontal, position: 281.0 }, SlideGuide { axis: GuideAxis::Vertical, position: 483.5 }];
    let theme = std::sync::Arc::make_mut(&mut presentation.theme);
    theme.layouts[0].guides = vec![SlideGuide { axis: GuideAxis::Vertical, position: 960.0 }];
    let doc = Document { presentation, media: MediaLibrary::default() };
    let mut buf = Cursor::new(Vec::new());
    write_document(&doc, &mut buf).unwrap();
    let back = read_document(Cursor::new(buf.into_inner())).unwrap();
    assert_eq!(back.presentation.slides[0].guides, doc.presentation.slides[0].guides);
    assert_eq!(back.presentation.theme.layouts[0].guides, doc.presentation.theme.layouts[0].guides);

    let plain = Document { presentation: new_presentation(default_theme()), media: MediaLibrary::default() };
    let json = serde_json::to_string(&plain.presentation).unwrap();
    assert!(!json.contains("guides"), "без направляющих поле не пишется");
}

/// Копии подсказок макета в тексте чистятся только в файлах до версии 7;
/// в новых файлах такой текст ввёл человек или агент, и он остаётся.
#[test]
fn layout_prompt_copies_are_cleared_only_in_files_before_version_7() {
    let mut presentation = new_presentation(default_theme());
    let layout = presentation.theme.layouts.iter().find(|l| l.placeholders().any(|o| o.placeholder == Some(PlaceholderKind::Title))).unwrap();
    let prompt = layout.placeholders().find(|o| o.placeholder == Some(PlaceholderKind::Title)).unwrap();
    let prompt_text = prompt.text_content().unwrap().body.text();
    let mut title = prompt.clone();
    let layout_id = layout.id.clone();
    let slide = std::sync::Arc::make_mut(&mut presentation.slides[0]);
    slide.layout = layout_id;
    slide.objects.clear();
    title.id = ObjectId::random();
    slide.objects.push(title);

    let doc = Document { presentation, media: MediaLibrary::default() };
    let mut buf = Cursor::new(Vec::new());
    write_document(&doc, &mut buf).unwrap();
    let current = buf.into_inner();
    let legacy = rewrite_entry(current.clone(), "manifest.json", |s| s.replace(&format!("\"schemaVersion\": {SCHEMA_VERSION}"), "\"schemaVersion\": 6"));

    let text = |d: &Document| d.presentation.slides[0].objects[0].text_content().unwrap().body.text();
    assert_eq!(text(&read_document(Cursor::new(legacy)).unwrap()), "", "старый файл: копия подсказки очищена");
    assert_eq!(text(&read_document(Cursor::new(current)).unwrap()), prompt_text, "новый файл: текст остаётся");
}
