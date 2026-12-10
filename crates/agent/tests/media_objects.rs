use std::path::Path;
use std::sync::Arc;

use serde_json::json;

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_render::FontLibrary;

fn mp4_file(dir: &Path, name: &str, width: u32, height: u32, duration_ms: u32) -> String {
    fn bx(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 + body.len());
        out.extend_from_slice(&((8 + body.len()) as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(body);
        out
    }
    let mut mvhd = vec![0u8; 100];
    mvhd[12..16].copy_from_slice(&1000u32.to_be_bytes());
    mvhd[16..20].copy_from_slice(&duration_ms.to_be_bytes());
    let mut tkhd = vec![0u8; 84];
    tkhd[76..80].copy_from_slice(&(width << 16).to_be_bytes());
    tkhd[80..84].copy_from_slice(&(height << 16).to_be_bytes());
    let mut hdlr = vec![0u8; 25];
    hdlr[8..12].copy_from_slice(b"vide");
    let mut trak = bx(b"tkhd", &tkhd);
    trak.extend_from_slice(&bx(b"mdia", &bx(b"hdlr", &hdlr)));
    let mut moov = bx(b"mvhd", &mvhd);
    moov.extend_from_slice(&bx(b"trak", &trak));
    let mut bytes = bx(b"ftyp", b"isom\0\0\0\0isom");
    bytes.extend_from_slice(&bx(b"moov", &moov));
    let p = dir.join(name);
    std::fs::write(&p, bytes).unwrap();
    p.to_string_lossy().into_owned()
}

fn wav_file(dir: &Path, name: &str, duration_ms: u32) -> String {
    let byte_rate = 16000u32;
    let data_len = (byte_rate as u64 * duration_ms as u64 / 1000) as u32;
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&8000u32.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.resize(out.len() + data_len as usize, 0);
    let p = dir.join(name);
    std::fs::write(&p, out).unwrap();
    p.to_string_lossy().into_owned()
}

#[test]
fn agent_add_update_read_and_find_video_and_audio() {
    let dir = tempfile::tempdir().unwrap();
    let v1 = mp4_file(dir.path(), "intro.mp4", 1280, 720, 4500);
    let a1 = wav_file(dir.path(), "voice.wav", 2500);
    let poster = dir.path().join("poster.png");
    image::RgbaImage::from_pixel(16, 9, image::Rgba([20, 120, 220, 255])).save(&poster).unwrap();

    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    assert!(!c.call(&ToolCall::new("new_document", json!({}))).is_error);

    let res = c.call(&ToolCall::new(
        "edit",
        json!({
            "ops": [
                { "op": "addVideo", "slide": 1, "path": v1, "poster": poster.to_string_lossy(), "volume": 0.7, "repeat": "loop", "description": "Вступительный ролик", "ref": "v" },
                { "op": "addAudio", "slide": 1, "path": a1, "startOnClick": false, "playAcrossSlides": true, "description": "Фоновый диктор", "ref": "a" },
                { "op": "update", "object": "$v", "trimStartMs": 500, "trimEndMs": 3500, "preset": 4 },
                { "op": "update", "object": "$a", "repeat": "loopBackAndForth", "volume": 0.5 }
            ]
        }),
    ));
    assert!(!res.is_error, "{}", res.text());

    // Явный posterTimeMs на синтетическом видео без декодируемых кадров даёт понятную ошибку.
    let vid_id = res.text().split("$v=").nth(1).unwrap().split_whitespace().next().unwrap().to_string();
    let poster_err = c.call(&ToolCall::new(
        "edit",
        json!({ "ops": [{ "op": "update", "slide": 1, "object": vid_id, "posterTimeMs": 1000 }] }),
    ));
    assert!(poster_err.is_error, "ожидалась ошибка при невозможности извлечь кадр");
    assert!(poster_err.text().contains("кадр-заставку"), "{}", poster_err.text());

    let read = c.call(&ToolCall::new("read", json!({}))).text();
    assert!(read.contains("video"), "{read}");
    assert!(read.contains("intro.mp4"), "{read}");
    assert!(read.contains("audio"), "{read}");
    assert!(read.contains("voice.wav"), "{read}");
    assert!(read.contains("acrossSlides"), "{read}");
    assert!(read.contains("loopBackAndForth"), "{read}");

    let found = c.call(&ToolCall::new("find", json!({ "query": "ролик", "where": "alt" }))).text();
    assert!(found.contains("1 matches"), "{found}");
    let found_a = c.call(&ToolCall::new("find", json!({ "query": "диктор", "where": "alt" }))).text();
    assert!(found_a.contains("1 matches"), "{found_a}");

    // Неподдерживаемый файл даёт понятную ошибку.
    let bad = dir.path().join("bad.avi");
    std::fs::write(&bad, b"RIFF\x00\x00\x00\x00AVI LIST").unwrap();
    let err = c.call(&ToolCall::new("edit", json!({ "ops": [{ "op": "addVideo", "slide": 1, "path": bad.to_string_lossy() }] })));
    assert!(err.is_error);
    assert!(err.text().contains("MP4"), "{}", err.text());

    // Сборки фильма и аудио: startMovie/stopMovie/startAudio/stopAudio.
    let aud_id = res.text().split("$a=").nth(1).unwrap().split_whitespace().next().unwrap().to_string();
    let ok_builds = c.call(&ToolCall::new(
        "edit",
        json!({
            "ops": [{
                "op": "setBuilds",
                "slide": 1,
                "builds": [
                    { "object": vid_id, "effect": "startMovie" },
                    { "object": aud_id, "effect": "startAudio", "trigger": "withPrevious" },
                    { "object": vid_id, "effect": "stopMovie" },
                    { "object": aud_id, "effect": "stopAudio" }
                ]
            }]
        }),
    ));
    assert!(!ok_builds.is_error, "{}", ok_builds.text());
    let summary = c.call(&ToolCall::new("read", json!({ "slides": [1], "detail": "full" }))).text();
    assert!(summary.contains("startMovie") && summary.contains("stopMovie"), "{summary}");
    assert!(summary.contains("startAudio") && summary.contains("stopAudio"), "{summary}");

    // Нельзя ставить startMovie на аудио или с неверной фазой out.
    let bad_obj = c.call(&ToolCall::new(
        "edit",
        json!({ "ops": [{ "op": "setBuilds", "slide": 1, "builds": [{ "object": aud_id, "effect": "startMovie" }] }] }),
    ));
    assert!(bad_obj.is_error, "startMovie на аудио должен отклоняться");
    let bad_phase = c.call(&ToolCall::new(
        "edit",
        json!({ "ops": [{ "op": "setBuilds", "slide": 1, "builds": [{ "object": vid_id, "effect": "startMovie", "phase": "out" }] }] }),
    ));
    assert!(bad_phase.is_error, "startMovie с phase=out должен отклоняться");

    // Шесть стилей фильма (preset 1..6) применяются к видео через update
    for preset in [2u64, 3, 4, 5, 6, 1] {
        let applied = c.call(&ToolCall::new("edit", json!({ "ops": [{ "op": "update", "object": vid_id, "preset": preset }] })));
        assert!(!applied.is_error, "preset {preset}: {}", applied.text());
    }
    let refl = c.call(&ToolCall::new("edit", json!({ "ops": [{ "op": "update", "object": vid_id, "preset": 2 }] })));
    assert!(!refl.is_error, "{}", refl.text());
    let after_refl = c.call(&ToolCall::new("read", json!({ "slides": [1], "detail": "full" }))).text();
    assert!(after_refl.contains("\"reflection\":{\"opacity\":0.5}"), "стиль 2 включает отражение 50 %: {after_refl}");
}

#[test]
fn agent_update_rollback_leaves_builds_unchanged_and_grouped_media_shows_autoplay() {
    use mk_model::{AudioObject, Document, Frame, GroupObject, MediaLibrary, ObjectContent, SlideObject, VideoObject};

    let dir = tempfile::tempdir().unwrap();
    let v1 = mp4_file(dir.path(), "clip.mp4", 1280, 720, 3000);
    let a1 = wav_file(dir.path(), "bgm.wav", 2000);

    let ws = Workspace::new();
    let c = Console::new(ws.clone(), Arc::new(FontLibrary::bundled_only()));
    assert!(!c.call(&ToolCall::new("new_document", json!({}))).is_error);

    let add = c.call(&ToolCall::new(
        "edit",
        json!({
            "ops": [
                { "op": "addVideo", "slide": 1, "path": v1, "ref": "v" },
                { "op": "addAudio", "slide": 1, "path": a1, "ref": "a" }
            ]
        }),
    ));
    assert!(!add.is_error, "{}", add.text());
    let vid_id = add.text().split("$v=").nth(1).unwrap().split_whitespace().next().unwrap().to_string();

    // Ошибка в соседнем поле (frame: "bad") откатывает весь edit — сборок не прибавилось.
    let bad_upd = c.call(&ToolCall::new(
        "edit",
        json!({
            "ops": [{
                "op": "update",
                "slide": 1,
                "object": vid_id,
                "startOnClick": false,
                "frame": "bad"
            }]
        }),
    ));
    assert!(bad_upd.is_error, "ожидалась ошибка на frame=\"bad\"");
    let after_err = c.call(&ToolCall::new("read", json!({ "slides": [1], "detail": "full" }))).text();
    assert!(!after_err.contains("startMovie"), "после отката startMovie не должен остаться:\n{after_err}");
    assert!(!after_err.contains("autoplay"), "после отката autoplay не должен появиться:\n{after_err}");

    // Документ с видео и аудио внутри группы и автостартом в slide.builds (как после импорта .key
    // или миграции старого .mykey): outline.rs должен пометить оба вложенных медиа словом autoplay.
    let mut pres = mk_themes::new_presentation(mk_themes::default_theme());
    let mut media = MediaLibrary::default();
    let vm = media.insert_with_duration(std::fs::read(&v1).unwrap(), "video/mp4", Some((1280, 720)), Some(3000));
    let am = media.insert_with_duration(std::fs::read(&a1).unwrap(), "audio/wav", None, Some(2000));
    let mut vo = VideoObject::new(vm);
    vo.file_name = Some("clip.mp4".into());
    let mut ao = AudioObject::new(am);
    ao.file_name = Some("bgm.wav".into());
    let v_obj = SlideObject::video(Frame::new(0.0, 0.0, 640.0, 360.0), vo);
    let a_obj = SlideObject::audio(Frame::new(700.0, 0.0, 90.0, 90.0), ao);
    let (v_oid, a_oid) = (v_obj.id.clone(), a_obj.id.clone());
    let grp_obj = SlideObject::new(
        Frame::new(0.0, 0.0, 790.0, 360.0),
        ObjectContent::Group(GroupObject { objects: vec![v_obj, a_obj] }),
    );
    let slide = Arc::make_mut(&mut pres.slides[0]);
    slide.objects.push(grp_obj);
    slide.set_media_start_on_click(&v_oid, true, false);
    slide.set_media_start_on_click(&a_oid, false, false);

    let grouped_path = dir.path().join("grouped.mykey");
    mk_format::save_to_path(&Document { presentation: pres, media }, &grouped_path).unwrap();
    let opened = c.call(&ToolCall::new("open_document", json!({ "path": grouped_path.to_string_lossy() })));
    assert!(!opened.is_error, "{}", opened.text());
    let doc_id = opened.text().split_whitespace().nth(1).unwrap().to_string();

    let summary = c.call(&ToolCall::new("read", json!({ "doc": doc_id, "slides": [1] }))).text();
    let vid_line = summary.lines().find(|l| l.contains("clip.mp4")).expect("строка видео в outline");
    let aud_line = summary.lines().find(|l| l.contains("bgm.wav")).expect("строка аудио в outline");
    assert!(vid_line.contains("autoplay"), "видео в группе должно иметь пометку autoplay: {vid_line}");
    assert!(aud_line.contains("autoplay"), "аудио в группе должно иметь пометку autoplay: {aud_line}");
}

#[test]
fn agent_adds_updates_and_validates_web_video() {
    let ws = Workspace::new();
    let c = Console::new(ws.clone(), Arc::new(FontLibrary::bundled_only()));
    let created = c.call(&ToolCall::new("new_document", json!({})));
    assert!(!created.is_error, "{}", created.text());
    let doc_id = mk_core::DocId(created.text().split_whitespace().nth(1).unwrap().to_string());

    // Недопустимый хост отклоняется с понятной ошибкой.
    let bad = c.call(&ToolCall::new(
        "edit",
        json!({ "ops": [{ "op": "addWebVideo", "slide": 1, "url": "https://evil.example.com/watch?v=dQw4w9WgXcQ" }] }),
    ));
    assert!(bad.is_error, "чужой хост должен отклоняться");

    // Вставка YouTube + обновление на Vimeo + описание + рамка.
    let added = c.call(&ToolCall::new(
        "edit",
        json!({
            "ops": [
                { "op": "addWebVideo", "slide": 1, "url": "https://youtu.be/dQw4w9WgXcQ?t=30", "webTitle": "Ролик", "webAuthor": "Автор 1", "description": "Первое описание", "ref": "wv" },
                { "op": "update", "slide": 1, "object": "$wv", "url": "https://vimeo.com/76979871/abcdef1234", "webTitle": "Vimeo ролик", "webAuthor": "Vimeo Staff", "loadOnClick": false, "description": "Новое описание", "stroke": { "color": "#FFFFFF", "width": 12 } }
            ]
        }),
    ));
    assert!(!added.is_error, "{}", added.text());
    let summary = c.call(&ToolCall::new("read", json!({ "slides": [1] }))).text();
    assert!(summary.contains("webVideo") && summary.contains("Vimeo") && summary.contains("https://vimeo.com/76979871/abcdef1234"), "{summary}");
    assert!(summary.contains("Vimeo ролик") && summary.contains("Vimeo Staff") && summary.contains("Новое описание"), "{summary}");

    // Длинные webTitle и webAuthor от агента (и в addWebVideo, и в update) обрезаются до MAX_WEB_VIDEO_META_CHARS.
    let max = mk_model::MAX_WEB_VIDEO_META_CHARS;
    let wv_id = added.text().split("$wv=").nth(1).unwrap().split_whitespace().next().unwrap().to_string();
    let upd_long = c.call(&ToolCall::new(
        "edit",
        json!({
            "ops": [
                { "op": "update", "slide": 1, "object": wv_id, "webTitle": "Д".repeat(450), "webAuthor": "К".repeat(420) },
                { "op": "addWebVideo", "slide": 1, "url": "https://youtu.be/dQw4w9WgXcQ", "webTitle": "Н".repeat(400), "webAuthor": "А".repeat(400), "ref": "wv2" }
            ]
        }),
    ));
    assert!(!upd_long.is_error, "{}", upd_long.text());
    let snap = ws.snapshot(&doc_id).unwrap();
    let web_videos: Vec<&mk_model::WebVideoObject> = snap.presentation.slides[0]
        .objects
        .iter()
        .filter_map(|o| match &o.content {
            mk_model::ObjectContent::WebVideo(wv) => Some(wv),
            _ => None,
        })
        .collect();
    assert_eq!(web_videos.len(), 2);
    for wv in web_videos {
        assert_eq!(wv.title.as_deref().unwrap().chars().count(), max);
        assert_eq!(wv.author.as_deref().unwrap().chars().count(), max);
    }
}

#[test]
fn agent_optimize_movies_and_media_insert_options() {
    let ws = Workspace::new();
    let c = Console::new(ws.clone(), Arc::new(FontLibrary::bundled_only()));
    let created = c.call(&ToolCall::new("new_document", json!({})));
    assert!(!created.is_error, "{}", created.text());
    let doc_id = mk_core::DocId(created.text().split_whitespace().nth(1).unwrap().to_string());

    // На пустом слайде optimize_movies честно сообщает, что фильмов нет.
    let empty_opt = c.call(&ToolCall::new("optimize_movies", json!({})));
    assert!(!empty_opt.is_error, "{}", empty_opt.text());
    assert!(empty_opt.text().contains("no movies"), "{}", empty_opt.text());

    // Вставка WebP с optimizeForOlderDevices: true конвертирует его в JPEG.
    let dir = tempfile::tempdir().unwrap();
    let webp_path = dir.path().join("photo.webp");
    let img = image::RgbaImage::from_pixel(24, 16, image::Rgba([40, 140, 220, 255]));
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::WebP).unwrap();
    std::fs::write(&webp_path, buf.into_inner()).unwrap();

    let add_res = c.call(&ToolCall::new(
        "edit",
        json!({
            "ops": [
                { "op": "addImage", "slide": 1, "path": webp_path.to_str().unwrap(), "optimizeForOlderDevices": true }
            ]
        }),
    ));
    assert!(!add_res.is_error, "{}", add_res.text());
    assert!(
        add_res.text().contains("converted:"),
        "ответ агента должен сообщать о перекодировании WebP: {}",
        add_res.text()
    );
    let snap = ws.snapshot(&doc_id).unwrap();
    let img_obj = snap.presentation.slides[0]
        .objects
        .iter()
        .find_map(|o| match &o.content {
            mk_model::ObjectContent::Image(i) => Some(i),
            _ => None,
        })
        .expect("картинка должна быть добавлена");
    let entry = snap.media.get(&img_obj.media).expect("медиа в библиотеке");
    assert_eq!(entry.info.mime, "image/jpeg", "WebP при optimizeForOlderDevices должен стать JPEG");

    // Вставка AIFF с optimizeForOlderDevices: true (синтетический файл → сбой оптимизации) возвращает converted: заметку.
    let aiff_path = dir.path().join("tone.aiff");
    let mut synth_aiff = b"FORM\0\0\0\x20AIFF".to_vec();
    synth_aiff.extend_from_slice(&[0u8; 20]);
    std::fs::write(&aiff_path, &synth_aiff).unwrap();
    let aud_res = c.call(&ToolCall::new(
        "edit",
        json!({
            "ops": [
                { "op": "addAudio", "slide": 1, "path": aiff_path.to_str().unwrap(), "optimizeForOlderDevices": true }
            ]
        }),
    ));
    assert!(!aud_res.is_error, "{}", aud_res.text());
    assert!(
        aud_res.text().contains("converted:") && aud_res.text().contains("не удалась"),
        "ответ агента для addAudio должен содержать converted-заметку: {}",
        aud_res.text()
    );

    // Вставка TIFF без настроек автоматически конвертирует в PNG и возвращает converted: заметку.
    let tiff_path = dir.path().join("scan.tiff");
    img.save_with_format(&tiff_path, image::ImageFormat::Tiff).unwrap();
    let tiff_res = c.call(&ToolCall::new(
        "edit",
        json!({ "ops": [{ "op": "addImage", "slide": 1, "path": tiff_path.to_str().unwrap() }] }),
    ));
    assert!(!tiff_res.is_error, "{}", tiff_res.text());
    assert!(
        tiff_res.text().contains("converted:") && tiff_res.text().contains("TIFF"),
        "ответ агента для TIFF должен содержать converted-заметку: {}",
        tiff_res.text()
    );

    // Вставка видео 4K с optimizeForIos: true (синтетический файл → сбой оптимизации) возвращает converted: заметку.
    let uhd_vid = mp4_file(dir.path(), "uhd.mp4", 3840, 2160, 2000);
    let vid_res = c.call(&ToolCall::new(
        "edit",
        json!({
            "ops": [
                { "op": "addVideo", "slide": 1, "path": uhd_vid, "optimizeForIos": true }
            ]
        }),
    ));
    assert!(!vid_res.is_error, "{}", vid_res.text());
    assert!(
        vid_res.text().contains("converted:") && vid_res.text().contains("не удалась"),
        "ответ агента для addVideo должен содержать converted-заметку: {}",
        vid_res.text()
    );
}

#[test]
fn agent_adds_updates_reads_and_exports_live_video() {
    let ws = Workspace::new();
    let c = Console::new(ws.clone(), Arc::new(FontLibrary::bundled_only()));
    let created = c.call(&ToolCall::new("new_document", json!({})));
    assert!(!created.is_error, "{}", created.text());
    let doc_id = mk_core::DocId(created.text().split_whitespace().nth(1).unwrap().to_string());

    // Неизвестная маска отклоняется с понятной ошибкой.
    let bad = c.call(&ToolCall::new(
        "edit",
        json!({ "ops": [{ "op": "addLiveVideo", "slide": 1, "mask": "star" }] }),
    ));
    assert!(bad.is_error, "неизвестная маска должна отклоняться");

    // Вставка, обновление маски/радиуса/масштаба/фона/стиля и поиск по описанию.
    let res = c.call(&ToolCall::new(
        "edit",
        json!({
            "ops": [
                {
                    "op": "addLiveVideo",
                    "slide": 1,
                    "sourceName": "Камера на столе",
                    "deviceId": "cam-1",
                    "scale": 1.75,
                    "mask": "square",
                    "cornerRadius": 24,
                    "background": "#123456",
                    "preset": 6,
                    "description": "Ведущий в кадре",
                    "ref": "lv"
                },
                {
                    "op": "update",
                    "slide": 1,
                    "object": "$lv",
                    "mask": "circle",
                    "scale": 2.5,
                    "background": "none"
                }
            ]
        }),
    ));
    assert!(!res.is_error, "{}", res.text());

    let summary = c.call(&ToolCall::new("read", json!({ "slides": [1] }))).text();
    assert!(
        summary.contains("liveVideo")
            && summary.contains("Камера на столе")
            && summary.contains("mask circle")
            && summary.contains("scale 250%")
            && summary.contains("Ведущий в кадре"),
        "{summary}"
    );

    // Поиск find в alt находит описание видеотрансляции.
    let found = c.call(&ToolCall::new("find", json!({ "query": "Ведущий в кадре", "where": "alt" })));
    assert!(!found.is_error && found.text().contains("Ведущий в кадре"), "{}", found.text());

    // Проверка модели и пересчёта пропорций при переходе на 4:3 и custom.
    let snap = ws.snapshot(&doc_id).unwrap();
    let lv_obj = snap.presentation.slides[0]
        .objects
        .iter()
        .find(|o| matches!(o.content, mk_model::ObjectContent::LiveVideo(_)))
        .expect("liveVideo на слайде");
    assert!(lv_obj.lock_aspect, "у круга lock_aspect должен быть включён");
    let mk_model::ObjectContent::LiveVideo(lv) = &lv_obj.content else { unreachable!() };
    assert_eq!(lv.mask, mk_model::LiveVideoMask::Circle);
    assert_eq!(lv.background, None);
    assert!(lv.stroke.is_some(), "preset 6 должен задать белую рамку");

    // Совместное обновление liveVideo-полей с frame, stroke и description ничего не теряет.
    let lv_id = lv_obj.id.0.clone();
    let combo = c.call(&ToolCall::new(
        "edit",
        json!({
            "ops": [
                {
                    "op": "update",
                    "slide": 1,
                    "object": lv_id,
                    "mask": "4:3",
                    "cornerRadius": 12,
                    "frame": [100, 120, 400, 300],
                    "stroke": { "color": "#ff0000", "width": 5 },
                    "description": "Обновлённое описание"
                }
            ]
        }),
    ));
    assert!(!combo.is_error, "{}", combo.text());
    let snap2 = ws.snapshot(&doc_id).unwrap();
    let lv_obj2 = snap2.presentation.slides[0]
        .objects
        .iter()
        .find(|o| o.id.0 == lv_id)
        .expect("liveVideo после combo update");
    assert_eq!(lv_obj2.frame.x, 100.0);
    assert_eq!(lv_obj2.frame.y, 120.0);
    assert_eq!(lv_obj2.frame.width, 400.0);
    assert_eq!(lv_obj2.frame.height, 300.0);
    let mk_model::ObjectContent::LiveVideo(lv2) = &lv_obj2.content else { unreachable!() };
    assert_eq!(lv2.mask, mk_model::LiveVideoMask::Ratio4x3);
    assert_eq!(lv2.corner_radius, 12.0);
    assert_eq!(lv2.description, "Обновлённое описание");
    assert_eq!(lv2.stroke.as_ref().map(|s| s.width), Some(5.0));

    // Смешивание полей liveVideo и несовместимого поля (volume) даёт ошибку.
    let bad_mix = c.call(&ToolCall::new(
        "edit",
        json!({ "ops": [{ "op": "update", "slide": 1, "object": lv_id, "mask": "square", "volume": 0.5 }] }),
    ));
    assert!(bad_mix.is_error, "несовместимое поле volume рядом с mask должно отклоняться");

    // Противоречащий frame + фиксированная маска: как в Keynote, фиксированная маска держит свою пропорцию
    // и вписывается в центр переданного frame (400×100 + mask "4:3" → 133×100 с центром (300, 170)).
    let conflict = c.call(&ToolCall::new(
        "edit",
        json!({
            "ops": [
                { "op": "update", "slide": 1, "object": lv_id, "mask": "4:3", "frame": [100, 120, 400, 100] }
            ]
        }),
    ));
    assert!(!conflict.is_error, "{}", conflict.text());
    let snap3 = ws.snapshot(&doc_id).unwrap();
    let lv_obj3 = snap3.presentation.slides[0].objects.iter().find(|o| o.id.0 == lv_id).unwrap();
    assert_eq!(lv_obj3.frame.height, 100.0);
    assert_eq!(lv_obj3.frame.width, 133.0);
    assert!(((lv_obj3.frame.x + lv_obj3.frame.width / 2.0) - 300.0).abs() <= 1.0);
    assert!(((lv_obj3.frame.y + lv_obj3.frame.height / 2.0) - 170.0).abs() <= 1.0);

    // update только с frame при фиксированной маске 4:3 и снятом lockAspect: как в Keynote,
    // фиксированная маска всё равно удерживает пропорцию 4:3 (400×100 → 133×100 по центру).
    let unlock_then_frame = c.call(&ToolCall::new(
        "edit",
        json!({
            "ops": [
                { "op": "update", "slide": 1, "object": lv_id, "lockAspect": false },
                { "op": "update", "slide": 1, "object": lv_id, "frame": [200, 150, 400, 100] }
            ]
        }),
    ));
    assert!(!unlock_then_frame.is_error, "{}", unlock_then_frame.text());
    let snap3b = ws.snapshot(&doc_id).unwrap();
    let lv_obj3b = snap3b.presentation.slides[0].objects.iter().find(|o| o.id.0 == lv_id).unwrap();
    assert!(!lv_obj3b.lock_aspect);
    assert_eq!(lv_obj3b.frame.height, 100.0);
    assert_eq!(lv_obj3b.frame.width, 133.0);
    assert!(((lv_obj3b.frame.x + lv_obj3b.frame.width / 2.0) - 400.0).abs() <= 1.0);
    assert!(((lv_obj3b.frame.y + lv_obj3b.frame.height / 2.0) - 200.0).abs() <= 1.0);

    // При mask "custom" произвольный frame 400×100 сохраняется без обрезки пропорций.
    let custom_res = c.call(&ToolCall::new(
        "edit",
        json!({
            "ops": [
                { "op": "update", "slide": 1, "object": lv_id, "mask": "custom", "frame": [100, 120, 400, 100] }
            ]
        }),
    ));
    assert!(!custom_res.is_error, "{}", custom_res.text());
    let snap4 = ws.snapshot(&doc_id).unwrap();
    let lv_obj4 = snap4.presentation.slides[0].objects.iter().find(|o| o.id.0 == lv_id).unwrap();
    assert_eq!((lv_obj4.frame.x, lv_obj4.frame.y, lv_obj4.frame.width, lv_obj4.frame.height), (100.0, 120.0, 400.0, 100.0));
    assert!(!lv_obj4.lock_aspect);

    // Рендер слайда и экспорт в PPTX (с предупреждением о замене на заглушку) и PDF через агента.
    let rendered = c.call(&ToolCall::new("snapshot", json!({ "slide": 1 })));
    assert!(!rendered.is_error, "{}", rendered.text());

    let dir = tempfile::tempdir().unwrap();
    let pptx_path = dir.path().join("live.pptx");
    let exported_pptx = c.call(&ToolCall::new(
        "export",
        json!({ "format": "pptx", "path": pptx_path.to_str().unwrap() }),
    ));
    assert!(!exported_pptx.is_error, "{}", exported_pptx.text());
    assert!(
        exported_pptx.text().contains("Видеотрансляц"),
        "PPTX должен предупредить о видеотрансляции: {}",
        exported_pptx.text()
    );
    assert!(pptx_path.exists());

    let pdf_path = dir.path().join("live.pdf");
    let exported_pdf = c.call(&ToolCall::new(
        "export",
        json!({ "format": "pdf", "path": pdf_path.to_str().unwrap() }),
    ));
    assert!(!exported_pdf.is_error, "{}", exported_pdf.text());
    assert!(pdf_path.exists());
}

/// Как у Keynote: без рамки снимок встаёт в натуральную величину и уменьшается только до размера
/// слайда, по центру. Замеры Keynote на слайде 1920×1080.
#[test]
fn add_image_without_frame_is_placed_like_keynote() {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    let out = c.call(&ToolCall::new("new_document", json!({})));
    assert!(!out.is_error, "{}", out.text());
    let doc = c.workspace().documents().last().unwrap().id.clone();
    let size = c.workspace().read(&doc, |s| s.presentation().slide_size).unwrap();
    assert_eq!((size.width, size.height), (1920.0, 1080.0));
    let dir = tempfile::tempdir().unwrap();
    let mut placed = Vec::new();
    for (w, h) in [(1073u32, 1920u32), (1600, 1000), (400, 300)] {
        let path = dir.path().join(format!("p{w}x{h}.png"));
        image::RgbaImage::from_pixel(w, h, image::Rgba([200, 30, 30, 255])).save(&path).unwrap();
        let out = c.call(&ToolCall::new("edit", json!({ "ops": [{ "op": "addImage", "slide": 1, "path": path.to_str().unwrap() }] })));
        assert!(!out.is_error, "{}", out.text());
        let f = c.workspace().read(&doc, |s| s.presentation().slides[0].objects.last().unwrap().frame).unwrap();
        placed.push((f.x, f.y, f.width, f.height));
    }
    let (x, y, w, h) = placed[0];
    assert!((h - 1080.0).abs() < 1e-6 && y.abs() < 1e-6 && (w - 603.56).abs() < 0.5 && (x - 658.2).abs() < 0.5, "портрет: {:?}", placed[0]);
    assert_eq!(placed[1], (160.0, 40.0, 1600.0, 1000.0), "1600×1000 — в натуральную величину");
    assert_eq!(placed[2], (760.0, 390.0, 400.0, 300.0), "маленький снимок не растягивается");
}

/// PNG 1200×800 с разрешением 144 dpi, как снимок экрана Retina: pHYs вставлен сразу после IHDR.
fn retina_png(path: &Path) {
    let mut bytes = Vec::new();
    image::RgbaImage::from_pixel(1200, 800, image::Rgba([30, 30, 200, 255]))
        .write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png)
        .unwrap();
    let crc = |data: &[u8]| {
        let mut c = 0xFFFF_FFFFu32;
        for &b in data {
            c ^= b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
            }
        }
        !c
    };
    let mut chunk = b"pHYs".to_vec();
    chunk.extend(5669u32.to_be_bytes());
    chunk.extend(5669u32.to_be_bytes());
    chunk.push(1);
    let mut phys = 9u32.to_be_bytes().to_vec();
    phys.extend(&chunk);
    phys.extend(crc(&chunk).to_be_bytes());
    bytes.splice(33..33, phys);
    std::fs::write(path, bytes).unwrap();
}

/// Как Keynote: снимок экрана Retina (144 dpi) без рамки встаёт в пунктах — вдвое меньше пикселей.
/// Рамка, заданная агентом, и заполнитель-картинка размеры не меняют.
#[test]
fn add_image_honors_dpi_like_keynote_and_keeps_given_frames() {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    let out = c.call(&ToolCall::new("new_document", json!({})));
    assert!(!out.is_error, "{}", out.text());
    let doc = c.workspace().documents().last().unwrap().id.clone();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("retina.png");
    retina_png(&path);
    let p = path.to_str().unwrap();
    let edit = |ops: serde_json::Value| {
        let out = c.call(&ToolCall::new("edit", json!({ "ops": ops })));
        assert!(!out.is_error, "{}", out.text());
    };
    let last = || c.workspace().read(&doc, |s| s.presentation().slides.last().unwrap().clone()).unwrap();

    edit(json!([{ "op": "addSlide", "layout": "blank" }, { "op": "addImage", "slide": 2, "path": p }]));
    let f = last().objects.last().unwrap().frame;
    assert_eq!((f.x, f.y, f.width, f.height), (660.0, 340.0, 600.0, 400.0), "144 dpi — 600×400 по центру");

    edit(json!([{ "op": "addImage", "slide": 2, "path": p, "frame": [100, 100, 900] }]));
    let f = last().objects.last().unwrap().frame;
    assert_eq!((f.x, f.y, f.width, f.height), (100.0, 100.0, 900.0, 600.0), "заданная рамка — как прежде");

    edit(json!([{ "op": "addSlide", "layout": "photo" }]));
    let s = last();
    let ph = s.objects.iter().find(|o| o.is_empty_media_placeholder()).expect("пустой заполнитель-картинка");
    let (id, frame) = (ph.id.to_string(), ph.frame);
    edit(json!([{ "op": "replaceImage", "object": id, "path": p }]));
    let s = last();
    let o = s.objects.iter().find(|o| o.id.to_string() == id).unwrap();
    assert_eq!(o.frame, frame, "в заполнителе рамка заполнителя");
    let mk_model::ObjectContent::Image(img) = &o.content else { panic!("{:?}", o.content) };
    assert_eq!(img.crop, mk_model::Crop::cover(frame.width, frame.height, 1.5), "обрезка «заполнить» по пропорции снимка");
}
