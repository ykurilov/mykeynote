use std::io::Cursor;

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

#[test]
fn mykey_roundtrips_video_poster_and_audio_in_package() {
    let mut presentation = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let vid_bytes = b"\x00\x00\x00\x14ftypisom\x00\x00\x00\x00isom".to_vec();
    let aud_bytes = b"ID3\x03\x00\x00\x00\x00\x00\x00fake-mp3".to_vec();
    let unused_vid = b"\x00\x00\x00\x14ftypqt  \x00\x00\x00\x00qt  ".to_vec();

    let vid_id = media.insert_with_duration(vid_bytes.clone(), "video/mp4", Some((1280, 720)), Some(4500));
    let poster_id = media.insert(png_bytes(), "image/png", Some((1, 1)));
    let aud_id = media.insert_with_duration(aud_bytes.clone(), "audio/mpeg", None, Some(3200));
    let unused_id = media.insert(unused_vid, "video/quicktime", None);

    let mut v = VideoObject::new(vid_id.clone());
    v.poster = Some(poster_id.clone());
    v.duration_ms = Some(4500);
    v.volume = 0.65;
    v.repeat = MediaRepeat::LoopBackAndForth;
    v.trim_start_ms = 500;
    v.trim_end_ms = Some(3500);
    v.poster_time_ms = 1000;
    v.file_name = Some("demo.mp4".into());

    let mut a = AudioObject::new(aud_id.clone());
    a.duration_ms = Some(3200);
    a.play_across_slides = true;
    a.file_name = Some("voice.mp3".into());

    let slide = std::sync::Arc::make_mut(&mut presentation.slides[0]);
    let vobj = SlideObject::video(Frame::new(100.0, 100.0, 640.0, 360.0), v);
    let aobj = SlideObject::audio(Frame::new(915.0, 495.0, 90.0, 90.0), a);
    let aud_oid = aobj.id.clone();
    slide.objects.push(vobj);
    slide.objects.push(aobj);
    slide.set_media_start_on_click(&aud_oid, false, false);

    let doc = Document { presentation, media };
    let mut buf = Cursor::new(Vec::new());
    write_document(&doc, &mut buf).unwrap();
    let raw = buf.into_inner();

    let mut zip = zip::ZipArchive::new(Cursor::new(raw.clone())).unwrap();
    let names: Vec<String> = (0..zip.len()).map(|i| zip.by_index(i).unwrap().name().unwrap().to_string()).collect();
    assert!(names.contains(&format!("media/{vid_id}.mp4")), "{names:?}");
    assert!(names.contains(&format!("media/{poster_id}.png")), "{names:?}");
    assert!(names.contains(&format!("media/{aud_id}.mp3")), "{names:?}");
    assert!(!names.contains(&format!("media/{unused_id}.mov")), "неиспользуемое видео не пишется");

    let back = read_document(Cursor::new(raw)).unwrap();
    assert_eq!(back.presentation, doc.presentation);
    assert_eq!(back.media.get(&vid_id).unwrap().info.duration_ms, Some(4500));
    assert_eq!(back.media.get(&aud_id).unwrap().info.duration_ms, Some(3200));
    assert!(!back.media.contains(&unused_id));

    // Круг «сохранить → открыть» для пакета (папка .mykey), одного файла и copy_as_single_file
    let dir = tempfile::tempdir().unwrap();
    let pkg_path = dir.path().join("deck-pkg.mykey");
    save_to_path_as(&doc, &pkg_path, None, FileKind::Package).unwrap();
    assert_eq!(file_kind_of(&pkg_path), Some(FileKind::Package));
    let from_pkg = load_from_path(&pkg_path).unwrap();
    assert_eq!(from_pkg.presentation, doc.presentation);
    assert_eq!(from_pkg.media.get(&vid_id).unwrap().info.duration_ms, Some(4500));
    assert_eq!(from_pkg.media.get(&aud_id).unwrap().info.duration_ms, Some(3200));

    let single_path = dir.path().join("deck-single.mykey");
    save_to_path_as(&doc, &single_path, None, FileKind::SingleFile).unwrap();
    assert_eq!(file_kind_of(&single_path), Some(FileKind::SingleFile));
    let from_single = load_from_path(&single_path).unwrap();
    assert_eq!(from_single.media.get(&vid_id).unwrap().info.duration_ms, Some(4500));
    assert_eq!(from_single.media.get(&aud_id).unwrap().info.duration_ms, Some(3200));

    let copied_path = dir.path().join("deck-copied.mykey");
    copy_as_single_file(&pkg_path, &copied_path).unwrap();
    let from_copy = load_from_path(&copied_path).unwrap();
    assert_eq!(from_copy.media.get(&vid_id).unwrap().info.duration_ms, Some(4500));
    assert_eq!(from_copy.media.get(&aud_id).unwrap().info.duration_ms, Some(3200));
}

#[test]
fn manifest_without_duration_ms_loads_cleanly() {
    let mut presentation = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let poster_id = media.insert(png_bytes(), "image/png", Some((1, 1)));
    let slide = std::sync::Arc::make_mut(&mut presentation.slides[0]);
    slide.objects.push(SlideObject::image(Frame::new(0.0, 0.0, 100.0, 100.0), poster_id.clone()));

    let dir = tempfile::tempdir().unwrap();
    let pkg = dir.path().join("legacy.mykey");
    save_to_path_as(&Document { presentation, media }, &pkg, None, FileKind::Package).unwrap();

    // Убедиться, что manifest.json без поля durationMs (как в старых .mykey) читается без ошибок.
    let manifest_path = pkg.join("manifest.json");
    let raw = std::fs::read_to_string(&manifest_path).unwrap();
    let mut val: serde_json::Value = serde_json::from_str(&raw).unwrap();
    for item in val["media"].as_array_mut().unwrap() {
        item.as_object_mut().unwrap().remove("durationMs");
    }
    std::fs::write(&manifest_path, serde_json::to_string_pretty(&val).unwrap()).unwrap();

    let loaded = load_from_path(&pkg).unwrap();
    assert_eq!(loaded.media.get(&poster_id).unwrap().info.duration_ms, None);
}

#[test]
fn legacy_start_on_click_false_migrates_to_auto_start_build() {
    let mut presentation = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let vid_id = media.insert_with_duration(
        b"\x00\x00\x00\x14ftypisom\x00\x00\x00\x00isom".to_vec(),
        "video/mp4",
        Some((1280, 720)),
        Some(4000),
    );
    let aud_id = media.insert_with_duration(
        b"ID3\x03\x00\x00\x00\x00\x00\x00fake-mp3".to_vec(),
        "audio/mpeg",
        None,
        Some(3000),
    );

    let v1 = SlideObject::video(Frame::new(0.0, 0.0, 640.0, 360.0), VideoObject::new(vid_id.clone()));
    let v2 = SlideObject::video(Frame::new(0.0, 400.0, 640.0, 360.0), VideoObject::new(vid_id));
    let a1 = SlideObject::audio(Frame::new(700.0, 100.0, 90.0, 90.0), AudioObject::new(aud_id));
    let (v1_id, v2_id, a1_id) = (v1.id.clone(), v2.id.clone(), a1.id.clone());

    let slide = std::sync::Arc::make_mut(&mut presentation.slides[0]);
    slide.objects = vec![v1, v2, a1];
    // У v2 уже есть визуальное появление (dissolve) — его автостарт должен встать сразу после dissolve.
    slide.builds = vec![Build {
        id: BuildId::from("b_vis"),
        object: v2_id.clone(),
        phase: BuildPhase::In,
        effect: BuildEffect::Dissolve,
        trigger: BuildTrigger::OnClick,
        duration_ms: 500,
        delivery: BuildDelivery::AllAtOnce,
        range: None,
        text_animation: None,
    }];

    let dir = tempfile::tempdir().unwrap();
    let pkg = dir.path().join("legacy_autoplay.mykey");
    save_to_path_as(&Document { presentation, media }, &pkg, None, FileKind::Package).unwrap();

    // Старая схема (версия 1): подмешиваем startOnClick: false у v1, v2 и startOnClick: true у a1.
    let manifest_path = pkg.join("manifest.json");
    let mut mval: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
    mval["schemaVersion"] = serde_json::json!(1);
    std::fs::write(&manifest_path, serde_json::to_string_pretty(&mval).unwrap()).unwrap();
    let pres_path = pkg.join("presentation.json");
    let mut val: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&pres_path).unwrap()).unwrap();
    let objs = val["slides"][0]["objects"].as_array_mut().unwrap();
    objs[0]["content"].as_object_mut().unwrap().insert("startOnClick".into(), serde_json::json!(false));
    objs[1]["content"].as_object_mut().unwrap().insert("startOnClick".into(), serde_json::json!(false));
    objs[2]["content"].as_object_mut().unwrap().insert("startOnClick".into(), serde_json::json!(true));
    std::fs::write(&pres_path, serde_json::to_string_pretty(&val).unwrap()).unwrap();

    let loaded = load_from_path(&pkg).unwrap();
    let s = &loaded.presentation.slides[0];
    assert!(!s.media_starts_on_click(&v1_id));
    assert!(!s.media_starts_on_click(&v2_id));
    assert!(s.media_starts_on_click(&a1_id));
    assert_eq!(s.builds.len(), 3, "{:?}", s.builds);
    // 0: v1 StartMovie (После перехода), 1: v2 Dissolve (OnClick), 2: v2 StartMovie (После сборки 2)
    assert_eq!((&s.builds[0].object, &s.builds[0].effect, &s.builds[0].trigger), (&v1_id, &BuildEffect::StartMovie, &BuildTrigger::AfterPrevious { delay_ms: 0 }));
    assert_eq!((&s.builds[1].object, &s.builds[1].effect), (&v2_id, &BuildEffect::Dissolve));
    assert_eq!((&s.builds[2].object, &s.builds[2].effect, &s.builds[2].trigger), (&v2_id, &BuildEffect::StartMovie, &BuildTrigger::AfterPrevious { delay_ms: 0 }));
}

#[test]
fn media_start_cases_fixture_matches_v1_migration() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../app/src/editor/logic/fixtures/mediaStartCases.json"
    ))
    .unwrap();
    let cases = fixture["cases"].as_array().unwrap();

    let vid_bytes = b"\x00\x00\x00\x14ftypisom\x00\x00\x00\x00isom".to_vec();
    let aud_bytes = b"ID3\x03\x00\x00\x00\x00\x00\x00fake-mp3".to_vec();

    let parse_effect = |s: &str| match s {
        "appear" => BuildEffect::Appear,
        "dissolve" => BuildEffect::Dissolve,
        "startMovie" => BuildEffect::StartMovie,
        "stopMovie" => BuildEffect::StopMovie,
        "startAudio" => BuildEffect::StartAudio,
        "stopAudio" => BuildEffect::StopAudio,
        other => panic!("неизвестный эффект: {other}"),
    };
    let parse_trigger = |v: &serde_json::Value| match v["trigger"].as_str().unwrap() {
        "onClick" => BuildTrigger::OnClick,
        "withPrevious" => BuildTrigger::WithPrevious,
        "afterPrevious" => BuildTrigger::AfterPrevious {
            delay_ms: v["delayMs"].as_u64().unwrap_or(0) as u32,
        },
        other => panic!("неизвестный trigger: {other}"),
    };
    let parse_phase = |s: &str| match s {
        "in" => BuildPhase::In,
        "out" => BuildPhase::Out,
        "action" => BuildPhase::Action,
        other => panic!("неизвестная phase: {other}"),
    };

    let dir = tempfile::tempdir().unwrap();
    for (ci, case) in cases.iter().enumerate() {
        if !case["forMigrate"].as_bool().unwrap_or(false) {
            continue;
        }
        let name = case["name"].as_str().unwrap();
        let target_id = case["object"].as_str().unwrap();
        let is_video = case["isVideo"].as_bool().unwrap();

        let mut presentation = new_presentation(default_theme());
        let mut media = MediaLibrary::default();
        let vid_mid = media.insert_with_duration(vid_bytes.clone(), "video/mp4", Some((640, 360)), Some(3000));
        let aud_mid = media.insert_with_duration(aud_bytes.clone(), "audio/mpeg", None, Some(2000));

        let mut target_obj = if is_video {
            SlideObject::video(Frame::new(0.0, 0.0, 640.0, 360.0), VideoObject::new(vid_mid.clone()))
        } else {
            SlideObject::audio(Frame::new(0.0, 0.0, 90.0, 90.0), AudioObject::new(aud_mid.clone()))
        };
        target_obj.id = ObjectId::from(target_id);

        let slide = std::sync::Arc::make_mut(&mut presentation.slides[0]);
        slide.objects = vec![target_obj];
        slide.builds = case["builds"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| Build {
                id: BuildId::from(b["id"].as_str().unwrap()),
                object: ObjectId::from(b["object"].as_str().unwrap()),
                phase: parse_phase(b["phase"].as_str().unwrap()),
                effect: parse_effect(b["effect"].as_str().unwrap()),
                trigger: parse_trigger(b),
                duration_ms: b["durationMs"].as_u64().unwrap_or(0) as u32,
                delivery: BuildDelivery::AllAtOnce,
                range: None,
                text_animation: None,
            })
            .collect();

        let pkg = dir.path().join(format!("mig_{ci}.mykey"));
        save_to_path_as(&Document { presentation, media }, &pkg, None, FileKind::Package).unwrap();

        // Ставим schemaVersion = 1 и старое поле startOnClick: false на целевой медиаобъект.
        let mpath = pkg.join("manifest.json");
        let mut mv: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&mpath).unwrap()).unwrap();
        mv["schemaVersion"] = serde_json::json!(1);
        std::fs::write(&mpath, serde_json::to_string_pretty(&mv).unwrap()).unwrap();

        let ppath = pkg.join("presentation.json");
        let mut pv: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&ppath).unwrap()).unwrap();
        pv["slides"][0]["objects"][0]["content"]
            .as_object_mut()
            .unwrap()
            .insert("startOnClick".into(), serde_json::json!(false));
        std::fs::write(&ppath, serde_json::to_string_pretty(&pv).unwrap()).unwrap();

        let loaded = load_from_path(&pkg).unwrap();
        let s = &loaded.presentation.slides[0];
        let expected = case["expected"].as_array().unwrap();
        assert_eq!(s.builds.len(), expected.len(), "миграция {name}: {:?}", s.builds);
        for (idx, (got, exp)) in s.builds.iter().zip(expected.iter()).enumerate() {
            assert_eq!(got.object.0, exp["object"].as_str().unwrap(), "миграция {name} [{idx}] object");
            assert_eq!(got.phase, parse_phase(exp["phase"].as_str().unwrap()), "миграция {name} [{idx}] phase");
            assert_eq!(got.effect, parse_effect(exp["effect"].as_str().unwrap()), "миграция {name} [{idx}] effect");
            assert_eq!(got.trigger, parse_trigger(exp), "миграция {name} [{idx}] trigger");
        }
    }
}

#[test]
fn legacy_layout_media_migrates_only_below_schema_v2() {
    let mut presentation = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let vid_id = media.insert_with_duration(
        b"\x00\x00\x00\x14ftypisom\x00\x00\x00\x00isom".to_vec(),
        "video/mp4",
        Some((640, 360)),
        Some(3000),
    );
    let aud_id = media.insert_with_duration(
        b"ID3\x03\x00\x00\x00\x00\x00\x00fake-mp3".to_vec(),
        "audio/mpeg",
        None,
        Some(2000),
    );

    // Кладём медиа в макет (theme.layouts[0].objects — в том числе внутри группы — и в hidden_placeholders)
    // и одно видео на слайд.
    let v_layout = SlideObject::video(Frame::new(0.0, 0.0, 320.0, 180.0), VideoObject::new(vid_id.clone()));
    let a_hidden = SlideObject::audio(Frame::new(10.0, 10.0, 90.0, 90.0), AudioObject::new(aud_id));
    let grp_layout = SlideObject::new(
        Frame::new(0.0, 0.0, 320.0, 180.0),
        ObjectContent::Group(GroupObject { objects: vec![v_layout] }),
    );
    let theme = std::sync::Arc::make_mut(&mut presentation.theme);
    theme.layouts[0].objects.push(grp_layout);
    theme.layouts[0].hidden_placeholders.push(a_hidden);

    let v_slide = SlideObject::video(Frame::new(50.0, 50.0, 320.0, 180.0), VideoObject::new(vid_id));
    let v_slide_id = v_slide.id.clone();
    std::sync::Arc::make_mut(&mut presentation.slides[0]).objects.push(v_slide);

    let dir = tempfile::tempdir().unwrap();
    let pkg_v1 = dir.path().join("v1_layout.mykey");
    save_to_path_as(&Document { presentation: presentation.clone(), media: media.clone() }, &pkg_v1, None, FileKind::Package).unwrap();

    // Помечаем как v1 и подмешиваем startOnClick: false в макет (в группе и в hiddenPlaceholders) и на слайд.
    let mut mv: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(pkg_v1.join("manifest.json")).unwrap()).unwrap();
    mv["schemaVersion"] = serde_json::json!(1);
    std::fs::write(pkg_v1.join("manifest.json"), serde_json::to_string_pretty(&mv).unwrap()).unwrap();

    let mut pv: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(pkg_v1.join("presentation.json")).unwrap()).unwrap();
    let last_layout_obj = pv["theme"]["layouts"][0]["objects"].as_array_mut().unwrap().last_mut().unwrap();
    last_layout_obj["content"]["objects"][0]["content"].as_object_mut().unwrap().insert("startOnClick".into(), serde_json::json!(false));
    let last_hidden = pv["theme"]["layouts"][0]["hiddenPlaceholders"].as_array_mut().unwrap().last_mut().unwrap();
    last_hidden["content"].as_object_mut().unwrap().insert("startOnClick".into(), serde_json::json!(false));
    let last_slide_obj = pv["slides"][0]["objects"].as_array_mut().unwrap().last_mut().unwrap();
    last_slide_obj["content"].as_object_mut().unwrap().insert("startOnClick".into(), serde_json::json!(false));
    std::fs::write(pkg_v1.join("presentation.json"), serde_json::to_string_pretty(&pv).unwrap()).unwrap();

    let loaded_v1 = load_from_path(&pkg_v1).unwrap();
    assert!(!loaded_v1.presentation.slides[0].media_starts_on_click(&v_slide_id), "v1 должен перенести автостарт слайда");
    // Пересохранение в v2 не должно содержать поля startOnClick ни в слайдах, ни в макетах.
    let resaved = dir.path().join("resaved_v2.mykey");
    save_to_path_as(&loaded_v1, &resaved, None, FileKind::Package).unwrap();
    let resaved_json = std::fs::read_to_string(resaved.join("presentation.json")).unwrap();
    assert!(!resaved_json.contains("startOnClick"), "в пересохранённом v2 не должно остаться startOnClick");

    // А если manifest.json уже версии 2 — migrate_legacy_media_start не запускается (from < 2).
    let pkg_v2 = dir.path().join("v2_no_migrate.mykey");
    save_to_path_as(&Document { presentation, media }, &pkg_v2, None, FileKind::Package).unwrap();
    let mut pv2: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(pkg_v2.join("presentation.json")).unwrap()).unwrap();
    let last_slide_v2 = pv2["slides"][0]["objects"].as_array_mut().unwrap().last_mut().unwrap();
    last_slide_v2["content"].as_object_mut().unwrap().insert("startOnClick".into(), serde_json::json!(false));
    std::fs::write(pkg_v2.join("presentation.json"), serde_json::to_string_pretty(&pv2).unwrap()).unwrap();

    let loaded_v2 = load_from_path(&pkg_v2).unwrap();
    assert!(loaded_v2.presentation.slides[0].builds.is_empty(), "при schemaVersion=2 миграция v1 не должна запускаться");
}

/// Файл версии 1 проходит обе миграции (автостарт медиа — сборкой, переход — на слайд, с которого
/// уходим), файл версии 2 — только перенос переходов.
#[test]
fn old_versions_run_their_migrations_in_order() {
    let mut presentation = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let vid_id = media.insert_with_duration(b"\x00\x00\x00\x14ftypisom\x00\x00\x00\x00isom".to_vec(), "video/mp4", Some((1280, 720)), Some(4000));
    let video = SlideObject::video(Frame::new(0.0, 0.0, 640.0, 360.0), VideoObject::new(vid_id));
    let video_id = video.id.clone();
    let first = presentation.slides[0].as_ref().clone();
    let dissolve = Transition { effect: TransitionEffect::Dissolve, duration_ms: 700, trigger: TransitionTrigger::OnClick };
    presentation.slides = vec![
        std::sync::Arc::new(Slide { id: SlideId::random(), objects: vec![video], builds: vec![], transition: None, ..first.clone() }),
        std::sync::Arc::new(Slide { id: SlideId::random(), transition: Some(dissolve.clone()), ..first }),
    ];
    let doc = Document { presentation, media };

    for version in [1, 2] {
        let dir = tempfile::tempdir().unwrap();
        let pkg = dir.path().join("old.mykey");
        save_to_path_as(&doc, &pkg, None, FileKind::Package).unwrap();
        let manifest_path = pkg.join("manifest.json");
        let mut mval: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
        mval["schemaVersion"] = serde_json::json!(version);
        std::fs::write(&manifest_path, serde_json::to_string_pretty(&mval).unwrap()).unwrap();
        let pres_path = pkg.join("presentation.json");
        let mut val: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&pres_path).unwrap()).unwrap();
        val["slides"][0]["objects"][0]["content"].as_object_mut().unwrap().insert("startOnClick".into(), serde_json::json!(false));
        std::fs::write(&pres_path, serde_json::to_string_pretty(&val).unwrap()).unwrap();

        let loaded = load_from_path(&pkg).unwrap();
        let slides = &loaded.presentation.slides;
        assert_eq!(slides[0].transition.as_ref(), Some(&dissolve), "версия {version}: переход второго слайда играл при входе в него — теперь он у первого");
        assert_eq!(slides[1].transition, None, "версия {version}");
        let media_starts = slides[0].builds.iter().filter(|b| b.object == video_id && b.effect == BuildEffect::StartMovie).count();
        assert_eq!(media_starts, if version == 1 { 1 } else { 0 }, "версия {version}: перенос автостарта — только для версии 1");
    }
}
